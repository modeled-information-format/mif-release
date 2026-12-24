---
diataxis_type: reference
title: The kb loader
description: The loader that ingests one document for each record of a release into an Amazon Bedrock managed knowledge base.
---

# The `kb` loader

Loader version: 0.4.0

Ingests one text document for each record of a release into a Custom data
source of an Amazon Bedrock managed knowledge base, by direct ingestion. The
design and its sources are in
[decision record 008](../../adr/ADR-008-amazon-bedrock-knowledge-base-ingestion.md).

**This loader has never been run against a real Amazon Bedrock knowledge
base.** It is written from the AWS documentation and tested against a
stand-in held in memory. [Not yet verified](#not-yet-verified) lists what a
first real run has to confirm. An adopter who needs a route that AWS
documents without qualification today has one that needs no loader: see
[The Amazon S3 route](#the-amazon-s3-route).

It reads the [`knowledge` output](../outputs/knowledge.md).

## What you create yourself

The loader writes documents and creates nothing else. Before the first run
the adopter creates:

| Resource | Requirement |
|---|---|
| A managed knowledge base | An Amazon Bedrock knowledge base of the type `MANAGED`. |
| A Custom data source in it | A data source of the type `MANAGED_KNOWLEDGE_BASE_CONNECTOR` with the connector type `CUSTOM`. Set its chunking to `NONE`, so that each record is one chunk; chunking cannot be changed once the data source is connected. |
| The knowledge base's own service role | As the AWS documentation for creating a knowledge base requires. |
| An identity for the loader | A role or user whose credentials the loader runs with, allowed the actions under [Permissions](#permissions). |
| The `aws` command | The AWS CLI, version 2, on `PATH` where the loader runs, of a version that knows the four operations below. |

## Target and items

The target is one data source of one knowledge base. Each item is one
document for one record. The item's `id`, and the document's custom
document identifier, is the record's permanent key.

For each record the loader sends the bytes of `knowledge/{key}.md` as inline
text and exactly the attributes of `knowledge/{key}.md.metadata.json` as
inline metadata: `key`, `release`, `type`, `notation`, `status`, `sha256`,
and each field the profile names. A string is sent as `STRING`, a number as
`NUMBER`, a boolean as `BOOLEAN`, and a list of strings as `STRING_LIST`.

The loader uses four operations and no other:

| Operation | Command | Used for |
|---|---|---|
| `ListKnowledgeBaseDocuments` | `aws bedrock-agent list-knowledge-base-documents` | Which documents the data source holds |
| `Retrieve` | `aws bedrock-agent-runtime retrieve` | Reading `release`, `sha256`, and `status` back from each document's metadata |
| `IngestKnowledgeBaseDocuments` | `aws bedrock-agent ingest-knowledge-base-documents` | Sending documents |
| `GetKnowledgeBaseDocuments` | `aws bedrock-agent get-knowledge-base-documents` | Waiting for each document sent to reach a final ingestion status |

A document counts as held when the data source lists it, whatever its
ingestion status, except the status `NOT_FOUND`.

| Action | When |
|---|---|
| `create` | The data source does not list the document. |
| `unchanged` | It lists the document, and the `release` and `sha256` read back both equal the release's. |
| `retire` | It lists the document, the release marks the record `retired`, and the `status` read back is not `retired`. The document is ingested again with the status `retired`. It stays. |
| `update` | It lists the document in any other case. The item's `attributes` name which of `release`, `sha256`, and `status` differ. A listed document whose metadata cannot be read back, such as one whose ingestion failed, is an update with all three named and a `reason` that gives its ingestion status. |

`apply` sends the documents that are not unchanged in requests of at most
`batchSize` documents. It also splits a request so that it stays under
6000000 bytes. It then asks for the status of the documents sent, up to
`pollAttempts` times with `pollSeconds` between, until each has a final
status. The result's `ok` is false, with one problem for each item that
names its key, when:

| Case | The item's outcome |
|---|---|
| A document's text is over 5242880 bytes, a metadata value is past a documented limit, or the document alone would make a request too large | `failed`. The document is not sent. The others are. |
| The ingestion ends with any status but `INDEXED` | `failed` |
| The ingestion has no final status after `pollAttempts` checks | `failed` |
| The service refuses a whole request | `failed` for each document in it, and `skipped` for each document of the requests after it, which are not sent |

A later `apply` sends only what is not current.

## Configuration

```yaml
knowledgeBaseId: KB12345678
dataSourceId: DS12345678
```

| Field | Required | Default | Meaning |
|---|---|---|---|
| `knowledgeBaseId` | Yes | | The identifier of the managed knowledge base: 10 letters and digits. |
| `dataSourceId` | Yes | | The identifier of its Custom data source: 10 letters and digits. |
| `batchSize` | No | 10 | The most documents in one ingestion request, from 1 to 10. |
| `readBack` | No | `retrieve` | `retrieve` reads each document's metadata back through the retrieval API. `none` reads nothing back; see [Without a read-back](#without-a-read-back). |
| `pollSeconds` | No | 2 | The seconds to wait between two checks of ingestion status, from 0 to 3600. |
| `pollAttempts` | No | 150 | The most checks before a document still under way is reported as failed, from 1 to 100000. |

In every document the loader returns, `target` is
`knowledge base <knowledgeBaseId>, data source <dataSourceId>`.

## Environment

The loader runs the `aws` command with an environment that holds `PATH`,
`HOME`, and those of the variables below that are set, and nothing else.
None is required: a named profile, or the role of the machine the loader
runs on, may supply the Region and the credentials.

| Variable | Secret | Meaning |
|---|---|---|
| `AWS_ACCESS_KEY_ID` | Yes | The access key requests are signed with. |
| `AWS_SECRET_ACCESS_KEY` | Yes | The secret access key that goes with it. |
| `AWS_SESSION_TOKEN` | Yes | The session token of temporary credentials. |
| `AWS_REGION` | No | The AWS Region the knowledge base is in. |
| `AWS_PROFILE` | No | A named profile of the `aws` command's own configuration under `HOME`. |

No other variable reaches the `aws` command. A setup that relies on
`AWS_DEFAULT_REGION`, `AWS_CONFIG_FILE`, `AWS_SHARED_CREDENTIALS_FILE`, or a
web identity token file must give the same through the five above.

When the `aws` command is missing, exits with an error, or prints something
other than the expected JSON, the loader fails with a problem and exit
code 5. The problem carries the command's own message, with the value of
any of the five variables replaced by the variable's name.

## Permissions

An IAM action for Amazon Bedrock carries the name of the operation it
allows. On that rule the loader's identity needs, on the knowledge base:

| Action | For |
|---|---|
| `bedrock:ListKnowledgeBaseDocuments` | `plan`, `apply`, `drift` |
| `bedrock:Retrieve` | `plan`, `apply`, `drift`, unless `readBack` is `none` |
| `bedrock:IngestKnowledgeBaseDocuments` | `apply` |
| `bedrock:GetKnowledgeBaseDocuments` | `apply` |

The pages read for decision record 008 do not hold a policy for a managed
knowledge base's Custom data source, and do not say whether direct
ingestion needs any further action. Treat the table as the least the loader
can need, and expect the first real run to settle it. The loader needs no
permission to delete, and should be given none.

## Release version

The `release` metadata attribute of every document. `targetRelease` is read
from the documents of the release's records that the target holds:

| The documents read back | `targetRelease` |
|---|---|
| All carry the same `release` | That version |
| They carry different versions | The lowest. A target is only as current as its oldest document. |
| None, or the target holds no document of the release | null |

A document that is not a record of the release does not count. There is no
marker written last: an `apply` that stops part way leaves some documents on
the earlier release, so `targetRelease` stays at the earlier version until
every document has been carried.

## Retire

A record the release marks retired keeps its document. The loader ingests
it again, so that its text and its `status` attribute say `retired`. The
loader has no operation that deletes a document, and no code that calls
one.

## Drift

| Difference | Meaning |
|---|---|
| `missing` | The data source does not list a record's document. |
| `changed` | It lists the document, and the document's `release`, `sha256`, or `status` differs from the release's, or cannot be read back. |
| `unexpected` | It lists a document whose identifier is not the key of a record of the release. It is reported and left alone. |
| `version-mismatch` | The documents read back carry another release. |

## Without a read-back

With `readBack: none` the loader does not call `Retrieve` and needs no
permission for it. It then knows which documents the data source lists and
nothing about what they hold:

| Verb | Behaviour |
|---|---|
| `plan` | Every listed document is an `update`, with the reason that the release version cannot be read back. `targetRelease` is null. |
| `apply` | Sends every document every time. Overwriting by identifier keeps that safe; a second `apply` is not a no-op. |
| `drift` | Reports `missing` and `unexpected` only. A listed document is not compared and is not reported as `changed`. `targetRelease` is null, and there is never a `version-mismatch`. |

<!-- markdownlint-disable MD038 -->

The document schema has no field for such a note, so the loader says so in
`target`, which in this mode ends with ` (release version not read back)`
in the plan, the result, and the drift document. A drift document that is
`inSync` in this mode says that every record has a document and no other
document is present, and no more than that.

<!-- markdownlint-enable MD038 -->

## The Amazon S3 route

The `knowledge` output is laid out so that it needs no loader: one text
file for each record with a `.metadata.json` file beside it, in the form an
Amazon S3 data source reads. An adopter may copy `knowledge/` to a bucket,
connect the bucket to the knowledge base as an Amazon S3 data source, and
start a sync. AWS documents that route for managed knowledge bases without
qualification.

Two things differ from this loader. A sync removes from the knowledge base
a document that has left the bucket, so never remove a file from the
bucket; a release keeps the document of a retired record, so copying each
release over the last is safe. And nothing reports `plan` or `drift`: the
adopter compares the bucket with the release by other means.

## Not yet verified

Nothing below has been run against a real Amazon Bedrock knowledge base.
The tests use a stand-in written from the API reference, and sample
responses written by hand, not recorded.

| Point | What the loader assumes | Source |
|---|---|---|
| Direct ingestion into a managed knowledge base's Custom data source | That `IngestKnowledgeBaseDocuments` accepts it | Stated on `kb-managed-ds-custom.html`; one sibling page leaves `CUSTOM` out |
| The `dataSourceType` of a document and of a document identifier | `CUSTOM` | Not stated for a `MANAGED_KNOWLEDGE_BASE_CONNECTOR` data source; the only value that fits |
| Documents for each request | At most 10 | The API reference and the SDK's service model say 10; the user guide and quotas page say 25 |
| The request size limit | Under 6000000 bytes, counted on the JSON body the loader builds | The quotas page says 6 MB and not which megabyte, nor what is counted |
| The unit of the 5242880 limit on inline text | Bytes, which is within the limit under either reading | `API_agent_TextContentDoc.html` gives no unit |
| A metadata filter under `managedSearchConfiguration` | `{"in": {"key": "key", "value": [...]}}` with `numberOfResults` 100 | The field is in the request syntax; no page shows an example. The only example of a filter on the `Retrieve` page puts `vectorSearchConfiguration` at the top of the body, which its own request syntax contradicts; the loader follows the syntax and nests under `retrievalConfiguration` |
| `rerankingModelType` `NONE` in the read-back request | That it is accepted and turns reranking off | Listed as a valid value; not seen in use |
| The read-back query | The fixed text `release`; that with a filter admitting at most 100 documents, 100 results reach them all | Not stated. Where a document is cut into several chunks the loader asks again for the keys not yet seen |
| The metadata of a retrieval result | That each attribute sent comes back under its own name as a JSON string, and that `key` is a permitted attribute name | The result's `metadata` is documented as a map of JSON values only |
| A result's data source | That a result of another data source of the same knowledge base, if any, names it in `x-amz-bedrock-kb-data-source-id`, which the loader then passes over | Seen for vector knowledge bases; not documented for managed ones. Until verified, give the loader a knowledge base whose only data source holding these keys is its own |
| Retrieval straight after ingestion | That a document with the status `INDEXED` is returned by `Retrieve` at once | Not stated. If it lags, `plan` straight after `apply` reports updates until it catches up |
| Final ingestion statuses | `INDEXED` is success. `PARTIALLY_INDEXED`, `METADATA_PARTIALLY_INDEXED`, `METADATA_UPDATE_FAILED`, `FAILED`, `IGNORED`, `DELETING`, and `DELETE_IN_PROGRESS` are failures. `STARTING`, `PENDING`, and `IN_PROGRESS` are waited on, as is `NOT_FOUND` for a document just sent | The statuses are documented; which are final, and whether `IGNORED` can mean "already current", is not |
| Overwriting | That ingesting an identifier the data source holds replaces its text and all its metadata | Stated for content; not stated for metadata attributes dropped between releases |
| `clientToken` | None is sent in the request the loader builds | The AWS CLI may add one of its own to each call |
| The `aws` command | That `--cli-input-json` takes the request as built, with `knowledgeBaseId` and `dataSourceId` as members; that `--no-paginate` with `nextToken` in the input returns one page; that a request over 65536 bytes may be passed as `file://` and a path | The AWS CLI was not installed where the loader was written, so not even its built-in help was read |
| The form of `updatedAt` and of the command's error text | Not relied on | |
| Request rate | The loader does not pace its requests; the quota is 5 ingestion requests a second | Quotas page |
| Permissions | The four actions under [Permissions](#permissions) | No policy for this case on the pages read |

The first real run should carry the fixture release, then the next one,
confirm that `drift` ends in sync, and replace the sample responses under
`crates/mif-release-loader-kb/tests/data/` with what the service returned.
