//! Reading a vault under the source contract.
//!
//! [`read`] loads the profile, the consumer registry, and the ontology, then
//! selects and checks every record. A file that cannot be read at all is an
//! error; everything else that is wrong is a finding, and all findings are
//! returned together.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use jsonschema::Validator;
use mif_core::OntologyReference;
use semver::{Version, VersionReq};
use serde_json::{Map, Value, json};

use crate::consumers::Consumers;
use crate::model::{Identity, Model, Record, Relationship};
use crate::ontology::Ontology;
use crate::output::{Outputs, check_mapping};
use crate::profile::{Profile, RefersTo, TypeShape};
use crate::{CoreError, Finding};

/// Where a vault is and where its profile and registry are within it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    /// The source repository root.
    pub root: PathBuf,
    /// The profile, relative to the root.
    pub profile: PathBuf,
    /// The consumer registry, relative to the root.
    pub consumers: PathBuf,
}

impl Source {
    /// A source at `root` with the profile and registry at their default
    /// names.
    pub fn at(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            profile: PathBuf::from("release-profile.yaml"),
            consumers: PathBuf::from("consumers.yaml"),
        }
    }
}

/// A vault as read: its parts, and everything the checks found.
#[derive(Debug, Clone)]
pub struct Checked {
    /// The profile.
    pub profile: Profile,
    /// The consumer registry.
    pub consumers: Consumers,
    /// The resolved ontology.
    pub ontology: Ontology,
    /// The selected records, ordered by permanent key.
    pub records: Vec<Record>,
    /// The relationships, ordered.
    pub relationships: Vec<Relationship>,
    /// Everything the checks found.
    pub findings: Vec<Finding>,
}

impl Checked {
    /// The document the `check` command prints, without its `command` field.
    pub fn report(&self) -> Value {
        let mut records = Map::new();
        for entity_type in &self.profile.selection.types {
            let count = self
                .records
                .iter()
                .filter(|record| &record.entity_type == entity_type)
                .count();
            records.insert(entity_type.clone(), json!(count));
        }
        json!({
            "ok": self.findings.is_empty(),
            "profile": self.profile.name,
            "records": records,
            "findings": self.findings,
        })
    }

    /// The release model, once the vault has no findings.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::Findings`] if the checks found anything.
    pub fn into_model(self, identity: Identity) -> Result<Model, CoreError> {
        if let Some(first) = self.findings.first() {
            return Err(CoreError::Findings {
                command: "check",
                count: self.findings.len(),
                first: first.detail.clone(),
            });
        }
        Ok(Model {
            identity,
            profile: self.profile,
            ontology: self.ontology,
            consumers: self.consumers,
            records: self.records,
            relationships: self.relationships,
        })
    }
}

/// A record as first read, with its references still as the source holds
/// them.
struct Draft {
    record: Record,
    parent: Option<String>,
    successors: Vec<String>,
    /// For each relationship rule that starts at this record's type: the
    /// rule's index and the references.
    related: Vec<(usize, Vec<String>)>,
}

/// Reads and checks the vault at `source`.
///
/// # Errors
///
/// Returns [`CoreError::Io`] or [`CoreError::Input`] if the profile, the
/// registry, the ontology corpus, or a selected folder cannot be read.
pub fn read(source: &Source, outputs: &Outputs) -> Result<Checked, CoreError> {
    let profile_path = source.root.join(&source.profile);
    let consumers_path = source.root.join(&source.consumers);
    let profile = Profile::load(&profile_path)?;
    let consumers = Consumers::load(&consumers_path)?;
    let ontology = Ontology::load(
        &source.root.join(&profile.ontology.corpus),
        &profile.ontology.id,
    )?;

    let profile_file = source.profile.display().to_string();
    let mut findings: Vec<Finding> = profile_findings(&profile, &ontology, outputs)
        .into_iter()
        .map(|finding| finding.at(profile_file.clone()))
        .collect();
    let consumers_file = source.consumers.display().to_string();
    findings.extend(
        consumers_findings(&profile, &consumers)
            .into_iter()
            .map(|finding| finding.at(consumers_file.clone())),
    );

    let accepted = VersionReq::parse(&profile.ontology.versions).ok();
    let record_schema = crate::schema::validator("source-record.schema.json")?;
    let mut drafts = Vec::new();
    for file in selected_files(source, &profile)? {
        let relative = relative_path(&source.root, &file);
        let text = std::fs::read_to_string(&file).map_err(|error| CoreError::io(&file, &error))?;
        let reader = Reader {
            profile: &profile,
            ontology: &ontology,
            accepted: accepted.as_ref(),
            record_schema: &record_schema,
            path: &relative,
        };
        if let Some(draft) = reader.read(&text, &mut findings) {
            drafts.push(draft);
        }
    }

    let (records, relationships) = resolve(&profile, drafts, &mut findings);
    findings.extend(
        coverage_findings(&profile, &ontology, &records)
            .into_iter()
            .map(|finding| finding.at(profile_file.clone())),
    );
    Ok(Checked {
        profile,
        consumers,
        ontology,
        records,
        relationships,
        findings,
    })
}

fn relative_path(root: &Path, file: &Path) -> String {
    file.strip_prefix(root)
        .unwrap_or(file)
        .components()
        .map(|component| component.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

/// Every markdown file under the profile's roots, in a fixed order.
fn selected_files(source: &Source, profile: &Profile) -> Result<Vec<PathBuf>, CoreError> {
    let mut files = BTreeSet::new();
    for root in &profile.selection.roots {
        walk(&source.root.join(root), &mut files)?;
    }
    Ok(files.into_iter().collect())
}

fn walk(dir: &Path, into: &mut BTreeSet<PathBuf>) -> Result<(), CoreError> {
    let entries = std::fs::read_dir(dir).map_err(|error| CoreError::io(dir, &error))?;
    for entry in entries {
        let path = entry.map_err(|error| CoreError::io(dir, &error))?.path();
        let hidden = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with('.'));
        if hidden {
            continue;
        }
        if path.is_dir() {
            walk(&path, into)?;
        } else if path.extension().is_some_and(|extension| extension == "md") {
            into.insert(path);
        }
    }
    Ok(())
}

struct Reader<'a> {
    profile: &'a Profile,
    ontology: &'a Ontology,
    accepted: Option<&'a VersionReq>,
    record_schema: &'a Validator,
    path: &'a str,
}

impl Reader<'_> {
    fn finding(&self, slug: &str, detail: impl Into<String>) -> Finding {
        Finding::new(slug, detail).at(self.path)
    }

    /// Reads one file. Returns `None` for a file that is not a record, and
    /// for a record too broken to carry further.
    ///
    /// A byte order mark and `\r\n` line endings are not part of a record: a
    /// checkout on Windows gives the records of a checkout elsewhere.
    fn read(&self, text: &str, findings: &mut Vec<Finding>) -> Option<Draft> {
        let text = &*mif_frontmatter::normalize_text(text);
        if !text.starts_with("---\n") {
            return None;
        }
        let (frontmatter, body) = match mif_frontmatter::parse_markdown(text) {
            Ok(parsed) => parsed,
            Err(error) => {
                findings.push(self.finding("unparseable-document", error.to_string()));
                return None;
            },
        };
        let entity_type = frontmatter
            .get("entity")
            .and_then(|entity| entity.get("entity_type"))
            .and_then(|value| value.as_str())?
            .to_owned();
        let shape = self.profile.types.get(&entity_type)?;
        if !self.profile.selection.types.contains(&entity_type) || !self.in_namespace(&frontmatter)
        {
            return None;
        }
        let document = match mif_frontmatter::md_to_jsonld(&frontmatter, &body) {
            Ok(document) => document,
            Err(error) => {
                findings.push(self.finding("unprojectable-document", error.to_string()));
                return None;
            },
        };
        if let Err(error) = mif_frontmatter::roundtrip_lossless(text) {
            findings.push(self.finding("lossy-round-trip", error.to_string()));
        }
        if let Err(error) = mif_schema::validate_document(&document) {
            findings.push(self.finding("invalid-mif-document", error.to_string()));
        }
        for error in self.record_schema.iter_errors(&document) {
            let place = error.instance_path().to_string();
            let mut finding =
                self.finding("source-contract-violation", format!("{error} at {place}"));
            if let Some(attribute) = place.strip_prefix("/entity/") {
                finding = finding.attribute(attribute);
            }
            findings.push(finding);
        }
        let key = document
            .get("@id")
            .and_then(Value::as_str)
            .and_then(|id| id.strip_prefix("urn:mif:"))
            .map(str::to_owned);
        let entity = document.get("entity").and_then(Value::as_object).cloned();
        let (Some(key), Some(entity)) = (key, entity) else {
            return None;
        };
        let text_of = |name: &str| entity.get(name).and_then(Value::as_str).map(str::to_owned);
        let (Some(notation), Some(name)) = (text_of("entity_id"), text_of("name")) else {
            return None;
        };
        self.check_pin(&document, &key, findings);
        for (attribute, message) in self
            .ontology
            .violations(&entity_type, &Value::Object(entity.clone()))
        {
            let mut finding = self.finding("invalid-entity", message).key(&key);
            if let Some(attribute) = attribute {
                finding = finding.attribute(attribute);
            }
            findings.push(finding);
        }
        let status = self.status(shape, &entity, &key, findings);
        let draft = self.draft(shape, &document, &entity, body);
        let status = status?;
        Some(Draft {
            record: Record {
                key,
                entity_type,
                notation,
                name,
                status,
                ..draft.record
            },
            ..draft
        })
    }

    fn in_namespace(&self, frontmatter: &mif_frontmatter::Frontmatter) -> bool {
        let Some(namespaces) = &self.profile.selection.namespaces else {
            return true;
        };
        let namespace = frontmatter
            .get("namespace")
            .and_then(|value| value.as_str())
            .unwrap_or_default();
        namespaces
            .iter()
            .any(|prefix| namespace.starts_with(prefix.as_str()))
    }

    /// The exact version a record's ontology pin stands for: the number it
    /// gives, or for `latest` the version of the definition the vault holds
    /// for that id. `None` when the pin has no version or names an ontology
    /// the vault does not hold.
    fn exact_pin_version(&self, document: &Value) -> Option<String> {
        let pin: OntologyReference =
            serde_json::from_value(document.get("ontology")?.clone()).ok()?;
        let loaded = self.ontology.version_of(&pin.id)?;
        pin.resolved_version(loaded).map(str::to_owned)
    }

    fn check_pin(&self, document: &Value, key: &str, findings: &mut Vec<Finding>) {
        let pin = |field: &str| {
            document
                .pointer(&format!("/ontology/{field}"))
                .and_then(Value::as_str)
                .unwrap_or_default()
        };
        let (id, version) = (pin("id"), pin("version"));
        if !self.ontology.reached_by(id) {
            findings.push(
                self.finding(
                    "ontology-pin",
                    format!(
                        "the record pins ontology {id}, which is not {} and does not extend it",
                        self.ontology.id
                    ),
                )
                .key(key)
                .attribute("ontology.id"),
            );
        } else if id == self.ontology.id && version != OntologyReference::LATEST {
            // A pin that says `latest` stands for the definition the vault
            // holds, which is checked once against the profile's range and
            // not again for each record.
            let fits = Version::parse(version)
                .ok()
                .zip(self.accepted)
                .is_some_and(|(version, accepted)| accepted.matches(&version));
            if !fits {
                findings.push(
                    self.finding(
                        "ontology-pin",
                        format!(
                            "the record pins {id} {version}; the profile accepts {}",
                            self.profile.ontology.versions
                        ),
                    )
                    .key(key)
                    .attribute("ontology.version"),
                );
            }
        }
    }

    fn status(
        &self,
        shape: &TypeShape,
        entity: &Map<String, Value>,
        key: &str,
        findings: &mut Vec<Finding>,
    ) -> Option<crate::profile::Status> {
        let attribute = &shape.status.attribute;
        let value = entity.get(attribute).and_then(Value::as_str);
        let status = value.and_then(|value| shape.status.map.get(value)).copied();
        if status.is_none() {
            let mapped: Vec<&str> = shape.status.map.keys().map(String::as_str).collect();
            findings.push(
                self.finding(
                    "unmapped-status",
                    format!(
                        "{attribute} is {}; the profile maps {}",
                        value.map_or_else(|| "absent".to_owned(), |value| format!("'{value}'")),
                        mapped.join(", ")
                    ),
                )
                .key(key)
                .attribute(attribute),
            );
        }
        status
    }

    /// The parts of a draft that need no checking: attributes, references as
    /// the source holds them, and the projection without omitted attributes.
    fn draft(
        &self,
        shape: &TypeShape,
        document: &Value,
        entity: &Map<String, Value>,
        body: String,
    ) -> Draft {
        let entity_type = entity
            .get("entity_type")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let mut attributes = entity.clone();
        for fixed in ["name", "entity_type", "entity_id"] {
            attributes.shift_remove(fixed);
        }
        let mut document = document.clone();
        // A release never says `latest`: it names the exact version.
        if let Some(exact) = self.exact_pin_version(&document)
            && let Some(pin) = document.get_mut("ontology").and_then(Value::as_object_mut)
        {
            pin.insert("version".to_owned(), Value::String(exact));
        }
        for omitted in &shape.omit {
            attributes.shift_remove(omitted);
            if let Some(entity) = document.get_mut("entity").and_then(Value::as_object_mut) {
                entity.shift_remove(omitted);
            }
        }
        let earlier_notations = shape
            .earlier_attribute()
            .map(|attribute| strings(entity.get(attribute)))
            .or_else(|| {
                shape
                    .earlier_frontmatter()
                    .map(|field| strings(document.get(field)))
            })
            .unwrap_or_default();
        let parent = shape
            .parent
            .as_ref()
            .and_then(|parent| entity.get(&parent.attribute))
            .and_then(Value::as_str)
            .map(str::to_owned);
        let successors = shape
            .successors
            .as_ref()
            .map(|successors| strings(entity.get(&successors.attribute)))
            .unwrap_or_default();
        let related = self
            .profile
            .relationships
            .iter()
            .enumerate()
            .filter(|(_, rule)| rule.from == entity_type)
            .map(|(index, rule)| {
                let references = rule.source.attribute.as_ref().map_or_else(
                    || frontmatter_targets(&document, &rule.rel_type),
                    |attribute| strings(entity.get(attribute)),
                );
                (index, references)
            })
            .collect();
        Draft {
            record: Record {
                key: String::new(),
                entity_type: String::new(),
                notation: String::new(),
                earlier_notations,
                name: String::new(),
                status: crate::profile::Status::Proposed,
                attributes,
                parent: None,
                successors: Vec::new(),
                body,
                document,
                path: self.path.to_owned(),
            },
            parent,
            successors,
            related,
        }
    }
}

fn strings(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect(),
        Some(Value::String(one)) => vec![one.clone()],
        _ => Vec::new(),
    }
}

/// The targets of the document's own relationships of one type, as permanent
/// keys.
fn frontmatter_targets(document: &Value, rel_type: &str) -> Vec<String> {
    document
        .get("relationships")
        .and_then(Value::as_array)
        .map(|relationships| {
            relationships
                .iter()
                .filter(|relationship| {
                    relationship.get("type").and_then(Value::as_str) == Some(rel_type)
                })
                .filter_map(|relationship| relationship.get("target").and_then(Value::as_str))
                .map(|target| target.strip_prefix("urn:mif:").unwrap_or(target).to_owned())
                .collect()
        })
        .unwrap_or_default()
}

/// The cross-record checks: unique keys and notations, references, and
/// cycles. Returns the records and relationships with every reference turned
/// into a permanent key.
fn resolve(
    profile: &Profile,
    drafts: Vec<Draft>,
    findings: &mut Vec<Finding>,
) -> (Vec<Record>, Vec<Relationship>) {
    let by_key = unique_keys(drafts, findings);
    let by_notation = unique_notations(&by_key, findings);

    let types: HashMap<String, String> = by_key
        .values()
        .map(|draft| (draft.record.key.clone(), draft.record.entity_type.clone()))
        .collect();
    let lookup = |reference: &str, refers_to: RefersTo| -> Option<String> {
        match refers_to {
            RefersTo::Notation => by_notation.get(reference).cloned(),
            RefersTo::Key => types.contains_key(reference).then(|| reference.to_owned()),
        }
    };

    let mut records = Vec::new();
    let mut relationships = BTreeSet::new();
    for draft in by_key.values() {
        let mut record = draft.record.clone();
        let Some(shape) = profile.types.get(&record.entity_type) else {
            continue;
        };
        let unresolved = |attribute: &str, reference: &str| {
            Finding::new(
                "unresolved-reference",
                format!("{attribute} names {reference}, which is not a record in the selection"),
            )
            .at(&record.path)
            .key(&record.key)
            .attribute(attribute)
        };
        if let (Some(rule), Some(reference)) = (&shape.parent, &draft.parent) {
            record.parent = lookup(reference, rule.refers_to);
            if record.parent.is_none() {
                findings.push(unresolved(&rule.attribute, reference));
            }
        }
        if let Some(rule) = &shape.successors {
            for reference in &draft.successors {
                match lookup(reference, rule.refers_to) {
                    Some(key) => record.successors.push(key),
                    None => findings.push(unresolved(&rule.attribute, reference)),
                }
            }
        }
        for (index, references) in &draft.related {
            let Some(rule) = profile.relationships.get(*index) else {
                continue;
            };
            let attribute = rule.source.attribute.as_deref().unwrap_or("relationships");
            let refers_to = if rule.source.attribute.is_some() {
                rule.source.refers_to.unwrap_or_default()
            } else {
                RefersTo::Key
            };
            for reference in references {
                let target = lookup(reference, refers_to)
                    .filter(|key| types.get(key).is_some_and(|t| *t == rule.to));
                match target {
                    Some(to) => relationships.extend([Relationship {
                        rel_type: rule.rel_type.clone(),
                        from: record.key.clone(),
                        to,
                        binding: rule.binding,
                    }]),
                    None => findings.push(unresolved(attribute, reference)),
                }
            }
        }
        records.push(record);
    }
    cycle_findings(&records, findings);
    (records, relationships.into_iter().collect())
}

/// Keeps the first draft under each permanent key and reports every later
/// one that shares it.
fn unique_keys(drafts: Vec<Draft>, findings: &mut Vec<Finding>) -> BTreeMap<String, Draft> {
    let mut by_key: BTreeMap<String, Draft> = BTreeMap::new();
    for draft in drafts {
        if let Some(first) = by_key.get(&draft.record.key) {
            findings.push(
                Finding::new(
                    "duplicate-key",
                    format!(
                        "{} and {} share the permanent key {}",
                        first.record.path, draft.record.path, draft.record.key
                    ),
                )
                .at(&draft.record.path)
                .key(&draft.record.key),
            );
            continue;
        }
        by_key.insert(draft.record.key.clone(), draft);
    }
    by_key
}

/// Maps each notation to the permanent key of the record that holds it, and
/// reports a notation two records share or one that is an earlier notation of
/// another record.
fn unique_notations(
    by_key: &BTreeMap<String, Draft>,
    findings: &mut Vec<Finding>,
) -> HashMap<String, String> {
    let mut by_notation: HashMap<String, String> = HashMap::new();
    for draft in by_key.values() {
        let record = &draft.record;
        if let Some(other) = by_notation.get(&record.notation) {
            findings.push(
                Finding::new(
                    "duplicate-notation",
                    format!(
                        "{} and {} share the notation {}",
                        by_key.get(other).map_or("", |d| d.record.path.as_str()),
                        record.path,
                        record.notation
                    ),
                )
                .at(&record.path)
                .key(&record.key)
                .attribute("entity_id"),
            );
        } else {
            by_notation.insert(record.notation.clone(), record.key.clone());
        }
    }
    for draft in by_key.values() {
        let record = &draft.record;
        for earlier in &record.earlier_notations {
            let Some(other) = by_notation.get(earlier).filter(|key| **key != record.key) else {
                continue;
            };
            findings.push(
                Finding::new(
                    "notation-reused",
                    format!(
                        "the notation {earlier} of {} is an earlier notation of {}",
                        by_key.get(other).map_or("", |d| d.record.path.as_str()),
                        record.path
                    ),
                )
                .at(&record.path)
                .key(&record.key),
            );
        }
    }
    by_notation
}

fn cycle_findings(records: &[Record], findings: &mut Vec<Finding>) {
    let parents: HashMap<&str, &str> = records
        .iter()
        .filter_map(|record| Some((record.key.as_str(), record.parent.as_deref()?)))
        .collect();
    let mut reported: BTreeSet<&str> = BTreeSet::new();
    for record in records {
        let Some(seen) = cycle_from(&parents, record.key.as_str()) else {
            continue;
        };
        if seen.iter().all(|key| !reported.contains(key)) {
            findings.push(
                Finding::new(
                    "hierarchy-cycle",
                    format!("these records form a cycle of parents: {}", seen.join(", ")),
                )
                .at(&record.path)
                .key(&record.key),
            );
        }
        reported.extend(seen);
    }
}

/// The keys on the chain of parents from `start` back to `start`, or `None`
/// when the chain ends or closes on another record first.
fn cycle_from<'a>(parents: &HashMap<&'a str, &'a str>, start: &'a str) -> Option<Vec<&'a str>> {
    let mut seen = vec![start];
    let mut at = start;
    while let Some(parent) = parents.get(at) {
        if *parent == start {
            return Some(seen);
        }
        if seen.contains(parent) {
            return None;
        }
        seen.push(parent);
        at = parent;
    }
    None
}

/// The rules that hold a profile to the records it selects: every selected
/// type has a record, and every contract attribute is one the type can
/// carry. Both catch a name written wrongly in the profile.
fn coverage_findings(profile: &Profile, ontology: &Ontology, records: &[Record]) -> Vec<Finding> {
    let mut findings = Vec::new();
    for entity_type in &profile.selection.types {
        let of_type: Vec<&Record> = records
            .iter()
            .filter(|record| &record.entity_type == entity_type)
            .collect();
        if of_type.is_empty() {
            findings.push(
                Finding::new(
                    "no-records-selected",
                    format!("the selection holds no record of the type {entity_type}; check selection.namespaces and the type's name"),
                )
                .attribute("selection"),
            );
        }
        let defined = ontology
            .types
            .get(entity_type)
            .and_then(|schema| schema.get("properties"));
        let carried = |attribute: &str| {
            of_type.iter().any(|record| {
                record
                    .document
                    .pointer(&format!("/entity/{attribute}"))
                    .is_some()
            })
        };
        for attribute in profile.contract(entity_type) {
            if defined
                .and_then(|properties| properties.get(attribute))
                .is_none()
                && !carried(attribute)
            {
                findings.push(
                    Finding::new(
                        "unknown-contract-attribute",
                        format!(
                            "the contract of {entity_type} names {attribute}, which the ontology does not define for the type and no selected record carries"
                        ),
                    )
                    .attribute(format!("types.{entity_type}.contract")),
                );
            }
        }
    }
    findings
}

/// The rules `check` applies to a profile.
fn profile_findings(profile: &Profile, ontology: &Ontology, outputs: &Outputs) -> Vec<Finding> {
    let mut findings = version_findings(profile, ontology);
    let mut found = |slug: &str, attribute: &str, detail: String| {
        findings.push(Finding::new(slug, detail).attribute(attribute));
    };
    for entity_type in &profile.selection.types {
        if !profile.types.contains_key(entity_type) {
            found(
                "invalid-profile",
                "types",
                format!("the selected type {entity_type} has no entry under types"),
            );
        }
        if !ontology.types.contains_key(entity_type) {
            found(
                "invalid-profile",
                "selection.types",
                format!(
                    "the ontology {} defines no entity type {entity_type}",
                    ontology.id
                ),
            );
        }
    }
    for rule in &profile.relationships {
        for end in [&rule.from, &rule.to] {
            if !profile.selection.types.contains(end) {
                found(
                    "invalid-profile",
                    "relationships",
                    format!(
                        "the relationship {} names {end}, which is not a selected type",
                        rule.rel_type
                    ),
                );
            }
        }
        if !ontology.relationships.contains_key(&rule.rel_type) {
            found(
                "invalid-profile",
                "relationships",
                format!(
                    "the ontology {} defines no relationship {}",
                    ontology.id, rule.rel_type
                ),
            );
        }
    }
    for (name, mapping) in &profile.outputs {
        let attribute = format!("outputs.{name}");
        match outputs.get(name) {
            None => found(
                "output-not-registered",
                &attribute,
                format!(
                    "the profile asks for the output {name}, which this build does not register"
                ),
            ),
            Some(output) => {
                if let Err(error) = check_mapping(output, mapping) {
                    found("invalid-mapping", &attribute, error.to_string());
                }
            },
        }
    }
    for (kind, level) in &profile.change_rules.levels {
        if *level < kind.default_level() {
            found(
                "invalid-profile",
                "changeRules.levels",
                format!(
                    "{} is set to {}, lower than its default {}",
                    kind.as_str(),
                    level.as_str(),
                    kind.default_level().as_str()
                ),
            );
        }
    }
    findings
}

/// The rules for the versions a profile names: the profile interface it is
/// written against and the ontology versions it accepts.
fn version_findings(profile: &Profile, ontology: &Ontology) -> Vec<Finding> {
    let mut findings = Vec::new();
    let mut found = |slug: &str, attribute: &str, detail: String| {
        findings.push(Finding::new(slug, detail).attribute(attribute));
    };
    let supported = crate::interfaces::version_of("profile").unwrap_or_default();
    if major(&profile.interface_version) != major(&supported) {
        found(
            "unsupported-interface-version",
            "interfaceVersion",
            format!(
                "the profile is written against profile interface {}; this build supports {supported}",
                profile.interface_version
            ),
        );
    }
    match VersionReq::parse(&profile.ontology.versions) {
        Err(error) => found(
            "invalid-profile",
            "ontology.versions",
            format!(
                "'{}' is not a version requirement: {error}",
                profile.ontology.versions
            ),
        ),
        Ok(accepted) => {
            let fits = Version::parse(&ontology.version).is_ok_and(|v| accepted.matches(&v));
            if !fits {
                found(
                    "invalid-profile",
                    "ontology.versions",
                    format!(
                        "the corpus holds {} {}; the profile accepts {}",
                        ontology.id, ontology.version, profile.ontology.versions
                    ),
                );
            }
        },
    }
    findings
}

fn major(version: &str) -> Option<u64> {
    Version::parse(version).ok().map(|version| version.major)
}

/// The rules `check` applies to a consumer registry.
fn consumers_findings(profile: &Profile, consumers: &Consumers) -> Vec<Finding> {
    let mut findings = Vec::new();
    let mut names = BTreeSet::new();
    for consumer in &consumers.consumers {
        let mut found = |attribute: &str, detail: String| {
            findings.push(
                Finding::new(
                    "invalid-registry",
                    format!("consumer {}: {detail}", consumer.name),
                )
                .attribute(attribute),
            );
        };
        if !names.insert(consumer.name.as_str()) {
            found("name", "the name is used more than once".to_owned());
        }
        for output in &consumer.reads {
            if !profile.outputs.contains_key(output) {
                found(
                    "reads",
                    format!("the profile does not emit the output {output}"),
                );
            }
        }
        let lists = [
            ("dependsOn.attributes", &consumer.depends_on.attributes),
            ("dependsOn.values", &consumer.depends_on.values),
        ];
        let listed = lists
            .into_iter()
            .flat_map(|(field, by_type)| by_type.iter().map(move |entry| (field, entry)));
        for (field, (entity_type, attributes)) in listed {
            let contract = profile.contract(entity_type);
            for attribute in attributes.iter().filter(|a| !contract.contains(a)) {
                found(
                    field,
                    format!("{attribute} is not in the contract of {entity_type}"),
                );
            }
        }
        for rel_type in &consumer.depends_on.relationships {
            if !profile
                .relationships
                .iter()
                .any(|rule| &rule.rel_type == rel_type)
            {
                found(
                    "dependsOn.relationships",
                    format!("the profile does not carry the relationship {rel_type}"),
                );
            }
        }
    }
    findings
}
