//! The real transport without AWS: the requests it builds, the responses it
//! reads, and how it runs the `aws` command.
//!
//! The responses under `tests/data/` are written by hand from the API
//! reference. They are not recordings of a real service; see the README
//! there. Nothing in this file reaches AWS.
// Helper functions in an integration test are outside the test-only
// exemptions of clippy.toml, which cover `#[test]` functions alone.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use mif_problem::ToProblem;
use mif_release_loader::kit;
use mif_release_loader::{Env, Loader, Run};
use mif_release_loader_kb::aws::{self, AwsCli};
use mif_release_loader_kb::{
    Attribute, DataSource, Document, Kb, Listed, ReadBack, Status, Transport, TransportError,
};
use serde_json::{Value, json};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn data(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data")
        .join(name);
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn at() -> DataSource {
    DataSource::new("KB00000001", "DS00000001")
}

const TICKET_SALES: &str = "12132760-98b9-5625-a402-9727301f6e95";
const TIDE_SIGNALLING: &str = "2fb1765f-ff29-5858-873c-0e50e30c1bab";

/// A transport over an empty target that keeps every batch it is asked to
/// ingest, to see what the loader sends.
#[derive(Default)]
struct Recorder(RefCell<Vec<Vec<Document>>>);

impl Transport for &Recorder {
    fn list(&self, _: &DataSource, _: &Env) -> Result<Vec<Listed>, TransportError> {
        Ok(Vec::new())
    }

    fn ingest(
        &self,
        _: &DataSource,
        _: &Env,
        documents: &[Document],
    ) -> Result<Vec<Listed>, TransportError> {
        self.0.borrow_mut().push(documents.to_vec());
        Ok(documents
            .iter()
            .map(|document| Listed::new(&document.id, Status::Indexed))
            .collect())
    }

    fn status(
        &self,
        _: &DataSource,
        _: &Env,
        ids: &[String],
    ) -> Result<Vec<Listed>, TransportError> {
        Ok(ids
            .iter()
            .map(|id| Listed::new(id, Status::Indexed))
            .collect())
    }

    fn read_back(
        &self,
        _: &DataSource,
        _: &Env,
        _: &[String],
    ) -> Result<BTreeMap<String, ReadBack>, TransportError> {
        Ok(BTreeMap::new())
    }
}

#[test]
fn the_ingest_request_for_two_fixture_records_has_the_documented_shape() {
    let (first, _) = kit::fixture_releases(&repo()).unwrap();
    let recorder = Recorder::default();
    let config =
        json!({ "knowledgeBaseId": "KB00000001", "dataSourceId": "DS00000001", "batchSize": 2 });
    let env = Env::new();
    let result = Kb::with(&recorder)
        .apply(&Run {
            release: &first,
            config: &config,
            env: &env,
        })
        .unwrap();
    assert!(result.ok);
    let batches = recorder.0.borrow();
    assert_eq!(batches.len(), 7);
    let sent: Vec<&str> = batches[0]
        .iter()
        .map(|document| document.id.as_str())
        .collect();
    assert_eq!(sent, [TICKET_SALES, TIDE_SIGNALLING]);

    let request = aws::ingest_request(&at(), &batches[0]);
    assert_eq!(request, data("ingest-request.json"));
    // Equal JSON values may still order an object's members differently;
    // the order of the attributes is that of the release's metadata file.
    let names: Vec<&str> = request["documents"][0]["metadata"]["inlineAttributes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|attribute| attribute["key"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "key",
            "release",
            "type",
            "notation",
            "status",
            "sha256",
            "parent",
            "tier",
            "parent_notation",
            "top_level"
        ]
    );
    assert!(request.get("clientToken").is_none());
}

#[test]
fn every_kind_of_attribute_value_is_written_in_its_documented_form() {
    let document = Document {
        id: "a".to_owned(),
        text: "text".to_owned(),
        attributes: vec![
            ("s".to_owned(), Attribute::Text("one".to_owned())),
            ("n".to_owned(), Attribute::from_json(&json!(3.5)).unwrap()),
            ("b".to_owned(), Attribute::Flag(true)),
            (
                "l".to_owned(),
                Attribute::List(vec!["x".to_owned(), "y".to_owned()]),
            ),
        ],
    };
    assert_eq!(
        aws::document(&document)["metadata"]["inlineAttributes"],
        json!([
            { "key": "s", "value": { "type": "STRING", "stringValue": "one" } },
            { "key": "n", "value": { "type": "NUMBER", "numberValue": 3.5 } },
            { "key": "b", "value": { "type": "BOOLEAN", "booleanValue": true } },
            { "key": "l", "value": { "type": "STRING_LIST", "stringListValue": ["x", "y"] } }
        ])
    );
    assert!(Attribute::from_json(&json!({ "nested": 1 })).is_none());
    assert!(Attribute::from_json(&json!(["a", 1])).is_none());
    assert!(Attribute::from_json(&Value::Null).is_none());
}

#[test]
fn the_list_status_and_read_back_requests_have_the_documented_shape() {
    assert_eq!(
        aws::list_request(&at(), None),
        json!({ "knowledgeBaseId": "KB00000001", "dataSourceId": "DS00000001", "maxResults": 1000 })
    );
    assert_eq!(
        aws::list_request(&at(), Some("page-2-token")),
        json!({ "knowledgeBaseId": "KB00000001", "dataSourceId": "DS00000001", "maxResults": 1000, "nextToken": "page-2-token" })
    );
    assert_eq!(
        aws::status_request(&at(), &[TICKET_SALES.to_owned()]),
        json!({
            "knowledgeBaseId": "KB00000001",
            "dataSourceId": "DS00000001",
            "documentIdentifiers": [{ "dataSourceType": "CUSTOM", "custom": { "id": TICKET_SALES } }]
        })
    );
    assert_eq!(
        aws::read_back_request(
            &at(),
            &[TICKET_SALES.to_owned(), TIDE_SIGNALLING.to_owned()],
            None
        ),
        json!({
            "knowledgeBaseId": "KB00000001",
            "retrievalQuery": { "text": "release" },
            "retrievalConfiguration": {
                "managedSearchConfiguration": {
                    "numberOfResults": 100,
                    "rerankingModelType": "NONE",
                    "filter": { "in": { "key": "key", "value": [TICKET_SALES, TIDE_SIGNALLING] } }
                }
            }
        })
    );
    assert_eq!(
        aws::read_back_request(&at(), &[], Some("more"))["nextToken"],
        "more"
    );
}

#[test]
fn a_listing_of_two_pages_is_read() {
    let (first, token) = aws::parse_list(&data("list-page-1.json")).unwrap();
    assert_eq!(token.as_deref(), Some("page-2-token"));
    assert_eq!(
        first,
        [
            Listed::new(TICKET_SALES, Status::Indexed),
            Listed::new(TIDE_SIGNALLING, Status::InProgress)
        ]
    );
    let (second, token) = aws::parse_list(&data("list-page-2.json")).unwrap();
    assert_eq!(token, None);
    assert_eq!(
        second[0],
        Listed::new("53b8ae17-8c3b-5e32-ab4f-04fe9fd3652e", Status::Failed)
    );
    assert_eq!(second[1].status, Status::Ignored);
    assert_eq!(
        second[1].reason.as_deref(),
        Some("The document was ignored.")
    );
}

#[test]
fn the_responses_of_ingest_and_get_are_read() {
    let ingested = aws::parse_details(&data("ingest-response.json")).unwrap();
    assert_eq!(
        ingested,
        [
            Listed::new(TICKET_SALES, Status::Starting),
            Listed::new(TIDE_SIGNALLING, Status::Starting)
        ]
    );
    let got = aws::parse_details(&data("get-response.json")).unwrap();
    let statuses: Vec<Status> = got.iter().map(|document| document.status).collect();
    assert_eq!(
        statuses,
        [Status::Indexed, Status::PartiallyIndexed, Status::NotFound]
    );
    assert!(statuses[0].is_indexed() && !statuses[1].is_indexed() && !statuses[1].is_pending());
}

#[test]
fn a_retrieval_response_is_read_back_by_key() {
    let (found, token) = aws::parse_read_back(&at(), &data("retrieve-response.json")).unwrap();
    assert_eq!(token, None);
    assert_eq!(
        found.len(),
        2,
        "two chunks of one document are one entry, and another data source's result is passed over"
    );
    assert_eq!(
        found[TICKET_SALES],
        ReadBack {
            release: Some("0.1.0".to_owned()),
            sha256: Some(
                "7164d2244260ff47f4371e38b4a37e7536987486f5471be5e4d2c307101cdcda".to_owned()
            ),
            status: Some("accepted".to_owned()),
        }
    );
    // A result with no key attribute is taken by its document identifier.
    assert_eq!(
        found[TIDE_SIGNALLING],
        ReadBack {
            release: Some("0.2.0".to_owned()),
            sha256: None,
            status: Some("retired".to_owned())
        }
    );
}

#[test]
fn a_response_that_is_not_the_expected_json_is_an_error() {
    for response in [
        json!({}),
        json!({ "documentDetails": [{ "status": "INDEXED" }] }),
        json!({ "documentDetails": [{ "identifier": { "custom": { "id": "a" } }, "status": "NEW_WORD" }] }),
    ] {
        assert!(aws::parse_details(&response).is_err(), "{response}");
    }
    assert!(aws::parse_read_back(&at(), &json!({ "results": [] })).is_err());
}

#[test]
fn every_documented_status_has_its_word() {
    let words = "INDEXED | PARTIALLY_INDEXED | PENDING | FAILED | METADATA_PARTIALLY_INDEXED | METADATA_UPDATE_FAILED | IGNORED | NOT_FOUND | STARTING | IN_PROGRESS | DELETING | DELETE_IN_PROGRESS";
    for word in words.split(" | ") {
        assert_eq!(Status::from_service(word).unwrap().as_service(), word);
    }
    assert_eq!(Status::from_service("indexed"), None);
}

#[test]
fn an_error_never_carries_the_value_of_a_variable() {
    let env = Env::new()
        .with("AWS_SECRET_ACCESS_KEY", "wJalr-not-a-real-key")
        .with("AWS_REGION", "eu-north-9");
    let clean = aws::scrub("  denied for wJalr-not-a-real-key in eu-north-9\n", &env);
    assert_eq!(clean, "denied for <AWS_SECRET_ACCESS_KEY> in <AWS_REGION>");
    assert!(aws::scrub(&"x".repeat(5000), &env).len() < 2100);
}

#[test]
fn the_description_declares_the_credentials_as_secrets_and_requires_none() {
    let description = Kb::default().describe();
    let declared: Vec<(&str, bool, bool)> = description
        .environment
        .iter()
        .map(|variable| (variable.name.as_str(), variable.secret, variable.required))
        .collect();
    assert_eq!(
        declared,
        [
            ("AWS_ACCESS_KEY_ID", true, false),
            ("AWS_SECRET_ACCESS_KEY", true, false),
            ("AWS_SESSION_TOKEN", true, false),
            ("AWS_REGION", false, false),
            ("AWS_PROFILE", false, false),
        ]
    );
    assert_eq!(description.reads, ["knowledge"]);
}

#[test]
fn a_missing_aws_command_is_a_target_failure() {
    let (first, _) = kit::fixture_releases(&repo()).unwrap();
    let config = json!({ "knowledgeBaseId": "KB00000001", "dataSourceId": "DS00000001" });
    let env = Env::new().with("AWS_SECRET_ACCESS_KEY", kit::SECRET);
    let loader = Kb::with(AwsCli::at("/nonexistent/mif-release/aws"));
    let problem = loader
        .plan(&Run {
            release: &first,
            config: &config,
            env: &env,
        })
        .unwrap_err()
        .to_problem();
    assert_eq!(problem.exit_code, Some(5));
    assert!(
        problem.detail.contains("kb") && problem.detail.contains("aws command was not found"),
        "{}",
        problem.detail
    );
    assert!(!problem.detail.contains(kit::SECRET));
}

/// A program that stands in for the `aws` command: it notes its arguments
/// and its environment, and prints the sample response for the operation.
#[cfg(unix)]
fn stand_in() -> (PathBuf, PathBuf) {
    use std::os::unix::fs::PermissionsExt;
    let dir = kit::scratch("kb-aws").unwrap();
    for name in [
        "list-page-1.json",
        "list-page-2.json",
        "ingest-response.json",
        "retrieve-response.json",
    ] {
        std::fs::copy(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/data")
                .join(name),
            dir.join(name),
        )
        .unwrap();
    }
    let script = r#"#!/bin/sh
dir=$(dirname "$0")
printf '%s\n' "$*" >> "$dir/calls.log"
env > "$dir/env.log"
case "$2" in
  list-knowledge-base-documents)
    case "$4" in *nextToken*) cat "$dir/list-page-2.json" ;; *) cat "$dir/list-page-1.json" ;; esac ;;
  ingest-knowledge-base-documents)
    case "$4" in file://*) cp "${4#file://}" "$dir/ingest-input.json" ;; *) printf '%s' "$4" > "$dir/ingest-input.json" ;; esac
    cat "$dir/ingest-response.json" ;;
  retrieve) cat "$dir/retrieve-response.json" ;;
  get-knowledge-base-documents)
    echo "An error occurred (AccessDeniedException) when calling the GetKnowledgeBaseDocuments operation: denied for $AWS_SECRET_ACCESS_KEY" >&2
    exit 254 ;;
esac
"#;
    let program = dir.join("aws");
    std::fs::write(&program, script).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    (dir, program)
}

#[cfg(unix)]
#[test]
fn the_aws_command_is_run_with_a_cleared_environment_and_its_pages_are_followed() {
    let (dir, program) = stand_in();
    let transport = AwsCli::at(&program);
    let env = Env::new()
        .with("AWS_SECRET_ACCESS_KEY", kit::SECRET)
        .with("AWS_REGION", "eu-north-9");

    let listed = transport.list(&at(), &env).unwrap();
    assert_eq!(listed.len(), 4, "both pages of the listing are read");
    let calls = std::fs::read_to_string(dir.join("calls.log")).unwrap();
    let calls: Vec<&str> = calls.lines().collect();
    assert_eq!(calls.len(), 2);
    assert!(
        calls[0].starts_with("bedrock-agent list-knowledge-base-documents --cli-input-json {"),
        "{}",
        calls[0]
    );
    assert!(
        calls[0].ends_with("--output json --no-cli-pager --no-paginate"),
        "{}",
        calls[0]
    );
    assert!(calls[1].contains("page-2-token"));

    let held = std::fs::read_to_string(dir.join("env.log")).unwrap();
    let names: Vec<&str> = held
        .lines()
        .filter_map(|line| line.split_once('='))
        .map(|(name, _)| name)
        .collect();
    assert!(
        names.contains(&"AWS_SECRET_ACCESS_KEY")
            && names.contains(&"AWS_REGION")
            && names.contains(&"PATH")
    );
    assert!(
        !names.iter().any(|name| name.starts_with("CARGO")),
        "the test's own environment must not reach the command: {names:?}"
    );
    assert!(
        !names.contains(&"AWS_PROFILE"),
        "a variable the loader was not handed is not set"
    );

    let found = transport
        .read_back(
            &at(),
            &env,
            &[TICKET_SALES.to_owned(), TIDE_SIGNALLING.to_owned()],
        )
        .unwrap();
    assert_eq!(found.len(), 2);
    let calls = std::fs::read_to_string(dir.join("calls.log")).unwrap();
    assert!(
        calls
            .lines()
            .last()
            .unwrap()
            .starts_with("bedrock-agent-runtime retrieve --cli-input-json {")
    );
}

#[cfg(unix)]
#[test]
fn a_long_request_goes_through_a_file_that_is_removed_afterwards() {
    let (dir, program) = stand_in();
    let transport = AwsCli::at(&program);
    let document = |id: &str, size: usize| Document {
        id: id.to_owned(),
        text: "a".repeat(size),
        attributes: vec![("key".to_owned(), Attribute::Text(id.to_owned()))],
    };
    let small = [document(TICKET_SALES, 10)];
    assert_eq!(
        transport.ingest(&at(), &Env::new(), &small).unwrap().len(),
        2
    );
    let input: Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("ingest-input.json")).unwrap())
            .unwrap();
    assert_eq!(input, aws::ingest_request(&at(), &small));

    let large = [document(TICKET_SALES, 200_000)];
    transport.ingest(&at(), &Env::new(), &large).unwrap();
    let input: Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("ingest-input.json")).unwrap())
            .unwrap();
    assert_eq!(input, aws::ingest_request(&at(), &large));
    let calls = std::fs::read_to_string(dir.join("calls.log")).unwrap();
    let argument = calls
        .lines()
        .last()
        .unwrap()
        .split(' ')
        .nth(3)
        .unwrap()
        .to_owned();
    let file = argument
        .strip_prefix("file://")
        .expect("a long request is passed as a file");
    assert!(
        !Path::new(file).exists(),
        "the request file must be removed once the command has run"
    );
}

#[cfg(unix)]
#[test]
fn a_failure_of_the_aws_command_carries_its_message_and_no_variable_value() {
    let (_, program) = stand_in();
    let transport = AwsCli::at(&program);
    let env = Env::new().with("AWS_SECRET_ACCESS_KEY", kit::SECRET);
    let error = transport
        .status(&at(), &env, &[TICKET_SALES.to_owned()])
        .unwrap_err();
    let detail = error.detail();
    assert!(
        detail.contains("aws bedrock-agent get-knowledge-base-documents failed (exit code 254)"),
        "{detail}"
    );
    assert!(detail.contains("AccessDeniedException"), "{detail}");
    assert!(!detail.contains(kit::SECRET), "{detail}");
    assert!(detail.contains("<AWS_SECRET_ACCESS_KEY>"), "{detail}");
}
