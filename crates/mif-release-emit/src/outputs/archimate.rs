//! The `archimate` output: an `ArchiMate` Model Exchange File.
//!
//! The file follows The Open Group's exchange format schema, version 3.1,
//! which also covers `ArchiMate` 3.2 (docs/decisions/0005).

use std::collections::BTreeSet;
use std::fmt::Write as _;

use mif_release_core::model::{Model, Record};
use mif_release_core::output::{Output, OutputFile, check_mapping};
use mif_release_core::release::Release;
use mif_release_core::{CoreError, Finding};
use serde_json::{Value, json};

use crate::support::{contract_version, fail, text, xml};

const NAME: &str = "archimate";
const FILE: &str = "model.xml";
const NAMESPACE: &str = "http://www.opengroup.org/xsd/archimate/3.0/";
const SCHEMA_LOCATION: &str = "http://www.opengroup.org/xsd/archimate/3.1/archimate3_Model.xsd";
const DEFAULT_ELEMENT: &str = "Grouping";
const DEFAULT_PARENT: &str = "Composition";
const DEFAULT_RELATIONSHIP: &str = "Association";
/// The record fields written as properties of each element.
const PROPERTIES: [&str; 2] = ["notation", "status"];

/// The `archimate` output.
pub struct Archimate;

/// The element types of the exchange schema, version 3.1. A test holds
/// this list to the published schema.
pub const ELEMENT_TYPES: [&str; 60] = [
    "ApplicationCollaboration",
    "ApplicationComponent",
    "ApplicationEvent",
    "ApplicationFunction",
    "ApplicationInteraction",
    "ApplicationInterface",
    "ApplicationProcess",
    "ApplicationService",
    "Artifact",
    "Assessment",
    "BusinessActor",
    "BusinessCollaboration",
    "BusinessEvent",
    "BusinessFunction",
    "BusinessInteraction",
    "BusinessInterface",
    "BusinessObject",
    "BusinessProcess",
    "BusinessRole",
    "BusinessService",
    "Capability",
    "CommunicationNetwork",
    "Constraint",
    "Contract",
    "CourseOfAction",
    "DataObject",
    "Deliverable",
    "Device",
    "DistributionNetwork",
    "Driver",
    "Equipment",
    "Facility",
    "Gap",
    "Goal",
    "Grouping",
    "ImplementationEvent",
    "Location",
    "Material",
    "Meaning",
    "Node",
    "Outcome",
    "Path",
    "Plateau",
    "Principle",
    "Product",
    "Representation",
    "Requirement",
    "Resource",
    "Stakeholder",
    "SystemSoftware",
    "TechnologyCollaboration",
    "TechnologyEvent",
    "TechnologyFunction",
    "TechnologyInteraction",
    "TechnologyInterface",
    "TechnologyProcess",
    "TechnologyService",
    "Value",
    "ValueStream",
    "WorkPackage",
];

/// The relationship types of the exchange schema, version 3.1.
pub const RELATIONSHIP_TYPES: [&str; 11] = [
    "Access",
    "Aggregation",
    "Assignment",
    "Association",
    "Composition",
    "Flow",
    "Influence",
    "Realization",
    "Serving",
    "Specialization",
    "Triggering",
];

/// Refuses a mapping that names a type the exchange schema does not have,
/// which would give a file no modeling tool can read.
fn check_types(mapping: &Value) -> Result<(), CoreError> {
    for (section, known) in [("elements", &ELEMENT_TYPES[..]), ("relationships", &RELATIONSHIP_TYPES[..])] {
        let named = mapping.get(section).and_then(Value::as_object);
        for (name, kind) in named.into_iter().flatten() {
            let kind = kind.as_str().unwrap_or_default();
            if !known.contains(&kind) {
                return Err(fail(
                    NAME,
                    None,
                    Some(&format!("{section}.{name}")),
                    format!("'{kind}' is not one of the {section} of the ArchiMate 3.1 exchange format"),
                ));
            }
        }
    }
    Ok(())
}

fn mapped<'a>(mapping: &'a Value, section: &str, name: &str, default: &'a str) -> &'a str {
    mapping
        .pointer(&format!("/{section}/{name}"))
        .and_then(Value::as_str)
        .unwrap_or(default)
}

fn element(model: &Model, mapping: &Value, language: &str, record: &Record) -> String {
    let kind = mapped(mapping, "elements", &record.entity_type, DEFAULT_ELEMENT);
    let mut text = format!(
        "    <element identifier=\"id-{}\" xsi:type=\"{}\">\n      <name xml:lang=\"{language}\">{}</name>\n",
        record.key,
        xml(kind),
        xml(&record.name)
    );
    let definition = model.field(record, "definition");
    if let Some(definition) = definition.as_ref().and_then(Value::as_str) {
        let _ = writeln!(
text,
            "      <documentation xml:lang=\"{language}\">{}</documentation>",
            xml(definition)
        );
    }
    text.push_str("      <properties>\n");
    for property in PROPERTIES {
        let value = model.field(record, property).unwrap_or(Value::Null);
        let _ = writeln!(
text,
            "        <property propertyDefinitionRef=\"prop-{property}\">\n          <value xml:lang=\"{language}\">{}</value>\n        </property>",
            xml(value.as_str().unwrap_or_default())
        );
    }
    text.push_str("      </properties>\n    </element>\n");
    text
}

fn relationship(identifier: &str, source: &str, target: &str, kind: &str) -> String {
    format!(
        "    <relationship identifier=\"{identifier}\" source=\"id-{source}\" target=\"id-{target}\" xsi:type=\"{}\"/>\n",
        xml(kind)
    )
}

fn document(model: &Model, mapping: &Value) -> String {
    let language = text(mapping, "language").unwrap_or("en");
    let name = text(mapping, "name").unwrap_or(&model.profile.name);
    let mut text = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<model xmlns=\"{NAMESPACE}\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xsi:schemaLocation=\"{NAMESPACE} {SCHEMA_LOCATION}\" identifier=\"id-model\" version=\"{}\">\n  <name xml:lang=\"{language}\">{}</name>\n",
        xml(&model.identity.version),
        xml(name)
    );
    if !model.records.is_empty() {
        text.push_str("  <elements>\n");
        for record in &model.records {
            text.push_str(&element(model, mapping, language, record));
        }
        text.push_str("  </elements>\n");
    }
    let mut relationships = String::new();
    for record in &model.records {
        if let Some(parent) = &record.parent {
            relationships.push_str(&relationship(
                &format!("rel-parent-{}", record.key),
                parent,
                &record.key,
                mapped(mapping, "relationships", "parent", DEFAULT_PARENT),
            ));
        }
    }
    for edge in &model.relationships {
        relationships.push_str(&relationship(
            &format!("rel-{}-{}-{}", edge.rel_type, edge.from, edge.to),
            &edge.from,
            &edge.to,
            mapped(mapping, "relationships", &edge.rel_type, DEFAULT_RELATIONSHIP),
        ));
    }
    if !relationships.is_empty() {
        text.push_str("  <relationships>\n");
        text.push_str(&relationships);
        text.push_str("  </relationships>\n");
    }
    text.push_str("  <propertyDefinitions>\n");
    for property in PROPERTIES {
        let _ = writeln!(
text,
            "    <propertyDefinition identifier=\"prop-{property}\" type=\"string\">\n      <name xml:lang=\"{language}\">{property}</name>\n    </propertyDefinition>"
        );
    }
    text.push_str("  </propertyDefinitions>\n</model>\n");
    text
}

impl Output for Archimate {
    fn descriptor(&self) -> Value {
        let kind = json!({ "type": "string", "pattern": "^[A-Z][A-Za-z]+$" });
        json!({
            "contractVersion": contract_version(),
            "name": NAME,
            "version": "0.1.0",
            "summary": "An ArchiMate Model Exchange File with one element for each record and one relationship for each parent link and each carried relationship, for architecture modelling tools.",
            "reads": ["identity", "records", "relationships", "profile-contract"],
            "mapping": { "schema": {
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "name": {
                        "description": "The model's name. Default: the profile's name.",
                        "type": "string",
                        "minLength": 1
                    },
                    "language": {
                        "description": "The language tag of every name and text.",
                        "type": "string",
                        "pattern": "^[A-Za-z]{2,8}(-[A-Za-z0-9]{1,8})*$",
                        "default": "en"
                    },
                    "elements": {
                        "description": "The ArchiMate element type for each entity type. A type left out is written as a Grouping.",
                        "type": "object",
                        "additionalProperties": kind,
                        "default": {}
                    },
                    "relationships": {
                        "description": "The ArchiMate relationship type for the parent link, under the name parent, and for each relationship type the profile carries. Defaults: Composition for parent, Association for the rest.",
                        "type": "object",
                        "additionalProperties": kind,
                        "default": {}
                    }
                }
            } },
            "writes": [
                { "pattern": FILE, "mediaType": "application/xml", "description": "The model exchange file." }
            ],
            "check": {
                "kind": "structural",
                "description": "The file is well-formed, is in the exchange format's namespace, carries the release version, has unique identifiers, holds one element for each record of the release index, and every relationship starts and ends at an element. The test suite also validates the file against the published 3.1 schema."
            },
            "carriesVersion": "The version attribute of the model element",
            "referencePage": format!("docs/reference/outputs/{NAME}.md"),
        })
    }

    fn emit(&self, model: &Model, mapping: &Value) -> Result<Vec<OutputFile>, CoreError> {
        check_mapping(self, mapping)?;
        check_types(mapping)?;
        Ok(vec![OutputFile::text(FILE, "application/xml", document(model, mapping))])
    }

    fn verify(&self, release: &Release) -> Vec<Finding> {
        let path = format!("{NAME}/{FILE}");
        let found = |detail: String| Finding::new("invalid-exchange-file", detail).at(&path);
        let Some(bytes) = release.file(&path) else {
            return vec![Finding::new("missing-file", format!("{path} is missing")).at(&path)];
        };
        let text = String::from_utf8_lossy(bytes);
        let document = match roxmltree::Document::parse(&text) {
            Ok(document) => document,
            Err(error) => return vec![found(format!("{path} is not well-formed: {error}"))],
        };
        let root = document.root_element();
        let mut findings = Vec::new();
        if root.tag_name().name() != "model" || root.tag_name().namespace() != Some(NAMESPACE) {
            findings.push(found(format!("the root of {path} is not a model in the exchange format's namespace")));
        }
        if root.attribute("version") != Some(release.version()) {
            findings.push(found(format!("{path} does not carry the release version")));
        }
        let mut identifiers = BTreeSet::new();
        let mut elements = BTreeSet::new();
        for node in root.descendants().filter(roxmltree::Node::is_element) {
            let Some(identifier) = node.attribute("identifier") else {
                continue;
            };
            if !identifiers.insert(identifier) {
                findings.push(found(format!("the identifier {identifier} is used more than once")));
            }
            if node.tag_name().name() == "element" {
                elements.insert(identifier.trim_start_matches("id-").to_owned());
            }
        }
        for node in root.descendants().filter(|node| node.tag_name().name() == "relationship") {
            for end in ["source", "target"] {
                let reference = node.attribute(end).unwrap_or_default();
                if !elements.contains(reference.trim_start_matches("id-")) {
                    findings.push(found(format!("a relationship's {end} {reference} is not an element")));
                }
            }
        }
        if let Some(index) = release.index() {
            let expected: BTreeSet<String> = index.records.into_iter().map(|record| record.key).collect();
            if expected != elements {
                findings.push(found(format!("{path} does not hold exactly the records of the release index")));
            }
        }
        findings
    }
}

#[cfg(test)]
mod type_lists {
    use super::{ELEMENT_TYPES, RELATIONSHIP_TYPES};

    /// Every listed type is a type of the published schema. The schema is
    /// fetched by `scripts/fetch-archimate-xsd.sh` and is not in the repository.
    #[test]
    fn every_listed_type_is_in_the_published_schema() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/archimate-xsd/archimate3_Model.xsd");
        let Ok(schema) = std::fs::read_to_string(&path) else {
            let allowed = std::env::var("MIF_RELEASE_ALLOW_MISSING_TOOLS").is_ok_and(|value| value == "1");
            assert!(allowed, "the ArchiMate schema is missing; run scripts/fetch-archimate-xsd.sh");
            return;
        };
        let missing: Vec<&str> = ELEMENT_TYPES
            .iter()
            .chain(&RELATIONSHIP_TYPES)
            .copied()
            .filter(|name| !schema.contains(&format!("<xs:complexType name=\"{name}\">")))
            .collect();
        assert!(missing.is_empty(), "not concrete types of the schema: {missing:?}");
    }
}
