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
use crate::model::{FIXED_FIELDS, Identity, Model, Record, Relationship};
use crate::ontology::Ontology;
use crate::output::{Outputs, check_mapping};
use crate::profile::{ChangeKind, Profile, Reference, RefersTo, RelationshipRule, TypeShape};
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
    /// The attributes under `omit` that the record carries in the source.
    omitted: Vec<String>,
}

/// Reads and checks the vault at `source`.
///
/// # Errors
///
/// Returns [`CoreError::Io`] or [`CoreError::Input`] if the profile, the
/// registry, the ontology corpus, or a selected folder cannot be read.
pub fn read(source: &Source, outputs: &Outputs) -> Result<Checked, CoreError> {
    let profile = Profile::load(&source.root.join(&source.profile))?;
    let consumers = Consumers::load(&source.root.join(&source.consumers))?;
    read_with(source, outputs, profile, consumers)
}

/// [`read`] with the profile and the registry already read.
pub(crate) fn read_with(
    source: &Source,
    outputs: &Outputs,
    profile: Profile,
    consumers: Consumers,
) -> Result<Checked, CoreError> {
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
    for file in selected_files(source, &profile, &mut findings)? {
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

    let omitted: BTreeSet<(String, String)> = drafts
        .iter()
        .flat_map(|draft| {
            let entity_type = &draft.record.entity_type;
            let omitted = draft.omitted.iter();
            omitted.map(|attribute| (entity_type.clone(), attribute.clone()))
        })
        .collect();
    let (records, relationships) = resolve(&profile, drafts, &mut findings);
    findings.extend(
        coverage_findings(&profile, &ontology, &records, &omitted)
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
fn selected_files(
    source: &Source,
    profile: &Profile,
    findings: &mut Vec<Finding>,
) -> Result<Vec<PathBuf>, CoreError> {
    let root = source.root.as_path();
    let mut walk = Walk {
        root,
        real_root: root
            .canonicalize()
            .map_err(|error| CoreError::io(root, &error))?,
        files: BTreeSet::new(),
        seen: BTreeSet::new(),
        findings,
    };
    for folder in &profile.selection.roots {
        // A link may stand anywhere in the path, not only at its end.
        if let Some(folder) = walk.target(root.join(folder)) {
            walk.folder(&folder)?;
        }
    }
    Ok(walk.files.into_iter().collect())
}

/// The walk over the selected folders. It follows a symbolic link only to a
/// place within the source, and reads what it finds there once, under its own
/// path: a link that leads out would bring in what no commit of the source
/// holds.
struct Walk<'a> {
    root: &'a Path,
    real_root: PathBuf,
    files: BTreeSet<PathBuf>,
    /// The folders read so far, each by its real path.
    seen: BTreeSet<PathBuf>,
    findings: &'a mut Vec<Finding>,
}

impl Walk<'_> {
    fn folder(&mut self, dir: &Path) -> Result<(), CoreError> {
        let failed = |error: std::io::Error| CoreError::io(dir, &error);
        if !self.seen.insert(dir.canonicalize().map_err(failed)?) {
            return Ok(());
        }
        for entry in std::fs::read_dir(dir).map_err(failed)? {
            let entry = entry.map_err(failed)?;
            let path = entry.path();
            let hidden = path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with('.'));
            let is_markdown = path.extension().is_some_and(|extension| extension == "md");
            if hidden || !(path.is_dir() || is_markdown) {
                continue;
            }
            let linked = entry.file_type().map_err(failed)?.is_symlink();
            let Some(path) = (if linked {
                self.target(path)
            } else {
                Some(path)
            }) else {
                continue;
            };
            if path.is_dir() {
                self.folder(&path)?;
            } else {
                self.files.insert(path);
            }
        }
        Ok(())
    }

    /// Where a path leads through its symbolic links, as a path under the
    /// source root. `None`, with a finding, when it leads out of the source. A
    /// path that leads nowhere is returned as it is, and reading it reports
    /// the error.
    fn target(&mut self, link: PathBuf) -> Option<PathBuf> {
        let Ok(real) = link.canonicalize() else {
            return Some(link);
        };
        if let Ok(within) = real.strip_prefix(&self.real_root) {
            return Some(self.root.join(within));
        }
        self.findings.push(
            Finding::new(
                "outside-source",
                "this path leads out of the source; a release holds only what the source holds",
            )
            .at(relative_path(self.root, &link)),
        );
        None
    }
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
        for attribute in unread_references(self.profile, shape, &entity_type, &document) {
            findings.push(
                self.finding(
                    "unresolved-reference",
                    format!(
                        "{attribute} holds a value that is not text, so it names nothing; put a notation that looks like a number in quotes"
                    ),
                )
                .attribute(attribute),
            );
        }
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
                        match (value, entity.get(attribute)) {
                            (Some(value), _) => format!("'{value}'"),
                            (None, None) => "absent".to_owned(),
                            (None, Some(other)) => format!("{other}, which is not text"),
                        },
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
        let mut carried = Vec::new();
        for omitted in &shape.omit {
            if attributes.shift_remove(omitted).is_some() {
                carried.push(omitted.clone());
            }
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
            omitted: carried,
        }
    }
}

/// Each attribute or field that names other records or notations and holds a
/// value that cannot be a name: a number, for one, which is how YAML reads
/// the notation `1.2` without quotes.
fn unread_references(
    profile: &Profile,
    shape: &TypeShape,
    entity_type: &str,
    document: &Value,
) -> BTreeSet<String> {
    let name = |value: &Value| value.is_string() || value.is_null();
    let names = |value: &Value| match value {
        Value::Array(items) => items.iter().all(name),
        other => name(other),
    };
    let entity = document.get("entity");
    let held = |attribute: &str| entity.and_then(|entity| entity.get(attribute));
    let lists = shape
        .successors
        .iter()
        .map(|successors| successors.attribute.as_str())
        .chain(shape.earlier_attribute())
        .chain(
            profile
                .relationships
                .iter()
                .filter(|rule| rule.from == entity_type)
                .filter_map(|rule| rule.source.attribute.as_deref()),
        )
        .filter(|attribute| held(attribute).is_some_and(|value| !names(value)));
    let field = shape
        .earlier_frontmatter()
        .filter(|field| document.get(field).is_some_and(|value| !names(value)));
    let parent = shape
        .parent
        .iter()
        .map(|parent| parent.attribute.as_str())
        .filter(|attribute| held(attribute).is_some_and(|value| !name(value)));
    lists
        .chain(field)
        .chain(parent)
        .map(str::to_owned)
        .collect()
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

/// The targets of the document's own relationships of one type: each a
/// permanent key, or the path of a document from the source root.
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

/// The records of a selection, as a reference in the source finds them.
struct Lookup<'a> {
    /// The permanent key of the record that holds a notation.
    by_notation: HashMap<String, String>,
    /// The entity type of the record under a permanent key.
    types: HashMap<&'a str, &'a str>,
    /// The permanent key of the record read from a path.
    by_path: HashMap<&'a str, &'a str>,
}

impl Lookup<'_> {
    fn key_of(&self, reference: &str, refers_to: RefersTo) -> Option<String> {
        match refers_to {
            RefersTo::Notation => self.by_notation.get(reference).cloned(),
            RefersTo::Key => self
                .types
                .contains_key(reference)
                .then(|| reference.to_owned()),
        }
    }

    /// The records that replace one record, each once, and the references
    /// that reach nothing.
    fn successors<'r>(
        &self,
        rule: &Reference,
        references: &'r [String],
    ) -> (Vec<String>, Vec<&'r str>) {
        let mut keys = Vec::new();
        let mut missed = Vec::new();
        for reference in references {
            match self.key_of(reference, rule.refers_to) {
                None => missed.push(reference.as_str()),
                Some(key) if keys.contains(&key) => {},
                Some(key) => keys.push(key),
            }
        }
        (keys, missed)
    }

    /// The record a relationship reaches under `rule`. The document's own
    /// relationships name a permanent key, or the path of a document from the
    /// source root.
    fn end_of(&self, rule: &RelationshipRule, reference: &str) -> Option<String> {
        let found = if rule.source.attribute.is_some() {
            self.key_of(reference, rule.source.refers_to.unwrap_or_default())
        } else {
            self.key_of(reference, RefersTo::Key).or_else(|| {
                let path = reference.strip_prefix('/').unwrap_or(reference);
                self.by_path.get(path).map(|key| (*key).to_owned())
            })
        };
        found.filter(|key| self.types.get(key.as_str()) == Some(&rule.to.as_str()))
    }

    /// The relationships that start at one record, and each reference that
    /// reaches nothing, with the attribute that holds it. Rules that read one
    /// source may end at different types, so a reference is at fault only
    /// when no rule of that source takes it.
    fn related(
        &self,
        profile: &Profile,
        draft: &Draft,
    ) -> (Vec<Relationship>, Vec<(String, String)>) {
        let mut relationships = Vec::new();
        let mut taken: BTreeSet<(&str, &str, &str)> = BTreeSet::new();
        let mut missed: Vec<(&str, &str, &str)> = Vec::new();
        let pairs = draft.related.iter().filter_map(|(index, references)| {
            let rule = profile.relationships.get(*index)?;
            Some(references.iter().map(move |reference| (rule, reference)))
        });
        for (rule, reference) in pairs.flatten() {
            // An attribute is one source whatever the type of the rules that
            // read it; the document's own relationships are read by type.
            let place = rule.source.attribute.as_deref().map_or(
                ("relationships", rule.rel_type.as_str(), reference.as_str()),
                |attribute| (attribute, "", reference.as_str()),
            );
            if let Some(to) = self.end_of(rule, reference) {
                taken.insert(place);
                relationships.push(Relationship {
                    rel_type: rule.rel_type.clone(),
                    from: draft.record.key.clone(),
                    to,
                    binding: rule.binding,
                });
            } else if !missed.contains(&place) {
                missed.push(place);
            }
        }
        let missed = missed
            .into_iter()
            .filter(|place| !taken.contains(place))
            .map(|(attribute, _, reference)| (attribute.to_owned(), reference.to_owned()))
            .collect();
        (relationships, missed)
    }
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
    let lookup = Lookup {
        by_notation: unique_notations(&by_key, findings),
        types: by_key
            .values()
            .map(|draft| (draft.record.key.as_str(), draft.record.entity_type.as_str()))
            .collect(),
        by_path: by_key
            .values()
            .map(|draft| (draft.record.path.as_str(), draft.record.key.as_str()))
            .collect(),
    };

    let mut records = Vec::new();
    // Two rules may read one relationship from two places. It is one, and it
    // binds when either rule says so.
    let mut relationships: BTreeMap<(String, String, String), bool> = BTreeMap::new();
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
            record.parent = lookup.key_of(reference, rule.refers_to);
            if record.parent.is_none() {
                findings.push(unresolved(&rule.attribute, reference));
            }
        }
        if let Some(rule) = &shape.successors {
            let (keys, missed) = lookup.successors(rule, &draft.successors);
            record.successors = keys;
            findings.extend(missed.iter().map(|r| unresolved(&rule.attribute, r)));
        }
        let (found, missed) = lookup.related(profile, draft);
        for one in found {
            *relationships
                .entry((one.rel_type, one.from, one.to))
                .or_default() |= one.binding;
        }
        findings.extend(
            missed
                .iter()
                .map(|(attribute, reference)| unresolved(attribute, reference)),
        );
        records.push(record);
    }
    cycle_findings(&records, findings);
    let relationships = relationships
        .into_iter()
        .map(|((rel_type, from, to), binding)| Relationship {
            rel_type,
            from,
            to,
            binding,
        })
        .collect();
    (records, relationships)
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

/// The attributes the profile reads the parent and the relationships of a type
/// from, each with its place in the profile.
///
/// The attributes for successors and earlier notations are not given: no
/// record carries one until the first is retired or renamed. Nor is one under
/// `omit`: the records no longer show whether they carried it.
fn references<'a>(profile: &'a Profile, entity_type: &str) -> Vec<(String, &'a str)> {
    let Some(shape) = profile.types.get(entity_type) else {
        return Vec::new();
    };
    let parent = shape
        .parent
        .iter()
        .map(|parent| (format!("types.{entity_type}.parent"), &*parent.attribute));
    let related = profile
        .relationships
        .iter()
        .filter(|rule| rule.from == entity_type)
        .filter_map(|rule| {
            let name = rule.source.attribute.as_deref()?;
            Some(("relationships".to_owned(), name))
        });
    parent
        .chain(related)
        .filter(|(_, name)| !shape.omit.iter().any(|omitted| omitted == name))
        .collect()
}

/// The attributes under `omit` and `changes` of a type, each with the field that
/// names it. A name written wrongly under `omit` lets the attribute out.
///
/// Not given are the attributes for successors and earlier notations, which no
/// record carries until the first is retired or renamed, and those that name a
/// record, which are refused under `omit` for what they are.
fn named_elsewhere<'a>(profile: &'a Profile, entity_type: &str) -> Vec<(&'static str, &'a str)> {
    let Some(shape) = profile.types.get(entity_type) else {
        return Vec::new();
    };
    let successors = shape.successors.as_ref().map(|s| s.attribute.as_str());
    let omit = shape.omit.iter().map(|name| ("omit", name.as_str()));
    omit.chain(shape.changes.keys().map(|name| ("changes", name.as_str())))
        .filter(|(_, name)| {
            Some(*name) != successors
                && Some(*name) != shape.earlier_attribute()
                && !IDENTITY.contains(name)
        })
        .collect()
}

/// The rules that hold a profile to the records it selects: every selected
/// type has a record, and every attribute the contract names, or a parent or
/// relationship is read from, is one the type can carry. Both catch a name written wrongly in the profile.
///
/// `omitted` holds each attribute under `omit` that a record carries, with the
/// record's type: the records themselves no longer show it.
fn coverage_findings(
    profile: &Profile,
    ontology: &Ontology,
    records: &[Record],
    omitted: &BTreeSet<(String, String)>,
) -> Vec<Finding> {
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
        let unknown = |attribute: &str| {
            defined
                .and_then(|properties| properties.get(attribute))
                .is_none()
                && !carried(attribute)
        };
        for (field, attribute) in named_elsewhere(profile, entity_type) {
            let known = omitted.contains(&(entity_type.clone(), attribute.to_owned()));
            if !known && unknown(attribute) {
                findings.push(
                    Finding::new(
                        "invalid-profile",
                        format!(
                            "{field} of {entity_type} names {attribute}, which no selected record carries and the type's own schema in the ontology does not define, so it has no effect; correct the name, or, if a trait of the type defines it, add it once a record carries it"
                        ),
                    )
                    .attribute(format!("types.{entity_type}.{field}")),
                );
            }
        }
        for (place, attribute) in references(profile, entity_type) {
            if unknown(attribute) {
                findings.push(
                    Finding::new(
                        "invalid-profile",
                        format!(
                            "{place} reads the attribute {attribute} of {entity_type}, which the ontology does not define for the type and no selected record carries"
                        ),
                    )
                    .attribute(place),
                );
            }
        }
        for attribute in profile.contract(entity_type) {
            if unknown(attribute) {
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
    for (entity_type, shape) in &profile.types {
        findings.extend(shape_findings(profile, entity_type, shape));
    }
    let mut found = |slug: &str, attribute: &str, detail: String| {
        findings.push(Finding::new(slug, detail).attribute(attribute));
    };
    if Path::new(&profile.ontology.corpus).is_absolute() {
        found(
            "invalid-profile",
            "ontology.corpus",
            "the corpus is an absolute path; name it from the source root, so that every copy of the source has its own".to_owned(),
        );
    }
    for root in &profile.selection.roots {
        if Path::new(root).is_absolute() {
            found(
                "invalid-profile",
                "selection.roots",
                format!("the folder {root} is an absolute path; name it from the source root"),
            );
        }
    }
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

/// The attributes by which every output and the index name a record.
const IDENTITY: [&str; 3] = ["name", "entity_id", "entity_type"];

/// The rules for the contract of one type and the kinds of change it gives.
fn shape_findings(profile: &Profile, entity_type: &str, shape: &TypeShape) -> Vec<Finding> {
    let mut findings = Vec::new();
    let mut found = |field: &str, detail: String| {
        findings.push(
            Finding::new("invalid-profile", detail)
                .attribute(format!("types.{entity_type}.{field}")),
        );
    };
    for attribute in &shape.contract {
        if FIXED_FIELDS.contains(&attribute.as_str())
            && !holds_fixed_field(profile, entity_type, shape, attribute)
        {
            found(
                "contract",
                format!(
                    "the contract of {entity_type} names {attribute}, which is the name of a field every record has; the outputs would write that field in its place"
                ),
            );
        }
        if shape.omit.contains(attribute) {
            found(
                "omit",
                format!(
                    "{attribute} of {entity_type} is in the contract and under omit; an attribute left out of the release has no value to give a consumer"
                ),
            );
        }
    }
    for attribute in IDENTITY {
        if shape.omit.iter().any(|omitted| omitted == attribute) {
            found(
                "omit",
                format!(
                    "{attribute} of {entity_type} is under omit; every output and the index name a record by it, so it cannot be left out"
                ),
            );
        }
    }
    for (attribute, kind) in &shape.changes {
        let contracted = shape.contract.contains(attribute);
        let why = if !kind.describes_an_attribute() {
            "says what happened to a record, a contract, or an output, not to one attribute"
        } else if *kind == ChangeKind::Correction && contracted {
            "is for a change outside the contract, and the attribute is in it"
        } else {
            continue;
        };
        found(
            "changes",
            format!(
                "a change to {attribute} of {entity_type} is given the kind {}, which {why}",
                kind.as_str()
            ),
        );
    }
    findings
}

/// True when an attribute that has a fixed field's name is what the field is
/// made from, so that both say the same thing.
fn holds_fixed_field(
    profile: &Profile,
    entity_type: &str,
    shape: &TypeShape,
    attribute: &str,
) -> bool {
    let made_from = |reference: &Option<Reference>| {
        reference.as_ref().is_some_and(|r| r.attribute == attribute)
    };
    match attribute {
        "name" => true,
        "status" => shape.status.attribute == attribute,
        "parent" => made_from(&shape.parent),
        "successors" => made_from(&shape.successors),
        "earlier" => shape.earlier_attribute() == Some(attribute),
        "bound" => {
            let mut binding = profile
                .relationships
                .iter()
                .filter(|rule| rule.binding && rule.from == entity_type)
                .peekable();
            binding.peek().is_some()
                && binding.all(|rule| rule.source.attribute.as_deref() == Some(attribute))
        },
        _ => false,
    }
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
    let supported = crate::interfaces::version_of("consumer-registry").unwrap_or_default();
    let written = &consumers.interface_version;
    // A registry that is not there names no version.
    if !written.is_empty() && major(written) != major(&supported) {
        findings.push(
            Finding::new(
                "unsupported-interface-version",
                format!(
                    "the registry is written against consumer registry interface {written}; this build supports {supported}"
                ),
            )
            .attribute("interfaceVersion"),
        );
    }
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
