# Sample responses

These files are **not recordings of a real service**. No AWS account was
available when the loader was written. Each was written by hand from the
Amazon Bedrock API reference, read on 2026-12-12, to test how the loader
builds requests and reads responses without AWS.

| File | Written from |
|---|---|
| `ingest-request.json` | The request syntax of `IngestKnowledgeBaseDocuments`, as the input of `aws bedrock-agent ingest-knowledge-base-documents --cli-input-json`, for two records of the fixture release |
| `ingest-response.json` | The response syntax of `IngestKnowledgeBaseDocuments` |
| `list-page-1.json`, `list-page-2.json` | The response syntax of `ListKnowledgeBaseDocuments`, as two pages joined by `nextToken` |
| `get-response.json` | The response syntax of `GetKnowledgeBaseDocuments` |
| `retrieve-response.json` | The response syntax of `Retrieve` |

The identifiers, tokens, times, and scores are invented. The form of
`updatedAt`, and the metadata attribute
`x-amz-bedrock-kb-data-source-id` in `retrieve-response.json`, are
assumptions: the pages read do not show a sample response for a managed
knowledge base. A first run against a real knowledge base should replace
these files with what the service returns, with account identifiers removed.
