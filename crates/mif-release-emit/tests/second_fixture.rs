//! The second fixture vault: another ontology, other names, and a deeper
//! hierarchy, released by the same tool with nothing but another profile.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::collections::BTreeSet;
use std::path::PathBuf;

use mif_release_core::model::Model;
use mif_release_core::output::Output;
use mif_release_core::{BuildRequest, Previous, Source};
use mif_release_emit::outputs::knowledge::Knowledge;
use serde_json::{Value, json};

fn vault() -> PathBuf {
    common::repo().join("fixtures/vault-tool-lending")
}

fn model() -> Model {
    let identity = common::fixture_model().identity;
    mif_release_core::model(
        &Source::at(vault()),
        identity,
        &mif_release_emit::registry(),
    )
    .unwrap()
}

/// The metadata attributes the knowledge output writes for a notation.
fn attributes_of(model: &Model, notation: &str) -> Value {
    let key = &model
        .records
        .iter()
        .find(|record| record.notation == notation)
        .unwrap()
        .key;
    let files = Knowledge
        .emit(model, &model.profile.outputs["knowledge"])
        .unwrap();
    let file = files
        .iter()
        .find(|file| file.path == format!("{key}.md.metadata.json"))
        .unwrap();
    let metadata: Value = serde_json::from_slice(&file.bytes).unwrap();
    metadata["metadataAttributes"].clone()
}

#[test]
fn the_same_derived_fields_come_from_another_profile_alone() {
    let model = model();

    // A class three levels down: its parent, and its ancestor at level 2.
    let class = attributes_of(&model, "PT.1.a");
    assert_eq!(class["broader_notation"], "PT.1");
    assert_eq!(class["family"], "PT.1");
    // A class at level 2 is its own ancestor there; one above it has none.
    assert_eq!(attributes_of(&model, "HT.2")["family"], "HT.2");
    assert!(attributes_of(&model, "HT").get("family").is_none());

    // A rule that covers HT.1.a, HT.1, HT.2 and PT.1.a: three families, four
    // classes, and two roles that check its three clauses.
    let rule = attributes_of(&model, "R-02");
    assert_eq!(rule["families_covered"], json!(["HT.1", "HT.2", "PT.1"]));
    assert_eq!(rule["classes_covered"], 4);
    assert_eq!(rule["checkers"], json!(["desk volunteer", "tool steward"]));
    assert!(rule.get("replaced_by").is_none(), "{rule}");

    // A rule that covers a top class alone has no family to roll up to.
    let rule = attributes_of(&model, "R-01");
    assert!(rule.get("families_covered").is_none(), "{rule}");
    assert_eq!(rule["classes_covered"], 1);

    // A withdrawn rule names its successor by notation.
    assert_eq!(
        attributes_of(&model, "R-03")["replaced_by"],
        json!(["R-01"])
    );
}

#[test]
fn the_second_fixture_builds_twice_to_identical_bytes_and_verifies() {
    let registry = mif_release_emit::registry();
    let mut builds = Vec::new();
    for name in ["second-a", "second-b"] {
        let out = common::scratch(name);
        let request = BuildRequest {
            source: Source::at(vault()),
            version: "0.1.0".to_owned(),
            out: out.clone(),
            previous: Previous::Initial,
            identity: Some(common::fixture_identity()),
        };
        mif_release_core::build(&request, &registry).unwrap();
        let report = mif_release_core::verify(&out, &registry).unwrap();
        assert_eq!(report["ok"], true, "{report:#}");
        builds.push(common::files(&out));
        let _ = std::fs::remove_dir_all(&out);
    }
    assert_eq!(builds[0], builds[1]);
    assert!(builds[0].keys().any(|path| path.starts_with("knowledge/")));
}

/// Every name a profile gives the tool: its entity types, the attributes and
/// relationship types it names, and the attribute names of its knowledge
/// metadata.
fn names_of(model: &Model) -> BTreeSet<String> {
    let profile = serde_json::to_value(&model.profile).unwrap();
    let mut names: BTreeSet<String> = model.types().iter().cloned().collect();
    for entity_type in model.types() {
        names.extend(model.profile.contract(entity_type).iter().cloned());
    }
    names.extend(
        model
            .profile
            .relationships
            .iter()
            .map(|rule| rule.rel_type.clone()),
    );
    for entries in profile["outputs"]["knowledge"]["metadata"]
        .as_object()
        .unwrap()
        .values()
    {
        for entry in entries.as_array().unwrap() {
            for option in ["name", "rollUp", "countOf", "distinctOf"] {
                names.extend(entry.get(option).and_then(Value::as_str).map(str::to_owned));
            }
        }
    }
    // Words the tool itself uses: its fixed fields, the `summary` member of
    // an output's descriptor, and the `level` a derived field is given.
    for own in [
        "name",
        "status",
        "parent",
        "bound",
        "successors",
        "summary",
        "level",
    ] {
        names.remove(own);
    }
    names
}

#[test]
fn the_knowledge_output_names_nothing_that_a_profile_declares() {
    let source = std::fs::read_to_string(
        common::repo().join("crates/mif-release-emit/src/outputs/knowledge.rs"),
    )
    .unwrap();
    let mut names = names_of(&common::fixture_model());
    names.extend(names_of(&model()));
    assert!(names.len() > 20, "{names:?}");
    let found: Vec<&String> = names
        .iter()
        .filter(|name| {
            source
                .split(|character: char| !(character.is_alphanumeric() || "_-".contains(character)))
                .any(|word| word == name.as_str())
        })
        .collect();
    assert!(
        found.is_empty(),
        "the knowledge output's code names {found:?}, which only a profile may name"
    );
}

#[test]
fn the_profile_the_how_to_builds_is_the_second_fixture_profile() {
    let page =
        std::fs::read_to_string(common::repo().join("docs/how-to/write-a-profile.md")).unwrap();
    let whole: Vec<&str> = page
        .split("```yaml\n")
        .skip(1)
        .filter_map(|rest| rest.split("```").next())
        .filter(|block| block.starts_with("interfaceVersion") && block.contains("changeRules"))
        .collect();
    assert_eq!(
        whole.len(),
        1,
        "the page should hold the whole profile once"
    );
    let on_the_page: Value = serde_norway::from_str(whole[0]).unwrap();
    let fixture: Value = serde_norway::from_str(
        &std::fs::read_to_string(vault().join("release-profile.yaml")).unwrap(),
    )
    .unwrap();
    assert_eq!(on_the_page, fixture);
}
