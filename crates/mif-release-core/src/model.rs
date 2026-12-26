//! The release model: what every output reads.
//!
//! An output reads this and nothing else. It never reads the source vault or
//! another output's files.

use serde_json::{Map, Value, json};

use crate::consumers::Consumers;
use crate::ontology::Ontology;
use crate::profile::{Profile, Status};

/// The names [`Model::field`] gives a meaning of its own, whatever the
/// contract of a type holds.
pub(crate) const FIXED_FIELDS: [&str; 9] = [
    "key",
    "notation",
    "type",
    "name",
    "status",
    "parent",
    "earlier",
    "successors",
    "bound",
];

/// The identity of a release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    /// The release version.
    pub version: String,
    /// The release this one follows.
    pub previous_version: Option<String>,
    /// The committer date of the source commit, in Coordinated Universal Time.
    pub date: String,
    /// The commit the release was built from.
    pub source_commit: String,
    /// The source repository, when the build names one.
    pub source_repository: Option<String>,
}

/// The commit a release is built from. Read from git unless the caller
/// supplies it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceIdentity {
    /// The commit hash, 40 or 64 hexadecimal digits.
    pub commit: String,
    /// The committer date, as `YYYY-MM-DDTHH:MM:SSZ`.
    pub date: String,
    /// The source repository, when it is to be named in the manifest.
    pub repository: Option<String>,
}

/// One selected record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    /// The permanent key: the document `id`.
    pub key: String,
    /// The entity type.
    pub entity_type: String,
    /// The notation: the `entity_id`.
    pub notation: String,
    /// Earlier notations, oldest first as the source lists them.
    pub earlier_notations: Vec<String>,
    /// The record's name.
    pub name: String,
    /// The release status.
    pub status: Status,
    /// The entity block's attributes, without `name`, `entity_type`,
    /// `entity_id`, and the attributes the profile leaves out.
    pub attributes: Map<String, Value>,
    /// The permanent key of the parent, for a type with a hierarchy.
    pub parent: Option<String>,
    /// The permanent keys of the records that replace this one.
    pub successors: Vec<String>,
    /// The body text of the document.
    pub body: String,
    /// The JSON-LD projection, without the attributes the profile leaves out.
    pub document: Value,
    /// The file the record was read from, relative to the source root.
    pub path: String,
}

impl Record {
    /// The value the entity block holds under `name`, with the three
    /// attributes kept as fields of their own. Null when it holds none.
    pub fn attribute(&self, name: &str) -> Value {
        match name {
            "name" => json!(self.name),
            "entity_id" => json!(self.notation),
            "entity_type" => json!(self.entity_type),
            other => self.attributes.get(other).cloned().unwrap_or(Value::Null),
        }
    }
}

/// One relationship carried into the release, with a permanent key at each
/// end.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Relationship {
    /// The relationship type.
    pub rel_type: String,
    /// The permanent key it starts at.
    pub from: String,
    /// The permanent key it ends at.
    pub to: String,
    /// True when it binds a rule to what it governs.
    pub binding: bool,
}

/// The release model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Model {
    /// The release's identity.
    pub identity: Identity,
    /// The profile.
    pub profile: Profile,
    /// The resolved ontology.
    pub ontology: Ontology,
    /// The consumer registry.
    pub consumers: Consumers,
    /// The selected records, ordered by permanent key.
    pub records: Vec<Record>,
    /// The relationships, ordered by type, then each end.
    pub relationships: Vec<Relationship>,
}

impl Model {
    /// The record with this permanent key.
    pub fn record(&self, key: &str) -> Option<&Record> {
        self.records
            .binary_search_by(|record| record.key.as_str().cmp(key))
            .ok()
            .and_then(|index| self.records.get(index))
    }

    /// The records of one entity type, ordered by permanent key.
    pub fn records_of<'a>(&'a self, entity_type: &'a str) -> impl Iterator<Item = &'a Record> {
        self.records
            .iter()
            .filter(move |record| record.entity_type == entity_type)
    }

    /// The selected entity types, in the profile's order.
    pub fn types(&self) -> &[String] {
        &self.profile.selection.types
    }

    /// True when the type forms a hierarchy.
    pub fn has_hierarchy(&self, entity_type: &str) -> bool {
        self.profile
            .types
            .get(entity_type)
            .is_some_and(|shape| shape.parent.is_some())
    }

    /// The field names an output's mapping may use for a type: the fixed
    /// ones, then the type's contract attributes.
    pub fn fields(&self, entity_type: &str) -> Vec<String> {
        let mut fields: Vec<String> = ["key", "notation", "type", "name", "status"]
            .iter()
            .map(|field| (*field).to_owned())
            .collect();
        if self.has_hierarchy(entity_type) {
            fields.push("parent".to_owned());
        }
        fields.extend(["earlier", "successors", "bound"].map(str::to_owned));
        for attribute in self.profile.contract(entity_type) {
            if !fields.contains(attribute) {
                fields.push(attribute.clone());
            }
        }
        fields
    }

    /// The value of one field of a record, as an output writes it.
    ///
    /// The fixed fields are `key`, `notation`, `type`, `name`, `status` (the
    /// release status), `parent` (the parent's permanent key), `earlier` (the
    /// earlier notations), `successors` (permanent keys), and `bound` (the
    /// permanent keys this record binds). Any other name is a contract
    /// attribute of the record's type; the one that holds the status gives
    /// the release status, as the index does. Returns `None` for a name that is
    /// neither: an output may carry nothing outside the contract.
    pub fn field(&self, record: &Record, name: &str) -> Option<Value> {
        let value = match name {
            "key" => json!(record.key),
            "notation" => json!(record.notation),
            "type" => json!(record.entity_type),
            "name" => json!(record.name),
            "status" => json!(record.status.as_str()),
            "parent" => json!(record.parent),
            "earlier" => json!(record.earlier_notations),
            "successors" => json!(record.successors),
            "bound" => json!(
                self.relationships
                    .iter()
                    .filter(|relationship| relationship.binding && relationship.from == record.key)
                    .map(|relationship| relationship.to.as_str())
                    .collect::<Vec<_>>()
            ),
            attribute => {
                if !self
                    .profile
                    .contract(&record.entity_type)
                    .iter()
                    .any(|a| a == attribute)
                {
                    return None;
                }
                let shape = self.profile.types.get(&record.entity_type);
                if shape.is_some_and(|shape| shape.status.attribute == attribute) {
                    json!(record.status.as_str())
                } else {
                    record.attribute(attribute)
                }
            },
        };
        Some(value)
    }

    /// Counts of records by type and status, as the manifest holds them.
    pub fn record_counts(&self) -> Value {
        let mut counts = Map::new();
        for entity_type in self.types() {
            let mut entry = Map::new();
            entry.insert(
                "total".to_owned(),
                json!(self.records_of(entity_type).count()),
            );
            for status in Status::ALL {
                let count = self
                    .records_of(entity_type)
                    .filter(|record| record.status == status)
                    .count();
                entry.insert(status.as_str().to_owned(), json!(count));
            }
            counts.insert(entity_type.clone(), Value::Object(entry));
        }
        Value::Object(counts)
    }

    /// Counts of relationships by type, as the manifest holds them.
    pub fn relationship_counts(&self) -> Value {
        let mut counts = Map::new();
        for rule in &self.profile.relationships {
            let count = self
                .relationships
                .iter()
                .filter(|relationship| relationship.rel_type == rule.rel_type)
                .count();
            counts.insert(rule.rel_type.clone(), json!(count));
        }
        Value::Object(counts)
    }
}
