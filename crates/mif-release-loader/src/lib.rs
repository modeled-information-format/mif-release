//! The loader contract of `mif-release`.
//!
//! A loader carries one release to one kind of target through four verbs:
//! describe, plan, apply, and drift. This crate holds the contract as Rust:
//! the [`Loader`] trait, the four documents, the error every loader fails
//! with, the registry, a reference loader, and the conformance kit that
//! holds a loader to the seven rules of
//! `docs/reference/loader-contract.md`.
//!
//! To write a loader, follow `docs/how-to/write-a-loader.md`.

pub mod documents;
mod error;
pub mod kit;
pub mod reference;

use std::collections::BTreeMap;

use mif_release_core::release::Release;
use serde_json::Value;

pub use documents::{
    Action, Counts, Description, Difference, DifferenceKind, Drift, Item, Outcome, Plan, Variable,
};
pub use error::LoadError;

/// The version of the loader contract this crate implements.
#[must_use]
pub fn contract_version() -> String {
    mif_release_core::interfaces::version_of("loader-contract").unwrap_or_default()
}

/// The environment variables a loader may read. A loader takes credentials
/// from here and from nowhere else.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Env(BTreeMap<String, String>);

impl Env {
    /// An environment with no variables.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The process environment, cut down to the variables `description`
    /// lists. A loader is never handed a variable it did not declare.
    #[must_use]
    pub fn from_process(description: &Description) -> Self {
        let held = description
            .environment
            .iter()
            .filter_map(|variable| {
                Some((variable.name.clone(), std::env::var(&variable.name).ok()?))
            })
            .collect();
        Self(held)
    }

    /// This environment with one more variable.
    #[must_use]
    pub fn with(mut self, name: &str, value: &str) -> Self {
        self.0.insert(name.to_owned(), value.to_owned());
        self
    }

    /// The value of a variable, when it is set and not empty.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&str> {
        self.0
            .get(name)
            .map(String::as_str)
            .filter(|value| !value.is_empty())
    }

    /// The value of a variable the loader cannot run without.
    ///
    /// # Errors
    ///
    /// Returns [`LoadError::Configuration`] naming the variable, and never
    /// its value, when it is not set.
    pub fn require(&self, loader: &str, name: &str) -> Result<&str, LoadError> {
        self.get(name).ok_or_else(|| LoadError::Configuration {
            loader: loader.to_owned(),
            detail: format!("the environment variable {name} is not set"),
        })
    }
}

/// What a loader is run with: a verified release, its configuration, and the
/// environment variables it declared.
#[derive(Debug, Clone, Copy)]
pub struct Run<'a> {
    /// The release to carry. The command line verifies it first.
    pub release: &'a Release,
    /// The loader's configuration file, parsed.
    pub config: &'a Value,
    /// The environment variables the loader declared.
    pub env: &'a Env,
}

impl Run<'_> {
    /// Checks the configuration against the schema the loader's description
    /// gives. Call it first in `plan`, `apply`, and `drift`.
    ///
    /// # Errors
    ///
    /// Returns [`LoadError::Configuration`] that names the loader and says
    /// which field is wrong.
    pub fn check_config(&self, loader: &dyn Loader) -> Result<(), LoadError> {
        let description = loader.describe();
        let failed = |detail: String| LoadError::Configuration {
            loader: description.loader.name.clone(),
            detail,
        };
        let validator = jsonschema::validator_for(&description.configuration)
            .map_err(|error| failed(format!("its configuration schema is not usable: {error}")))?;
        validator
            .iter_errors(self.config)
            .next()
            .map_or(Ok(()), |error| {
                let field = error.instance_path().to_string();
                let place = if field.is_empty() {
                    String::new()
                } else {
                    format!(" at {field}")
                };
                Err(failed(format!(
                    "the configuration is not valid{place}: {error}"
                )))
            })
    }

    /// The files of one output of the release, each with its path relative
    /// to the output's directory.
    ///
    /// # Errors
    ///
    /// Returns [`LoadError::Release`] when the release does not hold the
    /// output.
    pub fn output(
        &self,
        loader: &str,
        output: &str,
    ) -> Result<BTreeMap<String, Vec<u8>>, LoadError> {
        let files: BTreeMap<String, Vec<u8>> = self
            .release
            .files_of(output)
            .map(|(path, bytes)| (path.to_owned(), bytes.to_vec()))
            .collect();
        if files.is_empty() {
            return Err(LoadError::Release {
                loader: loader.to_owned(),
                detail: format!(
                    "the release does not hold the {output} output; add it to the profile's outputs and build the release again"
                ),
            });
        }
        Ok(files)
    }
}

/// A loader: one way of carrying a release to one kind of target.
///
/// `plan` and `drift` never change the target. `apply` creates and updates,
/// retires what the release retires, and never deletes.
pub trait Loader {
    /// The description document: the loader's name, what it reads, the
    /// configuration it needs, and the environment variables it reads.
    fn describe(&self) -> Description;

    /// Compares the release with the target and lists what `apply` would do.
    ///
    /// # Errors
    ///
    /// Returns a [`LoadError`] when the configuration is not valid, the
    /// release lacks what the loader reads, or the target cannot be reached.
    fn plan(&self, run: &Run<'_>) -> Result<Plan, LoadError>;

    /// Makes its own plan and carries it out.
    ///
    /// # Errors
    ///
    /// As [`Loader::plan`]. A failure on one item is not an error: it is
    /// reported in the result document, whose `ok` is then false.
    fn apply(&self, run: &Run<'_>) -> Result<Outcome, LoadError>;

    /// Lists where the target differs from the release.
    ///
    /// # Errors
    ///
    /// As [`Loader::plan`].
    fn drift(&self, run: &Run<'_>) -> Result<Drift, LoadError>;
}

/// The loaders a build holds.
#[derive(Default)]
pub struct Loaders(Vec<Box<dyn Loader>>);

impl Loaders {
    /// A registry with no loaders.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// This registry with one more loader.
    #[must_use]
    pub fn with(mut self, loader: Box<dyn Loader>) -> Self {
        self.0.push(loader);
        self
    }

    /// The loader of a given name.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&dyn Loader> {
        self.iter()
            .find(|loader| loader.describe().loader.name == name)
    }

    /// Every loader, in the order it was registered.
    pub fn iter(&self) -> impl Iterator<Item = &dyn Loader> {
        self.0.iter().map(AsRef::as_ref)
    }

    /// The description document of every loader.
    #[must_use]
    pub fn descriptions(&self) -> Vec<Value> {
        self.iter()
            .map(|loader| loader.describe().to_value())
            .collect()
    }
}

/// Reads a loader's configuration file, in YAML or JSON.
///
/// # Errors
///
/// Returns [`LoadError::Configuration`] when the file cannot be read or is
/// not YAML.
pub fn read_config(loader: &str, path: &std::path::Path) -> Result<Value, LoadError> {
    let failed = |detail: String| LoadError::Configuration {
        loader: loader.to_owned(),
        detail: format!("{}: {detail}", path.display()),
    };
    let text = std::fs::read_to_string(path).map_err(|error| failed(error.to_string()))?;
    serde_norway::from_str(&text).map_err(|error| failed(error.to_string()))
}
