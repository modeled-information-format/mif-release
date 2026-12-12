//! The loader itself: `describe`, `plan`, `apply`, and `drift` over a
//! [`Transport`].

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use mif_problem::{ProblemDetails, ToProblem};
use mif_release_loader::{
    Action, Description, Difference, DifferenceKind, Drift, Item, LoadError, Loader, Outcome, Plan,
    Run,
};
use serde_json::{Value, json};

use crate::NAME;
use crate::aws::{self, AwsCli};
use crate::model::{
    Attribute, DataSource, Document, Listed, MAX_DOCUMENTS, MAX_IDENTIFIERS, MAX_REQUEST, ReadBack,
    Status, Transport, TransportError,
};

/// The output of a release this loader reads.
const OUTPUT: &str = "knowledge";

/// What a metadata file's name adds to its document's.
const METADATA_SUFFIX: &str = ".metadata.json";

/// The release status that makes a record's item a retire.
const RETIRED: &str = "retired";

/// The bytes of an ingestion request that are not its documents, with room
/// to spare: the two identifiers and the punctuation around the list.
const ENVELOPE: usize = 512;

/// The three attributes read back from the target and compared.
const COMPARED: [&str; 3] = ["release", "sha256", "status"];

/// The knowledge base loader. `T` is how it reaches the service: the
/// installed `aws` command by default, or any other [`Transport`], such as
/// [`crate::Simulated`] in a test.
#[derive(Debug, Clone)]
pub struct Kb<T = AwsCli> {
    transport: T,
}

impl Default for Kb<AwsCli> {
    /// The loader over the installed `aws` command. This is the only
    /// default, so `Kb::default()` needs no type written.
    fn default() -> Self {
        Self::with(AwsCli::default())
    }
}

impl<T> Kb<T> {
    /// The loader over `transport`.
    pub const fn with(transport: T) -> Self {
        Self { transport }
    }
}

/// The configuration, read.
struct Config {
    at: DataSource,
    batch_size: usize,
    read_back: bool,
    poll_seconds: u64,
    poll_attempts: u64,
}

impl Config {
    /// Reads a configuration that [`Run::check_config`] has passed.
    fn of(config: &Value) -> Self {
        let text = |name: &str| config.get(name).and_then(Value::as_str).unwrap_or_default();
        let number =
            |name: &str, default: u64| config.get(name).and_then(Value::as_u64).unwrap_or(default);
        Self {
            at: DataSource::new(text("knowledgeBaseId"), text("dataSourceId")),
            batch_size: usize::try_from(number("batchSize", 10))
                .unwrap_or(MAX_DOCUMENTS)
                .clamp(1, MAX_DOCUMENTS),
            read_back: text("readBack") != "none",
            poll_seconds: number("pollSeconds", 2),
            poll_attempts: number("pollAttempts", 150),
        }
    }

    /// The target, as the documents name it. When the release version is
    /// not read back, every document says so here.
    fn target(&self) -> String {
        if self.read_back {
            self.at.to_string()
        } else {
            format!("{} (release version not read back)", self.at)
        }
    }
}

/// What `plan`, `apply`, and `drift` all start from: the documents the
/// release wants in the target, what the target lists, and the plan.
struct Survey {
    config: Config,
    wanted: Vec<Document>,
    listed: BTreeMap<String, Listed>,
    plan: Plan,
}

fn refused(at: &DataSource, error: &TransportError) -> LoadError {
    LoadError::target(NAME, format!("{at}: {error}"))
}

/// The document of one record, from its text file and the metadata file
/// beside it.
fn document(
    path: &str,
    bytes: &[u8],
    files: &BTreeMap<String, Vec<u8>>,
) -> Result<Document, LoadError> {
    let broken =
        |what: &str| LoadError::release(NAME, format!("the {OUTPUT} output: {path}: {what}"));
    let id = path.strip_suffix(".md").unwrap_or(path);
    let text = std::str::from_utf8(bytes).map_err(|_| broken("the document is not UTF-8 text"))?;
    let beside = files
        .get(&format!("{path}{METADATA_SUFFIX}"))
        .ok_or_else(|| broken("it has no metadata file beside it"))?;
    let metadata: Value =
        serde_json::from_slice(beside).map_err(|_| broken("its metadata file is not JSON"))?;
    let members = metadata
        .get("metadataAttributes")
        .and_then(Value::as_object)
        .ok_or_else(|| broken("its metadata file has no metadataAttributes object"))?;
    let mut attributes = Vec::with_capacity(members.len());
    for (name, value) in members {
        let value = Attribute::from_json(value).ok_or_else(|| {
            broken(&format!(
                "the attribute {name} is not a string, a number, a boolean, or a list of strings"
            ))
        })?;
        attributes.push((name.clone(), value));
    }
    let document = Document {
        id: id.to_owned(),
        text: text.to_owned(),
        attributes,
    };
    if document.attribute("key") != Some(id) {
        return Err(broken(
            "the key attribute of its metadata file is not the key in its name",
        ));
    }
    Ok(document)
}

/// The documents the target should hold for the release, sorted by key.
fn wanted(run: &Run<'_>) -> Result<Vec<Document>, LoadError> {
    let files = run.output(NAME, OUTPUT)?;
    files
        .iter()
        .filter(|(path, _)| path.strip_suffix(".md").is_some())
        .map(|(path, bytes)| document(path, bytes, &files))
        .collect()
}

/// A release version of the form the documents allow, as numbers to
/// compare.
fn version(text: &str) -> Option<(u64, u64, u64)> {
    let mut parts = text.split('.').map(|part| {
        part.parse::<u64>()
            .ok()
            .filter(|number| number.to_string() == part)
    });
    let parsed = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(parsed)
}

/// The release the target holds: the lowest version among the documents
/// read back, because a target is only as current as its oldest document.
fn target_release(read: &BTreeMap<String, ReadBack>) -> Option<String> {
    read.values()
        .filter_map(|read| read.release.as_deref())
        .filter_map(|text| Some((version(text)?, text)))
        .min()
        .map(|(_, text)| text.to_owned())
}

/// The item for one document, with an action.
fn item(document: &Document, action: Action) -> Item {
    Item::record(
        action,
        &document.id,
        document.attribute("type").unwrap_or_default(),
        document.attribute("notation").unwrap_or_default(),
    )
}

/// The item for one document the target already lists.
fn held_item(
    document: &Document,
    listed: &Listed,
    read: Option<&ReadBack>,
    config: &Config,
) -> Item {
    let item = |action| item(document, action);
    if !config.read_back {
        return item(Action::Update)
            .because("the release version cannot be read back from the target (readBack is none), so the document is sent again");
    }
    let held = [
        read.and_then(|read| read.release.as_deref()),
        read.and_then(|read| read.sha256.as_deref()),
        read.and_then(|read| read.status.as_deref()),
    ];
    let differing: Vec<String> = COMPARED
        .iter()
        .zip(held)
        .filter(|(name, held)| *held != document.attribute(name))
        .map(|(name, _)| (*name).to_owned())
        .collect();
    if !differing.contains(&"release".to_owned()) && !differing.contains(&"sha256".to_owned()) {
        return item(Action::Unchanged);
    }
    if document.attribute("status") == Some(RETIRED) && held[2] != Some(RETIRED) {
        return item(Action::Retire).because(
            "the release retires the record and the document in the target does not say so",
        );
    }
    let item = item(Action::Update).differing(differing);
    if read.is_some() {
        item
    } else {
        item.because(format!("the target lists the document with ingestion status {} and its metadata could not be read back", listed.status))
    }
}

/// Splits documents into ingestion requests: at most `batch_size` in each,
/// and each under the request size limit.
fn batches(documents: Vec<Document>, batch_size: usize) -> Vec<Vec<Document>> {
    let mut batches: Vec<Vec<Document>> = Vec::new();
    let mut size = ENVELOPE;
    for document in documents {
        let more = aws::document_size(&document) + 1;
        let fits = batches
            .last()
            .is_some_and(|batch| batch.len() < batch_size && size + more < MAX_REQUEST);
        if !fits {
            batches.push(Vec::new());
            size = ENVELOPE;
        }
        size += more;
        if let Some(batch) = batches.last_mut() {
            batch.push(document);
        }
    }
    batches
}

fn problem(id: &str, what: &str) -> ProblemDetails {
    LoadError::target(NAME, format!("document {id}: {what}")).to_problem()
}

/// The same problem for each of `ids`.
fn failed<'a>(
    ids: impl Iterator<Item = String> + 'a,
    what: &'a str,
) -> impl Iterator<Item = (String, ProblemDetails)> + 'a {
    ids.map(move |id| {
        let problem = problem(&id, what);
        (id, problem)
    })
}

impl<T: Transport> Kb<T> {
    fn survey(&self, run: &Run<'_>) -> Result<Survey, LoadError> {
        run.check_config(self)?;
        let config = Config::of(run.config);
        let wanted = wanted(run)?;
        let at = &config.at;
        let listed: BTreeMap<String, Listed> = self
            .transport
            .list(at, run.env)
            .map_err(|error| refused(at, &error))?
            .into_iter()
            .filter(|listed| listed.status != Status::NotFound)
            .map(|listed| (listed.id.clone(), listed))
            .collect();
        let held: Vec<String> = wanted
            .iter()
            .filter(|document| listed.contains_key(&document.id))
            .map(|document| document.id.clone())
            .collect();
        let read = if config.read_back && !held.is_empty() {
            self.transport
                .read_back(at, run.env, &held)
                .map_err(|error| refused(at, &error))?
        } else {
            BTreeMap::new()
        };
        let items = wanted
            .iter()
            .map(|document| {
                listed.get(&document.id).map_or_else(
                    || item(document, Action::Create),
                    |listed| held_item(document, listed, read.get(&document.id), &config),
                )
            })
            .collect();
        let plan = Plan::new(
            NAME,
            run.release,
            &config.target(),
            target_release(&read),
            items,
        );
        Ok(Survey {
            config,
            wanted,
            listed,
            plan,
        })
    }

    /// Asks once for the status of `some` of the documents sent. When the
    /// service does not answer, each of them is a failure: it was sent, and
    /// what became of it is not known.
    fn check(
        &self,
        run: &Run<'_>,
        config: &Config,
        some: &[String],
        pending: &mut BTreeMap<String, Status>,
        failures: &mut BTreeMap<String, ProblemDetails>,
    ) {
        match self.transport.status(&config.at, run.env, some) {
            Ok(listed) => note(&listed, pending, failures),
            Err(error) => {
                let what =
                    format!("it was sent, and its ingestion status could not be read: {error}");
                pending.retain(|id, _| !some.contains(id));
                failures.extend(failed(some.iter().cloned(), &what));
            },
        }
    }

    /// Asks for the status of the documents sent until each has a final
    /// one, and returns a problem for each that did not end indexed.
    fn settle(
        &self,
        run: &Run<'_>,
        config: &Config,
        mut pending: BTreeMap<String, Status>,
    ) -> BTreeMap<String, ProblemDetails> {
        let mut failures = BTreeMap::new();
        for attempt in 0..config.poll_attempts {
            // A document just sent may not be listed yet, so not found
            // counts as still under way while the loader waits.
            pending.retain(|_, status| status.is_pending() || *status == Status::NotFound);
            if pending.is_empty() {
                break;
            }
            if attempt > 0 && config.poll_seconds > 0 {
                std::thread::sleep(Duration::from_secs(config.poll_seconds));
            }
            let ids: Vec<String> = pending.keys().cloned().collect();
            for some in ids.chunks(MAX_IDENTIFIERS) {
                self.check(run, config, some, &mut pending, &mut failures);
            }
        }
        for (id, status) in pending
            .iter()
            .filter(|(_, status)| status.is_pending() || **status == Status::NotFound)
        {
            let what = format!(
                "its ingestion did not finish after {} checks; its last status was {status}",
                config.poll_attempts
            );
            failures.insert(id.clone(), problem(id, &what));
        }
        failures
    }
}

/// Takes in one answer to a status request: a document that ended indexed
/// stops being pending, and one that ended any other way becomes a failure.
fn note(
    listed: &[Listed],
    pending: &mut BTreeMap<String, Status>,
    failures: &mut BTreeMap<String, ProblemDetails>,
) {
    for document in listed {
        if !pending.contains_key(&document.id) {
            continue;
        }
        let status = document.status;
        pending.insert(document.id.clone(), status);
        if status.is_pending() || status == Status::NotFound || status.is_indexed() {
            continue;
        }
        let reason = document
            .reason
            .as_deref()
            .map(|reason| format!(": {reason}"))
            .unwrap_or_default();
        failures.insert(
            document.id.clone(),
            problem(
                &document.id,
                &format!("its ingestion ended with status {status}{reason}"),
            ),
        );
    }
}

/// The JSON Schema of the configuration file.
fn configuration() -> Value {
    let id = |what: &str| json!({ "description": what, "type": "string", "pattern": "^[0-9a-zA-Z]{10}$" });
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["knowledgeBaseId", "dataSourceId"],
        "properties": {
            "knowledgeBaseId": id("The identifier of the Amazon Bedrock managed knowledge base. The adopter creates it; the loader does not."),
            "dataSourceId": id("The identifier of the knowledge base's Custom data source, which the documents are ingested into. The adopter creates it."),
            "batchSize": {
                "description": "The most documents sent in one ingestion request.",
                "type": "integer", "minimum": 1, "maximum": MAX_DOCUMENTS, "default": 10
            },
            "readBack": {
                "description": "How the release version and checksum of each document are read back: retrieve, through the retrieval API with a metadata filter; or none, where plan then sends every document again and drift reports presence only.",
                "enum": ["retrieve", "none"], "default": "retrieve"
            },
            "pollSeconds": {
                "description": "The seconds to wait between two checks of the ingestion status of the documents sent.",
                "type": "integer", "minimum": 0, "maximum": 3600, "default": 2
            },
            "pollAttempts": {
                "description": "The most checks of the ingestion status before a document still under way is reported as failed.",
                "type": "integer", "minimum": 1, "maximum": 100_000, "default": 150
            }
        }
    })
}

impl<T: Transport> Loader for Kb<T> {
    fn describe(&self) -> Description {
        let description = Description::new(
            NAME,
            env!("CARGO_PKG_VERSION"),
            "Ingests one document for each record of a release into a Custom data source of an Amazon Bedrock managed knowledge base, by direct ingestion.",
            &[OUTPUT],
            configuration(),
            "The release metadata attribute of every document",
        );
        aws::variables()
            .into_iter()
            .fold(description, Description::with_variable)
    }

    fn plan(&self, run: &Run<'_>) -> Result<Plan, LoadError> {
        Ok(self.survey(run)?.plan)
    }

    fn apply(&self, run: &Run<'_>) -> Result<Outcome, LoadError> {
        let Survey {
            config,
            wanted,
            plan,
            ..
        } = self.survey(run)?;
        let changed: BTreeSet<&str> = plan.changes().map(|item| item.id.as_str()).collect();
        let mut failures = BTreeMap::new();
        let mut sendable = Vec::new();
        for document in wanted
            .into_iter()
            .filter(|document| changed.contains(document.id.as_str()))
        {
            let too_large = (aws::document_size(&document) + ENVELOPE >= MAX_REQUEST)
                .then(|| format!("it alone makes a request of {MAX_REQUEST} bytes or more"));
            match document.beyond_limits().or(too_large) {
                Some(why) => drop(failures.insert(
                    document.id.clone(),
                    problem(&document.id, &format!("it was not sent: {why}")),
                )),
                None => sendable.push(document),
            }
        }
        let mut pending = BTreeMap::new();
        let mut skipped = Vec::new();
        let mut rejected = false;
        for batch in batches(sendable, config.batch_size) {
            let ids = batch.iter().map(|document| document.id.clone());
            if rejected {
                skipped.extend(ids);
                continue;
            }
            match self.transport.ingest(&config.at, run.env, &batch) {
                Ok(listed) => {
                    pending.extend(ids.map(|id| (id, Status::Starting)));
                    note(&listed, &mut pending, &mut failures);
                },
                Err(error) => {
                    rejected = true;
                    let what = format!("the service refused the request that carried it: {error}");
                    failures.extend(failed(ids, &what));
                },
            }
        }
        failures.extend(self.settle(run, &config, pending));
        Ok(Outcome::of(&plan, failures, &skipped))
    }

    fn drift(&self, run: &Run<'_>) -> Result<Drift, LoadError> {
        let Survey {
            config,
            wanted,
            listed,
            plan,
        } = self.survey(run)?;
        let known: BTreeSet<&str> = wanted.iter().map(|document| document.id.as_str()).collect();
        // A document the release does not hold is reported and left alone.
        let unexpected = listed
            .keys()
            .filter(|id| !known.contains(id.as_str()))
            .map(|id| {
                Difference::new(DifferenceKind::Unexpected, id)
                    .detail("the data source holds a document that is not a record of the release")
            })
            .collect();
        if config.read_back {
            return Ok(Drift::of_plan(&plan, run.release).with(unexpected));
        }
        // Without a read-back only presence is known: a document the
        // target lacks is missing, and one it holds is not compared.
        let absent = plan
            .items
            .iter()
            .filter(|item| item.action == Action::Create)
            .cloned()
            .collect();
        let presence = Plan::new(NAME, run.release, &plan.target, None, absent);
        Ok(Drift::of_plan(&presence, run.release).with(unexpected))
    }
}
