//! The `mif-release` loader that carries a release into a `mif-retrieval`
//! index.
//!
//! It reads the `graph` output of a release, whose records it turns back into
//! the Markdown they were projected from, and hands them to the indexer of
//! `mif-retrieval`. The indexer works out what differs, so `plan` lists exactly
//! what `apply` writes. The loader's reference page is
//! `docs/reference/loaders/retrieval-index.md`.
//!
//! What it needs of the machine goes through one trait, [`Transport`];
//! [`LocalFile`] is the real one.

mod config;
mod loader;
mod records;
mod transport;

pub use loader::RetrievalIndex;
pub use transport::{LocalFile, Transport};

/// The loader's name, as the consumer registry and the command line use it.
pub const NAME: &str = "retrieval-index";

/// The item that stands for what the index says of itself, the release version
/// included.
pub const INDEX_ITEM: &str = "index";
