//! The `graph` output: the canonical JSON-LD of every record.

use std::collections::{BTreeMap, BTreeSet};

use mif_frontmatter::{CONTEXT_URL, FrontmatterShape};
use mif_release_core::model::Model;
use mif_release_core::output::{Output, OutputFile, check_mapping};
use mif_release_core::release::Release;
use mif_release_core::{CoreError, Finding};
use mif_schema::MifSchemaError;
use serde_json::{Value, json};

use crate::support::contract_version;

const NAME: &str = "graph";
const FILE: &str = "records.jsonld";
/// The output version that did not carry `sources` yet.
const WITHOUT_SOURCES: &str = "0.1.0";

/// The `graph` output.
pub struct Graph;

impl Output for Graph {
    fn descriptor(&self) -> Value {
        json!({
            "contractVersion": contract_version(),
            "name": NAME,
            "version": "0.2.0",
            "summary": "The JSON-LD projection of every record, in one file, for a reader that wants the whole model with every attribute.",
            "reads": ["identity", "records"],
            "mapping": { "schema": {
                "type": "object",
                "additionalProperties": false,
                "properties": {}
            } },
            "writes": [
                { "pattern": FILE, "mediaType": "application/ld+json",
                  "description": "Every record's projection under @graph, ordered by permanent key, and the source path of each under sources." }
            ],
            "check": {
                "kind": "round-trip",
                "description": "Each record is a valid MIF document and projects back to markdown and forward again without loss; the keys, and those that have a source path, are those of the release index."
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
            "sources": model
                .records
                .iter()
                .map(|record| (record.key.as_str(), record.path.as_str()))
                .collect::<BTreeMap<_, _>>(),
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
            if let Some(error) = invalid_document(record) {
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
        findings.extend(check_sources(release, &document, &keys, &path));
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

/// What makes `record` an invalid MIF document, apart from the form of a date or
/// an address.
///
/// `mif-schema` did not test that form before 0.19.1, so a release published
/// by an earlier build may hold a value it now refuses. That release can never
/// be corrected, and the next one cannot be built from it unless it verifies.
/// `check` tests the form, so no new release holds such a value.
fn invalid_document(record: &Value) -> Option<MifSchemaError> {
    match mif_schema::validate_document(record) {
        Ok(()) => None,
        Err(MifSchemaError::Invalid(mut errors)) => {
            errors.retain(|error| !is_format_error(error));
            (!errors.is_empty()).then_some(MifSchemaError::Invalid(errors))
        },
        Err(error) => Some(error),
    }
}

/// Whether `error` says that a value does not have the format its schema
/// names. The formats are all that the MIF document schema uses, and none is
/// in an alternative that would report it in other words.
fn is_format_error(error: &str) -> bool {
    ["date-time", "date", "uri"]
        .iter()
        .any(|format| error.ends_with(&format!(" is not a \"{format}\"")))
}

/// Whether `path` is one of a file under the root of its source, as the build
/// writes them.
fn is_source_path(path: &str) -> bool {
    path.split('/').all(|part| !matches!(part, "" | "." | ".."))
}

/// Checks that every record, and nothing else, has a source path, and that no
/// two records have the same one. A release made before the output carried them
/// has none.
fn check_sources(
    release: &Release,
    document: &Value,
    keys: &BTreeSet<String>,
    path: &str,
) -> Option<Finding> {
    let outputs = release.manifest["outputs"].as_array();
    let without = outputs
        .into_iter()
        .flatten()
        .any(|output| output["name"] == NAME && output["version"] == WITHOUT_SOURCES);
    if without && document.get("sources").is_none() {
        return None;
    }
    let sources = document.get("sources").and_then(Value::as_object);
    let complete = sources.is_some_and(|sources| {
        let paths: BTreeSet<&str> = sources
            .values()
            .filter_map(Value::as_str)
            .filter(|path| is_source_path(path))
            .collect();
        sources.keys().eq(keys) && paths.len() == sources.len()
    });
    (!complete).then(|| {
        Finding::new(
            "sources-differ",
            format!("{path} does not give a source path of its own to exactly the records it holds"),
        )
        .at(path)
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    /// A release whose graph output, of `version`, has no records and the
    /// `sources` given.
    fn release(version: &str, sources: Option<Value>) -> Release {
        let mut document = json!({ "release": "1.0.0", "@graph": [] });
        if let Some(sources) = sources {
            document["sources"] = sources;
        }
        Release {
            manifest: json!({
                "release": { "version": "1.0.0" },
                "outputs": [{ "name": NAME, "version": version }],
            }),
            files: BTreeMap::from([(
                format!("{NAME}/{FILE}"),
                document.to_string().into_bytes(),
            )]),
            manifest_sha256: String::new(),
        }
    }

    #[test]
    fn a_release_made_before_sources_were_carried_still_verifies() {
        assert!(Graph.verify(&release(WITHOUT_SOURCES, None)).is_empty());
        assert_eq!(Graph.verify(&release("0.2.0", None)).len(), 1);
    }

    #[test]
    fn a_source_path_stays_under_its_root_and_is_of_one_record() {
        let differs = |first: &str, second: &str| {
            let release = release("0.2.0", Some(json!({ "a": first, "b": second })));
            let document = json!({ "sources": { "a": first, "b": second } });
            let keys = ["a", "b"].map(str::to_owned).into();
            check_sources(&release, &document, &keys, FILE).is_some()
        };
        assert!(!differs("x/a.md", "x/b.md"));
        assert!(differs("x/a.md", "x/a.md"));
        for path in ["", "/a.md", "../a.md", "x/../a.md", "x/./a.md", "x//a.md"] {
            assert!(differs(path, "b.md"), "{path}");
        }
    }

    #[test]
    fn sources_name_the_records_and_nothing_else() {
        assert!(Graph.verify(&release("0.2.0", Some(json!({})))).is_empty());
        let stray = json!({ "64a5548b-7f07-50bc-9878-81a825b97b9e": "a.md" });
        assert_eq!(Graph.verify(&release("0.2.0", Some(stray))).len(), 1);
    }

    fn a_record() -> Value {
        json!({
            "@context": CONTEXT_URL,
            "@type": "Concept",
            "@id": "urn:mif:64a5548b-7f07-50bc-9878-81a825b97b9e",
            "conceptType": "semantic",
            "content": "Text.",
            "created": "2026-03-09T09:00:00Z",
        })
    }

    #[test]
    fn a_published_value_without_the_right_format_is_not_reported() {
        assert!(invalid_document(&a_record()).is_none());
        let old = [
            ("created", json!("2026-07-02T10:30:00")),
            ("ontology", json!({ "id": "a", "uri": "ontologies/a" })),
            (
                "citations",
                json!([{ "@type": "Citation", "citationType": "documentation",
                         "citationRole": "supports", "title": "A",
                         "url": "https://example.org/", "date": "soon" }]),
            ),
        ];
        for (name, value) in old {
            let mut record = a_record();
            record[name] = value;
            let refused = mif_schema::validate_document(&record).unwrap_err();
            assert_eq!(refused.messages().len(), 1, "{refused}");
            assert!(invalid_document(&record).is_none(), "{refused}");
        }
    }

    #[test]
    fn any_other_error_beside_a_format_is_still_reported() {
        let mut record = a_record();
        record["created"] = json!("soon");
        record["conceptType"] = json!("no such type");
        let error = invalid_document(&record).unwrap();
        assert_eq!(error.messages().len(), 1, "{error}");
        assert!(error.to_string().contains("no such type"), "{error}");
        record["created"] = json!(5);
        let error = invalid_document(&record).unwrap();
        assert_eq!(error.messages().len(), 2, "{error}");
    }
}
