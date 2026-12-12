//! The real transport: the installed `aws` command, run as a subprocess.
//!
//! **This transport has never been run against the real service.** It is
//! written from the Amazon Bedrock API reference and from decision record
//! 0008 (`docs/decisions/0008-amazon-bedrock-knowledge-base-ingestion.md`),
//! with no AWS account to try it on. The request and response shapes below
//! are the documented ones; `docs/reference/loaders/kb.md` lists, under "Not
//! yet verified", each point a first real run has to confirm.
//!
//! Building a request and reading a response are pure functions, apart from
//! running the process, so they are tested without AWS.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use mif_release_loader::{Env, Variable};
use serde_json::{Map, Value, json};

use crate::model::{
    Attribute, DataSource, Document, Listed, MAX_IDENTIFIERS, MAX_READ_BACK, ReadBack, Status,
    Transport, TransportError,
};

/// The environment variables the transport hands to the `aws` command.
///
/// Each is the name, whether it is a secret, and what it is for. None is
/// required: an instance role or a named profile may supply the credentials.
pub const VARIABLES: [(&str, bool, &str); 5] = [
    (
        "AWS_ACCESS_KEY_ID",
        true,
        "The access key the aws command signs requests with, when no profile or role supplies one.",
    ),
    (
        "AWS_SECRET_ACCESS_KEY",
        true,
        "The secret access key that goes with AWS_ACCESS_KEY_ID.",
    ),
    (
        "AWS_SESSION_TOKEN",
        true,
        "The session token of temporary credentials.",
    ),
    (
        "AWS_REGION",
        false,
        "The AWS Region the knowledge base is in.",
    ),
    (
        "AWS_PROFILE",
        false,
        "The named profile of the aws command's own configuration to take the Region and credentials from.",
    ),
];

/// The variables, as a loader's description lists them.
#[must_use]
pub fn variables() -> Vec<Variable> {
    VARIABLES
        .iter()
        .map(|(name, secret, purpose)| {
            if *secret {
                Variable::secret(name, false, purpose)
            } else {
                Variable::plain(name, false, purpose)
            }
        })
        .collect()
}

/// The metadata attribute that holds the permanent key, which the read-back
/// filter matches on.
const KEY_ATTRIBUTE: &str = "key";

/// The text of the read-back query. The Retrieve operation requires a query;
/// the loader wants every document the filter admits, so the text matters
/// only in that it must not be empty.
const READ_BACK_QUERY: &str = "release";

/// The metadata attribute through which the service names a result's data
/// source, for knowledge bases that add it.
const DATA_SOURCE_ATTRIBUTE: &str = "x-amz-bedrock-kb-data-source-id";

/// The most documents one page of a listing may hold
/// (`API_agent_ListKnowledgeBaseDocuments.html`, `maxResults`).
const PAGE: usize = 1000;

/// The most pages followed for one listing or one read-back, so that a
/// service that never stops returning a token cannot hold the loader for
/// ever.
const MAX_PAGES: usize = 10_000;

/// The longest request passed to the `aws` command as an argument. A longer
/// one goes through a file, because an operating system limits the length of
/// one argument (131072 bytes on Linux).
const INLINE: usize = 65_536;

/// The most characters of the `aws` command's own message kept in an error.
const MESSAGE: usize = 2000;

/// One metadata attribute's value in the form of
/// `API_agent_MetadataAttributeValue.html`.
fn attribute_value(value: &Attribute) -> Value {
    match value {
        Attribute::Text(text) => json!({ "type": "STRING", "stringValue": text }),
        Attribute::Number(number) => json!({ "type": "NUMBER", "numberValue": number }),
        Attribute::Flag(flag) => json!({ "type": "BOOLEAN", "booleanValue": flag }),
        Attribute::List(items) => json!({ "type": "STRING_LIST", "stringListValue": items }),
    }
}

/// One document in the form of `API_agent_KnowledgeBaseDocument.html`: an
/// inline text document of a Custom data source, with inline metadata.
#[must_use]
pub fn document(document: &Document) -> Value {
    let attributes: Vec<Value> = document
        .attributes
        .iter()
        .map(|(name, value)| json!({ "key": name, "value": attribute_value(value) }))
        .collect();
    json!({
        "content": {
            "dataSourceType": "CUSTOM",
            "custom": {
                "customDocumentIdentifier": { "id": document.id },
                "sourceType": "IN_LINE",
                "inlineContent": { "type": "TEXT", "textContent": { "data": document.text } }
            }
        },
        "metadata": { "type": "IN_LINE_ATTRIBUTE", "inlineAttributes": attributes }
    })
}

/// The size of one document within a request, in bytes.
#[must_use]
pub fn document_size(of: &Document) -> usize {
    document(of).to_string().len()
}

/// The input of `aws bedrock-agent ingest-knowledge-base-documents`
/// (`API_agent_IngestKnowledgeBaseDocuments.html`). No `clientToken` is
/// sent: a repeat of the same documents is meant to overwrite.
#[must_use]
pub fn ingest_request(at: &DataSource, documents: &[Document]) -> Value {
    json!({
        "knowledgeBaseId": at.knowledge_base_id,
        "dataSourceId": at.data_source_id,
        "documents": documents.iter().map(document).collect::<Vec<Value>>(),
    })
}

/// The input of `aws bedrock-agent list-knowledge-base-documents`
/// (`API_agent_ListKnowledgeBaseDocuments.html`) for one page.
#[must_use]
pub fn list_request(at: &DataSource, next_token: Option<&str>) -> Value {
    let mut request = json!({
        "knowledgeBaseId": at.knowledge_base_id,
        "dataSourceId": at.data_source_id,
        "maxResults": PAGE,
    });
    with_token(&mut request, next_token);
    request
}

/// The input of `aws bedrock-agent get-knowledge-base-documents`
/// (`API_agent_GetKnowledgeBaseDocuments.html`).
#[must_use]
pub fn status_request(at: &DataSource, ids: &[String]) -> Value {
    let identifiers: Vec<Value> = ids
        .iter()
        .map(|id| json!({ "dataSourceType": "CUSTOM", "custom": { "id": id } }))
        .collect();
    json!({
        "knowledgeBaseId": at.knowledge_base_id,
        "dataSourceId": at.data_source_id,
        "documentIdentifiers": identifiers,
    })
}

/// The input of `aws bedrock-agent-runtime retrieve`
/// (`API_agent-runtime_Retrieve.html`) that reads metadata back: a managed
/// search with an `in` filter on the permanent key, without reranking.
#[must_use]
pub fn read_back_request(at: &DataSource, keys: &[String], next_token: Option<&str>) -> Value {
    let mut request = json!({
        "knowledgeBaseId": at.knowledge_base_id,
        "retrievalQuery": { "text": READ_BACK_QUERY },
        "retrievalConfiguration": {
            "managedSearchConfiguration": {
                "numberOfResults": MAX_READ_BACK,
                "rerankingModelType": "NONE",
                "filter": { "in": { "key": KEY_ATTRIBUTE, "value": keys } }
            }
        }
    });
    with_token(&mut request, next_token);
    request
}

fn with_token(request: &mut Value, next_token: Option<&str>) {
    if let (Some(token), Some(members)) = (next_token, request.as_object_mut()) {
        members.insert("nextToken".to_owned(), json!(token));
    }
}

/// The `nextToken` of a response, when it has one.
fn next_token(response: &Value) -> Option<String> {
    response
        .get("nextToken")
        .and_then(Value::as_str)
        .filter(|token| !token.is_empty())
        .map(str::to_owned)
}

fn unexpected(what: &str) -> TransportError {
    TransportError::new(format!(
        "the response of the aws command is not the expected JSON: {what}"
    ))
}

/// One entry of `documentDetails`
/// (`API_agent_KnowledgeBaseDocumentDetail.html`).
fn detail(entry: &Value) -> Result<Listed, TransportError> {
    let identifier = &entry["identifier"];
    let id = identifier["custom"]["id"]
        .as_str()
        .or_else(|| identifier["s3"]["uri"].as_str())
        .ok_or_else(|| unexpected("a document detail has no identifier"))?;
    let word = entry["status"]
        .as_str()
        .ok_or_else(|| unexpected("a document detail has no status"))?;
    let status = Status::from_service(word).ok_or_else(|| {
        unexpected(&format!(
            "the document status {word} is not one this loader knows"
        ))
    })?;
    Ok(Listed {
        id: id.to_owned(),
        status,
        reason: entry["statusReason"].as_str().map(str::to_owned),
    })
}

/// The documents of a response that holds `documentDetails`: that of an
/// ingestion or of a status request.
///
/// # Errors
///
/// Returns a [`TransportError`] when the response has not the documented
/// shape.
pub fn parse_details(response: &Value) -> Result<Vec<Listed>, TransportError> {
    let details = response["documentDetails"]
        .as_array()
        .ok_or_else(|| unexpected("it has no documentDetails list"))?;
    details.iter().map(detail).collect()
}

/// One page of a listing: its documents, and the token of the next page
/// when there is one.
///
/// # Errors
///
/// Returns a [`TransportError`] when the response has not the documented
/// shape.
pub fn parse_list(response: &Value) -> Result<(Vec<Listed>, Option<String>), TransportError> {
    Ok((parse_details(response)?, next_token(response)))
}

/// One page of a read-back: for each key found, the three attributes the
/// loader compares, and the token of the next page when there is one.
///
/// A result is taken for the document its `key` attribute names; where it
/// has none, for its custom document identifier. A result that names
/// another data source of the knowledge base is passed over.
///
/// # Errors
///
/// Returns a [`TransportError`] when the response has not the documented
/// shape.
pub fn parse_read_back(
    at: &DataSource,
    response: &Value,
) -> Result<(BTreeMap<String, ReadBack>, Option<String>), TransportError> {
    let results = response["retrievalResults"]
        .as_array()
        .ok_or_else(|| unexpected("it has no retrievalResults list"))?;
    let mut found = BTreeMap::new();
    for result in results {
        let empty = Map::new();
        let metadata = result["metadata"].as_object().unwrap_or(&empty);
        let text = |name: &str| {
            metadata
                .get(name)
                .and_then(Value::as_str)
                .map(str::to_owned)
        };
        if text(DATA_SOURCE_ATTRIBUTE).is_some_and(|source| source != at.data_source_id) {
            continue;
        }
        let key = text(KEY_ATTRIBUTE).or_else(|| {
            result["location"]["customDocumentLocation"]["id"]
                .as_str()
                .map(str::to_owned)
        });
        let Some(key) = key else { continue };
        found.entry(key).or_insert_with(|| ReadBack {
            release: text("release"),
            sha256: text("sha256"),
            status: text("status"),
        });
    }
    Ok((found, next_token(response)))
}

/// `text` with the value of every variable of [`VARIABLES`] that `env`
/// holds replaced by the variable's name, and cut to a length fit for an
/// error.
#[must_use]
pub fn scrub(text: &str, env: &Env) -> String {
    let mut clean = text.trim().to_owned();
    for (name, _, _) in VARIABLES {
        if let Some(value) = env.get(name) {
            clean = clean.replace(value, &format!("<{name}>"));
        }
    }
    if clean.chars().count() > MESSAGE {
        clean = clean.chars().take(MESSAGE).collect();
        clean.push_str(" ...");
    }
    clean
}

/// The real transport, which runs the installed `aws` command.
///
/// It runs `aws bedrock-agent ingest-knowledge-base-documents`,
/// `list-knowledge-base-documents`, and `get-knowledge-base-documents`, and
/// `aws bedrock-agent-runtime retrieve`, each with `--cli-input-json` and
/// `--output json`.
///
/// **It has never been run against the real service.** No AWS account was
/// available when it was written; see the module documentation and the
/// loader's reference page.
///
/// The subprocess is given a cleared environment with `PATH`, `HOME`, and
/// the variables of [`VARIABLES`] the loader was handed, and nothing else.
#[derive(Debug, Clone)]
pub struct AwsCli {
    program: PathBuf,
}

impl Default for AwsCli {
    /// The `aws` command found on `PATH`.
    fn default() -> Self {
        Self {
            program: PathBuf::from("aws"),
        }
    }
}

impl AwsCli {
    /// The transport that runs the `aws` command at `program`.
    pub fn at(program: impl Into<PathBuf>) -> Self {
        Self {
            program: program.into(),
        }
    }

    /// Runs one operation with `input` as its `--cli-input-json` and
    /// returns the JSON it prints.
    fn call(
        &self,
        env: &Env,
        service: &str,
        operation: &str,
        input: &Value,
    ) -> Result<Value, TransportError> {
        let text = input.to_string();
        let (argument, file) = if text.len() <= INLINE {
            (text, None)
        } else {
            by_file(&text)?
        };
        let mut command = Command::new(&self.program);
        command.env_clear();
        for name in ["PATH", "HOME"] {
            if let Some(value) = std::env::var_os(name) {
                command.env(name, value);
            }
        }
        for (name, _, _) in VARIABLES {
            if let Some(value) = env.get(name) {
                command.env(name, value);
            }
        }
        command.args([
            service,
            operation,
            "--cli-input-json",
            &argument,
            "--output",
            "json",
            "--no-cli-pager",
            "--no-paginate",
        ]);
        let ran = command.output();
        if let Some(file) = file {
            // The loader's own scratch file; nothing of the target.
            let _ = std::fs::remove_file(file);
        }
        let name = format!("aws {service} {operation}");
        let output = ran.map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                TransportError::new(format!(
                    "the aws command was not found ({}); install the AWS CLI and put it on PATH",
                    self.program.display()
                ))
            } else {
                TransportError::new(format!(
                    "{name} could not be run: {}",
                    scrub(&error.to_string(), env)
                ))
            }
        })?;
        if !output.status.success() {
            let code = output.status.code().map_or_else(
                || "no exit code".to_owned(),
                |code| format!("exit code {code}"),
            );
            let message = scrub(&String::from_utf8_lossy(&output.stderr), env);
            return Err(TransportError::new(format!(
                "{name} failed ({code}): {message}"
            )));
        }
        serde_json::from_slice(&output.stdout)
            .map_err(|error| TransportError::new(format!("{name} did not print JSON: {error}")))
    }
}

/// Writes a request too long for an argument to a file of its own under
/// the system's temporary directory, and returns the `file://` argument
/// that names it. The file holds the request only: release content, and
/// never a credential.
fn by_file(text: &str) -> Result<(String, Option<PathBuf>), TransportError> {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let name = format!(
        "mif-release-kb-{}-{}.json",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    );
    let path = std::env::temp_dir().join(name);
    std::fs::write(&path, text).map_err(|error| {
        TransportError::new(format!(
            "a request file could not be written to {}: {error}",
            path.display()
        ))
    })?;
    Ok((format!("file://{}", path.display()), Some(path)))
}

impl Transport for AwsCli {
    fn list(&self, at: &DataSource, env: &Env) -> Result<Vec<Listed>, TransportError> {
        let mut listed = Vec::new();
        let mut token: Option<String> = None;
        for _ in 0..MAX_PAGES {
            let response = self.call(
                env,
                "bedrock-agent",
                "list-knowledge-base-documents",
                &list_request(at, token.as_deref()),
            )?;
            let (page, next) = parse_list(&response)?;
            listed.extend(page);
            token = next;
            if token.is_none() {
                return Ok(listed);
            }
        }
        Err(TransportError::new(format!(
            "the listing of {at} did not end after {MAX_PAGES} pages"
        )))
    }

    fn ingest(
        &self,
        at: &DataSource,
        env: &Env,
        documents: &[Document],
    ) -> Result<Vec<Listed>, TransportError> {
        let response = self.call(
            env,
            "bedrock-agent",
            "ingest-knowledge-base-documents",
            &ingest_request(at, documents),
        )?;
        parse_details(&response)
    }

    fn status(
        &self,
        at: &DataSource,
        env: &Env,
        ids: &[String],
    ) -> Result<Vec<Listed>, TransportError> {
        let mut listed = Vec::new();
        for some in ids.chunks(MAX_IDENTIFIERS) {
            let response = self.call(
                env,
                "bedrock-agent",
                "get-knowledge-base-documents",
                &status_request(at, some),
            )?;
            listed.extend(parse_details(&response)?);
        }
        Ok(listed)
    }

    fn read_back(
        &self,
        at: &DataSource,
        env: &Env,
        keys: &[String],
    ) -> Result<BTreeMap<String, ReadBack>, TransportError> {
        let mut found = BTreeMap::new();
        for some in keys.chunks(MAX_READ_BACK) {
            found.extend(self.read_back_some(at, env, some)?);
        }
        Ok(found)
    }
}

impl AwsCli {
    /// Reads back at most [`MAX_READ_BACK`] keys. A document cut into
    /// several chunks returns several results, so one request may not reach
    /// every key: this asks again for the keys not yet seen, until a
    /// request finds no new one.
    fn read_back_some(
        &self,
        at: &DataSource,
        env: &Env,
        keys: &[String],
    ) -> Result<BTreeMap<String, ReadBack>, TransportError> {
        let mut found = BTreeMap::new();
        let mut wanted: BTreeSet<String> = keys.iter().cloned().collect();
        while !wanted.is_empty() {
            let asked: Vec<String> = wanted.iter().cloned().collect();
            let page = self.read_back_once(at, env, &asked)?;
            let before = wanted.len();
            wanted.retain(|key| !page.contains_key(key));
            found.extend(page.into_iter().filter(|(key, _)| keys.contains(key)));
            if wanted.len() == before {
                break;
            }
        }
        Ok(found)
    }

    /// One read-back request for at most [`MAX_READ_BACK`] keys, across
    /// every page the service returns for it.
    fn read_back_once(
        &self,
        at: &DataSource,
        env: &Env,
        keys: &[String],
    ) -> Result<BTreeMap<String, ReadBack>, TransportError> {
        let mut found = BTreeMap::new();
        let mut token: Option<String> = None;
        for _ in 0..MAX_PAGES {
            let response = self.call(
                env,
                "bedrock-agent-runtime",
                "retrieve",
                &read_back_request(at, keys, token.as_deref()),
            )?;
            let (page, next) = parse_read_back(at, &response)?;
            for (key, read) in page {
                found.entry(key).or_insert(read);
            }
            token = next;
            if token.is_none() {
                return Ok(found);
            }
        }
        Err(TransportError::new(format!(
            "the read-back from {at} did not end after {MAX_PAGES} pages"
        )))
    }
}
