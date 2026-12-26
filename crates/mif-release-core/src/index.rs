//! The release index: `index.json`, the release model in brief.
//!
//! The build writes it so that the next release can be compared with this
//! one from the release directory alone, and so that a loader has every
//! record's key, notation, status, and contract attributes in one file.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::model::{Record, Relationship};
use crate::output::{Outputs, version_of};
use crate::profile::{Profile, Status};

/// What the index holds for one entity type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexType {
    /// The contract attributes.
    pub contract: Vec<String>,
    /// The attribute that holds the status.
    pub status_attribute: String,
    /// The attribute that names the parent, for a type with a hierarchy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_attribute: Option<String>,
}

/// One output of the release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexOutput {
    /// The output's name.
    pub name: String,
    /// The output's version.
    pub version: String,
    /// The checksum of the output's mapping in the profile. Absent from a
    /// release of a format version below 0.3.0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mapping_sha256: Option<String>,
}

/// What the index holds for one record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexRecord {
    /// The permanent key.
    pub key: String,
    /// The entity type.
    #[serde(rename = "type")]
    pub entity_type: String,
    /// The notation.
    pub notation: String,
    /// Earlier notations.
    pub earlier_notations: Vec<String>,
    /// The record's name.
    pub name: String,
    /// The release status.
    pub status: Status,
    /// The parent's permanent key.
    pub parent: Option<String>,
    /// The permanent keys of the records that replace this one.
    pub successors: Vec<String>,
    /// The contract attributes, and any other attribute the profile gives a
    /// kind of change, as the source holds them.
    pub attributes: Map<String, Value>,
    /// The checksum of the record's whole projection.
    pub sha256: String,
}

/// One relationship of the release.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct IndexRelationship {
    /// The relationship type.
    #[serde(rename = "type")]
    pub rel_type: String,
    /// The permanent key it starts at.
    pub from: String,
    /// The permanent key it ends at.
    pub to: String,
    /// True when it binds a rule to what it governs.
    pub binding: bool,
}

/// The release index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Index {
    /// The version of the release format.
    pub format_version: String,
    /// The release version.
    pub version: String,
    /// The contract of each selected type.
    pub types: BTreeMap<String, IndexType>,
    /// The outputs of the release.
    pub outputs: Vec<IndexOutput>,
    /// Every record, ordered by permanent key.
    pub records: Vec<IndexRecord>,
    /// Every relationship, ordered.
    pub relationships: Vec<IndexRelationship>,
}

impl Index {
    /// The index of a set of records under a profile.
    pub fn of(
        profile: &Profile,
        records: &[Record],
        relationships: &[Relationship],
        version: &str,
        outputs: &Outputs,
    ) -> Self {
        let types = profile
            .selection
            .types
            .iter()
            .filter_map(|entity_type| {
                let shape = profile.types.get(entity_type)?;
                Some((
                    entity_type.clone(),
                    IndexType {
                        contract: shape.contract.clone(),
                        status_attribute: shape.status.attribute.clone(),
                        parent_attribute: shape.parent.as_ref().map(|p| p.attribute.clone()),
                    },
                ))
            })
            .collect();
        let mut listed: Vec<IndexOutput> = profile
            .outputs
            .iter()
            .filter_map(|(name, mapping)| {
                Some(IndexOutput {
                    name: name.clone(),
                    version: version_of(outputs.get(name)?),
                    mapping_sha256: Some(crate::text::sha256(&crate::text::json_bytes(&sorted(
                        mapping,
                    )))),
                })
            })
            .collect();
        listed.sort_by(|a, b| a.name.cmp(&b.name));
        Self {
            format_version: crate::interfaces::version_of("release-format").unwrap_or_default(),
            version: version.to_owned(),
            types,
            outputs: listed,
            records: records
                .iter()
                .map(|record| index_record(profile, record))
                .collect(),
            relationships: relationships
                .iter()
                .map(|relationship| IndexRelationship {
                    rel_type: relationship.rel_type.clone(),
                    from: relationship.from.clone(),
                    to: relationship.to.clone(),
                    binding: relationship.binding,
                })
                .collect(),
        }
    }

    /// The record with this permanent key.
    pub fn record(&self, key: &str) -> Option<&IndexRecord> {
        self.records.iter().find(|record| record.key == key)
    }
}

/// The value with the members of every object in the order of their names, so
/// that a mapping written in another order has the same checksum.
fn sorted(value: &Value) -> Value {
    match value {
        Value::Object(members) => {
            let members: BTreeMap<&String, Value> = members
                .iter()
                .map(|(name, member)| (name, sorted(member)))
                .collect();
            members
                .into_iter()
                .map(|(name, member)| (name.clone(), member))
                .collect()
        },
        Value::Array(items) => items.iter().map(sorted).collect(),
        other => other.clone(),
    }
}

fn index_record(profile: &Profile, record: &Record) -> IndexRecord {
    let mut attributes = Map::new();
    if let Some(shape) = profile.types.get(&record.entity_type) {
        for attribute in shape.contract.iter().chain(shape.changes.keys()) {
            // An attribute left out of the release has no place here. Held as
            // null, it would be compared with the previous release, and the
            // change list would publish the value it had.
            if attributes.contains_key(attribute) || shape.omit.contains(attribute) {
                continue;
            }
            let value = if *attribute == shape.status.attribute {
                Value::String(record.status.as_str().to_owned())
            } else {
                record.attribute(attribute)
            };
            attributes.insert(attribute.clone(), value);
        }
    }
    IndexRecord {
        key: record.key.clone(),
        entity_type: record.entity_type.clone(),
        notation: record.notation.clone(),
        earlier_notations: record.earlier_notations.clone(),
        name: record.name.clone(),
        status: record.status,
        parent: record.parent.clone(),
        successors: record.successors.clone(),
        attributes,
        sha256: crate::text::sha256(&crate::text::json_bytes(&record.document)),
    }
}
