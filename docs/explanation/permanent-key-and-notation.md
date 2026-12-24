---
diataxis_type: explanation
title: Permanent key and notation
description: Why every record has two identifiers, why consumers match on the one people do not read, and what goes wrong when a system matches on the other.
---

# Permanent key and notation

Every record in a release has two identifiers. One is for systems and never
changes. The other is for people and may. This page explains why, and how
each output and loader carries the first.

## Two identifiers, two jobs

The permanent key is the document's `id`, a universally unique identifier
such as `2fb1765f-ff29-5858-873c-0e50e30c1bab`. It says nothing about the
record. That is its strength: nothing about the record can change in a way
that makes the key wrong.

The notation is the `entity_id` in the entity block, such as `HM.2` or
`C-005`. It is short, it can be said aloud, and it usually carries meaning.
In the fixture, `HM.2` is a capability under Harbour Maintenance, `HM`.
People use it in meetings, in documents, and in search.

## A notation is a label that may change

In the fixture history, Tide Signalling moves from Harbour Maintenance to
Vessel Operations. Its notation was `HM.2`. Under its new parent it becomes
`VO.4`. If the notation stayed `HM.2`, it would say something false about
where the capability sits, so it changes.

The key does not. The record is still `2fb1765f-…` before and after. For
this record the change list reports one change, `moved`, at the minor level,
and states the old notation in its summary. A consumer that matched on the key sees the
same record with a new parent and a new label.

## Earlier notations are kept

A notation that has been printed in a report or typed into a spreadsheet
does not stop being used on the day it changes. So the old one is kept. The
profile says where: in the fixture, the list `former_ids` in the entity
block. After the move, Tide Signalling holds `HM.2` there.

A release carries the list. The index gives each record its
`earlierNotations`, and the `tables` output can carry them in a column. A
person who looks up `HM.2` can be led to the record now called `VO.4`.

Earlier notations are also protected. `check` fails when a notation equals
an earlier notation of another record. `HM.2` cannot be given to a different
capability while Tide Signalling still lists it, so an old reference never
quietly points at the wrong record.

## Why a key is never reused

A consumer holds keys for a long time. A policy rule names one. A handbook
page has one in its address. If a key could later belong to a different
record, each of those references would go on working and mean something
else. No check on the consumer's side could notice.

So the tool refuses, at any version, the edits that would break the promise.
A record that keeps its notation and is given a new `id` is refused as
`key-changed`: every consumer would see one record vanish and a stranger
appear. A key that turns up on a record of another type, or on a retired
record that is put back into use, is refused as `key-reused`. A record that
disappears from the MIF bundle is refused as `record-removed`; a record is
retired, with its key kept, and never removed.

## What goes wrong when a system matches on notation or name

Matching on the notation looks reasonable, because it is the identifier
people see. It fails in two ways. Matching on the name fails in the first of
them whenever someone improves the wording.

On a move, the system sees `HM.2` disappear and `VO.4` appear. It treats one
record as a removal and an addition. Whatever it had attached to the record,
such as a review state, a link, or a cached answer, is orphaned.

On reuse, the failure is silent. If an old notation is one day given to a
new record, the system joins the old record's history onto the new one.

Matching on the key avoids both. This is why the loader contract makes
`matches-on-key` a rule, and why the conformance kit tests it by carrying a
release, then a later one in which records were renamed and moved, and
requiring that no record already held is planned as a create.

## How each output carries the key

Every output writes the key where its format puts identity, and the notation
where its format puts a label.

| Output | The permanent key is | The notation is |
|---|---|---|
| `graph` | The `@id` of each record, as `urn:mif:` and the key | An attribute of the record |
| `tables` | The `key` column; `parent`, and the ends of each relationship, are keys | The `notation` column |
| `vocab` | The end of each concept's address | `skos:notation` |
| `archimate` | The element's `identifier`, as `id-` and the key | A property |
| `policy` | The name each record is filed under; bindings hold keys | A member of the record |
| `knowledge` | The name of each document's file, and `key` in its metadata | `notation` in its metadata |

The MIF bundle itself may refer to a parent or to a bound record by notation,
because people write it. The profile says so with `refersTo`. Every such
reference is resolved to a key when the release is built, so no consumer has
to resolve a notation.

## How each loader carries the key

| Loader | Where the key is in the target |
|---|---|
| `tables` | In the files it copies. Its items are whole files, so it has no record items. |
| `opa` | In the policy data inside the OPA bundle. It has no record items. |
| `site` | In the path of each record's page, and on the page's item in the plan. |
| `kb` | As the identifier of each document in the Amazon Bedrock knowledge base. |

## Related

- [Source contract](../reference/source-contract.md): where the key and the notation are held, and the rules `check` applies
- [Release format](../reference/release-format.md): the index, with each record's `earlierNotations`
- [Version rules](../reference/version-rules.md): the refusals `key-changed`, `key-reused`, and `record-removed`
- [Loader contract](../reference/loader-contract.md): the rule `matches-on-key`
- [Decision 001](../adr/ADR-001-seven-versioned-interfaces.md): the document `id` as the permanent key
