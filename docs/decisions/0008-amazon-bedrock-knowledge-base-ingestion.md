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
status: proposed
created: 2026-12-12
updated: 2026-12-12
author: zircote
project: mif-release
audience:
  - developers
  - architects
related:
  - 0001-seven-versioned-interfaces.md
---

# ADR-0008: Amazon Bedrock Knowledge Base Ingestion

## Status

Proposed. Three points could not be settled by reading. They are listed
under Current Limitations.

## Context

### Background and Problem Statement

The knowledge base loader sends one document for each record to an AWS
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

1. **Direct ingestion on a managed knowledge base is not stated**: no page
   read says that `IngestKnowledgeBaseDocuments` works, or does not work,
   on a managed knowledge base's Custom data source. The managed pages do
   not mention direct ingestion. The direct ingestion pages do not mention
   managed knowledge bases beyond a recommendation banner. This can be
   settled only by a run against a real knowledge base.
2. **Documents per request conflict**: the API reference says the
   `documents` array holds 1 to 10 items. The user guide and the quotas
   page say 25 for the API.
3. **Drift cannot read the version through the documents API**: Get and
   List do not return metadata, so the release version stored on a document
   cannot be read back that way.

Also not stated on the pages read: the unit of the 5242880 limit, any
per-chunk limit on metadata, and whether the filter operators under
`managedSearchConfiguration` match those under `vectorSearchConfiguration`.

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

- The loader uses direct ingestion to a Custom data source, as in Option 1.
- The `knowledge/` output is also laid out for the Amazon S3 route, with a
  `.metadata.json` file beside each document, so a bucket can be synced
  with no loader. The output's check rejects a metadata file over 10 KB.
- Batch size is configuration, default 10.
- The release version travels as a metadata attribute on every document.
  `drift` reads it back through retrieval with a metadata filter, or from a
  marker document. This is fixed when the loader is built.
- Point 1 is settled only by a run against a real managed knowledge base.
  That needs an AWS account and a knowledge base from an adopter. It is a
  measure for version 1.0, not for the first build.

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

- [ADR-0001: Seven Versioned Interfaces Lead the Build](0001-seven-versioned-interfaces.md) - the loader contract and the rule that a loader never deletes.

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
- **Related ADRs:** 0001

## Audit

### 2026-12-12

**Status:** Pending

**Findings:**

| Finding | Files | Lines | Assessment |
|---------|-------|-------|------------|
| Direct ingestion on a managed knowledge base's Custom data source | - | - | not stated on the pages read; needs a real run |
| Documents per request: 10 in the API reference, 25 in the user guide and quotas | - | - | conflict; default 10 |
| Get and List return no metadata | - | - | drift reads the version another way; to fix at build |
| No AWS account or knowledge base available | - | - | needed from an adopter before version 1.0 |

**Summary:** The request shape, metadata limits, and the S3 metadata file
format are settled. Three points are not, and one of them needs a real
knowledge base.

**Action Required:** Owner to note the open points; fix the drift read-back when the loader is built; run against a real knowledge base before version 1.0.
