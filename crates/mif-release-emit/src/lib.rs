//! The outputs of `mif-release`, their registry, and the output conformance
//! kit.
//!
//! Every output here is built to the output contract
//! (`docs/reference/output-contract.md`) from the template in
//! [`outputs::template`]. Adding one touches four places: a new module, one
//! line in the list in [`outputs`], a section in the fixture profile, and a
//! reference page. The guide is `docs/how-to/add-an-output.md`.

pub mod kit;
pub mod outputs;
mod support;

use serde_json::Value;

pub use outputs::registry;

/// The descriptor of every registered output.
pub fn registered_outputs() -> Vec<Value> {
    registry().descriptors()
}
