# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

Each of the seven interfaces has a version of its own, apart from the version
of the tool. An entry names an interface version when a release changes one.

## [Unreleased]

### Added

- **Loaders**: `retrieval-index`, in the new crate `mif-release-loader-retrieval-index`. It brings the index that `mif-retrieval` searches up to date with a release. ([#18](https://github.com/modeled-information-format/mif-release/pull/18))
- **Documentation**: a documentation site at <https://modeled-information-format.github.io/mif-release/>, built from `docs/` by the Astro and Starlight project in `site/`, with a check of every internal link of the built pages.
- **Project**: this changelog, `CONTRIBUTING.md`, `CODEOWNERS`, a pull request template, and the hero graphic.

### Changed

- **Documentation**: the repository follows the organization's style standard. Decision records move from `docs/decisions/NNNN-title.md` to `docs/adr/ADR-NNN-title.md` and keep their numbers; `docs/tutorial/` becomes `docs/tutorials/`; a set of MIF documents, once called a vault, is called a MIF bundle, and an Open Policy Agent bundle is always called an OPA bundle, so the guide to adopting the tool is now `docs/how-to/adopt-in-a-bundle.md`. On the site, each old address redirects to the new one. The site moves to Astro 7.5.3 and Starlight 0.43.4 and takes the organization's stylesheet. No command, option, interface, or output changes.
- **Dependencies**: the `mif-*` crates move from 0.18.1 to 0.21.0. The `mif-retrieval` crates now come from crates.io, at the same version, and no longer from a Git repository, so nothing in the build comes from outside crates.io. A record whose text opens with an indented line, such as a code block, is accepted now; `check` refused it, because the indentation was lost.
- **Stricter validation**: `check` now refuses a record in which a date, a date and time, or an address does not have the form its schema asks for, because `mif-schema` tests that since 0.19.1. Examples are `soon` as a date, a date and time without a time zone (`2026-07-02T10:30:00`), and a relative address where a full one is needed. `diff` and `build` refuse it too. The same holds for an ontology definition, whose `schema_url` must be a full address. To correct a value, write the date alone (`2026-07-02`) or add the time zone (`2026-07-02T10:30:00Z`), and write the whole address, percent-encoded. A release that is already published and holds such a value still verifies, and every loader but one still carries it. The `retrieval-index` loader refuses it, because the index does not take such a record: correct the source, publish the next release, and load that one.
- **Dependencies**: `jsonschema` 0.66.1 to 0.67.0. No code changed.
- **Dependencies**: the `mif-*` crates move from 0.17.0 to 0.18.1, and the `mif-retrieval` crates to the commit that made the same move, so both use one version. `mif-frontmatter` 0.18 reads every line ending as `\n`. A record that has `\r\n` after its first line therefore gets a body without the `\r`, and a new checksum, once: `diff` and `build --previous` against a release made by an earlier version of the tool report such a record as changed. A file whose first line ends in `\r\n`, or that starts with a byte order mark, is read as a record from this release on, so a checkout on Windows with `core.autocrlf=true` gives the records, and the checksums, of a checkout elsewhere; before, every such file was passed over as not a record. ([#35](https://github.com/modeled-information-format/mif-release/pull/35))
- **Dependencies**: the `mif-*` crates move from 0.15.0 to 0.17.0, and the `mif-retrieval` crates to the commit that made the same move, so both use one version. ([#29](https://github.com/modeled-information-format/mif-release/pull/29))
- **`graph` output 0.2.0**: gives the source path of each record, so a reader can tell which record a relationship that names its target by path points to. A release made before still verifies. ([#18](https://github.com/modeled-information-format/mif-release/pull/18))

- **Release format 0.3.0**: a contract attribute or an output that enters a release is reported, as `contract-attribute-added` or `output-added`, both minor. A change to an output's mapping in the profile is `output-reshaped`, which is major; `index.json` holds the checksum of each mapping. A release of this version does not verify with a `mif-release` made before it, so update the tool where releases are read.
- **Profile 0.2.0**: `changeRules.levels` may name the two new kinds. A profile written for 0.1.0 is valid, unless `check` finds in it what the entry on `check` below lists.

### Fixed

- **Change classification**: a contract attribute that holds earlier notations, successors, or a relationship is reported as `attribute-changed` when no other change states the difference. Before, such an edit was a patch-level correction that said no contract attribute changed, so some releases now need a higher version. A move that changes the notation, a binding, and a merge of records of two types each name every consumer they affect, and one new attribute is no longer reported as the new name of two old ones. A `parent` that leaves the profile is `moved` for each record that had one, and a relationship that does not bind, an earlier notation, or a successor that leaves or enters a release because the profile changed is a `correction`; none was reported. A new notation and the list that keeps the old one are one change.
- **Omitted attributes**: an attribute that moves to `omit` and is still named under `changes` is no longer compared; its old values were written to `changes.json` and `CHANGES.md`.
- **`check`**: refuses a contract attribute that has the name of a field every record has, such as `type` or `key`, unless both mean the same; the outputs wrote the field in its place. Refuses a contract attribute whose changes the profile calls a `correction`, a kind under `changes` that does not describe an attribute, an attribute both in the contract and under `omit`, and a parent or relationship attribute that no record can carry. Refuses `name`, `entity_id`, and `entity_type` under `omit`, since every output names a record by them. Refuses a name under `omit` or `changes` that no selected record carries and the type's own schema does not define: a misspelt name under `omit` published the attribute it was meant to keep back. Refuses an absolute path as the ontology corpus or as a selected folder, and a reference or an earlier notation that is not text, such as `1.2` without quotes, which was dropped without a word. Refuses a registry written for another major version of its interface. Refuses a symbolic link or a selected folder that leads out of the source. Accepts a document's own relationship that names its target by path, and two relationship rules that read one source and end at different types.
- **`build`**: makes the release from the commit it names, exported from git with its submodules, and refuses a source that is not the same as it stands, whatever the reason: a record or a symbolic link git ignores, a changed file git was told not to look at, a file outside the repository or a link that leads out of it, a changed submodule, or one in a selected folder that is not checked out. Decision record 016. Refuses a version whose release tag names another commit, with or without `--previous`; before, it built a second, different release of the same version. Works when git is set to show signatures, and in a git hook or `git rebase --exec`: the variables git sets there, such as `GIT_DIR`, no longer lead `diff` and `build` to another repository or index. A local `git replace` is not followed: it put the files of another commit into the release. Leaves no partial release behind when a file cannot be written. A contract that lists `entity_id` or `entity_type` gets its value, not null.
- **Previous release**: a pre-release tag is no longer taken for a release; the tagged tree is exported whole, whatever `.gitattributes` leaves out of archives, and into a folder only the user can open. `tar` is no longer needed. Tags are found when git is set to print columns. A rule added to `check` since a tag was made no longer stops a comparison with it, and another fault in it, such as a missing profile, is reported with the name of the tag and the way past it. The tag's own registry is not read. The files of submodules are part of the tagged tree. An absolute `--profile` reads the profile of the tag; before, it read the current one, so a contract change went unseen. A directory given with `--previous` whose index is not valid is refused; before, the version rules were skipped.
- **Consumer registry**: a `consumers.yaml` that is a broken link or cannot be reached is an error, not an empty registry.
- **`verify`**: accepts a release of a later minor version of the format that holds fields or kinds of change this build does not know. Reports a date that is not one. A release directory that holds a symbolic link is not read, by `verify` or by a loader.
- **Command line 0.3.0**: the `version` that `verify` prints is null when the manifest states none that is valid; the schema ties each `load` document to its verb.
- **Outputs**: a contract attribute that holds the status has the release status in every output that carries contract attributes, as in the index, also where the attribute is not named `status`. The tables held the source's own value, which their schema refuses.
- **Release format**: a record that replaces others keeps its own `correction`; a binding is matched to the relationship rule that ends at its type, so the right consumers are named; a repeated successor is one successor, a relationship that two rules read is one relationship, a backslash before a bar no longer breaks the table in `CHANGES.md`, a line break in a value no longer breaks the table in `CHANGES.md`, and the manifest schema refuses a path with an empty, `.`, or `..` part.
- **Documentation**: the consumer registry page no longer says that `check` reports a loader this build does not hold; it never did.
- **Documentation**: decision record 015 is a valid Structured MADR record. It lacked the primary and secondary decision drivers, the advantages, disadvantages, and risks of each option, and the audit summary. The decision is unchanged.
- **Project**: the workflow `decisions.yml` validates every decision record with the organization's `structured-madr` action on each pull request, so a record that is not valid is found before the merge.

## [0.4.0] - 2026-12-16

### Added

- **Command line 0.2.0**: `$XDG_CONFIG_HOME/mif-release/config.toml` sets a user's defaults for `--format`, `--source`, `--profile`, and `--consumers`. An option on the command line comes before the file, and no other option can be set there. A path in the file may start with `~`. `check`, `diff`, and `build` name the defaults they took in the `userDefaults` field of their output. A file that cannot be used stops a command only when the command needs it, with the problem `user-config-invalid`. Decision record 015. ([#15](https://github.com/modeled-information-format/mif-release/pull/15))

## [0.3.0] - 2026-12-12

### Added

- **`knowledge` output 0.1.1**: five derived metadata fields, declared in the profile: a reference as a notation, an ancestor at a level, a relationship rolled up to a level, the count of a relationship, and the distinct values of a list attribute. A derived list holds each value once, sorted, and is left out when empty. The limit of 10 items in a list stays. Decision record 014. ([#9](https://github.com/modeled-information-format/mif-release/pull/9), [#10](https://github.com/modeled-information-format/mif-release/pull/10))
- **Fixtures**: a second invented MIF bundle, `vault-tool-lending`, under another ontology, with tests that fail if the code of the `knowledge` output holds a name either profile declares. ([#12](https://github.com/modeled-information-format/mif-release/pull/12))

### Changed

- **Documentation**: the worked profile in the how-to "Write a profile for another ontology" is the second fixture's profile, kept equal to it by a test. ([#12](https://github.com/modeled-information-format/mif-release/pull/12))

## [0.2.0] - 2026-12-12

### Added

- **Source contract 0.2.0**: a record's ontology version may be the word `latest`: the version of the definition the MIF bundle holds at the released commit. A release never says `latest`; the manifest and every record in the `graph` output name the exact version. Decision record 013. ([#5](https://github.com/modeled-information-format/mif-release/pull/5))

### Changed

- **Dependencies**: the `mif-rs` crates move to 0.15.0. ([#5](https://github.com/modeled-information-format/mif-release/pull/5))

## [0.1.0] - 2026-12-12

### Added

- The first release: the seven versioned interfaces with their schemas and reference pages; the commands `check`, `diff`, `build`, `verify`, `load`, and `describe`; seven outputs (`graph`, `tables`, `vocab`, `archimate`, `policy`, `schema`, `knowledge`); the loader contract with its conformance kit and four loaders (`tables`, `opa`, `site`, `kb`); change classification and the version rules; the invented fixture MIF bundle; and the reusable workflow a MIF bundle calls to release itself.
- An attested release pipeline: each release holds a Linux x86-64 binary in a `tar.gz` archive, its checksums, and a CycloneDX bill of materials, with build provenance and a signed verdict for each gate.

[Unreleased]: https://github.com/modeled-information-format/mif-release/compare/v0.4.0...HEAD
[0.4.0]: https://github.com/modeled-information-format/mif-release/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/modeled-information-format/mif-release/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/modeled-information-format/mif-release/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/modeled-information-format/mif-release/releases/tag/v0.1.0
