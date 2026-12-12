//! Interface conformance test for the output contract.
//!
//! Written before the code. It fails until every output the fixture profile
//! asks for is registered; from the output kit stage on, the kit itself takes
//! over the rule-by-rule checks.
// Helper functions in an integration test are outside the test-only
// exemptions of clippy.toml, which cover `#[test]` functions alone.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;

use serde_json::Value;

#[test]
fn interface_output_contract_every_fixture_output_is_registered() {
    let profile =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/vault/release-profile.yaml");
    let profile: Value =
        serde_norway::from_str(&std::fs::read_to_string(profile).unwrap()).unwrap();
    let registered: Vec<String> = mif_release_emit::registered_outputs()
        .iter()
        .map(|descriptor| descriptor["name"].as_str().unwrap_or_default().to_owned())
        .collect();
    let missing: Vec<&String> = profile["outputs"]
        .as_object()
        .unwrap()
        .keys()
        .filter(|name| !registered.contains(name))
        .collect();
    assert!(
        missing.is_empty(),
        "interface output-contract 0.1.0: outputs the fixture profile asks for are not registered: {missing:?}"
    );
}
