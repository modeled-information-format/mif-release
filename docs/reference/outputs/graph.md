---
diataxis_type: reference
title: The graph output
description: The JSON-LD projection of every record of a release, in one file.
---

# The `graph` output

Output version: 0.1.0

The JSON-LD projection of every record, in one file, for a reader that wants
the whole model with every attribute. It is the only output that carries
attributes outside each type's contract.

## Files

| File | Media type | Content |
|---|---|---|
| `graph/records.jsonld` | `application/ld+json` | Every record's projection under `@graph`, ordered by permanent key |

The file has three members: `@context`, the MIF context address; `release`,
the release version; and `@graph`, the records. Each record is the MIF
JSON-LD document `mif-rs` projects from the source file, unchanged. Its `@id`
is `urn:mif:` followed by the permanent key.

## Profile section

```yaml
outputs:
  graph: {}
```

The section takes no options.

## Release version

The `release` member of `records.jsonld`.

## Check

`verify` checks that each record is a valid MIF document, that it projects
back to markdown and forward again without loss, and that the permanent keys
in the file are those of the release index.
