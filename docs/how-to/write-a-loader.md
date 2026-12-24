---
diataxis_type: how-to
title: Write a loader
description: Write a loader that carries a mif-release release into a target system, and hold it to the loader contract with the conformance kit.
---

# Write a loader

This guide writes a loader: the code that carries a release into one kind of
target, such as a directory, a registry, or a system with an API. You need a
Rust toolchain, this repository, and for the last step `just` and
`cargo-deny`. Some tests of other crates run `opa`, `xmllint`, and
`pyshacl`; without one, set `MIF_RELEASE_ALLOW_MISSING_TOOLS=1`.

A loader carries a release into a system. If what you want is one more form
of the release as files, it is an output; see
[Add an output](add-an-output.md).

This guide is for a loader that lives in this repository and implements the
Rust trait. A loader in another language, or outside this repository,
follows the [process protocol](../reference/loader-contract.md#process-protocol)
and returns the same four documents.

The smallest loader that meets the contract is the reference loader, in
`crates/mif-release-loader/src/reference.rs`, with its tests in
`crates/mif-release-loader/tests/conformance.rs`. Read both before you
start. This guide follows them.

## What you will add

| Place | What you add |
|---|---|
| `crates/mif-release-loader-<name>/` | A new crate: `Cargo.toml`, `README.md`, `src/lib.rs`, and `tests/conformance.rs` |
| `Cargo.toml` at the root | The crate in `members`, and a `[workspace.dependencies.mif-release-loader-<name>]` entry |
| `crates/mif-release-cli/Cargo.toml` | The crate as a dependency |
| `crates/mif-release-cli/src/load.rs` | One line in `loaders()` |
| `docs/reference/loaders/<name>.md` | The reference page |

The repository's lints are strict and are errors. Clippy's `pedantic`,
`nursery`, and `cargo` groups are all on, so expect findings beyond these:
no `unwrap`, `expect`, or
`panic!` in library code; at most four levels of nesting; at most 100 lines
in a function; a doc comment on every public item; a short first paragraph
in the comment at the top of a file. Do not silence one with `#[allow]`,
except the two the reference tests carry at the top of a test file. The
limits apply to test functions too, and the short-first-paragraph rule to
every doc comment. `rustfmt.toml` sets a width of 100, so formatting can
lengthen a function past the line limit; split it. To lint one crate without its
dependencies, add `--no-deps`:
`cargo clippy -p mif-release-loader-<name> --no-deps --all-targets -- -D warnings`.
Run `cargo fmt --all` before the gates.

## 1. Decide what the target holds

Write down, before any code:

- **The target.** What the configuration must say to find it.
- **The items.** What the loader puts in the target, the file or entry that records the release version included:
  it is an item like any other, identified by its path. Where the target
  holds records, there is one item for each record and its `id` is the record's
  permanent key. Where the target is a whole artifact, such as a directory
  of files or one OPA bundle, each item is a file and its `id` is the file's
  path within the target. Where the target holds one file for each record,
  such as a page, the item's `id` is a path that holds the permanent key,
  and the item also carries the key.
- **Where the release version goes** in the target, so the loader can read
  it back.
- **How to tell an item is unchanged**, without changing the target. For a
  directory, compare bytes. For a remote system, store a checksum and the
  release version with each item and read them back.
- **What retiring means.** A record the release marks retired is updated in
  the target to say so. Nothing is ever deleted.
- **Credentials.** Which environment variables carry them.

## 2. Create the crate

Copy the shape of `crates/mif-release-loader-opa/Cargo.toml`, without its
dependencies, which are that loader's own. Write a short `README.md` for
the crate: its name, one sentence, and a pointer to the repository's
`docs/`. The dependencies every loader needs:

```toml
[dependencies]
mif-release-core.workspace = true
mif-release-loader.workspace = true
mif-problem.workspace = true
serde_json.workspace = true
```

Integration tests may use the crate's normal dependencies. To validate a
document in a test, call
`mif_release_core::schema::validate("loader-documents.schema.json", &value)`;
no schema library is needed. `semver` is not among a loader's dependencies:
add `semver.workspace = true` if the loader compares versions.

`[lints] workspace = true` must be present. Until step 10 is done, build
and test with `-p mif-release-loader-<name>`. Add the crate to `members` in the
root `Cargo.toml`, and add beside the other loaders there:

```toml
[workspace.dependencies.mif-release-loader-<name>]
path = "crates/mif-release-loader-<name>"
version = "0.1.0"
```

## 3. Write `describe`

In `src/lib.rs`, declare a public unit struct and implement
`mif_release_loader::Loader` for it. A loader for a remote system is
instead generic over a transport, `pub struct Kb<T = AwsCli>`, with
`Default` implemented for the real transport only, so that the registry
line can say `Kb::default()` and a test can pass a stand-in. `describe` returns a `Description`:

```rust
Description::new(
    NAME,                          // the loader's name: lower case, digits, hyphens
    env!("CARGO_PKG_VERSION"),     // the loader's version
    "One sentence on what the loader does.",
    &["tables"],                   // the outputs of a release it reads, by name
    json!({ /* a JSON Schema for the configuration file */ }),
    "The release member of .mif-release.json in the directory", // where the version is recorded: a noun phrase, no full stop
)
.with_variable(Variable::secret("EXAMPLE_TOKEN", true, "What it is used for."))
.with_variable(Variable::plain("EXAMPLE_REGION", false, "What it is used for."))
```

Rules for the description:

- The configuration schema has `"type": "object"`,
  `"additionalProperties": false`, and a `description` on every property.
  It never has a field for a credential.
- Every environment variable the loader reads is listed.
  `Variable::secret(name, required, purpose)` is for a credential;
  `Variable::plain` for anything else. A loader is handed only the
  variables it lists.
- A variable whose name holds `KEY`, `SECRET`, `TOKEN`, `PASSWORD`, or
  `CREDENTIAL` must be `Variable::secret`; the kit fails one that is plain.
  Name a plain variable so that it holds none of those words.
- The kit sets every secret variable, required or not, to a known value
  and fails the loader if that value appears in a document or in the
  target. Test the path where an optional secret is unset yourself.
- `reads` lists every output whose files the loader reads. It may be
  empty, for a loader that reads only the root files; the kit then leaves
  out its case of a release without the outputs. `manifest.json`,
  `index.json`, `changes.json`, and `CHANGES.md` at the root of a release
  are always available and are not listed.

## 4. Read the release and the configuration

Each of `plan`, `apply`, and `drift` takes a `&Run<'_>`:

| To get | Use |
|---|---|
| The release version, a `&str` | `run.release.version()` |
| The checksum of the release's manifest, a `String` | `run.release.manifest_sha256` |
| The files of one output, a `BTreeMap<String, Vec<u8>>` from path within the output to bytes | `run.output(NAME, "tables")?`. It fails with a problem when the release lacks the output. |
| One file of the release as JSON | `run.release.json("policy/data.json")`, with the path from the release root. It returns `Result<Value, Box<Finding>>`; `?` does not convert the finding, so use `.map_err(\|finding\| LoadError::release(NAME, finding.detail))`. |
| The release's manifest, a `serde_json::Value` | `run.release.manifest` |
| The bytes of one file | `run.release.file("CHANGES.md")`, an `Option<&[u8]>` |
| The records of the release | `run.release.index()`, an `Option`; treat `None` as `LoadError::release(NAME, "the release has no readable index")`. `index.record(key)` finds one record; `index.types` holds each entity type with its contract and its `parentAttribute`. Each entry of its `records` has `key`, `entity_type`, `notation`, `name`, `status`, `parent`, `successors`, `earlier_notations`, and `attributes`; its `relationships` each have `rel_type`, `from`, `to`, and `binding`. |
| The types of those | The index is `mif_release_core::index::Index` and a record `IndexRecord`. `key`, `entity_type`, `notation`, and `name` are `String`; `parent` is `Option<String>`; `successors` and `earlier_notations` are `Vec<String>`; `attributes` is a `serde_json::Map<String, Value>`. |
| A record's release status | `record.status`, a `mif_release_core::profile::Status`; `record.status.as_str()` gives `proposed`, `accepted`, `retiring`, or `retired`. |
| The configuration, a `&serde_json::Value` | `run.config` |
| An environment variable | `run.env.get("EXAMPLE_REGION")`, an `Option<&str>`; `run.env.require(NAME, "EXAMPLE_TOKEN")?` for one the loader cannot run without |

The first line of `plan`, `apply`, and `drift` is `run.check_config(self)?`.
It checks the configuration against the schema in the description and fails
with a problem that names the loader and the field. It does not fill in a
default the schema states: read an optional field with your own default.

`mif_release_core::text::sha256(bytes)` gives a checksum as lower-case
hexadecimal, and `text::json_bytes(&value)` the bytes of a JSON value as
this tool writes them.

Read the release through `run` only. Never read the source MIF bundle, and never
read an output the description does not list: the kit runs the loader on a
release that holds only the listed outputs and requires the same plan.

## 5. Fail with `LoadError`

Every failure is a `mif_release_loader::LoadError`. Each becomes a problem
details document, and the command line exits with its code.

| Failure | Return | Exit code |
|---|---|---|
| The configuration or a variable is wrong | `LoadError::configuration(NAME, "what is wrong")` | 4 |
| The release lacks something the loader reads | `LoadError::release(NAME, "what is missing")` | 4 |
| The target cannot be reached, or refuses | `LoadError::target(NAME, "what happened")` | 5 |
| A failure from the release core, a `CoreError` | `?` converts it | as it carries |

A failure of one item during `apply` is not an `Err`: it goes in the result
document, as step 7 shows. Check in this order: the configuration, then
the release, then the target.

The document schema constrains what a loader may return. `targetRelease`
is a version of the form `x.y.z` or absent. An item's `key` is a permanent
key, a UUID. There is no free field for notes: say what a person needs in
an item's reason, a difference's detail, or the target's name.

Never put the value of a credential in an error, a document, a log line, or
a file. Name the variable.

## 6. Write `plan`

`plan` reads the target and never changes it. Build one `Item` for
everything the target should hold for this release:

| Item | Build it with |
|---|---|
| A record, identified by its permanent key | `Item::record(action, &record.key, &record.entity_type, &record.notation)` |
| A file or other part of an artifact, identified by its path | `Item::path(action, "path/in/target")` |
| A file or page of one record, identified by a path that holds its key | `Item::path(action, "records/<key>.html").of_record(&record.key, &record.entity_type, &record.notation)` |

The `action` is one of four:

| `Action` | When |
|---|---|
| `Create` | The target does not hold the item. |
| `Update` | The target holds it and it differs. |
| `Retire` | The target holds a record item, and the release now marks the record retired where the target does not. The item is updated to say so and stays. |
| `Unchanged` | The target holds it and it is the same. |

`Retire` is for one case only: the target holds the item, the release says
retired, and the target does not yet. An item the target does not hold is
a `Create` whatever its status. An item that already says retired and
differs in some other way is an `Update`. A newly retired record is a
`Retire` whatever else about it changed. Where the status cannot be read
back from the target, treat the item as not yet saying retired. The fields of `Item`, `action`
included, are public.

To plan a `Retire`, the loader must read from the target whether the item
already says retired, so write the status where it can be read back. Where
a record has more than one item, each is planned as `Retire`. A loader with
no record items never plans a `Retire`; if the output it carries leaves
retired records out, say so on its reference page.

Add `.because("why")` for a sentence of reason, and
`.differing(vec!["status".to_owned()])` on an update to name the attributes
that differ. Names only, never values.

Return `Plan::new(NAME, run.release, &target_name, target_release, items)`.
It sorts the items and counts them. `target_name` is how the configuration
names the target, as text for people. `target_release` is the release
version read back from the target, an `Option<String>`: `None` for a target
that holds no release yet.

Include the unchanged items. A target that does not exist yet, but could be
created by `apply`, holds nothing: plan creates. A target that cannot be
reached or created is a `LoadError::target`, from `plan` and `drift` as
well as from `apply`. For a directory that does not exist, that means
checking that nothing above it is a file, as `held` in the reference loader
does.

## 7. Write `apply`

`apply` calls `self.plan(run)?`, carries out every item whose action is not
`Unchanged` (`plan.changes()` yields them), and returns a result document.

| Outcome | Return |
|---|---|
| Every change was carried out | `Ok(Outcome::done(&plan))` |
| Some items failed and the rest were done or skipped | `Ok(Outcome::of(&plan, failures, &skipped))`, where `failures` is a `BTreeMap<String, ProblemDetails>` from item `id` to its problem (`error.to_problem()`, which needs `use mif_problem::ToProblem;`), and `skipped` is a `Vec<String>` of the ids not tried. The summary counts only the items done |
| Nothing could be done at all | `Err(LoadError::target(..))` |

Rules:

- Write the release version to the target, where step 1 said it goes. Write
  it last, so a target that names a release holds all of that release.
  Where every item carries the version itself, as a document's metadata
  does, the target is as current as its oldest item: report the lowest
  version read back.
- For a per-item failure, the problem is
  `LoadError::target(NAME, "what happened to <id>").to_problem()`. The
  result's `ok` is false whenever any item failed or was skipped.
- Where the target is one artifact, such as an OPA bundle, `apply` writes the
  whole artifact once when any item changes: write it under a temporary
  name beside it, then rename. The version travels inside the artifact.
- Never delete anything from the target. Something in the target that the
  release does not hold is left alone and reported by `drift`. A part of
  an artifact the loader rewrites whole may drop out when the release no
  longer produces it; say so on the reference page.
- When an item fails, do not write the release version: report the item
  that records it as skipped, as the reference loader does.
- A run that fails must leave an empty target empty.
- A second `apply` of the same release must change nothing, so what `apply`
  writes must be exactly what `plan` compares against. Write the same bytes
  for the same release every time: no time of day, no random value.

## 8. Write `drift`

`drift` reads the target and never changes it. For most loaders:

```rust
let plan = self.plan(run)?;
Ok(Drift::of_plan(&plan, run.release).with(unexpected))
```

`Drift::of_plan` reports each item to create as `missing` and each item to
update or retire as `changed`, and adds a `version-mismatch` when the target
names another release. The mismatch's `id` is the target's name; the
differences are sorted by `id`. `unexpected` is a `Vec<Difference>` of what the
target holds that the release does not:
`Difference::new(DifferenceKind::Unexpected, id).detail("a sentence")`. Add
`.key(key)` for a record item and `.attribute(name)` to name one attribute.
Pass an empty `Vec` when the target cannot hold anything unexpected.
`Drift::of_plan` copies each item's key, and its reason as the
difference's detail. Decide which part of the target the loader owns and
look for unexpected things only there: a directory shared with other files
would otherwise report every one of them.

## 9. Hold it to the kit

Create `tests/conformance.rs`. Copy the harness and the first test,
`interface_loader_contract_the_reference_loader_passes_the_kit`, from
`crates/mif-release-loader/tests/conformance.rs`; the other two tests there
belong to the reference loader. The file starts with
`#![allow(clippy::unwrap_used, clippy::expect_used)]`. The lints apply to
test files too, and a test must not call `panic!`: use `assert!`. Put a
helper shared by several test files in `tests/common/mod.rs` only if every
file that includes it uses all of it, or the unused part is an error.

Inside a test of your own, build a run with
`Run { release: &first, config: &target.config, env: &target.env }`.

The test calls the kit and fails on any rule not met. Use this form, or the
reference test's longer one, which prints each failing rule:

```rust
let (first, second) = kit::fixture_releases(&repo()).unwrap();
let results = kit::run(&MyHarness, &Kit { first: &first, second: &second });
assert!(kit::unmet(&results).is_empty(), "{results:#?}");
```

The kit needs a `Harness`: four functions, and an optional fifth, that let
it make targets for your loader and look inside them without going through
the loader.

| Function | What it returns |
|---|---|
| `loader()` | The loader under test. |
| `fresh()` | A `Target { config, env }` for a new, empty target. Each call gives a target of its own. `kit::scratch("name")?` gives a new empty directory. |
| `held(&target)` | The `id` of every item the target holds now, as a `BTreeSet<String>`, read from the target itself. The ids are the ones `plan` uses. |
| `written(&target)` | The bytes of everything the loader has written, as a `Vec<Vec<u8>>`, for the search for credentials. |
| `unreachable()` | Optional. A `Target` that cannot be reached, where that can happen. The kit requires exit code 5 from it. |

The kit calls `fresh()` at least once for each rule and sets the secret
variables on the target it gets back. It requires every `apply` to
succeed in full, and requires that a target is still empty after the runs
it expects to fail. One loader must serve all the targets: a stand-in for
a remote system holds many targets and tells them apart by a value in the
configuration, and `fresh()` hands out a new value each time.

`kit::scratch` makes the directory under the system's temporary directory
and does not remove it. `fixture_releases` needs the repository root; the
reference test's `repo()` helper gives it. For a directory target, `held`
counts every file under the directory, including one the loader did not
write.

`kit::files_under(&dir)?` returns every file under a directory by relative
path, which serves both `held` and `written` for a directory target. For a
target that is one artifact file, `held` is the paths inside the artifact
and `written` is the contents of each part and the artifact's own bytes.
`kit::fixture_releases(&repo())?` returns the two committed fixture
releases. The kit carries the first, then the second, in which records were
renamed, moved, added, and retired.

For a target that is a remote system, the harness gives the loader a
stand-in that it holds in memory, and reads `held` and `written` from the
stand-in. The loader takes the stand-in through its struct, not through the
configuration; see `crates/mif-release-loader-kb/` for the pattern.

```bash
cargo test -p mif-release-loader-<name>
```

The kit names each rule the loader does not meet:

| Rule | What a failure means |
|---|---|
| `reads-verified-release` | The description is not valid, `plan` or `drift` changed the target, or the loader read an output it does not list. |
| `matches-on-key` | A record loaded from the first release was planned as a create for the second, or a record item's `id` does not hold its permanent key. |
| `never-deletes` | Something the target held after the first release is gone after the second, or a newly retired record's item was not planned as `Retire`. |
| `records-version` | The release version is not read back from the target after `apply`, an empty target claims one, or `drift` against another release reports no mismatch. |
| `idempotent` | A second `apply` changed something, or `drift` or `plan` straight after `apply` still reports a difference. |
| `credentials-from-environment` | A variable or configuration field that looks like a credential is not marked secret, or a secret's value was found in a document or in the target. |
| `fails-with-problem` | An unknown configuration field, a release without the outputs the loader reads, or an unreachable target did not fail with a problem that names the loader and carries the right exit code. |

A test that needs an outside program must fail when the program is missing,
unless the environment variable `MIF_RELEASE_ALLOW_MISSING_TOOLS` is `1`,
in which case it passes without running.

Where the target has no way to remove an item, show `missing` with a
fresh target. To test against a changed release, clone it and edit
`release.files`, a public map from path within the release to bytes.

Add tests of your own for what is particular to the loader: that `drift`
reports a changed, a missing, and an unexpected item, and that `apply`
leaves an unexpected item where it is.

## 10. Register it

In `crates/mif-release-cli/Cargo.toml` add
`mif-release-loader-<name>.workspace = true`. In
`crates/mif-release-cli/src/load.rs` add one line to `loaders()`:

```rust
.with(Box::new(mif_release_loader_<name>::YourLoader))
```

For a loader that is generic over a transport, the line is
`.with(Box::new(mif_release_loader_<name>::YourLoader::default()))`.

Cargo updates `Cargo.lock` itself; commit it. Add a row for the loader to
the table "Loaders in the first build" in
`docs/reference/loader-contract.md`.

`mif-release describe` then lists it, and `mif-release load <name> plan
--release DIR --config FILE` runs it.

## 11. Write the reference page

Create `docs/reference/loaders/<name>.md`. Follow the shape of
[the tables loader's page](../reference/loaders/tables.md): what the loader
is for, the target and its items, the configuration with every field, the
environment variables, where the release version is recorded, what `retire`
does, and what `drift` reports. A test fails unless the page names, in
backticks, every configuration field and every environment variable, and
holds the line `Loader version:` with the loader's version. That test is in
the command line crate: run `cargo test -p mif-release-cli` to see it.

## 12. Run the gates

```bash
cargo fmt --all
```

```bash
just fetch-xsd
```

```bash
just check
```

`just fetch-xsd` fetches the ArchiMate schema one test validates against;
it is not kept in the repository.

## Related

- [Loader contract](../reference/loader-contract.md)
- [Consumer registry](../reference/consumer-registry.md)
- [Command line](../reference/command-line.md)
