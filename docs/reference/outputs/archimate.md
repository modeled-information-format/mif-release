---
diataxis_type: reference
title: The archimate output
description: A release as an ArchiMate Model Exchange File for architecture modelling tools.
---

# The `archimate` output

Output version: 0.1.0

An ArchiMate Model Exchange File, version 3.1, for architecture modelling
tools. It holds one element for each record and one relationship for each
parent link and each relationship the profile carries.

## Files

| File | Media type | Content |
|---|---|---|
| `archimate/model.xml` | `application/xml` | The model exchange file |

| In the file | Value |
|---|---|
| An element's `identifier` | `id-` followed by the record's permanent key |
| An element's `name` | The record's name |
| An element's `documentation` | The record's `definition` attribute, when its type's contract holds one |
| An element's properties | `notation` and `status` |
| A relationship's `identifier` | `rel-` followed by the relationship type and the two permanent keys |
| A parent link | A relationship from the parent to the child, with the identifier `rel-parent-` followed by the child's permanent key |

A modelling tool that imports the file a second time matches elements on
`identifier`, so a record that was renamed or moved stays the same element.

## Profile section

```yaml
outputs:
  archimate:
    name: Capability model
    language: en
    elements:
      business-capability: Capability
      constraint: Constraint
    relationships:
      parent: Composition
      constrains: Influence
```

| Option | Default | Meaning |
|---|---|---|
| `name` | The profile's name | The model's name. |
| `language` | `en` | The language tag of every name and text. |
| `elements` | `{}` | The ArchiMate element type for each entity type. A type left out is written as a `Grouping`. |
| `relationships` | `{}` | The ArchiMate relationship type for the parent link, under the name `parent`, and for each relationship type the profile carries. A parent link left out is a `Composition`; any other is an `Association`. |

The exchange format's schema decides which element and relationship type
names are valid: 60 element types and 11 relationship types in version 3.1.
`check` and `build` refuse a mapping that names any other.

## Release version

The `version` attribute of the `model` element.

## Check

`verify` checks that the file is well-formed, is in the exchange format's
namespace, carries the release version, has unique identifiers, holds one
element for each record of the release index, and that every relationship
starts and ends at an element.

`verify` does not validate the file against The Open Group's schema, which
is not shipped with this tool. The test suite does, against the published
3.1 schema that `scripts/fetch-archimate-xsd.sh` fetches.
