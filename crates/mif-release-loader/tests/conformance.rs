//! Interface conformance test for the loader contract.
//!
//! Written before the code. It fails until every loader the fixture consumer
//! registry names is known; from the loader kit stage on, the kit itself
//! takes over the rule-by-rule checks.
// Helper functions in an integration test are outside the test-only
// exemptions of clippy.toml, which cover `#[test]` functions alone.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;

use serde_json::Value;

#[test]
fn interface_loader_contract_every_fixture_loader_is_known() {
    let registry =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/vault/consumers.yaml");
    let registry: Value =
        serde_norway::from_str(&std::fs::read_to_string(registry).unwrap()).unwrap();
    let known: Vec<String> = mif_release_loader::known_loaders()
        .iter()
        .map(|description| {
            description["loader"]["name"]
                .as_str()
                .unwrap_or_default()
                .to_owned()
        })
        .collect();
    let mut missing: Vec<&str> = registry["consumers"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|consumer| consumer["loader"].as_str())
        .filter(|name| !known.iter().any(|k| k == name))
        .collect();
    missing.sort_unstable();
    missing.dedup();
    assert!(
        missing.is_empty(),
        "interface loader-contract 0.1.0: loaders the fixture registry names are not known: {missing:?}"
    );
}
