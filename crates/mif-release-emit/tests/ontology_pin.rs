//! The ontology pin of a record: a version number or the word `latest`
//! (source contract 0.2.0, MIF 1.5.0).
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::path::Path;

use mif_release_core::{BuildRequest, Previous, Source};
use serde_json::Value;

const PINNED: &str = "  version: \"0.4.0\"\n";

/// Rewrites the ontology pin's version in every record under `dir`.
fn repin(dir: &Path, version: &str) -> usize {
    let mut changed = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            changed += repin(&path, version);
        } else if path.extension().is_some_and(|e| e == "md") {
            let text = std::fs::read_to_string(&path).unwrap();
            if text.contains(PINNED) {
                let pinned = format!("  version: {version}\n");
                std::fs::write(&path, text.replacen(PINNED, &pinned, 1)).unwrap();
                changed += 1;
            }
        }
    }
    changed
}

/// A copy of the fixture vault whose records pin the ontology at `version`.
fn vault_pinned_at(name: &str, version: &str) -> std::path::PathBuf {
    let vault = common::scratch(name);
    common::copy_tree(&common::vault(), &vault);
    assert_eq!(repin(&vault.join("records"), version), 14);
    vault
}

fn check(vault: &Path) -> Value {
    mif_release_core::check(&Source::at(vault), &mif_release_emit::registry()).unwrap()
}

fn manifest_of(vault: &Path, name: &str) -> (Value, String) {
    let out = common::scratch(name);
    std::fs::remove_dir_all(&out).unwrap();
    let request = BuildRequest {
        source: Source::at(vault),
        version: "0.1.0".to_owned(),
        out: out.clone(),
        previous: Previous::Initial,
        identity: Some(common::fixture_identity()),
    };
    mif_release_core::build(&request, &mif_release_emit::registry()).unwrap();
    let text = std::fs::read_to_string(out.join("manifest.json")).unwrap();
    let _ = std::fs::remove_dir_all(&out);
    (serde_json::from_str(&text).unwrap(), text)
}

#[test]
fn records_that_say_latest_pass_check() {
    let vault = vault_pinned_at("pin-latest-check", "latest");
    let report = check(&vault);
    let _ = std::fs::remove_dir_all(&vault);
    assert_eq!(report["ok"], true, "{:#}", report["findings"]);
    assert_eq!(report["records"]["business-capability"], 9);
    assert_eq!(report["records"]["constraint"], 5);
}

#[test]
fn a_release_of_records_that_say_latest_records_the_exact_version_and_is_the_same_release() {
    let vault = vault_pinned_at("pin-latest-build", "latest");
    let (manifest, text) = manifest_of(&vault, "pin-latest-out");
    let _ = std::fs::remove_dir_all(&vault);
    let (_, pinned) = manifest_of(&common::vault(), "pin-number-out");
    assert_eq!(manifest["ontology"]["id"], "enterprise-architecture");
    assert_eq!(manifest["ontology"]["version"], "0.4.0");
    assert_eq!(
        text, pinned,
        "the manifest, with every file's digest, must not differ"
    );
}

#[test]
fn a_version_number_the_profile_does_not_accept_is_still_refused() {
    let vault = vault_pinned_at("pin-rejected", "\"9.9.9\"");
    let report = check(&vault);
    let _ = std::fs::remove_dir_all(&vault);
    assert_eq!(report["ok"], false);
    let findings = report["findings"].as_array().unwrap();
    assert_eq!(findings.len(), 14, "{findings:#?}");
    for finding in findings {
        assert!(
            finding["type"].as_str().unwrap().contains("ontology-pin"),
            "{finding:#}"
        );
        assert!(
            finding["detail"].as_str().unwrap().contains("9.9.9"),
            "{finding:#}"
        );
    }
}

#[test]
fn any_other_word_is_not_a_valid_document() {
    let vault = vault_pinned_at("pin-word", "newest");
    let report = check(&vault);
    let _ = std::fs::remove_dir_all(&vault);
    assert_eq!(report["ok"], false);
    let findings = report["findings"].as_array().unwrap();
    assert!(!findings.is_empty());
    assert!(
        findings
            .iter()
            .any(|f| f.to_string().contains("ontology") && f.to_string().contains("version")),
        "{findings:#?}"
    );
}
