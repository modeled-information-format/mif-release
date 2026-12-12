//! The error every loader fails with.

use mif_problem::{ProblemDetails, ToProblem};
use mif_release_core::{CoreError, PROBLEM_TYPE_BASE_URI};

/// Why a loader could not do what it was asked. Each becomes a problem
/// details document; none ever carries a credential.
#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    /// The configuration file or the environment is not usable. Exit code 4.
    #[error("loader {loader}: {detail}")]
    Configuration {
        /// The loader's name.
        loader: String,
        /// What is wrong. It names the field or the variable, never a value
        /// of a secret.
        detail: String,
    },
    /// The release does not hold what the loader reads. Exit code 4.
    #[error("loader {loader}: {detail}")]
    Release {
        /// The loader's name.
        loader: String,
        /// What is missing or unreadable.
        detail: String,
    },
    /// The target could not be reached, or refused a request. Exit code 5.
    #[error("loader {loader}: {detail}")]
    Target {
        /// The loader's name.
        loader: String,
        /// What happened, without any credential.
        detail: String,
    },
    /// A failure from the release core.
    #[error(transparent)]
    Core(#[from] CoreError),
}

impl LoadError {
    /// A [`LoadError::Target`] for `loader`.
    pub fn target(loader: &str, detail: impl Into<String>) -> Self {
        Self::Target {
            loader: loader.to_owned(),
            detail: detail.into(),
        }
    }

    /// A [`LoadError::Configuration`] for `loader`.
    pub fn configuration(loader: &str, detail: impl Into<String>) -> Self {
        Self::Configuration {
            loader: loader.to_owned(),
            detail: detail.into(),
        }
    }

    /// A [`LoadError::Release`] for `loader`.
    pub fn release(loader: &str, detail: impl Into<String>) -> Self {
        Self::Release {
            loader: loader.to_owned(),
            detail: detail.into(),
        }
    }
}

impl ToProblem for LoadError {
    fn to_problem(&self) -> ProblemDetails {
        let (slug, status, exit_code) = match self {
            Self::Configuration { .. } => ("loader-configuration-invalid", 422, 4),
            Self::Release { .. } => ("release-lacks-output", 422, 4),
            Self::Target { .. } => ("target-unreachable", 502, 5),
            Self::Core(error) => return error.to_problem(),
        };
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
