//! The interface schemas, embedded, and validation against them.
//!
//! Nothing is fetched at validation time: every schema is compiled in, and
//! references between them resolve through a registry keyed by each schema's
//! own `$id`.

use jsonschema::error::ValidationErrorKind;
use jsonschema::{Registry, ValidationError, Validator};
use serde_json::Value;

use crate::CoreError;

/// Every embedded schema: its file name and its text.
pub const SCHEMAS: &[(&str, &str)] = &[
    (
        "source-record.schema.json",
        include_str!("../schemas/source-record.schema.json"),
    ),
    (
        "profile.schema.json",
        include_str!("../schemas/profile.schema.json"),
    ),
    (
        "manifest.schema.json",
        include_str!("../schemas/manifest.schema.json"),
    ),
    (
        "changes.schema.json",
        include_str!("../schemas/changes.schema.json"),
    ),
    (
        "index.schema.json",
        include_str!("../schemas/index.schema.json"),
    ),
    (
        "output-descriptor.schema.json",
        include_str!("../schemas/output-descriptor.schema.json"),
    ),
    (
        "loader-documents.schema.json",
        include_str!("../schemas/loader-documents.schema.json"),
    ),
    (
        "consumers.schema.json",
        include_str!("../schemas/consumers.schema.json"),
    ),
    (
        "cli-output.schema.json",
        include_str!("../schemas/cli-output.schema.json"),
    ),
    (
        "cli-commands.schema.json",
        include_str!("../schemas/cli-commands.schema.json"),
    ),
];

/// The command definitions, as data. See `cli-commands.schema.json`.
pub const CLI_COMMANDS: &str = include_str!("../schemas/cli-commands.json");

fn unusable(name: &str, detail: &impl ToString) -> CoreError {
    CoreError::EmbeddedSchema {
        name: name.to_owned(),
        detail: detail.to_string(),
    }
}

/// Returns the named schema, parsed.
///
/// # Errors
///
/// Returns [`CoreError::UnknownSchema`] if no schema has that file name.
pub fn schema(name: &str) -> Result<Value, CoreError> {
    let (_, text) = SCHEMAS
        .iter()
        .find(|(file, _)| *file == name)
        .ok_or_else(|| CoreError::UnknownSchema(name.to_owned()))?;
    serde_json::from_str(text).map_err(|error| unusable(name, &error))
}

fn registry() -> Result<Registry<'static>, CoreError> {
    let mut registry = Registry::new();
    for (name, text) in SCHEMAS {
        let value: Value = serde_json::from_str(text).map_err(|error| unusable(name, &error))?;
        let id = value
            .get("$id")
            .and_then(Value::as_str)
            .ok_or_else(|| unusable(name, &"no $id"))?
            .to_owned();
        registry = registry
            .add(id, value)
            .map_err(|error| unusable(name, &error))?;
    }
    registry
        .prepare()
        .map_err(|error| unusable("registry", &error))
}

/// Compiles the named schema, with every other embedded schema available to
/// its references. A `format` a schema states, such as `date-time`, is
/// checked: the draft leaves that to the caller.
///
/// # Errors
///
/// Returns [`CoreError::UnknownSchema`] for an unknown name, or
/// [`CoreError::EmbeddedSchema`] if the schema does not compile.
pub fn validator(name: &str) -> Result<Validator, CoreError> {
    let schema = schema(name)?;
    let registry = registry()?;
    jsonschema::options()
        .with_registry(&registry)
        .should_validate_formats(true)
        .build(&schema)
        .map_err(|error| unusable(name, &error))
}

/// Validates `instance` against the named schema.
///
/// # Errors
///
/// Returns [`CoreError::Invalid`] with one message for each violation.
pub fn validate(name: &str, instance: &Value) -> Result<(), CoreError> {
    validate_except(name, instance, |_| false)
}

/// Validates a release file of a later minor version of the release format
/// than this build writes. Such a file may hold fields and kinds of change
/// this build does not know, and a reader ignores them.
///
/// # Errors
///
/// Returns [`CoreError::Invalid`] with one message for each other violation.
pub fn validate_later(name: &str, instance: &Value) -> Result<(), CoreError> {
    validate_except(name, instance, |error| match error.kind() {
        ValidationErrorKind::AdditionalProperties { .. } => true,
        ValidationErrorKind::Enum { .. } => {
            let place = error.instance_path().to_string();
            place.starts_with("/changes/") && place.ends_with("/kind")
        },
        _ => false,
    })
}

fn validate_except(
    name: &str,
    instance: &Value,
    ignored: impl Fn(&ValidationError<'_>) -> bool,
) -> Result<(), CoreError> {
    let violations: Vec<String> = validator(name)?
        .iter_errors(instance)
        .filter(|error| !ignored(error))
        .map(|error| format!("{} at {}", error, error.instance_path()))
        .collect();
    if violations.is_empty() {
        Ok(())
    } else {
        Err(CoreError::Invalid {
            schema: name.to_owned(),
            violations,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_schema_is_an_error() {
        assert!(matches!(
            schema("nope.json"),
            Err(CoreError::UnknownSchema(_))
        ));
    }

    #[test]
    fn a_violation_is_reported_with_its_place() {
        let error = validate("consumers.schema.json", &serde_json::json!({})).unwrap_err();
        assert!(error.to_string().contains("consumers.schema.json"));
    }
}
