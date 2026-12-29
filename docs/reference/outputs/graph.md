---
diataxis_type: reference
title: The graph output
description: The JSON-LD projection of every record of a release, in one file.
---

# The `graph` output

Output version: 0.2.0

The JSON-LD projection of every record, in one file, for a reader that wants
the whole model with every attribute. It is the only output that carries
attributes outside each type's contract.

## Files

| File | Media type | Content |
|---|---|---|
| `graph/records.jsonld` | `application/ld+json` | Every record's projection under `@graph`, ordered by permanent key, and the source path of each under `sources` |

The file has four members: `@context`, the MIF context address; `release`,
the release version; `sources`, the path of the file each record was read
from; and `@graph`, the records. Each record is the MIF
JSON-LD document `mif-rs` projects from the source file, unchanged. Its `@id`
is `urn:mif:` followed by the permanent key.

`sources` is an object with one member for each record. The name is the
record's permanent key, and the value is a path relative to the root of the
source, with forward slashes. A relationship in a record may name its target
by path; `sources` is what a reader needs to find the record it means. Match
records on the permanent key, not on the path, which may change from one
release to the next. `sources` was added in output version 0.2.0: a release
whose manifest gives version 0.1.0 for this output does not have it.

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
back to markdown and forward again without loss, that the permanent keys in
the file are those of the release index, and that `sources` gives a path for
exactly those records.

It does not report a date or an address that has the wrong form, such as a date
and time without a time zone. An older version of the tool let such a value into
a release, and a published release cannot be corrected. `check` reports it in
the source, so a new release never holds one.
