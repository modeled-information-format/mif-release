//! The core of `mif-release`: the seven interfaces as data, and the functions
//! behind `check`, `diff`, `build`, and `verify`.
//!
//! The outputs themselves live in `mif-release-emit` and the loaders in
//! `mif-release-loader`. Every function here that needs the outputs takes
//! them as an [`Outputs`] value, so this crate names none of them.

pub mod changes;
pub mod consumers;
mod error;
pub mod git;
pub mod index;
pub mod interfaces;
pub mod model;
pub mod ontology;
pub mod output;
pub mod profile;
pub mod release;
pub mod schema;
pub mod source;
pub mod text;

use std::path::Path;

use serde_json::Value;

pub use error::{CoreError, Finding, PROBLEM_TYPE_BASE_URI};
pub use output::Outputs;
pub use release::{BuildRequest, Previous, build, verify};
pub use source::Source;

/// Validates the profile, the consumer registry, and every selected record of
/// a vault against the source contract. Returns the document the `check`
/// command prints, without its `command` field.
///
/// # Errors
///
/// Returns an error if the profile, the registry, the ontology corpus, or a
/// selected folder cannot be read. What the checks find is in the document.
pub fn check(source: &Source, outputs: &Outputs) -> Result<Value, CoreError> {
    let checked = source::read(source, outputs)?;
    let mut report = checked.report();
    if !checked.findings.is_empty() {
        return Ok(report);
    }
    // A vault with no findings is tried against every output the profile
    // selects, so that `check` fails wherever `build` would.
    let identity = model::Identity {
        version: "0.0.0".to_owned(),
        previous_version: None,
        date: "1970-01-01T00:00:00Z".to_owned(),
        source_commit: "0".repeat(40),
        source_repository: None,
    };
    let model = checked.into_model(identity)?;
    // An output may read another output's mapping, as the schema output
    // reads the tables mapping. A fault in that mapping belongs to the
    // output that owns it. Where the owner reports the fault itself, the
    // reader's copy is left out.
    let failed: Vec<(&String, CoreError)> = model
        .profile
        .outputs
        .iter()
        // An output the build does not register is a finding of the read.
        .filter_map(|(name, mapping)| Some((name, outputs.get(name)?.emit(&model, mapping).err()?)))
        .collect();
    let owner_reports = |owner: &String| failed.iter().any(|(name, _)| *name == owner);
    let findings: Vec<error::Finding> = failed
        .iter()
        .filter(|(name, error)| {
            !matches!(error, CoreError::Output { output, .. } if output != *name && owner_reports(output))
        })
        .map(|(_, error)| error::Finding::from(error))
        .collect();
    if !findings.is_empty() {
        report["ok"] = Value::Bool(false);
        report["findings"] = serde_json::to_value(findings).unwrap_or(Value::Null);
    }
    Ok(report)
}

/// Reads and validates a profile file into the profile model, and returns the
/// model written back out.
///
/// # Errors
///
/// Returns an error if the file cannot be read or is not a valid profile.
pub fn load_profile(path: &Path) -> Result<Value, CoreError> {
    let profile = profile::Profile::load(path)?;
    serde_json::to_value(profile).map_err(|error| CoreError::input(path, &error))
}

/// Classifies the changes between the previous release and a vault, naming
/// the registered consumers each one affects. Returns a change list with a
/// null version.
///
/// # Errors
///
/// Returns an error if the vault or the previous release cannot be read, and
/// [`CoreError::Findings`] if the vault does not pass `check`.
pub fn diff(source: &Source, previous: &Previous, outputs: &Outputs) -> Result<Value, CoreError> {
    let (_, _, list) = release::compare(source, previous, outputs, None)?;
    serde_json::to_value(list).map_err(|error| CoreError::input(&source.root, &error))
}

/// The release model of a vault, for a caller that runs an output directly:
/// the conformance kit and tests.
///
/// # Errors
///
/// Returns an error if the vault cannot be read, and
/// [`CoreError::Findings`] if it does not pass `check`.
pub fn model(
    source: &Source,
    identity: model::Identity,
    outputs: &Outputs,
) -> Result<model::Model, CoreError> {
    source::read(source, outputs)?.into_model(identity)
}

#[cfg(test)]
mod tests {
    use mif_problem::ToProblem;

    use super::*;

    #[test]
    fn problems_carry_this_tools_own_type_uri() {
        let error = CoreError::Refused {
            reason: "version-too-low",
            detail: "0.1.0 does not follow 0.2.0".to_owned(),
        };
        let problem = error.to_problem();
        assert_eq!(
            problem.problem_type,
            format!("{PROBLEM_TYPE_BASE_URI}/version-too-low/v1")
        );
        assert_eq!(problem.exit_code, Some(3));
    }
}
