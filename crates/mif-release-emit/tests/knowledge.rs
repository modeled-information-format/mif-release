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
        json!({ "name": "pillar", "ancestorAt": 1 }),
        json!({ "name": "pillars_bound", "rollUp": "constrains", "to": 1 }),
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
