---
diataxis_type: reference
title: The knowledge output
description: One text document for each record with a metadata file beside it, for an Amazon Bedrock knowledge base.
---

# The `knowledge` output

Output version: 0.1.1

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

<!-- markdownlint-disable MD038 -->

A document holds, in order: a line `# ` and the record's name; a blank line;
the lines `Notation: `, `Type: `, and `Status: `, each followed by the
record's notation, entity type, and release status; a blank line; and the
record's body text with leading and trailing white space removed, followed by
one line end. When the body is empty the document ends after the `Status: `
line.

<!-- markdownlint-enable MD038 -->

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
| Each field the profile names for the record's type | The field's value, or the value derived for it |

A value is a string, a number, a boolean, or a list of strings. A field whose
value is null is left out, and so is a derived list with no items. The six are written first, in the order above, then
the profile's fields in the order the profile names them.

## Profile section

```yaml
outputs:
  knowledge:
    metadata:
      business-capability:
        - parent
        - tier
        - name: parent_notation
          notationOf: parent
        - name: top_level
          ancestorAt: 1
      constraint:
        - constraint_type
        - hardness
        - bound
        - name: checked_at
          distinctOf: verification
        - name: top_levels_bound
          rollUp: constrains
          to: 1
        - name: capabilities_bound
          countOf: constrains
```

This is the first fixture profile's section. The names in it are the
profile's: the tool knows none of the entity types, attributes,
relationship types, attribute names, or levels it holds. The second fixture
profile, `fixtures/vault-tool-lending/release-profile.yaml`, uses the same
five forms over another ontology, with a hierarchy three levels deep and a
roll-up to level 2. For the first fixture's constraint that
binds one capability under `PS` and one under `VO`, it gives `bound` as two
permanent keys, `top_levels_bound` as `["PS", "VO"]`, and `capabilities_bound`
as `2`.

| Option | Default | Meaning |
|---|---|---|
| `metadata` | `{}` | For each entity type, the fields to carry as attributes in addition to the six above. A type left out carries only the six. |

Each entry of a type's list is a field or a derived field. A field is a fixed
field or a contract attribute of the type, written as its name, as for a
column of [the tables output](tables.md); the attribute takes the field's
name. Each list holds at most 41 entries: an Amazon Bedrock document may
carry at most 50 attributes, and the output keeps well under that. Two
entries of one type with the same attribute name fail `check`, and so does
an entry named as one of the six built-in attributes.

## Derived fields

A derived field is an object with `name`, the attribute's name, and exactly
one of the five forms below. Output 0.1.0 has none of them. A profile
written for 0.1.0 gives the same files under 0.1.1, which is why the
output's version rose by a patch number: the shape of what it writes did
not change.

| Form | Written as | The attribute's value |
|---|---|---|
| A reference as a notation | `notationOf:` one of `parent`, `successors`, `bound` | For `parent`, the parent's notation: a string. For `successors` and `bound`, the notations of those records: a list |
| An ancestor at a level | `ancestorAt:` a level | The notation of the record's ancestor at that level: a string |
| A relationship rolled up | `rollUp:` a relationship type, with `to:` a level | The notations of the ancestors, at the level `to` gives, of the records that the relationships of that type from this record end at: a list |
| The count of a relationship | `countOf:` a relationship type | The number of relationships of that type from this record: a number, 0 when there are none |
| The distinct values of a list | `distinctOf:` a contract attribute | The values of that attribute, each once: a list |

`parent`, `successors`, and `bound` are fixed fields, which the tool defines
for every profile. A plain entry for one of them writes permanent keys;
`notationOf` writes notations. Every other argument is a name or a number
from the profile: a relationship type from its `relationships`, a contract
attribute of the type, a level of the hierarchy its `parent` declares.

A level is a depth in the hierarchy the profile declares for a type with
`parent`. A record with no parent is at level 1, its children are at level
2, and so on. The level is counted from the hierarchy, not read from an
attribute. A record at the level is its own ancestor there. A record above
the level has no ancestor there: `ancestorAt` leaves the attribute out, and
`rollUp` leaves that record out of the list.

A derived list holds each value once, sorted by code point, so that two
builds of one commit give the same bytes. A derived list with no items is
left out.

`rollUp` and `countOf` name a relationship type from the profile's
`relationships` that starts at the record's type. `distinctOf` names a
contract attribute of the type whose value is a list of strings, or null.
`ancestorAt` and `notationOf: parent` need a type with a hierarchy, and
`rollUp` needs the type the relationship ends at to have one. A derived field that breaks one of these
rules fails `check` with a problem that names the output, the record, and
the attribute.

The limits below apply to a derived value as to any other. A roll-up is
shorter than the list it is made from, and can still pass 10 items when a
record's relationships end under more than 10 ancestors at the level.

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

`check` tries a MIF bundle against every output the profile lists, so a record
over one of these limits fails `check` too, with the same problem. A list
that can hold more than 10 items, such as the records a rule binds, cannot
be carried whole as a metadata attribute. Carry it as a
[derived field](#derived-fields) instead: rolled up to a level with
`rollUp`, as a number with `countOf`, or both. The whole list stays in the
tables and graph outputs.

## Release version

The `release` attribute of each metadata file. A document has no place for
it.

## Check

`verify` checks that every record in the release index has exactly one
document and one metadata file and that the directory holds no other file;
that each metadata file's `key` matches its file name, its `release` is the
release version, and its `sha256` is the checksum of the document's bytes;
and that each metadata file is at most 10240 bytes.
