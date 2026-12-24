---
title: "A Release Carries an Index, and Adding an Output Changes No Interface Version"
description: "Release format 0.2.0 adds index.json as a root file every loader may read; the set of outputs is data in the manifest, so adding an output raises no interface version and touches four places plus its generated expected result and an optional test file."
type: adr
category: architecture
tags:
  - adr
  - release-format
  - outputs
status: accepted
created: 2026-12-12
updated: 2026-12-24
author: zircote
project: mif-release
audience:
  - developers
  - architects
related:
  - ADR-001-seven-versioned-interfaces.md
---

# ADR-009: A Release Carries an Index, and Adding an Output Changes No Interface Version

## Status

Accepted

## Context

### Background and Problem Statement

The first draft of the release format (0.1.0) held a manifest, a change list, and one directory per output. Two things were found while building it.

First, a loader that needs the records of a release (a site, a knowledge base) had to read some output to get them, which tied every such loader to one output's shape. Change classification had the same need: it compares the records of two releases.

Second, the first draft listed the outputs in the release format itself, so adding an output would have raised the release format version, and with it every consumer's pin. The owner requires that adding an output be easy.

### Current Limitations

1. **No neutral record list**: loaders and the classifier depended on an output's files.
2. **Outputs named in the format**: an added output was a format change.

## Decision Drivers

### Primary Decision Drivers

1. **Adding an output must be easy** (owner decision).
2. **A loader reads a verified release and nothing else**, without depending on an output it does not carry.

### Secondary Decision Drivers

1. **The guide check** showed a new output also needs its generated expected result committed, and often a test file of its own.

## Considered Options

### Option 1: Add index.json at the root; outputs are entries of the manifest (chosen)

**Description**: The release format becomes 0.2.0. `index.json` holds the types with their contract, every record by permanent key, and the relationships. The manifest lists whichever outputs the profile selects; the format does not name them.

**Technical Characteristics**:

- `index.json` is covered by the manifest's checksums and by `verify`.
- An output is identified by its name and its own version in the manifest.
- Adding an output: the module, one registry line, the reference page, the profile entry; plus the regenerated expected result and, where wanted, `tests/<name>.rs`. `scripts/check-output-addition.sh` enforces this.

**Advantages**:

- Loaders and the classifier read one stable file.
- A new output raises no interface version.

**Disadvantages**:

- One more file in every release.
- The four-places rule is stated as four places plus generated or optional files.

**Risk Assessment**:

- **Technical Risk**: Low. Tested by the conformance and golden tests.
- **Schedule Risk**: Low.
- **Ecosystem Risk**: Low. The format is below 1.0 and has no outside consumer yet.

### Option 2: Keep 0.1.0; loaders read the `tables` or `graph` output

**Description**: No index. Each loader picks an output to read records from.

**Technical Characteristics**:

- No format change.

**Advantages**:

- Smaller release.

**Disadvantages**:

- A change to that output's shape breaks loaders that do not carry it.
- A profile that drops that output breaks those loaders.

**Disqualifying Factor**: It couples unrelated loaders to one output.

**Risk Assessment**:

- **Technical Risk**: Medium.
- **Schedule Risk**: Low.
- **Ecosystem Risk**: Medium.

## Decision

The release format is 0.2.0 and includes `index.json`. The outputs of a release are data in its manifest. Adding an output changes no interface version and touches the four places, the generated expected result, and optionally a test file for the output. The owner accepted both points on 2026-12-12.

## Consequences

### Positive

1. **Loaders are independent of outputs they do not carry.**
2. **A seventh output was added by a fresh session from the guide alone**, with no interface version raised.

### Negative

1. **The release format changed once before any release of the tool**; the fixture's expected result was regenerated.

### Neutral

1. An output's own version still rises when its files change shape.

## Decision Outcome

Met when `check-output-addition.sh` passes for an added output and the loader kit shows a loader's plan is the same on a release cut down to the outputs it lists.

## Related Decisions

- [ADR-001](ADR-001-seven-versioned-interfaces.md) - the seven interfaces these decisions change or apply.

## Links

- [Release format](../reference/release-format.md) - the interface page.
- [Output contract](../reference/output-contract.md) - the interface page.
- [Loader contract](../reference/loader-contract.md) - the interface page.

## More Information

- **Date:** 2026-12-12
- **Source:** The build of the first fixture release and the loader stage in this repository.
- **Related ADRs:** 001

## Audit

### 2026-12-12

**Status:** Pending

**Findings:**

| Finding | Files | Lines | Assessment |
|---------|-------|-------|------------|
| Format raised to 0.2.0 | docs/reference/release-format.md | - | done |
| Addition check allows expected result and test file | scripts/check-output-addition.sh | - | done |

**Summary:** Recorded during the first build. Checked again at the acceptance review.

**Action Required:** None beyond the items in the table.

### 2026-12-24

**Status:** Pending

**Findings:**

| Finding | Files | Lines | Assessment |
|---------|-------|-------|------------|
| The record moved from `docs/decisions/0009-*.md` to this file, references to other records took their three-digit numbers, and blank lines were added around lists. The owner approved the terminology and spacing changes on 2026-12-24 | `docs/adr/ADR-009-release-index-and-output-independence.md` | - | wording and layout only |

**Summary:** The decision is unchanged. Only the record's wording, name, and layout changed, to follow the organization's style guide. The status is carried over from the entry of 2026-12-12.

**Action Required:** None.
