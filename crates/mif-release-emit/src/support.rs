//! What every output module shares.

use mif_release_core::CoreError;
use mif_release_core::model::Model;
use serde_json::Value;

/// The version of the output contract these modules implement.
pub fn contract_version() -> String {
    mif_release_core::interfaces::version_of("output-contract").unwrap_or_default()
}

/// An error that names the output, and the record and attribute at fault
/// where there is one.
pub fn fail(output: &str, key: Option<&str>, attribute: Option<&str>, detail: String) -> CoreError {
    CoreError::Output {
        output: output.to_owned(),
        key: key.map(str::to_owned),
        attribute: attribute.map(str::to_owned),
        detail,
    }
}

/// A string field of a mapping.
pub fn text<'a>(mapping: &'a Value, field: &str) -> Option<&'a str> {
    mapping.get(field).and_then(Value::as_str)
}

/// A list-of-strings field of a mapping.
pub fn list(mapping: &Value, field: &str) -> Option<Vec<String>> {
    Some(
        mapping
            .get(field)?
            .as_array()?
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect(),
    )
}

/// The value of one field of a record, or an error that names the output,
/// the record, and the field: an output carries nothing outside the contract.
pub fn field(
    output: &str,
    model: &Model,
    record: &mif_release_core::model::Record,
    name: &str,
) -> Result<Value, CoreError> {
    model.field(record, name).ok_or_else(|| {
        fail(
            output,
            Some(&record.key),
            Some(name),
            format!(
                "{name} is not a field of {}: it is not in the type's contract",
                record.entity_type
            ),
        )
    })
}

/// Escapes text for XML content and attribute values.
pub fn xml(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            other => escaped.push(other),
        }
    }
    escaped
}
