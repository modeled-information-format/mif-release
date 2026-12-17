//! Interface conformance test for the command line.
//!
//! Written before the code. It fails until the binary's `describe` command
//! prints the seven interfaces as the command line interface defines.
// Helper functions in an integration test are outside the test-only
// exemptions of clippy.toml, which cover `#[test]` functions alone.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::process::Command;

use serde_json::Value;

#[test]
fn interface_command_line_describe_prints_the_seven_interfaces() {
    let output = Command::new(env!("CARGO_BIN_EXE_mif-release"))
        .args(["describe", "--format", "json"])
        // Not the settings of whoever runs the tests.
        .env("XDG_CONFIG_HOME", env!("CARGO_MANIFEST_DIR"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "interface command-line 0.2.0: describe must exit 0; it exited {:?} with {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr).trim()
    );
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    mif_release_core::schema::validate("cli-output.schema.json", &document).unwrap();
    assert_eq!(document["interfaces"].as_array().unwrap().len(), 7);
}

#[test]
fn interface_loader_contract_every_fixture_loader_is_known() {
    let registry = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/vault/consumers.yaml");
    let registry: Value =
        serde_norway::from_str(&std::fs::read_to_string(registry).unwrap()).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_mif-release"))
        .args(["describe", "--format", "json"])
        // Not the settings of whoever runs the tests.
        .env("XDG_CONFIG_HOME", env!("CARGO_MANIFEST_DIR"))
        .output()
        .unwrap();
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    let known: Vec<&str> = document["loaders"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|description| description["loader"]["name"].as_str())
        .collect();
    let mut missing: Vec<&str> = registry["consumers"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|consumer| consumer["loader"].as_str())
        .filter(|name| !known.contains(name))
        .collect();
    missing.sort_unstable();
    missing.dedup();
    assert!(
        missing.is_empty(),
        "interface loader-contract 0.1.0: loaders the fixture registry names are not known: {missing:?}"
    );
}

#[test]
fn every_loader_has_a_valid_description_and_a_reference_page_that_names_its_fields() {
    let output = Command::new(env!("CARGO_BIN_EXE_mif-release"))
        .args(["describe", "--format", "json"])
        // Not the settings of whoever runs the tests.
        .env("XDG_CONFIG_HOME", env!("CARGO_MANIFEST_DIR"))
        .output()
        .unwrap();
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut missing = Vec::new();
    for description in document["loaders"].as_array().unwrap() {
        mif_release_core::schema::validate("loader-documents.schema.json", description).unwrap();
        let name = description["loader"]["name"].as_str().unwrap();
        let page = std::fs::read_to_string(repo.join(format!("docs/reference/loaders/{name}.md")))
            .unwrap_or_default();
        let version = format!(
            "Loader version: {}",
            description["loader"]["version"].as_str().unwrap()
        );
        if !page.contains(&version) {
            missing.push(format!("{name}: {version}"));
        }
        let fields = description["configuration"]["properties"]
            .as_object()
            .into_iter()
            .flat_map(|fields| fields.keys().cloned());
        let variables = description["environment"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|v| v["name"].as_str().map(str::to_owned));
        missing.extend(
            fields
                .chain(variables)
                .filter(|term| !page.contains(&format!("`{term}`")))
                .map(|term| format!("{name}: {term}")),
        );
    }
    assert!(
        missing.is_empty(),
        "loader reference pages do not name: {missing:?}"
    );
}
