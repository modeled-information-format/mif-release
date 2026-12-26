---
diataxis_type: reference
title: Consumer registry
description: The consumers.yaml file, which names the systems that load releases and what each depends on.
---

# Consumer registry

Interface version: 0.1.0

The consumer registry is a file in the source repository, `consumers.yaml`. It
names each system that loads releases, the role that owns it, and what it
depends on. Change classification reads it: a change that removes or alters
something a consumer depends on is a major change, and the change list names
that consumer.

| Part | Where it is defined |
|---|---|
| Schema | `crates/mif-release-core/schemas/consumers.schema.json` |
| Fixture | `fixtures/vault/consumers.yaml` |

The file is optional. A MIF bundle with no registry has no registered consumers,
and no change is raised to major on a consumer's account.

## File

| Field | Required | Meaning |
|---|---|---|
| `interfaceVersion` | Yes | The version of this interface the file is written against. Another major number than this build supports fails `check` with the finding `unsupported-interface-version`. |
| `consumers` | Yes | The consumers. |

## Consumer

| Field | Required | Meaning |
|---|---|---|
| `name` | Yes | Unique within the file. The change list names consumers by this. |
| `description` | No | A sentence for people. |
| `owner` | Yes | The role that owns the consumer and the copy it holds. A role, not a person. |
| `loader` | No | The loader that carries releases to it. Absent for a consumer that reads release files directly. |
| `reads` | Yes | The outputs it reads, by name. |
| `statuses` | No | The release statuses it takes. Default `accepted` and `retiring`. |
| `dependsOn` | Yes | What it depends on. |

### `dependsOn`

| Field | Holds | A change that touches it |
|---|---|---|
| `attributes` | Contract attributes, by entity type | Removing or renaming one is major and names the consumer. A change of value names the consumer at the change's own level. |
| `relationships` | Relationship types whose bindings a check of the consumer rests on | A binding added or removed is major and names the consumer. |
| `values` | Attributes whose particular values a check rests on, by entity type | A change of value is major and names the consumer. |

## How a change is matched to consumers

A change touches a consumer only when the record is one the consumer takes.
A consumer takes a record when two things hold. The record's release status,
before or after the change, is in the consumer's `statuses`. And the consumer
depends on the record's type: its `attributes` or `values` name the type, or
its `relationships` name a relationship type that starts or ends at it.

| Kind of change | Consumers named | Raised to major when |
|---|---|---|
| `correction` | None | Never |
| `record-added` | None | Never |
| `renamed`, `redefined`, `attribute-changed`, `moved`, `status-changed`, `strength-changed` | Those whose `attributes` or `values` list the attribute | The attribute is under their `values` |
| `binding-added`, `binding-removed` | Those whose `relationships` list the type, and those whose `attributes` or `values` list the attribute that holds it | The type is under their `relationships`, or the attribute is under their `values` |
| `split`, `merged`, `retired` | Every consumer that took the record | Already major |
| `contract-attribute-removed`, `contract-attribute-renamed` | Those whose `attributes` or `values` list it, whatever their `statuses` | Already major |
| `contract-attribute-added`, `output-added` | None | Never |
| `output-removed`, `output-reshaped` | Those whose `reads` list the output | Already major |

A status change that takes a record out of a consumer's `statuses` is, for
a consumer that depends on the record's type, a removal: it is major and
names the consumer.

A binding change is matched on the record the binding starts at: its status
after the change for a binding added, and before it for a binding removed.

A move that also changes the notation alters two attributes, the parent's and
`entity_id`, and is matched on both. For a `merged` change each record retired
is matched with its own type and its own status before.

## Example

From the fixture. Every consumer in it is invented.

```yaml
interfaceVersion: 0.1.0
consumers:
  - name: policy-checks
    owner: Platform engineering lead
    loader: opa
    reads: [policy]
    statuses: [accepted, retiring]
    dependsOn:
      attributes:
        constraint: [hardness, statements, exception_path]
      relationships: [constrains]
      values:
        constraint: [hardness]

  - name: planning-workbook
    owner: Planning analyst
    reads: [tables]
    dependsOn:
      attributes:
        business-capability: [level, parent_id]
```

## Rules `check` applies to a registry

| Rule |
|---|
| The file validates against the schema. |
| No two consumers share a name. |
| Every output under `reads` is one the profile emits. |
| Every attribute under `attributes` and `values` is in the contract of its type. |
| Every type under `relationships` is one the profile carries. |

`check` does not hold `loader` to the loaders of this build: a consumer may have
one of its own. `mif-release describe` lists those this build holds, and `load`
refuses any other name.

## What the registry does not hold

- Which release a consumer last loaded. Each loader records that in its target, and `drift` reads it back.
- Credentials, addresses, or any other configuration of a target. Those belong to the loader's configuration and the environment.
- People's names. An owner is a role.
