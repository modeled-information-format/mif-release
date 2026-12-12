//! The core of `mif-release`: the seven interfaces as data, and the functions
//! behind `check`, `diff`, `build`, and `verify`.
//!
//! At this stage of the build only the interfaces exist. The schemas are
//! embedded and can be used to validate documents; the functions that select
//! records, build a release, verify one, and classify changes return
//! [`CoreError::NotImplemented`] until the stage that writes them.

pub mod interfaces;
pub mod schema;

use std::path::Path;

use mif_problem::{ProblemDetails, ToProblem};
use serde_json::Value;

/// Base of every problem type URI this tool reports.
///
/// `mif-problem`'s own `ProblemMeta::type_uri` points at the `mif-rs` error
/// pages, so this tool builds its problem details with its own base
/// (docs/decisions/0003).
pub const PROBLEM_TYPE_BASE_URI: &str =
    "https://modeled-information-format.github.io/mif-release/reference/problems";

/// Errors of the core crate.
#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    /// A function whose interface exists and whose code does not yet.
    #[error("interface {interface}: {what} is not implemented yet")]
    NotImplemented {
        /// The interface the function belongs to.
        interface: &'static str,
        /// What was asked for.
        what: &'static str,
    },
    /// An embedded schema or index failed to parse or compile. A fault in
    /// this crate, never in a caller's input.
    #[error("embedded schema {name} is unusable: {detail}")]
    EmbeddedSchema {
        /// The schema file name.
        name: String,
        /// The parser's or compiler's message.
        detail: String,
    },
    /// No embedded schema has this name.
    #[error("no schema named {0}")]
    UnknownSchema(String),
    /// A document does not conform to a schema.
    #[error("{} violation(s) of {schema}: {}", .violations.len(), .violations.join("; "))]
    Invalid {
        /// The schema file name.
        schema: String,
        /// One message for each violation.
        violations: Vec<String>,
    },
}

impl CoreError {
    const fn slug(&self) -> &'static str {
        match self {
            Self::NotImplemented { .. } => "not-implemented",
            Self::EmbeddedSchema { .. } => "embedded-schema-unusable",
            Self::UnknownSchema(_) => "unknown-schema",
            Self::Invalid { .. } => "schema-violation",
        }
    }

    const fn status_and_exit(&self) -> (u16, u8) {
        match self {
            Self::NotImplemented { .. } => (501, 70),
            Self::EmbeddedSchema { .. } | Self::UnknownSchema(_) => (500, 70),
            Self::Invalid { .. } => (422, 4),
        }
    }
}

impl ToProblem for CoreError {
    fn to_problem(&self) -> ProblemDetails {
        let slug = self.slug();
        let (status, exit_code) = self.status_and_exit();
        ProblemDetails::new(
            format!("{PROBLEM_TYPE_BASE_URI}/{slug}/v1"),
            slug.replace('-', " "),
            status,
            self.to_string(),
            format!("urn:{}:{slug}", env!("CARGO_PKG_NAME")),
        )
        .with_exit_code(exit_code)
    }
}

/// Validates the profile, the consumer registry, and every selected record of
/// the vault at `source` against the source contract.
///
/// # Errors
///
/// Returns [`CoreError::NotImplemented`] until the selection stage is built.
pub const fn check(_source: &Path) -> Result<Value, CoreError> {
    Err(CoreError::NotImplemented {
        interface: "source-contract",
        what: "check",
    })
}

/// Reads and validates a profile file into the profile model.
///
/// # Errors
///
/// Returns [`CoreError::NotImplemented`] until the selection stage is built.
pub const fn load_profile(_path: &Path) -> Result<Value, CoreError> {
    Err(CoreError::NotImplemented {
        interface: "profile",
        what: "the profile model",
    })
}

/// Builds a release directory at `out` from the vault at `source`.
///
/// # Errors
///
/// Returns [`CoreError::NotImplemented`] until the release core is built.
pub const fn build(_source: &Path, _version: &str, _out: &Path) -> Result<Value, CoreError> {
    Err(CoreError::NotImplemented {
        interface: "release-format",
        what: "build",
    })
}

/// Classifies the changes between a previous release and the vault at
/// `source`, naming the registered consumers each one affects.
///
/// # Errors
///
/// Returns [`CoreError::NotImplemented`] until change classification is built.
pub const fn diff(_source: &Path, _previous: Option<&Path>) -> Result<Value, CoreError> {
    Err(CoreError::NotImplemented {
        interface: "consumer-registry",
        what: "diff",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn problems_carry_this_tools_own_type_uri() {
        let problem = check(Path::new(".")).unwrap_err().to_problem();
        assert_eq!(
            problem.problem_type,
            format!("{PROBLEM_TYPE_BASE_URI}/not-implemented/v1")
        );
        assert_eq!(problem.exit_code, Some(70));
    }
}
