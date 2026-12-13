---
diataxis_type: reference
title: The knowledge output
description: One text document for each record with a metadata file beside it, for an Amazon Bedrock knowledge base.
---

# The `knowledge` output

Output version: 0.1.0

One Markdown document for each record with a metadata file beside it. The
directory is laid out so that it can be ingested into an Amazon Bedrock
knowledge base, either by a loader or by syncing it to an Amazon S3 bucket
that the knowledge base reads.

## Files

| File | Media type | Content |
|---|---|---|
| `knowledge/{key}.md` | `text/markdown` | The document of one record |
| `knowledge/{key}.md.metadata.json` | `application/json` | The metadata attributes of the document beside it |

Relative to the output's directory the patterns are `{key}.md` and
`{key}.md.metadata.json`. `{key}` is the record's permanent key. Every record
of the release has both files, whatever its release status: a retired record
keeps its document.

A document holds, in order: a line `# ` and the record's name; a blank line;
the lines `Notation: `, `Type: `, and `Status: `, each followed by the
record's notation, entity type, and release status; a blank line; and the
record's body text with leading and trailing white space removed, followed by
one line end. When the body is empty the document ends after the `Status: `
line.

A metadata file is in the Amazon Bedrock S3 metadata file form: one object
with one member, `metadataAttributes`, which is an object with these members.

| Attribute | Value |
|---|---|
| `key` | The permanent key |
| `release` | The release version |
| `type` | The entity type |
| `notation` | The notation |
| `status` | The release status |
| `sha256` | The SHA-256 checksum of the bytes of the document, in lower-case hexadecimal |
| Each field the profile names for the record's type | The field's value |

A value is a string, a number, a boolean, or a list of strings. A field whose
value is null is left out. The six are written first, in the order above, then
the profile's fields in the order the profile names them.

## Profile section

```yaml
outputs:
  knowledge:
    metadata:
      business-capability: [parent, tier]
      constraint: [constraint_type, hardness, bound]
```

| Option | Default | Meaning |
|---|---|---|
| `metadata` | `{}` | For each entity type, the fields to carry as attributes in addition to the six above. A type left out carries only the six. |

A field is a fixed field or a contract attribute of the type, as for a column
of [the tables output](tables.md). Each list holds unique names, at most 41:
an Amazon Bedrock document may carry at most 50 attributes, and the output
keeps well under that. Naming one of the six built-in attributes fails
`check`.

## Limits

`emit` fails with a problem that names the output, the record, and the
attribute when:

| Case | Limit |
|---|---|
| A string value, or a string in a list | More than 2048 characters |
| A list value | More than 10 items |
| A value that is an object, or a list that holds anything but strings | Never allowed |

It fails with a problem that names the output and the record when a metadata
file is larger than 10240 bytes.

`check` tries a vault against every output the profile lists, so a record
over one of these limits fails `check` too, with the same problem. A list
attribute that can hold more than 10 items, such as the capabilities a
constraint binds, cannot be carried as a metadata attribute: leave it out of
`metadata` for that entity type. The document then carries it only where the
record's body text says it.

## Release version

The `release` attribute of each metadata file. A document has no place for
it.

## Check

`verify` checks that every record in the release index has exactly one
document and one metadata file and that the directory holds no other file;
that each metadata file's `key` matches its file name, its `release` is the
release version, and its `sha256` is the checksum of the document's bytes;
and that each metadata file is at most 10240 bytes.
