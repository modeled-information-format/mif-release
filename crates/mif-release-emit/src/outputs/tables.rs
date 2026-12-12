//! The `tables` output: one flat table for each entity type, and one for the
//! relationships, as comma-separated values and as JSON.

use std::collections::BTreeSet;

use mif_release_core::model::Model;
use mif_release_core::output::{Output, OutputFile, check_mapping};
use mif_release_core::release::Release;
use mif_release_core::{CoreError, Finding};
use serde_json::{Map, Value, json};

use crate::support::{contract_version, fail, field};

const NAME: &str = "tables";
/// The columns of the relationships table.
pub const RELATIONSHIP_COLUMNS: [&str; 4] = ["type", "from", "to", "binding"];
/// Fields that are not columns unless the profile asks for them.
const NOT_DEFAULT: [&str; 4] = ["type", "earlier", "successors", "bound"];

/// The `tables` output.
pub struct Tables;

/// The columns of the table for one entity type under a `tables` mapping:
/// the profile's list, or every fixed field and contract attribute.
///
/// # Errors
///
/// Returns an error that names the column if it is not a field of the type.
pub fn columns(model: &Model, mapping: &Value, entity_type: &str) -> Result<Vec<String>, CoreError> {
    let fields = model.fields(entity_type);
    let Some(asked) = mapping.pointer(&format!("/columns/{entity_type}")).and_then(Value::as_array)
    else {
        return Ok(fields
            .into_iter()
            .filter(|field| !NOT_DEFAULT.contains(&field.as_str()))
            .collect());
    };
    asked
        .iter()
        .filter_map(Value::as_str)
        .map(|column| {
            if fields.iter().any(|field| field == column) {
                Ok(column.to_owned())
            } else {
                Err(fail(
                    NAME,
                    None,
                    Some(column),
                    format!(
                        "the column {column} is not a field of {entity_type}; its fields are {}",
                        fields.join(", ")
                    ),
                ))
            }
        })
        .collect()
}

/// True when the mapping asks for the relationships table.
pub fn with_relationships(mapping: &Value) -> bool {
    mapping.get("relationships").and_then(Value::as_bool).unwrap_or(true)
}

fn cell(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        Value::Array(items) => items.iter().map(cell).collect::<Vec<_>>().join(" | "),
        other => other.to_string(),
    }
}

fn csv_line(cells: &[String]) -> String {
    let quoted: Vec<String> = cells
        .iter()
        .map(|cell| {
            if cell.contains([',', '"', '\n', '\r']) {
                format!("\"{}\"", cell.replace('"', "\"\""))
            } else {
                cell.clone()
            }
        })
        .collect();
    format!("{}\n", quoted.join(","))
}

/// Splits comma-separated values into rows of cells.
fn csv_rows(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        match (character, quoted) {
            ('"', true) if characters.peek() == Some(&'"') => {
                cell.push('"');
                characters.next();
            }
            ('"', _) => quoted = !quoted,
            (',', false) => row.push(std::mem::take(&mut cell)),
            ('\n', false) => {
                row.push(std::mem::take(&mut cell));
                rows.push(std::mem::take(&mut row));
            }
            (other, _) => cell.push(other),
        }
    }
    rows
}

fn table(version: &str, name: &str, columns: &[String], rows: &[Map<String, Value>]) -> [OutputFile; 2] {
    let mut csv = csv_line(columns);
    for row in rows {
        let cells: Vec<String> = columns
            .iter()
            .map(|column| cell(row.get(column).unwrap_or(&Value::Null)))
            .collect();
        csv.push_str(&csv_line(&cells));
    }
    let document = json!({
        "release": version,
        "table": name,
        "columns": columns,
        "rows": rows,
    });
    [
        OutputFile::text(format!("{name}.csv"), "text/csv", csv),
        OutputFile::json(format!("{name}.json"), "application/json", &document),
    ]
}

fn table_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["release", "table", "columns", "rows"],
        "properties": {
            "release": { "type": "string" },
            "table": { "type": "string", "minLength": 1 },
            "columns": { "type": "array", "minItems": 1, "uniqueItems": true, "items": { "type": "string" } },
            "rows": { "type": "array", "items": { "type": "object" } }
        }
    })
}

impl Output for Tables {
    fn descriptor(&self) -> Value {
        json!({
            "contractVersion": contract_version(),
            "name": NAME,
            "version": "0.1.0",
            "summary": "One flat table for each entity type and one for the relationships, for spreadsheets, reports, and systems that load rows.",
            "reads": ["identity", "records", "relationships", "profile-contract"],
            "mapping": { "schema": {
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "columns": {
                        "description": "The columns of each type's table, in order. A column is a fixed field (key, notation, type, name, status, parent, earlier, successors, bound) or a contract attribute. A type left out takes every fixed field and contract attribute.",
                        "type": "object",
                        "additionalProperties": { "type": "array", "minItems": 1, "uniqueItems": true, "items": { "type": "string" } },
                        "default": {}
                    },
                    "relationships": {
                        "description": "Whether to write the relationships table.",
                        "type": "boolean",
                        "default": true
                    }
                }
            } },
            "writes": [
                { "pattern": "{type}.csv", "mediaType": "text/csv", "description": "One row for each record of the type, ordered by permanent key." },
                { "pattern": "{type}.json", "mediaType": "application/json", "description": "The same table with typed values and the release version." },
                { "pattern": "relationships.csv", "mediaType": "text/csv", "description": "One row for each relationship." },
                { "pattern": "relationships.json", "mediaType": "application/json", "description": "The same table with the release version." }
            ],
            "check": {
                "kind": "json-schema",
                "description": "Each JSON table validates against the table schema, every row has exactly the table's columns, each comma-separated file has the same columns and row count, and each type's keys are those of the release index."
            },
            "carriesVersion": "The release member of each JSON table",
            "referencePage": format!("docs/reference/outputs/{NAME}.md"),
        })
    }

    fn emit(&self, model: &Model, mapping: &Value) -> Result<Vec<OutputFile>, CoreError> {
        check_mapping(self, mapping)?;
        let version = &model.identity.version;
        let mut files = Vec::new();
        for entity_type in model.types() {
            let columns = columns(model, mapping, entity_type)?;
            let mut rows = Vec::new();
            for record in model.records_of(entity_type) {
                let mut row = Map::new();
                for column in &columns {
                    row.insert(column.clone(), field(NAME, model, record, column)?);
                }
                rows.push(row);
            }
            files.extend(table(version, entity_type, &columns, &rows));
        }
        if with_relationships(mapping) {
            let columns: Vec<String> = RELATIONSHIP_COLUMNS.iter().map(|c| (*c).to_owned()).collect();
            let rows: Vec<Map<String, Value>> = model
                .relationships
                .iter()
                .filter_map(|relationship| {
                    json!({
                        "type": relationship.rel_type,
                        "from": relationship.from,
                        "to": relationship.to,
                        "binding": relationship.binding,
                    })
                    .as_object()
                    .cloned()
                })
                .collect();
            files.extend(table(version, "relationships", &columns, &rows));
        }
        Ok(files)
    }

    fn verify(&self, release: &Release) -> Vec<Finding> {
        let mut findings = Vec::new();
        let Ok(validator) = jsonschema::validator_for(&table_schema()) else {
            return vec![Finding::new("output-check-failed", "the table schema is not usable")];
        };
        let index = release.index();
        let mut tables = BTreeSet::new();
        for (file, _) in release.files_of(NAME).filter(|(file, _)| file.strip_suffix(".json").is_some()) {
            let path = format!("{NAME}/{file}");
            let mut found = |slug: &str, detail: String| {
                findings.push(Finding::new(slug, detail).at(&path));
            };
            let document = match release.json(&path) {
                Ok(document) => document,
                Err(finding) => {
                    findings.push(*finding);
                    continue;
                }
            };
            if let Some(error) = validator.iter_errors(&document).next() {
                found("invalid-table", error.to_string());
                continue;
            }
            let name = file.trim_end_matches(".json");
            tables.insert(name.to_owned());
            if document["release"] != release.version() || document["table"] != name {
                found("version-mismatch", format!("{path} does not carry the release version and its own name"));
            }
            let columns: Vec<String> = crate::support::list(&document, "columns").unwrap_or_default();
            let rows = document["rows"].as_array().cloned().unwrap_or_default();
            let ragged = rows.iter().any(|row| {
                row.as_object()
                    .is_none_or(|row| row.keys().cloned().collect::<Vec<_>>() != columns)
            });
            if ragged {
                found("invalid-table", format!("a row of {path} does not have exactly the table's columns"));
            }
            let csv = release
                .file(&format!("{NAME}/{name}.csv"))
                .map(|bytes| csv_rows(&String::from_utf8_lossy(bytes)))
                .unwrap_or_default();
            if csv.first() != Some(&columns) || csv.len() != rows.len() + 1 {
                found("tables-differ", format!("{NAME}/{name}.csv does not match {path}"));
            }
            let expected: Option<BTreeSet<&str>> = index.as_ref().map(|index| {
                index
                    .records
                    .iter()
                    .filter(|record| record.entity_type == name)
                    .map(|record| record.key.as_str())
                    .collect()
            });
            let keys: BTreeSet<&str> = rows.iter().filter_map(|row| row.get("key")?.as_str()).collect();
            if let Some(expected) = expected.filter(|_| columns.iter().any(|c| c == "key"))
                && expected != keys
                && name != "relationships"
            {
                found("records-differ", format!("{path} does not hold exactly the records of the release index"));
            }
        }
        for entity_type in index.iter().flat_map(|index| index.types.keys()) {
            if !tables.contains(entity_type) {
                findings.push(Finding::new(
                    "missing-file",
                    format!("{NAME}/{entity_type}.json is missing"),
                ));
            }
        }
        findings
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comma_separated_values_survive_quotes_commas_and_line_breaks() {
        let cells = vec!["plain".to_owned(), "a, \"b\"\nc".to_owned(), String::new()];
        assert_eq!(csv_rows(&csv_line(&cells)), vec![cells]);
    }
}
