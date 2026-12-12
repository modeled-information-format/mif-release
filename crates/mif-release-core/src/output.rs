//! The output contract as code: what an output is to the build.
//!
//! The contract's reference page is `docs/reference/output-contract.md`. The
//! outputs themselves, their registry, and the conformance kit live in
//! `mif-release-emit`; this module holds only what the build and `verify`
//! need to call them.

use serde_json::Value;

use crate::model::Model;
use crate::release::Release;
use crate::{CoreError, Finding};

/// One file an output writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputFile {
    /// The path relative to the output's own directory, with forward slashes.
    pub path: String,
    /// The media type, as the output's descriptor declares it for the path.
    pub media_type: String,
    /// The bytes.
    pub bytes: Vec<u8>,
}

impl OutputFile {
    /// A JSON file, written as every release file is.
    pub fn json(path: impl Into<String>, media_type: &str, value: &Value) -> Self {
        Self {
            path: path.into(),
            media_type: media_type.to_owned(),
            bytes: crate::text::json_bytes(value),
        }
    }

    /// A text file.
    pub fn text(path: impl Into<String>, media_type: &str, text: String) -> Self {
        Self {
            path: path.into(),
            media_type: media_type.to_owned(),
            bytes: text.into_bytes(),
        }
    }
}

/// One form of a release: one directory, written by one module.
pub trait Output: Send + Sync {
    /// What the output declares about itself, as
    /// `output-descriptor.schema.json` defines it.
    fn descriptor(&self) -> Value;

    /// The permanent keys of the records the output must carry under this
    /// mapping. The default is every record.
    fn selects(&self, model: &Model, _mapping: &Value) -> Vec<String> {
        model
            .records
            .iter()
            .map(|record| record.key.clone())
            .collect()
    }

    /// Shapes the release model into the output's files. The build writes
    /// them under the output's own directory; an output writes nothing
    /// itself.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::Output`], naming the record and the attribute at
    /// fault, when the model cannot be written in this form.
    fn emit(&self, model: &Model, mapping: &Value) -> Result<Vec<OutputFile>, CoreError>;

    /// Checks what the output wrote, reading only the release.
    fn verify(&self, release: &Release) -> Vec<Finding>;
}

/// The name an output's descriptor declares.
pub fn name_of(output: &dyn Output) -> String {
    output
        .descriptor()
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// The version an output's descriptor declares.
pub fn version_of(output: &dyn Output) -> String {
    output
        .descriptor()
        .get("version")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// Validates a profile's section for an output against the mapping schema
/// the output declares.
///
/// # Errors
///
/// Returns [`CoreError::Output`] naming the field at fault.
pub fn check_mapping(output: &dyn Output, mapping: &Value) -> Result<(), CoreError> {
    let descriptor = output.descriptor();
    let name = name_of(output);
    let failed = |attribute: Option<String>, detail: String| CoreError::Output {
        output: name.clone(),
        key: None,
        attribute,
        detail,
    };
    let schema = descriptor
        .pointer("/mapping/schema")
        .cloned()
        .unwrap_or(Value::Null);
    let validator = jsonschema::validator_for(&schema)
        .map_err(|error| failed(None, format!("its mapping schema is not usable: {error}")))?;
    validator
        .iter_errors(mapping)
        .next()
        .map_or(Ok(()), |error| {
            let field = error.instance_path().to_string();
            Err(failed(
                Some(field).filter(|field| !field.is_empty()),
                format!("the mapping is not valid: {error}"),
            ))
        })
}

/// The outputs a build holds.
#[derive(Default)]
pub struct Outputs {
    outputs: Vec<Box<dyn Output>>,
}

impl Outputs {
    /// No outputs.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds an output.
    #[must_use]
    pub fn with(mut self, output: Box<dyn Output>) -> Self {
        self.outputs.push(output);
        self
    }

    /// The output with this name.
    pub fn get(&self, name: &str) -> Option<&dyn Output> {
        self.outputs
            .iter()
            .map(AsRef::as_ref)
            .find(|output| name_of(*output) == name)
    }

    /// Every output, in the order registered.
    pub fn iter(&self) -> impl Iterator<Item = &dyn Output> {
        self.outputs.iter().map(AsRef::as_ref)
    }

    /// Every output's descriptor.
    pub fn descriptors(&self) -> Vec<Value> {
        self.iter().map(Output::descriptor).collect()
    }
}

impl std::fmt::Debug for Outputs {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_list()
            .entries(self.iter().map(name_of))
            .finish()
    }
}
