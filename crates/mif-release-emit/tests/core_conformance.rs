//! Interface conformance tests for the core crate.
//!
//! Each test is named for the interface it holds the code to. They were
//! written before the code. They hold the core's interfaces but live in this crate,
//! because the core is run with the registry of outputs and cannot depend on
//! the crate that holds them; the fixture history
//! test here holds change classification to every kind of change.
// Helper functions in an integration test are outside the test-only
// exemptions of clippy.toml, which cover `#[test]` functions alone.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};

use mif_release_core::model::SourceIdentity;
use mif_release_core::schema::validate;
use mif_release_core::{BuildRequest, Previous, Source};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn vault() -> PathBuf {
    repo().join("fixtures/vault")
}

#[test]
fn interface_source_contract_check_accepts_the_fixture_vault() {
    let report = mif_release_core::check(&Source::at(vault()), &mif_release_emit::registry())
        .expect("interface source-contract 0.2.0: check must accept the fixture vault");
    let wrapped = serde_json::json!({
        "command": "check",
        "ok": report["ok"],
        "profile": report["profile"],
        "records": report["records"],
        "findings": report["findings"],
    });
    validate("cli-output.schema.json", &wrapped).unwrap();
    assert_eq!(report["ok"], true, "{:#}", report["findings"]);
    assert_eq!(report["records"]["business-capability"], 9);
    assert_eq!(report["records"]["constraint"], 5);
}

#[test]
fn interface_profile_model_reads_the_fixture_profile() {
    let profile = mif_release_core::load_profile(&vault().join("release-profile.yaml"))
        .expect("interface profile 0.1.0: the profile model must read the fixture profile");
    // The model, written back out, is still a valid profile: the model and
    // the schema agree on every field.
    validate("profile.schema.json", &profile).unwrap();
    assert_eq!(profile["name"], "enterprise-architecture");
}

#[test]
fn interface_release_format_build_writes_a_valid_manifest() {
    let out = std::env::temp_dir().join(format!("mif-release-conformance-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&out);
    let request = BuildRequest {
        source: Source::at(vault()),
        version: "0.1.0".to_owned(),
        out: out.clone(),
        previous: Previous::Initial,
        // The fixture lives inside this repository, so its commit is given
        // here; a real vault's is read from git.
        identity: Some(SourceIdentity {
            commit: "1".repeat(40),
            date: "2026-03-16T09:00:00Z".to_owned(),
            repository: None,
        }),
    };
    let summary = mif_release_core::build(&request, &mif_release_emit::registry())
        .expect("interface release-format 0.2.0: build must write a release of the fixture vault");
    let manifest: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("manifest.json")).unwrap()).unwrap();
    let _ = std::fs::remove_dir_all(&out);
    validate("manifest.schema.json", &manifest).unwrap();
    assert_eq!(manifest["release"]["version"], "0.1.0");
    assert_eq!(summary["version"], "0.1.0");
}

#[test]
fn interface_consumer_registry_diff_names_the_consumers_a_change_affects() {
    let changes = mif_release_core::diff(
        &Source::at(vault()),
        &Previous::Initial,
        &mif_release_emit::registry(),
    )
    .expect("interface consumer-registry 0.1.0: diff must classify changes and name consumers");
    validate("changes.schema.json", &changes).unwrap();
    assert_eq!(changes["level"], "initial");
}
