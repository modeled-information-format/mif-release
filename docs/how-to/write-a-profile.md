---
diataxis_type: how-to
title: Write a profile for another ontology
description: Write a release-profile.yaml for an ontology other than the fixture's, section by section, and validate it with check.
---

# Write a profile for another ontology

This guide writes `release-profile.yaml` for a MIF bundle whose ontology is not
the fixture's. Nothing in the tool names an ontology; the profile carries
all of it. You need the MIF bundle, its ontology definitions, and the
`mif-release` binary.

The steps work one example through. The ontology, `tool-lending`, and the
library that uses it are invented for this page. It has two entity types: a
`tool-class`, which sits in a hierarchy, and a `lending-rule`, which applies
to tool classes. Two of its records:

```yaml
id: 27d1a159-9466-5fd9-9634-721ccc3033f4
title: Hand saws
aliases:
  - SW
ontology:
  id: tool-lending
  version: "1.2.0"
entity:
  name: Hand saws
  entity_type: tool-class
  entity_id: HT.1
  broader: HT
  summary: Saws worked by hand.
  care_level: basic
  state: stocked
  shelf: A3
```

```yaml
id: 2609c5b9-e5ab-5f13-b127-4f08bfa79fa4
title: Induction before a power tool loan
ontology:
  id: tool-lending
  version: "1.2.0"
entity:
  name: Induction before a power tool loan
  entity_type: lending-rule
  entity_id: R-01
  wording: A member shall complete the induction before borrowing a power tool.
  force: must
  state: in-force
  covers:
    - PT
```

Every field named below is defined in the [Profile](../reference/profile.md)
reference.

## 1. Name the profile and the ontology

```yaml
interfaceVersion: 0.1.0
name: tool-lending
version: 0.1.0
description: Tool classes and the rules for lending them.

ontology:
  id: tool-lending
  versions: ">=1.2.0, <2.0.0"
```

- `interfaceVersion` is the version of the profile interface, at the top of
  the reference page. It is not the tool's version or the profile's.
- `name` takes lower case letters, digits, and hyphens.
- `ontology.versions` is a version requirement. Every record's pin and the
  definition in the MIF bundle must fall inside it.
- `ontology.corpus` is the directory that holds the ontology definitions.
  Leave it out when the directory is `ontologies`.

## 2. Select the records

```yaml
selection:
  types: [tool-class, lending-rule]
  roots: [records]
```

- `types` lists the entity types to release, as the ontology names them. A
  document of any other type is skipped.
- `roots` lists the folders to read. Leave it out to read the whole
  repository.
- `namespaces`, when given, keeps only documents whose namespace starts with
  one of the entries.

`check` counts the records it selected for each type. Read the counts: a
selection that matches no document still passes, with a count of 0.

## 3. Map the status of each type

Each selected type needs an entry under `types`, and each entry needs
`status` and `contract`.

```yaml
types:
  tool-class:
    status:
      attribute: state
      map: { draft: proposed, stocked: accepted, winding-down: retiring }

  lending-rule:
    status:
      attribute: state
      map: { draft: proposed, in-force: accepted, withdrawn: retired }
```

1. Set `status.attribute` to the attribute of the entity block that holds
   the record's status. Here the ontology calls it `state`.
2. Under `status.map`, map every value that attribute may take to one of
   the four release statuses: `proposed`, `accepted`, `retiring`, `retired`.
   Take the values from the ontology's definition of the attribute. A record
   whose value has no entry fails `check`.

A type need not use all four. A type with no value mapped to `retired`
cannot retire a record, and a record is never removed from a later release,
so give every type a way to retire unless its records are kept for good.

## 4. Choose the contract of each type

```yaml
  tool-class:
    contract: [name, broader, summary, care_level, state]
    omit: [shelf]

  lending-rule:
    contract: [name, wording, force, state, checked_by]
```

1. List under `contract` the attributes consumers may rely on. The tables,
   the policy data, and the knowledge metadata carry only these, with the
   permanent key, the notation, the type, and the status. A change to one is
   at least a minor change; removing one later is a major change.
2. List under `omit` any attribute that must appear in no output at all.
   The `graph` output carries every attribute that is not under `omit`,
   contract or not.

Keep the contract small. An attribute outside it can still change freely as
a `correction`; an attribute inside it is a promise.

`check` reports `unknown-contract-attribute` for a name under `contract`
that the ontology's schema does not define for the type and no selected
record carries, which is what a misspelt name looks like. An attribute the
MIF bundle adds beyond the ontology's schema is accepted once a record carries
it.

## 5. Say where notations and references are held

The permanent key is always the document `id`, and the notation is always
`entity.entity_id`. The profile declares neither. It declares the rest:

```yaml
  tool-class:
    notation:
      earlier: { frontmatter: aliases }
    parent: { attribute: broader, refersTo: notation }

  lending-rule:
    successors: { attribute: replaced_by, refersTo: notation }
```

| Field | Give it when | Value |
|---|---|---|
| `notation.earlier` | Records keep the notations they used to have | Exactly one of `attribute`, a list in the entity block, or `frontmatter`, a list field of the document such as `aliases` |
| `parent` | The type forms a hierarchy | The `attribute` that names the parent, and `refersTo` |
| `successors` | A retired record names the records that replace it | The `attribute` that lists them, and `refersTo` |

`refersTo` is `notation` when the source writes the other record's
notation, as `broader: HT` does, and `key` when it writes the permanent key.
The default is `notation`. The release carries the permanent key either way.

## 6. Classify changes to attributes

```yaml
  tool-class:
    changes: { name: renamed, summary: redefined, broader: moved, state: status-changed }

  lending-rule:
    changes: { name: renamed, wording: redefined, force: strength-changed, state: status-changed }
```

Under `changes`, give the kind of change a difference in an attribute is.
The kinds and their levels are in the
[Release format](../reference/release-format.md#change-kinds-and-levels). Map
at least:

| The attribute that holds | Kind |
|---|---|
| The name | `renamed` |
| The definition or the statement | `redefined` |
| The parent | `moved` |
| The status | `status-changed` |
| A rule's strength | `strength-changed` |

A contract attribute left out of `changes` is `attribute-changed`. Any other
attribute is a `correction`.

## 7. Carry the relationships

```yaml
relationships:
  - type: applies-to
    from: lending-rule
    to: tool-class
    source: { attribute: covers, refersTo: notation }
    binding: true
```

1. Add one entry for each relationship type the release carries. `type` is
   the name the ontology gives it; `from` and `to` are selected entity types.
2. Under `source`, give exactly one of `attribute`, a list on the `from`
   record with `refersTo`, or `frontmatter: true`, for the document's own
   relationships of this type.
3. Set `binding: true` when the relationship binds a rule to what it
   governs. Adding or removing one is then a `binding-added` or
   `binding-removed` change, which is major for a consumer whose check
   depends on it.

The hierarchy is not a relationship entry. `parent` in step 5 carries it.

## 8. Choose the outputs

An output is emitted when it has a section under `outputs`. An empty section
takes the output's defaults. Each output's options are on its own reference
page; the options that name entity types, attributes, or relationship types
are the ones to rewrite for your ontology.

```yaml
outputs:
  graph: {}
  tables:
    columns:
      tool-class: [key, notation, name, parent, care_level, status]
      lending-rule: [key, notation, name, force, status, bound]
  vocab:
    scheme: tool-classes
    types: [tool-class]
    baseIri: "https://example.org/fennhollow/tool-classes/"
  policy:
    roots: [fennhollow/lending]
  schema: {}
  archimate:
    elements:
      tool-class: Grouping
      lending-rule: Requirement
    relationships:
      parent: Aggregation
      applies-to: Association
  knowledge:
    metadata:
      tool-class:
        - care_level
        - name: broader_notation
          notationOf: parent
        - name: family
          ancestorAt: 2
      lending-rule:
        - force
        - name: replaced_by
          notationOf: successors
        - name: checkers
          distinctOf: checked_by
        - name: families_covered
          rollUp: applies-to
          to: 2
        - name: classes_covered
          countOf: applies-to
```

| Output | What to set for your ontology | Reference |
|---|---|---|
| `graph` | Nothing | [graph](../reference/outputs/graph.md) |
| `tables` | `columns`: for each type, fixed fields and contract attributes, in order | [tables](../reference/outputs/tables.md) |
| `vocab` | `types`: the types with a hierarchy; `baseIri`: an address you control | [vocab](../reference/outputs/vocab.md) |
| `policy` | `roots`: the path rules read the data under; `statuses` | [policy](../reference/outputs/policy.md) |
| `schema` | Nothing | [schema](../reference/outputs/schema.md) |
| `archimate` | `elements` and `relationships`: an ArchiMate type for each of yours | [archimate](../reference/outputs/archimate.md) |
| `knowledge` | `metadata`: for each type, the fields to carry beside each document, and the derived fields: a roll-up or a count where a list can pass 10 items | [knowledge](../reference/outputs/knowledge.md) |

Columns and metadata fields name fixed fields, such as `key`, `parent`, and
`bound`, or contract attributes. They use the fixed field `status`, not the
source attribute `state`, and `parent`, not `broader`: the fixed fields hold
the release status and the parent's permanent key.

`check` and `build` refuse an ArchiMate type name the exchange format,
version 3.1, does not hold. See
[the archimate output](../reference/outputs/archimate.md).

## 9. Raise a level, if the model needs it

```yaml
changeRules:
  levels:
    redefined: major
```

Under `changeRules.levels`, give a kind of change a higher level than its
default. Here a reworded rule is a major change. A level below the default
fails `check`. Leave the section out to take every default.

## 10. Validate the profile

Run `check` from the root of the MIF bundle:

```bash
mif-release check --format pretty
```

```text
check ok: profile tool-lending
  3 tool-class
  2 lending-rule
```

A file that does not match the profile schema stops the command with exit
code 4 and one problem:

```text
"detail": "./release-profile.yaml: 1 violation(s) of profile.schema.json: Additional properties are not allowed ('owner' was unexpected) at ",
```

Anything else is a finding, and the command exits with 1. Findings you are
likely to meet, each as `check` printed it for this example with one fault
put in:

| Fault | Finding |
|---|---|
| A record holds `state: paused` | `unmapped status: state is 'paused'; the profile maps draft, in-force, withdrawn [records/rules/sharp-edges.md, 986e38f2-9c08-5dfc-ae7c-914ded1289cb, state]` |
| A rule covers `PX`, which no record has as its notation | `unresolved reference: covers names PX, which is not a record in the selection [records/rules/induction.md, 2609c5b9-e5ab-5f13-b127-4f08bfa79fa4, covers]` |
| The relationship is typed `governs` | `invalid profile: the ontology tool-lending defines no relationship governs [release-profile.yaml, relationships]` |
| `versions` is `">=1.3.0, <2.0.0"` | `invalid profile: the corpus holds tool-lending 1.2.0; the profile accepts >=1.3.0, <2.0.0 [release-profile.yaml, ontology.versions]` |
| A table column names `shelf` | `output failed: output tables, attribute shelf: the column shelf is not a field of tool-class; its fields are key, notation, type, name, status, parent, earlier, successors, bound, broader, summary, care_level, state [shelf]` |
| `redefined` is set to `patch` | `invalid profile: redefined is set to patch, lower than its default minor [release-profile.yaml, changeRules.levels]` |

## 11. Confirm the result in a release

`check` proves the profile is valid, not that it says what you meant. Commit
the profile, build a release into an empty directory outside the MIF bundle, and
read it:

```bash
mif-release build --version 0.1.0 --out ../lending-0.1.0 --format pretty
```

```bash
mif-release verify ../lending-0.1.0 --format pretty
```

Then look at one table:

```text
key,notation,name,parent,care_level,status
14064386-28e7-514e-91cf-a910b1ed3057,PT.1.a,Hammer drills,2d8419e1-fca0-5b67-99bf-bd4e15a2b035,supervised,accepted
27d1a159-9466-5fd9-9634-721ccc3033f4,HT.1,Hand saws,e90eb54f-998d-55c7-aaba-710f0f2f7550,basic,accepted
2d8419e1-fca0-5b67-99bf-bd4e15a2b035,PT.1,Power drills,61b09e30-c003-55c3-8ee3-b6f3f4a07d4d,trained,accepted
61b09e30-c003-55c3-8ee3-b6f3f4a07d4d,PT,Power tools,,supervised,accepted
6f041366-e2f2-5ae3-9fe0-9ce191332f45,HT.1.a,Fine saws,27d1a159-9466-5fd9-9634-721ccc3033f4,trained,accepted
adffbf8a-a989-5761-ac8c-0e55d3ea5dcb,HT.2,Planes,e90eb54f-998d-55c7-aaba-710f0f2f7550,trained,accepted
e90eb54f-998d-55c7-aaba-710f0f2f7550,HT,Hand tools,,basic,accepted
```

Confirm three things: `stocked` became `accepted`; the parent of `HT.1` is
the permanent key of `HT`, not its notation; and `shelf` appears nowhere in
the release.

To confirm the change rules, edit a record, leave the edit uncommitted, and
run `diff` against the tag of the release you built:

```text
compared with 0.1.0: level major, breaking; lowest next version 0.2.0
  - redefined (major): R-01 Induction before a power tool loan: wording changed from 'A member shall complete the induction before borrowing a power tool.' to 'A member shall complete the induction and sign the register before borrowing a power tool.'.
```

## The whole profile

```yaml
interfaceVersion: 0.1.0
name: tool-lending
version: 0.1.0
description: Tool classes and the rules for lending them.

ontology:
  id: tool-lending
  versions: ">=1.2.0, <2.0.0"

selection:
  types: [tool-class, lending-rule]
  roots: [records]

types:
  tool-class:
    status:
      attribute: state
      map: { draft: proposed, stocked: accepted, winding-down: retiring }
    notation:
      earlier: { frontmatter: aliases }
    parent: { attribute: broader, refersTo: notation }
    contract: [name, broader, summary, care_level, state]
    omit: [shelf]
    changes: { name: renamed, summary: redefined, broader: moved, state: status-changed }

  lending-rule:
    status:
      attribute: state
      map: { draft: proposed, in-force: accepted, withdrawn: retired }
    successors: { attribute: replaced_by, refersTo: notation }
    contract: [name, wording, force, state, checked_by]
    changes: { name: renamed, wording: redefined, force: strength-changed, state: status-changed }

relationships:
  - type: applies-to
    from: lending-rule
    to: tool-class
    source: { attribute: covers, refersTo: notation }
    binding: true

outputs:
  graph: {}
  tables:
    columns:
      tool-class: [key, notation, name, parent, care_level, status]
      lending-rule: [key, notation, name, force, status, bound]
  vocab:
    scheme: tool-classes
    types: [tool-class]
    baseIri: "https://example.org/fennhollow/tool-classes/"
  policy:
    roots: [fennhollow/lending]
  schema: {}
  archimate:
    elements:
      tool-class: Grouping
      lending-rule: Requirement
    relationships:
      parent: Aggregation
      applies-to: Association
  knowledge:
    metadata:
      tool-class:
        - care_level
        - name: broader_notation
          notationOf: parent
        - name: family
          ancestorAt: 2
      lending-rule:
        - force
        - name: replaced_by
          notationOf: successors
        - name: checkers
          distinctOf: checked_by
        - name: families_covered
          rollUp: applies-to
          to: 2
        - name: classes_covered
          countOf: applies-to

changeRules:
  levels:
    redefined: major
```

This profile is `fixtures/vault-tool-lending/release-profile.yaml`, the
second fixture: seven tool classes, three levels deep, and three lending
rules. The tests load it with `check`, build it twice to the same bytes, and
verify it. The `successors` entry is tried with one withdrawn rule that
names one successor; a split and a merge are not tried. The ArchiMate file
is not validated against the exchange format's schema.

## Related

- [Profile](../reference/profile.md)
- [Source contract](../reference/source-contract.md)
- [Release format](../reference/release-format.md)
- [Output contract](../reference/output-contract.md)
- [Consumer registry](../reference/consumer-registry.md)
- [Command line](../reference/command-line.md)
- [Adopt mif-release in a MIF bundle](adopt-in-a-bundle.md)
