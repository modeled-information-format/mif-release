//! The consumer registry: `consumers.yaml` as typed data.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::CoreError;
use crate::profile::Status;

/// What a consumer depends on.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DependsOn {
    /// Contract attributes, by entity type.
    #[serde(default)]
    pub attributes: BTreeMap<String, Vec<String>>,
    /// Relationship types whose bindings a check of the consumer rests on.
    #[serde(default)]
    pub relationships: Vec<String>,
    /// Attributes whose particular values a check rests on, by entity type.
    #[serde(default)]
    pub values: BTreeMap<String, Vec<String>>,
}

/// One system that loads releases.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Consumer {
    /// Unique within the file.
    pub name: String,
    /// A sentence for people.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The role that owns the consumer.
    pub owner: String,
    /// The loader that carries releases to it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loader: Option<String>,
    /// The outputs it reads.
    pub reads: Vec<String>,
    /// The release statuses it takes.
    #[serde(default = "default_statuses")]
    pub statuses: Vec<Status>,
    /// What it depends on.
    pub depends_on: DependsOn,
}

fn default_statuses() -> Vec<Status> {
    vec![Status::Accepted, Status::Retiring]
}

impl Consumer {
    /// True when the consumer takes records of this status.
    pub fn takes(&self, status: Status) -> bool {
        self.statuses.contains(&status)
    }

    /// True when the consumer's `attributes` list this attribute of the type.
    pub fn depends_on_attribute(&self, entity_type: &str, attribute: &str) -> bool {
        lists(&self.depends_on.attributes, entity_type, attribute)
    }

    /// True when the consumer's `values` list this attribute of the type.
    pub fn depends_on_value(&self, entity_type: &str, attribute: &str) -> bool {
        lists(&self.depends_on.values, entity_type, attribute)
    }

    /// True when `attributes` list any of these attributes of the type.
    pub(crate) fn depends_on_any_attribute(&self, entity_type: &str, any: &[&str]) -> bool {
        any.iter()
            .any(|attribute| self.depends_on_attribute(entity_type, attribute))
    }

    /// True when `values` list any of these attributes of the type.
    pub(crate) fn depends_on_any_value(&self, entity_type: &str, any: &[&str]) -> bool {
        any.iter()
            .any(|attribute| self.depends_on_value(entity_type, attribute))
    }
}

fn lists(map: &BTreeMap<String, Vec<String>>, entity_type: &str, attribute: &str) -> bool {
    map.get(entity_type)
        .is_some_and(|attributes| attributes.iter().any(|a| a == attribute))
}

/// The consumer registry.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Consumers {
    /// The version of the registry interface the file is written against.
    #[serde(default)]
    pub interface_version: String,
    /// The consumers.
    #[serde(default)]
    pub consumers: Vec<Consumer>,
}

impl Consumers {
    /// Reads and validates a registry file. A missing file is an empty
    /// registry.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::Io`] if the file exists and cannot be read, and
    /// [`CoreError::Input`] if it is not a valid registry.
    pub fn load(path: &Path) -> Result<Self, CoreError> {
        // Only a file that is not there is an empty registry. A link that
        // leads nowhere, or a folder that cannot be searched, is an error:
        // taken as empty, it would hide every consumer.
        if let Err(error) = path.symlink_metadata() {
            return if error.kind() == std::io::ErrorKind::NotFound {
                Ok(Self::default())
            } else {
                Err(CoreError::io(path, &error))
            };
        }
        let text = std::fs::read_to_string(path).map_err(|error| CoreError::io(path, &error))?;
        let value: Value =
            serde_norway::from_str(&text).map_err(|error| CoreError::input(path, &error))?;
        crate::schema::validate("consumers.schema.json", &value)
            .map_err(|error| CoreError::input(path, &error))?;
        serde_json::from_value(value).map_err(|error| CoreError::input(path, &error))
    }
}
