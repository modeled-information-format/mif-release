---
diataxis_type: reference
title: Source contract
description: What a MIF bundle must provide for mif-release to release it.
---

# Source contract

Interface version: 0.2.0

The source contract states what a MIF bundle must provide to be released. A MIF bundle
that meets it can be released by any profile written for its ontology. The
`check` command tests a MIF bundle against this contract.

| Part | Where it is defined |
|---|---|
| Record schema | `crates/mif-release-core/schemas/source-record.schema.json` |
| Rules that depend on the profile | This page, checked by `mif-release check` |
| Fixture | `fixtures/vault/` |

## What a MIF bundle provides

| Item | Rule |
|---|---|
| Records | Markdown documents that are valid Modeled Information Format (MIF) documents. Each has an ontology pin and an entity block whose type the profile selects. |
| Permanent key | The document's `id`. It never changes and is never reused. Every consumer matches on it. |
| Notation | The `entity_id` in the entity block. It is the identifier people read. It may change. |
| Status | An attribute of the entity block that the profile names, with the profile's mapping of its values to the four release statuses. |
| Ontology corpus | A directory of ontology definitions in the MIF bundle, as `mif-ontology` reads them. |
| Profile | `release-profile.yaml` at the root of the source repository. See [Profile](profile.md). |
| Consumer registry | `consumers.yaml` at the root. Optional; a missing file is an empty registry. See [Consumer registry](consumer-registry.md). |
| History | Git tags mark releases, so the previous release can be rebuilt or fetched for comparison. |

## Record

The record schema applies to the JavaScript Object Notation for Linked Data
(JSON-LD) projection of a document, which `mif-frontmatter` produces. It adds
to the MIF document schema; it does not replace it.

| Field | Required | Rule |
|---|---|---|
| `@id` | Yes | The permanent key in its Internationalized Resource Identifier (IRI) form, `urn:mif:<uuid>`. The frontmatter holds the bare value as `id`. |
| `ontology` | Yes | The ontology pin, with an `id` and a `version`. |
| `ontology.id` | Yes | The profile's ontology, or an ontology whose `extends` chain reaches it. |
| `ontology.version` | Yes | A version the profile accepts, or the word `latest`. See [The ontology pin](#the-ontology-pin). |
| `entity` | Yes | The entity block. |
| `entity.name` | Yes | The record's name. |
| `entity.entity_type` | Yes | An entity type the profile selects. A document of any other type is not a record and is skipped. |
| `entity.entity_id` | Yes | The notation. Unique among the records of one release. |

Example frontmatter, from the fixture:

```yaml
id: 64a5548b-7f07-50bc-9878-81a825b97b9e
type: semantic
created: "2026-03-09T09:00:00Z"
namespace: _semantic/constraints
title: Crew rest between duties
ontology:
  id: enterprise-architecture
  version: "0.4.0"
entity:
  name: Crew rest between duties
  entity_type: constraint
  entity_id: C-001
  statements:
    - The roster shall give each crew member at least eleven hours of rest between duties.
  constraint_type: regulatory
  hardness: hard
  status: active
  scope:
    - VO.2
```

## Rules `check` applies

`check` reports each failure as a problem details document that names the
file, the permanent key, and the attribute at fault.

| Rule | Failure |
|---|---|
| Each selected document parses, projects, and round-trips without loss. | The error `mif-frontmatter` reports. |
| Each projection is a valid MIF document. | The violations `mif-schema` reports. |
| Each projection meets the record schema. | The violations, by field. |
| The ontology pin names the profile's ontology or one that extends it, at an accepted version or at `latest`. | The pin and the versions accepted. |
| The entity block is valid for its entity type in the ontology. | The attribute and the ontology's rule. |
| The status attribute holds a value the profile maps. | The value and the mapped values. |
| No two records share a permanent key. | Both files. |
| No two records share a notation, and no notation equals an earlier notation of another record. | Both files. |
| Every reference resolves: a parent, a successor, and each end of a relationship names a record in the selection. A reference or an earlier notation is text: YAML reads `1.2` without quotes as a number, which names nothing. | The reference and where it is. |
| No selected folder, and no symbolic link in one, leads out of the source. A link that stays inside is followed, and what it leads to is read once. | The link. The finding is `outside-source`. |
| A hierarchy has no cycle. | The records in the cycle. |

## The ontology pin

A record's `ontology.version` takes one of two forms.

| Form | Meaning | What `check` does |
|---|---|---|
| A version number, for example `"0.4.0"` | The record was written against that version of the ontology. | Fails the record when the profile's `ontology.versions` does not accept the number. |
| `latest` | The version of the ontology definition the MIF bundle holds at the commit being released. | Nothing more for the record. The MIF bundle's definition is checked once against the profile's `ontology.versions`. |

`latest` is a value of MIF 1.5.0 (specification section 4.3). A record that
uses it does not change when the ontology's version rises. Any other word is
not a valid MIF document.

A release never says `latest`. The manifest's `ontology.version` is the exact
version of the definition at the released commit, and each record an output
carries has its pin written as that exact version. A release built from
records that say `latest` and one built from records that give that number are
the same, byte for byte.

## Permanent key and notation

| | Permanent key | Notation |
|---|---|---|
| Held in | The document `id` | `entity.entity_id` |
| Form | A universally unique identifier (UUID) | Whatever the MIF bundle's convention is, for example `VO.2` or `C-001` |
| May change | Never | Yes, for example when a record moves to another parent |
| Used by consumers to | Match records | Show to people |
| In a release | The key of every record in every output | An attribute of the record, with its earlier notations |

A reference in the source may hold either. The profile says which, with
`refersTo`. A release always carries the permanent key.

## Status

A release uses four statuses. The profile maps each value of the source's
status attribute to one of them.

| Release status | Meaning |
|---|---|
| `proposed` | Under development or review. Not yet in force. |
| `accepted` | In force. |
| `retiring` | In force, with an end planned. |
| `retired` | No longer in use. The record stays in every later release with this status and is never deleted. |

## History

A release is marked by a git tag: the profile's `tagPrefix` followed by the
release version, for example `v0.3.0`. To compare the source with the previous
release, `diff` and `build` either read a directory that holds the previous
release or rebuild it from the newest release tag.

## What the tool does not do

- It never edits a record, the profile, or the registry.
- It keeps no state of its own. The source, the releases, and each target hold all of it.
- It reads nothing outside the source repository and the directories it is given.
