//! The template every output is copied from.
//!
//! To add an output, copy this file to `outputs/<name>.rs`, rename the
//! struct, fill in each place marked `STUB`, and add one line to the list
//! in `outputs/mod.rs`. The guide is
//! `docs/how-to/add-an-output.md`. This module is compiled in every build
//! and run through the conformance kit in every test run, where it fails
//! only on its stubs, so the template cannot fall behind the contract.

use mif_release_core::model::Model;
use mif_release_core::output::{Output, OutputFile, check_mapping};
use mif_release_core::release::Release;
use mif_release_core::{CoreError, Finding};
use serde_json::{Value, json};

use crate::support::contract_version;

/// STUB: the output's name. It is the name of the directory the output owns
/// in a release, and of its section under `outputs` in a profile.
const NAME: &str = "template";

/// STUB: rename to the output's name in upper camel case.
pub struct Template;

impl Output for Template {
    fn descriptor(&self) -> Value {
        json!({
            "contractVersion": contract_version(),
            "name": NAME,
            // STUB: raise when the shape of what the output writes changes.
            "version": "0.1.0",
            // STUB: one sentence on what the output is for.
            "summary": "STUB",
            // STUB: the parts of the release model the output reads.
            "reads": ["identity", "records"],
            // STUB: the output's section of the profile. Give every property
            // a default and forbid unknown ones, so an empty section is
            // valid and a misspelt one is caught by `check`.
            "mapping": { "schema": {
                "type": "object",
                "additionalProperties": false,
                "properties": {}
            } },
            // STUB: every file the output writes, relative to its directory.
            "writes": [
                { "pattern": "STUB.json", "mediaType": "application/json" }
            ],
            // STUB: how `verify` checks what the output wrote.
            "check": { "kind": "structural", "description": "STUB" },
            // STUB: where the release version is written, or null when the
            // form has no place for one.
            "carriesVersion": "STUB",
            "referencePage": format!("docs/reference/outputs/{NAME}.md"),
        })
    }

    // STUB: override `selects` if the output carries only some records.

    fn emit(&self, _model: &Model, mapping: &Value) -> Result<Vec<OutputFile>, CoreError> {
        // Keep this line: it makes a bad mapping fail with a problem that
        // names the output and the field.
        check_mapping(self, mapping)?;
        // STUB: shape the model into files. Read `model.identity` for the
        // release version, `model.records` for the records (already ordered
        // by permanent key), and `crate::support::field` for a record's
        // fields, which fails with a problem that names the record and the
        // attribute. Return the files; the build writes them.
        Ok(Vec::new())
    }

    fn verify(&self, _release: &Release) -> Vec<Finding> {
        // STUB: check what the output wrote, reading only the release:
        // `release.files_of(NAME)`, `release.version()`, `release.index()`.
        vec![Finding::new(
            "output-check-not-written",
            format!("the {NAME} output has no check yet"),
        )]
    }
}
