---
title: "MIT License"
description: "mif-release is licensed MIT, matching mif-rs; the Apache-2.0 license file shipped by the release template is replaced."
type: adr
category: governance
tags:
  - adr
  - license
status: accepted
created: 2026-12-12
updated: 2026-12-24
author: zircote
project: mif-release
audience:
  - developers
  - maintainers
related:
  - ADR-006-template-and-automation-identities.md
---

# ADR-004: MIT License

## Status

Accepted

## Context

### Background and Problem Statement

The build plan asks which license the organization uses for tools. It notes
that `mif-rs` is MIT and the release template ships Apache-2.0.

Read on 2026-12-12:

- `repos/.github` has no `LICENSE` file. Its README, contributing guide,
  profile, and documents state no default license.
- MIT: `mif-rs`, `MIF`, `ontologies`, `gdlc`, `structured-madr`, `mnemonic`,
  `mif-docs-plugin`, `design-system`.
- Apache-2.0: `mif-repo-template` and `claude-code-plugins`.

The question could not be settled by reading, so it was put to the owner.
The owner chose MIT on 2026-12-12.

### Current Limitations

1. **No stated default**: each new repository has to ask.
2. **The template's license differs from most tools**: a repository made
   from the template starts with Apache-2.0.

## Decision Drivers

### Primary Decision Drivers

1. **The owner's choice**: MIT.
2. **Same license as the crates it builds on**: `mif-rs` is MIT.

### Secondary Decision Drivers

1. **Dependency policy**: MIT is on the allowed list in the adopted
   `deny.toml`.

## Considered Options

### Option 1: MIT (chosen)

**Description**: License the repository and every crate MIT.

**Technical Characteristics**:

- `LICENSE` holds the MIT text.
- `license = "MIT"` in the workspace manifest.

**Advantages**:

- Matches `mif-rs` and most tools in the organization.

**Disadvantages**:

- No explicit patent grant.

**Risk Assessment**:

- **Technical Risk**: Low.
- **Schedule Risk**: Low.
- **Ecosystem Risk**: Low.

### Option 2: Apache-2.0

**Description**: Keep the license file the template ships.

**Technical Characteristics**:

- No change to the instantiated `LICENSE`.

**Advantages**:

- Explicit patent grant.

**Disadvantages**:

- Differs from the crates the tool is built on.

**Risk Assessment**:

- **Technical Risk**: Low.
- **Schedule Risk**: Low.
- **Ecosystem Risk**: Low.

### Option 3: MIT OR Apache-2.0

**Description**: The dual license common in Rust projects.

**Technical Characteristics**:

- Two license files.

**Advantages**:

- Familiar to Rust users.

**Disadvantages**:

- No repository in the organization uses it.

**Risk Assessment**:

- **Technical Risk**: Low.
- **Schedule Risk**: Low.
- **Ecosystem Risk**: Low.

## Decision

`mif-release` is licensed MIT. The template's Apache-2.0 `LICENSE` file is
replaced with the MIT text, and the README's license line is changed to
match.

## Consequences

### Positive

1. **Consistency**: the tool and its `mif-rs` dependencies carry one license.

### Negative

1. **Template drift**: a later `copier update` may offer the Apache-2.0
   file again. The update is reviewed and that file is kept as MIT.

### Neutral

1. The organization still has no stated default license. That is a matter
   for its defaults repository, not this one.

## Decision Outcome

The decision is met when `LICENSE`, the workspace manifest, and the README
all say MIT.

Mitigations:

- The template difference is noted in ADR-006 so a template update does
  not undo it.

## Related Decisions

- [ADR-006: Template and Automation Identities](ADR-006-template-and-automation-identities.md) - the template this repository was made from.

## Links

- [MIT License](https://opensource.org/license/mit) - the license text.

## More Information

- **Date:** 2026-12-12
- **Source:** `repos/.github` and the `LICENSE` files of the organization's repositories, read 2026-12-12; the owner's answer of 2026-12-12.
- **Related ADRs:** 006

## Audit

### 2026-12-12

**Status:** Pending

**Findings:**

| Finding | Files | Lines | Assessment |
|---------|-------|-------|------------|
| No default license stated by the organization | `repos/.github` | - | confirmed; owner asked |
| Template shipped Apache-2.0 | `LICENSE` | - | replaced with MIT; the workspace manifest states `license = "MIT"` |

**Summary:** The owner chose MIT. The license file is replaced in the
foundation stage.

**Action Required:** None. `LICENSE`, the manifest, and the README agree, checked 2026-12-12.

### 2026-12-24

**Status:** Pending

**Findings:**

| Finding | Files | Lines | Assessment |
|---------|-------|-------|------------|
| The record moved from `docs/decisions/0004-*.md` to this file, references to other records took their three-digit numbers, and blank lines were added around lists. The owner approved the terminology and spacing changes on 2026-12-24 | `docs/adr/ADR-004-mit-license.md` | - | wording and layout only |

**Summary:** The decision is unchanged. Only the record's wording, name, and layout changed, to follow the organization's style guide. The status is carried over from the entry of 2026-12-12.

**Action Required:** None.
