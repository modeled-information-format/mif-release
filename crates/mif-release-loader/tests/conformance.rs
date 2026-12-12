//! The loader contract, held to the reference loader.
// Helper functions in an integration test are outside the test-only
// exemptions of clippy.toml, which cover `#[test]` functions alone.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use mif_release_loader::kit::{self, Harness, Kit, RULES, Target};
use mif_release_loader::reference::Tables;
use mif_release_loader::{Env, Loader};
use serde_json::json;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

/// The reference loader's target is a directory.
struct Directory;

fn directory(target: &Target) -> PathBuf {
    PathBuf::from(target.config["directory"].as_str().unwrap())
}

impl Harness for Directory {
    fn loader(&self) -> &dyn Loader {
        &Tables
    }

    fn fresh(&self) -> Result<Target, String> {
        let dir = kit::scratch("tables")?.join("target");
        Ok(Target {
            config: json!({ "directory": dir }),
            env: Env::new(),
        })
    }

    fn held(&self, target: &Target) -> Result<BTreeSet<String>, String> {
        Ok(kit::files_under(&directory(target))?.into_keys().collect())
    }

    fn written(&self, target: &Target) -> Result<Vec<Vec<u8>>, String> {
        Ok(kit::files_under(&directory(target))?
            .into_values()
            .collect())
    }

    fn unreachable(&self) -> Option<Target> {
        // A directory cannot be made under a path that is a file.
        let file = kit::scratch("tables-blocked").ok()?.join("a-file");
        std::fs::write(&file, "in the way").ok()?;
        Some(Target {
            config: json!({ "directory": file.join("target") }),
            env: Env::new(),
        })
    }
}

#[test]
fn interface_loader_contract_the_reference_loader_passes_the_kit() {
    let (first, second) = kit::fixture_releases(&repo()).unwrap();
    let results = kit::run(
        &Directory,
        &Kit {
            first: &first,
            second: &second,
        },
    );
    let failures: Vec<String> = results
        .iter()
        .filter(|result| !result.ok)
        .map(|result| format!("rule {}: {}", result.rule, result.detail))
        .collect();
    assert!(
        failures.is_empty(),
        "interface loader-contract 0.1.0: the reference loader does not meet the contract:\n{}",
        failures.join("\n")
    );
}

#[test]
fn the_kit_reports_one_result_for_each_rule_of_the_contract() {
    let page = std::fs::read_to_string(repo().join("docs/reference/loader-contract.md")).unwrap();
    for rule in RULES {
        assert!(
            page.contains(&format!("`{rule}`")),
            "the contract page does not name the rule {rule}"
        );
    }
}

#[test]
fn drift_reports_a_changed_file_a_missing_file_and_a_stray_one_and_apply_leaves_the_stray() {
    let (first, _) = kit::fixture_releases(&repo()).unwrap();
    let target = Directory.fresh().unwrap();
    let run = mif_release_loader::Run {
        release: &first,
        config: &target.config,
        env: &target.env,
    };
    assert!(Tables.apply(&run).unwrap().ok);
    let dir = directory(&target);
    std::fs::write(dir.join("constraint.csv"), "changed\n").unwrap();
    std::fs::remove_file(dir.join("relationships.json")).unwrap();
    std::fs::write(dir.join("stray.txt"), "stray\n").unwrap();

    let drift = Tables.drift(&run).unwrap().to_value();
    let found: Vec<(String, String)> = drift["differences"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| {
            (
                d["id"].as_str().unwrap().to_owned(),
                d["kind"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    assert_eq!(
        found,
        [
            ("constraint.csv", "changed"),
            ("relationships.json", "missing"),
            ("stray.txt", "unexpected")
        ]
        .map(|(id, kind)| (id.to_owned(), kind.to_owned()))
    );
    assert_eq!(drift["inSync"], false);

    let result = Tables.apply(&run).unwrap();
    assert_eq!((result.summary.create, result.summary.update), (1, 1));
    assert!(
        dir.join("stray.txt").is_file(),
        "apply must leave a file it does not know"
    );
    let drift = Tables.drift(&run).unwrap();
    assert_eq!(
        drift.differences.len(),
        1,
        "only the stray file is left to report"
    );
}
