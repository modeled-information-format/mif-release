//! The `graph` output: the canonical JSON-LD of every record.

use std::collections::BTreeSet;

use mif_frontmatter::{CONTEXT_URL, FrontmatterShape};
use mif_release_core::model::Model;
use mif_release_core::output::{Output, OutputFile, check_mapping};
use mif_release_core::release::Release;
use mif_release_core::{CoreError, Finding};
use serde_json::{Value, json};

use crate::support::contract_version;

const NAME: &str = "graph";
const FILE: &str = "records.jsonld";

/// The `graph` output.
pub struct Graph;

impl Output for Graph {
    fn descriptor(&self) -> Value {
        json!({
            "contractVersion": contract_version(),
            "name": NAME,
            "version": "0.1.0",
            "summary": "The JSON-LD projection of every record, in one file, for a reader that wants the whole model with every attribute.",
            "reads": ["identity", "records"],
            "mapping": { "schema": {
                "type": "object",
                "additionalProperties": false,
                "properties": {}
            } },
            "writes": [
                { "pattern": FILE, "mediaType": "application/ld+json",
                  "description": "Every record's projection under @graph, ordered by permanent key." }
            ],
            "check": {
                "kind": "round-trip",
                "description": "Each record is a valid MIF document and projects back to markdown and forward again without loss; the keys are those of the release index."
            },
            "carriesVersion": "The release member of records.jsonld",
            "referencePage": format!("docs/reference/outputs/{NAME}.md"),
        })
    }

    fn emit(&self, model: &Model, mapping: &Value) -> Result<Vec<OutputFile>, CoreError> {
        check_mapping(self, mapping)?;
        let records: Vec<&Value> = model.records.iter().map(|record| &record.document).collect();
        let document = json!({
            "@context": CONTEXT_URL,
            "release": model.identity.version,
            "@graph": records,
        });
        Ok(vec![OutputFile::json(FILE, "application/ld+json", &document)])
    }

    fn verify(&self, release: &Release) -> Vec<Finding> {
        let path = format!("{NAME}/{FILE}");
        let document = match release.json(&path) {
            Ok(document) => document,
            Err(finding) => return vec![*finding],
        };
        let mut findings = Vec::new();
        if document.get("release").and_then(Value::as_str) != Some(release.version()) {
            findings.push(
                Finding::new("version-mismatch", format!("{path} does not carry the release version"))
                    .at(&path),
            );
        }
        let mut keys = BTreeSet::new();
        for record in document.get("@graph").and_then(Value::as_array).into_iter().flatten() {
            let key = record
                .get("@id")
                .and_then(Value::as_str)
                .and_then(|id| id.strip_prefix("urn:mif:"))
                .unwrap_or_default()
                .to_owned();
            let mut found = |slug: &str, detail: String| {
                findings.push(Finding::new(slug, detail).at(&path).key(&key));
            };
            if let Err(error) = mif_schema::validate_document(record) {
                found("invalid-mif-document", error.to_string());
            }
            if let Err(error) =
                mif_frontmatter::jsonld_roundtrip_lossless(record, FrontmatterShape::V1Canonical)
            {
                found("lossy-round-trip", error.to_string());
            }
            if !keys.insert(key.clone()) {
                found("duplicate-key", format!("{key} appears more than once"));
            }
        }
        if let Some(index) = release.index() {
            let expected: BTreeSet<String> = index.records.into_iter().map(|record| record.key).collect();
            if expected != keys {
                findings.push(
                    Finding::new(
                        "records-differ",
                        format!("{path} does not hold exactly the records of the release index"),
                    )
                    .at(&path),
                );
            }
        }
        findings
    }
}
