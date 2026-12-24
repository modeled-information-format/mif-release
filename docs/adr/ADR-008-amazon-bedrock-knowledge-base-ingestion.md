---
title: "Amazon Bedrock Knowledge Base Ingestion"
description: "What AWS documents for direct ingestion into a knowledge base, the three points reading did not settle, and how the knowledge base loader is designed around them."
type: adr
category: integration
tags:
  - adr
  - aws
  - bedrock
  - knowledge-base
  - loaders
status: accepted
created: 2026-12-12
updated: 2026-12-24
author: zircote
project: mif-release
audience:
  - developers
  - architects
related:
  - ADR-001-seven-versioned-interfaces.md
---

# ADR-008: Amazon Bedrock Knowledge Base Ingestion

## Status

Accepted by the owner on 2026-12-12, with one limit: direct ingestion on a
managed knowledge base is stated in the documentation and has not been run.
The loader is run against a real knowledge base before version 1.0. The
open points are listed under Current Limitations.

## Context

### Background and Problem Statement

The knowledge base loader sends one document for each record to an
Amazon Bedrock managed knowledge base. The build plan asks whether direct
ingestion applies to a managed knowledge base's Custom data source, what
its limits are, and what the metadata file format is for the Amazon S3
route.

All pages below were read on 2026-12-12. The base for user guide pages is
`https://docs.aws.amazon.com/bedrock/latest/userguide/` and for API pages
`https://docs.aws.amazon.com/bedrock/latest/APIReference/`.

**Managed knowledge base** (`kb-managed-create.html`,
`kb-managed-customize-ingestion.html`, `API_agent_CreateKnowledgeBase.html`,
`API_agent_KnowledgeBaseConfiguration.html`)

- AgentCore manages storage, indexing, and retrieval for a managed
  knowledge base.
- The knowledge base configuration type has the values `VECTOR`, `KENDRA`,
  `SQL`, and `MANAGED`. `MANAGED` creates a managed knowledge base.
- The console's data source types include Amazon S3 and Custom.
- Chunking value `NONE` treats each document as a single chunk. The
  chunking strategy cannot be changed after the data source is connected.
- Retrieval uses the Retrieve API with `managedSearchConfiguration`.

**Data source types** (`API_agent_DataSourceConfiguration.html`)

- Values: `S3`, `WEB`, `CONFLUENCE`, `SALESFORCE`, `SHAREPOINT`, `CUSTOM`,
  `REDSHIFT_METADATA`, `MANAGED_KNOWLEDGE_BASE_CONNECTOR`.

**Direct ingestion** (`kb-direct-ingestion.html`,
`kb-direct-ingestion-add.html`, `custom-data-source-connector.html`,
`API_agent_IngestKnowledgeBaseDocuments.html`)

- Supported data source types are Amazon S3 and Custom.
- A custom data source does not need a sync.
- Request: `PUT /knowledgebases/{knowledgeBaseId}/datasources/{dataSourceId}/documents`.
- Body: `documents`, an array of documents, and an optional `clientToken`
  of 33 to 256 characters.
- An inline text document has `custom.customDocumentIdentifier.id`,
  `custom.sourceType` of `IN_LINE`, and `custom.inlineContent` of type
  `TEXT` with `textContent.data`.
- Inline text has a maximum length of 5242880
  (`API_agent_TextContentDoc.html`).
- The response is HTTP 202 with `documentDetails`. Each has a `status`,
  such as `STARTING`, `PENDING`, `IN_PROGRESS`, `INDEXED`,
  `PARTIALLY_INDEXED`, `FAILED`, `IGNORED`, or `NOT_FOUND`
  (`API_agent_KnowledgeBaseDocumentDetail.html`).
- A document whose identifier already exists is overwritten with the new
  content.

**Inline metadata** (`API_agent_DocumentMetadata.html`,
`API_agent_MetadataAttribute.html`, `API_agent_MetadataAttributeValue.html`)

- `type` is `IN_LINE_ATTRIBUTE` or `S3_LOCATION`.
- `inlineAttributes` holds 1 to 50 attributes.
- A key is 1 to 200 characters.
- A value has a type of `BOOLEAN`, `NUMBER`, `STRING`, or `STRING_LIST`.
- A string value is 1 to 2048 characters. A string list has 1 to 10 items,
  each 1 to 2048 characters.

**Reading documents back** (`API_agent_GetKnowledgeBaseDocuments.html`,
`API_agent_ListKnowledgeBaseDocuments.html`)

- Get takes 1 to 10 identifiers. List returns pages of up to 1000.
- Both return the identifier, status, status reason, and update time.
  Neither returns metadata or content.

**Amazon S3 route** (`s3-data-source-connector.html`, `kb-metadata.html`)

- The metadata file has the name of its source file with `.metadata.json`
  appended, and sits in the same folder.
- Its shape is `{"metadataAttributes": {...}}`. A value may be a plain
  value, or an object with `value` (`type` and the typed field) and
  `includeForEmbedding`.
- The file must not exceed 10 KB.

**Retrieval** (`API_agent-runtime_KnowledgeBaseRetrievalResult.html`,
`API_agent-runtime_Retrieve.html`)

- Each retrieval result has a `metadata` map of attribute names to values.
- A metadata `filter` is shown under `vectorSearchConfiguration`, and a
  `filter` field appears in the syntax of `managedSearchConfiguration`.

**Quotas** (<https://docs.aws.amazon.com/general/latest/gr/bedrock.html>,
read through a summary of part of the page)

- Files to ingest per `IngestKnowledgeBaseDocuments` job: 25.
- Total payload size per `IngestKnowledgeBaseDocuments` request: 6 MB.
- `IngestKnowledgeBaseDocuments` requests per second: 5.

### Current Limitations

A first reading on 2026-12-12 left three points open. A second reading the
same day, of pages and a source the first did not cover, settled two and
narrowed the third.

1. **Direct ingestion on a managed knowledge base: stated, not yet run.**
   The Custom connector page for managed knowledge bases
   (`kb-managed-ds-custom.html`) says that after the custom data source is
   set up, documents are added to it and ingested directly, and that a
   custom data source needs no sync. It links to the direct ingestion
   pages. The data source is created with type
   `MANAGED_KNOWLEDGE_BASE_CONNECTOR` and connector type `CUSTOM`. One
   sibling page (`kb-managed-connect-ds.html`) leaves `CUSTOM` out of its
   list of connector types, so the documentation is not fully consistent.
   Not stated: which `dataSourceType` a document carries for such a data
   source. `CUSTOM` is the only value that fits. A run against a real
   knowledge base confirms both.
2. **Documents per request: settled at 10.** The API reference and the
   service model the AWS SDK validates against
   (`botocore/data/bedrock-agent/2023-06-05/service-2.json`, list
   `KnowledgeBaseDocuments`, `max` 10) agree. The user guide and the quotas
   page say 25. A client built on the SDK cannot send more than 10, so 10
   is the limit that binds.
3. **Reading the version back: a route exists.** Get and List return the
   identifier, status, and update time, and no metadata or content; the
   service model confirms `KnowledgeBaseDocumentDetail` has no such member.
   The Retrieve API does return each result's metadata, and
   `ManagedSearchConfiguration` takes a `filter` of type `RetrievalFilter`
   with `numberOfResults` from 1 to 100
   (`API_agent-runtime_ManagedSearchConfiguration.html`). For managed
   knowledge bases `equals`, `in`, `notIn`, `greaterThan`, and `lessThan`
   are supported; `startsWith` and `stringContains` are not
   (`kb-test-config.html`). No page shows an example of a filter under
   `managedSearchConfiguration`, so this too is confirmed by a real run.

Still not stated on the pages read: the unit of the 5242880 limit, and any
per-chunk limit on metadata. The design below does not depend on either.

## Decision Drivers

### Primary Decision Drivers

1. **A repeat run changes nothing**: the permanent key is the document
   identifier, and a repeat ingestion overwrites with the same content.
2. **Never delete**: a retired record's document is updated with status
   retired.
3. **Drift must be able to tell which release a knowledge base holds**.
4. **Stay inside documented limits under either reading**.

### Secondary Decision Drivers

1. **The loader writes to the knowledge base only**: it creates no
   knowledge base, data source, gateway, or role.
2. **Tests run without an AWS account**, against recorded responses.

## Considered Options

### Option 1: Direct ingestion to a Custom data source, with safe defaults (proposed)

**Description**: Send inline text documents in batches. Keep limits as
configuration. Read the version back through retrieval or a marker.

**Technical Characteristics**:

- One inline text document per record. The identifier is the permanent key.
- Metadata as inline attributes: entity type, notation, status, parent,
  bound records, and the release version. The loader rejects, in `plan`, a
  record that would exceed 50 attributes, a 2048 character string, or a 10
  item string list.
- Batch size is configuration with default 10, which is valid under both
  documented figures. A batch is also split to stay under 6 MB.
- No `DeleteKnowledgeBaseDocuments` call exists in the loader.
- Ingestion is polled with Get until each document reaches a final status.
- For `drift`, the release version is read back by retrieval with a
  metadata filter, or from a marker document whose text states the release
  version and the keys it holds. The choice is fixed when the loader is
  built.

**Advantages**:

- No sync step and no bucket.
- Safe under both readings of the batch limit.

**Disadvantages**:

- Rests on point 1 above, which is unverified.
- Reading the version back needs retrieval permission as well as ingestion
  permission.

**Risk Assessment**:

- **Technical Risk**: Medium. Point 1 may prove false for managed
  knowledge bases.
- **Schedule Risk**: Low for the first build, which uses recorded
  responses.
- **Ecosystem Risk**: Medium. The managed knowledge base is a recent
  service and its documentation has gaps.

### Option 2: Amazon S3 route only

**Description**: Lay out `knowledge/` so a bucket holding it can be synced,
and ship no loader.

**Technical Characteristics**:

- One text file per record with a `.metadata.json` file beside it, each
  under 10 KB.
- A sync is started by the adopter.

**Advantages**:

- Documented for managed knowledge bases through the S3 data source.
- No dependence on point 1.

**Disadvantages**:

- The owner's first build includes a knowledge base loader.
- A sync removes documents that leave the bucket, which the adopter must
  keep in mind.

**Disqualifying Factor**: The first build must deliver the loader. This
route is kept as well, not instead.

**Risk Assessment**:

- **Technical Risk**: Low.
- **Schedule Risk**: Low.
- **Ecosystem Risk**: Low.

## Decision

Proposed:

- **Route.** The loader uses direct ingestion to a managed knowledge
  base's Custom connector, as in Option 1. The `knowledge/` output is also
  laid out for the Amazon S3 route, with a `.metadata.json` file beside
  each document, so a bucket holding it can be synced with no loader. The
  Amazon S3 route is documented for managed knowledge bases without
  qualification, so an adopter has a working route even if direct
  ingestion fails on a real run. The output's check rejects a metadata
  file over 10 KB.
- **Batches.** At most 10 documents for each request. The loader also
  keeps a request under 6 MB and a document's text under 5242880 bytes,
  which is within the limit whether it counts bytes or characters.
- **Metadata.** Every document carries the permanent key, the release
  version, and a checksum of its text and metadata, with the attributes
  the profile names. A profile that names more than 47 attributes, or a
  value past a documented limit, fails `check`, not `apply`.
- **Plan and drift.** Presence and status come from List. The release
  version and the checksum come from Retrieve with an `in` filter on the
  permanent key, up to 100 keys for each request. Comparing checksums
  makes `plan` exact: a record whose checksum matches is unchanged and is
  not sent again.
- **If the version cannot be read back.** `drift` then reports presence
  and status only and says so in the document, and `plan` treats every
  record as an update. Overwriting by identifier keeps that safe.
- **What stays open.** The first run against a real managed knowledge
  base confirms direct ingestion, the `dataSourceType` value, and the
  filter. That run needs an AWS account and a knowledge base from an
  adopter. It is a measure for version 1.0, not for the first build.

## Consequences

### Positive

1. **Two routes**: an adopter whose knowledge base does not accept direct
   ingestion can still sync from a bucket.
2. **No reliance on the higher batch figure**.

### Negative

1. **Unverified core assumption**: the loader's main path is proven only
   against recorded responses in the first build. The loader's reference
   page says so.
2. **Extra permission for drift**: reading the version back uses the
   retrieval API.

### Neutral

1. The loader provisions nothing. The knowledge base, its data source with
   chunking set to none, and its roles are the adopter's.

## Decision Outcome

For the first build, the decision is met when the loader passes the loader
conformance kit against recorded responses, with a second `apply` changing
nothing and `drift` reporting nothing after `apply`.

Before version 1.0, it is met when `plan`, `apply`, and `drift` run against
a real managed knowledge base, end with no drift, and a retrieval returns a
record with the release version in its metadata.

Mitigations:

- Limits are constants with their source page named beside them.
- If point 1 proves false, the loader's `describe` states the supported
  knowledge base types and the Amazon S3 route is the documented path.

## Related Decisions

- [ADR-001: Seven Versioned Interfaces Lead the Build](ADR-001-seven-versioned-interfaces.md) - the loader contract and the rule that a loader never deletes.

## Links

- [Create a managed knowledge base](https://docs.aws.amazon.com/bedrock/latest/userguide/kb-managed-create.html) - read 2026-12-12.
- [Ingest changes directly into a knowledge base](https://docs.aws.amazon.com/bedrock/latest/userguide/kb-direct-ingestion.html) - read 2026-12-12.
- [Ingest documents directly into a knowledge base](https://docs.aws.amazon.com/bedrock/latest/userguide/kb-direct-ingestion-add.html) - read 2026-12-12.
- [IngestKnowledgeBaseDocuments](https://docs.aws.amazon.com/bedrock/latest/APIReference/API_agent_IngestKnowledgeBaseDocuments.html) - read 2026-12-12.
- [DocumentMetadata](https://docs.aws.amazon.com/bedrock/latest/APIReference/API_agent_DocumentMetadata.html) - read 2026-12-12.
- [GetKnowledgeBaseDocuments](https://docs.aws.amazon.com/bedrock/latest/APIReference/API_agent_GetKnowledgeBaseDocuments.html) - read 2026-12-12.
- [Amazon S3 data source connector](https://docs.aws.amazon.com/bedrock/latest/userguide/s3-data-source-connector.html) - read 2026-12-12.
- [KnowledgeBaseRetrievalResult](https://docs.aws.amazon.com/bedrock/latest/APIReference/API_agent-runtime_KnowledgeBaseRetrievalResult.html) - read 2026-12-12.
- [Connect to your knowledge base through AgentCore Gateway](https://docs.aws.amazon.com/bedrock/latest/userguide/kb-gateway-target.html) - read 2026-12-12.
- [Amazon Bedrock endpoints and quotas](https://docs.aws.amazon.com/general/latest/gr/bedrock.html) - read in part 2026-12-12.

## More Information

- **Date:** 2026-12-12
- **Source:** The AWS pages listed under Links and in Context, read 2026-12-12. The pages were read through a fetch tool that extracts text, so exact wording is checked again when the loader is built.
- **Related ADRs:** 001

## Audit

### 2026-12-12

**Status:** Pending

**Findings:**

| Finding | Files | Lines | Assessment |
|---------|-------|-------|------------|
| Direct ingestion on a managed knowledge base's Custom data source | - | - | not stated on the pages read; needs a real run |
| Documents per request: 10 in the API reference, 25 in the user guide and quotas | - | - | conflict; default 10 |
| Get and List return no metadata | - | - | the loader reads the version back through Retrieve with a metadata filter; the request shape is unverified |
| Loader built against a stand-in | crates/mif-release-loader-kb | - | passes the loader kit over a simulated service written from the API reference. The real transport runs the `aws` command, which was not installed where the loader was built, so neither the service nor the command line has been exercised. `docs/reference/loaders/kb.md` lists each unverified point |
| No AWS account or knowledge base available | - | - | needed from an adopter before version 1.0 |

**Summary:** The request shape, metadata limits, and the S3 metadata file
format are settled. Three points are not, and one of them needs a real
knowledge base.

**Action Required:** Run the loader against a real knowledge base before version 1.0, on the owner's go-ahead. The loader is built; its read-back for `drift` follows this record and is tested only against the stand-in.

### 2026-12-24

**Status:** Pending

**Findings:**

| Finding | Files | Lines | Assessment |
|---------|-------|-------|------------|
| The record moved from `docs/decisions/0008-*.md` to this file, references to other records took their three-digit numbers, and blank lines were added around lists. The owner approved the terminology and spacing changes on 2026-12-24 | `docs/adr/ADR-008-amazon-bedrock-knowledge-base-ingestion.md` | - | wording and layout only |

**Summary:** The decision is unchanged. Only the record's wording, name, and layout changed, to follow the organization's style guide. The status is carried over from the entry of 2026-12-12.

**Action Required:** None.
