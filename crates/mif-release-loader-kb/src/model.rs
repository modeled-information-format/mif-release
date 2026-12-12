//! The loader's own plain types, and the one trait through which it touches
//! the service.
//!
//! Nothing here is the JSON of the service. The real transport
//! ([`crate::AwsCli`]) turns these types into requests and back; the
//! stand-in ([`crate::Simulated`]) holds them in memory.

use std::collections::BTreeMap;
use std::fmt;

use mif_release_loader::Env;
use serde_json::{Number, Value};

/// The most documents one ingestion request may carry.
///
/// Source: the API reference, `API_agent_IngestKnowledgeBaseDocuments.html`,
/// "Array Members: Minimum number of 1 item. Maximum number of 10 items."
/// The user guide and the quotas page say 25; decision record 0008 settles
/// on 10.
pub const MAX_DOCUMENTS: usize = 10;

/// The most identifiers one status request may name.
///
/// Source: `API_agent_GetKnowledgeBaseDocuments.html`, "Maximum number of 10
/// items."
pub const MAX_IDENTIFIERS: usize = 10;

/// The greatest length of a document's inline text.
///
/// Source: `API_agent_TextContentDoc.html`, "Maximum length of 5242880". The
/// page does not state the unit. The loader counts bytes, which is within
/// the limit whether the service counts bytes or characters.
pub const MAX_TEXT: usize = 5_242_880;

/// The size one ingestion request must stay under, in bytes.
///
/// Source: the quotas page, "Total payload size per
/// `IngestKnowledgeBaseDocuments` request: 6 MB". The page does not say
/// whether a megabyte is 1000000 or 1048576 bytes; this is the smaller.
pub const MAX_REQUEST: usize = 6_000_000;

/// The most keys one read-back request may ask for.
///
/// Source: `API_agent-runtime_ManagedSearchConfiguration.html`,
/// `numberOfResults` "Maximum value of 100".
pub const MAX_READ_BACK: usize = 100;

/// The most metadata attributes a document may carry.
///
/// Source: `API_agent_DocumentMetadata.html`, `inlineAttributes` 1 to 50.
pub const MAX_ATTRIBUTES: usize = 50;

/// The greatest length of an attribute's name, in characters.
///
/// Source: `API_agent_MetadataAttribute.html`.
pub const MAX_ATTRIBUTE_NAME: usize = 200;

/// The greatest length of a string value, or of a string in a list, in
/// characters.
///
/// Source: `API_agent_MetadataAttributeValue.html`.
pub const MAX_STRING: usize = 2048;

/// The most strings a list value may hold.
///
/// Source: `API_agent_MetadataAttributeValue.html`.
pub const MAX_LIST: usize = 10;

/// One data source of one knowledge base: where the documents go.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct DataSource {
    /// The knowledge base's identifier.
    pub knowledge_base_id: String,
    /// The data source's identifier.
    pub data_source_id: String,
}

impl DataSource {
    /// The data source `data_source_id` of the knowledge base
    /// `knowledge_base_id`.
    #[must_use]
    pub fn new(knowledge_base_id: &str, data_source_id: &str) -> Self {
        Self {
            knowledge_base_id: knowledge_base_id.to_owned(),
            data_source_id: data_source_id.to_owned(),
        }
    }
}

impl fmt::Display for DataSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "knowledge base {}, data source {}",
            self.knowledge_base_id, self.data_source_id
        )
    }
}

/// The ingestion status of a document, as
/// `API_agent_KnowledgeBaseDocumentDetail.html` lists them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Status {
    /// The ingestion job that holds the document was submitted.
    Starting,
    /// The document waits to be ingested.
    Pending,
    /// The document is being ingested.
    InProgress,
    /// The document was indexed.
    Indexed,
    /// The document was indexed in part.
    PartiallyIndexed,
    /// Metadata for an existing document was indexed in part.
    MetadataPartiallyIndexed,
    /// A metadata update for an existing document failed.
    MetadataUpdateFailed,
    /// The document failed to be ingested.
    Failed,
    /// The document was not found.
    NotFound,
    /// The document was ignored during ingestion.
    Ignored,
    /// A delete job that holds the document was submitted. This loader
    /// never submits one.
    Deleting,
    /// The document is being deleted. This loader never asks for that.
    DeleteInProgress,
}

impl Status {
    /// Every status, with the service's word for it.
    const WORDS: [(Self, &'static str); 12] = [
        (Self::Starting, "STARTING"),
        (Self::Pending, "PENDING"),
        (Self::InProgress, "IN_PROGRESS"),
        (Self::Indexed, "INDEXED"),
        (Self::PartiallyIndexed, "PARTIALLY_INDEXED"),
        (Self::MetadataPartiallyIndexed, "METADATA_PARTIALLY_INDEXED"),
        (Self::MetadataUpdateFailed, "METADATA_UPDATE_FAILED"),
        (Self::Failed, "FAILED"),
        (Self::NotFound, "NOT_FOUND"),
        (Self::Ignored, "IGNORED"),
        (Self::Deleting, "DELETING"),
        (Self::DeleteInProgress, "DELETE_IN_PROGRESS"),
    ];

    /// The status the service writes as `word`.
    #[must_use]
    pub fn from_service(word: &str) -> Option<Self> {
        Self::WORDS
            .iter()
            .find(|(_, known)| *known == word)
            .map(|(status, _)| *status)
    }

    /// The service's word for the status.
    #[must_use]
    pub fn as_service(self) -> &'static str {
        Self::WORDS
            .iter()
            .find(|(status, _)| *status == self)
            .map_or("", |(_, word)| word)
    }

    /// True when the service is still working on the document, so that its
    /// status will change without another request.
    #[must_use]
    pub const fn is_pending(self) -> bool {
        matches!(self, Self::Starting | Self::Pending | Self::InProgress)
    }

    /// True when the document was indexed in full. Every other final status
    /// is a failure for the loader.
    #[must_use]
    pub const fn is_indexed(self) -> bool {
        matches!(self, Self::Indexed)
    }
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_service())
    }
}

/// One document as the service lists it: its identifier and its ingestion
/// status. The service lists no text and no metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    /// The custom document identifier, which is the permanent key for a
    /// document this loader sent.
    pub id: String,
    /// The ingestion status.
    pub status: Status,
    /// The service's reason for the status, where it gives one.
    pub reason: Option<String>,
}

impl Listed {
    /// A listed document with no reason.
    #[must_use]
    pub fn new(id: &str, status: Status) -> Self {
        Self {
            id: id.to_owned(),
            status,
            reason: None,
        }
    }
}

/// The value of one metadata attribute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Attribute {
    /// A string.
    Text(String),
    /// A number.
    Number(Number),
    /// A boolean.
    Flag(bool),
    /// A list of strings.
    List(Vec<String>),
}

impl Attribute {
    /// The attribute a JSON value stands for, or `None` for a value that is
    /// none of a string, a number, a boolean, or a list of strings.
    #[must_use]
    pub fn from_json(value: &Value) -> Option<Self> {
        match value {
            Value::String(text) => Some(Self::Text(text.clone())),
            Value::Number(number) => Some(Self::Number(number.clone())),
            Value::Bool(flag) => Some(Self::Flag(*flag)),
            Value::Array(items) => items
                .iter()
                .map(|item| item.as_str().map(str::to_owned))
                .collect::<Option<Vec<String>>>()
                .map(Self::List),
            Value::Null | Value::Object(_) => None,
        }
    }

    /// The value as plain JSON, as a metadata file holds it.
    #[must_use]
    pub fn to_json(&self) -> Value {
        match self {
            Self::Text(text) => Value::String(text.clone()),
            Self::Number(number) => Value::Number(number.clone()),
            Self::Flag(flag) => Value::Bool(*flag),
            Self::List(items) => Value::Array(items.iter().cloned().map(Value::String).collect()),
        }
    }

    /// The value, when it is a string.
    #[must_use]
    pub fn as_text(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            Self::Number(_) | Self::Flag(_) | Self::List(_) => None,
        }
    }
}

/// One document to ingest: the permanent key, the text, and the metadata
/// attributes in the order the release gives them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    /// The custom document identifier: the record's permanent key.
    pub id: String,
    /// The inline text.
    pub text: String,
    /// The inline metadata attributes, by name.
    pub attributes: Vec<(String, Attribute)>,
}

impl Document {
    /// The value of the attribute `name`, when it is a string.
    #[must_use]
    pub fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(held, _)| held == name)
            .and_then(|(_, value)| value.as_text())
    }

    /// What the service's documented limits on a single document forbid in
    /// this one, or `None` when it is within them all.
    ///
    /// The loader and the stand-in both use this, so the stand-in refuses
    /// exactly what the loader is written to avoid.
    #[must_use]
    pub fn beyond_limits(&self) -> Option<String> {
        if self.id.is_empty() {
            return Some("the document identifier is empty".to_owned());
        }
        if self.text.is_empty() {
            return Some("the text is empty".to_owned());
        }
        if self.text.len() > MAX_TEXT {
            return Some(format!(
                "the text is {} bytes, more than {MAX_TEXT}",
                self.text.len()
            ));
        }
        if self.attributes.is_empty() || self.attributes.len() > MAX_ATTRIBUTES {
            return Some(format!(
                "it carries {} metadata attributes, not 1 to {MAX_ATTRIBUTES}",
                self.attributes.len()
            ));
        }
        self.attributes
            .iter()
            .find_map(|(name, value)| attribute_beyond_limits(name, value))
    }
}

/// True when `text` is not 1 to `most` characters long.
fn out_of_range(text: &str, most: usize) -> bool {
    text.is_empty() || text.chars().count() > most
}

/// What the documented limits forbid in one attribute.
fn attribute_beyond_limits(name: &str, value: &Attribute) -> Option<String> {
    if out_of_range(name, MAX_ATTRIBUTE_NAME) {
        return Some(format!(
            "the name of the attribute {name:?} is not 1 to {MAX_ATTRIBUTE_NAME} characters"
        ));
    }
    match value {
        Attribute::Text(text) if out_of_range(text, MAX_STRING) => Some(format!(
            "the attribute {name} is not 1 to {MAX_STRING} characters"
        )),
        Attribute::List(items) if items.is_empty() || items.len() > MAX_LIST => Some(format!(
            "the attribute {name} holds {} strings, not 1 to {MAX_LIST}",
            items.len()
        )),
        Attribute::List(items) if items.iter().any(|item| out_of_range(item, MAX_STRING)) => Some(
            format!("a string in the attribute {name} is not 1 to {MAX_STRING} characters"),
        ),
        Attribute::Text(_) | Attribute::List(_) | Attribute::Number(_) | Attribute::Flag(_) => None,
    }
}

/// What reading a document's metadata back found: the three attributes the
/// loader compares. Each is `None` when the document does not carry it as a
/// string.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReadBack {
    /// The `release` attribute: the release version the document came from.
    pub release: Option<String>,
    /// The `sha256` attribute: the checksum of the document's text.
    pub sha256: Option<String>,
    /// The `status` attribute: the record's release status.
    pub status: Option<String>,
}

/// Why the service could not be used: it was not reached, or it refused a
/// request. The text never holds the value of an environment variable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportError(String);

impl TransportError {
    /// A failure with the text `detail`.
    pub fn new(detail: impl Into<String>) -> Self {
        Self(detail.into())
    }

    /// What happened.
    #[must_use]
    pub fn detail(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for TransportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for TransportError {}

/// The only place the service is touched.
///
/// It has four operations, none of which removes a document. The loader
/// contract forbids a loader to remove anything from its target, so this
/// trait has no operation that could.
///
/// Every operation is given the environment variables the loader was run
/// with. A transport that needs none ignores them.
pub trait Transport {
    /// Every document of the data source with its ingestion status, across
    /// every page the service returns.
    ///
    /// # Errors
    ///
    /// Returns a [`TransportError`] when the service cannot be reached or
    /// refuses.
    fn list(&self, at: &DataSource, env: &Env) -> Result<Vec<Listed>, TransportError>;

    /// Ingests one batch of documents in one request. A document whose
    /// identifier the data source already holds is overwritten. Returns the
    /// status the service gives each document at once, which is seldom a
    /// final one.
    ///
    /// # Errors
    ///
    /// Returns a [`TransportError`] when the service cannot be reached or
    /// refuses the whole request.
    fn ingest(
        &self,
        at: &DataSource,
        env: &Env,
        documents: &[Document],
    ) -> Result<Vec<Listed>, TransportError>;

    /// The ingestion status of the documents named, at most
    /// [`MAX_IDENTIFIERS`] in one call.
    ///
    /// # Errors
    ///
    /// Returns a [`TransportError`] when the service cannot be reached or
    /// refuses.
    fn status(
        &self,
        at: &DataSource,
        env: &Env,
        ids: &[String],
    ) -> Result<Vec<Listed>, TransportError>;

    /// Reads back, for each of `keys` the knowledge base can return, the
    /// three attributes the loader compares. A key that is not found is left
    /// out of the map. `keys` may be of any length; a transport splits it as
    /// the service requires.
    ///
    /// # Errors
    ///
    /// Returns a [`TransportError`] when the service cannot be reached or
    /// refuses.
    fn read_back(
        &self,
        at: &DataSource,
        env: &Env,
        keys: &[String],
    ) -> Result<BTreeMap<String, ReadBack>, TransportError>;
}
