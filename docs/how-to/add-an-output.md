---
diataxis_type: how-to
title: Add an output
description: Add a new output form to mif-release by copying the template module and filling it in.
---

# Add an output

This guide adds a new output to `mif-release`: one more form every release
is written in. You need a Rust toolchain and this repository. You do not need
to know the rest of the code.

An output shapes a release into files. If what you want needs a network
call, it is a loader, not an output; see the
[loader contract](../reference/loader-contract.md).

You will touch four places and no others:

| Place | What you add |
|---|---|
| `crates/mif-release-emit/src/outputs/<name>.rs` | The module |
| `crates/mif-release-emit/src/outputs/mod.rs` | One line |
| `fixtures/vault/release-profile.yaml` | The output's section |
| `docs/reference/outputs/<name>.md` | The reference page |

The test suite then writes the expected result under
`fixtures/expected/release/`, which you commit with them.

## 1. Choose the name and the files

Choose a short lower-case name, such as `summary`. It is the name of the
directory the output owns in a release and of its section in a profile.

Write down, before any code:

- each file the output writes, as a path under its directory;
- which records it carries: all of them, or some;
- where in those files the release version goes;
- the options a profile may set, and the default of each;
- how a reader of the release, holding nothing else, could tell the files
  are right. That is the output's check.

## 2. Copy the template

```bash
cp crates/mif-release-emit/src/outputs/template.rs crates/mif-release-emit/src/outputs/summary.rs
```

In the new file, set `NAME`, rename the struct `Template`, rewrite the
comment at the top of the file to say what the output is, and fill in every
place marked `STUB`. The steps below take them in order. Leave no `STUB`
behind.

## 3. Register it

Add one line to the list in `crates/mif-release-emit/src/outputs/mod.rs`:

```rust
outputs! {
    graph::Graph,
    // ...
    summary::Summary,
}
```

That line declares the module and puts the output in the registry.

## 4. Fill in the descriptor

The descriptor is what `mif-release describe` prints for the output. Each
field is defined in the
[output contract](../reference/output-contract.md#what-an-output-declares).

| Field | What to write |
|---|---|
| `version` | `0.1.0`. Raise it later whenever the shape of the files changes. |
| `summary` | One sentence on what the output is for. |
| `reads` | The parts of the model the code reads: `identity`, `records`, `relationships`, `ontology`, `profile-contract`. |
| `mapping.schema` | A JSON Schema for the output's section of the profile. Keep `"additionalProperties": false`. Give every property a `description` and make every property optional, with the default stated. |
| `writes` | One entry for each file or family of files. In a `pattern`, `{type}` stands for an entity type, `{key}` for a permanent key, and `*` for anything within one path segment. |
| `check` | The `kind` from the contract's list that fits best, and a `description` of what the check holds. |
| `carriesVersion` | Where the release version is written, in words. Use `null` only when the form has no place for one. |

## 5. Write `emit`

`emit` takes the release model and the output's section of the profile, and
returns the files. It writes nothing to disk; the build does that, under the
output's directory.

Keep the first line, `check_mapping(self, mapping)?`. It validates the
section against your schema and fails with a problem that names the output
and the field.

What the model gives you:

| To get | Use |
|---|---|
| The release version | `model.identity.version` |
| Every record, ordered by permanent key | `model.records` |
| The records of one type | `model.records_of("constraint")` |
| The selected entity types | `model.types()` |
| A record's permanent key, type, notation, name, release status | `record.key`, `record.entity_type`, `record.notation`, `record.name`, `record.status` (`record.status.as_str()` for text) |
| A record's parent and successors, as permanent keys | `record.parent`, `record.successors` |
| A record's body text | `record.body` |
| A record by its permanent key | `model.record(key)` |
| The contract attributes of a type | `model.profile.contract("constraint")` |
| One field of a record by name | `crate::support::field(NAME, model, record, "hardness")?` |
| The relationships, each with `rel_type`, `from`, `to`, `binding` | `model.relationships` |
| The SHA-256 checksum of some bytes, as lower-case hexadecimal | `mif_release_core::text::sha256(bytes)` |
| A text or list option of the mapping | `crate::support::text(mapping, "title")`, `crate::support::list(mapping, "statuses")` |

`support::field` accepts the fixed fields `key`, `notation`, `type`, `name`,
`status`, `parent`, `earlier`, `successors`, and `bound`, and the contract
attributes of the record's type. For anything else it returns an error that
names the output, the record, and the field. Use it for every attribute a
profile names, so an output cannot carry an attribute outside the contract.

For a failure of your own, return
`crate::support::fail(NAME, Some(&record.key), Some("attribute"), "what is wrong".to_owned())`.

Build each file with `OutputFile::json(path, media_type, &value)` or
`OutputFile::text(path, media_type, string)`. The path is relative to the
output's directory.

Rules to hold to while writing:

- **Same model, same bytes.** Iterate in the order the model gives. Use
  `BTreeMap`, never `HashMap`. Write no time of day, no random value, and no
  absolute path.
- **Key on the permanent key.** A record is identified by `record.key` in
  file names and in data. The notation is a label.
- **Write the release version** where you said `carriesVersion` puts it.
- **Read the model only.** Not the vault, not another output's files, not
  the network.

If the output carries only some records, override `selects` to return the
permanent keys it carries. The default is every record.

## 6. Write `verify`

`verify` checks a release that is already on disk. It may read only the
release:

| To get | Use |
|---|---|
| The release version | `release.version()` |
| The output's files, as path and bytes | `release.files_of(NAME)` |
| One file as JSON | `release.json("summary/summary.json")`, which returns a finding if the file is missing or is not JSON |
| The records of the release | `release.index()`, then `.records` |

Return one `Finding` for each thing wrong, and an empty list when all is
well: `Finding::new("invalid-summary", "what is wrong").at(path).key(key)`.
The first argument is a short lower-case name for the kind of problem.

Check at least that the files carry the release version and that the records
in them are the ones the release index says the output should hold.

## 7. Add the profile section

Add the output's section under `outputs` in
`fixtures/vault/release-profile.yaml`, with the options the fixture should
use. An empty section, `summary: {}`, takes every default.

## 8. Write the reference page

Create `docs/reference/outputs/<name>.md`. Follow the shape of
[the tables page](../reference/outputs/tables.md): what the output is for,
its files, its profile section with every option and default, where the
release version is, and what the check holds. A test fails if the page does
not name every option of the mapping and every file pattern in backticks.

## 9. Write the expected result

```bash
UPDATE_EXPECTED=1 cargo test -p mif-release-emit --test release
```

This builds the fixture release and writes it to
`fixtures/expected/release/`. Read the new files under
`fixtures/expected/release/<name>/` and confirm they are what you meant.
`manifest.json` and `index.json` there change too, because they list the
outputs. Nothing under another output's directory should change.

## 10. Run the conformance kit

```bash
cargo test -p mif-release-emit --test conformance
```

The kit holds the output to the seven rules of the contract and names each
rule it does not meet:

| Rule | What a failure means |
|---|---|
| `deterministic` | Two runs gave different bytes. Look for a `HashMap`, a clock, or a random value. |
| `own-directory` | A file's path does not match any `writes` pattern, or leaves the directory. |
| `every-record` | A record `selects` names does not appear by its permanent key in any file name or file content. |
| `carries-version` | `carriesVersion` is set and no file holds the release version. |
| `passes-own-check` | `verify` returned a finding for the output's own files. |
| `documented` | The descriptor is not valid, or the reference page, the profile section, or the expected result is missing. |
| `fails-with-problem` | An empty section was refused, or a section with an unknown field was accepted. |

## 11. Run the gates

```bash
bash scripts/check-output-addition.sh summary
```

```bash
just check
```

The first fails if the change touches a file outside the four places and
the expected result. If your output needs something else changed, such as a
new dependency or a helper, stop: that is a change to the output contract or
the kit, and it is made separately and first.

## Related

- [Output contract](../reference/output-contract.md)
- [Profile](../reference/profile.md)
- [Release format](../reference/release-format.md)
