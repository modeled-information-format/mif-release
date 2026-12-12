//! The `policy` output: the records, their bindings, and the release version
//! as data a policy engine loads.

use std::collections::{BTreeMap, BTreeSet};

use mif_release_core::model::Model;
use mif_release_core::output::{Output, OutputFile, check_mapping};
use mif_release_core::profile::Status;
use mif_release_core::release::Release;
use mif_release_core::{CoreError, Finding};
use serde_json::{Map, Value, json};

use crate::support::{contract_version, field, list};

const NAME: &str = "policy";
const FILE: &str = "data.json";
const KEY_PATTERN: &str = "^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$";

/// The `policy` output.
pub struct Policy;

fn statuses(mapping: &Value) -> Vec<String> {
    list(mapping, "statuses").unwrap_or_else(|| vec!["accepted".to_owned(), "retiring".to_owned()])
}

fn root(mapping: &Value) -> String {
    list(mapping, "roots")
        .and_then(|roots| roots.into_iter().next())
        .unwrap_or_else(|| "model".to_owned())
}

fn takes(mapping: &Value, status: Status) -> bool {
    statuses(mapping).iter().any(|s| s == status.as_str())
}

/// The schema of the object the data file holds under its root.
fn data_schema() -> Value {
    let key = json!({ "type": "string", "pattern": KEY_PATTERN });
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["release", "records", "bindings", "bound"],
        "properties": {
            "release": {
                "type": "object",
                "additionalProperties": false,
                "required": ["version", "previousVersion", "sourceCommit"],
                "properties": {
                    "version": { "type": "string" },
                    "previousVersion": { "type": ["string", "null"] },
                    "sourceCommit": { "type": "string" }
                }
            },
            "records": {
                "type": "object",
                "propertyNames": { "pattern": KEY_PATTERN },
                "additionalProperties": {
                    "type": "object",
                    "required": ["key", "notation", "type", "name", "status"],
                    "properties": {
                        "key": key,
                        "notation": { "type": "string" },
                        "type": { "type": "string" },
                        "name": { "type": "string" },
                        "status": { "enum": ["proposed", "accepted", "retiring", "retired"] }
                    }
                }
            },
            "bindings": {
                "type": "array",
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["type", "from", "to"],
                    "properties": { "type": { "type": "string" }, "from": key, "to": key }
                }
            },
            "bound": {
                "type": "object",
                "propertyNames": { "pattern": KEY_PATTERN },
                "additionalProperties": { "type": "array", "items": key }
            }
        }
    })
}

/// The object under the root: the first object, going down through objects
/// with one member, that holds a `release` and `records`.
fn data(document: &Value) -> Option<&Value> {
    let mut at = document;
    loop {
        let object = at.as_object()?;
        if object.contains_key("release") && object.contains_key("records") {
            return Some(at);
        }
        if object.len() != 1 {
            return None;
        }
        at = object.values().next()?;
    }
}

impl Output for Policy {
    fn descriptor(&self) -> Value {
        json!({
            "contractVersion": contract_version(),
            "name": NAME,
            "version": "0.1.0",
            "summary": "The records in force, the bindings between them, and the release version, as one data document a policy engine loads and a rule reads.",
            "reads": ["identity", "records", "relationships", "profile-contract"],
            "mapping": { "schema": {
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "roots": {
                        "description": "The path the data sits under, as one entry with forward slashes. A policy bundle declares the same path as its root.",
                        "type": "array",
                        "minItems": 1,
                        "maxItems": 1,
                        "items": { "type": "string", "pattern": "^[A-Za-z_][A-Za-z0-9_]*(/[A-Za-z_][A-Za-z0-9_]*)*$" },
                        "default": ["model"]
                    },
                    "statuses": {
                        "description": "The release statuses carried. A binding is carried when the record it starts at is.",
                        "type": "array",
                        "minItems": 1,
                        "uniqueItems": true,
                        "items": { "enum": ["proposed", "accepted", "retiring", "retired"] },
                        "default": ["accepted", "retiring"]
                    }
                }
            } },
            "writes": [
                { "pattern": FILE, "mediaType": "application/json",
                  "description": "The release, the records by permanent key, the bindings, and for each bound record the records that bind it." }
            ],
            "check": {
                "kind": "json-schema",
                "description": "The data under the root validates against the policy data schema, carries the release version, and every binding starts at a record the file holds."
            },
            "carriesVersion": "release.version under the root of data.json",
            "referencePage": format!("docs/reference/outputs/{NAME}.md"),
        })
    }

    fn selects(&self, model: &Model, mapping: &Value) -> Vec<String> {
        model
            .records
            .iter()
            .filter(|record| takes(mapping, record.status))
            .map(|record| record.key.clone())
            .collect()
    }

    fn emit(&self, model: &Model, mapping: &Value) -> Result<Vec<OutputFile>, CoreError> {
        check_mapping(self, mapping)?;
        let mut records = Map::new();
        for record in model.records.iter().filter(|record| takes(mapping, record.status)) {
            let mut entry = Map::new();
            let mut names: Vec<String> = ["key", "notation", "type", "name", "status"]
                .map(str::to_owned)
                .to_vec();
            if model.has_hierarchy(&record.entity_type) {
                names.push("parent".to_owned());
            }
            names.extend(model.profile.contract(&record.entity_type).iter().cloned());
            for name in names {
                if !entry.contains_key(&name) {
                    let value = field(NAME, model, record, &name)?;
                    entry.insert(name, value);
                }
            }
            records.insert(record.key.clone(), Value::Object(entry));
        }
        let mut bindings = Vec::new();
        let mut bound: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for relationship in &model.relationships {
            if relationship.binding && records.contains_key(&relationship.from) {
                bindings.push(json!({
                    "type": relationship.rel_type,
                    "from": relationship.from,
                    "to": relationship.to,
                }));
                bound.entry(&relationship.to).or_default().push(&relationship.from);
            }
        }
        let mut document = json!({
            "release": {
                "version": model.identity.version,
                "previousVersion": model.identity.previous_version,
                "sourceCommit": model.identity.source_commit,
            },
            "records": records,
            "bindings": bindings,
            "bound": bound,
        });
        for segment in root(mapping).rsplit('/') {
            document = json!({ segment: document });
        }
        Ok(vec![OutputFile::json(FILE, "application/json", &document)])
    }

    fn verify(&self, release: &Release) -> Vec<Finding> {
        let path = format!("{NAME}/{FILE}");
        let document = match release.json(&path) {
            Ok(document) => document,
            Err(finding) => return vec![*finding],
        };
        let found = |slug: &str, detail: String| vec![Finding::new(slug, detail).at(&path)];
        let Some(data) = data(&document) else {
            return found("invalid-policy-data", format!("{path} holds no release and records under one root"));
        };
        let Ok(validator) = jsonschema::validator_for(&data_schema()) else {
            return found("output-check-failed", "the policy data schema is not usable".to_owned());
        };
        if let Some(error) = validator.iter_errors(data).next() {
            return found("invalid-policy-data", format!("{error} at {}", error.instance_path()));
        }
        let mut findings = Vec::new();
        if data["release"]["version"] != release.version() {
            findings.extend(found("version-mismatch", format!("{path} does not carry the release version")));
        }
        let keys: BTreeSet<&str> = data["records"]
            .as_object()
            .into_iter()
            .flat_map(Map::keys)
            .map(String::as_str)
            .collect();
        for binding in data["bindings"].as_array().into_iter().flatten() {
            let from = binding["from"].as_str().unwrap_or_default();
            if !keys.contains(from) {
                findings.push(
                    Finding::new("unresolved-reference", format!("a binding starts at {from}, which {path} does not hold"))
                        .at(&path)
                        .key(from),
                );
            }
        }
        findings
    }
}
