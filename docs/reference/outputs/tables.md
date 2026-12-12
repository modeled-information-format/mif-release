---
diataxis_type: reference
title: The tables output
description: One flat table for each entity type of a release and one for its relationships.
---

# The `tables` output

Output version: 0.1.0

One flat table for each entity type and one for the relationships, for
spreadsheets, reports, and systems that load rows. Each table is written
twice: as comma-separated values and as JSON.

## Files

| File | Media type | Content |
|---|---|---|
| `tables/{type}.csv` | `text/csv` | One row for each record of the type, ordered by permanent key |
| `tables/{type}.json` | `application/json` | The same table with typed values and the release version |
| `tables/relationships.csv` | `text/csv` | One row for each relationship |
| `tables/relationships.json` | `application/json` | The same table with the release version |

A JSON table has four members: `release`, the release version; `table`, the
table's name; `columns`, the column names in order; and `rows`, one object
for each row with exactly those columns.

In the comma-separated file the first line holds the column names. A list is
written as its items joined by ` | `, a vertical bar with a space each side. An empty value is an empty field. Fields
are quoted as RFC 4180 describes.

The relationships table has the columns `type`, `from`, `to`, and `binding`.
`from` and `to` are permanent keys.

## Profile section

```yaml
outputs:
  tables:
    columns:
      business-capability: [key, notation, name, parent, status]
    relationships: true
```

| Option | Default | Meaning |
|---|---|---|
| `columns` | `{}` | The columns of each type's table, in order. A type left out takes every fixed field and every contract attribute. |
| `relationships` | `true` | Whether to write the relationships table. |

A column is a fixed field or a contract attribute of the type. Naming
anything else fails `check`.

| Fixed field | Value |
|---|---|
| `key` | The permanent key |
| `notation` | The notation |
| `type` | The entity type |
| `name` | The record's name |
| `status` | The release status |
| `parent` | The parent's permanent key, or empty |
| `earlier` | Earlier notations |
| `successors` | The permanent keys of the records that replace this one |
| `bound` | The permanent keys of the records this one binds |

## Release version

The `release` member of each JSON table. The comma-separated files have no
place for it; read them with the manifest.

## Check

`verify` checks that each JSON table validates against the table schema,
that every row has exactly the table's columns, that each comma-separated
file has the same columns and row count as its JSON table, and that each
type's permanent keys are those of the release index.
