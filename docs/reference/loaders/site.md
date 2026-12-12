---
diataxis_type: reference
title: The site loader
description: The loader that generates a static site and Confluence page bodies with a page manifest from a release.
---

# The `site` loader

Loader version: 0.1.0

Generates, from a release, a small site to browse and the same pages as
Confluence storage-format bodies with a page manifest, and writes both into a
directory. It meets the [loader contract](../loader-contract.md).

It does not post to Confluence. Posting belongs to whoever holds the
credentials; the page manifest is the hand-off to that publisher. See
[Publishing to Confluence](#publishing-to-confluence).

It reads no output. It reads `index.json` and `changes.json` at the root of
the release, which every release holds.

## Pages

Each page is generated twice, once in each form, with the same content.

| Page | Page id | File in the static site | Content |
|---|---|---|---|
| Catalog | `catalog` | `site/index.html` | Every record, grouped by entity type: notation, name, release status, and a link to the record's page. Links to the pages below. |
| Record | `record-<permanent key>` | `site/records/<permanent key>.html` | Name, notation, type, status, and earlier notations; every contract attribute that has a value; for a type with a hierarchy, the parent and the children; successors; the records it binds and the records that bind it; other relationships. Each record named is a link. |
| Map | `map-<entity type>` | `site/map-<entity type>.html` | For each entity type with a hierarchy: the whole tree as a nested list, roots first, children ordered by notation. |
| Cross table | `relationships-<relationship type>` | `site/relationships-<relationship type>.html` | For each relationship type: a row for each record a relationship starts at, a column for each record one ends at, and a mark where the relationship holds. |
| Change list | `changes` | `site/changes.html` | From `changes.json`: the version, the previous version, the level, and each change with its kind, level, summary, and consumers. |

The Confluence body of a page is `confluence/<page id>.xml`.

A page id is the same in every release. It is made from the kind of page and,
for a record, the permanent key; never from a name or a notation. A record
that is renamed, renumbered, or moved keeps its page id and its files. A
retired record keeps its page and stays in the catalog, with the status
`retired`.

Notations are ordered with the numbers in them compared as numbers, so `A.2`
comes before `A.10`.

### The static site

`site/` holds HTML5 pages and one style sheet, `site/site.css`. The pages
link to each other with relative links, use no script and no resource from
anywhere else, and are UTF-8. Every page is also well-formed XML. The
directory can be opened from disk or served by any static host as it is.

### The Confluence bodies

Each `confluence/<page id>.xml` holds one page body in Confluence storage
format: a fragment with `<h2>`, `<p>`, `<table>`, and `<ul>` elements, and
no root element. A link to another generated page names it by its title:

```xml
<ac:link><ri:page ri:content-title="TITLE"/><ac:plain-text-link-body><![CDATA[text]]></ac:plain-text-link-body></ac:link>
```

A body does not hold the page's title; the title is in the page manifest.

## Target and items

The target is a directory. Each item is one file, identified by its path
within the directory, such as `site/index.html` or `confluence/pages.json`.
The item of a record's page also carries the record's `key`, `type`, and
`notation`, and its path holds the permanent key.

| Action | When |
|---|---|
| `create` | The directory does not hold the file. |
| `update` | The directory holds the file and its bytes differ. |
| `retire` | The file is a record's page, the release marks the record retired, and the page in the directory does not yet say so. |
| `unchanged` | The bytes are the same. |

Every page carries the release version, so every page is an `update` when the
directory holds another release.

`apply` writes the files and creates the directories it needs. It never
deletes a file. If a file cannot be written, it stops: the files after it are
reported as skipped, and the file that records the release is not written.

The same release and configuration always give the same bytes.

## Configuration

```yaml
directory: /srv/model/pages
title: Model catalog
forms: [site, confluence]
```

| Field | Required | Meaning |
|---|---|---|
| `directory` | Yes | The directory to write into. It is created if it does not exist. The static site goes under `site/` and the Confluence bodies under `confluence/`. A relative path is taken from the directory the command is run in. |
| `title` | No | The title of the catalog page. It also starts the title of every map, cross table, and change list page. Default: `Model catalog`. |
| `forms` | No | The forms to write: `site`, `confluence`, or both. Default: both. The loader reads, writes, and reports on only the directories of the forms listed. |

## Environment

The loader reads no environment variable and needs no credential.

## Release version

| Where | How |
|---|---|
| `confluence/pages.json` | The `release` member. |
| Every page of the static site | `<meta name="mif-release" content="VERSION" />` in the head, and the line `Release VERSION` in the footer. |
| Every Confluence body | A last paragraph, `<p>Release VERSION</p>`. |

The loader reads the version back from the `release` member of
`confluence/pages.json`, or where the directory has no page manifest, from
the meta tag of `site/index.html`. `apply` writes `site/index.html` after
every other file but the page manifest, and the page manifest last, so a
directory that names a release holds all of that release.

## Retire

A record the release marks retired keeps its page in both forms. The page is
rewritten with the status `retired`, and the record stays in the catalog and
in the maps, marked retired. The plan lists the page as `retire` when the
page in the directory does not say retired yet, and as `update` after that.

A static page says retired with `<meta name="mif-status" content="retired" />`;
a Confluence body with the row `<th>Status</th><td>retired</td>`.

## Drift

| Difference | Meaning |
|---|---|
| `missing` | A file of the release is not in the directory. |
| `changed` | A file in the directory differs from what the release generates. |
| `unexpected` | `site/` or `confluence/` holds a file the release does not generate: for instance the page of a relationship type that no longer exists. It is reported and left alone. |
| `version-mismatch` | The directory names another release. |

## Page manifest

`confluence/pages.json` lists every Confluence body. Its schema is
`crates/mif-release-loader-site/schemas/page-manifest.schema.json`.

| Field | Required | Meaning |
|---|---|---|
| `release` | Yes | The version of the release the pages were generated from. |
| `manifestSha256` | Yes | The SHA-256 checksum of the release's `manifest.json`, which identifies the release. |
| `pages` | Yes | Every page, sorted by `id`. |

Each entry of `pages`:

| Field | Required | Meaning |
|---|---|---|
| `id` | Yes | The page id, as the table of pages gives it. It is the same in every release. A publisher matches on it. |
| `title` | Yes | The page's title, for people. A record's is its notation and its name. No two pages of a manifest have the same title. It may change between releases. |
| `parent` | Yes | The `id` of the page's parent page, or null. The catalog is the one page with no parent; every other page's parent is `catalog`. |
| `file` | Yes | The file that holds the page's body, relative to the directory of the manifest: `<page id>.xml`. |
| `sha256` | Yes | The SHA-256 checksum of the body file, in lower case hexadecimal. |
| `key` | No | The permanent key of the record. Present on a record page only. |

Where two pages would have the same title, each takes its page id after the
title, in brackets.

```json
{
  "release": "0.1.0",
  "manifestSha256": "…",
  "pages": [
    {
      "id": "catalog",
      "title": "Model catalog",
      "parent": null,
      "file": "catalog.xml",
      "sha256": "…"
    },
    {
      "id": "record-12132760-98b9-5625-a402-9727301f6e95",
      "title": "PS.1 Ticket Sales",
      "parent": "catalog",
      "file": "record-12132760-98b9-5625-a402-9727301f6e95.xml",
      "sha256": "…",
      "key": "12132760-98b9-5625-a402-9727301f6e95"
    }
  ]
}
```

## Publishing to Confluence

This loader does not post to Confluence, reads no credential, and makes no
network request. A publisher is a separate program, run by whoever holds the
Confluence credentials. It takes `confluence/` as its input and does the
following.

1. Read `confluence/pages.json`. Check each body file against its `sha256`.
2. Keep its own map from each `id` to the Confluence page id that Confluence
   gave the page when it was created. The map is the publisher's to store. It
   is the only way a page is found again: never look a page up by its
   `title`, which changes when a record is renamed or renumbered.
3. Create or update each page by `id`, the page with a null `parent` first.
   For an `id` the map does not hold, create the page and record the
   Confluence page id. For an `id` the map holds, update that page. Set the
   title to `title` and the body to the content of `file`, in the storage
   representation.
4. Set the parent of each page to the Confluence page of its `parent`. The
   root page goes wherever the publisher is configured to put it.
5. Never delete a page that is absent from the manifest. Report it and leave
   it alone. A retired record is not absent: its page stays in the manifest
   and says retired.
6. Record the `release` it published, so that a second run of the same
   manifest changes nothing. A page whose `sha256` is the one last published
   needs no update.

Links between the bodies name pages by title. Confluence resolves a title
within one space, so the pages go into one space, and every title in the
manifest must be free there. When a record is renamed, updating every page
of the manifest in the same run keeps the links whole, because every body
that links to the record is regenerated with the new title.
