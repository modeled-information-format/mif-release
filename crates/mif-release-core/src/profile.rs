//! The profile model: `release-profile.yaml` as typed data.
//!
//! The file is validated against `profile.schema.json` before it is read
//! into the model, so the model and the schema cannot disagree on a field.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::CoreError;

/// One of the four statuses every release uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// Under development or review.
    Proposed,
    /// In force.
    Accepted,
    /// In force, with an end planned.
    Retiring,
    /// No longer in use.
    Retired,
}

impl Status {
    /// All four, in the order a manifest counts them.
    pub const ALL: [Self; 4] = [
        Self::Proposed,
        Self::Accepted,
        Self::Retiring,
        Self::Retired,
    ];

    /// The status as a release writes it.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Proposed => "proposed",
            Self::Accepted => "accepted",
            Self::Retiring => "retiring",
            Self::Retired => "retired",
        }
    }
}

/// The level of a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    /// Alters no contract attribute.
    Patch,
    /// Adds to or alters the contract without breaking a consumer.
    Minor,
    /// May break a consumer.
    Major,
}

impl Level {
    /// The level as a change list writes it.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Patch => "patch",
            Self::Minor => "minor",
            Self::Major => "major",
        }
    }
}

/// A kind of change, as the release format lists them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ChangeKind {
    /// A change that alters no contract attribute.
    Correction,
    /// A record is new in the selection.
    RecordAdded,
    /// A name changed, scope unchanged.
    Renamed,
    /// A definition or statement changed, scope unchanged.
    Redefined,
    /// Another contract attribute changed.
    AttributeChanged,
    /// A record has another parent; its permanent key is kept.
    Moved,
    /// A status changed, other than to retired.
    StatusChanged,
    /// A binding relationship was added.
    BindingAdded,
    /// A binding relationship was removed.
    BindingRemoved,
    /// A rule's strength changed.
    StrengthChanged,
    /// A record was retired and names more than one successor.
    Split,
    /// Two or more records were retired and name the same successor.
    Merged,
    /// A record was retired and names no successor, or was retired and
    /// replaced by one successor that no other retired record names.
    Retired,
    /// An attribute left a type's contract.
    ContractAttributeRemoved,
    /// An attribute left a type's contract and another entered it with the
    /// same value on every record of the type.
    ContractAttributeRenamed,
    /// An attribute entered a type's contract and takes the place of none.
    ContractAttributeAdded,
    /// An output entered the release.
    OutputAdded,
    /// An output left the release.
    OutputRemoved,
    /// An output's version rose by a major number, or by a minor number
    /// while its new version is below 1.0, or its mapping in the profile
    /// changed.
    OutputReshaped,
}

impl ChangeKind {
    /// The level a change of this kind has unless something raises it.
    pub const fn default_level(self) -> Level {
        match self {
            Self::Correction => Level::Patch,
            Self::RecordAdded
            | Self::Renamed
            | Self::Redefined
            | Self::AttributeChanged
            | Self::Moved
            | Self::StatusChanged
            | Self::BindingAdded
            | Self::BindingRemoved
            | Self::StrengthChanged
            | Self::ContractAttributeAdded
            | Self::OutputAdded => Level::Minor,
            Self::Split
            | Self::Merged
            | Self::Retired
            | Self::ContractAttributeRemoved
            | Self::ContractAttributeRenamed
            | Self::OutputRemoved
            | Self::OutputReshaped => Level::Major,
        }
    }

    /// True for a kind that says what happened to one attribute, and that a
    /// profile's `changes` may therefore give to an attribute.
    pub const fn describes_an_attribute(self) -> bool {
        matches!(
            self,
            Self::Correction
                | Self::Renamed
                | Self::Redefined
                | Self::AttributeChanged
                | Self::Moved
                | Self::StatusChanged
                | Self::StrengthChanged
        )
    }

    /// The kind as a change list writes it.
    pub fn as_str(self) -> String {
        serde_json::to_value(self)
            .ok()
            .and_then(|value| value.as_str().map(str::to_owned))
            .unwrap_or_default()
    }
}

/// Whether a reference in the source holds a notation or a permanent key.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RefersTo {
    /// The target's `entity_id`.
    #[default]
    Notation,
    /// The target's document `id`.
    Key,
}

/// The `ontology` section.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OntologyPin {
    /// The ontology whose entity types the profile selects.
    pub id: String,
    /// The versions accepted, as a version requirement.
    pub versions: String,
    /// The directory of ontology definitions, relative to the source root.
    #[serde(default = "default_corpus")]
    pub corpus: String,
}

fn default_corpus() -> String {
    "ontologies".to_owned()
}

/// The `release` section.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseRules {
    /// The prefix of the git tags that mark releases.
    #[serde(default = "default_tag_prefix")]
    pub tag_prefix: String,
}

fn default_tag_prefix() -> String {
    "v".to_owned()
}

impl Default for ReleaseRules {
    fn default() -> Self {
        Self {
            tag_prefix: default_tag_prefix(),
        }
    }
}

/// The `selection` section.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Selection {
    /// The entity types to release.
    pub types: Vec<String>,
    /// Folders to read, relative to the source root.
    #[serde(default = "default_roots")]
    pub roots: Vec<String>,
    /// If present, only documents in these namespaces are read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub namespaces: Option<Vec<String>>,
}

fn default_roots() -> Vec<String> {
    vec![".".to_owned()]
}

/// The status attribute of a type and its mapping.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusRule {
    /// The attribute in the entity block that holds the status.
    pub attribute: String,
    /// Each source value mapped to a release status.
    pub map: BTreeMap<String, Status>,
}

/// Where earlier notations are kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Earlier {
    /// A list attribute in the entity block.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attribute: Option<String>,
    /// A list field of the document's frontmatter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frontmatter: Option<String>,
}

/// The `notation` section of a type.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotationRule {
    /// Where earlier notations are kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub earlier: Option<Earlier>,
}

/// An attribute that refers to other records.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reference {
    /// The attribute that holds the reference or references.
    pub attribute: String,
    /// Whether it holds notations or permanent keys.
    #[serde(default)]
    pub refers_to: RefersTo,
}

/// The record shape of one selected entity type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TypeShape {
    /// The status attribute and its mapping.
    pub status: StatusRule,
    /// Where earlier notations are kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notation: Option<NotationRule>,
    /// Present when the type forms a hierarchy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<Reference>,
    /// The attribute on a retired record that lists its successors.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub successors: Option<Reference>,
    /// The attributes that form the public contract.
    pub contract: Vec<String>,
    /// Attributes left out of every output.
    #[serde(default)]
    pub omit: Vec<String>,
    /// The kind of change a difference in an attribute is.
    #[serde(default)]
    pub changes: BTreeMap<String, ChangeKind>,
}

impl TypeShape {
    /// The attribute that holds earlier notations, when it is in the entity
    /// block.
    pub fn earlier_attribute(&self) -> Option<&str> {
        self.notation
            .as_ref()?
            .earlier
            .as_ref()?
            .attribute
            .as_deref()
    }

    /// The frontmatter field that holds earlier notations, when there is one.
    pub fn earlier_frontmatter(&self) -> Option<&str> {
        self.notation
            .as_ref()?
            .earlier
            .as_ref()?
            .frontmatter
            .as_deref()
    }
}

/// Where the source holds a relationship.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RelationshipSource {
    /// A list attribute on the `from` record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attribute: Option<String>,
    /// Whether the attribute holds notations or permanent keys.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refers_to: Option<RefersTo>,
    /// True when the document's own relationships of this type are read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frontmatter: Option<bool>,
}

/// One relationship type carried into the release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelationshipRule {
    /// The relationship type, as the ontology names it.
    #[serde(rename = "type")]
    pub rel_type: String,
    /// The entity type it starts at.
    pub from: String,
    /// The entity type it ends at.
    pub to: String,
    /// Where the source holds it.
    pub source: RelationshipSource,
    /// True when the relationship binds a rule to what it governs.
    #[serde(default)]
    pub binding: bool,
}

/// The `changeRules` section.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangeRules {
    /// Levels raised above the defaults, by kind of change.
    #[serde(default)]
    pub levels: BTreeMap<ChangeKind, Level>,
}

/// A profile: what a vault releases and how each output is shaped.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    /// The version of the profile interface the file is written against.
    pub interface_version: String,
    /// The profile's name.
    pub name: String,
    /// The profile's own version.
    pub version: String,
    /// A sentence for people.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The ontology and the versions of it the profile accepts.
    pub ontology: OntologyPin,
    /// How releases are tagged.
    #[serde(default)]
    pub release: ReleaseRules,
    /// The entity types to release and where to read them.
    pub selection: Selection,
    /// The record shape for each selected type.
    pub types: BTreeMap<String, TypeShape>,
    /// The relationship types carried into the release.
    #[serde(default)]
    pub relationships: Vec<RelationshipRule>,
    /// The outputs to emit, each with its mapping.
    #[serde(default)]
    pub outputs: Map<String, Value>,
    /// Levels raised above the defaults.
    #[serde(default)]
    pub change_rules: ChangeRules,
}

impl Profile {
    /// Reads and validates a profile file.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::Io`] if the file cannot be read and
    /// [`CoreError::Input`] if it is not a valid profile.
    pub fn load(path: &Path) -> Result<Self, CoreError> {
        let text = std::fs::read_to_string(path).map_err(|error| CoreError::io(path, &error))?;
        let value: Value =
            serde_norway::from_str(&text).map_err(|error| CoreError::input(path, &error))?;
        crate::schema::validate("profile.schema.json", &value)
            .map_err(|error| CoreError::input(path, &error))?;
        serde_json::from_value(value).map_err(|error| CoreError::input(path, &error))
    }

    /// The level of a kind of change under this profile: the default, or the
    /// level the profile raises it to.
    pub fn level_of(&self, kind: ChangeKind) -> Level {
        self.change_rules
            .levels
            .get(&kind)
            .copied()
            .map_or_else(|| kind.default_level(), |l| l.max(kind.default_level()))
    }

    /// The contract attributes of a type. Empty for a type not selected.
    pub fn contract(&self, entity_type: &str) -> &[String] {
        self.types
            .get(entity_type)
            .map_or(&[], |shape| shape.contract.as_slice())
    }
}
