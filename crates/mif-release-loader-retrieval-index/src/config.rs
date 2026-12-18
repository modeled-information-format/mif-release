//! The loader's configuration.

use std::path::{Path, PathBuf};

use mif_release_loader::{LoadError, Run};
use mif_retrieval_ingest::{DEFAULT_SCOPES, Ontologies, PersonalDataCheck, ScopeRules};
use serde_json::{Value, json};

use crate::NAME;

/// The schema of the configuration file.
pub fn schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["index"],
        "properties": {
            "index": {
                "type": "string", "minLength": 1,
                "description": "The index file. It is made if it does not exist."
            },
            "scopes": {
                "type": "string", "minLength": 1,
                "description": "The scopes.toml whose rules say who may read each record. Without it, every record gets the scope local/_local."
            },
            "models": {
                "type": "string", "minLength": 1,
                "description": "The models.toml that selects the embedding model. Without it, the built-in one is used."
            },
            "definitions": {
                "type": "string", "minLength": 1,
                "description": "A folder whose .mif/config.yaml and .mif/ontologies say which relationship types have an inverse or a weight. No record is read from it. Without it, only the core types have one."
            },
            "piiCheck": {
                "enum": ["off", "report", "block"],
                "description": "What to do about personal data: off does not look for it, report counts it for each record in the index, and block refuses a release that holds any. The default is off."
            }
        }
    })
}

/// What the configuration says.
pub struct Config {
    pub index: PathBuf,
    pub scopes: ScopeRules,
    pub models: Option<PathBuf>,
    pub definitions: Option<PathBuf>,
    pub ontologies: Ontologies,
    pub personal_data: PersonalDataCheck,
}

impl Config {
    /// Reads the configuration of `run`, which was checked against the schema.
    pub fn of(run: &Run<'_>) -> Result<Self, LoadError> {
        let refuse = |detail: String| LoadError::configuration(NAME, detail);
        let path = |name: &str| run.config[name].as_str().map(PathBuf::from);
        let rules = path("scopes").map_or_else(
            || ScopeRules::parse(DEFAULT_SCOPES, "the default scope rules"),
            |file| {
                // A file that is not there would count as one left out.
                let rules = std::fs::read_to_string(&file);
                let text = rules.map_err(|source| mif_retrieval_ingest::IngestError::Io {
                    path: file.display().to_string(),
                    source,
                })?;
                ScopeRules::parse(&text, &file.display().to_string())
            },
        );
        let definitions = path("definitions");
        if let Some(missing) = definitions.as_deref().filter(|folder| !folder.is_dir()) {
            return Err(refuse(format!(
                "definitions names {}, which is not a folder",
                missing.display()
            )));
        }
        let ontologies = definitions.as_deref().map(Ontologies::of_bundle);
        Ok(Self {
            index: path("index").unwrap_or_default(),
            scopes: rules.map_err(|error| refuse(error.to_string()))?,
            models: path("models"),
            ontologies: ontologies
                .transpose()
                .map_err(|error| refuse(error.to_string()))?
                .unwrap_or_default(),
            definitions,
            personal_data: match run.config["piiCheck"].as_str() {
                Some("report") => PersonalDataCheck::Report,
                Some("block") => PersonalDataCheck::Block,
                _ => PersonalDataCheck::Off,
            },
        })
    }

    pub fn definitions(&self) -> Option<&Path> {
        self.definitions.as_deref()
    }
}
