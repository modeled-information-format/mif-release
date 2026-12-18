//! What the loader needs of the machine it runs on.

use std::path::{Path, PathBuf};

use mif_ontology::CalibrationConfig;
use mif_release_loader::LoadError;
use mif_retrieval_models::{Embedder, Models};
use mif_retrieval_store::{Index, SCHEMA_VERSION};

use crate::NAME;

/// What the loader needs of the machine it runs on. It has no operation that
/// removes anything.
pub trait Transport: Send + Sync {
    /// Opens the index at `path`, or `None` when there is none yet. It changes
    /// nothing.
    ///
    /// # Errors
    ///
    /// Fails when the index is there and cannot be used, or when there is no
    /// way to make one at `path`.
    fn open(&self, path: &Path) -> Result<Option<Index>, LoadError>;

    /// Makes an empty index at `path`.
    ///
    /// # Errors
    ///
    /// Fails when that cannot be done.
    fn create(&self, path: &Path) -> Result<Index, LoadError>;

    /// Loads the embedding model that the file `models` selects, or the
    /// built-in one, and how sure entity linking must be with it.
    ///
    /// # Errors
    ///
    /// Fails when the file or the model cannot be used.
    fn embedder(
        &self,
        models: Option<&Path>,
    ) -> Result<(Box<dyn Embedder>, CalibrationConfig), LoadError>;
}

/// An index in a file of this machine, and search models that run on it.
#[derive(Debug, Clone, Copy, Default)]
pub struct LocalFile;

fn target(detail: impl Into<String>) -> LoadError {
    LoadError::target(NAME, detail)
}

fn configuration(detail: impl Into<String>) -> LoadError {
    LoadError::configuration(NAME, detail)
}

impl Transport for LocalFile {
    fn open(&self, path: &Path) -> Result<Option<Index>, LoadError> {
        if !path.exists() {
            let above = path.ancestors().skip(1).find(|folder| folder.exists());
            let blocked = above.filter(|above| !above.is_dir());
            return blocked.map_or(Ok(None), |file| {
                Err(target(format!(
                    "no index can be made at {}: {} is not a folder",
                    path.display(),
                    file.display()
                )))
            });
        }
        // Opening it for writing would bring an older one up to date.
        let index = Index::open_read_only(path).map_err(|error| target(error.to_string()))?;
        if index.schema_version() != SCHEMA_VERSION {
            return Err(target(format!(
                "the index {} has the older format {}; run mif-retrieval index on it once, or load into a new file",
                path.display(),
                index.schema_version()
            )));
        }
        drop(index);
        let index = Index::open(path).map_err(|error| target(error.to_string()))?;
        Ok(Some(index))
    }

    fn create(&self, path: &Path) -> Result<Index, LoadError> {
        Index::create(path).map_err(|error| target(error.to_string()))
    }

    fn embedder(
        &self,
        models: Option<&Path>,
    ) -> Result<(Box<dyn Embedder>, CalibrationConfig), LoadError> {
        let unreadable = |path: &Path, error: &dyn std::fmt::Display| {
            configuration(format!("{} cannot be used: {error}", path.display()))
        };
        let (selected, beside): (Models, Option<PathBuf>) = match models {
            None => (
                Models::built_in().map_err(|error| configuration(error.to_string()))?,
                None,
            ),
            Some(path) => {
                let text = std::fs::read_to_string(path).map_err(|e| unreadable(path, &e))?;
                let models = Models::parse(&text).map_err(|e| unreadable(path, &e))?;
                let beside = path.with_file_name("calibration.json");
                (models, Some(beside).filter(|file| file.is_file()))
            },
        };
        let calibration: CalibrationConfig = match beside {
            Some(file) => {
                CalibrationConfig::load_or_default(&file).map_err(|e| unreadable(&file, &e))?
            },
            None => serde_json::from_str(Models::BUILT_IN_CALIBRATION)
                .map_err(|error| configuration(error.to_string()))?,
        };
        let embedder = selected
            .load_embedder()
            .map_err(|error| target(error.to_string()))?;
        let governs = calibration.governs(&embedder.id().repository);
        // Its thresholds mean nothing for the scores of another model.
        let calibration = if governs {
            calibration
        } else {
            CalibrationConfig::default()
        };
        Ok((embedder, calibration))
    }
}
