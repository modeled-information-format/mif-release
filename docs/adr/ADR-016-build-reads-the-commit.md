---
title: "A Build Reads the Commit"
description: "build exports the commit it names from git and makes the release from that export. It refuses a source that is not the same as it stands."
type: adr
category: architecture
tags:
  - adr
  - build
  - git
status: accepted
created: 2026-12-26
updated: 2026-12-26
author: zircote
project: mif-release
audience:
  - developers
  - architects
related:
  - ADR-011-check-and-verify-scope.md
---

# ADR-016: A Build Reads the Commit

## Status

Accepted

## Context

### Background and Problem Statement

A release names the commit it was built from. `build` read the files in the source folder, then asked git whether they were the commit's. A review found case after case in which the answer was wrong: files git ignores, links git ignores, files git was told not to look at, files outside the source folder, and submodules at another commit. Each was closed with a check of its own, and the next round found another.

## Decision Drivers

### Primary Decision Drivers

1. **A release is what its commit holds.** Anyone with the commit can build the same release again.
2. **The rule must not rest on a list of cases.** A way for the folder to differ that nobody thought of must not reach a release.

### Secondary Decision Drivers

1. **What the user saw is what is built.** `check` and `diff` read the source as it stands, so a difference must stop the build and not pass in silence.

## Considered Options

### Option 1: Read the folder and prove that it equals the commit

**Description**: No change of design. Each way in which the folder can differ from the commit has a check of its own.

**Advantages**:

- The source is read once.

**Disadvantages**:

- The proof is a list of cases, and three rounds of review each found one that was missing.

**Risk Assessment**:

- **Technical Risk**: High. A case that is missing gives a release that does not match its commit.
- **Schedule Risk**: Medium. Each new case is another fix.
- **Ecosystem Risk**: Medium. A consumer cannot build the release again from its commit.

### Option 2: Read the commit and compare it with the folder (chosen)

**Description**: `build` exports the commit, as the comparison with a release tag already does, and makes the release from the export. It reads the folder too, and refuses when the two sources, as read, are not equal.

**Advantages**:

- The release matches its commit by the way it is made.
- One comparison takes the place of every check, and one export serves the commit and the tag.

**Disadvantages**:

- The source is read twice.

**Risk Assessment**:

- **Technical Risk**: Low. The export is the one the tag comparison uses.
- **Schedule Risk**: Low.
- **Ecosystem Risk**: Low. No interface changes. The refusal and its exit code stay the same.

## Decision

`build` makes the release from an export of the commit checked out, submodules included. It refuses, as `source-not-committed`, a source folder with changed or untracked files, and a source whose profile, registry, ontology, records, or relationships are not the same in the folder and in the commit. A caller of the library that states the commit itself answers for the files it gives.

## Consequences

### Positive

- No state of the folder can put into a release what its commit does not hold.
- The code that proved the folder clean is gone.

### Negative

- A build writes the tree of the commit to a temporary folder and reads the source twice.

### Neutral

- A difference that no part of the release rests on, such as a comment in the profile, does not stop a build.

## Decision Outcome

Met when the tests of `crates/mif-release-emit/tests/source.rs` refuse an ignored record, an ignored link, a changed file git was told not to look at, a changed submodule, and a registry outside the repository.

## Related Decisions

- [ADR-011](ADR-011-check-and-verify-scope.md) - what `check` and `verify` answer for.

## Links

- [Command line](../reference/command-line.md#build)
- [How the previous release is found](../reference/version-rules.md#how-the-previous-release-is-found)

## More Information

- **Date:** 2026-12-26
- **Source:** The owner's decision on 2026-12-26, during a review of `mif-release-core`.
- **Related ADRs:** 011

## Audit

### 2026-12-26

**Status:** Compliant

**Findings:**

| Finding | Files | Lines | Assessment |
|---------|-------|-------|------------|
| The release is made from the export of the commit | `crates/mif-release-core/src/release.rs`, `crates/mif-release-core/src/git.rs` | - | compliant |

**Summary:** The build reads the commit, compares it with the source as it stands, and refuses a difference.

**Action Required:** None.
