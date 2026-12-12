//! The loader contract, held to the knowledge base loader over the
//! simulated service, and the loader's own behaviour.
// Helper functions in an integration test are outside the test-only
// exemptions of clippy.toml, which cover `#[test]` functions alone.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use mif_problem::ToProblem;
use mif_release_core::index::{Index, IndexRecord};
use mif_release_core::profile::Status as ReleaseStatus;
use mif_release_core::release::Release;
use mif_release_loader::kit::{self, Harness, Kit, Target};
use mif_release_loader::{Action, Env, Loader, Outcome, Run};
use mif_release_loader_kb::{
    Attribute, DataSource, Document, Kb, MAX_TEXT, Simulated, Status, Transport,
};
use serde_json::{Value, json};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn releases() -> (Release, Release) {
    kit::fixture_releases(&repo()).unwrap()
}

/// One simulated service, and the loader that reaches it. Each target is a
/// data source of its own in the service, named by the configuration.
struct Service {
    service: Simulated,
    loader: Kb<Simulated>,
}

impl Service {
    fn new() -> Self {
        let service = Simulated::new();
        Self {
            loader: Kb::with(service.clone()),
            service,
        }
    }

    /// A new, empty data source, and the configuration that names it with
    /// `more` fields added.
    fn target(&self, more: &Value) -> (DataSource, Target) {
        let at = self.service.add_data_source();
        let mut config = config(&at);
        config
            .as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        (
            at,
            Target {
                config,
                env: Env::new(),
            },
        )
    }

    const fn run<'a>(release: &'a Release, target: &'a Target) -> Run<'a> {
        Run {
            release,
            config: &target.config,
            env: &target.env,
        }
    }

    fn apply(&self, release: &Release, target: &Target) -> Outcome {
        self.loader.apply(&Self::run(release, target)).unwrap()
    }

    fn drift(&self, release: &Release, target: &Target) -> Value {
        self.loader
            .drift(&Self::run(release, target))
            .unwrap()
            .to_value()
    }
}

/// The configuration for a data source. No wait between status checks: the
/// simulated service finishes at once.
fn config(at: &DataSource) -> Value {
    json!({ "knowledgeBaseId": at.knowledge_base_id, "dataSourceId": at.data_source_id, "pollSeconds": 0 })
}

fn place(target: &Target) -> DataSource {
    DataSource::new(
        target.config["knowledgeBaseId"].as_str().unwrap(),
        target.config["dataSourceId"].as_str().unwrap(),
    )
}

impl Harness for Service {
    fn loader(&self) -> &dyn Loader {
        &self.loader
    }

    fn fresh(&self) -> Result<Target, String> {
        Ok(self.target(&json!({})).1)
    }

    fn held(&self, target: &Target) -> Result<BTreeSet<String>, String> {
        Ok(self.service.documents(&place(target)).into_keys().collect())
    }

    fn written(&self, target: &Target) -> Result<Vec<Vec<u8>>, String> {
        let mut written = Vec::new();
        for held in self.service.documents(&place(target)).into_values() {
            let metadata: serde_json::Map<String, Value> = held
                .attributes
                .iter()
                .map(|(name, value)| (name.clone(), value.to_json()))
                .collect();
            written.push(held.text.into_bytes());
            written.push(serde_json::to_vec(&metadata).map_err(|error| error.to_string())?);
        }
        Ok(written)
    }

    fn unreachable(&self) -> Option<Target> {
        // The service holds no such data source and refuses every request
        // to it.
        Some(Target {
            config: config(&Simulated::missing_data_source()),
            env: Env::new(),
        })
    }
}

fn status_of(service: &Simulated, at: &DataSource, key: &str) -> Option<String> {
    let held = service.documents(at).remove(key)?;
    held.attributes
        .iter()
        .find(|(name, _)| name == "status")
        .and_then(|(_, value)| value.as_text().map(str::to_owned))
}

/// A document like the loader's, for speaking to the service directly.
fn stray(id: &str) -> Document {
    Document {
        id: id.to_owned(),
        text: "A document the release does not hold.\n".to_owned(),
        attributes: vec![("origin".to_owned(), Attribute::Text("elsewhere".to_owned()))],
    }
}

#[test]
fn interface_loader_contract_the_kb_loader_passes_the_kit() {
    let (first, second) = releases();
    let results = kit::run(
        &Service::new(),
        &Kit {
            first: &first,
            second: &second,
        },
    );
    assert_eq!(results.len(), 7);
    let failures: Vec<String> = results
        .iter()
        .filter(|result| !result.ok)
        .map(|result| format!("rule {}: {}", result.rule, result.detail))
        .collect();
    assert!(
        failures.is_empty(),
        "interface loader-contract 0.1.0: the kb loader does not meet the contract:\n{}",
        failures.join("\n")
    );
}

#[test]
fn documents_are_sent_in_batches_of_the_configured_size() {
    let (first, _) = releases();
    let service = Service::new();
    assert_eq!(first.index().unwrap().records.len(), 14);

    let (_, ten) = service.target(&json!({}));
    assert!(service.apply(&first, &ten).ok);
    assert_eq!(service.service.ingestion_requests(), [10, 4]);

    service.service.forget_requests();
    let (_, three) = service.target(&json!({ "batchSize": 3 }));
    assert!(service.apply(&first, &three).ok);
    assert_eq!(service.service.ingestion_requests(), [3, 3, 3, 3, 2]);
}

#[test]
fn the_service_refuses_eleven_documents_and_the_configuration_refuses_a_batch_size_of_eleven() {
    let (first, _) = releases();
    let service = Service::new();
    let (at, _) = service.target(&json!({}));
    let eleven: Vec<Document> = (0..11)
        .map(|number| stray(&format!("document-{number}")))
        .collect();
    let refused = service
        .service
        .ingest(&at, &Env::new(), &eleven)
        .unwrap_err();
    assert!(refused.detail().contains("11 documents"), "{refused}");
    assert!(
        service.service.documents(&at).is_empty(),
        "a refused request must ingest nothing"
    );
    assert_eq!(
        service
            .service
            .ingest(&at, &Env::new(), &eleven[..10])
            .unwrap()
            .len(),
        10
    );

    let (_, target) = service.target(&json!({ "batchSize": 11 }));
    let error = service
        .loader
        .plan(&Service::run(&first, &target))
        .unwrap_err();
    assert_eq!(error.to_problem().exit_code, Some(4));
}

#[test]
fn a_request_is_split_to_stay_under_the_size_limit_and_an_oversized_document_fails_alone() {
    let (mut first, _) = releases();
    let keys: Vec<String> = first
        .index()
        .unwrap()
        .records
        .iter()
        .map(|record| record.key.clone())
        .collect();
    let mut sorted = keys;
    sorted.sort();
    // Three documents of 2.5 MB: two fit in a request, the third does not.
    for key in &sorted[..3] {
        first
            .files
            .insert(format!("knowledge/{key}.md"), vec![b'a'; 2_500_000]);
    }
    let service = Service::new();
    let (_, target) = service.target(&json!({}));
    assert!(
        service.apply(&first, &target).ok,
        "every request must be accepted by the service"
    );
    assert_eq!(service.service.ingestion_requests(), [2, 10, 2]);

    // One byte past the limit on a document's text.
    first.files.insert(
        format!("knowledge/{}.md", sorted[0]),
        vec![b'a'; MAX_TEXT + 1],
    );
    service.service.forget_requests();
    let (at, target) = service.target(&json!({}));
    let result = service.apply(&first, &target);
    assert!(!result.ok);
    let value = result.to_value();
    let failed: Vec<&str> = value["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| item["outcome"] == "failed")
        .map(|item| item["id"].as_str().unwrap())
        .collect();
    assert_eq!(failed, [sorted[0].as_str()]);
    assert!(
        value["problems"][0]["detail"]
            .as_str()
            .unwrap()
            .contains(&sorted[0])
    );
    assert_eq!(result.summary.create, 13);
    assert!(
        !service.service.documents(&at).contains_key(&sorted[0]),
        "the oversized document must not be sent"
    );
}

/// The keys of the records of `after` that `differ` from the record of the
/// same key in `before`.
fn changed(
    before: &Index,
    after: &Index,
    differ: fn(&IndexRecord, &IndexRecord) -> bool,
) -> Vec<String> {
    after
        .records
        .iter()
        .filter(|record| {
            before
                .record(&record.key)
                .is_some_and(|earlier| differ(earlier, record))
        })
        .map(|record| record.key.clone())
        .collect()
}

#[test]
fn the_second_release_updates_and_retires_by_key_and_removes_nothing() {
    let (first, second) = releases();
    let (before, after) = (first.index().unwrap(), second.index().unwrap());
    let renamed = changed(&before, &after, |earlier, later| earlier.name != later.name);
    let retired = changed(&before, &after, |earlier, later| {
        later.status == ReleaseStatus::Retired && earlier.status != ReleaseStatus::Retired
    });
    assert!(
        !renamed.is_empty() && !retired.is_empty(),
        "the fixture releases hold a renamed and a newly retired record"
    );

    let service = Service::new();
    let (at, target) = service.target(&json!({}));
    assert!(service.apply(&first, &target).ok);
    let held_before: BTreeSet<String> = service.service.documents(&at).into_keys().collect();

    let plan = service
        .loader
        .plan(&Service::run(&second, &target))
        .unwrap();
    assert_eq!(plan.target_release.as_deref(), Some(first.version()));
    let action = |key: &str| {
        plan.items
            .iter()
            .find(|item| item.id == key)
            .unwrap()
            .action
    };
    for key in &renamed {
        assert_ne!(
            action(key),
            Action::Create,
            "the renamed record {key} must be matched on its key"
        );
    }
    for key in &retired {
        assert_eq!(
            action(key),
            Action::Retire,
            "the newly retired record {key}"
        );
        assert_ne!(
            status_of(&service.service, &at, key).as_deref(),
            Some("retired")
        );
    }
    for item in plan
        .items
        .iter()
        .filter(|item| item.action == Action::Update)
    {
        assert!(
            item.attributes.contains(&"release".to_owned()),
            "an update names the attributes that differ: {item:?}"
        );
    }
    for record in after
        .records
        .iter()
        .filter(|record| before.record(&record.key).is_none())
    {
        assert_eq!(action(&record.key), Action::Create);
    }

    let result = service.apply(&second, &target);
    assert!(result.ok);
    assert_eq!(result.summary.retire, retired.len());
    let held_after = service.service.documents(&at);
    assert!(
        held_before.iter().all(|id| held_after.contains_key(id)),
        "no document may be removed"
    );
    assert_eq!(held_after.len(), after.records.len());
    for key in &retired {
        assert_eq!(
            status_of(&service.service, &at, key).as_deref(),
            Some("retired"),
            "a retired record's document stays, marked retired"
        );
        assert_eq!(held_after[key].status, Status::Indexed);
    }
    let drift = service.drift(&second, &target);
    assert_eq!(drift["inSync"], true, "{drift}");
    assert_eq!(drift["targetRelease"], second.version());
}

#[test]
fn a_failed_ingestion_is_reported_for_its_item_and_a_second_apply_retries_only_it() {
    let (first, _) = releases();
    let service = Service::new();
    let (at, target) = service.target(&json!({}));
    let key = first.index().unwrap().records[3].key.clone();
    service.service.fail_ingestion_of(&[&key]);

    let result = service.apply(&first, &target);
    assert!(!result.ok);
    let value = result.to_value();
    kit_valid(&value);
    for item in value["items"].as_array().unwrap() {
        let expected = if item["id"] == key.as_str() {
            "failed"
        } else {
            "done"
        };
        assert_eq!(item["outcome"], expected, "{item}");
    }
    assert_eq!(result.summary.create, 13);
    let problems = value["problems"].as_array().unwrap();
    assert_eq!(problems.len(), 1);
    let detail = problems[0]["detail"].as_str().unwrap();
    assert!(
        detail.contains(&key) && detail.contains("FAILED"),
        "{detail}"
    );

    // A target that holds part of a release does not claim to be in sync.
    let drift = service.drift(&first, &target);
    assert_eq!(drift["inSync"], false);

    service.service.fail_ingestion_of(&[]);
    service.service.forget_requests();
    let again = service.apply(&first, &target);
    assert!(again.ok);
    assert_eq!(
        service.service.ingestion_requests(),
        [1],
        "only the document that is not current is sent again"
    );
    assert_eq!(again.items.len(), 1);
    assert_eq!(again.items[0].id, key);
    assert_eq!(service.service.documents(&at)[&key].status, Status::Indexed);
    assert_eq!(service.drift(&first, &target)["inSync"], true);
}

fn kit_valid(document: &Value) {
    mif_release_core::schema::validate("loader-documents.schema.json", document).unwrap();
}

#[test]
fn an_ingestion_that_never_finishes_is_reported_as_failed() {
    let (first, _) = releases();
    let service = Service::new();
    let (_, target) = service.target(&json!({ "pollAttempts": 2 }));
    let key = first.index().unwrap().records[0].key.clone();
    service.service.stall_ingestion_of(&[&key]);
    let result = service.apply(&first, &target);
    assert!(!result.ok);
    assert_eq!(result.problems.len(), 1);
    let detail = &result.problems[0].detail;
    assert!(
        detail.contains(&key)
            && detail.contains("did not finish after 2 checks")
            && detail.contains("IN_PROGRESS"),
        "{detail}"
    );
}

#[test]
fn a_document_beyond_a_metadata_limit_is_held_back_and_the_service_would_refuse_it() {
    let (first, _) = releases();
    let service = Service::new();
    let (at, target) = service.target(&json!({}));
    let mut empty = stray("document-with-an-empty-attribute");
    empty.attributes[0].1 = Attribute::Text(String::new());
    let refused = service
        .service
        .ingest(&at, &Env::new(), &[empty])
        .unwrap_err();
    assert!(
        refused.detail().contains("ValidationException"),
        "{refused}"
    );

    let mut broken = first.clone();
    let key = first.index().unwrap().records[6].key.clone();
    let path = format!("knowledge/{key}.md.metadata.json");
    let mut metadata: Value = serde_json::from_slice(&broken.files[&path]).unwrap();
    metadata["metadataAttributes"]["tier"] = json!("x".repeat(2049));
    broken
        .files
        .insert(path, serde_json::to_vec(&metadata).unwrap());
    let result = service.apply(&broken, &target);
    assert!(!result.ok);
    assert_eq!(result.problems.len(), 1);
    let detail = &result.problems[0].detail;
    assert!(
        detail.contains("was not sent") && detail.contains(&key) && detail.contains("tier"),
        "{detail}"
    );
    assert_eq!(service.service.documents(&at).len(), 13);
}

#[test]
fn a_request_the_service_refuses_fails_its_items_and_skips_the_later_batches() {
    let (first, _) = releases();
    let service = Service::new();
    // An unreachable service part way through: nothing more is sent.
    let (at, target) = service.target(&json!({ "batchSize": 5 }));
    let flaky = Flaky {
        service: service.service.clone(),
        refuse_from: 1,
        sent: std::cell::Cell::new(0),
    };
    let result = Kb::with(flaky)
        .apply(&Service::run(&first, &target))
        .unwrap();
    let value = result.to_value();
    kit_valid(&value);
    let outcomes: Vec<&str> = value["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["outcome"].as_str().unwrap())
        .collect();
    assert_eq!(
        outcomes,
        [
            ["done"; 5].as_slice(),
            ["failed"; 5].as_slice(),
            ["skipped"; 4].as_slice()
        ]
        .concat()
    );
    assert_eq!(service.service.documents(&at).len(), 5);
    assert_eq!(result.problems.len(), 5);
}

/// A transport that passes everything to the simulated service, except
/// that it refuses every ingestion request from the one numbered
/// `refuse_from` on.
struct Flaky {
    service: Simulated,
    refuse_from: usize,
    sent: std::cell::Cell<usize>,
}

impl Transport for Flaky {
    fn list(
        &self,
        at: &DataSource,
        env: &Env,
    ) -> Result<Vec<mif_release_loader_kb::Listed>, mif_release_loader_kb::TransportError> {
        self.service.list(at, env)
    }

    fn ingest(
        &self,
        at: &DataSource,
        env: &Env,
        documents: &[Document],
    ) -> Result<Vec<mif_release_loader_kb::Listed>, mif_release_loader_kb::TransportError> {
        let number = self.sent.get();
        self.sent.set(number + 1);
        if number >= self.refuse_from {
            return Err(mif_release_loader_kb::TransportError::new(
                "ThrottlingException: the request was refused",
            ));
        }
        self.service.ingest(at, env, documents)
    }

    fn status(
        &self,
        at: &DataSource,
        env: &Env,
        ids: &[String],
    ) -> Result<Vec<mif_release_loader_kb::Listed>, mif_release_loader_kb::TransportError> {
        self.service.status(at, env, ids)
    }

    fn read_back(
        &self,
        at: &DataSource,
        env: &Env,
        keys: &[String],
    ) -> Result<
        std::collections::BTreeMap<String, mif_release_loader_kb::ReadBack>,
        mif_release_loader_kb::TransportError,
    > {
        self.service.read_back(at, env, keys)
    }
}

#[test]
fn drift_reports_an_unexpected_document_and_apply_leaves_it() {
    let (first, _) = releases();
    let service = Service::new();
    let (at, target) = service.target(&json!({}));
    assert!(service.apply(&first, &target).ok);
    service.service.put(&at, &stray("stray-document"));

    let drift = service.drift(&first, &target);
    kit_valid(&drift);
    assert_eq!(drift["inSync"], false);
    let differences = drift["differences"].as_array().unwrap();
    assert_eq!(differences.len(), 1);
    assert_eq!(
        (
            differences[0]["id"].as_str(),
            differences[0]["kind"].as_str()
        ),
        (Some("stray-document"), Some("unexpected"))
    );
    // The stray document carries no release, and does not change the
    // release the target is said to hold.
    assert_eq!(drift["targetRelease"], first.version());

    let result = service.apply(&first, &target);
    assert!(result.ok && result.items.is_empty());
    let held = service.service.documents(&at);
    assert_eq!(
        held["stray-document"].text,
        stray("stray-document").text,
        "apply must leave a document it does not know"
    );
    assert_eq!(held.len(), 15);
}

#[test]
fn the_target_release_is_the_lowest_version_a_document_of_the_release_carries() {
    let (first, second) = releases();
    let service = Service::new();
    let (_, target) = service.target(&json!({ "batchSize": 5 }));
    assert!(service.apply(&first, &target).ok);
    // The second release reaches the target in part: the first request is
    // taken and the rest are refused.
    let flaky = Flaky {
        service: service.service.clone(),
        refuse_from: 1,
        sent: std::cell::Cell::new(0),
    };
    assert!(
        !Kb::with(flaky)
            .apply(&Service::run(&second, &target))
            .unwrap()
            .ok
    );

    let plan = service
        .loader
        .plan(&Service::run(&second, &target))
        .unwrap();
    assert_eq!(plan.summary.unchanged, 5);
    assert_eq!(
        plan.target_release.as_deref(),
        Some(first.version()),
        "a target is only as current as its oldest document"
    );
    let drift = service.drift(&second, &target);
    assert!(
        drift["differences"]
            .as_array()
            .unwrap()
            .iter()
            .any(|difference| difference["kind"] == "version-mismatch"),
        "{drift}"
    );

    assert!(service.apply(&second, &target).ok);
    assert_eq!(
        service.drift(&second, &target)["targetRelease"],
        second.version()
    );
}

#[test]
fn a_listed_document_that_cannot_be_read_back_is_an_update_that_says_why() {
    let (first, second) = releases();
    let service = Service::new();
    let (_, target) = service.target(&json!({}));
    assert!(service.apply(&first, &target).ok);
    let key = first.index().unwrap().records[0].key.clone();
    service.service.fail_ingestion_of(&[&key]);
    assert!(!service.apply(&second, &target).ok);
    service.service.fail_ingestion_of(&[]);
    // The failed document is listed and is not returned by retrieval; the
    // others carry the second release.
    let plan = service
        .loader
        .plan(&Service::run(&second, &target))
        .unwrap();
    assert_eq!(plan.target_release.as_deref(), Some(second.version()));
    assert_eq!(plan.summary.changes(), 1);
    let item = plan.changes().next().unwrap();
    assert_eq!(item.id, key);
    assert!(
        item.reason
            .as_deref()
            .unwrap_or_default()
            .contains("FAILED"),
        "{item:?}"
    );
}

#[test]
fn with_read_back_none_plan_sends_every_document_again_and_drift_reports_presence_only() {
    let (first, _) = releases();
    let service = Service::new();
    let (at, target) = service.target(&json!({ "readBack": "none" }));

    let drift = service.drift(&first, &target);
    kit_valid(&drift);
    assert_eq!(
        drift["differences"].as_array().unwrap().len(),
        14,
        "an empty target lacks every document"
    );
    assert!(
        drift["differences"]
            .as_array()
            .unwrap()
            .iter()
            .all(|difference| difference["kind"] == "missing")
    );

    assert!(service.apply(&first, &target).ok);
    let plan = service.loader.plan(&Service::run(&first, &target)).unwrap();
    kit_valid(&plan.to_value());
    assert_eq!(plan.target_release, None);
    assert_eq!((plan.summary.update, plan.summary.changes()), (14, 14));
    assert!(plan.items.iter().all(|item| {
        item.reason
            .as_deref()
            .is_some_and(|reason| reason.contains("cannot be read back"))
    }));
    assert!(
        plan.target.ends_with("(release version not read back)"),
        "{}",
        plan.target
    );

    let drift = service.drift(&first, &target);
    kit_valid(&drift);
    assert_eq!(
        drift["inSync"], true,
        "documents that are present are not compared: {drift}"
    );
    assert_eq!(drift["targetRelease"], Value::Null);
    assert!(
        drift["target"]
            .as_str()
            .unwrap()
            .ends_with("(release version not read back)")
    );

    service.service.put(&at, &stray("stray-document"));
    let drift = service.drift(&first, &target);
    assert_eq!(drift["differences"][0]["kind"], "unexpected");

    service.service.forget_requests();
    let again = service.apply(&first, &target);
    assert!(again.ok);
    assert_eq!(
        again.summary.update, 14,
        "every document is sent again; overwriting by identifier keeps that safe"
    );
    assert_eq!(service.service.ingestion_requests(), [10, 4]);
    assert_eq!(service.service.documents(&at).len(), 15);
}

#[test]
fn an_unreachable_service_is_a_target_failure() {
    let (first, _) = releases();
    let service = Service::new();
    let (_, target) = service.target(&json!({}));
    service.service.set_unreachable(true);
    let error = service
        .loader
        .plan(&Service::run(&first, &target))
        .unwrap_err();
    let problem = error.to_problem();
    assert_eq!(problem.exit_code, Some(5));
    assert!(
        problem.detail.contains("kb") && problem.detail.contains("could not be reached"),
        "{}",
        problem.detail
    );
}

#[test]
fn the_crate_has_no_way_to_delete_a_document() {
    fn sources(dir: &Path, into: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                sources(&path, into);
            } else {
                into.push(path);
            }
        }
    }
    let mut files = Vec::new();
    sources(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    assert!(files.len() >= 4, "the crate's sources were not found");
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap().to_lowercase();
        for name in [
            "deleteknowledgebasedocuments",
            "delete-knowledge-base-documents",
            "delete_knowledge_base_documents",
        ] {
            assert!(
                !text.contains(name),
                "{} names the operation {name}; the loader never deletes",
                file.display()
            );
        }
    }
}

#[test]
fn the_reference_page_names_every_field_and_variable_and_says_what_is_not_verified() {
    let page = std::fs::read_to_string(repo().join("docs/reference/loaders/kb.md")).unwrap();
    let description = Kb::default().describe().to_value();
    kit_valid(&description);
    assert!(page.contains(&format!("Loader version: {}", env!("CARGO_PKG_VERSION"))));
    let fields = description["configuration"]["properties"]
        .as_object()
        .unwrap()
        .keys()
        .cloned();
    let variables = description["environment"]
        .as_array()
        .unwrap()
        .iter()
        .map(|variable| variable["name"].as_str().unwrap().to_owned());
    for term in fields.chain(variables) {
        assert!(
            page.contains(&format!("`{term}`")),
            "the reference page does not name `{term}`"
        );
    }
    assert!(page.contains("## Not yet verified"));
    assert!(
        !page.replace("Amazon Bedrock", "").contains("Bedrock"),
        "write Amazon Bedrock in full"
    );
}
