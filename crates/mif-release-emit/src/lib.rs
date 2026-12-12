//! The output contract of `mif-release`.
//!
//! An output is one form of a release: one part of the release directory,
//! written by one module. At this stage of the build only the contract's
//! document exists (`output-descriptor.schema.json` and
//! `docs/reference/output-contract.md`). The trait, the registry, the
//! conformance kit, the template module, and the outputs are written in the
//! stages that follow, each against that document.

use serde_json::Value;

/// Returns the descriptor of every registered output, in registry order.
///
/// Empty until the output kit stage registers the first output.
#[must_use]
pub const fn registered_outputs() -> Vec<Value> {
    Vec::new()
}
