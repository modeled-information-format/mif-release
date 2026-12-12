//! Change classification on small, hand-made releases.
//!
//! The fixture history holds classification to most kinds of change through
//! the whole tool. These tests hold it to the kinds and rules the history
//! does not reach, on release indexes written out by hand.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;

use mif_release_core::changes::{ChangeList, classify};
use mif_release_core::consumers::Consumers;
use mif_release_core::index::Index;
use mif_release_core::profile::Profile;
use serde_json::{Value, json};

const CAPABILITY: &str = "00000000-0000-5000-8000-000000000001";
const RULE: &str = "00000000-0000-5000-8000-000000000002";

fn profile() -> Profile {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/vault/release-profile.yaml");
    Profile::load(&path).unwrap()
}

fn consumers() -> Consumers {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/vault/consumers.yaml");
    Consumers::load(&path).unwrap()
}

fn record(key: &str, entity_type: &str, notation: &str, status: &str, attributes: Value) -> Value {
    let mut record = json!({
        "key": key, "type": entity_type, "notation": notation, "earlierNotations": [],
        "name": attributes["name"], "status": status, "parent": null, "successors": [],
        "sha256": "0".repeat(64),
    });
    record["attributes"] = attributes;
    record
}

fn index(version: &str, capability_contract: &[&str], records: Vec<Value>) -> Index {
    let mut index = json!({
        "formatVersion": "0.2.0",
        "version": version,
        "types": {
            "business-capability": { "contract": capability_contract, "statusAttribute": "status", "parentAttribute": "parent_id" },
            "constraint": { "contract": ["name", "statements", "hardness", "status"], "statusAttribute": "status" },
        },
        "outputs": [{ "name": "tables", "version": "0.1.0" }, { "name": "policy", "version": "0.1.0" }],
        "relationships": [],
    });
    index["records"] = Value::Array(records);
    serde_json::from_value(index).unwrap()
}

fn compare(before: &Index, after: &Index) -> ChangeList {
    classify(Some(before), after, &profile(), &consumers(), None)
}

fn capability(attributes: Value) -> Value {
    record(
        CAPABILITY,
        "business-capability",
        "A.1",
        "accepted",
        attributes,
    )
}

fn kinds(list: &ChangeList) -> Vec<String> {
    list.changes
        .iter()
        .map(|change| change.kind.as_str())
        .collect()
}

#[test]
fn an_identical_release_has_no_changes_and_no_minimum_version() {
    let release = index("0.3.0", &["name"], vec![capability(json!({ "name": "A" }))]);
    let list = compare(&release, &release);
    assert_eq!(list.level, "none");
    assert!(list.changes.is_empty());
    assert_eq!(list.minimum_version, None);
}

#[test]
fn a_change_to_a_definition_is_redefined_and_names_the_consumers_that_depend_on_it() {
    let contract = ["name", "definition", "tier"];
    let before = index(
        "0.3.0",
        &contract,
        vec![capability(
            json!({ "name": "A", "definition": "old", "tier": "core" }),
        )],
    );
    let after = index(
        "0.0.0",
        &contract,
        vec![capability(
            json!({ "name": "A", "definition": "new", "tier": "core" }),
        )],
    );
    let list = compare(&before, &after);
    assert_eq!(kinds(&list), ["redefined"]);
    assert_eq!(
        list.changes[0].consumers,
        ["crew-assistant", "harbour-handbook"]
    );
    assert_eq!(list.level, "minor");
    assert_eq!(list.minimum_version.as_deref(), Some("0.4.0"));
}

#[test]
fn a_change_to_another_contract_attribute_is_attribute_changed() {
    let contract = ["name", "tier"];
    let before = index(
        "1.2.3",
        &contract,
        vec![capability(json!({ "name": "A", "tier": "core" }))],
    );
    let after = index(
        "0.0.0",
        &contract,
        vec![capability(json!({ "name": "A", "tier": "enabling" }))],
    );
    let list = compare(&before, &after);
    assert_eq!(kinds(&list), ["attribute-changed"]);
    assert_eq!(list.changes[0].consumers, ["harbour-handbook"]);
    assert_eq!(list.minimum_version.as_deref(), Some("1.3.0"));
}

#[test]
fn a_contract_attribute_that_keeps_its_values_under_another_name_is_renamed() {
    let before = index(
        "1.0.0",
        &["name", "tier"],
        vec![capability(json!({ "name": "A", "tier": "core" }))],
    );
    let after = index(
        "0.0.0",
        &["name", "band"],
        vec![capability(json!({ "name": "A", "band": "core" }))],
    );
    let list = compare(&before, &after);
    assert_eq!(kinds(&list), ["contract-attribute-renamed"]);
    assert_eq!(list.changes[0].consumers, ["harbour-handbook"]);
    assert!(list.breaking);
    assert_eq!(list.minimum_version.as_deref(), Some("2.0.0"));
}

#[test]
fn a_contract_attribute_replaced_by_one_with_other_values_is_removed_not_renamed() {
    let before = index(
        "1.0.0",
        &["name", "tier"],
        vec![capability(json!({ "name": "A", "tier": "core" }))],
    );
    let after = index(
        "0.0.0",
        &["name", "band"],
        vec![capability(json!({ "name": "A", "band": "wide" }))],
    );
    assert_eq!(
        kinds(&compare(&before, &after)),
        ["contract-attribute-removed"]
    );
}

#[test]
fn a_status_change_that_takes_a_record_from_a_consumer_is_major_for_it() {
    let rule = |status: &str| {
        record(
            RULE,
            "constraint",
            "C-1",
            status,
            json!({ "name": "R", "hardness": "hard" }),
        )
    };
    let before = index("0.5.0", &["name"], vec![rule("accepted")]);
    let after = index("0.0.0", &["name"], vec![rule("proposed")]);
    let list = compare(&before, &after);
    assert_eq!(kinds(&list), ["status-changed"]);
    // The handbook takes every status, so it loses nothing.
    assert_eq!(
        list.changes[0].consumers,
        ["crew-assistant", "policy-checks"]
    );
    assert!(list.breaking);
    // Below 1.0 a major change raises the minor number.
    assert_eq!(list.minimum_version.as_deref(), Some("0.6.0"));
}

#[test]
fn a_notation_change_alone_keeps_the_key_and_is_a_minor_change() {
    let before = index("0.5.0", &["name"], vec![capability(json!({ "name": "A" }))]);
    let after = index(
        "0.0.0",
        &["name"],
        vec![record(
            CAPABILITY,
            "business-capability",
            "B.7",
            "accepted",
            json!({ "name": "A" }),
        )],
    );
    let list = compare(&before, &after);
    assert_eq!(kinds(&list), ["attribute-changed"]);
    assert_eq!(list.changes[0].attribute.as_deref(), Some("entity_id"));
    assert!(list.refusals.is_empty());
}

#[test]
fn a_removed_record_a_reused_key_and_a_revived_record_are_refused() {
    let before = index(
        "0.5.0",
        &["name"],
        vec![
            capability(json!({ "name": "A" })),
            record(RULE, "constraint", "C-1", "retired", json!({ "name": "R" })),
        ],
    );
    let removed = index(
        "0.0.0",
        &["name"],
        vec![record(
            RULE,
            "constraint",
            "C-1",
            "retired",
            json!({ "name": "R" }),
        )],
    );
    let list = compare(&before, &removed);
    assert_eq!(
        list.refusals.iter().map(|r| r.kind).collect::<Vec<_>>(),
        ["record-removed"]
    );
    assert_eq!(list.minimum_version, None);

    let reused = index(
        "0.0.0",
        &["name"],
        vec![
            record(
                CAPABILITY,
                "constraint",
                "C-9",
                "accepted",
                json!({ "name": "A" }),
            ),
            record(
                RULE,
                "constraint",
                "C-1",
                "accepted",
                json!({ "name": "R" }),
            ),
        ],
    );
    let list = compare(&before, &reused);
    assert_eq!(
        list.refusals.iter().map(|r| r.kind).collect::<Vec<_>>(),
        ["key-reused", "key-reused"]
    );
}

#[test]
fn an_output_that_leaves_or_changes_shape_is_major_and_names_its_readers() {
    let before = index("1.0.0", &["name"], vec![capability(json!({ "name": "A" }))]);
    let mut after = before.clone();
    after.outputs.retain(|output| output.name != "policy");
    after.outputs[0].version = "0.2.0".to_owned();
    let list = compare(&before, &after);
    assert_eq!(kinds(&list), ["output-removed", "output-reshaped"]);
    assert_eq!(list.changes[0].consumers, ["policy-checks"]);
    assert_eq!(
        list.changes[1].consumers,
        ["harbour-handbook", "planning-workbook"]
    );
    assert!(list.breaking);
}

#[test]
fn a_profile_may_raise_a_level_and_the_raised_level_is_used() {
    let mut profile = profile();
    profile.change_rules.levels.insert(
        mif_release_core::profile::ChangeKind::RecordAdded,
        mif_release_core::profile::Level::Major,
    );
    let before = index("1.0.0", &["name"], vec![]);
    let after = index("0.0.0", &["name"], vec![capability(json!({ "name": "A" }))]);
    let list = classify(Some(&before), &after, &profile, &consumers(), None);
    assert_eq!(kinds(&list), ["record-added"]);
    assert!(list.breaking);
}
