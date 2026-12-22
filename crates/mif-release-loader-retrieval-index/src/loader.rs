//! The four verbs of the loader.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use globset::GlobSet;
use mif_ontology::CalibrationConfig;
use mif_release_loader::{
    Action, Description, Difference, DifferenceKind, Drift, Item, LoadError, Loader, Outcome, Plan,
    Run, Variable,
};
use mif_retrieval_core::{DocId, Instant};
use mif_retrieval_ingest::{
    Batch, Build, Change, Document, Extractor, Indexer, IngestError, Reader,
};
use mif_retrieval_models::Embedder;
use mif_retrieval_store::{Index, StoreError};

use crate::config::{Config, schema};
use crate::records::Records;
use crate::{INDEX_ITEM, LocalFile, NAME, Transport};

/// The loader, over the machine that `T` stands for.
#[derive(Debug, Clone, Default)]
pub struct RetrievalIndex<T = LocalFile> {
    transport: T,
}

impl<T: Transport> RetrievalIndex<T> {
    /// The loader over `transport`.
    pub const fn with(transport: T) -> Self {
        Self { transport }
    }
}

/// What a run works with, and what it found.
struct Prepared {
    config: Config,
    documents: Vec<Document>,
    embedder: Box<dyn Embedder>,
    calibration: CalibrationConfig,
    /// The index, unless there is none yet.
    index: Option<Index>,
    /// The documents in it that the release does not hold.
    others: Vec<(DocId, String)>,
    plan: Plan,
}

/// A document the index holds: its path, and when it stops holding.
type Held = BTreeMap<DocId, (String, Option<Instant>)>;

fn refused(error: &StoreError) -> LoadError {
    LoadError::target(NAME, error.to_string())
}

/// A release that cannot be loaded, or an index that cannot take it.
fn failed(error: &IngestError) -> LoadError {
    match error {
        IngestError::NotLoaded { .. } => LoadError::release(NAME, error.to_string()),
        IngestError::BundleConfig { .. } | IngestError::Ontology(_) => {
            LoadError::configuration(NAME, error.to_string())
        },
        // A path that another document of the index has, or the index itself.
        _ => LoadError::target(NAME, error.to_string()),
    }
}

fn batch<'a>(config: &'a Config, documents: &'a [Document], run: &'a Run<'_>) -> Batch<'a> {
    Batch {
        documents,
        definitions: config.definitions(),
        source_commit: run.release.manifest["release"]["sourceCommit"].as_str(),
    }
}

fn indexer<'a>(
    config: &Config,
    embedder: &'a dyn Embedder,
    calibration: &CalibrationConfig,
    run: &Run<'_>,
) -> Indexer<'a> {
    Indexer {
        reader: Reader {
            personal_data: config.personal_data,
        },
        extractor: Extractor {
            scopes: config.scopes.clone(),
            ontologies: config.ontologies.clone(),
            release: Some(run.release.version().to_owned()),
            indexed_at: Instant::now(),
        },
        embedder,
        ignore: GlobSet::empty(),
        calibration: calibration.clone(),
    }
}

/// The permanent key of a document.
fn key(id: &DocId) -> String {
    id.to_string().replace("urn:mif:", "")
}

/// What the index holds, and the release it was last loaded from.
fn held(index: &mut Index) -> Result<(Held, Option<String>), StoreError> {
    let writer = index.writer()?;
    let mut held = Held::new();
    for (path, id) in writer.documents()? {
        let until = writer.rows(&id)?.and_then(|rows| rows.meta.valid_until);
        held.insert(id, (path, until));
    }
    Ok((held, writer.index_meta()?.release_version))
}

impl<T: Transport> RetrievalIndex<T> {
    /// Works out what the release changes, and changes nothing.
    fn prepare(&self, run: &Run<'_>) -> Result<Prepared, LoadError> {
        run.check_config(self)?;
        let config = Config::of(run)?;
        let records = Records::of(run)?;
        let mut index = self.transport.open(&config.index)?;
        let (embedder, calibration) = self.transport.embedder(config.models.as_deref())?;
        let (before, release) = match &mut index {
            Some(index) => held(index).map_err(|error| refused(&error))?,
            None => (Held::new(), None),
        };
        let (documents, entries): (Vec<_>, Vec<_>) = records.all.into_iter().unzip();
        let mut empty = None;
        let against = match &mut index {
            Some(index) => index,
            None => {
                empty.insert(Index::open(Path::new(":memory:")).map_err(|error| refused(&error))?)
            },
        };
        let build = indexer(&config, embedder.as_ref(), &calibration, run)
            .try_load(batch(&config, &documents, run), against)
            .map_err(|error| failed(&error))?;
        let mut items = Vec::with_capacity(entries.len() + 1);
        let mut in_release = BTreeSet::new();
        for record in &entries {
            let id: DocId = record.key.parse().map_err(|_| {
                LoadError::release(NAME, format!("{} is not a permanent key", record.key))
            })?;
            let ends = before.get(&id).map(|(_, until)| *until);
            let retired = record.status == mif_release_core::profile::Status::Retired;
            let own = records.ends.get(&record.key).copied();
            let newly = retired && ends.is_some_and(|until| not_yet(until, own, records.date));
            let action = match build.changes.get(&id) {
                Some(Change::Unchanged) => Action::Unchanged,
                Some(Change::Updated) if newly => Action::Retire,
                Some(Change::Updated) => Action::Update,
                Some(Change::Added) | None => Action::Create,
            };
            let item = Item::record(action, &record.key, &record.entity_type, &record.notation);
            items.push(match action {
                Action::Retire => item.because("the release marks the record retired"),
                Action::Update => {
                    item.because("the index does not hold the record as the release has it")
                },
                _ => item,
            });
            in_release.insert(id);
        }
        items.push(whole(
            &build,
            &in_release,
            release.is_some() || !before.is_empty(),
        ));
        let target = config.index.display().to_string();
        let plan = Plan::new(NAME, run.release, &target, release, items);
        let others = before
            .into_iter()
            .filter(|(id, _)| !in_release.contains(id));
        Ok(Prepared {
            others: others.map(|(id, (path, _))| (id, path)).collect(),
            config,
            documents,
            embedder,
            calibration,
            index,
            plan,
        })
    }
}

/// Whether an index that says a record ends at `until` may not know that it is
/// retired, which the release of `date` says it is. `own` is the end that the
/// record itself states: an index that has it says nothing of a retirement.
fn not_yet(until: Option<Instant>, own: Option<Instant>, date: Instant) -> bool {
    until.is_none_or(|until| until > date || own == Some(until))
}

/// The item for the index as a whole.
fn whole(build: &Build, in_release: &BTreeSet<DocId>, exists: bool) -> Item {
    let others = build
        .changes
        .iter()
        .any(|(id, change)| !in_release.contains(id) && *change != Change::Unchanged);
    let (action, reason) = match (exists, build.index_changed, others) {
        (false, _, _) => return Item::path(Action::Create, INDEX_ITEM),
        (true, false, false) => return Item::path(Action::Unchanged, INDEX_ITEM),
        (true, true, _) => (
            Action::Update,
            "the index names another release, or was made with other settings",
        ),
        (true, false, true) => (
            Action::Update,
            "the index holds records of no release that the settings or the release affect",
        ),
    };
    Item::path(action, INDEX_ITEM).because(reason)
}

impl<T: Transport> Loader for RetrievalIndex<T> {
    fn describe(&self) -> Description {
        Description::new(
            NAME,
            env!("CARGO_PKG_VERSION"),
            "Brings the index that mif-retrieval searches up to date with a release.",
            &["graph"],
            schema(),
            "The release_version entry of the index",
        )
        .with_variable(Variable::plain(
            "XDG_CACHE_HOME",
            false,
            "The folder under which the files of the embedding model are kept.",
        ))
        .with_variable(Variable::plain(
            "XDG_CONFIG_HOME",
            false,
            "The folder of mif/config.toml, whose cache_dir names another folder for them.",
        ))
        .with_variable(Variable::plain(
            mif_retrieval_models::THREADS_VARIABLE,
            false,
            "How many threads the embedding model may use.",
        ))
    }

    fn plan(&self, run: &Run<'_>) -> Result<Plan, LoadError> {
        Ok(self.prepare(run)?.plan)
    }

    fn apply(&self, run: &Run<'_>) -> Result<Outcome, LoadError> {
        let prepared = self.prepare(run)?;
        if prepared.plan.summary.changes() == 0 {
            return Ok(Outcome::done(&prepared.plan));
        }
        let mut index = match prepared.index {
            Some(index) => index,
            None => self.transport.create(&prepared.config.index)?,
        };
        // One transaction: the index holds all of the release, or none of it.
        indexer(
            &prepared.config,
            prepared.embedder.as_ref(),
            &prepared.calibration,
            run,
        )
        .load(
            batch(&prepared.config, &prepared.documents, run),
            &mut index,
        )
        .map_err(|error| failed(&error))?;
        Ok(Outcome::done(&prepared.plan))
    }

    fn drift(&self, run: &Run<'_>) -> Result<Drift, LoadError> {
        let prepared = self.prepare(run)?;
        let unexpected = prepared.others.iter().map(|(id, path)| {
            let key = key(id);
            Difference::new(DifferenceKind::Unexpected, &key)
                .key(&key)
                .detail(format!(
                    "the index holds {path}, which the release does not"
                ))
        });
        Ok(Drift::of_plan(&prepared.plan, run.release).with(unexpected.collect()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_that_had_ended_by_itself_is_still_to_be_retired() {
        let day = |text: &str| Instant::parse(text).unwrap();
        let (own, date) = (day("2026-01-01"), day("2026-06-01"));
        assert!(not_yet(None, None, date));
        assert!(not_yet(Some(day("2027-01-01")), None, date));
        assert!(not_yet(Some(own), Some(own), date));
        // It was retired by an earlier release, or by this one.
        assert!(!not_yet(Some(day("2026-03-01")), None, date));
        assert!(!not_yet(Some(date), Some(day("2027-01-01")), date));
    }
}
