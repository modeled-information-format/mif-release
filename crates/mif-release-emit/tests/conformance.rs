//! The output contract, held to the code.
//!
//! Every registered output is run through the conformance kit, and the
//! template module is run through it too: it must fail, and only on its
//! stubs.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use mif_release_core::output::name_of;
use mif_release_emit::kit::{Kit, RULES, run, unmet};
use mif_release_emit::outputs::template::Template;
use serde_json::{Value, json};

#[test]
fn interface_output_contract_every_fixture_output_is_registered() {
    let profile: Value = serde_norway::from_str(
        &std::fs::read_to_string(common::vault().join("release-profile.yaml")).unwrap(),
    )
    .unwrap();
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

#[test]
fn interface_output_contract_every_registered_output_passes_the_kit() {
    let model = common::fixture_model();
    let repository = common::repo();
    let mut failures = Vec::new();
    for output in mif_release_emit::registry().iter() {
        let name = name_of(output);
        let mapping = model
            .profile
            .outputs
            .get(&name)
            .cloned()
            .unwrap_or_else(|| json!({}));
        let kit = Kit {
            model: &model,
            mapping: &mapping,
            repository: &repository,
        };
        for result in run(output, &kit).into_iter().filter(|result| !result.ok) {
            failures.push(format!("{name}: rule {}: {}", result.rule, result.detail));
        }
    }
    assert!(
        failures.is_empty(),
        "interface output-contract 0.1.0: outputs do not meet the contract:\n{}",
        failures.join("\n")
    );
}

#[test]
fn the_kit_reports_one_result_for_each_rule_of_the_contract() {
    let page =
        std::fs::read_to_string(common::repo().join("docs/reference/output-contract.md")).unwrap();
    for rule in RULES {
        assert!(
            page.contains(&format!("`{rule}`")),
            "the contract page does not name the rule {rule}"
        );
    }
}

#[test]
fn the_template_fails_the_kit_only_on_its_stubs() {
    let model = common::fixture_model();
    let repository = common::repo();
    let mapping = json!({});
    let kit = Kit {
        model: &model,
        mapping: &mapping,
        repository: &repository,
    };
    let results = run(&Template, &kit);
    assert_eq!(
        unmet(&results),
        [
            "own-directory",
            "every-record",
            "carries-version",
            "passes-own-check",
            "documented"
        ],
        "{results:#?}"
    );
}

#[test]
fn every_reference_page_names_every_option_and_file_pattern() {
    let mut missing = Vec::new();
    for descriptor in mif_release_emit::registered_outputs() {
        let name = descriptor["name"].as_str().unwrap();
        let page = std::fs::read_to_string(
            common::repo().join(descriptor["referencePage"].as_str().unwrap()),
        )
        .unwrap_or_default();
        let options = descriptor["mapping"]["schema"]["properties"]
            .as_object()
            .unwrap()
            .keys()
            .cloned();
        let patterns = descriptor["writes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|file| format!("{name}/{}", file["pattern"].as_str().unwrap()));
        let version = format!(
            "Output version: {}",
            descriptor["version"].as_str().unwrap()
        );
        if !page.contains(&version) {
            missing.push(format!("{name}: {version}"));
        }
        missing.extend(
            options
                .chain(patterns)
                .filter(|term| !page.contains(&format!("`{term}`")))
                .map(|term| format!("{name}: {term}")),
        );
    }
    assert!(
        missing.is_empty(),
        "reference pages do not name: {missing:?}"
    );
}
