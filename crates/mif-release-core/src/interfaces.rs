//! The seven interfaces, each with a version of its own.
//!
//! The index is `schemas/interfaces.json`. An interface version changes only
//! when the interface does; it is separate from the tool's version and from
//! any release's version.

use serde::{Deserialize, Serialize};

use crate::CoreError;

const INDEX: &str = include_str!("../schemas/interfaces.json");

/// One of the seven interfaces.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Interface {
    /// The interface's name, for example `release-format`.
    pub name: String,
    /// The interface's own version.
    pub version: String,
    /// The title its reference page carries.
    pub title: String,
    /// The schema files that define it.
    pub schemas: Vec<String>,
    /// The path of its reference page in the repository.
    pub page: String,
}

#[derive(Deserialize)]
struct Index {
    interfaces: Vec<Interface>,
}

/// Returns the seven interfaces in their documented order.
///
/// # Errors
///
/// Returns [`CoreError::EmbeddedSchema`] if the embedded index does not parse.
pub fn interfaces() -> Result<Vec<Interface>, CoreError> {
    serde_json::from_str::<Index>(INDEX)
        .map(|index| index.interfaces)
        .map_err(|error| CoreError::EmbeddedSchema {
            name: "interfaces.json".to_owned(),
            detail: error.to_string(),
        })
}

/// Returns the version of the named interface.
///
/// # Errors
///
/// Returns [`CoreError::UnknownSchema`] if no interface has that name.
pub fn version_of(name: &str) -> Result<String, CoreError> {
    interfaces()?
        .into_iter()
        .find(|interface| interface.name == name)
        .map(|interface| interface.version)
        .ok_or_else(|| CoreError::UnknownSchema(name.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_are_seven() {
        assert_eq!(interfaces().unwrap().len(), 7);
        assert_eq!(version_of("profile").unwrap(), "0.1.0");
        assert!(version_of("nothing").is_err());
    }
}
