---
diataxis_type: reference
title: Exit codes
description: Every exit code of the mif-release command line, by command, with the problem types that carry it.
---

# Exit codes

The codes are defined in `crates/mif-release-core/schemas/cli-commands.json`
and summarized on the [Command line](command-line.md#exit-codes) page. This
page lists them by command, with the problem type that carries each.

## Where the result is written

| Result | Standard output | Standard error | Code |
|---|---|---|---|
| The command ran | The command's document | Nothing | 0, 1, or 3 |
| The command stopped | Nothing | One problem details document | The code the problem carries |

A problem's `type` is
`https://modeled-information-format.github.io/mif-release/reference/problems/<type>/v1`.
The tables below give `<type>`.

## Codes

| Code | Name | Meaning |
|---|---|---|
| 0 | `ok` | The command did what it was asked and found nothing wrong. |
| 1 | `findings` | The command ran and found something, or the MIF bundle did not pass `check`. |
| 2 | `usage` | The command line was wrong. |
| 3 | `refused` | The tool refused the request. |
| 4 | `input` | A file, a value, or the source's history could not be read or is invalid. |
| 5 | `target` | A loader could not reach its target. |
| 70 | `internal` | A fault in the tool. |

The code sets no other value.

## Every command

| Code | When | Problem type |
|---|---|---|
| 0 | `--help` or `--version` was given. The text goes to standard output. | None |
| 2 | No command, an unknown command, an unknown option, a missing required argument or option, or a value outside an option's list. | `usage` |
| 4 | The user's [configuration file](command-line.md#user-defaults) is there but cannot be read, does not parse, or holds a setting or value that is not allowed, and the command was not given every option the file may set. | `user-config-invalid` |
| 70 | An embedded schema or the embedded command definitions cannot be used, or a problem carries no code. | `embedded-schema-unusable`, `unknown-schema`, `not-implemented`, `usage` |

No command given to a released build is known to produce code 70. It marks a
fault in the build itself.

## `check`

| Code | When | Problem type |
|---|---|---|
| 0 | The document's `ok` is true. | None |
| 1 | The document's `ok` is false. The findings are in the document. | None; each finding has a type of its own |
| 4 | The profile, or another file of the source, cannot be read. A missing registry is an empty registry and is not an error. | `unreadable` |
| 4 | The profile or the registry is not valid. | `invalid-input` |

## `diff`

| Code | When | Problem type |
|---|---|---|
| 0 | The change list holds no refusal. This includes a first release and a list with no changes. | None |
| 1 | The MIF bundle does not pass `check`. A registry that names an attribute the profile has dropped is the one finding that does not stop `diff`. | `findings` |
| 3 | The change list holds a refusal. The list is still printed. | None; the refusals are in the document |
| 4 | A file of the source or of `--previous` cannot be read. | `unreadable` |
| 4 | The profile or registry is not valid, the release in `--previous` has no readable and valid index, or the release tag compared with holds no profile or cannot be read whole. | `invalid-input` |
| 4 | Without `--previous`: the source is not a git repository, or its tags cannot be read. | `history-unreadable` |

## `build`

| Code | When | Problem type |
|---|---|---|
| 0 | The release directory was written. | None |
| 1 | The MIF bundle does not pass `check`. | `findings` |
| 3 | The version is not above the previous release's, is below the lowest version the changes allow, is below a release tag, or has a release tag that names another commit. | `version-too-low` |
| 3 | A record kept its notation and has another permanent key. | `key-changed` |
| 3 | A permanent key belongs to a record of another type, or to a retired record put back into use. | `key-reused` |
| 3 | A record of the previous release is missing from the source. | `record-removed` |
| 3 | The directory given to `--out` exists and is not empty. | `output-directory-not-empty` |
| 3 | The source holds a changed or untracked file, or the build reads a file that git ignores, that has a change, or that lies outside the repository, follows a link that git ignores, or reads a submodule at another commit than the recorded one, so the release would not match the commit it names. | `source-not-committed` |
| 4 | `--version` is not three numbers separated by full stops. | `invalid-input` |
| 4 | A file of the source or of `--previous` cannot be read, or the release cannot be written. | `unreadable` |
| 4 | The profile or registry is not valid, the release in `--previous` has no readable and valid index, or the release tag compared with holds no profile or cannot be read whole. | `invalid-input` |
| 4 | The source is not a git repository with at least one commit. | `history-unreadable` |
| 4 | An output cannot write a record in its form, or wrote outside its directory. | `output-failed` |
| 4 | The manifest the build made does not meet its schema. | `schema-violation` |

## `verify`

| Code | When | Problem type |
|---|---|---|
| 0 | The document's `ok` is true. | None |
| 1 | The document's `ok` is false. The findings are in the document, by check. | None; each finding has a type of its own |
| 4 | The directory or its `manifest.json` cannot be read. | `unreadable` |
| 4 | `manifest.json` is not JSON, or the directory holds a symbolic link or a special file. | `invalid-input` |

## `load`

| Code | Verb | When | Problem type |
|---|---|---|---|
| 0 | `describe` | Always, for a loader this build holds. | None |
| 0 | `plan` | The plan was made. A plan with actions to take is still code 0. | None |
| 0 | `apply` | The result's `ok` is true. | None |
| 0 | `drift` | The drift document's `inSync` is true. | None |
| 1 | `apply` | The result's `ok` is false: an action could not be carried out. The result is printed. | None; the result's `problems` hold them, each of the type `target-unreachable` in the loaders this build holds |
| 1 | `drift` | The drift document's `inSync` is false. The differences are printed. | None |
| 2 | Any | No loader has the name given, or `--release` or `--config` is missing for `plan`, `apply`, or `drift`. | `usage` |
| 3 | `plan`, `apply`, `drift` | The release does not verify. | `release-not-verified` |
| 4 | `plan`, `apply`, `drift` | The release directory or its manifest cannot be read. | `unreadable`, `invalid-input` |
| 4 | `plan`, `apply`, `drift` | The configuration file cannot be read, or does not meet the loader's schema. | `loader-configuration-invalid` |
| 4 | `plan`, `apply`, `drift` | The release does not hold an output the loader reads. | `release-lacks-output` |
| 5 | `plan`, `apply`, `drift` | The target cannot be reached, or refused a request. | `target-unreachable` |

## `describe`

| Code | When | Problem type |
|---|---|---|
| 0 | Always, apart from the rows under [Every command](#every-command). | None |

## Problem types

Each problem also carries a `status`, the number it would have over HTTP.

| Problem type | Status | Code | Raised by |
|---|---|---|---|
| `findings` | 422 | 1 | `diff`, `build` |
| `usage` | 400 | 2 | Every command |
| `version-too-low` | 409 | 3 | `build` |
| `key-changed` | 409 | 3 | `build` |
| `key-reused` | 409 | 3 | `build` |
| `record-removed` | 409 | 3 | `build` |
| `output-directory-not-empty` | 409 | 3 | `build` |
| `source-not-committed` | 409 | 3 | `build` |
| `release-not-verified` | 409 | 3 | `load` |
| `unreadable` | 404 | 4 | Every command that reads a file |
| `history-unreadable` | 404 | 4 | `diff`, `build` |
| `invalid-input` | 422 | 4 | `check`, `diff`, `build`, `verify`, `load` |
| `schema-violation` | 422 | 4 | `build` |
| `output-failed` | 422 | 4 | `build` |
| `loader-configuration-invalid` | 422 | 4 | `load` |
| `release-lacks-output` | 422 | 4 | `load` |
| `target-unreachable` | 502 | 5 | `load` |
| `not-implemented` | 501 | 70 | None in this build |
| `embedded-schema-unusable` | 500 | 70 | Any command, on a faulty build |
| `unknown-schema` | 500 | 70 | Any command, on a faulty build |

## Related

- [Command line](command-line.md): the commands, their options, and their output
- [Version rules](version-rules.md): what `build` refuses and why
- [Loader contract](loader-contract.md): the codes a loader run as a process returns
- [Release format](release-format.md): the change list and its refusals
- [First release](../tutorials/first-release.md): codes 0 and 1 seen in use
