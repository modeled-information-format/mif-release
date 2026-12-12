//! The ontology a profile selects from.
//!
//! `mif-ontology` loads the corpus and resolves the `extends` chain. It does
//! not yet return an ontology's entity types or relationships, nor check an
//! entity block against its type, so this module reads those two sections
//! from the same files and applies each type's schema itself. That is
//! interim code: see docs/decisions/0003. Nothing here parses a MIF document.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use mif_ontology::OntologyMetadata;
use serde_json::{Map, Value, json};

use crate::CoreError;

/// The resolved ontology of a release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ontology {
    /// The profile's ontology.
    pub id: String,
    /// Its version in the corpus.
    pub version: String,
    /// The `extends` chain, base first, each as an id and a version.
    pub chain: Vec<(String, String)>,
    /// The schema of each entity type the chain defines: an object with
    /// `required` and `properties`, as the ontology file holds it.
    pub types: BTreeMap<String, Value>,
    /// The relationship types the chain defines.
    pub relationships: BTreeMap<String, Value>,
    corpus: HashMap<String, OntologyMetadata>,
}

impl Ontology {
    /// Loads the corpus at `dir` and resolves the chain of `id`.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::Input`] if the corpus cannot be read or the chain
    /// does not resolve.
    pub fn load(dir: &Path, id: &str) -> Result<Self, CoreError> {
        let corpus = mif_ontology::load_corpus_from_dir(dir)
            .map_err(|error| CoreError::input(dir, &error))?;
        let chain = mif_ontology::resolve_chain(id, &corpus)
            .map_err(|error| CoreError::input(dir, &error))?;
        let version = chain
            .last()
            .map(|metadata| metadata.version.clone())
            .unwrap_or_default();
        let sections = sections(dir)?;
        let mut types = BTreeMap::new();
        let mut relationships = BTreeMap::new();
        for metadata in &chain {
            let Some(file) = sections.get(&metadata.id) else {
                continue;
            };
            collect_types(file, &mut types);
            collect_relationships(file, &mut relationships);
        }
        Ok(Self {
            id: id.to_owned(),
            version,
            chain: chain
                .iter()
                .map(|metadata| (metadata.id.clone(), metadata.version.clone()))
                .collect(),
            types,
            relationships,
            corpus,
        })
    }

    /// True when the ontology named `pin` is this one or extends it.
    pub fn reached_by(&self, pin: &str) -> bool {
        pin == self.id
            || mif_ontology::resolve_chain(pin, &self.corpus)
                .is_ok_and(|chain| chain.iter().any(|metadata| metadata.id == self.id))
    }

    /// Checks an entity block against the schema of its entity type. Returns
    /// one message for each violation, each with the attribute at fault.
    pub fn violations(&self, entity_type: &str, entity: &Value) -> Vec<(Option<String>, String)> {
        let Some(definition) = self.types.get(entity_type) else {
            return vec![(
                None,
                format!("the ontology defines no entity type {entity_type}"),
            )];
        };
        let schema = json!({
            "type": "object",
            "required": definition.get("required").cloned().unwrap_or_else(|| json!([])),
            "properties": definition.get("properties").cloned().unwrap_or_else(|| json!({})),
        });
        let validator = match jsonschema::validator_for(&schema) {
            Ok(validator) => validator,
            Err(error) => {
                return vec![(
                    None,
                    format!("the ontology's schema for {entity_type} is not usable: {error}"),
                )];
            },
        };
        validator
            .iter_errors(entity)
            .map(|error| {
                let path = error.instance_path().to_string();
                let attribute = path
                    .trim_start_matches('/')
                    .split('/')
                    .next()
                    .filter(|segment| !segment.is_empty())
                    .map(str::to_owned);
                (attribute, error.to_string())
            })
            .collect()
    }

    /// The properties the ontology declares for an entity type.
    pub fn properties(&self, entity_type: &str) -> Map<String, Value> {
        self.types
            .get(entity_type)
            .and_then(|definition| definition.get("properties"))
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default()
    }
}

/// Reads every definition file under `dir`, keyed by ontology id.
fn sections(dir: &Path) -> Result<HashMap<String, Value>, CoreError> {
    let mut files = HashMap::new();
    let entries = std::fs::read_dir(dir).map_err(|error| CoreError::io(dir, &error))?;
    for entry in entries {
        let path = entry.map_err(|error| CoreError::io(dir, &error))?.path();
        let is_yaml = path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension == "yaml" || extension == "yml");
        if !is_yaml {
            continue;
        }
        let text = std::fs::read_to_string(&path).map_err(|error| CoreError::io(&path, &error))?;
        let value: Value =
            serde_norway::from_str(&text).map_err(|error| CoreError::input(&path, &error))?;
        let id = value
            .pointer("/ontology/id")
            .and_then(Value::as_str)
            .map(str::to_owned);
        if let Some(id) = id {
            files.insert(id, value);
        }
    }
    Ok(files)
}

fn collect_types(file: &Value, into: &mut BTreeMap<String, Value>) {
    let Some(types) = file.get("entity_types").and_then(Value::as_array) else {
        return;
    };
    for entity_type in types {
        if let Some(name) = entity_type.get("name").and_then(Value::as_str) {
            let schema = entity_type
                .get("schema")
                .cloned()
                .unwrap_or_else(|| json!({}));
            into.insert(name.to_owned(), schema);
        }
    }
}

fn collect_relationships(file: &Value, into: &mut BTreeMap<String, Value>) {
    let Some(relationships) = file.get("relationships").and_then(Value::as_object) else {
        return;
    };
    for (name, definition) in relationships {
        into.insert(name.clone(), definition.clone());
    }
}
