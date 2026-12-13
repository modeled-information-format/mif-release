---
diataxis_type: reference
title: The tables loader
description: The reference loader, which copies the tables of a release into a directory.
---

# The `tables` loader

Loader version: 0.2.0

Copies the tables of a release into a directory, for readers that take the
files as they are: a shared folder a spreadsheet reads, or the web root of a
static host. It is also the reference loader: the smallest loader that meets
the [loader contract](../loader-contract.md), and the one to copy when
writing another.

It reads the `tables` output.

## Target and items

The target is a directory. Each item is one file, identified by its name:
every file of the release's `tables` output, and the marker
`.mif-release.json`.

| Action | When |
|---|---|
| `create` | The directory does not hold the file. |
| `update` | The directory holds the file and its bytes differ. |
| `unchanged` | The bytes are the same. |


## Configuration

```yaml
directory: /srv/model/tables
```

| Field | Required | Meaning |
|---|---|---|
| `directory` | Yes | The directory to write the tables into. It is created if it does not exist. A relative path is taken from the directory the command is run in. |

## Environment

The loader reads no environment variable and needs no credential.

## Release version

The `release` member of `.mif-release.json` in the directory. The marker
also holds `manifestSha256` and the checksum of each file. It is written
after every other file, so a directory whose marker names a release holds
all of that release.

## Retire

This loader has no record items, so it never plans a `retire`. A retired
record stays a row in its table, with the status `retired`.

## Drift

| Difference | Meaning |
|---|---|
| `missing` | A file of the release is not in the directory. |
| `changed` | A file in the directory differs from the release. |
| `unexpected` | The directory holds a file the release does not. It is reported and left alone. |
| `version-mismatch` | The marker names another release. |
