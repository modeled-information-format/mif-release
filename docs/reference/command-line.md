---
diataxis_type: reference
title: Command line
description: The mif-release commands, their options, their output, and their exit codes.
---

# Command line

Interface version: 0.3.0

Every command prints a document in JSON when asked, exits with a documented
code, and reports errors as problem details.

| Part | Where it is defined |
|---|---|
| Command definitions, as data | `crates/mif-release-core/schemas/cli-commands.json`, validated by `cli-commands.schema.json` |
| Output schema | `crates/mif-release-core/schemas/cli-output.schema.json` |
| Examples | `docs/reference/examples/cli-check.json`, `docs/reference/examples/cli-verify.json` |

The command definitions are the source of this page. The binary builds its argument parser
from them, and a test compares them with this page and with the binary's own
help, so the three cannot drift.

The definitions file has four parts: the `binary` name, the `globalOptions`,
the `commands`, and the `exitCodes`. Each command has a `name`, a `summary`,
its `positionals`, and its `options`. An option has a `long` name, a `value`
placeholder, the allowed `values` when the set is closed, a `default`,
whether it is `required`, whether the user may set its default (`userDefault`),
and its `help`. An exit code has a `code`, a `name`,
and a `meaning`.

## Global options

| Option | Values | Meaning |
|---|---|---|
| `--format FORMAT` | `pretty`, `json` | Output form. Unless given or set by the user, `pretty` on a terminal and `json` otherwise. |

## User defaults

`$XDG_CONFIG_HOME/mif-release/config.toml` sets the user's own defaults. The
folder follows the [XDG Base Directory
Specification](https://specifications.freedesktop.org/basedir-spec/latest/) on
every platform: `$XDG_CONFIG_HOME` is `~/.config` unless it is set. An option on
the command line comes before the file, and the file before the built-in
default. `--help` shows the defaults in effect.

| Setting | Sets the default of |
|---|---|
| `format` | `--format` |
| `source` | `--source`. A relative path is relative to the folder of the file, and `~` is the home folder. |
| `profile` | `--profile` |
| `consumers` | `--consumers` |

Every value is a string. No other option has a user default: not the version,
where a release is written, what it is compared with, or where it is loaded.
`check`, `diff`, and `build` name each default they took from the file in the
`userDefaults` field of their output. A file that cannot be read, does not
parse, or holds another setting stops, with the problem `user-config-invalid`
and exit code 4, every command that was not given all of these options that it
has. A pipeline should pass its options, or
set `XDG_CONFIG_HOME` to a folder of its own, so that no user's file applies.

## Commands

### `check`

Validate the profile, the consumer registry, and every selected record against
the source contract.

| Option | Default | Meaning |
|---|---|---|
| `--source DIR` | `.` | The source repository root. |
| `--profile FILE` | `release-profile.yaml` | The profile, relative to the source root. |
| `--consumers FILE` | `consumers.yaml` | The consumer registry, relative to the source root. A missing file is an empty registry. |

### `diff`

Compare the source with the previous release, list each change with its kind
and level, name the consumers affected, and state the lowest version the next
release may take.

| Option | Default | Meaning |
|---|---|---|
| `--source DIR` | `.` | The source repository root. |
| `--profile FILE` | `release-profile.yaml` | The profile. |
| `--consumers FILE` | `consumers.yaml` | The consumer registry. |
| `--previous DIR` | | A directory holding the previous release. Without it, the previous release is rebuilt from the newest release tag. |

With no release tag and no `--previous`, the release is the first. `diff`
prints the list and exits with code 3 when it holds a refusal. A registry
that still names an attribute the profile has dropped does not stop `diff`,
which is how the owner learns which consumers the drop affects; it does stop
`build`, through `check`.

### `build`

Build a release directory for a given version. Refuses a version lower than
`diff` computes, and a version that is not above the previous release's.

| Option | Default | Meaning |
|---|---|---|
| `--source DIR` | `.` | The source repository root. |
| `--profile FILE` | `release-profile.yaml` | The profile. |
| `--consumers FILE` | `consumers.yaml` | The consumer registry. |
| `--previous DIR` | | A directory holding the previous release. |
| `--version VERSION` | Required | The version of the release to build. |
| `--out DIR` | Required | The directory to write. It must not exist or must be empty. |

`build` reads the source commit and its date from git, so the source must be
a git repository with its changes committed. It refuses, as
`source-not-committed` with exit code 3, a source folder that holds a changed or
untracked file.

`build` makes the release from the commit, not from the files in the folder. It
exports the commit from git, with its submodules, and reads the source there. It
also reads the source as it stands, which is what `check` and `diff` read, and
refuses, as `source-not-committed`, a source that is not the same in both. So
these stop a build: a record or a link that git ignores, a changed file that git
was told not to look at, a file outside the repository or a link that leads out
of it, a changed submodule, and a submodule that is not checked out and lies in
a folder the build reads.
A difference that no part of the release rests on, such as a comment in the
profile, does not.

Without `--previous`, `build` finds the previous release from the release
tags of the source: the tags made of the profile's tag prefix and three
numbers.
It follows the newest tag below the version being built and rebuilds that
release's records from the tag, so a release can be built at the commit its
own tag names. With no tag below, the release is the first. A release tag
above the version being built is refused as `version-too-low`. `diff`
without `--previous` follows the newest release tag.

With or without `--previous`, `build` refuses, as `version-too-low`, a
version whose release tag names another commit than the one being built: a
version that is taken never stands for a second source.

### `verify`

Check a release directory: layout, checksums, schemas, and that the graph
projects back to the records without loss.

| Argument | Meaning |
|---|---|
| `RELEASE` | The release directory. |

`verify` needs only the release and the binary. It reads no source MIF bundle.

### `load`

Run a loader's describe, plan, apply, or drift against a verified release.

| Argument or option | Meaning |
|---|---|
| `LOADER` | The loader's name, as `describe` lists it. |
| `VERB` | `describe`, `plan`, `apply`, or `drift`. |
| `--release DIR` | The release directory. Required for `plan`, `apply`, and `drift`. It is verified before the loader runs. |
| `--config FILE` | The loader's configuration file. Required for `plan`, `apply`, and `drift`. |

`load` verifies the release first and refuses, with exit code 3, to run a
loader on one that does not verify. `plan` and `drift` never change the
target. `apply` exits with code 1 when it could not carry out every action,
and `drift` exits with code 1 when it reports a difference. A loader is
handed only the environment variables its description lists.

The result document of an `apply` that exits with code 1 holds one problem
for each action that failed. In the loaders this build holds, each has the
type `target-unreachable`. A problem of the same type that stops the whole
run is written to standard error and exits with code 5.

### `describe`

Print the interface versions this build supports, the outputs it registers,
and the loaders it holds.

## Output

Under `--format json` a command that succeeds writes one document to standard
output. Each has a `command` field that names the command. Those of `check`,
`diff`, and `build` have `userDefaults` when the command took an option from the
[user's defaults](#user-defaults).

| Command | Fields |
|---|---|
| `check` | `ok`; `profile`, the profile's name; `records`, the selected records by entity type; `findings` |
| `diff` | `changes`, a change list as the [Release format](release-format.md#change-list) defines it, with a null version |
| `build` | `version`; `directory`; `manifestSha256`; `files`, the number of files written |
| `verify` | `ok`; `version`; `manifestSha256`; `checks` |
| `load` | `verb`; `document`, the loader's document as the [Loader contract](loader-contract.md) defines it |
| `describe` | `tool`, with its `name` and `version`; `interfaces`; `outputs`, each an output descriptor; `loaders`, each a description document |

Each entry of `checks` has a `name`, whether it is `ok`, and its `findings`.
`verify` runs one check for the layout, one for the checksums, and one for
each output's declared check. Its `version` is null when the manifest states
none that is three numbers.

A finding is a problem details document: `type`, `title`, `status`, `detail`,
and `instance`, with the `path` of the file, the permanent `key`, and the
`attribute` at fault where there is one.

Under `--format pretty` the same content is written as text for a person.

## Errors

A command that fails writes one problem details document to standard error, as
`mif-problem` defines it, and exits with the code the problem carries. A
problem's `type` is an address under
`https://modeled-information-format.github.io/mif-release/reference/problems/`.

## Exit codes

| Code | Name | Meaning |
|---|---|---|
| 0 | `ok` | The command did what it was asked and found nothing wrong. |
| 1 | `findings` | The command ran and found something: `check` or `verify` failed, `load … apply` could not carry out every action, or `load … drift` reported a difference. Also `diff` or `build` stopped with the `findings` problem because the source did not pass `check`. |
| 2 | `usage` | The command line was wrong. |
| 3 | `refused` | The tool refused the request: a version not above the previous release, lower than `diff` computes, or below a release tag; a permanent key changed or reused; a record removed; a source with changes that are not committed; a release that does not verify; or an output directory that is not empty. |
| 4 | `input` | A file or the git history of the source could not be read; a profile, registry, loader configuration, or user configuration is invalid; the `--version` value is not three numbers separated by full stops; the previous release has no readable index; a release lacks an output a loader reads; or an output could not be written. |
| 5 | `target` | A loader could not reach its target, or the target refused a request. |
| 70 | `internal` | A fault in the tool: an embedded schema or the embedded command definitions cannot be used. No input is known to cause it. |

## Versions

| Change | Effect on this interface |
|---|---|
| A new command, option, output field, or exit code | Minor |
| A command, option, or output field removed or given another meaning, or an exit code given another meaning | Major |
