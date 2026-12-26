---
diataxis_type: reference
title: Profile
description: The release-profile.yaml file, which declares what a MIF bundle releases and how each output is shaped.
---

# Profile

Interface version: 0.2.0

A profile is a file in the source repository, `release-profile.yaml`. It
declares which records to release and how to shape each output. Everything
specific to an ontology lives in a profile; nothing in the tool names an
ontology or an adopter.

| Part | Where it is defined |
|---|---|
| Schema | `crates/mif-release-core/schemas/profile.schema.json` |
| Worked example and test fixture | `fixtures/vault/release-profile.yaml` |

## Sections

| Field | Required | Declares |
|---|---|---|
| `interfaceVersion` | Yes | The version of this interface the file is written against. |
| `name` | Yes | The profile's name. Lower case letters, digits, and hyphens. |
| `version` | Yes | The profile's own version. |
| `description` | No | A sentence for people. |
| `ontology` | Yes | The ontology and the versions of it the profile accepts. |
| `release` | No | How releases are tagged. |
| `selection` | Yes | The entity types to release and where to read them. |
| `types` | Yes | The record shape for each selected type. |
| `relationships` | No | The relationship types carried into the release. |
| `outputs` | No | The outputs to emit and each one's mapping. |
| `changeRules` | No | Levels raised above the defaults. |

### `ontology`

| Field | Required | Meaning |
|---|---|---|
| `id` | Yes | The ontology whose entity types the profile selects. |
| `versions` | Yes | The versions accepted, as a version requirement such as `">=0.4.0, <0.5.0"`. |
| `corpus` | No | The directory of ontology definitions, relative to the source root. An absolute path is the finding `invalid-profile`. Default `ontologies`. |

### `release`

| Field | Required | Meaning |
|---|---|---|
| `tagPrefix` | No | The prefix of the git tags that mark releases. Default `v`. |

### `selection`

| Field | Required | Meaning |
|---|---|---|
| `types` | Yes | The entity types to release. Each has an entry under the top-level `types`. |
| `roots` | No | Folders to read, relative to the source root. An absolute path is the finding `invalid-profile`. Default the whole repository. |
| `namespaces` | No | If present, only documents whose namespace starts with one of these are read. |

### `types`

One entry for each selected entity type.

| Field | Required | Meaning |
|---|---|---|
| `status` | Yes | The status attribute and its mapping. |
| `status.attribute` | Yes | The name of the `attribute` in the entity block that holds the status. |
| `status.map` | Yes | Each source value mapped to `proposed`, `accepted`, `retiring`, or `retired`. This is the `map`; a source value with no entry fails `check`. |
| `notation` | No | Where earlier notations are kept. |
| `notation.earlier` | No | Exactly one of `attribute`, a list in the entity block, or `frontmatter`, a list field of the document such as `aliases`. |
| `parent` | No | Present when the type forms a hierarchy: the `attribute` that names the parent, and `refersTo`. |
| `successors` | No | The `attribute` on a retired record that lists the records replacing it, and `refersTo`. |
| `contract` | Yes | The attributes that form the public contract. |
| `omit` | No | Attributes left out of every output and of the index. None may be in the `contract`, and none may be `name`, `entity_id`, or `entity_type`, by which every output names a record. A change to one is not seen by `diff`, not even as a correction. |
| `changes` | No | The kind of change a difference in an attribute is: `renamed`, `redefined`, `attribute-changed`, `moved`, `status-changed`, `strength-changed`, or, for an attribute outside the contract, `correction`. |

`refersTo` is `notation` or `key`. It says whether a reference in the source
holds the target's notation or its permanent key. The default is `notation`.

The contract decides what consumers may rely on. The tables, the policy data,
and the knowledge metadata carry only the permanent key, the notation, the
type, the status, and the contract attributes. A contract attribute that holds
the status has the release status there, whatever its name. The graph carries every
attribute except those under `omit`.

### `relationships`

| Field | Required | Meaning |
|---|---|---|
| `type` | Yes | The relationship type, as the ontology names it. |
| `from` | Yes | The entity type it starts at. |
| `to` | Yes | The entity type it ends at. |
| `source` | Yes | Where the source holds it. Exactly one of `attribute`, a list on the `from` record, with `refersTo`; or `frontmatter: true`, the document's own relationships of this type, each naming a permanent key or the path of a record from the source root, such as `/records/hull.md`. Two rules may read one source and end at different types. |
| `binding` | No | True when the relationship binds a rule to what it governs. Adding or removing one is then a binding change. Default false. |

### `outputs`

A map from an output's name to that output's mapping. An output that is absent
is not emitted. An empty mapping takes the output's defaults. Each mapping is
validated by the schema its output declares; see the
[Output contract](output-contract.md) and each output's own reference page.

### `changeRules`

| Field | Required | Meaning |
|---|---|---|
| `levels` | No | A level for a kind of change, raised above its default. A level lower than the default fails `check`. The kinds `output-removed` and `output-reshaped` cannot be named: the schema lists the other 17 kinds. |

The kinds of change and their default levels are in the
[Release format](release-format.md#change-kinds-and-levels).

## How a change to an attribute is classified

1. If the type's `changes` names the attribute, the change is of that kind.
2. Otherwise, if the attribute is in the `contract`, the change is `attribute-changed`.
3. Otherwise the change is a `correction`.

These steps do not apply to an attribute compared as structure: the status
attribute, the parent attribute, the successors attribute, the attribute
that holds earlier notations, and each attribute that holds a relationship.
Such an attribute is not looked up in `changes`, so an entry for it there
has no effect. Where the contract holds it, a difference that no other change
states is `attribute-changed`. A difference in the status is `status-changed` or a
retirement, and a difference in the parent is `moved`, whatever `changes`
says. The fixture's entries `parent_id: moved` and `status: status-changed`
state what the classifier does without them.

## The fixture profile

```yaml
interfaceVersion: 0.1.0
name: enterprise-architecture
version: 0.1.0

ontology:
  id: enterprise-architecture
  versions: ">=0.4.0, <0.5.0"
  corpus: ontologies

selection:
  types: [business-capability, constraint]
  roots: [records]

types:
  business-capability:
    status:
      attribute: status
      map: { proposed: proposed, active: accepted, retiring: retiring }
    notation:
      earlier: { attribute: former_ids }
    parent: { attribute: parent_id, refersTo: notation }
    contract: [name, level, parent_id, definition, outcome, tier, status, includes]
    changes: { name: renamed, definition: redefined, parent_id: moved, status: status-changed }

  constraint:
    status:
      attribute: status
      map: { proposed: proposed, active: accepted, superseded: retired, retired: retired }
    notation:
      earlier: { attribute: former_ids }
    successors: { attribute: successors, refersTo: notation }
    contract: [name, statements, constraint_type, hardness, status, authority, exception_path, verification]
    changes: { name: renamed, statements: redefined, hardness: strength-changed, status: status-changed }

relationships:
  - type: constrains
    from: constraint
    to: business-capability
    source: { attribute: scope, refersTo: notation }
    binding: true

outputs:
  graph: {}
  tables: { ... }
  vocab: { ... }
  archimate: { ... }
  policy: { ... }
  schema: {}
```

The file in `fixtures/vault/` is the full text, with each output's mapping.

## Rules `check` applies to a profile

| Rule |
|---|
| The file validates against the schema. |
| `interfaceVersion` has the major number this build supports. |
| Every type under `selection.types` has an entry under `types`, and the ontology defines it. |
| Every contract attribute is defined in the ontology's schema for the type or carried by at least one selected record of the type. Otherwise the finding is `unknown-contract-attribute`. |
| No contract attribute has the name of a field every record has, unless the field is made from that attribute: `key`, `notation`, `type`, `name`, `status`, `parent`, `earlier`, `successors`, `bound`. The outputs would write the field in its place. Otherwise the finding is `invalid-profile`. |
| No contract attribute is also under `omit`. Otherwise the finding is `invalid-profile`. |
| Every kind under `changes` describes an attribute, and is not `correction` for an attribute in the contract. Otherwise the finding is `invalid-profile`. |
| Every attribute that `parent` or a relationship's `source` names is defined in the ontology's schema for the type or carried by at least one selected record of the type, unless it is under `omit`. So is every attribute that `omit` or `changes` names: a misspelt name under `omit` would publish what it is meant to keep back. The type's own schema does not show what a trait defines, so an attribute of a trait can be named there once a record carries it. Otherwise the finding is `invalid-profile`. The attributes for successors and earlier notations are not held to this: no record carries one until the first is retired or takes a new notation. |
| Every selected type has at least one selected record. Otherwise the finding is `no-records-selected`. |
| Every output the profile selects can be written from the MIF bundle: `check` tries each one. |
| Every relationship's `from` and `to` are selected types. |
| Every output named is registered, and its mapping validates. |
| No level under `changeRules` is lower than the default. |
