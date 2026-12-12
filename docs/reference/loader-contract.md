---
diataxis_type: reference
title: Loader contract
description: The four verbs of a loader, the documents each returns, the rules every loader follows, and the process protocol.
---

# Loader contract

Interface version: 0.1.0

A loader carries one release to one kind of target. Data flows one way, from a
release to the target. A loader never writes back to the source and never
deletes in its target.

| Part | Where it is defined |
|---|---|
| Document schema | `crates/mif-release-core/schemas/loader-documents.schema.json` |
| Example documents | `docs/reference/examples/loader-description.json`, `loader-plan.json`, `loader-result.json`, `loader-drift.json` |
| Rust trait, document types, and conformance kit | `crates/mif-release-loader/`, written in the loader kit stage against this page |

## Verbs

| Verb | Does | Changes the target | Returns |
|---|---|---|---|
| `describe` | States the loader's name, the contract version it implements, the parts of a release it reads, and the configuration it needs | No | A description document |
| `plan` | Compares the release with the target and lists what it would create, update, and retire | No | A plan document |
| `apply` | Makes its own plan and carries it out | Yes | A result document |
| `drift` | Lists where the target differs from the release it claims to hold | No | A drift document |

Every document carries a `document` field that names its kind:
`description`, `plan`, `result`, or `drift`.

## Rules

Every loader follows these. The loader conformance kit checks each one and
reports an unmet rule by its name.

| Rule | Name in the kit | Statement |
|---|---|---|
| 1 | `reads-verified-release` | It reads a published, verified release, never a working tree. The command line verifies the release before it runs a loader. |
| 2 | `matches-on-key` | It matches on the permanent key, never on a name or a notation. |
| 3 | `never-deletes` | It creates or updates; it retires what the release retires; it never deletes. |
| 4 | `records-version` | It records the release version in the target, or in its own output where the target has no place for it. |
| 5 | `idempotent` | A second `apply` of the same release changes nothing, and `drift` straight after `apply` reports nothing. |
| 6 | `credentials-from-environment` | It takes credentials only from the environment at run time, and writes none to any document, log, or file. |
| 7 | `fails-with-problem` | It reports every failure as a problem details document, as `mif-problem` defines it. |

## Items

Most loaders hold one item in the target for each record, identified by the
permanent key. A loader whose target is a whole artifact, such as a bundle or
a set of pages, identifies each item by a path and leaves the key out.

| Field | Required | Meaning |
|---|---|---|
| `action` | Yes | `create`, `update`, `retire`, or `unchanged`. There is no delete. |
| `id` | Yes | What the target calls the item: the permanent key where the target holds records, otherwise a path within the target. |
| `key` | No | The permanent key, for a record item. |
| `type` | No | The record's entity type. |
| `notation` | No | The record's notation, for people reading the plan. |
| `attributes` | No | For an update: the names of the attributes that differ. Names only, never values. |
| `reason` | No | A sentence on why the action is needed. |

A `retire` updates the item to the release status retired. The item stays in
the target.

## Description document

| Field | Required | Meaning |
|---|---|---|
| `document` | Yes | `description` |
| `contractVersion` | Yes | The version of this contract the loader implements. |
| `loader` | Yes | The loader's `name` and `version`. |
| `summary` | Yes | One sentence on what the loader does. |
| `reads` | Yes | The outputs of a release it reads, by name. It always reads the manifest. |
| `configuration` | Yes | A JSON Schema for its configuration file. |
| `environment` | Yes | The environment variables it reads: each with a `name`, whether it is `required`, whether it is a `secret`, and its `purpose`. |
| `matchesOn` | Yes | `permanent-key` |
| `recordsVersionIn` | Yes | Where it records the release version. |

## Plan document

| Field | Required | Meaning |
|---|---|---|
| `document` | Yes | `plan` |
| `contractVersion` | Yes | The contract version. |
| `loader` | Yes | The loader's name. |
| `release` | Yes | The release: its `version` and the checksum of its manifest, `manifestSha256`. |
| `target` | Yes | The target, as the configuration names it. Never a credential. |
| `targetRelease` | Yes | The release version the target says it holds now, or null. |
| `items` | Yes | The items, sorted by `id`. Items with the action `unchanged` may be left out. |
| `summary` | Yes | Counts: `create`, `update`, `retire`, and `unchanged`. |

## Result document

| Field | Required | Meaning |
|---|---|---|
| `document` | Yes | `result` |
| `contractVersion`, `loader`, `release`, `target` | Yes | As in a plan. |
| `ok` | Yes | True when every planned action was carried out. |
| `items` | Yes | One entry for each action taken: the `action`, the `id`, the `key` where there is one, and the `outcome`: `done`, `failed`, or `skipped`. |
| `summary` | Yes | Counts of what was done. A second `apply` of the same release reports zero for `create`, `update`, and `retire`. |
| `problems` | Yes | A problem details document for each failure: `type`, `title`, `status`, `detail`, and `instance`. |

## Drift document

| Field | Required | Meaning |
|---|---|---|
| `document` | Yes | `drift` |
| `contractVersion`, `loader`, `release`, `target` | Yes | As in a plan. |
| `targetRelease` | Yes | The release version the target says it holds, or null. |
| `inSync` | Yes | True when `differences` is empty. |
| `differences` | Yes | The differences, sorted by `id`, then `kind`, then `attribute`. |

Each difference:

| Field | Required | Meaning |
|---|---|---|
| `kind` | Yes | `missing`: in the release, not in the target. `unexpected`: in the target, not in the release. `changed`: in both, and different. `version-mismatch`: the target claims another release. |
| `id` | Yes | The item. |
| `key` | No | The permanent key, for a record item. |
| `attribute` | No | The attribute that differs. |
| `detail` | No | A sentence. It never carries a credential. |

An `unexpected` item is reported and left alone. The loader does not delete it.

## Configuration and credentials

A loader's configuration is a file the adopter writes. It names the target and
the loader's options. It never holds a credential. Credentials come from the
environment variables the description document lists, at run time, and appear
in no document, log, or file the loader writes.

## The two forms of the contract

The contract is specified twice with the same documents.

| Form | Use |
|---|---|
| A Rust trait | The loaders in this repository implement it. |
| A process protocol | A loader outside this repository, in any language. |

### Process protocol

A loader is an executable.

```text
<loader> <verb> [--release <dir>] [--config <file>]
```

| Part | Rule |
|---|---|
| `<verb>` | `describe`, `plan`, `apply`, or `drift` |
| `--release` | A release directory. Required for every verb except `describe`. The loader may assume it has been verified. |
| `--config` | The loader's configuration file, in YAML or JSON. Required for every verb except `describe`. |
| Standard output | Exactly one document for the verb, as JSON, and nothing else. |
| Standard error | On failure, one problem details document as JSON. Otherwise free for logs. |
| Exit code | The codes of the [Command line](command-line.md#exit-codes). 0 for success; 1 when `drift` reports a difference or `apply` could not carry out every action; 4 for invalid input; 5 when the target cannot be reached. |
| Environment | The variables its description document lists. |

The first build implements the trait. Running a loader through the process
protocol from `mif-release load` is later work; the protocol is stated in full
here so that such a loader can be written now.

## Versions

| Change | Effect on this contract |
|---|---|
| A new optional field in a document | Minor |
| A new verb, a new rule, a new required field, or a field removed | Major |

## Loaders in the first build

| Loader | Target | Records the version in |
|---|---|---|
| `opa` | An Open Policy Agent (OPA) bundle | The bundle manifest's revision |
| `site` | Static pages and Confluence page bodies with a page manifest | Every page and the page manifest |
| `kb` | An Amazon Bedrock managed knowledge base | A metadata attribute on every document |
