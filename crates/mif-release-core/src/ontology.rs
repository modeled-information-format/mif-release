//! The ontology a profile selects from.
//!
//! Everything here is a call to `mif-ontology`: it loads the definitions,
//! resolves the `extends` chain, returns the entity types and relationships
//! the chain defines, and checks an entity block against its type. Nothing
//! here reads an ontology file or applies a schema itself.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use mif_ontology::{OntologyDefinition, OntologyError, ResolvedOntology};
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
    resolved: ResolvedOntology,
    definitions: HashMap<String, OntologyDefinition>,
}

impl Ontology {
    /// Loads the corpus at `dir` and resolves the chain of `id`.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::Input`] if the corpus cannot be read or the chain
    /// does not resolve.
    pub fn load(dir: &Path, id: &str) -> Result<Self, CoreError> {
        let definitions = mif_ontology::load_definitions_from_dir(dir)
            .map_err(|error| CoreError::input(dir, &error))?;
        let resolved = ResolvedOntology::resolve(id, &definitions)
            .map_err(|error| CoreError::input(dir, &error))?;
        let types = resolved
            .entity_types()
            .iter()
            .map(|(name, entity_type)| {
                let schema = match &entity_type.schema {
                    Value::Null => json!({}),
                    schema => schema.clone(),
                };
                (name.clone(), schema)
            })
            .collect();
        Ok(Self {
            id: resolved.id().to_owned(),
            version: resolved.version().to_owned(),
            chain: resolved.chain().to_vec(),
            types,
            relationships: resolved.relationships().clone(),
            resolved,
            definitions,
        })
    }

    /// The version of the definition the corpus holds for `id`, for any
    /// ontology in the corpus.
    pub fn version_of(&self, id: &str) -> Option<&str> {
        self.definitions
            .get(id)
            .map(|definition| definition.metadata.version.as_str())
    }

    /// True when the ontology named `pin` is this one or extends it.
    pub fn reached_by(&self, pin: &str) -> bool {
        self.resolved.is_self_or_extended_by(pin, &self.definitions)
    }

    /// Checks an entity block against the schema of its entity type. Returns
    /// one message for each violation, each with the attribute at fault.
    pub fn violations(&self, entity_type: &str, entity: &Value) -> Vec<(Option<String>, String)> {
        match self.resolved.check_entity(entity_type, entity) {
            Ok(violations) => violations
                .into_iter()
                .map(|violation| (violation.attribute, violation.message))
                .collect(),
            Err(OntologyError::UnknownEntityType { .. }) => vec![(
                None,
                format!("the ontology defines no entity type {entity_type}"),
            )],
            Err(OntologyError::EntityTypeSchemaUnusable { detail, .. }) => vec![(
                None,
                format!("the ontology's schema for {entity_type} is not usable: {detail}"),
            )],
            Err(error) => vec![(None, error.to_string())],
        }
    }

    /// The properties the ontology declares for an entity type.
    pub fn properties(&self, entity_type: &str) -> Map<String, Value> {
        self.resolved
            .entity_type(entity_type)
            .and_then(mif_ontology::EntityType::properties)
            .cloned()
            .unwrap_or_default()
    }
}
