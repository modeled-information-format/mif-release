//! Errors and findings.
//!
//! An error stops a command and becomes one problem details document on
//! standard error. A finding is one thing a check found; a command that
//! checks collects them all and reports them together.

use mif_problem::{ProblemDetails, ToProblem};
use serde::Serialize;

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
    /// A file or directory could not be read or written.
    #[error("{path}: {detail}")]
    Io {
        /// The path, as given.
        path: String,
        /// The operating system's message.
        detail: String,
    },
    /// A profile, registry, ontology, or other input file is invalid.
    #[error("{path}: {detail}")]
    Input {
        /// The file at fault.
        path: String,
        /// What is wrong with it.
        detail: String,
    },
    /// An output's mapping, or a record an output was given, cannot be
    /// written in that output's form.
    #[error("output {output}{}: {detail}", place(key.as_deref(), attribute.as_deref()))]
    Output {
        /// The output's name.
        output: String,
        /// The permanent key of the record at fault, where there is one.
        key: Option<String>,
        /// The attribute or mapping field at fault, where there is one.
        attribute: Option<String>,
        /// What is wrong.
        detail: String,
    },
    /// A check found something, so the command that depends on it stopped.
    #[error("{count} finding(s) from {command}; the first: {first}")]
    Findings {
        /// The check that found them.
        command: &'static str,
        /// How many.
        count: usize,
        /// The detail of the first.
        first: String,
    },
    /// The tool refuses the request.
    #[error("refused: {detail}")]
    Refused {
        /// The reason, as a short name such as `version-too-low`.
        reason: &'static str,
        /// What was refused and why.
        detail: String,
    },
    /// The source's history could not be read.
    #[error("git: {detail}")]
    Git {
        /// What failed.
        detail: String,
    },
}

impl CoreError {
    /// An [`CoreError::Io`] for `path`.
    pub fn io(path: &std::path::Path, error: &std::io::Error) -> Self {
        Self::Io {
            path: path.display().to_string(),
            detail: error.to_string(),
        }
    }

    /// An [`CoreError::Input`] for `path`.
    pub fn input(path: &std::path::Path, detail: &impl ToString) -> Self {
        Self::Input {
            path: path.display().to_string(),
            detail: detail.to_string(),
        }
    }

    const fn slug(&self) -> &'static str {
        match self {
            Self::NotImplemented { .. } => "not-implemented",
            Self::EmbeddedSchema { .. } => "embedded-schema-unusable",
            Self::UnknownSchema(_) => "unknown-schema",
            Self::Invalid { .. } => "schema-violation",
            Self::Io { .. } => "unreadable",
            Self::Input { .. } => "invalid-input",
            Self::Output { .. } => "output-failed",
            Self::Findings { .. } => "findings",
            Self::Refused { reason, .. } => reason,
            Self::Git { .. } => "history-unreadable",
        }
    }

    const fn status_and_exit(&self) -> (u16, u8) {
        match self {
            Self::NotImplemented { .. } => (501, 70),
            Self::EmbeddedSchema { .. } | Self::UnknownSchema(_) => (500, 70),
            Self::Invalid { .. } | Self::Input { .. } | Self::Output { .. } => (422, 4),
            Self::Io { .. } | Self::Git { .. } => (404, 4),
            Self::Findings { .. } => (422, 1),
            Self::Refused { .. } => (409, 3),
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

/// Where in an output a failure lies, for the problem's detail: the record
/// and the attribute, each where there is one.
fn place(key: Option<&str>, attribute: Option<&str>) -> String {
    let mut place = String::new();
    if let Some(key) = key {
        place.push_str(", record ");
        place.push_str(key);
    }
    if let Some(attribute) = attribute {
        place.push_str(", attribute ");
        place.push_str(attribute);
    }
    place
}

/// One thing a check found: a problem details document that names the file,
/// the record, and the attribute at fault where there is one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    /// The problem type URI.
    #[serde(rename = "type")]
    pub problem_type: String,
    /// A short title, the same for every finding of the type.
    pub title: String,
    /// The status the problem would carry over HTTP.
    pub status: u16,
    /// What was found, in a sentence.
    pub detail: String,
    /// A URN for this occurrence.
    pub instance: String,
    /// The file at fault.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// The permanent key of the record at fault.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// The attribute at fault.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attribute: Option<String>,
}

impl Finding {
    /// A finding of the kind `slug`, such as `unmapped-status`.
    pub fn new(slug: &str, detail: impl Into<String>) -> Self {
        Self {
            problem_type: format!("{PROBLEM_TYPE_BASE_URI}/{slug}/v1"),
            title: slug.replace('-', " "),
            status: 422,
            detail: detail.into(),
            instance: format!("urn:{}:{slug}", env!("CARGO_PKG_NAME")),
            path: None,
            key: None,
            attribute: None,
        }
    }

    /// Names the file at fault.
    #[must_use]
    pub fn at(mut self, path: impl Into<String>) -> Self {
        self.path = Some(path.into());
        self
    }

    /// Names the record at fault by its permanent key.
    #[must_use]
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Names the attribute at fault.
    #[must_use]
    pub fn attribute(mut self, attribute: impl Into<String>) -> Self {
        self.attribute = Some(attribute.into());
        self
    }

    /// The kind of finding: the last-but-one segment of its type URI.
    pub fn slug(&self) -> &str {
        self.problem_type
            .trim_end_matches("/v1")
            .rsplit('/')
            .next()
            .unwrap_or_default()
    }
}

impl From<&CoreError> for Finding {
    fn from(error: &CoreError) -> Self {
        let mut finding = Self::new(error.slug(), error.to_string());
        if let CoreError::Output { key, attribute, .. } = error {
            finding.key.clone_from(key);
            finding.attribute.clone_from(attribute);
        }
        finding
    }
}
