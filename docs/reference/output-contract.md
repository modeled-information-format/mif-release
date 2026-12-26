---
diataxis_type: reference
title: Output contract
description: What every output of a release declares and the rules it follows.
---

# Output contract

Interface version: 0.1.0

An output is one form of a release: one directory of the release, written by
one module. Every output in the repository is built to this contract, the
first ones included. None is a special case.

| Part | Where it is defined |
|---|---|
| Descriptor schema | `crates/mif-release-core/schemas/output-descriptor.schema.json` |
| Example descriptor | `docs/reference/examples/output-descriptor.json` |
| Rust trait | `Output` in `crates/mif-release-core/src/output.rs` |
| Registry, conformance kit, and template module | `crates/mif-release-emit/src/outputs/mod.rs`, `kit.rs`, and `outputs/template.rs` |

An output shapes a release into files. A loader carries a release into a
system. Something that needs a network call is a loader.

## What an output declares

Every output returns a descriptor. The `describe` command prints them.

| Field | Required | Meaning |
|---|---|---|
| `contractVersion` | Yes | The version of this contract the module implements. |
| `name` | Yes | The output's name, which is the name of the directory it owns in a release. |
| `version` | Yes | The output's own version. It changes when the shape of what the output writes changes. |
| `summary` | Yes | One sentence on what the output is for. |
| `reads` | Yes | The parts of the release model it reads. |
| `mapping` | Yes | Its own section of the profile, as a JSON Schema under `schema`. |
| `writes` | Yes | The files it writes, each as a `pattern` with a `mediaType` and an optional `description`. |
| `check` | Yes | How `verify` checks what it wrote: a `kind` and a `description`. |
| `carriesVersion` | No | Where in its files it writes the release version, or null when the form has no place for one. Absent means the same as null. |
| `referencePage` | Yes | The path of its reference page, under `docs/reference/outputs/`. |

### `reads`

An output reads the release model only. It never reads the source MIF bundle or
another output's files.

| Value | What it is |
|---|---|
| `identity` | The release version and previous version, the source commit and its date, the profile, and the ontology |
| `records` | The selected records: permanent key, notation and earlier notations, type, release status, attributes, body text, and the JSON-LD projection |
| `relationships` | The relationships the profile carries, with a permanent key at each end |
| `ontology` | The resolved ontology chain and the schema of each selected type |
| `profile-contract` | For each type, the contract attributes and the attributes left out |

### `mapping`

The schema describes the output's section under `outputs` in the profile.
Every property has a default, so a profile that gives an empty section still
gets a sensible result.

### `writes`

A pattern is relative to the output's own directory. `*` matches within one
path segment. `{type}`, `{relationship}`, and `{key}` stand for an entity
type, a relationship type, and a permanent key.

### `check`

| Kind | The check |
|---|---|
| `json-schema` | Each file validates against a JSON Schema |
| `xml-schema` | Each file validates against an Extensible Markup Language (XML) schema |
| `shapes` | The data conforms to a shapes file in the repository |
| `round-trip` | Each file projects back to its record without loss |
| `meta-schema` | Each file is itself a valid schema |
| `structural` | A check written in the module, described in its reference page |

## Rules

Every output follows these. The output conformance kit checks each one and
reports an unmet rule by its name.

| Rule | Name in the kit | Statement |
|---|---|---|
| 1 | `deterministic` | The same release model always produces the same bytes. |
| 2 | `own-directory` | It writes nothing outside its own directory, every file it writes matches a declared pattern, and every file is listed in the manifest. |
| 3 | `every-record` | Every record the profile selects for it appears, keyed by the permanent key. |
| 4 | `carries-version` | It carries the release version in what it writes, where the form has a place for one. |
| 5 | `passes-own-check` | What it writes passes its own declared check. |
| 6 | `documented` | It has a reference page, a section in the fixture profile, and a committed expected result. |
| 7 | `fails-with-problem` | It fails with a problem details document that names the record and attribute at fault. |

## Adding an output

Adding an output touches four places. Nothing else in the code changes.

| Place | What is added |
|---|---|
| `crates/mif-release-emit/src/outputs/<name>.rs` | A new module, copied from the template: the descriptor, the function that shapes the files, and the check |
| `crates/mif-release-emit/src/outputs/mod.rs` | One line in the list of outputs, which declares the module and registers it |
| `fixtures/vault/release-profile.yaml` | The output's section under `outputs` |
| `docs/reference/outputs/<name>.md` | The output's reference page |

The committed expected result under `fixtures/expected/release/` is written
by the test suite and added with them. `scripts/check-output-addition.sh`
fails if a change that adds an output touches any other file. The guide is
[Add an output](../how-to/add-an-output.md).

## Versions

| Change | Effect |
|---|---|
| A new output | No interface version changes. A release that holds it lists it in the manifest, and readers ignore directories they do not know. |
| An output removed, or its major version raised | A major change to the release format |
| A new required field in the descriptor, or a new rule | A major change to this contract |
| A new optional field in the descriptor | A minor change to this contract |

## Outputs in the first build

| Output | Built from | Checked by |
|---|---|---|
| `graph` | The projection of each record | Round trip back to the record |
| `tables` | The profile's column mapping | The emitted JSON Schemas |
| `vocab` | Types with a hierarchy; each record a concept with its notation and broader link | A shapes file in the repository |
| `archimate` | The profile's element mapping | The exchange format's published schema, version 3.1 |
| `policy` | Records, bindings, and the release version | Its JSON Schema, and a load into the policy engine in tests |
| `knowledge` | Each record's text and the profile's choice of metadata attributes | Every record has exactly one document and one metadata file, and each metadata file carries the release version and its document's checksum |
| `schema` | The profile and the table definitions | A meta-schema check |
