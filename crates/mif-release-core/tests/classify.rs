//! Change classification on small, hand-made releases.
//!
//! The fixture history holds classification to most kinds of change through
//! the whole tool. These tests hold it to the kinds and rules the history
//! does not reach, on release indexes written out by hand.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;

use mif_release_core::changes::{ChangeList, classify, markdown};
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
        "formatVersion": "0.3.0",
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
        ["contract-attribute-removed", "contract-attribute-added"]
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

const OTHER: &str = "00000000-0000-5000-8000-000000000003";

/// The registry with one more consumer, `reader`, that depends on `on`.
fn with_reader(on: &Value) -> Consumers {
    let mut registry = consumers();
    registry.consumers.push(
        serde_json::from_value(json!({
            "name": "reader", "owner": "A role", "reads": ["tables"], "dependsOn": on,
        }))
        .unwrap(),
    );
    registry
}

fn rule(status: &str, attributes: Value) -> Value {
    record(RULE, "constraint", "C-1", status, attributes)
}

/// The fixture profile with these attributes added to both contracts and the
/// `constrains` rule made binding or not.
fn profile_with(added: &[&str], binding: bool) -> Profile {
    let mut profile = profile();
    for shape in profile.types.values_mut() {
        shape.contract.extend(added.iter().map(|a| (*a).to_owned()));
    }
    profile.relationships[0].binding = binding;
    profile
}

#[test]
fn a_contract_attribute_compared_as_structure_is_reported_when_nothing_else_states_it() {
    let profile = profile_with(&["scope", "former_ids", "successors"], false);
    let registry = with_reader(&json!({ "values": { "constraint": ["scope"] } }));
    let release = |attribute: &str, value: &str| {
        index(
            "1.0.0",
            &["name"],
            vec![rule("accepted", json!({ "name": "R", attribute: [value] }))],
        )
    };
    for attribute in ["scope", "former_ids", "successors"] {
        let (before, after) = (release(attribute, "A.1"), release(attribute, "A.2"));
        let list = classify(Some(&before), &after, &profile, &registry, None);
        assert_eq!(kinds(&list), ["attribute-changed"], "{attribute}");
        assert_eq!(list.changes[0].attribute.as_deref(), Some(attribute));
        let level = if attribute == "scope" {
            "major"
        } else {
            "minor"
        };
        assert_eq!(list.level, level, "{attribute}");
    }
}

#[test]
fn a_change_another_change_states_is_reported_once() {
    let profile = profile_with(&["scope", "successors"], true);
    let registry = with_reader(&json!({ "values": { "constraint": ["scope"] } }));
    let bound = |to: &str, scope: &str| {
        let mut release = index(
            "1.0.0",
            &["name"],
            vec![
                rule("accepted", json!({ "name": "R", "scope": [scope] })),
                capability(json!({ "name": "A" })),
                record(
                    OTHER,
                    "business-capability",
                    "A.2",
                    "accepted",
                    json!({ "name": "B" }),
                ),
            ],
        );
        release.relationships = serde_json::from_value(json!([
            { "type": "constrains", "from": RULE, "to": to, "binding": true }
        ]))
        .unwrap();
        release
    };
    let list = classify(
        Some(&bound(CAPABILITY, "A.1")),
        &bound(OTHER, "A.2"),
        &profile,
        &registry,
        None,
    );
    assert_eq!(kinds(&list), ["binding-added", "binding-removed"]);
    // A consumer that lists the attribute is named, as one that lists the
    // relationship is.
    assert_eq!(list.changes[0].consumers, ["policy-checks", "reader"]);
    assert_eq!(list.level, "major");
    // The same binding under the target's new notation is not one.
    let list = classify(
        Some(&bound(CAPABILITY, "A.1")),
        &bound(CAPABILITY, "A.2"),
        &profile,
        &registry,
        None,
    );
    assert_eq!(kinds(&list), ["attribute-changed"]);

    let retired = |status: &str, successors: Value| {
        index(
            "1.0.0",
            &["name"],
            vec![rule(
                status,
                json!({ "name": "R", "successors": successors }),
            )],
        )
    };
    let list = classify(
        Some(&retired("accepted", json!(null))),
        &retired("retired", json!(["C-2"])),
        &profile,
        &registry,
        None,
    );
    assert_eq!(kinds(&list), ["retired"]);
}

#[test]
fn a_move_that_changes_the_notation_is_matched_on_both() {
    let registry = with_reader(&json!({ "values": { "business-capability": ["entity_id"] } }));
    let placed = |notation: &str, parent: &str| {
        let mut record = record(
            CAPABILITY,
            "business-capability",
            notation,
            "accepted",
            json!({ "name": "A" }),
        );
        record["parent"] = json!(parent);
        index("1.0.0", &["name"], vec![record])
    };
    let before = placed("A.1", RULE);
    let moved = |notation: &str| {
        let after = placed(notation, OTHER);
        classify(Some(&before), &after, &profile(), &registry, None)
    };
    let list = moved("B.1");
    assert_eq!(kinds(&list), ["moved"]);
    assert_eq!(list.changes[0].consumers, ["planning-workbook", "reader"]);
    assert_eq!(list.level, "major");
    let list = moved("A.1");
    assert_eq!(list.changes[0].consumers, ["planning-workbook"]);
    assert_eq!(list.level, "minor");
}

#[test]
fn a_merge_of_two_types_names_the_consumers_of_each() {
    let retired = |status: &str| {
        let into = record(
            OTHER,
            "constraint",
            "C-2",
            "accepted",
            json!({ "name": "S" }),
        );
        let mut records = vec![
            record(
                CAPABILITY,
                "business-capability",
                "A.1",
                status,
                json!({ "name": "A" }),
            ),
            rule(status, json!({ "name": "R" })),
            into,
        ];
        if status == "retired" {
            for record in &mut records[..2] {
                record["successors"] = json!([OTHER]);
            }
        }
        index("1.0.0", &["name"], records)
    };
    let mut registry = with_reader(&json!({ "attributes": { "constraint": ["name"] } }));
    registry.consumers.push(
        serde_json::from_value(json!({
            "name": "atlas", "owner": "A role", "reads": ["tables"],
            "dependsOn": { "attributes": { "business-capability": ["name"] } },
        }))
        .unwrap(),
    );
    let list = classify(
        Some(&retired("accepted")),
        &retired("retired"),
        &profile(),
        &registry,
        None,
    );
    assert_eq!(kinds(&list), ["merged"]);
    for name in ["atlas", "reader"] {
        let named = &list.changes[0].consumers;
        assert!(named.iter().any(|n| n == name), "{name}: {named:?}");
    }
}

#[test]
fn one_new_attribute_takes_the_place_of_one_old_one() {
    let before = index(
        "1.0.0",
        &["name", "tier", "level"],
        vec![capability(
            json!({ "name": "A", "tier": "1", "level": "1" }),
        )],
    );
    let after = index(
        "0.0.0",
        &["name", "band"],
        vec![capability(json!({ "name": "A", "band": "1" }))],
    );
    let mut found = kinds(&compare(&before, &after));
    found.sort();
    assert_eq!(
        found,
        ["contract-attribute-removed", "contract-attribute-renamed"]
    );
}

#[test]
fn a_value_of_several_lines_stays_in_its_table_row() {
    let release = |text: &str| {
        index(
            "1.0.0",
            &["name", "definition"],
            vec![capability(json!({ "name": "A", "definition": text }))],
        )
    };
    let list = compare(&release("one"), &release("two |\r\n\n  three\n"));
    let text = markdown(&list);
    let row = text
        .lines()
        .find(|line| line.starts_with("| redefined"))
        .unwrap();
    assert!(row.contains("two \\| three"), "{row}");
    assert!(row.ends_with('|'), "{row}");
}

#[test]
fn what_enters_the_contract_or_the_release_is_reported() {
    let record = |attributes: Value| vec![capability(attributes)];
    let mut before = index("1.0.0", &["name"], record(json!({ "name": "A" })));
    let mut after = index(
        "0.0.0",
        &["name", "tier"],
        record(json!({ "name": "A", "tier": "1" })),
    );
    before.outputs.retain(|output| output.name != "tables");
    after.outputs.retain(|output| output.name == "tables");
    before.outputs.clear();
    let list = compare(&before, &after);
    assert_eq!(kinds(&list), ["contract-attribute-added", "output-added"]);
    assert_eq!(list.level, "minor");
    assert_eq!(list.changes[0].attribute.as_deref(), Some("tier"));
    assert_eq!(
        list.changes[0].entity_type.as_deref(),
        Some("business-capability")
    );
    // The new name of an old attribute has not entered beside it.
    before.types = index("1.0.0", &["name", "band"], Vec::new()).types;
    before.records[0]
        .attributes
        .insert("band".to_owned(), json!("1"));
    before.outputs = after.outputs.clone();
    assert_eq!(
        kinds(&compare(&before, &after)),
        ["contract-attribute-renamed"]
    );
}

#[test]
fn a_mapping_that_changed_reshapes_its_output() {
    let release = |mapping: Option<&str>| {
        let mut release = index("1.0.0", &["name"], Vec::new());
        release.outputs.retain(|output| output.name == "tables");
        release.outputs[0].mapping_sha256 = mapping.map(str::to_owned);
        release
    };
    let list = compare(&release(Some("a")), &release(Some("b")));
    assert_eq!(kinds(&list), ["output-reshaped"]);
    assert_eq!(list.level, "major");
    assert!(!list.changes[0].consumers.is_empty());
    let same = compare(&release(Some("a")), &release(Some("a")));
    assert_eq!(kinds(&same), Vec::<String>::new());
    // A release of an earlier format does not hold the checksum.
    let earlier = compare(&release(None), &release(Some("b")));
    assert_eq!(kinds(&earlier), Vec::<String>::new());
}

#[test]
fn a_binding_belongs_to_the_rule_that_ends_at_its_type() {
    let mut profile = profile_with(&["scope", "apps"], true);
    let mut other = profile.relationships[0].clone();
    "constraint".clone_into(&mut other.to);
    other.source.attribute = Some("apps".to_owned());
    profile.relationships.push(other);
    let registry = with_reader(&json!({ "values": { "constraint": ["apps"] } }));
    let release = |to: &str, scope: &str| {
        let mut release = index(
            "1.0.0",
            &["name"],
            vec![
                rule(
                    "accepted",
                    json!({ "name": "R", "scope": scope, "apps": to }),
                ),
                record(
                    OTHER,
                    "constraint",
                    "C-2",
                    "accepted",
                    json!({ "name": "S" }),
                ),
                record(
                    "00000000-0000-5000-8000-000000000004",
                    "constraint",
                    "C-3",
                    "accepted",
                    json!({ "name": "T" }),
                ),
            ],
        );
        release.relationships = serde_json::from_value(json!([
            { "type": "constrains", "from": RULE, "to": to, "binding": true }
        ]))
        .unwrap();
        release
    };
    let list = classify(
        Some(&release(OTHER, "A.1")),
        &release("00000000-0000-5000-8000-000000000004", "A.2"),
        &profile,
        &registry,
        None,
    );
    // `apps` is stated by the bindings; `scope`, whose rule ends at another
    // type, is not.
    assert_eq!(
        kinds(&list),
        ["attribute-changed", "binding-added", "binding-removed"]
    );
    assert_eq!(list.changes[0].attribute.as_deref(), Some("scope"));
    for change in &list.changes[1..] {
        assert!(change.consumers.iter().any(|name| name == "reader"));
        assert!(change.breaking);
    }
}

#[test]
fn a_successor_keeps_the_correction_of_its_own() {
    let release = |status: &str, sha: &str| {
        let mut old = rule(status, json!({ "name": "R" }));
        if status == "retired" {
            old["successors"] = json!([OTHER]);
        }
        let mut new = record(
            OTHER,
            "constraint",
            "C-2",
            "accepted",
            json!({ "name": "S" }),
        );
        new["sha256"] = json!(sha.repeat(64));
        index("1.0.0", &["name"], vec![old, new])
    };
    let mut found = kinds(&compare(
        &release("accepted", "a"),
        &release("retired", "b"),
    ));
    found.sort();
    assert_eq!(found, ["correction", "retired"]);
}

#[test]
fn a_new_notation_and_the_list_that_keeps_the_old_one_are_one_change() {
    let contract = ["name", "former_ids"];
    let at = |notation: &str, earlier: &[&str]| {
        let mut record = capability(json!({ "name": "A", "former_ids": earlier }));
        record["notation"] = json!(notation);
        record["earlierNotations"] = json!(earlier);
        index("0.3.0", &contract, vec![record])
    };
    let mut profile = profile();
    let shape = profile.types.get_mut("business-capability").unwrap();
    assert_eq!(shape.earlier_attribute(), Some("former_ids"));
    shape.contract.push("former_ids".to_owned());
    let compare =
        |before: &Index, after: &Index| classify(Some(before), after, &profile, &consumers(), None);
    let kept = compare(&at("A.1", &[]), &at("A.2", &["A.1"]));
    assert_eq!(kinds(&kept), ["attribute-changed"]);
    assert_eq!(kept.changes[0].attribute.as_deref(), Some("entity_id"));
    // Another entry in the list is a change that nothing else states.
    let more = compare(&at("A.1", &[]), &at("A.2", &["A.1", "A.0"]));
    assert_eq!(kinds(&more), ["attribute-changed", "attribute-changed"]);
}

#[test]
fn a_relationship_that_does_not_bind_and_leaves_the_release_is_a_correction() {
    let release = |held: bool| {
        let mut index = index("0.3.0", &["name"], vec![capability(json!({ "name": "A" }))]);
        if held {
            let one =
                json!({ "type": "supports", "from": CAPABILITY, "to": RULE, "binding": false });
            index.relationships = vec![serde_json::from_value(one).unwrap()];
        }
        index
    };
    assert_eq!(
        kinds(&compare(&release(true), &release(false))),
        ["correction"]
    );
    assert_eq!(
        kinds(&compare(&release(true), &release(true))),
        Vec::<String>::new()
    );
}

#[test]
fn a_backslash_before_a_bar_does_not_break_the_table() {
    let of = |name: &str| {
        index(
            "0.3.0",
            &["name"],
            vec![capability(json!({ "name": name }))],
        )
    };
    let text = markdown(&compare(&of("A"), &of("B\\|C")));
    assert!(text.contains(r"B\\\|C"), "{text}");
}

/// A release in which every field of the index holds something.
fn full() -> Value {
    let mut child = capability(json!({ "name": "A", "tier": "core" }));
    child["earlierNotations"] = json!(["A.0"]);
    child["parent"] = json!(PARENT);
    let mut retired = record(RULE, "constraint", "C.1", "retired", json!({ "name": "R" }));
    retired["successors"] = json!([OTHER]);
    let parent = record(
        PARENT,
        "business-capability",
        "P.1",
        "accepted",
        json!({ "name": "P" }),
    );
    let other = record(
        OTHER,
        "constraint",
        "C.2",
        "accepted",
        json!({ "name": "O" }),
    );
    let release = index(
        "0.3.0",
        &["name", "tier"],
        vec![child, retired, parent, other],
    );
    let mut release = serde_json::to_value(release).unwrap();
    release["outputs"][0]["mappingSha256"] = json!("a");
    release["relationships"] = json!([
        { "type": "constrains", "from": OTHER, "to": CAPABILITY, "binding": true },
        { "type": "supports", "from": CAPABILITY, "to": PARENT, "binding": false },
    ]);
    release
}

const PARENT: &str = "00000000-0000-5000-8000-000000000004";

/// Every place in `value` that holds no other value, as a JSON pointer. An
/// empty list and an empty object hold none.
fn leaves(value: &Value, at: &str, into: &mut Vec<String>) {
    match value {
        Value::Object(members) => {
            for (name, member) in members {
                leaves(member, &format!("{at}/{name}"), into);
            }
        },
        Value::Array(items) => {
            for (place, item) in items.iter().enumerate() {
                leaves(item, &format!("{at}/{place}"), into);
            }
        },
        _ => into.push(at.to_owned()),
    }
}

/// Alters each field of the index in turn. Whatever a release holds, a
/// difference in it is reported, but for the fields named here, which
/// `version-rules.md` lists under "What is not compared".
#[test]
fn a_difference_in_any_field_of_the_index_is_reported() {
    let before = full();
    let mut places = Vec::new();
    leaves(&before, "", &mut places);
    let mut silent = Vec::new();
    for place in &places {
        let mut after = before.clone();
        let held = after.pointer_mut(place).unwrap();
        *held = match (place.rsplit('/').next().unwrap(), &*held) {
            ("status", Value::String(status)) if status == "accepted" => json!("retiring"),
            ("status", _) => json!("accepted"),
            ("version", _) => json!("0.9.0"),
            (_, Value::Bool(flag)) => json!(!flag),
            (_, Value::String(text)) => json!(format!("{text}x")),
            (_, _) => json!("x"),
        };
        let (before, after) = (
            serde_json::from_value(before.clone()).unwrap(),
            serde_json::from_value(after).unwrap(),
        );
        let list = compare(&before, &after);
        if list.changes.is_empty() && list.refusals.is_empty() {
            silent.push(place.as_str());
        }
    }
    assert!(places.len() > 40, "{places:?}");
    assert_eq!(
        silent,
        [
            "/formatVersion",
            "/version",
            "/types/business-capability/statusAttribute",
            "/types/business-capability/parentAttribute",
            "/types/constraint/statusAttribute",
        ]
    );
}
