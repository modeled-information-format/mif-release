//! The `knowledge` output's failures and its check, on models and releases
//! made wrong on purpose.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use mif_problem::ToProblem;
use mif_release_core::output::Output;
use mif_release_emit::outputs::knowledge::Knowledge;
use serde_json::{Value, json};

const CAPABILITY: &str = "business-capability";

fn mapping() -> Value {
    json!({ "metadata": { CAPABILITY: ["definition", "bound"] } })
}

/// The problem `emit` fails with once the first capability's `definition`
/// is replaced by `value`.
fn problem_for(value: Value) -> (String, mif_problem::ProblemDetails) {
    let mut model = common::fixture_model();
    let record = model
        .records
        .iter_mut()
        .find(|record| record.entity_type == CAPABILITY)
        .unwrap();
    record.attributes.insert("definition".to_owned(), value);
    let key = record.key.clone();
    (
        key,
        Knowledge.emit(&model, &mapping()).unwrap_err().to_problem(),
    )
}

#[test]
fn a_value_past_a_documented_limit_fails_with_a_problem_naming_the_record_and_attribute() {
    for value in [
        json!("x".repeat(2049)),
        json!(vec!["x"; 11]),
        json!({ "nested": true }),
        json!([1, 2]),
    ] {
        let (key, problem) = problem_for(value.clone());
        assert_eq!(problem.exit_code, Some(4), "{value}");
        for term in ["knowledge", key.as_str(), "definition"] {
            assert!(
                problem.detail.contains(term),
                "{value}: the problem does not name {term}: {}",
                problem.detail
            );
        }
    }
}

#[test]
fn values_at_the_limits_are_carried() {
    let mut model = common::fixture_model();
    let record = model
        .records
        .iter_mut()
        .find(|record| record.entity_type == CAPABILITY)
        .unwrap();
    record
        .attributes
        .insert("definition".to_owned(), json!("x".repeat(2048)));
    let key = record.key.clone();
    let files = Knowledge.emit(&model, &mapping()).unwrap();
    let metadata = files
        .iter()
        .find(|file| file.path == format!("{key}.md.metadata.json"))
        .unwrap();
    let metadata: Value = serde_json::from_slice(&metadata.bytes).unwrap();
    assert_eq!(
        metadata["metadataAttributes"]["definition"]
            .as_str()
            .unwrap()
            .len(),
        2048
    );
}

#[test]
fn a_metadata_file_over_the_size_limit_fails_and_names_the_record() {
    let mut model = common::fixture_model();
    // Six attributes of 2000 characters each pass the value limit and
    // together pass the file limit.
    let names: Vec<String> = model
        .profile
        .contract(CAPABILITY)
        .iter()
        .take(6)
        .cloned()
        .collect();
    assert_eq!(
        names.len(),
        6,
        "the fixture contract is too small for this test"
    );
    let record = model
        .records
        .iter_mut()
        .find(|record| record.entity_type == CAPABILITY)
        .unwrap();
    for name in &names {
        record
            .attributes
            .insert(name.clone(), json!("x".repeat(2000)));
    }
    let key = record.key.clone();
    let problem = Knowledge
        .emit(&model, &json!({ "metadata": { CAPABILITY: names } }))
        .unwrap_err()
        .to_problem();
    assert!(
        problem.detail.contains(&key) && problem.detail.contains("10240"),
        "{}",
        problem.detail
    );
}

#[test]
fn a_built_in_attribute_named_in_the_mapping_is_refused() {
    let model = common::fixture_model();
    let problem = Knowledge
        .emit(&model, &json!({ "metadata": { CAPABILITY: ["sha256"] } }))
        .unwrap_err()
        .to_problem();
    assert!(problem.detail.contains("knowledge"), "{}", problem.detail);
}

#[test]
fn a_document_does_not_repeat_the_name_its_body_opens_with() {
    let model = common::fixture_model();
    for file in Knowledge.emit(&model, &json!({})).unwrap() {
        let text = String::from_utf8(file.bytes).unwrap();
        assert!(
            text.matches("\n# ").count() == 0,
            "{}: a second level-one heading\n{text}",
            file.path
        );
    }
}

#[test]
fn verify_reports_a_changed_document_a_missing_file_and_a_stray_one() {
    let out = common::scratch("knowledge-verify");
    common::build_fixture(&out);
    let directory = out.join("knowledge");
    let mut documents: Vec<_> = common::files(&directory)
        .into_keys()
        .filter(|path| path.strip_suffix(".md").is_some())
        .collect();
    documents.sort();
    let (changed, removed) = (&documents[0], &documents[1]);
    std::fs::write(directory.join(changed), "changed\n").unwrap();
    std::fs::remove_file(directory.join(format!("{removed}.metadata.json"))).unwrap();
    std::fs::write(directory.join("stray.md"), "stray\n").unwrap();

    let release = mif_release_core::release::Release::open(&out).unwrap();
    let findings = Knowledge.verify(&release);
    let _ = std::fs::remove_dir_all(&out);
    let has = |slug: &str, part: &str| {
        findings.iter().any(|finding| {
            finding.slug() == slug
                && finding
                    .path
                    .as_deref()
                    .is_some_and(|path| path.contains(part))
        })
    };
    assert!(has("invalid-knowledge-metadata", changed), "{findings:#?}");
    assert!(has("missing-knowledge-file", removed), "{findings:#?}");
    assert!(
        has("unexpected-knowledge-file", "stray.md"),
        "{findings:#?}"
    );
}

/// One derived entry for the constraint type, as a mapping.
fn derived(entry: &Value) -> Value {
    json!({ "metadata": { "constraint": [entry] } })
}

#[test]
fn the_mapping_schema_accepts_each_derived_field() {
    for entry in [
        json!({ "name": "parent_notation", "notationOf": "parent" }),
        json!({ "name": "top_level", "ancestorAt": 1 }),
        json!({ "name": "top_levels_bound", "rollUp": "constrains", "to": 1 }),
        json!({ "name": "capabilities_bound", "countOf": "constrains" }),
        json!({ "name": "checked_at", "distinctOf": "verification" }),
    ] {
        let result = mif_release_core::output::check_mapping(&Knowledge, &derived(&entry));
        assert!(result.is_ok(), "{entry}: {:?}", result.err());
    }
}

#[test]
fn the_mapping_schema_refuses_a_derived_field_that_is_not_one_form() {
    for entry in [
        json!({ "name": "nothing" }),
        json!({ "notationOf": "parent" }),
        json!({ "name": "two", "countOf": "constrains", "distinctOf": "verification" }),
        json!({ "name": "no_level", "rollUp": "constrains" }),
        json!({ "name": "stray_level", "countOf": "constrains", "to": 1 }),
        json!({ "name": "level_zero", "ancestorAt": 0 }),
        json!({ "name": "other_field", "notationOf": "name" }),
        json!({ "name": "sha256", "countOf": "constrains" }),
        json!({ "name": "extra", "countOf": "constrains", "sorted": true }),
    ] {
        let result = mif_release_core::output::check_mapping(&Knowledge, &derived(&entry));
        assert!(result.is_err(), "{entry} was accepted");
    }
}

const CONSTRAINT: &str = "constraint";

/// The metadata attributes `emit` writes for the record with this notation.
fn attributes_of(model: &mif_release_core::model::Model, mapping: &Value, notation: &str) -> Value {
    let key = &model
        .records
        .iter()
        .find(|record| record.notation == notation)
        .unwrap()
        .key;
    let files = Knowledge.emit(model, mapping).unwrap();
    let file = files
        .iter()
        .find(|file| file.path == format!("{key}.md.metadata.json"))
        .unwrap();
    let metadata: Value = serde_json::from_slice(&file.bytes).unwrap();
    metadata["metadataAttributes"].clone()
}

/// The fixture model with `count` more top-level capabilities, each bound by
/// the constraint with this notation. Returns the constraint's key.
fn with_more_top_levels(
    model: &mut mif_release_core::model::Model,
    constraint: &str,
    count: usize,
) -> String {
    let from = model
        .records
        .iter()
        .find(|record| record.notation == constraint)
        .unwrap()
        .key
        .clone();
    let root = model
        .records
        .iter()
        .find(|record| record.entity_type == CAPABILITY && record.parent.is_none())
        .unwrap()
        .clone();
    for number in 0..count {
        let mut added = root.clone();
        added.key = format!("urn:example:added-top-level-{number:02}");
        added.notation = format!("ZZ{number:02}");
        model
            .relationships
            .push(mif_release_core::model::Relationship {
                rel_type: "constrains".to_owned(),
                from: from.clone(),
                to: added.key.clone(),
                binding: true,
            });
        model.records.push(added);
    }
    model.records.sort_by(|a, b| a.key.cmp(&b.key));
    model.relationships.sort();
    from
}

#[test]
fn each_derived_field_is_written_for_the_fixture() {
    let model = common::fixture_model();
    let mapping = model.profile.outputs["knowledge"].clone();

    let capability = attributes_of(&model, &mapping, "VO.2");
    assert_eq!(capability["parent_notation"], "VO");
    assert_eq!(capability["top_level"], "VO");
    // A record at the level is its own ancestor, and it has no parent to name.
    let top = attributes_of(&model, &mapping, "VO");
    assert_eq!(top["top_level"], "VO");
    assert!(top.get("parent_notation").is_none(), "{top}");

    let constraint = attributes_of(&model, &mapping, "C-002");
    assert_eq!(constraint["top_levels_bound"], json!(["PS", "VO"]));
    assert_eq!(constraint["capabilities_bound"], 2);
    assert_eq!(constraint["checked_at"], json!(["timetable release check"]));
    // The field beside them is unchanged: permanent keys, as before.
    assert_eq!(constraint["bound"].as_array().unwrap().len(), 2);
}

#[test]
fn a_derived_list_holds_each_value_once_and_is_sorted() {
    let mut model = common::fixture_model();
    // C-002 binds one capability under PS and one under VO. Bind it to every
    // capability, in reverse order of key.
    let from = model
        .records
        .iter()
        .find(|record| record.notation == "C-002")
        .unwrap()
        .key
        .clone();
    let mut capabilities: Vec<String> = model
        .records_of(CAPABILITY)
        .map(|record| record.key.clone())
        .collect();
    capabilities.reverse();
    model
        .relationships
        .retain(|relationship| relationship.from != from);
    for to in &capabilities {
        model
            .relationships
            .push(mif_release_core::model::Relationship {
                rel_type: "constrains".to_owned(),
                from: from.clone(),
                to: to.clone(),
                binding: true,
            });
    }
    let record = model
        .records
        .iter_mut()
        .find(|record| record.key == from)
        .unwrap();
    record
        .attributes
        .insert("verification".to_owned(), json!(["b", "a", "b", "a"]));
    let mapping = json!({ "metadata": { CONSTRAINT: [
        { "name": "top_levels_bound", "rollUp": "constrains", "to": 1 },
        { "name": "capabilities_bound", "countOf": "constrains" },
        { "name": "bound_notations", "notationOf": "bound" },
        { "name": "checked_at", "distinctOf": "verification" },
    ] } });
    let attributes = attributes_of(&model, &mapping, "C-002");
    assert_eq!(attributes["top_levels_bound"], json!(["HM", "PS", "VO"]));
    assert_eq!(attributes["capabilities_bound"], capabilities.len());
    assert_eq!(attributes["checked_at"], json!(["a", "b"]));
    let notations: Vec<&str> = attributes["bound_notations"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let mut sorted = notations.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(notations, sorted);
    assert_eq!(notations.len(), capabilities.len());
}

#[test]
fn a_roll_up_of_ten_is_carried_and_one_of_eleven_fails_naming_the_record_and_attribute() {
    let mapping = json!({ "metadata": { CONSTRAINT: [
        { "name": "top_levels_bound", "rollUp": "constrains", "to": 1 },
        { "name": "capabilities_bound", "countOf": "constrains" },
    ] } });
    // C-001 binds one capability, under one top-level capability.
    let mut model = common::fixture_model();
    with_more_top_levels(&mut model, "C-001", 9);
    let attributes = attributes_of(&model, &mapping, "C-001");
    assert_eq!(attributes["top_levels_bound"].as_array().unwrap().len(), 10);
    assert_eq!(attributes["capabilities_bound"], 10);

    let mut model = common::fixture_model();
    let key = with_more_top_levels(&mut model, "C-001", 10);
    let problem = Knowledge.emit(&model, &mapping).unwrap_err().to_problem();
    assert_eq!(problem.exit_code, Some(4));
    for term in ["knowledge", key.as_str(), "top_levels_bound", "11"] {
        assert!(
            problem.detail.contains(term),
            "the problem does not name {term}: {}",
            problem.detail
        );
    }
}

#[test]
fn a_record_above_the_level_has_no_ancestor_there() {
    let model = common::fixture_model();
    let mapping = json!({ "metadata": {
        CAPABILITY: [{ "name": "second_level", "ancestorAt": 2 }],
        CONSTRAINT: [
            { "name": "second_level_bound", "rollUp": "constrains", "to": 2 },
            { "name": "replaced_by", "notationOf": "successors" },
        ],
    } });
    assert!(
        attributes_of(&model, &mapping, "VO")
            .get("second_level")
            .is_none()
    );
    assert_eq!(
        attributes_of(&model, &mapping, "VO.2")["second_level"],
        "VO.2"
    );
    // C-002 binds two second-level capabilities; neither is above the level.
    let constraint = attributes_of(&model, &mapping, "C-002");
    assert_eq!(
        constraint["second_level_bound"].as_array().unwrap().len(),
        2
    );
    // A derived list with no items is left out.
    assert!(constraint.get("replaced_by").is_none(), "{constraint}");

    // Bound to a top-level capability alone, the roll-up to level 2 is empty.
    let mut model = common::fixture_model();
    let from = model
        .records
        .iter()
        .find(|record| record.notation == "C-001")
        .unwrap()
        .key
        .clone();
    let top = model
        .records
        .iter()
        .find(|record| record.notation == "VO")
        .unwrap()
        .key
        .clone();
    for relationship in &mut model.relationships {
        if relationship.from == from {
            relationship.to.clone_from(&top);
        }
    }
    let constraint = attributes_of(&model, &mapping, "C-001");
    assert!(
        constraint.get("second_level_bound").is_none(),
        "{constraint}"
    );
}

#[test]
fn a_derived_field_that_cannot_be_derived_fails_naming_the_record_and_attribute() {
    let model = common::fixture_model();
    for (entity_type, entries, said) in [
        (
            CONSTRAINT,
            json!([{ "name": "wrong", "countOf": "realizes" }]),
            "realizes",
        ),
        (
            CAPABILITY,
            json!([{ "name": "wrong", "rollUp": "constrains", "to": 1 }]),
            "constrains",
        ),
        (
            CONSTRAINT,
            json!([{ "name": "wrong", "ancestorAt": 1 }]),
            "hierarchy",
        ),
        (
            CONSTRAINT,
            json!([{ "name": "wrong", "distinctOf": "hardness" }]),
            "list of strings",
        ),
        (
            CONSTRAINT,
            json!([{ "name": "wrong", "distinctOf": "modalities" }]),
            "contract",
        ),
        (
            CONSTRAINT,
            json!([{ "name": "wrong", "notationOf": "parent" }]),
            "hierarchy",
        ),
        (
            CONSTRAINT,
            json!(["hardness", { "name": "hardness", "countOf": "constrains" }]),
            "two entries",
        ),
        // The first entry has no value on a record with no successors, and
        // the repeat is still refused.
        (
            CONSTRAINT,
            json!([
                { "name": "twice", "notationOf": "successors" },
                { "name": "twice", "countOf": "constrains" }
            ]),
            "two entries",
        ),
    ] {
        let mapping = json!({ "metadata": { entity_type: entries } });
        let problem = Knowledge.emit(&model, &mapping).unwrap_err().to_problem();
        let key = &model.records_of(entity_type).next().unwrap().key;
        for term in ["knowledge", key.as_str(), said] {
            assert!(
                problem.detail.contains(term),
                "{mapping}: the problem does not name {term}: {}",
                problem.detail
            );
        }
    }
}

#[test]
fn a_relationship_is_counted_once_and_a_parent_loop_gives_no_ancestor() {
    let mut model = common::fixture_model();
    let mapping = json!({ "metadata": {
        CAPABILITY: [{ "name": "top_level", "ancestorAt": 1 }],
        CONSTRAINT: [{ "name": "capabilities_bound", "countOf": "constrains" }],
    } });
    let bound = attributes_of(
        &model,
        &json!({ "metadata": { CONSTRAINT: ["bound"] } }),
        "C-002",
    )["bound"]
        .as_array()
        .unwrap()
        .len();
    assert_eq!(
        attributes_of(&model, &mapping, "C-002")["capabilities_bound"],
        bound
    );

    // VO.1 and VO.2 name each other as parent.
    let key_of = |model: &mif_release_core::model::Model, notation: &str| {
        model
            .records
            .iter()
            .find(|record| record.notation == notation)
            .unwrap()
            .key
            .clone()
    };
    let (first, second) = (key_of(&model, "VO.1"), key_of(&model, "VO.2"));
    for record in &mut model.records {
        if record.key == first {
            record.parent = Some(second.clone());
        } else if record.key == second {
            record.parent = Some(first.clone());
        }
    }
    let looped = attributes_of(&model, &mapping, "VO.1");
    assert!(looped.get("top_level").is_none(), "{looped}");
}
