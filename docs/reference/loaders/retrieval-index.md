---
diataxis_type: reference
title: The retrieval-index loader
description: The loader that brings the index of mif-retrieval up to date with a release.
---

# The `retrieval-index` loader

Loader version: 0.4.0

Brings the index that `mif-retrieval` searches up to date with a release. The
index is one SQLite file. Each record of the release becomes one document of
the index, with its passages, their vectors, its relationships, and the names
it can be found by.

It reads the [`graph` output](../outputs/graph.md), version 0.2.0 or later, and
the release index. It turns each record back into the Markdown it was projected
from and hands that to the indexer of `mif-retrieval`, so an index loaded from a
release holds what one built from the MIF bundle itself would hold.

The `mif-retrieval` crates are not on crates.io. A build takes them from the
[mif-retrieval](https://github.com/modeled-information-format/mif-retrieval)
repository, at the commit that the workspace's `Cargo.toml` names.

## Target and items

The target is the index file. There is one item for each record, whose `id` is
the record's permanent key, and one for the index as a whole.

| Item | Content |
|---|---|
| A permanent key | Everything the index holds of that record |
| `index` | What the index says of itself: the release version, the embedding model, the ontology versions, and the settings it was made with |

`plan` works out what `apply` would write, and compares it with what the index
holds. It loads the embedding model to divide the text into passages, and
embeds nothing.

| Action | When |
|---|---|
| `create` | The index does not hold the record. |
| `retire` | The release marks the record retired, and in the index it still holds on the date of the release. |
| `update` | Anything else of the record differs: its text, its scope, its path, or the title of a record it is related to, which is part of its passages. |
| `unchanged` | The index holds the same. |

`apply` writes the changes in one transaction, so the index holds all of a
release or none of it. Only a text that changed goes through the embedding
model. When nothing changes it writes nothing.

A release that holds a record the indexer refuses is not loaded at all. The
problem names the first such record.

### Retired records

A retired record stays in the index. It gets the date of the release as the end
of its validity, or keeps an earlier one. A search leaves it out unless it asks
about a day on which the record still held. It keeps the date of the first
release loaded into the index that retired it, so an index first loaded with a
later release has the date of that one.

When a record had ended by itself before it was retired, the index cannot tell
that it knows of the retirement. `plan` then names any later change of that
record `retire` too. What `apply` writes is the same.

### What the release does not hold

The loader never deletes. `drift` reports a document that the index holds and
the release does not as `unexpected`, and `apply` leaves it. It leaves the scope of such a document too: the
`scopes` of this loader are for the records of the release, and a document of
the index that none of its rules matches does not stop a load.

### Line numbers

The line numbers the index gives for a section count the lines of the Markdown
made from the release. They can differ from those of the file in the MIF bundle,
whose frontmatter may be laid out in another way.

### Planning

`plan` and `drift` leave the index as it is, but they find out what a load would
do by doing it and taking it back. They need to be allowed to write the file, and
while they run nothing else can write to it.

## Configuration

```yaml
index: /srv/model/retrieval/index.db
scopes: /srv/model/retrieval/scopes.toml
```

| Field | Required | Meaning |
|---|---|---|
| `index` | Yes | The index file. It is made if it does not exist, with the folders above it, for the user alone. |
| `scopes` | No | The `scopes.toml` whose rules say who may read each record, by its namespace and source path. Without it, every record gets the scope `local/_local`. |
| `models` | No | The `models.toml` that selects the embedding model. Without it, the one built into `mif-retrieval` is used. A `calibration.json` beside the file is used with it. |
| `definitions` | No | A folder whose `.mif/config.yaml` and `.mif/ontologies` say which relationship types have an inverse or a weight. No record is read from it. Without it, only the core types have an inverse. |
| `piiCheck` | No | What to do about personal data: `off` does not look for it, `report` counts it for each record in the index, and `block` refuses a release that holds any. The default is `off`. |

A relative path is taken from the directory the command is run in. A file that
is named and does not exist is a failure with exit code 4.

## Environment

| Variable | Required | Secret | Meaning |
|---|---|---|---|
| `XDG_CACHE_HOME` | No | No | The folder under which the files of the embedding model are kept, in `mif/models`, on every platform, macOS and Windows included. Unset, it is `~/.cache`. They are downloaded on first use. |
| `XDG_CONFIG_HOME` | No | No | The folder of the file `mif/config.toml`. Unset, it is `~/.config`. `cache_dir` in that file names the folder that holds `models`, in place of `$XDG_CACHE_HOME/mif`. A file that is there and cannot be read is a failure. |
| `RAYON_NUM_THREADS` | No | No | How many threads the embedding model may use. |

The loader reads no credential.

## Failures

| Failure | Exit code |
|---|---|
| The configuration, or a file it names, cannot be used | 4 |
| The release does not give the source path of each record, or holds a record the indexer refuses | 4 |
| The index is not one, was made by a newer or an older version of `mif-retrieval`, cannot be made, or cannot be written | 5 |
| The source path of a record is the path of another document in the index | 5 |
| The embedding model cannot be loaded | 5 |
