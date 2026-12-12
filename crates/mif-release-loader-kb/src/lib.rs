//! The `mif-release` loader that carries a release into an Amazon Bedrock
//! managed knowledge base.
//!
//! It reads the `knowledge` output of a release and sends one inline text
//! document for each record to a Custom data source, by direct ingestion.
//! The document's identifier is the record's permanent key, and its
//! metadata attributes are those of the metadata file beside the document
//! in the release, the release version among them. The design is decision
//! record 0008, `docs/decisions/0008-amazon-bedrock-knowledge-base-ingestion.md`,
//! and the loader's reference page is `docs/reference/loaders/kb.md`.
//!
//! The loader touches the service through one trait, [`Transport`], which
//! has no operation that removes a document. Two transports are here:
//!
//! - [`AwsCli`], the real one, runs the installed `aws` command. **It has
//!   never been run against the real service**: no AWS account was
//!   available when it was written.
//! - [`Simulated`] is a stand-in held in memory, written from the API
//!   reference, for tests. It is not a recording of the service.
//!
//! ```
//! use mif_release_loader::Loader;
//! use mif_release_loader_kb::{Kb, Simulated};
//!
//! let service = Simulated::new();
//! let loader = Kb::with(service.clone());
//! assert_eq!(loader.describe().loader.name, "kb");
//! ```

pub mod aws;
mod loader;
mod model;
mod simulated;

pub use aws::AwsCli;
pub use loader::Kb;
pub use model::{
    Attribute, DataSource, Document, Listed, MAX_ATTRIBUTE_NAME, MAX_ATTRIBUTES, MAX_DOCUMENTS,
    MAX_IDENTIFIERS, MAX_LIST, MAX_READ_BACK, MAX_REQUEST, MAX_STRING, MAX_TEXT, ReadBack, Status,
    Transport, TransportError,
};
pub use simulated::{Held, Simulated};

/// The loader's name, as the consumer registry and the command line use it.
pub const NAME: &str = "kb";
