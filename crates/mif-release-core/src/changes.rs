//! Change classification and the version rules.
//!
//! [`classify`] compares the index of the previous release with the index of
//! the source as it stands, gives each difference a kind and a level, and
//! names the registered consumers it affects. The rules are those of
//! `docs/reference/release-format.md` and `docs/reference/consumer-registry.md`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use semver::Version;
use serde::Serialize;
use serde_json::{Value, json};

use crate::consumers::{Consumer, Consumers};
use crate::index::{Index, IndexRecord, IndexRelationship};
use crate::profile::{ChangeKind, Level, Profile, Reference, RelationshipRule, Status, TypeShape};

/// One change since the previous release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Change {
    /// The kind of change.
    pub kind: ChangeKind,
    /// Its level.
    pub level: Level,
    /// True when the level is major.
    pub breaking: bool,
    /// The permanent key of the record changed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// The record's entity type, or the type whose contract changed.
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub entity_type: Option<String>,
    /// The record's notation after the change.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notation: Option<String>,
    /// The attribute changed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attribute: Option<String>,
    /// For a binding change: the relationship.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relationship: Option<Value>,
    /// The successors of a split, the records merged, or the one successor
    /// of a record retired and replaced.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub related: Option<Vec<String>>,
    /// The value before.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<Value>,
    /// The value after.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<Value>,
    /// One sentence a person can read.
    pub summary: String,
    /// The registered consumers the change affects, sorted.
    pub consumers: Vec<String>,
}

/// A change that may not be released at any level.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Refusal {
    /// `key-changed`, `key-reused`, or `record-removed`.
    pub kind: &'static str,
    /// The permanent key, where known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// The notation, where known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notation: Option<String>,
    /// One sentence a person can read.
    pub summary: String,
}

/// The change list: `changes.json`, and what `diff` prints.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeList {
    /// The version of the release format.
    pub format_version: String,
    /// The release the list belongs to. `None` in the output of `diff`.
    pub version: Option<String>,
    /// The release compared with.
    pub previous_version: Option<String>,
    /// `initial`, `none`, `patch`, `minor`, or `major`.
    pub level: String,
    /// True when any change is major.
    pub breaking: bool,
    /// The lowest version the next release may take.
    pub minimum_version: Option<String>,
    /// The changes: those with a permanent key first, by key, then kind,
    /// attribute, type, and summary.
    pub changes: Vec<Change>,
    /// Changes that may not be released at any level.
    pub refusals: Vec<Refusal>,
}

/// The most severe level among `levels`.
pub fn most_severe(levels: impl IntoIterator<Item = Level>) -> Option<Level> {
    levels.into_iter().max()
}

/// The lowest version a release may take after `previous`, given the level
/// of its changes. Below 1.0 a major change raises the minor number.
///
/// A number already at its limit stays there; `check_version` then refuses the
/// release, since no version above the previous one exists at that level.
pub const fn minimum_version(previous: &Version, level: Level) -> Version {
    let (major, minor, patch) = match (level, previous.major) {
        (Level::Patch, _) => (
            previous.major,
            previous.minor,
            previous.patch.saturating_add(1),
        ),
        (Level::Minor, _) | (Level::Major, 0) => {
            (previous.major, previous.minor.saturating_add(1), 0)
        },
        (Level::Major, _) => (previous.major.saturating_add(1), 0, 0),
    };
    Version::new(major, minor, patch)
}

/// Which consumers a change touches, and for which of them it is major.
enum Touch<'a> {
    Nothing,
    /// One change that alters each of these attributes of a record.
    Attributes {
        entity_type: &'a str,
        attributes: &'a [&'a str],
        before: Status,
        after: Status,
    },
    /// A binding, and the attributes that hold it where any do.
    Binding {
        rel_type: &'a str,
        entity_type: &'a str,
        attributes: &'a [&'a str],
        status: Status,
    },
    /// Records that went out of use: the type of each, and its status before.
    Records(&'a [(&'a str, Status)]),
    Contract {
        entity_type: &'a str,
        attribute: &'a str,
    },
    Output {
        name: &'a str,
    },
}

struct Classifier<'a> {
    profile: &'a Profile,
    consumers: &'a [Consumer],
    changes: Vec<Change>,
}

impl Classifier<'_> {
    /// True when the consumer depends on records of this type: its
    /// attributes or values name the type, or a relationship type it rests
    /// on starts or ends at it.
    fn concerns(&self, consumer: &Consumer, entity_type: &str) -> bool {
        consumer.depends_on.attributes.contains_key(entity_type)
            || consumer.depends_on.values.contains_key(entity_type)
            || self.profile.relationships.iter().any(|rule| {
                (rule.from == entity_type || rule.to == entity_type)
                    && consumer.depends_on.relationships.contains(&rule.rel_type)
            })
    }

    /// The consumers a change touches, and whether any of them raises it to
    /// major.
    fn touched(&self, touch: &Touch<'_>) -> (Vec<String>, bool) {
        let mut names = BTreeSet::new();
        let mut major = false;
        for consumer in self.consumers {
            let (touches, raises) = match *touch {
                Touch::Nothing => (false, false),
                Touch::Attributes {
                    entity_type,
                    attributes,
                    before,
                    after,
                } => {
                    let takes = consumer.takes(before) || consumer.takes(after);
                    let leaves = consumer.takes(before) && !consumer.takes(after);
                    let types = &self.profile.types;
                    let status = types.get(entity_type).map(|s| s.status.attribute.as_str());
                    let is_status = status.is_some_and(|status| attributes.contains(&status));
                    let on_value = consumer.depends_on_any_value(entity_type, attributes);
                    let listed =
                        on_value || consumer.depends_on_any_attribute(entity_type, attributes);
                    let removed = is_status && leaves && self.concerns(consumer, entity_type);
                    ((takes && listed) || removed, (takes && on_value) || removed)
                },
                Touch::Binding {
                    rel_type,
                    entity_type,
                    attributes,
                    status,
                } => {
                    let rests = consumer
                        .depends_on
                        .relationships
                        .iter()
                        .any(|r| r == rel_type)
                        || consumer.depends_on_any_value(entity_type, attributes);
                    let listed =
                        rests || consumer.depends_on_any_attribute(entity_type, attributes);
                    (
                        listed && consumer.takes(status),
                        rests && consumer.takes(status),
                    )
                },
                Touch::Records(records) => (
                    records.iter().any(|(entity_type, status)| {
                        self.concerns(consumer, entity_type) && consumer.takes(*status)
                    }),
                    false,
                ),
                Touch::Contract {
                    entity_type,
                    attribute,
                } => (
                    consumer.depends_on_attribute(entity_type, attribute)
                        || consumer.depends_on_value(entity_type, attribute),
                    false,
                ),
                Touch::Output { name } => (consumer.reads.iter().any(|r| r == name), false),
            };
            if touches {
                names.insert(consumer.name.clone());
            }
            major |= raises;
        }
        (names.into_iter().collect(), major)
    }

    fn push(&mut self, kind: ChangeKind, touch: &Touch<'_>, fill: impl FnOnce(&mut Change)) {
        let (consumers, raised) = self.touched(touch);
        let level = if raised {
            Level::Major
        } else {
            self.profile.level_of(kind)
        };
        let mut change = Change {
            kind,
            level,
            breaking: level == Level::Major,
            key: None,
            entity_type: None,
            notation: None,
            attribute: None,
            relationship: None,
            related: None,
            from: None,
            to: None,
            summary: String::new(),
            consumers,
        };
        fill(&mut change);
        self.changes.push(change);
    }

    fn push_for(
        &mut self,
        record: &IndexRecord,
        kind: ChangeKind,
        touch: &Touch<'_>,
        fill: impl FnOnce(&mut Change),
    ) {
        self.push(kind, touch, |change| {
            change.key = Some(record.key.clone());
            change.entity_type = Some(record.entity_type.clone());
            change.notation = Some(record.notation.clone());
            fill(change);
        });
    }
}

fn label(record: &IndexRecord) -> String {
    format!("{} {}", record.notation, record.name)
}

fn show(value: &Value) -> String {
    match value {
        Value::String(text) => format!("'{text}'"),
        Value::Null => "nothing".to_owned(),
        other => other.to_string(),
    }
}

/// The attributes of a type that are compared as structure: the status, the
/// parent, the earlier notations, the successors, the notation, the type, and
/// each attribute that holds a relationship. The profile's `changes` does not
/// apply to them.
fn structural(profile: &Profile, entity_type: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::from(["entity_id", "entity_type"].map(str::to_owned));
    if let Some(shape) = profile.types.get(entity_type) {
        names.insert(shape.status.attribute.clone());
        names.extend(shape.parent.iter().map(|p| p.attribute.clone()));
        names.extend(shape.successors.iter().map(|s| s.attribute.clone()));
        names.extend(shape.earlier_attribute().map(str::to_owned));
    }
    names.extend(
        profile
            .relationships
            .iter()
            .filter(|rule| rule.from == entity_type)
            .filter_map(|rule| rule.source.attribute.clone()),
    );
    names
}

/// The binding relationships of a release.
fn bindings(index: &Index) -> BTreeSet<&IndexRelationship> {
    index
        .relationships
        .iter()
        .filter(|relationship| relationship.binding)
        .collect()
}

/// What another change in the list already says about a record, so that an
/// attribute compared as structure is not reported a second time.
struct Reported<'a> {
    /// The records retired in this release.
    retired: BTreeSet<&'a str>,
    /// Each record whose bindings differ, with the relationship type and the
    /// type of the record at the other end.
    rebound: BTreeSet<(&'a str, &'a str, &'a str)>,
    /// The attribute that named the parent in the previous release, by type.
    parents: BTreeMap<&'a str, &'a str>,
}

/// The attribute that names the parent of a type: the one of the profile, or,
/// for a type that no longer forms a hierarchy, the one it had.
fn parent_attribute<'a>(
    shape: &'a TypeShape,
    reported: &Reported<'a>,
    entity_type: &str,
) -> Option<&'a str> {
    shape
        .parent
        .as_ref()
        .map(|parent| parent.attribute.as_str())
        .or_else(|| reported.parents.get(entity_type).copied())
}

/// True when the only new earlier notation is the one the record had, which
/// the change of its notation states.
fn keeps_old_notation(old: &IndexRecord, new: &IndexRecord) -> bool {
    let mut expected: BTreeSet<&String> = old.earlier_notations.iter().collect();
    expected.insert(&old.notation);
    old.notation != new.notation && expected == new.earlier_notations.iter().collect()
}

impl Reported<'_> {
    /// True when a difference in `attribute`, which is compared as structure,
    /// is stated by another change to the record.
    fn covers(
        &self,
        profile: &Profile,
        shape: &TypeShape,
        attribute: &str,
        old: &IndexRecord,
        new: &IndexRecord,
    ) -> bool {
        let names = |reference: &Option<Reference>| {
            reference.as_ref().is_some_and(|r| r.attribute == attribute)
        };
        let held: Vec<&RelationshipRule> = profile
            .relationships
            .iter()
            .filter(|rule| {
                rule.from == new.entity_type && rule.source.attribute.as_deref() == Some(attribute)
            })
            .collect();
        let rebound = held.iter().all(|rule| rule.binding)
            && held.iter().any(|rule| {
                self.rebound
                    .contains(&(new.key.as_str(), rule.rel_type.as_str(), rule.to.as_str()))
            });
        // The index holds the release status, so a difference in it is
        // always a change of status.
        attribute == shape.status.attribute
            || matches!(attribute, "entity_id" | "entity_type")
            || (shape.earlier_attribute() == Some(attribute) && keeps_old_notation(old, new))
            || (names(&shape.successors) && self.retired.contains(new.key.as_str()))
            || rebound
    }
}

/// The entity type of the record with this key, in the release or, for a
/// record that is gone from it, in the one before.
fn type_of<'a>(
    key: &str,
    after: &BTreeMap<&str, &'a IndexRecord>,
    before: &BTreeMap<&str, &'a IndexRecord>,
) -> &'a str {
    after
        .get(key)
        .or_else(|| before.get(key))
        .map_or("", |record| record.entity_type.as_str())
}

/// The order of a change list: changes with a key first.
fn in_order(a: &Change, b: &Change) -> std::cmp::Ordering {
    (
        a.key.is_none(),
        &a.key,
        a.kind,
        &a.attribute,
        &a.entity_type,
        &a.summary,
    )
        .cmp(&(
            b.key.is_none(),
            &b.key,
            b.kind,
            &b.attribute,
            &b.entity_type,
            &b.summary,
        ))
}

/// Compares the previous release with the source as it stands.
///
/// `version` is the version the release takes, or `None` for `diff`, which
/// runs before a version is chosen.
pub fn classify(
    previous: Option<&Index>,
    current: &Index,
    profile: &Profile,
    consumers: &Consumers,
    version: Option<&str>,
) -> ChangeList {
    let format_version = crate::interfaces::version_of("release-format").unwrap_or_default();
    let Some(previous) = previous else {
        return ChangeList {
            format_version,
            version: version.map(str::to_owned),
            previous_version: None,
            level: "initial".to_owned(),
            breaking: false,
            minimum_version: Some("0.0.0".to_owned()),
            changes: Vec::new(),
            refusals: Vec::new(),
        };
    };
    let before: BTreeMap<&str, &IndexRecord> = previous
        .records
        .iter()
        .map(|record| (record.key.as_str(), record))
        .collect();
    let after: BTreeMap<&str, &IndexRecord> = current
        .records
        .iter()
        .map(|record| (record.key.as_str(), record))
        .collect();

    let refusals = refusals(&before, &after);
    let mut classifier = Classifier {
        profile,
        consumers: &consumers.consumers,
        changes: Vec::new(),
    };
    let (old_bindings, new_bindings) = (bindings(previous), bindings(current));
    let reported = Reported {
        retired: retirements(&before, &after),
        rebound: old_bindings
            .symmetric_difference(&new_bindings)
            .map(|relationship| {
                (
                    relationship.from.as_str(),
                    relationship.rel_type.as_str(),
                    type_of(&relationship.to, &after, &before),
                )
            })
            .collect(),
        parents: previous
            .types
            .iter()
            .filter_map(|(name, held)| Some((name.as_str(), held.parent_attribute.as_deref()?)))
            .collect(),
    };
    for record in &current.records {
        match before.get(record.key.as_str()) {
            None => {
                classifier.push_for(record, ChangeKind::RecordAdded, &Touch::Nothing, |change| {
                    change.summary =
                        format!("{} was added as {}.", label(record), record.status.as_str());
                });
            },
            Some(old) if old.entity_type == record.entity_type => {
                record_changes(&mut classifier, old, record, &reported);
            },
            Some(_) => {},
        }
    }
    merges(&mut classifier, &before, &after, &reported.retired);
    binding_changes(
        &mut classifier,
        (&old_bindings, &new_bindings),
        &before,
        &after,
    );
    corrections(&mut classifier, &before, previous, current);
    contract_changes(&mut classifier, previous, current);
    output_changes(&mut classifier, previous, current);

    let mut changes = classifier.changes;
    changes.sort_by(in_order);
    let level = most_severe(changes.iter().map(|change| change.level));
    let minimum_version = match (level, Version::parse(&previous.version)) {
        (Some(level), Ok(previous)) if refusals.is_empty() => {
            Some(minimum_version(&previous, level).to_string())
        },
        _ => None,
    };
    ChangeList {
        format_version,
        version: version.map(str::to_owned),
        previous_version: Some(previous.version.clone()),
        level: level.map_or("none", Level::as_str).to_owned(),
        breaking: level == Some(Level::Major),
        minimum_version,
        changes,
        refusals,
    }
}

fn refusals(
    before: &BTreeMap<&str, &IndexRecord>,
    after: &BTreeMap<&str, &IndexRecord>,
) -> Vec<Refusal> {
    let mut refusals = Vec::new();
    for (key, old) in before {
        match after.get(key) {
            None => {
                let rekeyed = after.values().find(|new| {
                    new.notation == old.notation && !before.contains_key(new.key.as_str())
                });
                refusals.push(rekeyed.map_or_else(
                    || Refusal {
                        kind: "record-removed",
                        key: Some((*key).to_owned()),
                        notation: Some(old.notation.clone()),
                        summary: format!(
                            "{} was in the previous release and is missing from the source. A record is retired, never removed.",
                            label(old)
                        ),
                    },
                    |new| Refusal {
                        kind: "key-changed",
                        key: Some((*key).to_owned()),
                        notation: Some(old.notation.clone()),
                        summary: format!(
                            "{} kept its notation and has another permanent key: {} was {}.",
                            label(old),
                            new.key,
                            old.key
                        ),
                    },
                ));
            },
            Some(new) => refusals.extend(key_reused(key, old, new)),
        }
    }
    refusals
}

/// The refusal for a permanent key that now belongs to a record of another
/// type, or to a record that was retired and is in use again.
fn key_reused(key: &str, old: &IndexRecord, new: &IndexRecord) -> Option<Refusal> {
    let another_type = new.entity_type != old.entity_type;
    let revived = old.status == Status::Retired && new.status != Status::Retired;
    if !(another_type || revived) {
        return None;
    }
    let summary = if another_type {
        format!(
            "The permanent key of {} now belongs to a record of type {}.",
            label(old),
            new.entity_type
        )
    } else {
        format!(
            "The permanent key of the retired record {} is in use again.",
            label(old)
        )
    };
    Some(Refusal {
        kind: "key-reused",
        key: Some(key.to_owned()),
        notation: Some(new.notation.clone()),
        summary,
    })
}

/// The keys of the records retired in this release.
fn retirements<'a>(
    before: &BTreeMap<&str, &IndexRecord>,
    after: &BTreeMap<&'a str, &IndexRecord>,
) -> BTreeSet<&'a str> {
    after
        .iter()
        .filter(|(key, new)| {
            new.status == Status::Retired
                && before
                    .get(*key)
                    .is_some_and(|old| old.status != Status::Retired)
        })
        .map(|(key, _)| *key)
        .collect()
}

fn record_changes(
    classifier: &mut Classifier<'_>,
    old: &IndexRecord,
    new: &IndexRecord,
    reported: &Reported<'_>,
) {
    let profile = classifier.profile;
    let Some(shape) = profile.types.get(&new.entity_type) else {
        return;
    };
    let entity_type = new.entity_type.as_str();
    let status_attribute = shape.status.attribute.as_str();

    if reported.retired.contains(new.key.as_str()) {
        let records = [(entity_type, old.status)];
        let touch = Touch::Records(&records);
        match new.successors.as_slice() {
            [] => classifier.push_for(new, ChangeKind::Retired, &touch, |change| {
                change.summary = format!("{} was retired from use.", label(new));
            }),
            [_] => {
                // One successor: a merge when another record retired in this
                // release names the same one, reported once for the group by
                // `merges`; otherwise a retirement with a replacement.
            },
            many => classifier.push_for(new, ChangeKind::Split, &touch, |change| {
                change.related = Some(many.to_vec());
                change.summary = format!(
                    "{} was retired and split into {} records.",
                    label(new),
                    many.len()
                );
            }),
        }
    } else if old.status != new.status {
        let touch = Touch::Attributes {
            entity_type,
            attributes: &[status_attribute],
            before: old.status,
            after: new.status,
        };
        classifier.push_for(new, ChangeKind::StatusChanged, &touch, |change| {
            change.attribute = Some(status_attribute.to_owned());
            change.from = Some(json!(old.status.as_str()));
            change.to = Some(json!(new.status.as_str()));
            change.summary = format!(
                "{} went from {} to {}.",
                label(new),
                old.status.as_str(),
                new.status.as_str()
            );
        });
    }

    // What a new notation alters: the notation, and the list that keeps the
    // old one.
    let renumbered: Vec<&str> = if old.notation == new.notation {
        Vec::new()
    } else {
        std::iter::once("entity_id")
            .chain(
                shape
                    .earlier_attribute()
                    .filter(|_| keeps_old_notation(old, new)),
            )
            .collect()
    };
    if old.parent != new.parent {
        // A notation that changed with the parent is part of the move.
        let parent = parent_attribute(shape, reported, entity_type);
        let altered: Vec<&str> = parent.into_iter().chain(renumbered).collect();
        let touch = Touch::Attributes {
            entity_type,
            attributes: &altered,
            before: old.status,
            after: new.status,
        };
        classifier.push_for(new, ChangeKind::Moved, &touch, |change| {
            change.attribute = parent.map(str::to_owned);
            change.from = Some(json!(old.parent));
            change.to = Some(json!(new.parent));
            change.summary = if old.notation == new.notation {
                format!("{} moved to another parent.", label(new))
            } else {
                format!(
                    "{} moved to another parent; its notation was {}.",
                    label(new),
                    old.notation
                )
            };
        });
    } else if !renumbered.is_empty() {
        let touch = Touch::Attributes {
            entity_type,
            attributes: &renumbered,
            before: old.status,
            after: new.status,
        };
        classifier.push_for(new, ChangeKind::AttributeChanged, &touch, |change| {
            change.attribute = Some("entity_id".to_owned());
            change.from = Some(json!(old.notation));
            change.to = Some(json!(new.notation));
            change.summary = format!(
                "{} has a new notation; it was {}. Its permanent key is unchanged.",
                label(new),
                old.notation
            );
        });
    }

    attribute_changes(classifier, shape, old, new, reported);
}

/// Reports each attribute whose value differs. An attribute compared as
/// structure is reported when it is in the contract and no other change to
/// the record states the difference.
fn attribute_changes(
    classifier: &mut Classifier<'_>,
    shape: &TypeShape,
    old: &IndexRecord,
    new: &IndexRecord,
    reported: &Reported<'_>,
) {
    let entity_type = new.entity_type.as_str();
    let profile = classifier.profile;
    let structure = structural(profile, entity_type);
    for (attribute, value) in &new.attributes {
        let Some(earlier) = old.attributes.get(attribute) else {
            continue;
        };
        let moved = old.parent != new.parent
            && parent_attribute(shape, reported, entity_type) == Some(attribute.as_str());
        if earlier == value || moved {
            continue;
        }
        let kind = if structure.contains(attribute) {
            if !shape.contract.contains(attribute)
                || reported.covers(profile, shape, attribute, old, new)
            {
                continue;
            }
            ChangeKind::AttributeChanged
        } else {
            shape
                .changes
                .get(attribute)
                .copied()
                .unwrap_or(ChangeKind::AttributeChanged)
        };
        let touch = Touch::Attributes {
            entity_type,
            attributes: &[attribute],
            before: old.status,
            after: new.status,
        };
        classifier.push_for(new, kind, &touch, |change| {
            change.attribute = Some(attribute.clone());
            change.from = Some(earlier.clone());
            change.to = Some(value.clone());
            change.summary = format!(
                "{}: {attribute} changed from {} to {}.",
                label(new),
                show(earlier),
                show(value)
            );
        });
    }
}

/// The relationships of each record that do not bind: the type and the key at
/// the other end.
fn loose(index: &Index) -> BTreeMap<&str, BTreeSet<(&str, &str)>> {
    let bound: BTreeSet<(&str, &str, &str)> = bindings(index)
        .into_iter()
        .map(|r| (r.from.as_str(), r.rel_type.as_str(), r.to.as_str()))
        .collect();
    let mut loose: BTreeMap<&str, BTreeSet<(&str, &str)>> = BTreeMap::new();
    for r in &index.relationships {
        let (from, rel_type, to) = (r.from.as_str(), r.rel_type.as_str(), r.to.as_str());
        if !bound.contains(&(from, rel_type, to)) {
            loose.entry(from).or_default().insert((rel_type, to));
        }
    }
    loose
}

/// Everything the index holds of a record but its attributes, which are
/// compared one by one. A profile that reads one of these from another place
/// changes it without a change to the record.
fn outside_the_contract(record: &IndexRecord) -> impl PartialEq + '_ {
    (
        (&record.sha256, &record.notation, &record.name),
        (record.status, &record.parent),
        (&record.earlier_notations, &record.successors),
    )
}

/// Reports a correction for each record that differs, or whose relationships
/// that do not bind differ, and that no other change accounts for. A merge accounts for the records it retired; the
/// records that take the place of others may have a correction of their own.
fn corrections(
    classifier: &mut Classifier<'_>,
    before: &BTreeMap<&str, &IndexRecord>,
    previous: &Index,
    current: &Index,
) {
    let (old_loose, new_loose) = (loose(previous), loose(current));
    let accounted: BTreeSet<String> = classifier
        .changes
        .iter()
        .flat_map(|change| {
            if change.kind == ChangeKind::Merged {
                change.related.clone().unwrap_or_default()
            } else {
                change.key.iter().cloned().collect()
            }
        })
        .collect();
    for record in &current.records {
        let differs = before.get(record.key.as_str()).is_some_and(|old| {
            let key = record.key.as_str();
            old.entity_type == record.entity_type
                && (outside_the_contract(old) != outside_the_contract(record)
                    || old_loose.get(key) != new_loose.get(key))
        });
        if differs && !accounted.contains(&record.key) {
            classifier.push_for(record, ChangeKind::Correction, &Touch::Nothing, |change| {
                change.summary = format!(
                    "{} was corrected; no contract attribute changed.",
                    label(record)
                );
            });
        }
    }
}

/// Reports each group of records retired in this release that name one
/// successor: a merge for a group of two or more, a retirement otherwise.
fn merges(
    classifier: &mut Classifier<'_>,
    before: &BTreeMap<&str, &IndexRecord>,
    after: &BTreeMap<&str, &IndexRecord>,
    retired: &BTreeSet<&str>,
) {
    let mut groups: BTreeMap<&str, Vec<&IndexRecord>> = BTreeMap::new();
    for record in retired.iter().filter_map(|key| after.get(key)) {
        if let [successor] = record.successors.as_slice() {
            groups.entry(successor.as_str()).or_default().push(record);
        }
    }
    for (successor, group) in groups {
        let records: Vec<(&str, Status)> = group
            .iter()
            .filter_map(|record| before.get(record.key.as_str()))
            .map(|old| (old.entity_type.as_str(), old.status))
            .collect();
        let touch = Touch::Records(&records);
        match (group.len() > 1, after.get(successor)) {
            (true, Some(into)) => classifier.push_for(into, ChangeKind::Merged, &touch, |change| {
                change.related = Some(group.iter().map(|record| record.key.clone()).collect());
                change.summary = format!(
                    "{} records were retired and merged into {}.",
                    group.len(),
                    label(into)
                );
            }),
            _ => {
                for record in group {
                    replaced(classifier, record, successor, &touch);
                }
            },
        }
    }
}

/// Reports one record retired in favour of the single successor it names.
fn replaced(
    classifier: &mut Classifier<'_>,
    record: &IndexRecord,
    successor: &str,
    touch: &Touch<'_>,
) {
    classifier.push_for(record, ChangeKind::Retired, touch, |change| {
        change.related = Some(vec![successor.to_owned()]);
        change.summary = format!("{} was retired and replaced.", label(record));
    });
}

fn binding_changes(
    classifier: &mut Classifier<'_>,
    (old, new): (&BTreeSet<&IndexRelationship>, &BTreeSet<&IndexRelationship>),
    before: &BTreeMap<&str, &IndexRecord>,
    after: &BTreeMap<&str, &IndexRecord>,
) {
    let profile = classifier.profile;
    let sides = [
        (ChangeKind::BindingAdded, new.difference(old), "now binds"),
        (
            ChangeKind::BindingRemoved,
            old.difference(new),
            "no longer binds",
        ),
    ];
    for (kind, differences, verb) in sides {
        for relationship in differences {
            let from = relationship.from.as_str();
            // A new record's bindings are part of its addition.
            let (Some(record), Some(earlier)) = (after.get(from), before.get(from)) else {
                continue;
            };
            let status = if kind == ChangeKind::BindingAdded {
                record.status
            } else {
                earlier.status
            };
            let entity_type = record.entity_type.as_str();
            let target_type = type_of(&relationship.to, after, before);
            let attributes: Vec<&str> = profile
                .relationships
                .iter()
                .filter(|rule| {
                    rule.binding
                        && rule.rel_type == relationship.rel_type
                        && rule.from == entity_type
                        && rule.to == target_type
                })
                .filter_map(|rule| rule.source.attribute.as_deref())
                .collect();
            let touch = Touch::Binding {
                rel_type: &relationship.rel_type,
                entity_type,
                attributes: &attributes,
                status,
            };
            let target = after
                .get(relationship.to.as_str())
                .map_or_else(|| relationship.to.clone(), |target| label(target));
            classifier.push_for(record, kind, &touch, |change| {
                change.relationship = Some(json!({
                    "type": relationship.rel_type,
                    "from": relationship.from,
                    "to": relationship.to,
                }));
                change.summary = format!("{} {verb} {target}.", label(record));
            });
        }
    }
}

/// The attribute that took the place of `removed`: one that entered the
/// contract in this release and holds, on every record of the type, the
/// value `removed` held before. At least one record must hold a value.
fn renamed_to<'a>(
    previous: &Index,
    current: &'a Index,
    entity_type: &str,
    removed: &str,
    entered: &[&'a String],
) -> Option<&'a String> {
    entered.iter().copied().find(|candidate| {
        let mut held = false;
        let same = previous
            .records
            .iter()
            .filter(|old| old.entity_type == entity_type)
            .all(|old| {
                let before = old.attributes.get(removed).unwrap_or(&Value::Null);
                held |= !before.is_null();
                current.record(&old.key).is_some_and(|new| {
                    new.attributes
                        .get(candidate.as_str())
                        .unwrap_or(&Value::Null)
                        == before
                })
            });
        same && held
    })
}

fn contract_changes(classifier: &mut Classifier<'_>, previous: &Index, current: &Index) {
    for (entity_type, old) in &previous.types {
        let Some(new) = current.types.get(entity_type) else {
            continue;
        };
        let mut entered: Vec<&String> = new
            .contract
            .iter()
            .filter(|a| !old.contract.contains(a))
            .collect();
        for attribute in old.contract.iter().filter(|a| !new.contract.contains(a)) {
            let touch = Touch::Contract {
                entity_type,
                attribute,
            };
            let renamed = renamed_to(previous, current, entity_type, attribute, &entered);
            // An attribute takes the place of one other, not of two.
            entered.retain(|attribute| Some(*attribute) != renamed);
            let kind = if renamed.is_some() {
                ChangeKind::ContractAttributeRenamed
            } else {
                ChangeKind::ContractAttributeRemoved
            };
            let summary = renamed.map_or_else(
                || format!("{attribute} left the contract of {entity_type}."),
                |name| format!("{attribute} was renamed {name} in the contract of {entity_type}."),
            );
            classifier.push(kind, &touch, |change| {
                change.entity_type = Some(entity_type.clone());
                change.attribute = Some(attribute.clone());
                change.from = renamed.map(|_| json!(attribute));
                change.to = renamed.map(|name| json!(name));
                change.summary = summary;
            });
        }
        for attribute in entered {
            classifier.push(
                ChangeKind::ContractAttributeAdded,
                &Touch::Nothing,
                |change| {
                    change.entity_type = Some(entity_type.clone());
                    change.attribute = Some(attribute.clone());
                    change.summary = format!("{attribute} entered the contract of {entity_type}.");
                },
            );
        }
    }
}

fn output_changes(classifier: &mut Classifier<'_>, previous: &Index, current: &Index) {
    for old in &previous.outputs {
        let touch = Touch::Output { name: &old.name };
        match current.outputs.iter().find(|new| new.name == old.name) {
            None => classifier.push(ChangeKind::OutputRemoved, &touch, |change| {
                change.summary = format!("The output {} left the release.", old.name);
            }),
            Some(new) if reshaped(&old.version, &new.version) => {
                classifier.push(ChangeKind::OutputReshaped, &touch, |change| {
                    change.from = Some(json!(old.version));
                    change.to = Some(json!(new.version));
                    change.summary = format!(
                        "The output {} changed shape: version {} to {}.",
                        old.name, old.version, new.version
                    );
                });
            },
            // A release of an earlier format does not say what the mapping was.
            Some(new)
                if old.mapping_sha256.is_some() && old.mapping_sha256 != new.mapping_sha256 =>
            {
                classifier.push(ChangeKind::OutputReshaped, &touch, |change| {
                    change.summary = format!(
                        "The mapping of the output {} changed in the profile.",
                        old.name
                    );
                });
            },
            Some(_) => {},
        }
    }
    for new in &current.outputs {
        if !previous.outputs.iter().any(|old| old.name == new.name) {
            classifier.push(ChangeKind::OutputAdded, &Touch::Nothing, |change| {
                change.summary = format!("The output {} entered the release.", new.name);
            });
        }
    }
}

/// True when an output's version rose by a major number, or by a minor
/// number below 1.0. A version that does not parse is never a reshaping.
fn reshaped(old: &str, new: &str) -> bool {
    Version::parse(old)
        .ok()
        .zip(Version::parse(new).ok())
        .is_some_and(|(old, new)| {
            new.major > old.major || (new.major == 0 && new.minor > old.minor)
        })
}

/// Text on one line, as a table cell needs it: each line break, with the
/// space around it, becomes one space.
fn one_line(text: &str) -> String {
    if !text.contains(['\n', '\r']) {
        return text.to_owned();
    }
    text.split(['\n', '\r'])
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The change list for people: `CHANGES.md`.
pub fn markdown(list: &ChangeList) -> String {
    let version = list.version.as_deref().unwrap_or("unreleased");
    let mut text = format!("# Changes in {version}\n\n");
    match &list.previous_version {
        None => text.push_str("This is the first release.\n"),
        Some(previous) => {
            let _ = writeln!(
                text,
                "Compared with {previous}. Level: {}{}.",
                list.level,
                if list.breaking { ", breaking" } else { "" }
            );
        },
    }
    if !list.changes.is_empty() {
        text.push_str(
            "\n| Change | Level | What happened | Consumers affected |\n|---|---|---|---|\n",
        );
    }
    for change in &list.changes {
        let consumers = if change.consumers.is_empty() {
            "None".to_owned()
        } else {
            change.consumers.join(", ")
        };
        let _ = writeln!(
            text,
            "| {} | {} | {} | {consumers} |",
            change.kind.as_str(),
            change.level.as_str(),
            one_line(&change.summary)
                .replace('\\', "\\\\")
                .replace('|', "\\|"),
        );
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEVELS: [Level; 3] = [Level::Patch, Level::Minor, Level::Major];

    fn extended(sequence: &[Level], level: Level) -> Vec<Level> {
        let mut next = sequence.to_vec();
        next.push(level);
        next
    }

    /// Every sequence of up to four levels: the level of the whole is the
    /// most severe of its parts, and never lower than any one of them.
    #[test]
    fn no_sequence_of_changes_yields_a_lower_level_than_its_most_severe_change() {
        let mut sequences: Vec<Vec<Level>> = vec![Vec::new()];
        for _ in 0..4 {
            let longer: Vec<Vec<Level>> = sequences
                .iter()
                .flat_map(|sequence| LEVELS.iter().map(move |level| extended(sequence, *level)))
                .collect();
            sequences.extend(longer);
        }
        for sequence in sequences.iter().filter(|sequence| !sequence.is_empty()) {
            let whole = most_severe(sequence.iter().copied()).unwrap();
            assert!(sequence.iter().all(|level| *level <= whole));
            assert!(sequence.contains(&whole));
        }
    }

    /// For every previous version in a grid and every pair of levels: a more
    /// severe level never yields a lower minimum version, and the minimum is
    /// always above the previous version.
    #[test]
    fn a_more_severe_level_never_yields_a_lower_minimum_version() {
        for major in 0..3 {
            for minor in 0..4 {
                (0..4).for_each(|patch| minimums_rise(&Version::new(major, minor, patch)));
            }
        }
    }

    fn minimums_rise(previous: &Version) {
        let minimums: Vec<Version> = LEVELS
            .iter()
            .map(|level| minimum_version(previous, *level))
            .collect();
        assert!(minimums.iter().all(|minimum| minimum > previous));
        assert!(minimums.windows(2).all(|pair| pair[0] <= pair[1]));
    }

    #[test]
    fn below_one_a_major_change_raises_the_minor_number() {
        let previous = Version::new(0, 6, 2);
        assert_eq!(
            minimum_version(&previous, Level::Major),
            Version::new(0, 7, 0)
        );
        let previous = Version::new(1, 6, 2);
        assert_eq!(
            minimum_version(&previous, Level::Major),
            Version::new(2, 0, 0)
        );
        assert_eq!(
            minimum_version(&previous, Level::Patch),
            Version::new(1, 6, 3)
        );
    }
}
