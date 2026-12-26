---
diataxis_type: reference
title: Version rules
description: Every kind of change the classifier reports, its level, how the level of a release sets the next version, the refusals, and how the previous release is found.
---

# Version rules

These are the rules `diff` and `build` apply. The classifier is
`crates/mif-release-core/src/changes.rs`; the version check is in
`crates/mif-release-core/src/release.rs`. The documents the rules produce are
defined in the [Release format](release-format.md).

The examples use the invented fixture in `fixtures/vault/`.

## What is compared

| Side | What it is |
|---|---|
| Before | The index of the previous release: each type's contract, every record, every relationship, and the outputs with their versions and the checksums of their mappings. |
| After | The same index, made from the source as it stands. |

Records are matched on the permanent key. Nothing else in a release is
compared.

## Kinds of change

A change is breaking when its level is major. The level in this table is the
default; the next two tables state what raises it.

| Kind | Default level | Breaking by default | Reported when |
|---|---|---|---|
| `correction` | Patch | No | A record's checksum, name, earlier notations, or successors differ, or the relationships that start at it and do not bind do, its type is the same, and no other change accounts for the record: none has it as its `key`, apart from a `merged`, and no `merged` holds it in its `related`. So a record that replaces others may have a correction of its own. An attribute of the contract is never the difference. |
| `record-added` | Minor | No | A record's permanent key is not in the previous release. |
| `renamed` | Minor | No | An attribute the profile's `changes` gives this kind has another value. In the fixture: `name`. |
| `redefined` | Minor | No | An attribute the profile's `changes` gives this kind has another value. In the fixture: `definition` and `statements`. |
| `attribute-changed` | Minor | No | An attribute held in the index for the record, with no entry in `changes`, has another value. Also a contract attribute compared as structure whose difference no other change states; see the row "Structure" below. Also a notation that changed while the parent did not; the attribute is then `entity_id`. |
| `moved` | Minor | No | The record's parent differs, for a type with a hierarchy in either release. So a `parent` that leaves the profile moves every record that had one. A notation that changed in the same release is stated in the summary and is not a second change. |
| `status-changed` | Minor | No | The release status differs, and the record was not retired in this release. |
| `binding-added` | Minor | No | A relationship the profile marks `binding: true` is in the source and not in the previous release, and the record it starts at is in both. |
| `binding-removed` | Minor | No | A binding relationship is in the previous release and not in the source, and the record it starts at is in both. |
| `strength-changed` | Minor | No | An attribute the profile's `changes` gives this kind has another value. In the fixture: `hardness`. |
| `split` | Major | Yes | A record went to the status retired in this release and names more than one successor. `related` holds the successors. |
| `merged` | Major | Yes | Two or more records went to retired in this release, each names one successor, it is the same one, and it is in the release. One change is reported, on the successor's key. `related` holds the records retired. |
| `retired` | Major | Yes | A record went to retired in this release and names no successor, or names one successor that no other record retired in this release names. In the second case `related` holds the successor. |
| `contract-attribute-removed` | Major | Yes | An attribute is in a type's contract in the previous release and not in the source, and no attribute took its place. |
| `contract-attribute-renamed` | Major | Yes | An attribute left a type's contract, and an attribute that entered it holds, on every record of the type in the previous release, the value the first one held. At least one of those values is not null. |
| `contract-attribute-added` | Minor | No | An attribute is in a type's contract in the source and not in the previous release, the type is in both, and the attribute took the place of no other. |
| `output-added` | Minor | No | An output of the source's profile is not in the previous release. |
| `output-removed` | Major | Yes | An output of the previous release is not in the source's profile. |
| `output-reshaped` | Major | Yes | An output's version rose by a major number, or by a minor number while its new version is below 1.0, or its mapping in the source's profile is not the one of the previous release. The order of the members of an object in the mapping does not count. The tool cannot tell a mapping change that breaks a reader from one that does not, so each is major. |

| Detail | Rule |
|---|---|
| Structure | The status, the parent, the earlier notations, the successors, and each attribute that holds a relationship are compared as structure. A difference in one of them never takes a kind from `changes`. |
| Structure in the contract | Where the contract holds such an attribute and no other change to the record states the difference, the difference is `attribute-changed`. Another change states it when the status changed, the record moved, the notation changed and the list of earlier notations gained the old one and nothing else, the record was retired (for its successors), or its bindings changed (for the attribute that holds them). |
| The notation and the type in the contract | A contract that lists `entity_id` or `entity_type` adds no change of its own. A new notation is reported once, and another type is the refusal `key-reused`. |
| Attributes compared | The contract attributes, and any other attribute the profile's `changes` names. An attribute is compared only when the record has it in both releases. |
| A record of another type under the same key | No change is reported. It is the refusal `key-reused`. |
| First release | No changes are listed. |
| What is not compared | The name of the attribute that holds a type's status or parent. What the attribute says is compared, and so is its name where it is in the contract. A lower version of an output, and a higher patch number of one, are not reported. |
| Order | Changes with a key first, by key; then by kind, in the order of the table above; then by attribute, a change without one first; then by type; then by summary. |

## What raises a level

| Cause | Applies to | Effect |
|---|---|---|
| The profile's `changeRules.levels` | Any kind the profile schema lists | The level is the higher of the default and the level given. |
| A registered consumer lists the attribute under `dependsOn.values`, and takes the record's status before or after the change | `renamed`, `redefined`, `strength-changed`, `attribute-changed`, `moved`, `status-changed`, and `binding-added` and `binding-removed` for the attribute that holds the binding | Major |
| A status change takes the record out of the `statuses` of a registered consumer that depends on the record's type | `status-changed` | Major |
| A registered consumer lists the relationship type under `dependsOn.relationships`, and takes the status of the record the binding starts at: after the change for an addition, before it for a removal | `binding-added`, `binding-removed` | Major |

A consumer's entry never lowers a level. The
[Consumer registry](consumer-registry.md) states which consumers each kind
names.

## The level of a release

| `level` | When | `breaking` | `minimumVersion` |
|---|---|---|---|
| `initial` | There is no previous release. | False | `0.0.0` |
| `none` | There is a previous release and no change. | False | Null |
| `patch` | The highest level among the changes is patch. | False | From the next table |
| `minor` | The highest level among the changes is minor. | False | From the next table |
| `major` | Any change is major. | True | From the next table |

The level of a release is the highest level among its changes. Where a
refusal stands, `minimumVersion` is null whatever the level.

## From level to version

For a previous release `X.Y.Z`:

| Level | Lowest next version, `X` is 0 | Lowest next version, `X` is 1 or more |
|---|---|---|
| Patch | `0.Y.(Z+1)` | `X.Y.(Z+1)` |
| Minor | `0.(Y+1).0` | `X.(Y+1).0` |
| Major | `0.(Y+1).0` | `(X+1).0.0` |

Below 1.0 a major change raises the minor number. The change list still
marks it `major` and `breaking`.

## What `build` accepts as a version

The checks run in this order. The first that fails stops the build.

| Check | Failure | Problem type | Exit code |
|---|---|---|---|
| `--version` is three numbers separated by full stops, with no pre-release or build part. | The text given | `invalid-input` | 4 |
| Without `--previous`: no release tag is above the version. | The tag | `version-too-low` | 3 |
| No refusal stands. | The first refusal | The refusal's kind | 3 |
| The version is above the previous release's. | Both versions | `version-too-low` | 3 |
| The version is not below `minimumVersion`. | Both versions and the level | `version-too-low` | 3 |
| With or without `--previous`: a release tag of the version, if there is one, names the commit being built. | The tag and both commits | `version-too-low` | 3 |

| Case | Result |
|---|---|
| First release | Any version from `0.0.0` up is accepted. |
| A version above `minimumVersion` | Accepted. The rules set a lowest version, not the version. |
| Nothing changed (`level` is `none`) | Any version above the previous release's is accepted. |

## Refusals

A refusal is a change that may not be released at any version. `diff` lists
refusals in its document under `refusals` and exits with code 3. `build`
stops with a problem whose type is the kind of the first refusal, and exits
with code 3. A problem type is the address
`https://modeled-information-format.github.io/mif-release/reference/problems/<type>/v1`.

| Refusal and problem type | Reported when |
|---|---|
| `key-changed` | A permanent key of the previous release is missing from the source, and a record whose key is new holds the same notation. |
| `key-reused` | A permanent key is held by a record of another type, or by a record that was retired in the previous release and is not retired in the source. |
| `record-removed` | A permanent key of the previous release is missing from the source, and no record with a new key holds its notation. |

## What a profile can change

| Profile field | Effect on these rules |
|---|---|
| `changeRules.levels` | Raises the level of a kind. A level below the default fails `check` with the finding `invalid-profile`, and is ignored by the classifier. |
| `types.<type>.changes` | Gives a difference in an attribute its kind: `correction`, `renamed`, `redefined`, `attribute-changed`, `moved`, `status-changed`, or `strength-changed`. Any other kind fails `check`, and so does `correction` for an attribute in the contract. |
| `types.<type>.contract` | Sets which attributes are compared, and which additions and removals are contract changes. |
| `types.<type>.status.map` | Sets the release status of each source value, so which edits are retirements. |
| `relationships[].binding` | Sets which relationships give binding changes. |
| `outputs` | Sets which outputs a release holds, so which are `output-added` and `output-removed`. A change to a mapping is `output-reshaped`. |
| `release.tagPrefix` | Sets which git tags mark releases. Default `v`. |

A profile cannot lower a level, cannot turn a refusal into a change, and
cannot change the mapping from level to version. The profile schema's list
of kinds does not hold `output-removed` and `output-reshaped`, so neither
can be named under `changes` or `changeRules.levels`.

## How the previous release is found

| Command line | Previous release |
|---|---|
| `--previous DIR` | The release in `DIR`. Its `index.json` is compared. A directory without a readable index, or with one that does not conform to its schema or follows another major version of the release format, is refused with `invalid-input`, exit code 4. |
| `diff` without `--previous` | The newest release tag. Every file of its tree is exported from git, whatever `.gitattributes` says about archives, with the files of each submodule at the commit the tag records, and its index is made again from that tree: the records and the profile are those of the tag. The registry of the tag is not read; the consumers are those of the source. |
| `build --version V` without `--previous` | The newest release tag below `V`. A tag equal to `V` is passed over, so a release can be built at the commit its own tag names, and at no other. |
| No `--previous` and no release tag that qualifies | None. The release is the first. |

A release tag is the profile's `tagPrefix` followed by a version, for example
`v0.2.0`. A tag with the prefix that does not end in three numbers is ignored, so a pre-release tag such as `v1.0.0-rc.1` is not a release.
The newest tag is the one with the highest version, not the latest date.

An index made again from a tag takes its output versions from the running
build, not from the build that made the tagged release. Both sides of the
comparison then carry the same output versions, so an `output-reshaped`
change between two versions of the tool is seen only when the previous
release is given with `--previous DIR`. A change to a mapping is seen either
way, unless the release in `DIR` has a format version below 0.3.0, which does
not hold the checksum of a mapping.

The source of a tag was released as it is. The rules for the form of a profile
are not applied to it again, so a rule added to `check`
since does not stop the comparison. Another finding in it, such as a reference
that leads to no record, does; the error names the tag, and `--previous DIR`
is the way past it. So it is for a tag that holds no profile at the path given,
and for one whose submodule is at a commit this copy of the repository does
not hold; both are `invalid-input`, exit code 4. Where the tags are older than
the use of this tool, another `release.tagPrefix` passes over them.

## Related

- [Release format](release-format.md): the change list these rules fill in
- [Consumer registry](consumer-registry.md): which consumers a change names
- [Profile](profile.md): `changes`, `contract`, and `changeRules`
- [Exit codes](exit-codes.md): every code, by command
- [Command line](command-line.md): `diff` and `build`
- [How change levels are decided](../explanation/how-change-levels-are-decided.md): why the rules are these
- [Decision 010](../adr/ADR-010-change-classification-rules.md): renames, corrections, and consumers
