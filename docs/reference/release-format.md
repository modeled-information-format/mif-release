---
diataxis_type: reference
title: Release format
description: The layout of a release directory, its manifest, and its change list.
---

# Release format

Interface version: 0.3.0

A release is a directory with a fixed layout and a manifest. Consumers and
loaders read only this. They never read the source MIF bundle.

| Part | Where it is defined |
|---|---|
| Manifest schema | `crates/mif-release-core/schemas/manifest.schema.json` |
| Change list schema | `crates/mif-release-core/schemas/changes.schema.json` |
| Index schema | `crates/mif-release-core/schemas/index.schema.json` |
| Examples | `docs/reference/examples/manifest.json`, `docs/reference/examples/changes.json` |

## Layout

| Path | Content | Written by |
|---|---|---|
| `manifest.json` | The release's identity and every other file with its size and checksum | The build |
| `changes.json` | Each change since the previous release | The build |
| `CHANGES.md` | The same list for people | The build |
| `index.json` | The release model in brief: each type's contract, and every record and relationship | The build |
| `graph/` | The canonical JSON-LD of every record | The `graph` output |
| `tables/` | Flat tables as comma-separated values (CSV) and JSON | The `tables` output |
| `vocab/` | The hierarchy as a Simple Knowledge Organization System (SKOS) vocabulary | The `vocab` output |
| `archimate/` | An ArchiMate Model Exchange File | The `archimate` output |
| `policy/` | Policy data: records, bindings, and the release version | The `policy` output |
| `knowledge/` | One text document for each record, named by its permanent key, with a metadata file beside it | The `knowledge` output |
| `schema/` | A JSON Schema for every table and for the manifest | The `schema` output |

Each directory belongs to one output, and the output's name is the directory's
name. A release holds only the outputs its profile asks for. The
[Output contract](output-contract.md) states what every output must do.

## Reading a release

1. Read `manifest.json` and check `formatVersion`. Accept any release whose major number you know.
2. Ignore directories, fields, and kinds of change you do not know. A new output is an additive change. `mif-release verify` does the same for a release of a later minor version.
3. Check each file you use against its `size` and `sha256` in the manifest, or run `mif-release verify`.
4. Match records on the permanent key. Treat the notation as a label.

## Same input, same bytes

The same source commit, profile, and tool version always produce the same
bytes.

| Rule | Detail |
|---|---|
| Ordering | Records are ordered by permanent key. Object members, table rows, and file lists have a fixed order. |
| Formatting | JSON is written with two-space indentation, a final newline, and no trailing spaces. Text is UTF-8 with line feeds. |
| Dates | No file carries the time of the build. The manifest's one date is the committer date of the source commit. |
| Paths | Relative to the release root, with forward slashes. |

## Manifest

| Field | Required | Meaning |
|---|---|---|
| `formatVersion` | Yes | The version of this interface the directory follows. |
| `release` | Yes | The release's identity. |
| `release.version` | Yes | The release version. This is the `version` a loader records in its target. |
| `release.previousVersion` | Yes | The release this one follows, or null for the first. `previousVersion` is null only once. |
| `release.date` | Yes | The committer `date` of the source commit, in Coordinated Universal Time. |
| `release.sourceCommit` | Yes | The `sourceCommit` the release was built from. |
| `release.sourceRepository` | No | The `sourceRepository`, when the build names one. |
| `profile` | Yes | The profile's `name`, `version`, and `interfaceVersion`. |
| `ontology` | Yes | The ontology's `id` and `version`. The version is always the exact version of the definition at the released commit, also when records say `latest`. |
| `tool` | Yes | The `name` and `version` of the tool that built the release. |
| `counts` | Yes | Counts of what the release holds. |
| `counts.records` | Yes | `records` by entity type: `total`, `proposed`, `accepted`, `retiring`, and `retired`. |
| `counts.relationships` | Yes | `relationships` by type. |
| `outputs` | Yes | Each output in the release, with its `name` and `version`. |
| `files` | Yes | Every file except `manifest.json` itself, sorted by path. |

Each entry of `files`:

| Field | Required | Meaning |
|---|---|---|
| `path` | Yes | Path relative to the release root. |
| `size` | Yes | Size in bytes. |
| `sha256` | Yes | The SHA-256 checksum, in lower case hexadecimal. |
| `mediaType` | Yes | The media type the output declares for the file. |
| `output` | No | The output that wrote it. Absent for the files at the release root: `changes.json`, `CHANGES.md`, and `index.json`. |

## Change list

`changes.json` lists each change since the previous release. The `diff`
command prints the same document before a version is chosen.

| Field | Required | Meaning |
|---|---|---|
| `formatVersion` | Yes | The version of this interface. |
| `version` | Yes | The release the list belongs to. Null in the output of `diff`. |
| `previousVersion` | Yes | The release compared with, or null for a first release. |
| `level` | Yes | The most severe level among the changes: `patch`, `minor`, or `major`; `initial` for a first release; `none` when nothing changed. |
| `breaking` | Yes | True when any change is major. |
| `minimumVersion` | Yes | The lowest version the next release may take. Null when a refusal stands or nothing changed. |
| `changes` | Yes | The changes, in the order stated under [Change kinds and levels](#change-kinds-and-levels). |
| `refusals` | Yes | Changes that may not be released at any level. Always empty in a published release. |

Each entry of `changes`:

| Field | Required | Meaning |
|---|---|---|
| `kind` | Yes | The kind of change. See the table below. |
| `level` | Yes | `patch`, `minor`, or `major`. |
| `breaking` | Yes | True when the level is major. |
| `key` | No | The permanent key of the record changed. Absent for a change to the contract or to an output. |
| `type` | No | The record's entity type, or the type whose contract changed. |
| `notation` | No | The record's notation after the change. |
| `attribute` | No | The attribute changed. |
| `relationship` | No | For a binding change: the relationship `type` and the permanent keys `from` and `to`. |
| `related` | No | For a `split`: the permanent keys of the successors. For a `merged`: the permanent keys of the records merged. For a `retired` record that names one successor: that successor's permanent key. |
| `from` | No | The value before. |
| `to` | No | The value after. |
| `summary` | Yes | One sentence a person can read. |
| `consumers` | Yes | The registered consumers the change affects, sorted. |

Each entry of `refusals` has a `kind`, a `summary`, and where known a `key`
and a `notation`.

## Index

`index.json` holds the release model in brief. The next release is compared
with it, so `diff` needs only the previous release directory, and a loader
reads it to find every record without reading an output it does not load.

| Field | Required | Meaning |
|---|---|---|
| `formatVersion` | Yes | The version of this interface. |
| `version` | Yes | The release version. |
| `types` | Yes | For each selected entity type: its `contract` attributes, the `statusAttribute`, and for a type with a hierarchy the `parentAttribute`. |
| `outputs` | Yes | The outputs of the release, each with its `name` and `version`, as the manifest lists them, and `mappingSha256`, the checksum of its mapping in the profile. A release of a format version below 0.3.0 has no `mappingSha256`. |
| `records` | Yes | Every record, ordered by permanent key. |
| `relationships` | Yes | Every relationship, each with its `type`, the permanent keys `from` and `to`, and whether it is a `binding`. |

Each entry of `records`:

| Field | Required | Meaning |
|---|---|---|
| `key` | Yes | The permanent key. |
| `type` | Yes | The entity type. |
| `notation` | Yes | The notation. |
| `earlierNotations` | Yes | Earlier notations. |
| `name` | Yes | The record's name. |
| `status` | Yes | The release status. |
| `parent` | Yes | The parent's permanent key, or null. |
| `successors` | Yes | The permanent keys of the records that replace this one. |
| `attributes` | Yes | The contract attributes, and any other attribute the profile gives a kind of change, as the source holds them. The status attribute holds the release status. |
| `sha256` | Yes | The checksum of the record's whole projection. A record whose checksum changed and whose contract attributes did not is a `correction`. |

## Change kinds and levels

These are the defaults. A profile may raise a level and may not lower one.

| Kind | What happened | Default level |
|---|---|---|
| `correction` | A change that alters no contract attribute | Patch |
| `record-added` | A record is new in the selection | Minor |
| `renamed` | A name changed, scope unchanged | Minor; major where a registered consumer lists the attribute under `values` |
| `redefined` | A definition or statement changed, scope unchanged | Minor; major where a registered consumer lists the attribute under `values` |
| `attribute-changed` | Another contract attribute changed | Minor; major where a registered consumer lists the attribute under `values` |
| `moved` | A record has another parent; its permanent key is kept | Minor; major where a registered consumer lists the parent attribute under `values` |
| `status-changed` | A status changed, other than to retired | Minor; major where a registered consumer lists the status attribute under `values`, or the change takes the record out of the `statuses` of a consumer that depends on the record's type |
| `binding-added` | A binding relationship was added | Minor; major where a registered consumer lists the relationship type under `relationships` |
| `binding-removed` | A binding relationship was removed | Minor; major where a registered consumer lists the relationship type under `relationships` |
| `strength-changed` | A rule's strength changed | Minor; major where a registered consumer lists the attribute under `values` |
| `split` | A record was retired and names more than one successor | Major |
| `merged` | Two or more records were retired and name the same successor | Major |
| `retired` | A record was retired and names no successor, or was retired and replaced: it names one successor that no other record retired in this release names | Major |
| `contract-attribute-removed` | An attribute left a type's contract | Major |
| `contract-attribute-renamed` | An attribute left a type's contract and another entered it with the same value on every record of the type, at least one of those values not null | Major |
| `contract-attribute-added` | An attribute entered a type's contract and is not the new name of another | Minor |
| `output-added` | An output entered the release | Minor |
| `output-removed` | An output left the release | Major |
| `output-reshaped` | An output's version rose by a major number, or by a minor number while its new version is below 1.0, or its mapping in the profile changed | Major |

| Refusal | What happened |
|---|---|
| `key-changed` | A record kept its notation and has another permanent key |
| `key-reused` | A permanent key now belongs to a record of another type, or its record was retired in the previous release and is no longer retired |
| `record-removed` | A record in the previous release is missing from the source. A record is retired, never removed. |

A record has at most one change of each kind for each attribute. A change to
the notation alone is `attribute-changed` on `entity_id`; a move reports the
new notation within it. A contract attribute that holds
earlier notations, successors, or a relationship is `attribute-changed` where
no other change states the difference. A record whose only differences lie
outside the contract has one `correction`. The bindings of a new record are part of its
`record-added`. A first release lists no changes, and its `minimumVersion` is
`0.0.0`.

A change to any attribute is raised to major when a registered consumer
lists the attribute under `values`, whatever kind the profile gives the
change. A consumer raises a change only when its `statuses` hold the
record's status: before or after the change for a change to an attribute,
after it for a binding added, and before it for a binding removed.

A profile's change rules cannot name `output-removed` or `output-reshaped`.
The profile schema lists the other 17 kinds, so the level of these two is
always major.

Changes that have a permanent key come first, ordered by key. Changes
without one, to a contract or to an output, come last. Within a key, and
among the changes without one, the order is by kind, in the order of the
table above; then by attribute, a change without an attribute first; then by
type; then by summary.

A change touches a consumer when it alters something the consumer's entry in
the registry depends on. See the [Consumer registry](consumer-registry.md).

## Version rules

| Rule |
|---|
| A release version has three numbers: major, minor, patch. |
| The first release of a model may take any version. Releases are numbered below 1.0 while the model is in development. |
| From 1.0 on, a major change raises the major number, a minor change the minor number, and a patch change the patch number. |
| Below 1.0, a major change raises the minor number, and the change list still marks it as breaking. |
| `build` refuses a version that is not above the previous release's. |
| `build` refuses a version lower than `minimumVersion`. |
| Where nothing changed, `minimumVersion` is null and `build` accepts any version above the previous release's. |
| `build` rejects a version with a pre-release or build-metadata part as invalid input, with exit code 4. |
| No sequence of changes yields a lower level than its most severe change. |
| A published release is never modified. A correction is a new release. |

## Versions of this interface

| Version | What changed |
|---|---|
| 0.3.0 | The kinds of change `contract-attribute-added` and `output-added`; `mappingSha256` for each output in `index.json`; `output-reshaped` also for a changed mapping. |
| 0.2.0 | `index.json` added to the layout. |
| 0.1.0 | The first version. |

| Change | Effect on `formatVersion` |
|---|---|
| A new output, a new optional manifest field, a new kind of change | Minor |
| An output removed or reshaped, a manifest field removed or given another meaning | Major |
