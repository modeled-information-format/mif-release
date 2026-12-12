//! The `vocab` output: the hierarchy as a Simple Knowledge Organization
//! System (SKOS) vocabulary, in JSON-LD and in Turtle.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use mif_release_core::model::{Model, Record};
use mif_release_core::output::{Output, OutputFile, check_mapping};
use mif_release_core::profile::Status;
use mif_release_core::release::Release;
use mif_release_core::{CoreError, Finding};
use serde_json::{Map, Value, json};

use crate::support::{contract_version, list, text};

const NAME: &str = "vocab";
const JSONLD: &str = "vocabulary.jsonld";
const TURTLE: &str = "vocabulary.ttl";
const SKOS: &str = "http://www.w3.org/2004/02/skos/core#";
const OWL: &str = "http://www.w3.org/2002/07/owl#";
const DCT: &str = "http://purl.org/dc/terms/";

/// The `vocab` output.
pub struct Vocab;

struct Plan<'a> {
    scheme_name: String,
    scheme: String,
    base: String,
    concepts: Vec<&'a Record>,
}

impl Plan<'_> {
    fn iri(&self, key: &str) -> String {
        format!("{}{key}", self.base)
    }
}

fn types(model: &Model, mapping: &Value) -> Vec<String> {
    list(mapping, "types").unwrap_or_else(|| {
        model
            .types()
            .iter()
            .filter(|entity_type| model.has_hierarchy(entity_type))
            .cloned()
            .collect()
    })
}

fn plan<'a>(model: &'a Model, mapping: &Value) -> Plan<'a> {
    let scheme_name = text(mapping, "scheme").unwrap_or(&model.profile.name).to_owned();
    let base = text(mapping, "baseIri").unwrap_or("urn:mif:").to_owned();
    let types = types(model, mapping);
    Plan {
        scheme: format!("{base}{scheme_name}"),
        scheme_name,
        base,
        concepts: model
            .records
            .iter()
            .filter(|record| types.contains(&record.entity_type))
            .collect(),
    }
}

/// The broader concept: the parent, when the parent is in the vocabulary.
fn broader<'a>(plan: &Plan<'a>, record: &Record) -> Option<&'a str> {
    let parent = record.parent.as_deref()?;
    plan.concepts
        .iter()
        .find(|concept| concept.key == parent)
        .map(|concept| concept.key.as_str())
}

fn definition(model: &Model, record: &Record) -> Option<String> {
    model.field(record, "definition")?.as_str().map(str::to_owned)
}

fn jsonld(model: &Model, plan: &Plan<'_>) -> Value {
    let reference = |iri: String| json!({ "@id": iri });
    let tops: Vec<Value> = plan
        .concepts
        .iter()
        .filter(|record| broader(plan, record).is_none())
        .map(|record| reference(plan.iri(&record.key)))
        .collect();
    let mut graph = vec![json!({
        "@id": plan.scheme,
        "@type": "skos:ConceptScheme",
        "dct:title": plan.scheme_name,
        "owl:versionInfo": model.identity.version,
        "skos:hasTopConcept": tops,
    })];
    for record in &plan.concepts {
        let mut concept = Map::new();
        concept.insert("@id".to_owned(), json!(plan.iri(&record.key)));
        concept.insert("@type".to_owned(), json!("skos:Concept"));
        concept.insert("skos:prefLabel".to_owned(), json!(record.name));
        concept.insert("skos:notation".to_owned(), json!(record.notation));
        if !record.earlier_notations.is_empty() {
            concept.insert("skos:hiddenLabel".to_owned(), json!(record.earlier_notations));
        }
        if let Some(definition) = definition(model, record) {
            concept.insert("skos:definition".to_owned(), json!(definition));
        }
        concept.insert("skos:inScheme".to_owned(), reference(plan.scheme.clone()));
        match broader(plan, record) {
            Some(parent) => concept.insert("skos:broader".to_owned(), reference(plan.iri(parent))),
            None => concept.insert("skos:topConceptOf".to_owned(), reference(plan.scheme.clone())),
        };
        if record.status == Status::Retired {
            concept.insert("owl:deprecated".to_owned(), json!(true));
        }
        graph.push(Value::Object(concept));
    }
    json!({
        "@context": { "skos": SKOS, "owl": OWL, "dct": DCT },
        "@graph": graph,
    })
}

fn literal(text: &str) -> String {
    let mut quoted = String::from("\"");
    for character in text.chars() {
        match character {
            '\\' => quoted.push_str("\\\\"),
            '"' => quoted.push_str("\\\""),
            '\n' => quoted.push_str("\\n"),
            '\r' => quoted.push_str("\\r"),
            '\t' => quoted.push_str("\\t"),
            other => quoted.push(other),
        }
    }
    quoted.push('"');
    quoted
}

fn turtle(model: &Model, plan: &Plan<'_>) -> String {
    let mut text = format!(
        "@prefix skos: <{SKOS}> .\n@prefix owl: <{OWL}> .\n@prefix dct: <{DCT}> .\n\n<{}> a skos:ConceptScheme ;\n    dct:title {} ;\n    owl:versionInfo {}",
        plan.scheme,
        literal(&plan.scheme_name),
        literal(&model.identity.version)
    );
    for record in plan.concepts.iter().filter(|record| broader(plan, record).is_none()) {
        let _ = write!(text, " ;\n    skos:hasTopConcept <{}>", plan.iri(&record.key));
    }
    text.push_str(" .\n");
    for record in &plan.concepts {
        let _ = write!(
text,
            "\n<{}> a skos:Concept ;\n    skos:prefLabel {} ;\n    skos:notation {}",
            plan.iri(&record.key),
            literal(&record.name),
            literal(&record.notation)
        );
        for earlier in &record.earlier_notations {
            let _ = write!(text, " ;\n    skos:hiddenLabel {}", literal(earlier));
        }
        if let Some(definition) = definition(model, record) {
            let _ = write!(text, " ;\n    skos:definition {}", literal(&definition));
        }
        let _ = write!(text, " ;\n    skos:inScheme <{}>", plan.scheme);
        let _ = match broader(plan, record) {
            Some(parent) => write!(text, " ;\n    skos:broader <{}>", plan.iri(parent)),
            None => write!(text, " ;\n    skos:topConceptOf <{}>", plan.scheme),
        };
        if record.status == Status::Retired {
            text.push_str(" ;\n    owl:deprecated true");
        }
        text.push_str(" .\n");
    }
    text
}

fn id_of(node: &Value, property: &str) -> Option<String> {
    node.get(property)?.get("@id")?.as_str().map(str::to_owned)
}

impl Output for Vocab {
    fn descriptor(&self) -> Value {
        json!({
            "contractVersion": contract_version(),
            "name": NAME,
            "version": "0.1.0",
            "summary": "The hierarchy as a SKOS vocabulary: each record a concept with its notation and its broader concept, for catalogues and tools that read controlled vocabularies.",
            "reads": ["identity", "records", "profile-contract"],
            "mapping": { "schema": {
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "scheme": {
                        "description": "The name of the concept scheme. Default: the profile's name.",
                        "type": "string",
                        "pattern": "^[A-Za-z0-9][A-Za-z0-9._-]*$"
                    },
                    "types": {
                        "description": "The entity types whose records become concepts. Default: every selected type with a hierarchy.",
                        "type": "array",
                        "uniqueItems": true,
                        "items": { "type": "string" }
                    },
                    "baseIri": {
                        "description": "The address each concept's permanent key is appended to.",
                        "type": "string",
                        "pattern": "^[A-Za-z][A-Za-z0-9+.-]*:[^\\s<>\"{}|\\\\^`]*$",
                        "default": "urn:mif:"
                    }
                }
            } },
            "writes": [
                { "pattern": JSONLD, "mediaType": "application/ld+json", "description": "The vocabulary in JSON-LD." },
                { "pattern": TURTLE, "mediaType": "text/turtle", "description": "The same vocabulary in Turtle." }
            ],
            "check": {
                "kind": "shapes",
                "description": "The JSON-LD meets the constraints of crates/mif-release-emit/shapes/vocab.shacl.ttl, which verify applies itself: one scheme, each concept with one label, one notation, and either a broader concept in the vocabulary or the scheme as its top. The test suite also runs the shapes file with a SHACL engine against the Turtle."
            },
            "carriesVersion": "owl:versionInfo on the concept scheme",
            "referencePage": format!("docs/reference/outputs/{NAME}.md"),
        })
    }

    fn selects(&self, model: &Model, mapping: &Value) -> Vec<String> {
        plan(model, mapping)
            .concepts
            .iter()
            .map(|record| record.key.clone())
            .collect()
    }

    fn emit(&self, model: &Model, mapping: &Value) -> Result<Vec<OutputFile>, CoreError> {
        check_mapping(self, mapping)?;
        let selected = model.types();
        if let Some(unknown) = types(model, mapping).iter().find(|t| !selected.contains(t)) {
            return Err(crate::support::fail(
                NAME,
                None,
                Some("types"),
                format!("{unknown} is not a type the profile selects"),
            ));
        }
        let plan = plan(model, mapping);
        Ok(vec![
            OutputFile::json(JSONLD, "application/ld+json", &jsonld(model, &plan)),
            OutputFile::text(TURTLE, "text/turtle", turtle(model, &plan)),
        ])
    }

    fn verify(&self, release: &Release) -> Vec<Finding> {
        let path = format!("{NAME}/{JSONLD}");
        let document = match release.json(&path) {
            Ok(document) => document,
            Err(finding) => return vec![*finding],
        };
        let mut findings = Vec::new();
        let mut found = |detail: String| {
            findings.push(Finding::new("invalid-vocabulary", detail).at(&path));
        };
        let nodes: Vec<&Value> = document["@graph"].as_array().into_iter().flatten().collect();
        let of_type = |name: &str| -> Vec<&Value> {
            nodes.iter().copied().filter(|node| node["@type"] == name).collect()
        };
        let schemes = of_type("skos:ConceptScheme");
        let concepts = of_type("skos:Concept");
        let [scheme] = schemes.as_slice() else {
            found(format!("the vocabulary has {} concept schemes; it must have one", schemes.len()));
            return findings;
        };
        let scheme_id = scheme["@id"].as_str().unwrap_or_default();
        if scheme["owl:versionInfo"] != release.version() {
            found("the concept scheme does not carry the release version".to_owned());
        }
        let ids: BTreeSet<&str> = concepts.iter().filter_map(|c| c["@id"].as_str()).collect();
        let mut parents: BTreeMap<&str, String> = BTreeMap::new();
        let mut tops = BTreeSet::new();
        for concept in &concepts {
            let id = concept["@id"].as_str().unwrap_or_default();
            let label = |property: &str| concept[property].as_str().is_some_and(|text| !text.is_empty());
            if !label("skos:prefLabel") || !label("skos:notation") {
                found(format!("{id} lacks a label or a notation"));
            }
            if id_of(concept, "skos:inScheme").as_deref() != Some(scheme_id) {
                found(format!("{id} is not in the concept scheme"));
            }
            match (id_of(concept, "skos:broader"), id_of(concept, "skos:topConceptOf")) {
                (Some(parent), None) if ids.contains(parent.as_str()) => {
                    parents.insert(id, parent);
                }
                (None, Some(top)) if top == scheme_id => {
                    tops.insert(id.to_owned());
                }
                _ => found(format!(
                    "{id} must have either a broader concept in the vocabulary or the scheme as its top"
                )),
            }
        }
        let declared: BTreeSet<String> = scheme["skos:hasTopConcept"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|top| top["@id"].as_str().map(str::to_owned))
            .collect();
        if declared != tops {
            found("the scheme's top concepts are not the concepts that name it as their top".to_owned());
        }
        for start in parents.keys() {
            let mut at = *start;
            let mut steps = 0;
            while let Some(parent) = parents.get(at) {
                at = parent.as_str();
                steps += 1;
                if steps > parents.len() {
                    found(format!("{start} is in a cycle of broader concepts"));
                    break;
                }
            }
        }
        let turtle = release
            .file(&format!("{NAME}/{TURTLE}"))
            .map(|bytes| String::from_utf8_lossy(bytes).into_owned())
            .unwrap_or_default();
        if let Some(missing) = ids.iter().find(|id| !turtle.contains(&format!("<{id}> a skos:Concept"))) {
            found(format!("{NAME}/{TURTLE} does not hold the concept {missing}"));
        }
        findings
    }
}
