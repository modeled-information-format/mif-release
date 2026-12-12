//! The loader contract, held to the `opa` loader, and what is particular to
//! its target: one bundle file, the same bytes every time.
// Helper functions in an integration test are outside the test-only
// exemptions of clippy.toml, which cover `#[test]` functions alone.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::{Bundle, bundle_file, entries, repo};
use mif_problem::ToProblem;
use mif_release_loader::kit::{self, Harness, Kit};
use mif_release_loader::{Loader, Run};
use mif_release_loader_opa::{Opa, SIGNING_KEY};
use serde_json::{Value, json};

fn kinds(drift: &Value) -> Vec<(String, String)> {
    drift["differences"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| {
            (
                d["id"].as_str().unwrap().to_owned(),
                d["kind"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

#[test]
fn interface_loader_contract_the_opa_loader_passes_the_kit() {
    let (first, second) = kit::fixture_releases(&repo()).unwrap();
    let results = kit::run(
        &Bundle,
        &Kit {
            first: &first,
            second: &second,
        },
    );
    assert_eq!(results.len(), 7);
    let failures: Vec<String> = results
        .iter()
        .filter(|result| !result.ok)
        .map(|result| format!("rule {}: {}", result.rule, result.detail))
        .collect();
    assert!(
        failures.is_empty(),
        "interface loader-contract 0.1.0: the opa loader does not meet the contract:\n{}",
        failures.join("\n")
    );
}

#[test]
fn two_applies_to_two_fresh_targets_give_the_same_bytes() {
    let (first, _) = kit::fixture_releases(&repo()).unwrap();
    for key in [None, Some("a-test-key")] {
        let bundles: Vec<Vec<u8>> = (0..2)
            .map(|_| {
                let mut target = Bundle.fresh().unwrap();
                if let Some(key) = key {
                    target.env = target.env.with(SIGNING_KEY, key);
                }
                let run = Run {
                    release: &first,
                    config: &target.config,
                    env: &target.env,
                };
                assert!(Opa.apply(&run).unwrap().ok);
                std::fs::read(bundle_file(&target)).unwrap()
            })
            .collect();
        assert!(!bundles[0].is_empty());
        assert_eq!(
            bundles[0], bundles[1],
            "the same release must give the same bundle bytes"
        );
    }
}

#[test]
fn the_bundle_holds_the_policy_data_byte_for_byte_and_a_manifest_with_the_version_and_the_root() {
    let (first, _) = kit::fixture_releases(&repo()).unwrap();
    let target = Bundle.fresh().unwrap();
    let run = Run {
        release: &first,
        config: &target.config,
        env: &target.env,
    };
    let plan = Opa.plan(&run).unwrap();
    assert_eq!((plan.summary.create, plan.target_release), (2, None));
    assert!(Opa.apply(&run).unwrap().ok);

    let held = entries(&bundle_file(&target));
    assert_eq!(
        held.keys().map(String::as_str).collect::<Vec<_>>(),
        [".manifest", "data.json"]
    );
    assert_eq!(held["data.json"], first.file("policy/data.json").unwrap());
    let manifest: Value = serde_json::from_slice(&held[".manifest"]).unwrap();
    assert_eq!(manifest["revision"], first.version());
    assert_eq!(manifest["roots"], json!(["brindlemoor/model"]));
    let directory = bundle_file(&target).parent().unwrap().to_owned();
    assert_eq!(
        kit::files_under(&directory).unwrap().len(),
        1,
        "no temporary file is left beside the bundle"
    );
}

#[test]
fn drift_reports_changed_entries_and_a_version_mismatch_for_the_next_release() {
    let (first, second) = kit::fixture_releases(&repo()).unwrap();
    let target = Bundle.fresh().unwrap();
    assert!(
        Opa.apply(&Run {
            release: &first,
            config: &target.config,
            env: &target.env
        })
        .unwrap()
        .ok
    );

    let run = Run {
        release: &second,
        config: &target.config,
        env: &target.env,
    };
    let plan = Opa.plan(&run).unwrap();
    assert_eq!((plan.summary.update, plan.summary.create), (2, 0));
    let drift = Opa.drift(&run).unwrap().to_value();
    assert_eq!(drift["targetRelease"], first.version());
    assert_eq!(drift["inSync"], false);
    let bundle = bundle_file(&target).display().to_string();
    let expected = [
        (".manifest", "changed"),
        (bundle.as_str(), "version-mismatch"),
        ("data.json", "changed"),
    ];
    assert_eq!(
        kinds(&drift),
        expected.map(|(id, kind)| (id.to_owned(), kind.to_owned()))
    );
}

#[test]
fn drift_reports_an_entry_the_release_does_not_give_and_apply_leaves_other_files_alone() {
    let (first, _) = kit::fixture_releases(&repo()).unwrap();
    let mut target = Bundle.fresh().unwrap();
    let signed = target.env.clone().with(SIGNING_KEY, "a-test-key");
    assert!(
        Opa.apply(&Run {
            release: &first,
            config: &target.config,
            env: &signed
        })
        .unwrap()
        .ok
    );
    let stray = bundle_file(&target).with_file_name("stray.txt");
    std::fs::write(&stray, "stray\n").unwrap();

    // Without the key the release gives no signatures entry.
    let run = Run {
        release: &first,
        config: &target.config,
        env: &target.env,
    };
    let drift = Opa.drift(&run).unwrap().to_value();
    assert_eq!(
        kinds(&drift),
        [(".signatures.json".to_owned(), "unexpected".to_owned())]
    );
    let result = Opa.apply(&run).unwrap();
    assert_eq!(result.summary.changes(), 0);
    assert!(entries(&bundle_file(&target)).contains_key(".signatures.json"));
    assert_eq!(std::fs::read(&stray).unwrap(), b"stray\n");

    // Another file name in the same directory is another target.
    target.config["file"] = json!("other.tar.gz");
    let other = Opa
        .plan(&Run {
            release: &first,
            config: &target.config,
            env: &target.env,
        })
        .unwrap();
    assert_eq!((other.summary.create, other.target_release), (2, None));
}

#[test]
fn a_bundle_file_that_is_not_a_gzipped_tar_is_a_target_problem() {
    let (first, _) = kit::fixture_releases(&repo()).unwrap();
    let target = Bundle.fresh().unwrap();
    std::fs::create_dir_all(bundle_file(&target).parent().unwrap()).unwrap();
    std::fs::write(bundle_file(&target), "not a bundle").unwrap();
    let run = Run {
        release: &first,
        config: &target.config,
        env: &target.env,
    };
    for error in [
        Opa.plan(&run).err(),
        Opa.apply(&run).err(),
        Opa.drift(&run).err(),
    ] {
        let problem = error.unwrap().to_problem();
        assert_eq!(problem.exit_code, Some(5), "{}", problem.detail);
        assert!(problem.detail.contains("gzipped tar"), "{}", problem.detail);
    }
    assert_eq!(
        std::fs::read(bundle_file(&target)).unwrap(),
        b"not a bundle",
        "the unreadable file is left as it was"
    );
}

#[test]
fn a_file_name_with_a_directory_in_it_is_refused() {
    let (first, _) = kit::fixture_releases(&repo()).unwrap();
    let mut target = Bundle.fresh().unwrap();
    target.config["file"] = json!("../bundle.tar.gz");
    let error = Opa
        .plan(&Run {
            release: &first,
            config: &target.config,
            env: &target.env,
        })
        .err()
        .unwrap();
    assert_eq!(error.to_problem().exit_code, Some(4));
}
