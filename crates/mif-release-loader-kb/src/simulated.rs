//! A stand-in for the service, held in memory, for tests.
//!
//! It is written from the Amazon Bedrock API reference, by the same reading
//! as the real transport. It is not a recording of the service and proves
//! nothing about how the service behaves; it proves that the loader keeps to
//! the limits and the rules it was written to keep.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use mif_release_loader::Env;

use crate::aws;
use crate::model::{
    Attribute, DataSource, Document, Listed, MAX_DOCUMENTS, MAX_IDENTIFIERS, MAX_REQUEST, ReadBack,
    Status, Transport, TransportError,
};

/// One document a simulated data source holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    /// The text last ingested with success. Empty when no ingestion of the
    /// document has succeeded.
    pub text: String,
    /// The metadata attributes last ingested with success.
    pub attributes: Vec<(String, Attribute)>,
    /// The ingestion status.
    pub status: Status,
}

#[derive(Debug, Default)]
struct State {
    sources: BTreeMap<DataSource, BTreeMap<String, Held>>,
    made: usize,
    down: bool,
    failing: BTreeSet<String>,
    stalling: BTreeSet<String>,
    requests: Vec<usize>,
}

impl State {
    fn source(&mut self, at: &DataSource) -> Result<&mut BTreeMap<String, Held>, TransportError> {
        if self.down {
            return Err(TransportError::new(
                "simulated: the service endpoint could not be reached",
            ));
        }
        self.sources.get_mut(at).ok_or_else(|| {
            TransportError::new(format!(
                "simulated: ResourceNotFoundException: there is no {at}"
            ))
        })
    }
}

/// A stand-in for the service: any number of knowledge base data sources,
/// each a map from document identifier to text, metadata, and status.
///
/// A clone is another handle on the same state, so a test keeps one handle
/// and gives the loader another. It enforces what the service documents: at
/// most 10 documents in an ingestion request, a request under 6 MB, and the
/// limits on text and metadata. It can be told to fail or to stall the
/// ingestion of chosen documents, and to be unreachable.
///
/// It is written from the API reference. It is not a recording of the
/// service.
#[derive(Debug, Clone, Default)]
pub struct Simulated(Arc<Mutex<State>>);

impl Simulated {
    /// A stand-in with no data source.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The state. A lock poisoned by a panic elsewhere is taken as it is:
    /// every change to the state is complete before the lock is let go.
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Makes a new, empty data source in a knowledge base of its own, and
    /// returns where it is.
    #[must_use]
    pub fn add_data_source(&self) -> DataSource {
        let mut state = self.state();
        state.made += 1;
        let at = DataSource::new(
            &format!("KB{:08}", state.made),
            &format!("DS{:08}", state.made),
        );
        state.sources.insert(at.clone(), BTreeMap::new());
        at
    }

    /// A place that names no data source of the stand-in. A request to it
    /// fails as one to a data source that does not exist.
    #[must_use]
    pub fn missing_data_source() -> DataSource {
        DataSource::new("KB00000000", "DS00000000")
    }

    /// Makes every request fail as if the service could not be reached, or
    /// stops doing so.
    pub fn set_unreachable(&self, unreachable: bool) {
        self.state().down = unreachable;
    }

    /// Makes the ingestion of each of `ids` end with the status `FAILED`,
    /// in place of whatever was set before.
    pub fn fail_ingestion_of(&self, ids: &[&str]) {
        self.state().failing = ids.iter().map(|id| (*id).to_owned()).collect();
    }

    /// Makes the ingestion of each of `ids` stay `IN_PROGRESS` for ever, in
    /// place of whatever was set before.
    pub fn stall_ingestion_of(&self, ids: &[&str]) {
        self.state().stalling = ids.iter().map(|id| (*id).to_owned()).collect();
    }

    /// Puts a document straight into a data source as indexed, as if
    /// something other than the loader had ingested it. Does nothing when
    /// the data source does not exist.
    pub fn put(&self, at: &DataSource, document: &Document) {
        if let Some(source) = self.state().sources.get_mut(at) {
            source.insert(
                document.id.clone(),
                Held {
                    text: document.text.clone(),
                    attributes: document.attributes.clone(),
                    status: Status::Indexed,
                },
            );
        }
    }

    /// Every document a data source holds, by identifier. Empty when the
    /// data source does not exist.
    #[must_use]
    pub fn documents(&self, at: &DataSource) -> BTreeMap<String, Held> {
        self.state().sources.get(at).cloned().unwrap_or_default()
    }

    /// The number of documents in each ingestion request received so far,
    /// in order, the refused ones included.
    #[must_use]
    pub fn ingestion_requests(&self) -> Vec<usize> {
        self.state().requests.clone()
    }

    /// Forgets the ingestion requests received so far.
    pub fn forget_requests(&self) {
        self.state().requests.clear();
    }
}

/// Why the service would refuse an ingestion request as a whole.
fn refusal(at: &DataSource, documents: &[Document]) -> Option<String> {
    if documents.is_empty() || documents.len() > MAX_DOCUMENTS {
        return Some(format!(
            "the request holds {} documents, not 1 to {MAX_DOCUMENTS}",
            documents.len()
        ));
    }
    if let Some((document, why)) = documents
        .iter()
        .find_map(|document| Some((document, document.beyond_limits()?)))
    {
        return Some(format!("document {}: {why}", document.id));
    }
    let size = aws::ingest_request(at, documents).to_string().len();
    (size >= MAX_REQUEST).then(|| format!("the request is {size} bytes, not under {MAX_REQUEST}"))
}

impl State {
    fn list(&mut self, at: &DataSource) -> Result<Vec<Listed>, TransportError> {
        Ok(self
            .source(at)?
            .iter()
            .map(|(id, held)| Listed::new(id, held.status))
            .collect())
    }

    fn ingest(
        &mut self,
        at: &DataSource,
        documents: &[Document],
    ) -> Result<Vec<Listed>, TransportError> {
        self.source(at)?;
        self.requests.push(documents.len());
        if let Some(why) = refusal(at, documents) {
            return Err(TransportError::new(format!(
                "simulated: ValidationException: {why}"
            )));
        }
        for document in documents {
            let status = if self.failing.contains(&document.id) {
                Status::Failed
            } else if self.stalling.contains(&document.id) {
                Status::InProgress
            } else {
                Status::Indexed
            };
            let held = self
                .source(at)?
                .entry(document.id.clone())
                .or_insert_with(|| Held {
                    text: String::new(),
                    attributes: Vec::new(),
                    status,
                });
            held.status = status;
            // A failed ingestion leaves what was indexed before as it was.
            if status != Status::Failed {
                held.text.clone_from(&document.text);
                held.attributes.clone_from(&document.attributes);
            }
        }
        // The service answers 202 before it has indexed anything.
        Ok(documents
            .iter()
            .map(|document| Listed::new(&document.id, Status::Starting))
            .collect())
    }

    fn status(&mut self, at: &DataSource, ids: &[String]) -> Result<Vec<Listed>, TransportError> {
        let source = self.source(at)?;
        if ids.is_empty() || ids.len() > MAX_IDENTIFIERS {
            return Err(TransportError::new(format!(
                "simulated: ValidationException: the request names {} documents, not 1 to {MAX_IDENTIFIERS}",
                ids.len()
            )));
        }
        Ok(ids
            .iter()
            .map(|id| {
                Listed::new(
                    id,
                    source.get(id).map_or(Status::NotFound, |held| held.status),
                )
            })
            .collect())
    }

    fn read_back(
        &mut self,
        at: &DataSource,
        keys: &[String],
    ) -> Result<BTreeMap<String, ReadBack>, TransportError> {
        let source = self.source(at)?;
        let mut found = BTreeMap::new();
        // Retrieval returns what is indexed, and the filter matches on the
        // `key` attribute, not on the document identifier.
        for held in source.values().filter(|held| held.status.is_indexed()) {
            let text = |name: &str| {
                held.attributes
                    .iter()
                    .find(|(held, _)| held == name)
                    .and_then(|(_, value)| value.as_text())
                    .map(str::to_owned)
            };
            let Some(key) = text("key").filter(|key| keys.contains(key)) else {
                continue;
            };
            found.insert(
                key,
                ReadBack {
                    release: text("release"),
                    sha256: text("sha256"),
                    status: text("status"),
                },
            );
        }
        Ok(found)
    }
}

impl Transport for Simulated {
    fn list(&self, at: &DataSource, _: &Env) -> Result<Vec<Listed>, TransportError> {
        self.state().list(at)
    }

    fn ingest(
        &self,
        at: &DataSource,
        _: &Env,
        documents: &[Document],
    ) -> Result<Vec<Listed>, TransportError> {
        self.state().ingest(at, documents)
    }

    fn status(
        &self,
        at: &DataSource,
        _: &Env,
        ids: &[String],
    ) -> Result<Vec<Listed>, TransportError> {
        self.state().status(at, ids)
    }

    fn read_back(
        &self,
        at: &DataSource,
        _: &Env,
        keys: &[String],
    ) -> Result<BTreeMap<String, ReadBack>, TransportError> {
        self.state().read_back(at, keys)
    }
}
