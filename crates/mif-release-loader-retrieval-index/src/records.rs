//! The records of a release as documents for the index.

use std::collections::BTreeMap;

use mif_frontmatter::{FrontmatterShape, jsonld_to_md, serialize_markdown};
use mif_release_core::index::{Index, IndexRecord};
use mif_release_core::profile::Status;
use mif_release_loader::{LoadError, Run};
use mif_retrieval_core::Instant;
use mif_retrieval_ingest::Document;
use serde_json::Value;

use crate::NAME;

fn refuse(detail: impl Into<String>) -> LoadError {
    LoadError::release(NAME, detail)
}

/// The records of a release.
pub struct Records {
    /// Each record's document and its entry in the release's index.
    pub all: Vec<(Document, IndexRecord)>,
    /// The date of the release.
    pub date: Instant,
    /// The end of its validity that a record itself states, by its key.
    pub ends: BTreeMap<String, Instant>,
}

impl Records {
    /// Reads the records of the `graph` output.
    pub fn of(run: &Run<'_>) -> Result<Self, LoadError> {
        let files = run.output(NAME, "graph")?;
        let graph = files
            .get("records.jsonld")
            .ok_or_else(|| refuse("the graph output has no records.jsonld"))?;
        let graph: Value = serde_json::from_slice(graph)
            .map_err(|error| refuse(format!("graph/records.jsonld is not JSON: {error}")))?;
        let sources = graph["sources"].as_object().ok_or_else(|| {
            refuse("graph/records.jsonld does not give the source path of each record; build the release with graph output version 0.2.0 or later")
        })?;
        let date = run.release.manifest["release"]["date"]
            .as_str()
            .and_then(|date| Instant::parse(date).ok())
            .ok_or_else(|| refuse("the release has no date that can be read"))?;
        let Index { records, .. } = run
            .release
            .index()
            .ok_or_else(|| refuse("the release has no readable index"))?;
        let projections: BTreeMap<&str, &Value> = graph["@graph"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|record| Some((record["@id"].as_str()?.strip_prefix("urn:mif:")?, record)))
            .collect();
        let ends = projections.iter().filter_map(|(key, record)| {
            let end = record["temporal"]["validUntil"].as_str()?;
            Some(((*key).to_owned(), Instant::parse(end).ok()?))
        });
        let ends = ends.collect();
        let all = records
            .into_iter()
            .map(|record| {
                let key = record.key.as_str();
                let projection = projections.get(key);
                let path = sources.get(key).and_then(Value::as_str);
                let (Some(projection), Some(path)) = (projection, path) else {
                    return Err(refuse(format!(
                        "the graph output does not hold the record {key}"
                    )));
                };
                let document = Document {
                    path: path.to_owned(),
                    markdown: markdown(key, projection)?,
                    retired: (record.status == Status::Retired).then_some(date),
                };
                Ok((document, record))
            })
            .collect::<Result<_, _>>()?;
        Ok(Self { all, date, ends })
    }
}

/// The Markdown a record was projected from.
fn markdown(key: &str, projection: &Value) -> Result<String, LoadError> {
    let error = |error: mif_frontmatter::FrontmatterError| {
        refuse(format!("the record {key} is not a MIF document: {error}"))
    };
    let (frontmatter, body) =
        jsonld_to_md(projection, FrontmatterShape::V1Canonical).map_err(error)?;
    serialize_markdown(&frontmatter, &body).map_err(error)
}
