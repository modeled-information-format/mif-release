---
diataxis_type: how-to
title: Verify a release as a consumer
description: Check a release you received before you use it, pin it, and read its change list to see whether it concerns you.
---

# Verify a release as a consumer

You have been told that a MIF bundle published a release, and your system reads
it. This guide checks the release before you use it. You need the GitHub
command line, `gh`, signed in, and `jq` for the reading steps.

Below, `OWNER/BUNDLE` is the MIF bundle's repository, `bundle` is the name its
archives start with, and `0.2.0` is the release.

> No release of a MIF bundle is published yet, so the `gh` commands in steps 1 and
> 2 were not run on a MIF bundle's release. The same two commands, download and
> `gh attestation verify`, were run on `mif-release`'s own releases 0.1.0, 0.2.0, 0.3.0, and 0.4.0 and
> passed. Every other command was run on a release built from the fixture
> MIF bundle.

## 1. Get the release archive and check its attestation

```bash
gh release download v0.2.0 --repo OWNER/BUNDLE --pattern 'bundle-0.2.0.tar.gz*' --dir assets
```

This fetches the archive, `bundle-0.2.0.tar.gz`, and its checksum file,
`bundle-0.2.0.tar.gz.sha256`.

```bash
gh attestation verify assets/bundle-0.2.0.tar.gz --repo OWNER/BUNDLE
```

A pass says the archive was built by a workflow run of that repository and
has not changed since. Stop if it fails.

The checksum file guards against a damaged download and nothing more, since
it comes from the same place as the archive:

```bash
(cd assets && shasum -a 256 -c bundle-0.2.0.tar.gz.sha256)
```

```text
bundle-0.2.0.tar.gz: OK
```

## 2. Get the tool and check its attestation

Take the version of `mif-release` you trust, not one the release names.

```bash
gh release download v0.4.0 --repo modeled-information-format/mif-release --pattern 'mif-release-0.4.0.tar.gz' --dir tool
```

```bash
gh attestation verify tool/mif-release-0.4.0.tar.gz --repo modeled-information-format/mif-release
```

```bash
tar -xzf tool/mif-release-0.4.0.tar.gz -C tool
```

The archive holds the `mif-release` binary. Put `tool` on your `PATH`.
[SECURITY.md](../../SECURITY.md) lists the tool's other attestations and how
to check each.

Until a release of the tool is published, build it from the repository
instead: `cargo build --release -p mif-release-cli`.

## 3. Unpack the release

```bash
mkdir received && tar -xzf assets/bundle-0.2.0.tar.gz -C received
```

Unpack into an empty directory. A file that the manifest does not list fails
the next step.

## 4. Run `verify`

```bash
mif-release verify received --format pretty
```

```text
verify ok: release 0.2.0, manifest sha256 21a945d7d3b299beebe40f57cd91afb936e0d910576a09b793ba02536e49be8c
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

The command exits with 0 when every check passes and with 1 when one does
not. A failure names the file:

```text
verify FAILED: release 0.2.0, manifest sha256 21a945d7d3b299beebe40f57cd91afb936e0d910576a09b793ba02536e49be8c
  layout: ok
  checksums: FAILED
  - checksum mismatch: tables/constraint.csv does not match the size and checksum in the manifest [tables/constraint.csv]
```

Do not use a release that fails. Ask the MIF bundle's owner for a new one; a
published release is never repaired in place.

`verify` reads only the directory. It needs no MIF bundle, no network, and no
credentials.

## 5. Know what the two checks establish

| Question | Answered by |
|---|---|
| Was this archive built by the MIF bundle's own workflow, and is it unchanged since? | The attestation, step 1 |
| Is the tool I am checking with the one its repository built? | The attestation, step 2 |
| Does the directory hold exactly the files its manifest lists, each with the size and checksum the manifest gives? | `verify`: `layout` and `checksums` |
| Does each output pass the check that output declares? | `verify`: one line for each output |
| Do the records in the graph project back to documents without loss? | `verify`: `graph` |

What `verify` does not establish:

- **Who made the release.** `verify` checks a directory against its own
  manifest. A directory rebuilt by someone else, with a manifest to match,
  passes. The attestation and the pin in step 7 cover that.
- **That the records are right.** It reads no source MIF bundle and judges no
  content.
- **That the ArchiMate file is valid against The Open Group's schema.**
  `verify` checks that file's structure only: well-formed, in the exchange
  format's namespace, carrying the release version, with unique identifiers,
  one element for each record, and every relationship ending at an element.
  The schema is not shipped with the tool. If you import that file, validate
  it against the published schema yourself. See
  [the archimate output](../reference/outputs/archimate.md#check) and
  [decision 011](../adr/ADR-011-check-and-verify-scope.md).
- **That a target holds this release.** That is a loader's `drift`.

Each output's reference page states its check under "Check".

## 6. Read the manifest

```bash
jq -r '.formatVersion, .release.version, .release.previousVersion, .release.sourceCommit, .release.date' received/manifest.json
```

```text
0.2.0
0.2.0
0.1.0
da65bede6ae6878f624319877ff4a071b4cb4ece
2026-12-12T15:31:04Z
```

| Field | What to do with it |
|---|---|
| `formatVersion` | Accept the release if you know the major number. Ignore fields and directories you do not know. |
| `release.version` | The version to record wherever you keep what you loaded. |
| `release.previousVersion` | The release this one follows. If it is not the one you hold, read the change list of each release between. |
| `release.sourceCommit` | The commit of the MIF bundle the release was built from. |
| `release.date` | The committer date of that commit, not the time of the build. |
| `outputs` | The outputs the release holds, each with its version. |
| `files` | Every file except the manifest, with its `size`, `sha256`, and `mediaType`. |

If you read a single file without the tool, check it against its entry:

```bash
jq -r '.files[] | "\(.sha256)  \(.path)"' manifest.json | shasum -a 256 -c -
```

Run that inside the release directory. It prints one line for each file,
such as `tables/relationships.json: OK`.

## 7. Pin the release

Pin two values: the version and the checksum of the manifest. The manifest
lists the checksum of every other file, so its own checksum fixes the whole
release.

```bash
mif-release verify received --format json | jq -r '.version, .manifestSha256'
```

```text
0.2.0
21a945d7d3b299beebe40f57cd91afb936e0d910576a09b793ba02536e49be8c
```

The second value is the SHA-256 checksum of `manifest.json`;
`shasum -a 256 received/manifest.json` gives the same.

Store both where your system's configuration lives. Each later time you
fetch the release, compare before use:

```bash
mif-release verify received --format json | jq -e '.ok and .manifestSha256 == "21a945d7d3b299beebe40f57cd91afb936e0d910576a09b793ba02536e49be8c"'
```

`jq -e` exits with 0 only when the release verifies and is the one you
pinned. A version alone is not a pin: it is a label inside the file being
checked.

## 8. See whether the release concerns you

Read `CHANGES.md` first. It is the change list for people:

```text
# Changes in 0.2.0

Compared with 0.1.0. Level: minor.

| Change | Level | What happened | Consumers affected |
|---|---|---|---|
| renamed | minor | HM.1 Berth Care: name changed from 'Berth Upkeep' to 'Berth Care'. | harbour-handbook |
```

Then ask `changes.json` three questions.

1. Is anything breaking?

   ```bash
   jq -r '.level, .breaking' received/changes.json
   ```

   ```text
   minor
   false
   ```

   When `breaking` is true, at least one change is major. Below version 1.0
   a major change raises only the minor number, so read this field, not the
   version.

2. Which changes name your system? The MIF bundle's owner registers each
   consumer by a name; use yours.

   ```bash
   jq -r '.changes[] | select(.consumers | index("harbour-handbook")) | .summary' received/changes.json
   ```

   ```text
   HM.1 Berth Care: name changed from 'Berth Upkeep' to 'Berth Care'.
   ```

3. Which records changed? Each change carries the record's permanent `key`.
   Match on it, never on the notation or the name, which are the things that
   change.

   ```bash
   jq -r '.changes[] | [.kind, .level, .key, .attribute] | @tsv' received/changes.json
   ```

<!-- markdownlint-disable MD010 -->

   ```text
   renamed	minor	b92f5daf-8738-51a4-acb9-d19a1fe42569	name
   ```

<!-- markdownlint-enable MD010 -->

A change names a consumer only for what the registry says that consumer
depends on. If your system is not registered, or relies on something its
entry does not list, no change will name it: read the whole list, and ask
the MIF bundle's owner to correct the entry. The kinds of change are in the
[Release format](../reference/release-format.md#change-kinds-and-levels).

## Related

- [Release format](../reference/release-format.md)
- [Command line](../reference/command-line.md)
- [Consumer registry](../reference/consumer-registry.md)
- [The archimate output](../reference/outputs/archimate.md)
- [Decision 011: what check and verify each establish](../adr/ADR-011-check-and-verify-scope.md)
- [Loader contract](../reference/loader-contract.md)
- [Adopt mif-release in a MIF bundle](adopt-in-a-bundle.md)
