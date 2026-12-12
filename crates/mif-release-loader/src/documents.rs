//! The four documents of the loader contract, as
//! `loader-documents.schema.json` defines them.

use std::collections::BTreeMap;

use mif_problem::ProblemDetails;
use mif_release_core::release::Release;
use serde::Serialize;
use serde_json::Value;

use crate::contract_version;

fn value_of(document: &impl Serialize) -> Value {
    serde_json::to_value(document).unwrap_or(Value::Null)
}

/// An environment variable a loader reads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Variable {
    /// The variable's name, in upper case.
    pub name: String,
    /// Whether the loader fails without it.
    pub required: bool,
    /// Whether its value is a credential. A secret is never written to a
    /// document, a log, or a file.
    pub secret: bool,
    /// What the loader uses it for.
    pub purpose: String,
}

impl Variable {
    /// A variable that holds a credential.
    #[must_use]
    pub fn secret(name: &str, required: bool, purpose: &str) -> Self {
        Self {
            name: name.to_owned(),
            required,
            secret: true,
            purpose: purpose.to_owned(),
        }
    }

    /// A variable that holds no credential.
    #[must_use]
    pub fn plain(name: &str, required: bool, purpose: &str) -> Self {
        Self {
            secret: false,
            ..Self::secret(name, required, purpose)
        }
    }
}

/// A loader's name and version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LoaderId {
    /// The name the consumer registry and the command line use.
    pub name: String,
    /// The loader's own version.
    pub version: String,
}

/// The description document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Description {
    document: &'static str,
    contract_version: String,
    /// The loader's name and version.
    pub loader: LoaderId,
    /// One sentence on what the loader does.
    pub summary: String,
    /// The outputs of a release it reads, by name.
    pub reads: Vec<String>,
    /// A JSON Schema for its configuration file.
    pub configuration: Value,
    /// The environment variables it reads.
    pub environment: Vec<Variable>,
    matches_on: &'static str,
    /// Where it records the release version.
    pub records_version_in: String,
}

impl Description {
    /// A description with no environment variables.
    #[must_use]
    pub fn new(
        name: &str,
        version: &str,
        summary: &str,
        reads: &[&str],
        configuration: Value,
        records_version_in: &str,
    ) -> Self {
        Self {
            document: "description",
            contract_version: contract_version(),
            loader: LoaderId {
                name: name.to_owned(),
                version: version.to_owned(),
            },
            summary: summary.to_owned(),
            reads: reads.iter().map(|&output| output.to_owned()).collect(),
            configuration,
            environment: Vec::new(),
            matches_on: "permanent-key",
            records_version_in: records_version_in.to_owned(),
        }
    }

    /// This description with one more environment variable.
    #[must_use]
    pub fn with_variable(mut self, variable: Variable) -> Self {
        self.environment.push(variable);
        self
    }

    /// The document as JSON.
    #[must_use]
    pub fn to_value(&self) -> Value {
        value_of(self)
    }
}

/// What a loader does to one item. There is no delete.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    /// The item is not in the target.
    Create,
    /// The item is in the target and differs.
    Update,
    /// The release retires the record; the item is updated to retired and
    /// stays in the target.
    Retire,
    /// The item is in the target and is the same.
    Unchanged,
}

/// One thing in the target.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Item {
    /// What the loader does to it.
    pub action: Action,
    /// What the target calls the item: the permanent key where the target
    /// holds records, otherwise a path within the target.
    pub id: String,
    /// The permanent key, for a record item.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// The record's entity type.
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub entity_type: Option<String>,
    /// The record's notation, for people reading the plan.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notation: Option<String>,
    /// For an update: the names of the attributes that differ. Never values.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub attributes: Vec<String>,
    /// A sentence on why the action is needed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

impl Item {
    /// An item identified by a path within the target.
    #[must_use]
    pub fn path(action: Action, id: &str) -> Self {
        Self {
            action,
            id: id.to_owned(),
            key: None,
            entity_type: None,
            notation: None,
            attributes: Vec::new(),
            reason: None,
        }
    }

    /// An item for one record, identified by its permanent key.
    #[must_use]
    pub fn record(action: Action, key: &str, entity_type: &str, notation: &str) -> Self {
        Self {
            key: Some(key.to_owned()),
            entity_type: Some(entity_type.to_owned()),
            notation: Some(notation.to_owned()),
            ..Self::path(action, key)
        }
    }

    /// This item, identified by a path, as the item of one record: a page
    /// or a file of its own. The path must hold the permanent key.
    #[must_use]
    pub fn of_record(mut self, key: &str, entity_type: &str, notation: &str) -> Self {
        self.key = Some(key.to_owned());
        self.entity_type = Some(entity_type.to_owned());
        self.notation = Some(notation.to_owned());
        self
    }

    /// This item with a reason.
    #[must_use]
    pub fn because(mut self, reason: impl Into<String>) -> Self {
        self.reason = Some(reason.into());
        self
    }

    /// This item with the names of the attributes that differ.
    #[must_use]
    pub fn differing(mut self, mut attributes: Vec<String>) -> Self {
        attributes.sort();
        attributes.dedup();
        self.attributes = attributes;
        self
    }
}

/// How many items take each action.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Counts {
    /// Items created.
    pub create: usize,
    /// Items updated.
    pub update: usize,
    /// Items retired.
    pub retire: usize,
    /// Items left as they are.
    pub unchanged: usize,
}

impl Counts {
    const fn add(&mut self, action: Action) {
        match action {
            Action::Create => self.create += 1,
            Action::Update => self.update += 1,
            Action::Retire => self.retire += 1,
            Action::Unchanged => self.unchanged += 1,
        }
    }

    /// The number of items the target would be changed for.
    #[must_use]
    pub const fn changes(&self) -> usize {
        self.create + self.update + self.retire
    }
}

/// The release a document is about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseRef {
    /// The release version.
    pub version: String,
    /// The checksum of the release's manifest.
    pub manifest_sha256: String,
}

impl ReleaseRef {
    /// The reference to `release`.
    #[must_use]
    pub fn of(release: &Release) -> Self {
        Self {
            version: release.version().to_owned(),
            manifest_sha256: release.manifest_sha256.clone(),
        }
    }
}

/// The plan document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    document: &'static str,
    contract_version: String,
    /// The loader's name.
    pub loader: String,
    /// The release the plan carries.
    pub release: ReleaseRef,
    /// The target, as the configuration names it. Never a credential.
    pub target: String,
    /// The release version the target says it holds now.
    pub target_release: Option<String>,
    /// Every item, sorted by `id`, those left unchanged included.
    pub items: Vec<Item>,
    /// The count of items for each action.
    pub summary: Counts,
}

impl Plan {
    /// A plan of `items`. Sorts them by `id` and counts them.
    #[must_use]
    pub fn new(
        loader: &str,
        release: &Release,
        target: &str,
        target_release: Option<String>,
        mut items: Vec<Item>,
    ) -> Self {
        items.sort_by(|a, b| a.id.cmp(&b.id));
        let mut summary = Counts::default();
        for item in &items {
            summary.add(item.action);
        }
        Self {
            document: "plan",
            contract_version: contract_version(),
            loader: loader.to_owned(),
            release: ReleaseRef::of(release),
            target: target.to_owned(),
            target_release,
            items,
            summary,
        }
    }

    /// The items the target would be changed for, in order.
    pub fn changes(&self) -> impl Iterator<Item = &Item> {
        self.items
            .iter()
            .filter(|item| item.action != Action::Unchanged)
    }

    /// The document as JSON.
    #[must_use]
    pub fn to_value(&self) -> Value {
        value_of(self)
    }
}

/// What became of one planned action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Fate {
    /// The action was carried out.
    Done,
    /// The action was tried and failed.
    Failed,
    /// The action was not tried, because an earlier one failed.
    Skipped,
}

/// One action taken, in a result document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Taken {
    /// The action.
    pub action: Action,
    /// The item.
    pub id: String,
    /// The permanent key, for a record item.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// What became of it.
    pub outcome: Fate,
}

/// The result document: what `apply` did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    document: &'static str,
    contract_version: String,
    /// The loader's name.
    pub loader: String,
    /// The release that was carried.
    pub release: ReleaseRef,
    /// The target.
    pub target: String,
    /// True when every planned action was carried out.
    pub ok: bool,
    /// One entry for each action taken.
    pub items: Vec<Taken>,
    /// Counts of what was done, and of what was left unchanged.
    pub summary: Counts,
    /// A problem details document for each failure.
    pub problems: Vec<ProblemDetails>,
}

impl Outcome {
    /// The result of carrying out `plan`. `failures` holds, by item `id`,
    /// the problem for each action that failed; `skipped` the ids of the
    /// actions that were not tried. Every other planned change was done.
    #[must_use]
    pub fn of(plan: &Plan, failures: BTreeMap<String, ProblemDetails>, skipped: &[String]) -> Self {
        let mut summary = Counts {
            unchanged: plan.summary.unchanged,
            ..Counts::default()
        };
        let mut items = Vec::new();
        for item in plan.changes() {
            let outcome = if failures.contains_key(&item.id) {
                Fate::Failed
            } else if skipped.contains(&item.id) {
                Fate::Skipped
            } else {
                summary.add(item.action);
                Fate::Done
            };
            items.push(Taken {
                action: item.action,
                id: item.id.clone(),
                key: item.key.clone(),
                outcome,
            });
        }
        Self {
            document: "result",
            contract_version: contract_version(),
            loader: plan.loader.clone(),
            release: plan.release.clone(),
            target: plan.target.clone(),
            ok: failures.is_empty() && skipped.is_empty(),
            items,
            summary,
            problems: failures.into_values().collect(),
        }
    }

    /// The result of a plan whose every change was carried out.
    #[must_use]
    pub fn done(plan: &Plan) -> Self {
        Self::of(plan, BTreeMap::new(), &[])
    }

    /// The document as JSON.
    #[must_use]
    pub fn to_value(&self) -> Value {
        value_of(self)
    }
}

/// How a target differs from a release at one item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum DifferenceKind {
    /// In the release, not in the target.
    Missing,
    /// In the target, not in the release. Reported and left alone.
    Unexpected,
    /// In both, and different.
    Changed,
    /// The target claims another release.
    VersionMismatch,
}

/// One difference between the target and the release.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Difference {
    /// The item.
    pub id: String,
    /// The kind of difference.
    pub kind: DifferenceKind,
    /// The attribute that differs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attribute: Option<String>,
    /// The permanent key, for a record item.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// A sentence. It never carries a credential.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

impl Difference {
    /// A difference at the item `id`.
    #[must_use]
    pub fn new(kind: DifferenceKind, id: &str) -> Self {
        Self {
            id: id.to_owned(),
            kind,
            attribute: None,
            key: None,
            detail: None,
        }
    }

    /// This difference, for the record with the permanent key `key`.
    #[must_use]
    pub fn key(mut self, key: &str) -> Self {
        self.key = Some(key.to_owned());
        self
    }

    /// This difference, at one attribute.
    #[must_use]
    pub fn attribute(mut self, attribute: &str) -> Self {
        self.attribute = Some(attribute.to_owned());
        self
    }

    /// This difference, with a sentence of detail.
    #[must_use]
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }
}

/// The drift document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Drift {
    document: &'static str,
    contract_version: String,
    /// The loader's name.
    pub loader: String,
    /// The release the target is compared with.
    pub release: ReleaseRef,
    /// The target.
    pub target: String,
    /// The release version the target says it holds.
    pub target_release: Option<String>,
    /// True when there is no difference.
    pub in_sync: bool,
    /// The differences, sorted by `id`, then `kind`, then `attribute`.
    pub differences: Vec<Difference>,
}

impl Drift {
    /// A drift document of `differences`. Sorts them. When the target
    /// claims a release other than `release`, adds a version mismatch.
    #[must_use]
    pub fn new(
        loader: &str,
        release: &Release,
        target: &str,
        target_release: Option<String>,
        mut differences: Vec<Difference>,
    ) -> Self {
        if let Some(held) = target_release
            .as_deref()
            .filter(|held| *held != release.version())
        {
            differences.push(
                Difference::new(DifferenceKind::VersionMismatch, target).detail(format!(
                    "the target holds release {held}, not {}",
                    release.version()
                )),
            );
        }
        differences.sort();
        Self {
            document: "drift",
            contract_version: contract_version(),
            loader: loader.to_owned(),
            release: ReleaseRef::of(release),
            target: target.to_owned(),
            target_release,
            in_sync: differences.is_empty(),
            differences,
        }
    }

    /// The differences a plan implies: each item to create is missing, and
    /// each item to update or retire is changed.
    #[must_use]
    pub fn of_plan(plan: &Plan, release: &Release) -> Self {
        let differences = plan
            .changes()
            .map(|item| {
                let kind = if item.action == Action::Create {
                    DifferenceKind::Missing
                } else {
                    DifferenceKind::Changed
                };
                let mut difference = Difference::new(kind, &item.id);
                difference.key.clone_from(&item.key);
                difference.detail.clone_from(&item.reason);
                difference
            })
            .collect();
        Self::new(
            &plan.loader,
            release,
            &plan.target,
            plan.target_release.clone(),
            differences,
        )
    }

    /// This document with more differences, sorted in.
    #[must_use]
    pub fn with(mut self, more: Vec<Difference>) -> Self {
        self.differences.extend(more);
        self.differences.sort();
        self.in_sync = self.differences.is_empty();
        self
    }

    /// The document as JSON.
    #[must_use]
    pub fn to_value(&self) -> Value {
        value_of(self)
    }
}
