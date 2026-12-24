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
`fixtures/expected/release/`, which you commit with them. If you write tests
of your own for the output, they go in one more file,
`crates/mif-release-emit/tests/<name>.rs` (step 10).

The repository's lints are strict and are errors: no `unwrap`, `expect`, or
`panic!`; at most four levels of nesting; at most 100 lines in a function;
a doc comment on every public item; a short first paragraph in the comment
at the top of the module. Do not silence one with `#[allow]`. Run
`cargo fmt --all` before the gates.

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

That line declares the module and puts the output in the registry. Its
position in the list sets only the order `describe` prints the outputs in.
Add the one line and change no other.

## 4. Fill in the descriptor

The descriptor is what `mif-release describe` prints for the output. Each
field is defined in the
[output contract](../reference/output-contract.md#what-an-output-declares).

| Field | What to write |
|---|---|
| `version` | `0.1.0`. Raise it later whenever the shape of the files changes. |
| `summary` | One sentence on what the output is for. |
| `reads` | The parts of the model the code reads: `identity` (the version), `records`, `relationships` (also when you read the `bound` field), `ontology`, `profile-contract` (when you read a contract attribute or `model.profile`). It is a statement to readers; no test checks it. |
| `mapping.schema` | A JSON Schema for the output's section of the profile. Keep `"additionalProperties": false`. Give every property a `description`, and make every property optional. State each default twice: with the `default` keyword, and in words in the `description` when the default is computed. |
| `writes` | One entry for each file or family of files, as a path relative to the output's own directory, without the output's name in front. In a `pattern`, `{type}` stands for an entity type, `{key}` for a permanent key, and `*` for anything within one path segment. |
| `check` | The `kind` from the contract's list that fits best, and a `description` of what the check holds. |
| `carriesVersion` | Where the release version is written, in words. Use `null` only when the form has no place for one. |

## 5. Write `emit`

`emit` takes the release model and the output's section of the profile, and
returns the files. It writes nothing to disk; the build does that, under the
output's directory.

Keep the first line, `check_mapping(self, mapping)?`. It validates the
section against your schema and fails with a problem that names the output
and says which field is wrong. The `check` command applies the same schema,
so anything the schema forbids is caught before a build starts. A rule you
enforce in code, such as a field name that is not in a type's contract, is
caught only when `build` runs `emit`; put what you can in the schema.

What the model gives you:

The model is `mif_release_core::model::Model` and a record is
`mif_release_core::model::Record`; import `Record` to write helper
functions that take one.

| To get | Use |
|---|---|
| The release version, a `String` | `model.identity.version` |
| Every record, ordered by permanent key | `model.records` |
| The records of one type | `model.records_of("constraint")` |
| The selected entity types | `model.types()` |
| A record's permanent key, type, notation, and name, each a `String` | `record.key`, `record.entity_type`, `record.notation`, `record.name` |
| A record's release status | `record.status`; `record.status.as_str()` gives `proposed`, `accepted`, `retiring`, or `retired` |
| A record's parent, an `Option<String>`, and successors, a `Vec<String>`, as permanent keys | `record.parent`, `record.successors` |
| A record's body text, a `String`: the markdown under the frontmatter, as written | `record.body` |
| A record by its permanent key | `model.record(key)` |
| The contract attributes of a type | `model.profile.contract("constraint")` |
| One field of a record by name | `crate::support::field(NAME, model, record, "hardness")?` |
| The relationships, each with `rel_type`, `from`, `to`, `binding` | `model.relationships` |
| The SHA-256 checksum of some bytes, as lower-case hexadecimal | `mif_release_core::text::sha256(bytes)` |
| A text or list option of the mapping | `crate::support::text(mapping, "title")` gives `Option<&str>`; `crate::support::list(mapping, "statuses")` gives `Option<Vec<String>>`. Each is `None` when the option is not set, which is where you apply the default. |
| Any other option | Read `mapping`, a `serde_json::Value`, directly: `mapping.get("columns")`. |

`support::field` returns `Result<serde_json::Value, CoreError>`. It accepts
the fixed fields and the contract attributes of the record's type. For
anything else it returns an error that names the output, the record, and
the field.

| Fixed field | Value |
|---|---|
| `key`, `notation`, `type`, `name`, `status` | A string |
| `parent` | The parent's permanent key as a string, or null |
| `earlier` | A list of strings: the earlier notations |
| `successors` | A list of strings: permanent keys |
| `bound` | A list of strings: the permanent keys of the records this one binds |

A contract attribute is returned as the source holds it, and as null when
the record does not set it. Use it for every attribute a
profile names, so an output cannot carry an attribute outside the contract.

For a failure of your own, `crate::support::fail` builds the error and you
return it:

```rust
return Err(crate::support::fail(NAME, Some(&record.key), Some("hardness"), "what is wrong".to_owned()));
```

Pass `None` for the record or the attribute when the failure has none.

Build each file with `OutputFile::json(path, media_type, &value)` or
`OutputFile::text(path, media_type, string)`. The path is relative to the
output's directory. `OutputFile::json` writes the value indented by two
spaces with a newline at the end, and keeps the members of an object in the
order you inserted them. A file's content is in its public `bytes` field,
so `file.bytes.len()` is its size.

Rules to hold to while writing:

- **Same model, same bytes.** Iterate in the order the model gives. Use
  `BTreeMap`, never `HashMap`. Write no time of day, no random value, and no
  absolute path.
- **Key on the permanent key.** A record is identified by `record.key` in
  file names and in data. The notation is a label.
- **Write the release version** where you said `carriesVersion` puts it.
- **Read the model only.** Not the MIF bundle, not another output's files, not
  the network.

If the output carries only some records, override `selects` to return the
permanent keys it carries. The default is every record.

## 6. Write `verify`

`verify` checks a release that is already on disk. It may read only the
release:

| To get | Use |
|---|---|
| The release version | `release.version()` |
| The release version, a `&str` | `release.version()` |
| The output's files | `release.files_of(NAME)`, an iterator of `(&str, &[u8])`: each file's path relative to the output's directory, and its bytes |
| One file as JSON | `release.json("summary/summary.json")`, with the path from the release root. It returns `Result<Value, Box<Finding>>`: the finding says the file is missing or is not JSON. |
| The records of the release | `release.index()`, an `Option`. It is `None` when the release has no readable index; return a finding then. Each entry of its `records` has `key`, `entity_type`, `notation`, `name`, `status`, `parent`, `successors`, and `attributes`. |

```rust
let Some(index) = release.index() else {
    return vec![Finding::new("missing-index", "the release has no index")];
};
let document = match release.json("summary/summary.json") {
    Ok(document) => document,
    Err(finding) => return vec![*finding],
};
```

Return one `Finding` for each thing wrong, and an empty list when all is
well: `Finding::new("invalid-summary", "what is wrong").at(path).key(key)`.
The first argument is a short lower-case name for the kind of problem. Give
`at` the file's path from the release root, such as `summary/summary.json`.

Check at least that the files carry the release version and that the
records in them are records of the release index. The index lists every
record of the release, not the records each output chose. If your output
carries only some, apply the same rule in `verify` that `selects` applies,
using what the index holds for each record.

## 7. Add the profile section

Add the output's section under `outputs` in
`fixtures/vault/release-profile.yaml`, with the options the fixture should
use. An empty section, `summary: {}`, takes every default.

## 8. Write the reference page

Create `docs/reference/outputs/<name>.md`. Follow the shape of
[the tables page](../reference/outputs/tables.md): what the output is for,
its files, its profile section with every option and default, where the
release version is, and what the check holds. Copy that page's front matter
and change its `title` and `description`.

A test fails unless the page holds, each in backticks unless shown
otherwise:

- the line `Output version: 0.1.0`, as plain text, with the descriptor's
  version;
- every option of the mapping, by name;
- every file pattern with the output's name in front, such as
  `summary/{type}.json` for the pattern `{type}.json`.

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

The kit cannot reach the failures that are particular to your output. If
`emit` can fail on a record, or `verify` has findings of its own, test them
in `crates/mif-release-emit/tests/<name>.rs`. Start it with `mod common;`.
`common::fixture_model()` gives the fixture's model, which is yours to
change before you call `emit`; `common::scratch(name)` gives an empty
directory and `common::build_fixture(&dir)` builds the fixture release into
it, for `Release::open(&dir)` and `verify`. The module's struct is public,
so the test calls `YourOutput.emit(&model, &mapping)` directly.
`crates/mif-release-emit/tests/knowledge.rs` is an example.

## 11. Run the gates

```bash
bash scripts/check-output-addition.sh summary
```

```bash
just fetch-xsd
```

```bash
just check
```

`just fetch-xsd` fetches the ArchiMate schema one test validates against;
it is not kept in the repository. The tests also run `opa`, `xmllint`, and
`pyshacl`; without one, set `MIF_RELEASE_ALLOW_MISSING_TOOLS=1`.

The first compares the working tree with the last commit, so run it before
you commit; to run it after, give the commit before your change as a second
argument. It fails if the change touches a file outside the four places,
your test file, and the expected result, or if `outputs/mod.rs` gained
anything but one line.

`just check` runs formatting, lints, tests, the documentation build, the
dependency checks, and the content scan, and stops at the first that fails.
Every one must pass. If your output needs something else changed, such as a
new dependency or a helper, stop: that is a change to the output contract or
the kit, and it is made separately and first.

## Related

- [Output contract](../reference/output-contract.md)
- [Profile](../reference/profile.md)
- [Release format](../reference/release-format.md)
