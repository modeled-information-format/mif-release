---
diataxis_type: reference
title: The schema output
description: JSON Schemas for the files of a release, shipped inside the release.
---

# The `schema` output

Output version: 0.1.0

A JSON Schema for the manifest, the change list, the release index, and each
table, so a consumer can validate what it reads without this tool.

## Files

| File | Media type | Content |
|---|---|---|
| `schema/*.schema.json` | `application/schema+json` | The schemas of the release's own files: `manifest.schema.json`, `changes.schema.json`, and `index.schema.json` |
| `schema/tables/{type}.schema.json` | `application/schema+json` | The schema of one JSON table, when the profile emits tables |
| `schema/tables/relationships.schema.json` | `application/schema+json` | The schema of the relationships table, when the profile emits it |

A table schema is built from the table's columns. A column that is a
contract attribute takes its type and allowed values from the ontology's
schema for the entity type, so a table schema lists, for example, the values
a strength attribute may hold.

This output carries no record.

## Profile section

```yaml
outputs:
  schema: {}
```

The section takes no options. The table schemas follow the `tables` section
of the same profile.

## Release version

The `x-release` member of each table schema. The schemas of the release's
own files are the same for every release of one format version and carry
that version as `x-interface-version`.

## Check

`verify` checks that each file is itself a valid JSON Schema, and that each
table the release holds validates against its schema.
