//! The loader contract, held to the `retrieval-index` loader.
// Helper functions in an integration test are outside the test-only
// exemptions of clippy.toml, which cover `#[test]` functions alone.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use mif_ontology::CalibrationConfig;
use mif_release_core::release::Release;
use mif_release_loader::kit::{self, Harness, Kit, Target};
use mif_release_loader::{Action, Env, LoadError, Loader, Plan, Run};
use mif_release_loader_retrieval_index::{INDEX_ITEM, LocalFile, RetrievalIndex, Transport};
use mif_retrieval_core::{DocMeta, Instant};
use mif_retrieval_models::{Embedder, ModelError, ModelId};
use mif_retrieval_store::{DocRows, Index};
use serde_json::{Value, json};

/// The record that the later of the two releases retires.
const RETIRED: &str = "70bb9b0e-095f-53b8-befc-6769dfe7bcf9";

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

/// An embedder that needs no files: it counts words, and the texts it was
/// given.
struct Counting {
    id: ModelId,
    embedded: Arc<AtomicUsize>,
}

impl Embedder for Counting {
    fn id(&self) -> &ModelId {
        &self.id
    }
    fn dims(&self) -> usize {
        4
    }
    fn count_tokens(&self, text: &str) -> usize {
        text.split_whitespace().count()
    }
    fn embed_passages(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, ModelError> {
        self.embedded.fetch_add(texts.len(), Ordering::Relaxed);
        texts.iter().map(|text| self.embed_query(text)).collect()
    }
    fn embed_query(&self, text: &str) -> Result<Vec<f32>, ModelError> {
        let mut vector = [1.0_f32; 4];
        for (i, byte) in text.bytes().enumerate() {
            vector[i % 4] = vector[i % 4].mul_add(1.01, f32::from(byte)) % 251.0;
        }
        Ok(vector.to_vec())
    }
}

/// Files on this machine as they are, and a stand-in for the embedding model.
#[derive(Default)]
struct Bench {
    embedded: Arc<AtomicUsize>,
}

impl Transport for Bench {
    fn open(&self, path: &Path) -> Result<Option<Index>, LoadError> {
        LocalFile.open(path)
    }
    fn create(&self, path: &Path) -> Result<Index, LoadError> {
        LocalFile.create(path)
    }
    fn embedder(
        &self,
        _: Option<&Path>,
    ) -> Result<(Box<dyn Embedder>, CalibrationConfig), LoadError> {
        let embedder = Counting {
            id: ModelId {
                repository: "stand-in".to_owned(),
                revision: "1".to_owned(),
            },
            embedded: Arc::clone(&self.embedded),
        };
        Ok((Box::new(embedder), CalibrationConfig::default()))
    }
}

/// The loader, and what it has in its target.
#[derive(Default)]
struct Files {
    loader: RetrievalIndex<Bench>,
}

fn file(target: &Target) -> PathBuf {
    PathBuf::from(target.config["index"].as_str().unwrap())
}

/// Everything the index at `target` holds of each document.
fn rows(target: &Target) -> Vec<DocRows> {
    let mut index = Index::open(&file(target)).unwrap();
    let writer = index.writer().unwrap();
    let documents = writer.documents().unwrap();
    documents
        .iter()
        .map(|(_, id)| writer.rows(id).unwrap().unwrap())
        .collect()
}

/// The permanent key of a document, which is what its URN ends in.
fn key(meta: &DocMeta) -> String {
    meta.id.to_string().replace("urn:mif:", "")
}

fn meta(target: &Target, record: &str) -> DocMeta {
    let found = rows(target).into_iter().map(|rows| rows.meta);
    found.into_iter().find(|meta| key(meta) == record).unwrap()
}

impl Harness for Files {
    fn loader(&self) -> &dyn Loader {
        &self.loader
    }

    fn fresh(&self) -> Result<Target, String> {
        let file = kit::scratch("retrieval-index")?.join("made/index.db");
        Ok(Target {
            config: json!({ "index": file }),
            env: Env::new(),
        })
    }

    fn held(&self, target: &Target) -> Result<BTreeSet<String>, String> {
        if !file(target).exists() {
            return Ok(BTreeSet::new());
        }
        let index = Index::open(&file(target)).map_err(|error| error.to_string())?;
        let release = index.index_meta().map_err(|error| error.to_string())?;
        let mut held: BTreeSet<String> = rows(target).iter().map(|rows| key(&rows.meta)).collect();
        held.extend(release.release_version.map(|_| INDEX_ITEM.to_owned()));
        Ok(held)
    }

    fn written(&self, target: &Target) -> Result<Vec<Vec<u8>>, String> {
        let folder = file(target).parent().unwrap().to_owned();
        Ok(kit::files_under(&folder)?.into_values().collect())
    }

    fn unreachable(&self) -> Option<Target> {
        // No index can be made under a path that is a file.
        let file = kit::scratch("retrieval-index-blocked").ok()?.join("a-file");
        std::fs::write(&file, "in the way").ok()?;
        Some(Target {
            config: json!({ "index": file.join("index.db") }),
            env: Env::new(),
        })
    }
}

const fn run<'a>(release: &'a Release, target: &'a Target) -> Run<'a> {
    Run {
        release,
        config: &target.config,
        env: &target.env,
    }
}

fn action(plan: &Plan, id: &str) -> Action {
    plan.items.iter().find(|item| item.id == id).unwrap().action
}

/// A release that holds `graph` in place of its own graph output.
fn with_graph(release: &Release, graph: &Value) -> Release {
    let mut release = release.clone();
    let bytes = graph.to_string().into_bytes();
    release
        .files
        .insert("graph/records.jsonld".to_owned(), bytes);
    release
}

#[test]
fn interface_loader_contract_the_retrieval_index_loader_passes_the_kit() {
    let (first, second) = kit::fixture_releases(&repo()).unwrap();
    let kit = Kit {
        first: &first,
        second: &second,
    };
    let results = kit::run(&Files::default(), &kit);
    let failures: Vec<String> = results
        .iter()
        .filter(|result| !result.ok)
        .map(|result| format!("rule {}: {}", result.rule, result.detail))
        .collect();
    assert!(
        failures.is_empty(),
        "interface loader-contract 0.1.0: the retrieval-index loader does not meet the contract:\n{}",
        failures.join("\n")
    );
}

#[test]
fn a_retired_record_stays_and_no_longer_holds_from_the_date_of_the_release() {
    let (first, second) = kit::fixture_releases(&repo()).unwrap();
    let files = Files::default();
    let target = files.fresh().unwrap();
    files.loader.apply(&run(&first, &target)).unwrap();
    assert_eq!(meta(&target, RETIRED).valid_until, None);

    let plan = files.loader.plan(&run(&second, &target)).unwrap();
    assert_eq!(action(&plan, RETIRED), Action::Retire);
    files.loader.apply(&run(&second, &target)).unwrap();
    let date = second.manifest["release"]["date"].as_str().unwrap();
    let retired = meta(&target, RETIRED);
    assert_eq!(retired.valid_until, Some(Instant::parse(date).unwrap()));
    assert_eq!(retired.release.as_deref(), Some(second.version()));
}

#[test]
fn only_what_changed_goes_through_the_model() {
    let (first, second) = kit::fixture_releases(&repo()).unwrap();
    let bench = Bench::default();
    let embedded = Arc::clone(&bench.embedded);
    let loader = RetrievalIndex::with(bench);
    let target = Files::default().fresh().unwrap();

    loader.plan(&run(&first, &target)).unwrap();
    assert_eq!(
        embedded.load(Ordering::Relaxed),
        0,
        "planning needs no vectors"
    );
    loader.apply(&run(&first, &target)).unwrap();
    let all = embedded.swap(0, Ordering::Relaxed);
    let plan = loader.plan(&run(&second, &target)).unwrap();
    assert!(
        plan.items
            .iter()
            .any(|item| item.action == Action::Unchanged)
    );
    loader.apply(&run(&second, &target)).unwrap();
    let changed = embedded.load(Ordering::Relaxed);
    assert!(changed > 0 && changed < all, "{changed} of {all}");

    // A record that did not change stays as the release that last did left it.
    let same = plan
        .items
        .iter()
        .find(|i| i.action == Action::Unchanged && i.key.is_some());
    let same = meta(&target, &same.unwrap().id);
    assert_eq!(same.release.as_deref(), Some(first.version()));
}

#[test]
fn other_scope_rules_are_a_change() {
    let (first, _) = kit::fixture_releases(&repo()).unwrap();
    let files = Files::default();
    let mut target = files.fresh().unwrap();
    files.loader.apply(&run(&first, &target)).unwrap();

    let scopes = file(&target).with_file_name("scopes.toml");
    std::fs::write(&scopes, "default = \"local/board\"\n").unwrap();
    target.config["scopes"] = json!(scopes);
    assert!(!files.loader.drift(&run(&first, &target)).unwrap().in_sync);
    files.loader.apply(&run(&first, &target)).unwrap();
    let scope = |rows: &DocRows| rows.meta.acl_scope.to_string();
    assert!(
        rows(&target)
            .iter()
            .all(|rows| scope(rows) == "local/board")
    );
    assert!(files.loader.drift(&run(&first, &target)).unwrap().in_sync);

    // Rules that are not there must not count as none.
    target.config["scopes"] = json!(scopes.with_file_name("missing.toml"));
    assert!(files.loader.plan(&run(&first, &target)).is_err());
}

#[test]
fn drift_reports_what_the_release_does_not_hold_and_apply_leaves_it() {
    let (first, second) = kit::fixture_releases(&repo()).unwrap();
    let files = Files::default();
    let target = files.fresh().unwrap();
    files.loader.apply(&run(&second, &target)).unwrap();
    let held = files.held(&target).unwrap();
    let drift = files
        .loader
        .drift(&run(&first, &target))
        .unwrap()
        .to_value();
    let unexpected: Vec<&Value> = drift["differences"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|difference| difference["kind"] == "unexpected")
        .collect();
    assert!(!unexpected.is_empty());
    let known = |difference: &&Value| held.contains(difference["id"].as_str().unwrap());
    assert!(unexpected.iter().all(known));
    files.loader.apply(&run(&first, &target)).unwrap();
    assert_eq!(files.held(&target).unwrap(), held);
}

#[test]
fn a_release_without_source_paths_or_with_a_damaged_record_is_refused_whole() {
    let (first, _) = kit::fixture_releases(&repo()).unwrap();
    let files = Files::default();
    let target = files.fresh().unwrap();
    let graph = first.json("graph/records.jsonld").unwrap();
    let mut without = graph.clone();
    without.as_object_mut().unwrap().remove("sources");
    let mut damaged = graph;
    damaged["@graph"][0]
        .as_object_mut()
        .unwrap()
        .remove("created");
    for graph in [without, damaged] {
        let release = with_graph(&first, &graph);
        assert!(files.loader.apply(&run(&release, &target)).is_err());
    }
    assert!(files.held(&target).unwrap().is_empty());
}
