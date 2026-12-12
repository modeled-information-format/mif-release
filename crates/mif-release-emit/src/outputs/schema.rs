//! The `schema` output: a JSON Schema for the manifest, the change list, the
//! release index, and every table.

use mif_release_core::model::Model;
use mif_release_core::output::{Output, OutputFile, check_mapping};
use mif_release_core::release::Release;
use mif_release_core::{CoreError, Finding};
use serde_json::{Map, Value, json};

use crate::outputs::tables;
use crate::support::contract_version;

const NAME: &str = "schema";
const MEDIA_TYPE: &str = "application/schema+json";
const KEY_PATTERN: &str = "^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$";

/// The `schema` output.
pub struct Schema;

/// The schema of one column of a type's table.
fn column_schema(model: &Model, entity_type: &str, column: &str) -> Value {
    let key = json!({ "type": "string", "pattern": KEY_PATTERN });
    let keys = json!({ "type": "array", "items": key });
    let is_status = model
        .profile
        .types
        .get(entity_type)
        .is_some_and(|shape| shape.status.attribute == column);
    match column {
        "key" => key,
        "notation" | "type" | "name" => json!({ "type": "string" }),
        "parent" => json!({ "oneOf": [key, { "type": "null" }] }),
        "earlier" => json!({ "type": "array", "items": { "type": "string" } }),
        "successors" | "bound" => keys,
        _ if is_status || column == "status" => {
            json!({ "enum": ["proposed", "accepted", "retiring", "retired"] })
        }
        attribute => {
            // A contract attribute takes the schema the ontology gives it,
            // and may be absent from a record, which a table writes as null.
            let mut declared = model
                .ontology
                .properties(entity_type)
                .get(attribute)
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            declared.shift_remove("description");
            json!({ "anyOf": [Value::Object(declared), { "type": "null" }] })
        }
    }
}

/// The schema of one table: its columns, in order, each with its type.
fn table_schema(version: &str, name: &str, columns: &[(String, Value)]) -> Value {
    let names: Vec<&str> = columns.iter().map(|(name, _)| name.as_str()).collect();
    let properties: Map<String, Value> = columns.iter().cloned().collect();
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "title": format!("The {name} table"),
        "x-release": version,
        "type": "object",
        "additionalProperties": false,
        "required": ["release", "table", "columns", "rows"],
        "properties": {
            "release": { "const": version },
            "table": { "const": name },
            "columns": { "const": names },
            "rows": {
                "type": "array",
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": names,
                    "properties": properties,
                }
            }
        }
    })
}

impl Output for Schema {
    fn descriptor(&self) -> Value {
        json!({
            "contractVersion": contract_version(),
            "name": NAME,
            "version": "0.1.0",
            "summary": "A JSON Schema for the manifest, the change list, the release index, and each table, so a consumer can validate what it reads without this tool.",
            "reads": ["identity", "ontology", "profile-contract"],
            "mapping": { "schema": {
                "type": "object",
                "additionalProperties": false,
                "properties": {}
            } },
            "writes": [
                { "pattern": "*.schema.json", "mediaType": MEDIA_TYPE, "description": "The schemas of the release's own files: manifest, changes, and index." },
                { "pattern": "tables/{type}.schema.json", "mediaType": MEDIA_TYPE, "description": "The schema of one JSON table, when the profile emits tables." },
                { "pattern": "tables/relationships.schema.json", "mediaType": MEDIA_TYPE, "description": "The schema of the relationships table." }
            ],
            "check": {
                "kind": "meta-schema",
                "description": "Each file is itself a valid JSON Schema, and each table the release holds validates against its schema."
            },
            "carriesVersion": "The x-release member of each table schema",
            "referencePage": format!("docs/reference/outputs/{NAME}.md"),
        })
    }

    /// The schemas describe the release; they carry no record.
    fn selects(&self, _model: &Model, _mapping: &Value) -> Vec<String> {
        Vec::new()
    }

    fn emit(&self, model: &Model, mapping: &Value) -> Result<Vec<OutputFile>, CoreError> {
        check_mapping(self, mapping)?;
        let mut files = Vec::new();
        for name in ["manifest", "changes", "index"] {
            let file = format!("{name}.schema.json");
            let schema = mif_release_core::schema::schema(&file)?;
            files.push(OutputFile::json(file, MEDIA_TYPE, &schema));
        }
        let version = &model.identity.version;
        if let Some(tables_mapping) = model.profile.outputs.get("tables") {
            for entity_type in model.types() {
                let columns: Vec<(String, Value)> = tables::columns(model, tables_mapping, entity_type)?
                    .into_iter()
                    .map(|column| {
                        let schema = column_schema(model, entity_type, &column);
                        (column, schema)
                    })
                    .collect();
                files.push(OutputFile::json(
                    format!("tables/{entity_type}.schema.json"),
                    MEDIA_TYPE,
                    &table_schema(version, entity_type, &columns),
                ));
            }
            if tables::with_relationships(tables_mapping) {
                let key = json!({ "type": "string", "pattern": KEY_PATTERN });
                let columns = [
                    ("type".to_owned(), json!({ "type": "string" })),
                    ("from".to_owned(), key.clone()),
                    ("to".to_owned(), key),
                    ("binding".to_owned(), json!({ "type": "boolean" })),
                ];
                files.push(OutputFile::json(
                    "tables/relationships.schema.json",
                    MEDIA_TYPE,
                    &table_schema(version, "relationships", &columns),
                ));
            }
        }
        Ok(files)
    }

    fn verify(&self, release: &Release) -> Vec<Finding> {
        let mut findings = Vec::new();
        for (file, _) in release.files_of(NAME) {
            let path = format!("{NAME}/{file}");
            let schema = match release.json(&path) {
                Ok(schema) => schema,
                Err(finding) => {
                    findings.push(*finding);
                    continue;
                }
            };
            // The release's own schemas refer to one another by address;
            // they are checked against the meta-schema, not compiled alone.
            if let Err(error) = jsonschema::meta::validate(&schema) {
                findings.push(Finding::new("invalid-schema", format!("{path}: {error}")).at(&path));
                continue;
            }
            let Some(table) = file.strip_prefix("tables/").map(|f| f.trim_end_matches(".schema.json"))
            else {
                continue;
            };
            let table_path = format!("tables/{table}.json");
            let (Ok(validator), Ok(document)) = (jsonschema::validator_for(&schema), release.json(&table_path))
            else {
                continue;
            };
            if let Some(error) = validator.iter_errors(&document).next() {
                findings.push(
                    Finding::new(
                        "invalid-table",
                        format!("{table_path} does not validate against {path}: {error} at {}", error.instance_path()),
                    )
                    .at(&table_path),
                );
            }
        }
        if release.file(&format!("{NAME}/manifest.schema.json")).is_none() {
            findings.push(Finding::new("missing-file", format!("{NAME}/manifest.schema.json is missing")));
        }
        findings
    }
}
