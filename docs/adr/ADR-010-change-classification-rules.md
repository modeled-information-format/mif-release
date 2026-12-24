---
title: "Change Classification Rules for Renames, Corrections, and Consumers"
description: "How diff decides what changed between two releases where the plan left it open: a renamed contract attribute is detected by matching values, a correction is reported only when nothing else accounts for a record, and a consumer is named only for what its registry entry depends on."
type: adr
category: architecture
tags:
  - adr
  - changes
  - classification
  - consumers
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

# ADR-010: Change Classification Rules for Renames, Corrections, and Consumers

## Status

Accepted

## Context

### Background and Problem Statement

The plan lists the kinds of change and the level of each. Building the classifier against the fixture history showed three places where the plan's text did not decide the result.

A contract attribute renamed in the profile looks, record by record, like one attribute removed and another added. A record whose non-contract text changed while it was also moved was reported twice, as a move and as a correction. A consumer was named as affected by changes to record types it does not read.

One step of the fixture history was also amended. In step 04 a record moves to another parent and its notation changes. A retired constraint names that record's notation in its scope text, so the step edits that text to the new notation. The binding is held by permanent key and does not change, so the edit is a correction, and the step now expects a move and a correction. A further step was added that makes an edit `check` must refuse.

### Current Limitations

1. **Renames looked like removals**, which is a major change where the truth is a rename.
2. **Corrections were noise** beside a real change to the same record.
3. **Consumers were over-named**, which would send notices to teams with nothing to do.

## Decision Drivers

### Primary Decision Drivers

1. **The level must be right**: it sets the release number.
2. **Notices must be precise**: a consumer is named only when it has something to act on.

### Secondary Decision Drivers

1. **The fixture history is the acceptance test** for classification, so its expectations must be producible.

## Considered Options

### Option 1: Decide each by a stated rule, tested by the fixture history (chosen)

**Description**: Three rules, each documented on the release format and consumer registry pages.

**Technical Characteristics**:

- An attribute removed and an attribute added in the same type are one rename when every record's value under the old name equals its value under the new, and at least one of those values is not null.
- Corrections are found in a final pass over records no other change accounts for.
- A consumer concerns a record type only when its `dependsOn` names the type or a relationship that touches it.

**Advantages**:

- Levels and notices match what a person would say happened.

**Disadvantages**:

- Rename detection is a heuristic: two attributes swapped with equal values would be read as a rename.

**Risk Assessment**:

- **Technical Risk**: Medium. Guarded by the fixture history test at every step.
- **Schedule Risk**: Low.
- **Ecosystem Risk**: Low.

### Option 2: Classify literally

**Description**: Report removal and addition, every correction, and every consumer.

**Technical Characteristics**:

- No heuristics.

**Advantages**:

- Simple.

**Disadvantages**:

- A rename becomes a breaking release.
- Consumers are told of changes that do not concern them.

**Disqualifying Factor**: It defeats the purpose of naming consumers.

**Risk Assessment**:

- **Technical Risk**: Low.
- **Schedule Risk**: Low.
- **Ecosystem Risk**: High. Notices lose their meaning.

## Decision

The three rules above are the classifier's behaviour. The fixture history's step 04 expects a move and a correction, and a step whose edit `check` refuses was added. The refusals (key changed, key reused, record removed) are unchanged from the plan.

## Consequences

### Positive

1. **The fixture history passes at every step** with the expected level and consumers.

### Negative

1. **One heuristic** in rename detection, stated on the reference page.

### Neutral

1. Below 1.0 a major change raises the minor number, as the plan says.

## Decision Outcome

Met when `the_fixture_history_yields_the_expected_level_and_consumers_at_every_step` passes.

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
| Rules implemented | crates/mif-release-core/src/changes.rs | - | done |
| History amended | fixtures/history/steps.yaml | - | done; shown to the owner in summary 2026-12-12 |

**Summary:** Recorded during the first build. Checked again at the acceptance review.

**Action Required:** None beyond the items in the table.

### 2026-12-24

**Status:** Pending

**Findings:**

| Finding | Files | Lines | Assessment |
|---------|-------|-------|------------|
| The record moved from `docs/decisions/0010-*.md` to this file, references to other records took their three-digit numbers, and blank lines were added around lists. The owner approved the terminology and spacing changes on 2026-12-24 | `docs/adr/ADR-010-change-classification-rules.md` | - | wording and layout only |

**Summary:** The decision is unchanged. Only the record's wording, name, and layout changed, to follow the organization's style guide. The status is carried over from the entry of 2026-12-12.

**Action Required:** None.
