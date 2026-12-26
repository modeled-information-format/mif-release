//! Tests that hold each interface's documents together: the index, the
//! schemas, the reference pages, the examples, and the fixture.
//!
//! These pass from the interfaces stage on. They fail when a schema, a page,
//! an example, or the fixture drifts from the others.
// Helper functions in an integration test are outside the test-only
// exemptions of clippy.toml, which cover `#[test]` functions alone.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use mif_release_core::interfaces::interfaces;
use mif_release_core::schema::{CLI_COMMANDS, SCHEMAS, schema, validate, validator};
use serde_json::Value;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn read(path: &Path) -> String {
    fs::read_to_string(path)
        .unwrap_or_else(|error| format!("<unreadable {}: {error}>", path.display()))
}

fn yaml(path: &Path) -> Value {
    serde_norway::from_str(&read(path)).unwrap()
}

fn json(path: &Path) -> Value {
    serde_json::from_str(&read(path)).unwrap()
}

fn markdown_files(dir: &Path, into: &mut Vec<PathBuf>) {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for entry in entries {
        if entry.is_dir() {
            markdown_files(&entry, into);
        } else if entry.extension().is_some_and(|e| e == "md") {
            into.push(entry);
        }
    }
}

/// The names a reference page must mention for a schema: the properties of
/// the root object and of each named definition that is itself a document or
/// a part of one.
fn documented_names(schema: &Value) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let mut collect = |node: &Value| {
        if let Some(properties) = node.get("properties").and_then(Value::as_object) {
            names.extend(properties.keys().cloned());
        }
    };
    collect(schema);
    if let Some(defs) = schema.get("$defs").and_then(Value::as_object) {
        for def in defs.values() {
            collect(def);
        }
    }
    names
}

#[test]
fn every_interface_has_a_schema_a_page_and_a_version() {
    let all = interfaces().unwrap();
    assert_eq!(all.len(), 7, "there are seven interfaces");
    let readme = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../README.md");
    let readme = std::fs::read_to_string(readme).unwrap();
    for interface in &all {
        let row = format!("| {} | {} |", interface.title, interface.version);
        assert!(readme.contains(&row), "README.md has no row '{row}'");
    }
    let mut owned = BTreeSet::new();
    for interface in &all {
        assert!(
            !interface.schemas.is_empty(),
            "{} names no schema",
            interface.name
        );
        let page = read(&repo().join(&interface.page));
        let marker = format!("Interface version: {}", interface.version);
        assert!(
            page.contains(&marker),
            "{}: page {} does not state '{marker}'",
            interface.name,
            interface.page
        );
        for file in &interface.schemas {
            let schema = schema(file).unwrap();
            assert_eq!(schema["x-interface"], interface.name, "{file}: x-interface");
            assert_eq!(
                schema["x-interface-version"], interface.version,
                "{file}: x-interface-version"
            );
            assert!(
                page.contains(file.as_str()),
                "{}: page does not name {file}",
                interface.name
            );
            owned.insert(file.clone());
        }
    }
    let embedded: BTreeSet<String> = SCHEMAS.iter().map(|(name, _)| (*name).to_owned()).collect();
    assert_eq!(
        owned, embedded,
        "every embedded schema belongs to exactly one interface"
    );
}

#[test]
fn every_schema_compiles() {
    for (name, _) in SCHEMAS {
        validator(name).unwrap();
        assert_eq!(
            schema(name).unwrap()["$schema"],
            "https://json-schema.org/draft/2020-12/schema",
            "{name}"
        );
    }
}

#[test]
fn every_page_documents_every_field_of_its_schemas() {
    for interface in interfaces().unwrap() {
        let page = read(&repo().join(&interface.page));
        let mut missing = Vec::new();
        for file in &interface.schemas {
            missing.extend(
                documented_names(&schema(file).unwrap())
                    .into_iter()
                    .filter(|name| !page.contains(&format!("`{name}`")))
                    .map(|name| format!("{file}: {name}")),
            );
        }
        assert!(
            missing.is_empty(),
            "{} does not document: {}",
            interface.page,
            missing.join(", ")
        );
    }
}

#[test]
fn the_fixture_profile_and_registry_validate() {
    let vault = repo().join("fixtures/vault");
    validate(
        "profile.schema.json",
        &yaml(&vault.join("release-profile.yaml")),
    )
    .unwrap();
    validate(
        "consumers.schema.json",
        &yaml(&vault.join("consumers.yaml")),
    )
    .unwrap();
}

#[test]
fn every_profile_type_and_consumer_reference_resolves() {
    let vault = repo().join("fixtures/vault");
    let profile = yaml(&vault.join("release-profile.yaml"));
    let types = profile["types"].as_object().unwrap();
    for selected in profile["selection"]["types"].as_array().unwrap() {
        assert!(
            types.contains_key(selected.as_str().unwrap()),
            "no shape for {selected}"
        );
    }
    let outputs = profile["outputs"].as_object().unwrap();
    for consumer in yaml(&vault.join("consumers.yaml"))["consumers"]
        .as_array()
        .unwrap()
    {
        for output in consumer["reads"].as_array().unwrap() {
            assert!(
                outputs.contains_key(output.as_str().unwrap()),
                "{} reads {output}, which the profile does not emit",
                consumer["name"]
            );
        }
        let empty = serde_json::Map::new();
        let attributes = consumer["dependsOn"]["attributes"]
            .as_object()
            .unwrap_or(&empty);
        for (entity_type, names) in attributes {
            let contract = types[entity_type]["contract"].as_array().unwrap();
            let outside: Vec<&Value> = names
                .as_array()
                .unwrap()
                .iter()
                .filter(|name| !contract.contains(name))
                .collect();
            assert!(
                outside.is_empty(),
                "{} depends on {entity_type} attributes outside the contract: {outside:?}",
                consumer["name"]
            );
        }
    }
}

#[test]
fn the_command_definitions_validate() {
    let commands: Value = serde_json::from_str(CLI_COMMANDS).unwrap();
    validate("cli-commands.schema.json", &commands).unwrap();
    let names: Vec<&str> = commands["commands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        ["check", "diff", "build", "verify", "load", "describe"]
    );
}

#[test]
fn every_example_validates_against_its_schema() {
    let examples = repo().join("docs/reference/examples");
    let pairs = [
        ("manifest.json", "manifest.schema.json"),
        ("changes.json", "changes.schema.json"),
        ("output-descriptor.json", "output-descriptor.schema.json"),
        ("loader-description.json", "loader-documents.schema.json"),
        ("loader-plan.json", "loader-documents.schema.json"),
        ("loader-result.json", "loader-documents.schema.json"),
        ("loader-drift.json", "loader-documents.schema.json"),
        ("cli-check.json", "cli-output.schema.json"),
        ("cli-verify.json", "cli-output.schema.json"),
    ];
    for (example, schema) in pairs {
        validate(schema, &json(&examples.join(example)))
            .map_err(|error| format!("{example}: {error}"))
            .unwrap();
    }
    let on_disk = fs::read_dir(&examples).unwrap().count();
    assert_eq!(
        on_disk,
        pairs.len(),
        "an example on disk is not checked here"
    );
}

/// Every fixture record is a valid MIF document, survives the round trip
/// through its JSON-LD projection, and meets the source record schema. This
/// uses the `mif-rs` crates directly; nothing here parses a document itself.
#[test]
fn every_fixture_record_is_valid_mif_and_meets_the_source_contract() {
    let mut files = Vec::new();
    markdown_files(&repo().join("fixtures/vault/records"), &mut files);
    markdown_files(&repo().join("fixtures/history"), &mut files);
    assert!(
        files.len() >= 14 + 13,
        "expected the vault's records and the history's overlays"
    );
    let mut keys = BTreeSet::new();
    for file in &files {
        let text = read(file);
        let name = file.display();
        let (frontmatter, body) = mif_frontmatter::parse_markdown(&text)
            .map_err(|e| format!("{name}: {e}"))
            .unwrap();
        let projected = mif_frontmatter::md_to_jsonld(&frontmatter, &body)
            .map_err(|e| format!("{name}: {e}"))
            .unwrap();
        mif_schema::validate_document(&projected)
            .map_err(|e| format!("{name}: {e}"))
            .unwrap();
        mif_frontmatter::roundtrip_lossless(&text)
            .map_err(|e| format!("{name}: {e}"))
            .unwrap();
        validate("source-record.schema.json", &projected)
            .map_err(|e| format!("{name}: {e}"))
            .unwrap();
        if file.starts_with(repo().join("fixtures/vault")) {
            assert!(
                keys.insert(projected["@id"].to_string()),
                "{name}: permanent key used twice"
            );
        }
    }
}

#[test]
fn the_fixture_ontology_corpus_resolves() {
    let corpus =
        mif_ontology::load_corpus_from_dir(&repo().join("fixtures/vault/ontologies")).unwrap();
    let chain = mif_ontology::resolve_chain("enterprise-architecture", &corpus).unwrap();
    assert_eq!(chain.last().unwrap().id, "enterprise-architecture");
    assert_eq!(chain.last().unwrap().version, "0.4.0");
}

#[test]
fn the_fixture_history_covers_every_change_kind() {
    let steps = yaml(&repo().join("fixtures/history/steps.yaml"));
    let mut seen = BTreeSet::new();
    let mut refused = false;
    for step in steps["steps"].as_array().unwrap() {
        let dir = repo()
            .join("fixtures/history")
            .join(step["step"].as_str().unwrap());
        assert!(
            dir.is_dir() || step.get("edits").is_some(),
            "{} has neither a directory nor edits",
            step["step"]
        );
        if step["expect"].get("refused").is_some() {
            refused = true;
            continue;
        }
        for change in step["expect"]["changes"].as_array().unwrap() {
            seen.insert(change["kind"].as_str().unwrap().to_owned());
        }
    }
    assert!(refused, "the history has no refused change");
    let profile = schema("profile.schema.json").unwrap();
    for kind in profile["$defs"]["changeKind"]["enum"].as_array().unwrap() {
        let kind = kind.as_str().unwrap();
        // A rename of a contract attribute, a plain attribute change, and a
        // redefinition are exercised by tests/classify.rs, not by the history.
        if matches!(
            kind,
            "contract-attribute-renamed" | "attribute-changed" | "redefined"
        ) {
            continue;
        }
        assert!(seen.contains(kind), "the history has no step for {kind}");
    }
}

/// The manifest example with one value changed no longer validates.
#[test]
fn a_manifest_date_and_path_are_checked() {
    let example = json(&repo().join("docs/reference/examples/manifest.json"));
    let valid = |place: &str, value: &str| {
        let mut manifest = example.clone();
        *manifest.pointer_mut(place).unwrap() = Value::String(value.to_owned());
        validate("manifest.schema.json", &manifest).is_ok()
    };
    assert!(valid("/release/date", "2026-03-16T09:00:00Z"));
    assert!(!valid("/release/date", "yesterday"));
    assert!(!valid("/release/date", "2026-13-40T09:00:00Z"));
    for path in [
        "index.json",
        "tables/a.b/..c.json",
        "x/.hidden",
        "...",
        "a b/c",
    ] {
        assert!(valid("/files/0/path", path), "{path}");
    }
    for path in [
        "", "/x", "../x", "a/../x", "./x", "a//b", "a/", "a/..", "..", "a\\b",
    ] {
        assert!(!valid("/files/0/path", path), "{path}");
    }
}

#[test]
fn a_load_document_is_the_one_its_verb_returns() {
    let examples = repo().join("docs/reference/examples");
    let verbs = [
        ("describe", "loader-description.json"),
        ("plan", "loader-plan.json"),
        ("apply", "loader-result.json"),
        ("drift", "loader-drift.json"),
    ];
    for (verb, _) in verbs {
        for (other, example) in verbs {
            let output = serde_json::json!({
                "command": "load", "verb": verb, "document": json(&examples.join(example)),
            });
            assert_eq!(
                validate("cli-output.schema.json", &output).is_ok(),
                verb == other,
                "{verb} with {example}"
            );
        }
    }
}
