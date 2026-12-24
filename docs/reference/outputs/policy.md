---
diataxis_type: reference
title: The policy output
description: The records in force and the bindings between them, as data a policy engine loads.
---

# The `policy` output

Output version: 0.1.0

The records in force, the bindings between them, and the release version, as
one data document a policy engine loads and a rule reads. The OPA bundle
loader wraps this file into an OPA bundle; the file can also be loaded directly.

## Files

| File | Media type | Content |
|---|---|---|
| `policy/data.json` | `application/json` | The release, the records, the bindings, and for each bound record the records that bind it |

The data sits under the path the `roots` option gives, one object for each
segment. With `roots: [org/model]` a rule reads `data.org.model`. Under the
root:

| Member | Content |
|---|---|
| `release` | `version`, `previousVersion`, and `sourceCommit` |
| `records` | An object keyed by permanent key. Each record has `key`, `notation`, `type`, `name`, `status`, `parent` for a type with a hierarchy, and the type's contract attributes. |
| `bindings` | A list of objects with `type`, `from`, and `to`. `from` and `to` are permanent keys. |
| `bound` | An object keyed by the permanent key of a bound record. Each value lists the permanent keys of the records that bind it. |

A rule matches records on the permanent key. The notation is a label and
changes when a record moves.

## Profile section

```yaml
outputs:
  policy:
    roots: [org/model]
    statuses: [accepted, retiring]
```

| Option | Default | Meaning |
|---|---|---|
| `roots` | `[model]` | The path the data sits under, as one entry with forward slashes. An OPA bundle declares the same path as its root. |
| `statuses` | `[accepted, retiring]` | The release statuses carried. A binding is carried when the record it starts at is. |

A binding may end at a record the file does not hold, when that record's
status is not carried. `bound` still lists it.

## Release version

`release.version` under the root of `data.json`.

## Check

`verify` checks that the data under the root validates against the policy
data schema, that it carries the release version, and that every binding starts at a
record the file holds.

The test suite also loads the file into the Open Policy Agent with a sample
rule and checks the rule's answer.
