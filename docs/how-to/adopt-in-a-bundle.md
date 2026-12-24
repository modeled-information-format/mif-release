---
diataxis_type: how-to
title: Adopt mif-release in a MIF bundle
description: Release a MIF bundle of typed records with mif-release, from the two files the MIF bundle adds to the workflow that publishes each release.
---

# Adopt mif-release in a MIF bundle

This guide takes a Modeled Information Format (MIF) bundle of typed records
to its first published release and its second. You need the MIF bundle as a git
repository on GitHub, a Rust toolchain to build the tool, and the right to
push a tag.

You will add three files to the MIF bundle and change no record:

| File | What it is |
|---|---|
| `release-profile.yaml` | What to release and how each output is shaped |
| `consumers.yaml` | The systems that load releases and what each depends on. Optional |
| `.github/workflows/release.yml` | The workflow that releases the MIF bundle on a version tag |

> **Not yet exercised.** The local steps below, 1 to 7, were run on the
> fixture MIF bundle as written. The reusable workflow that steps 8 to 11 call has
> not run on GitHub yet. `mif-release` 0.4.0 is published, so the `uses:`
> line below is pinned to the commit of that release and `tool-version` is
> `0.4.0`. `scripts/adopter-dry-run.sh` runs the workflow's steps on one
> machine, without attesting, verifying an attestation, or publishing.

## 1. Build the tool

On Linux x86-64, download release 0.4.0 and check its attestation before
you unpack it:

```bash
gh release download v0.4.0 --repo modeled-information-format/mif-release --pattern 'mif-release-0.4.0.tar.gz' --dir tool
gh attestation verify tool/mif-release-0.4.0.tar.gz --repo modeled-information-format/mif-release
tar -xzf tool/mif-release-0.4.0.tar.gz -C tool
```

The binary is `tool/mif-release`. On any other platform, build it from this
repository:

```bash
cargo build --release -p mif-release-cli
```

That binary is `target/release/mif-release`. Put the binary on your `PATH`.
The commands below are run from the root of the MIF bundle.

## 2. Bring the records to the source contract

The [Source contract](../reference/source-contract.md) is the full
statement. In brief, for each record you mean to release:

| The record has | Where |
|---|---|
| A permanent key that never changes and is never reused | The document `id`, a UUID |
| An ontology pin | `ontology.id` and `ontology.version` in the frontmatter. The version is a number the profile accepts, or `latest` to follow the MIF bundle's own definition |
| A name, an entity type, and a notation | `entity.name`, `entity.entity_type`, `entity.entity_id` |
| A status | One attribute of the entity block, the same attribute for every record of a type |
| References that resolve | A parent, a successor, or the end of a relationship names another record you release |

The MIF bundle also holds the ontology definitions the records pin, in one
directory. A record of a type you do not select is skipped, so the MIF bundle may
hold other documents.

Two rules catch most first attempts: no two records share a notation, and a
record is never deleted once released. A record that is no longer in use
takes a status the profile maps to `retired`, and stays.

## 3. Write the profile

Create `release-profile.yaml` at the root of the MIF bundle. If the MIF bundle uses
the `enterprise-architecture` ontology, start from
`fixtures/vault/release-profile.yaml` in this repository. For any other
ontology, follow [Write a profile for another ontology](write-a-profile.md).

## 4. Register the consumers

Create `consumers.yaml` at the root, with one entry for each system that
takes releases: its `name`, the role that is its `owner`, the outputs it
`reads`, and under `dependsOn` the attributes, relationships, and values its
checks rest on. The [Consumer registry](../reference/consumer-registry.md)
gives every field.

```yaml
interfaceVersion: 0.1.0
consumers:
  - name: planning-workbook
    description: A spreadsheet that reads the capability table directly, with no loader.
    owner: Planning analyst
    reads: [tables]
    dependsOn:
      attributes:
        business-capability: [level, parent_id]
```

The file is optional. Without it no change is raised to major on a
consumer's account, and the change list names no consumer.

## 5. Check the MIF bundle

```bash
mif-release check --format pretty
```

```text
check ok: profile enterprise-architecture
  9 business-capability
  5 constraint
```

`check` exits with 0 when the profile, the registry, and every selected
record meet the contract, and with 1 when it has findings. Each finding
names the file, the permanent key, and the attribute at fault. Fix each one
in the MIF bundle and run `check` again until it passes.

Commit the three files and every fix. `build` records the commit it was run
at as the release's source, so build only from a clean working tree.

## 6. See what the release will hold

```bash
mif-release diff --format pretty
```

Before the first release:

```text
compared with none: level initial; lowest next version 0.0.0
```

The first release may take any version. Number releases below 1.0 while the
model is still in development.

## 7. Build and verify a release locally

```bash
mif-release build --version 0.1.0 --out ../release-0.1.0 --format pretty
```

```text
built 0.1.0 in ../release-0.1.0: 48 files, manifest sha256 6f267df90c175f1b41d894c44ff2c16e7074e1c62fcf8d99c0ef2d7827cc383c
```

The directory given to `--out` must not exist or must be empty; keep it
outside the MIF bundle. The checksum differs for every MIF bundle and every commit.

```bash
mif-release verify ../release-0.1.0 --format pretty
```

```text
verify ok: release 0.1.0, manifest sha256 6f267df90c175f1b41d894c44ff2c16e7074e1c62fcf8d99c0ef2d7827cc383c
  layout: ok
  checksums: ok
  archimate: ok
  graph: ok
  knowledge: ok
  policy: ok
  schema: ok
  tables: ok
  vocab: ok
```

Open the files under the release directory and confirm each output holds
what its consumer expects. This local build is a rehearsal: it is not
attested and nobody should load it. The published release comes from the
workflow.

## 8. Add the workflow

Copy `fixtures/adopter/.github/workflows/release.yml` from this repository
to `.github/workflows/release.yml` in the MIF bundle:

```yaml
---
name: Release

"on":
  push:
    tags:
      - "v*.*.*"

permissions:
  contents: read

jobs:
  release:
    permissions:
      contents: write
      id-token: write
      attestations: write
    uses: modeled-information-format/mif-release/.github/workflows/adopter-release.yml@c7bd53d067f2245eaf7bc91580ccc4723562eba7
    with:
      tool-version: 0.4.0
```

Then set these:

1. **The commit in `uses:`.** The full 40-character commit of `mif-release`
   whose reusable workflow you call. The one shown is the commit of release
   0.4.0; replace it when you move to a later release. Pin to a commit,
   never to a branch or a tag: a branch or tag can be moved to other code,
   and that code would run with the permissions below.

2. **`tool-version`.** The version of the `mif-release` binary the workflow
   downloads, without a leading `v`. Give the version the pinned commit
   belongs to, so the workflow and the binary match.

3. **The other inputs**, when the defaults do not fit:

   | Input | Default | Meaning |
   |---|---|---|
   | `tool-version` | Required | The version of `mif-release` to run. |
   | `source` | `.` | The MIF bundle's root, relative to the repository root. Set it when the MIF bundle is a folder of a larger repository. |
   | `profile` | `release-profile.yaml` | The profile, relative to the source. |
   | `consumers` | `consumers.yaml` | The consumer registry, relative to the source. |
   | `tag-prefix` | `v` | The text before the version in a release tag. It must be the same as the profile's `release.tagPrefix`. |
   | `name` | The repository's name | What the archive's file name starts with. Choose it once: the next release looks for the previous archive under the same name. |

4. **The permissions.** The calling job grants three, and the reusable
   workflow gives each of its jobs only what that job needs:

   | Permission | Used for |
   |---|---|
   | `contents: write` | Creating the GitHub release. Only the publish job has it. |
   | `id-token: write` | Signing the attestation of the archive. Only the build job has it. |
   | `attestations: write` | Storing the attestation. The build job writes; the verify job only reads. |

The workflow releases only tags made of the tag prefix and a version, such
as `v1.2.0`. If the profile sets another `release.tagPrefix`, give the same
value as the `tag-prefix` input and change the workflow's tag filter to
match.

## 9. What the three jobs do

| Job | Steps | Can write to the repository |
|---|---|---|
| Check, build, and attest | Checks out the MIF bundle with its history. Takes the version from the tag. Downloads the `mif-release` archive and verifies its attestation before running it. Runs `check`. Fetches the previous release, if there is one. Runs `build`. Packs the release directory as `<name>-<version>.tar.gz`. Attests the archive's build provenance. | No |
| Verify the attestation and the release | Starts from the archive alone. Verifies the tool's attestation again, verifies the archive's attestation, unpacks it, and runs `mif-release verify`. | No |
| Publish as release assets | Runs only when the verify job passed. Creates the GitHub release for the tag with the archive and its checksum file. | Yes |

A failure in any step stops the run before anything is published.

## 10. Tag the first release

Commit the workflow, then tag the commit to release and push the tag. These
two commands were not run for this guide, for the reason at the top:

```bash
git tag v0.1.0
git push origin v0.1.0
```

The tag is the version. A published release is never modified: to correct
one, fix the MIF bundle and tag a new version.

## 11. What appears

The GitHub release for the tag is titled `Release 0.1.0`. Its notes are the
release's `CHANGES.md`. Its assets:

| Asset | Content |
|---|---|
| `<name>-0.1.0.tar.gz` | The release directory: `manifest.json`, `changes.json`, `CHANGES.md`, `index.json`, and one directory for each output |
| `<name>-0.1.0.tar.gz.sha256` | The archive's SHA-256 checksum |

The archive's attestation is held by GitHub, not among the assets. A
consumer checks all of it by following
[Verify a release as a consumer](verify-a-release.md).

## 12. The second release

1. Change the MIF bundle and commit. Then see what the change amounts to. `diff`
   compares with the newest release tag:

   ```bash
   mif-release diff --format pretty
   ```

   ```text
   compared with 0.1.0: level minor; lowest next version 0.2.0
     - renamed (minor): HM.1 Berth Care: name changed from 'Berth Upkeep' to 'Berth Care'. Affects: harbour-handbook.
   ```

2. Tag a version no lower than the one `diff` states. A lower one is
   refused, in the workflow as it is locally:

   ```bash
   mif-release build --version 0.1.1 --out ../release-0.1.1
   ```

   ```text
   "detail": "refused: 0.1.1 is lower than 0.2.0, the lowest version these changes allow (level minor)",
   ```

   The command exits with 3.

3. Push the tag, as in step 10.

The workflow finds the first release without being told. It asks GitHub for
the repository's published releases, leaving out drafts and pre-releases,
and takes the one with the highest version below the tag being built; downloads `<name>-<version>.tar.gz` from it; verifies that
archive's attestation; unpacks it; runs `mif-release verify` on it; and
passes the directory to `build` as `--previous`. The new release's
`changes.json` and `CHANGES.md` are the comparison of the two.

So the chain rests on the published releases. Do not delete one, do not
publish a release of the MIF bundle by another route, and do not change the
`name` input once a release exists.

Locally there is no published archive to fetch. Without `--previous`,
`diff` and `build` rebuild the earlier release's records from the MIF bundle's
release tags. To compare with a downloaded archive, unpack it and name the
directory:

```bash
mif-release diff --previous ../previous --format pretty
```

## Related

- [Source contract](../reference/source-contract.md)
- [Profile](../reference/profile.md)
- [Consumer registry](../reference/consumer-registry.md)
- [Command line](../reference/command-line.md)
- [Release format](../reference/release-format.md)
- [Write a profile for another ontology](write-a-profile.md)
- [Verify a release as a consumer](verify-a-release.md)
- [Choose an output or a loader](choose-an-output-or-a-loader.md)
