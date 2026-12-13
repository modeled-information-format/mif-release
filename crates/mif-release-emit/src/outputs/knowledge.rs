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
    // The names seen so far, whether or not the record has a value for each:
    // a repeated name is a fault of the profile, not of one record.
    let mut seen = BTreeSet::new();
    for entry in names.into_iter().flatten() {
        let name = entry
            .as_str()
            .or_else(|| entry.get("name").and_then(Value::as_str))
            .unwrap_or_default();
        let wrong = |detail: String| crate::support::fail(NAME, Some(&record.key), Some(name), detail);
        if BUILT_IN.contains(&name) {
            return Err(wrong(format!(
                "{name} is a built-in attribute of the {NAME} output and cannot be named in its metadata option"
            )));
        }
        if !seen.insert(name) {
            return Err(wrong(format!(
                "two entries of the metadata option for {} are named {name}",
                record.entity_type
            )));
        }
        let value = if entry.is_string() {
            crate::support::field(NAME, model, record, name)?
        } else {
            derived(model, record, entry).map_err(wrong)?
        };
        if value.is_null() {
            continue;
        }
        check_value(record, name, &value)?;
        attributes.insert(name.to_owned(), value);
    }
    Ok(attributes)
}

/// The value of a derived field of a record, or what is wrong with the
/// field. A derived list holds each value once, sorted by code point, and is
/// null when it has no items.
fn derived(model: &Model, record: &Record, entry: &Value) -> Result<Value, String> {
    let text = |option: &str| entry.get(option).and_then(Value::as_str);
    let level = |option: &str| {
        entry
            .get(option)
            .and_then(Value::as_u64)
            .and_then(|level| usize::try_from(level).ok())
            .filter(|level| *level > 0)
    };
    if let Some(field) = text("notationOf") {
        return notation_of(model, record, field);
    }
    if let Some(level) = level("ancestorAt") {
        if !model.has_hierarchy(&record.entity_type) {
            return Err(format!(
                "ancestorAt needs a type with a hierarchy, and {} has no parent in the profile",
                record.entity_type
            ));
        }
        return Ok(json!(
            ancestor_at(model, record, level).map(|ancestor| ancestor.notation.as_str())
        ));
    }
    if let Some(rel_type) = text("rollUp") {
        let level = level("to").ok_or_else(|| "rollUp needs a level in to".to_owned())?;
        let mut ancestors = Vec::new();
        for key in ends_of(model, record, rel_type, true)? {
            let end = model.record(key).ok_or_else(|| {
                format!("{rel_type} ends at {key}, which is not a record of the release")
            })?;
            ancestors.extend(ancestor_at(model, end, level).map(|ancestor| ancestor.notation.clone()));
        }
        return Ok(list(ancestors));
    }
    if let Some(rel_type) = text("countOf") {
        return Ok(json!(ends_of(model, record, rel_type, false)?.len()));
    }
    if let Some(attribute) = text("distinctOf") {
        return distinct_of(model, record, attribute);
    }
    Err("the entry is not a field name or one of the derived fields".to_owned())
}

/// A reference field of a record, written as notations in place of
/// permanent keys.
fn notation_of(model: &Model, record: &Record, field: &str) -> Result<Value, String> {
    let notation = |key: &str| {
        model
            .record(key)
            .map(|referred| referred.notation.clone())
            .ok_or_else(|| format!("{field} refers to {key}, which is not a record of the release"))
    };
    let keys = match field {
        "parent" => {
            if !model.has_hierarchy(&record.entity_type) {
                return Err(format!(
                    "notationOf: parent needs a type with a hierarchy, and {} has no parent in the profile",
                    record.entity_type
                ));
            }
            return record
                .parent
                .as_deref()
                .map_or(Ok(Value::Null), |key| notation(key).map(Value::String));
        },
        "successors" => record.successors.iter().map(String::as_str).collect(),
        "bound" => bound(model, record),
        other => return Err(format!("notationOf takes parent, successors, or bound, not {other}")),
    };
    let notations: Result<Vec<String>, String> = keys.into_iter().map(notation).collect();
    Ok(list(notations?))
}

/// The permanent keys a record binds, as the fixed field `bound` holds them.
fn bound<'a>(model: &'a Model, record: &Record) -> Vec<&'a str> {
    model
        .relationships
        .iter()
        .filter(|relationship| relationship.binding && relationship.from == record.key)
        .map(|relationship| relationship.to.as_str())
        .collect()
}

/// The permanent keys that the relationships of one type from a record end
/// at, one for each relationship. The type must be one the profile gives the
/// record's entity type, and for a roll-up each type it ends at must have a
/// hierarchy.
fn ends_of<'a>(
    model: &'a Model,
    record: &Record,
    rel_type: &str,
    needs_hierarchy: bool,
) -> Result<Vec<&'a str>, String> {
    let mut rules = model
        .profile
        .relationships
        .iter()
        .filter(|rule| rule.rel_type == rel_type && rule.from == record.entity_type)
        .peekable();
    if rules.peek().is_none() {
        return Err(format!(
            "{rel_type} is not a relationship type of the profile that starts at {}",
            record.entity_type
        ));
    }
    if needs_hierarchy && let Some(rule) = rules.find(|rule| !model.has_hierarchy(&rule.to)) {
        return Err(format!(
            "rollUp needs the type {rel_type} ends at to have a hierarchy, and {} has no parent in the profile",
            rule.to
        ));
    }
    Ok(model
        .relationships
        .iter()
        .filter(|relationship| relationship.rel_type == rel_type && relationship.from == record.key)
        .map(|relationship| relationship.to.as_str())
        .collect())
}

/// The distinct values of a contract attribute that holds a list of strings.
fn distinct_of(model: &Model, record: &Record, attribute: &str) -> Result<Value, String> {
    if !model
        .profile
        .contract(&record.entity_type)
        .iter()
        .any(|name| name == attribute)
    {
        return Err(format!(
            "distinctOf names {attribute}, which is not in the contract of {}",
            record.entity_type
        ));
    }
    let not_a_list = || format!("distinctOf names {attribute}, whose value is not a list of strings");
    match record.attributes.get(attribute) {
        None | Some(Value::Null) => Ok(Value::Null),
        Some(Value::Array(items)) => {
            let values: Option<Vec<String>> = items
                .iter()
                .map(|item| item.as_str().map(str::to_owned))
                .collect();
            values.map(list).ok_or_else(not_a_list)
        },
        Some(_) => Err(not_a_list()),
    }
}

/// The ancestor of a record at a level of its hierarchy, where a record with
/// no parent is at level 1. A record at the level is its own ancestor; a
/// record above the level has none, and neither has a record whose parents
/// form a loop.
fn ancestor_at<'a>(model: &'a Model, record: &'a Record, level: usize) -> Option<&'a Record> {
    let mut chain = vec![record];
    let mut current = record;
    // The bound stops a walk through parents that form a loop.
    while chain.len() <= model.records.len()
        && let Some(parent) = current.parent.as_deref().and_then(|key| model.record(key))
    {
        chain.push(parent);
        current = parent;
    }
    if chain.len() > model.records.len() {
        return None;
    }
    chain.len().checked_sub(level).and_then(|index| chain.get(index).copied())
}

/// A derived list: each value once, sorted by code point; null when empty.
fn list(values: impl IntoIterator<Item = String>) -> Value {
    let values: BTreeSet<String> = values.into_iter().collect();
    if values.is_empty() { Value::Null } else { json!(values) }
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
