//! The loader contract of `mif-release`.
//!
//! A loader carries one release to one kind of target through four verbs:
//! describe, plan, apply, and drift. At this stage of the build only the
//! contract's document exists (`loader-documents.schema.json` and
//! `docs/reference/loader-contract.md`). The trait, the document types, and
//! the conformance kit are written in the loader kit stage.

use serde_json::Value;

/// Returns the description document of every loader known to this crate.
///
/// Empty until the loader kit stage.
#[must_use]
pub const fn known_loaders() -> Vec<Value> {
    Vec::new()
}
