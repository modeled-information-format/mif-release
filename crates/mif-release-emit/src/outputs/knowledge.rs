//! The `knowledge` output: one document and one metadata file for each record.
//!
//! The directory is laid out so that it can be ingested into an Amazon
//! Bedrock knowledge base, by a loader or by syncing an Amazon S3 bucket.
//! Each document is `{key}.md`. Its metadata file, `{key}.md.metadata.json`,
//! is in the Amazon Bedrock S3 metadata file form: one object with one
//! member, `metadataAttributes`. Six attributes are always written (`key`,
//! `release`, `type`, `notation`, `status`, `sha256`); a profile names the
//! others for each entity type.

use std::collections::{BTreeMap, BTreeSet};

use mif_release_core::model::{Model, Record};
use mif_release_core::output::{Output, OutputFile, check_mapping};
use mif_release_core::release::Release;
use mif_release_core::{CoreError, Finding};
use serde_json::{Map, Value, json};

use crate::support::contract_version;

/// The output's name: its directory in a release and its section under
/// `outputs` in a profile.
const NAME: &str = "knowledge";

/// The attributes every metadata file carries. A profile may not name them.
const BUILT_IN: [&str; 6] = ["key", "release", "type", "notation", "status", "sha256"];

/// The suffix of a document's file name.
const DOCUMENT_SUFFIX: &str = ".md";

/// The suffix of a metadata file's name: the document's name and this.
const METADATA_SUFFIX: &str = ".md.metadata.json";

/// The longest string value an attribute may hold, in characters.
const MAX_STRING: usize = 2048;

/// The most items a list value may hold.
const MAX_LIST: usize = 10;

/// The largest metadata file, in bytes.
const MAX_METADATA_BYTES: usize = 10240;

/// The `knowledge` output.
pub struct Knowledge;

impl Output for Knowledge {
    fn descriptor(&self) -> Value {
        json!({
            "contractVersion": contract_version(),
            "name": NAME,
            "version": "0.1.1",
            "summary": "One Markdown document for each record with a metadata file beside it, for ingestion into an Amazon Bedrock knowledge base.",
            "reads": ["identity", "records", "relationships", "profile-contract"],
            "mapping": { "schema": {
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "metadata": {
                        "description": "For each entity type, the fields to carry as metadata attributes in addition to the six built-in ones. An entry is a field, written as its name (a fixed field or a contract attribute of the type), or a derived field, written as an object. Default: {}, which carries only the built-in attributes.",
                        "type": "object",
                        "default": {},
                        "additionalProperties": {
                            "type": "array",
                            "uniqueItems": true,
                            "maxItems": 41,
                            "items": { "oneOf": [
                                { "type": "string", "not": { "enum": BUILT_IN } },
                                {
                                    "description": "A derived field: the attribute's name and exactly one of notationOf, ancestorAt, rollUp with to, countOf, and distinctOf.",
                                    "type": "object",
                                    "additionalProperties": false,
                                    "required": ["name"],
                                    "properties": {
                                        "name": {
                                            "description": "The attribute's name.",
                                            "type": "string",
                                            "minLength": 1,
                                            "not": { "enum": BUILT_IN }
                                        },
                                        "notationOf": {
                                            "description": "A reference field, written as notations in place of permanent keys: a string for parent, a list for successors and bound.",
                                            "enum": ["parent", "successors", "bound"]
                                        },
                                        "ancestorAt": {
                                            "description": "A level of the type's hierarchy, where a record with no parent is at level 1. The value is the notation of the record's ancestor at that level.",
                                            "type": "integer",
                                            "minimum": 1
                                        },
                                        "rollUp": {
                                            "description": "A relationship type that starts at this entity type. The value is the notations of the ancestors, at the level `to` gives, of the records its relationships from this record end at.",
                                            "type": "string",
                                            "minLength": 1
                                        },
                                        "to": {
                                            "description": "The level a rollUp ends at, in the hierarchy of the type the relationship ends at.",
                                            "type": "integer",
                                            "minimum": 1
                                        },
                                        "countOf": {
                                            "description": "A relationship type that starts at this entity type. The value is the number of its relationships from this record.",
                                            "type": "string",
                                            "minLength": 1
                                        },
                                        "distinctOf": {
                                            "description": "A contract attribute of the type that holds a list of strings. The value is its values, each once, sorted.",
                                            "type": "string",
                                            "minLength": 1
                                        }
                                    },
                                    "dependentRequired": { "rollUp": ["to"], "to": ["rollUp"] },
                                    "oneOf": [
                                        { "required": ["notationOf"] },
                                        { "required": ["ancestorAt"] },
                                        { "required": ["rollUp"] },
                                        { "required": ["countOf"] },
                                        { "required": ["distinctOf"] }
                                    ]
                                }
                            ] }
                        }
                    }
                }
            } },
            "writes": [
                {
                    "pattern": "{key}.md",
                    "mediaType": "text/markdown",
                    "description": "The document of one record: its name, notation, type, release status, and body text."
                },
                {
                    "pattern": "{key}.md.metadata.json",
                    "mediaType": "application/json",
                    "description": "The metadata attributes of the document beside it, in the Amazon Bedrock S3 metadata file form."
                }
            ],
            "check": {
                "kind": "structural",
                "description": "Every record in the release index has exactly one document and one metadata file and there are no other files; each metadata file names its own key, the release version, and the SHA-256 checksum of its document, and is at most 10240 bytes."
            },
            "carriesVersion": "The release attribute of each metadata file.",
            "referencePage": format!("docs/reference/outputs/{NAME}.md"),
        })
    }

    fn emit(&self, model: &Model, mapping: &Value) -> Result<Vec<OutputFile>, CoreError> {
        // Keep this line: it makes a bad mapping fail with a problem that
        // names the output and the field.
        check_mapping(self, mapping)?;
        let mut files = Vec::new();
        for record in &model.records {
            let document = document(record);
            let attributes = attributes(model, mapping, record, &document)?;
            let metadata = json!({ "metadataAttributes": attributes });
            let file = OutputFile::json(
                format!("{}{METADATA_SUFFIX}", record.key),
                "application/json",
                &metadata,
            );
            if file.bytes.len() > MAX_METADATA_BYTES {
                return Err(crate::support::fail(
                    NAME,
                    Some(&record.key),
                    None,
                    format!(
                        "the metadata file is {} bytes; the most allowed is {MAX_METADATA_BYTES}",
                        file.bytes.len()
                    ),
                ));
            }
            files.push(OutputFile::text(
                format!("{}{DOCUMENT_SUFFIX}", record.key),
                "text/markdown",
                document,
            ));
            files.push(file);
        }
        Ok(files)
    }

    fn verify(&self, release: &Release) -> Vec<Finding> {
        let mut findings = Vec::new();
        let version = release.version().to_string();
        let prefix = format!("{NAME}/");
        let files: BTreeMap<&str, &[u8]> = release
            .files_of(NAME)
            .map(|(path, bytes)| (path.strip_prefix(prefix.as_str()).unwrap_or(path), bytes))
            .collect();
        let Some(index) = release.index() else {
            return vec![Finding::new(
                "missing-index",
                format!("the release has no index to check the {NAME} output against"),
            )];
        };
        let keys: BTreeSet<String> = index
            .records
            .iter()
            .map(|record| record.key.clone())
            .collect();
        let mut expected = BTreeSet::new();
        for key in &keys {
            let document_path = format!("{key}{DOCUMENT_SUFFIX}");
            let metadata_path = format!("{key}{METADATA_SUFFIX}");
            match (
                files.get(document_path.as_str()),
                files.get(metadata_path.as_str()),
            ) {
                (Some(document), Some(metadata)) => {
                    check_metadata(key, &version, document, metadata, &mut findings);
                }
                (document, metadata) => {
                    if document.is_none() {
                        findings.push(missing("document", &document_path, key));
                    }
                    if metadata.is_none() {
                        findings.push(missing("metadata file", &metadata_path, key));
                    }
                }
            }
            expected.insert(document_path);
            expected.insert(metadata_path);
        }
        for path in files.keys().filter(|path| !expected.contains(**path)) {
            findings.push(
                Finding::new(
                    "unexpected-knowledge-file",
                    format!("the file {NAME}/{path} belongs to no record in the release index"),
                )
                .at(format!("{NAME}/{path}")),
            );
        }
        findings
    }
}

/// The text of a record's document. A body that opens with a heading of its
/// own has that heading replaced by the record's name, so the name is not
/// written twice.
fn document(record: &Record) -> String {
    let mut text = format!(
        "# {}\n\nNotation: {}\nType: {}\nStatus: {}\n",
        record.name,
        record.notation,
        record.entity_type,
        record.status.as_str()
    );
    let body = record.body.trim();
    let body = match body.split_once('\n') {
        Some((first, rest)) if first.starts_with("# ") => rest.trim(),
        None if body.starts_with("# ") => "",
        _ => body,
    };
    if !body.is_empty() {
        text.push('\n');
        text.push_str(body);
        text.push('\n');
    }
    text
}

/// The metadata attributes of a record: the six built-in ones, then each
/// field the profile names for the record's type. A null value is left out.
fn attributes(
    model: &Model,
    mapping: &Value,
    record: &Record,
    document: &str,
) -> Result<Map<String, Value>, CoreError> {
    let mut attributes = Map::new();
    attributes.insert("key".to_owned(), json!(record.key));
    attributes.insert("release".to_owned(), json!(model.identity.version));
    attributes.insert("type".to_owned(), json!(record.entity_type));
    attributes.insert("notation".to_owned(), json!(record.notation));
    attributes.insert("status".to_owned(), json!(record.status.as_str()));
    attributes.insert(
        "sha256".to_owned(),
        json!(mif_release_core::text::sha256(document.as_bytes())),
    );
    let names = mapping
        .get("metadata")
        .and_then(|metadata| metadata.get(record.entity_type.as_str()))
        .and_then(Value::as_array);
    for entry in names.into_iter().flatten() {
        let Some(name) = entry.as_str() else {
            let name = entry.get("name").and_then(Value::as_str);
            return Err(crate::support::fail(
                NAME,
                Some(&record.key),
                name,
                "derived fields are defined for this output and are not yet implemented".to_owned(),
            ));
        };
        if BUILT_IN.contains(&name) {
            return Err(crate::support::fail(
                NAME,
                Some(&record.key),
                Some(name),
                format!("{name} is a built-in attribute of the {NAME} output and cannot be named in its metadata option"),
            ));
        }
        let value = crate::support::field(NAME, model, record, name)?;
        if value.is_null() {
            continue;
        }
        check_value(record, name, &value)?;
        attributes.insert(name.to_owned(), value);
    }
    Ok(attributes)
}

/// Fails unless a value is a string, a number, a boolean, or a list of
/// strings, within the limits a metadata attribute allows.
fn check_value(record: &Record, name: &str, value: &Value) -> Result<(), CoreError> {
    let problem = match value {
        Value::String(text) => string_problem(text),
        Value::Number(_) | Value::Bool(_) => None,
        Value::Array(items) if items.len() > MAX_LIST => Some(format!(
            "the list has {} items; the most allowed is {MAX_LIST}",
            items.len()
        )),
        Value::Array(items) => items.iter().find_map(|item| match item {
            Value::String(text) => string_problem(text),
            _ => Some("a list value may hold only strings".to_owned()),
        }),
        Value::Null | Value::Object(_) => {
            Some("the value is not a string, a number, a boolean, or a list of strings".to_owned())
        }
    };
    problem.map_or(Ok(()), |detail| {
        Err(crate::support::fail(
            NAME,
            Some(&record.key),
            Some(name),
            detail,
        ))
    })
}

/// What is wrong with a string value, if anything.
fn string_problem(text: &str) -> Option<String> {
    let length = text.chars().count();
    (length > MAX_STRING).then(|| {
        format!("the string is {length} characters long; the most allowed is {MAX_STRING}")
    })
}

/// The finding for a record that lacks one of its two files.
fn missing(what: &str, path: &str, key: &str) -> Finding {
    Finding::new(
        "missing-knowledge-file",
        format!("the record {key} has no {what} in the {NAME} output"),
    )
    .at(format!("{NAME}/{path}"))
    .key(key)
}

/// Checks one metadata file against its document and the release version.
fn check_metadata(
    key: &str,
    version: &str,
    document: &[u8],
    metadata: &[u8],
    findings: &mut Vec<Finding>,
) {
    let path = format!("{NAME}/{key}{METADATA_SUFFIX}");
    let mut wrong = |detail: String| {
        findings.push(
            Finding::new("invalid-knowledge-metadata", detail)
                .at(path.clone())
                .key(key),
        );
    };
    if metadata.len() > MAX_METADATA_BYTES {
        wrong(format!(
            "the metadata file is {} bytes; the most allowed is {MAX_METADATA_BYTES}",
            metadata.len()
        ));
    }
    let Ok(value) = serde_json::from_slice::<Value>(metadata) else {
        wrong("the metadata file is not JSON".to_owned());
        return;
    };
    let members = value.as_object().map_or(0, Map::len);
    let Some(attributes) = value.get("metadataAttributes").and_then(Value::as_object) else {
        wrong("the metadata file has no metadataAttributes object".to_owned());
        return;
    };
    if members != 1 {
        wrong("the metadata file has members other than metadataAttributes".to_owned());
    }
    let text = |name: &str| attributes.get(name).and_then(Value::as_str);
    if text("key") != Some(key) {
        wrong("the key attribute does not match the file name".to_owned());
    }
    if text("release") != Some(version) {
        wrong(format!("the release attribute is not the release version {version}"));
    }
    let checksum = mif_release_core::text::sha256(document);
    if text("sha256") != Some(checksum.as_str()) {
        wrong("the sha256 attribute does not match the bytes of the document".to_owned());
    }
}
