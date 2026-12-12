//! The release index, arranged for the pages: records by key, children by
//! parent, and one order for people to read records in.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use mif_release_core::index::{Index, IndexRecord};
use mif_release_core::profile::Status;

use crate::doc::{self, Inline, Line};

/// The index of a release, with the lookups the pages need.
pub struct Model<'a> {
    /// The index itself.
    pub index: &'a Index,
    by_key: BTreeMap<&'a str, &'a IndexRecord>,
    children: BTreeMap<&'a str, Vec<&'a IndexRecord>>,
}

/// One part of a notation: a run of digits, or a run of anything else.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Part<'a> {
    /// Digits, as their count without leading zeros and then the digits, so
    /// that a longer number sorts after a shorter one.
    Number(usize, &'a str),
    /// Anything else.
    Text(&'a str),
}

/// A notation cut into runs of digits and runs of other characters.
fn parts(notation: &str) -> Vec<Part<'_>> {
    let mut found = Vec::new();
    let mut rest = notation;
    while let Some(first) = rest.chars().next() {
        let digits = first.is_ascii_digit();
        let end = rest
            .find(|c: char| c.is_ascii_digit() != digits)
            .unwrap_or(rest.len());
        let (run, after) = rest.split_at(end);
        if digits {
            let significant = run.trim_start_matches('0');
            found.push(Part::Number(significant.len(), significant));
        } else {
            found.push(Part::Text(run));
        }
        rest = after;
    }
    found
}

/// The order of two records for people: by notation, with numbers within a
/// notation compared as numbers, then by permanent key.
pub fn by_notation(a: &IndexRecord, b: &IndexRecord) -> Ordering {
    parts(&a.notation)
        .cmp(&parts(&b.notation))
        .then_with(|| a.notation.cmp(&b.notation))
        .then_with(|| a.key.cmp(&b.key))
}

/// A record's notation and name, as a person names it.
pub fn label(record: &IndexRecord) -> String {
    format!("{} {}", record.notation, record.name)
}

impl<'a> Model<'a> {
    /// The model of an index.
    pub fn new(index: &'a Index) -> Self {
        let by_key: BTreeMap<&str, &IndexRecord> = index
            .records
            .iter()
            .map(|record| (record.key.as_str(), record))
            .collect();
        let mut children: BTreeMap<&str, Vec<&IndexRecord>> = BTreeMap::new();
        for record in &index.records {
            if let Some(parent) = record.parent.as_deref() {
                children.entry(parent).or_default().push(record);
            }
        }
        for held in children.values_mut() {
            held.sort_by(|a, b| by_notation(a, b));
        }
        Self {
            index,
            by_key,
            children,
        }
    }

    /// The record with a permanent key.
    pub fn record(&self, key: &str) -> Option<&'a IndexRecord> {
        self.by_key.get(key).copied()
    }

    /// The children of a record, ordered by notation.
    pub fn children(&self, key: &str) -> &[&'a IndexRecord] {
        self.children.get(key).map_or(&[], Vec::as_slice)
    }

    /// Every entity type that has a record or a contract, in order.
    pub fn types(&self) -> BTreeSet<&'a str> {
        let listed = self.index.types.keys().map(String::as_str);
        listed
            .chain(
                self.index
                    .records
                    .iter()
                    .map(|record| record.entity_type.as_str()),
            )
            .collect()
    }

    /// The records of one entity type, ordered by notation.
    pub fn of_type(&self, entity_type: &str) -> Vec<&'a IndexRecord> {
        let mut records: Vec<&IndexRecord> = self
            .index
            .records
            .iter()
            .filter(|record| record.entity_type == entity_type)
            .collect();
        records.sort_by(|a, b| by_notation(a, b));
        records
    }

    /// The entity types that have a hierarchy, in order.
    pub fn hierarchies(&self) -> Vec<&'a str> {
        let index = self.index;
        let with_parent = index
            .types
            .iter()
            .filter(|(_, shape)| shape.parent_attribute.is_some());
        with_parent.map(|(name, _)| name.as_str()).collect()
    }

    /// Whether an entity type has a hierarchy.
    pub fn has_hierarchy(&self, entity_type: &str) -> bool {
        self.index
            .types
            .get(entity_type)
            .is_some_and(|shape| shape.parent_attribute.is_some())
    }

    /// Every relationship type, in order.
    pub fn relationship_types(&self) -> BTreeSet<&'a str> {
        self.index
            .relationships
            .iter()
            .map(|relationship| relationship.rel_type.as_str())
            .collect()
    }

    /// The records at the given keys, without repeats, ordered by notation.
    /// A key the release holds no record for is left out.
    pub fn sorted(&self, keys: impl Iterator<Item = &'a str>) -> Vec<&'a IndexRecord> {
        let distinct: BTreeSet<&str> = keys.collect();
        let mut records: Vec<&IndexRecord> = distinct
            .into_iter()
            .filter_map(|key| self.record(key))
            .collect();
        records.sort_by(|a, b| by_notation(a, b));
        records
    }

    /// A link to a record's page, by its notation and name. A key the
    /// release holds no record for is given as text.
    pub fn link(&self, key: &str) -> Line {
        self.record(key).map_or_else(
            || doc::text(key),
            |record| doc::link(doc::record_id(key), label(record)),
        )
    }

    /// As [`Model::link`], with the status after it when the record is
    /// retired.
    pub fn link_with_status(&self, record: &IndexRecord) -> Line {
        let mut line = self.link(&record.key);
        if record.status == Status::Retired {
            line.push(Inline::Text(" (retired)".to_owned()));
        }
        line
    }
}
