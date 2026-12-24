---
title: "What check and verify Each Establish"
description: "check rejects a profile mapping that names an attribute outside the contract, as build does; verify checks the ArchiMate file structurally and leaves validation against the published schema to the test suite and to anyone with the schema."
type: adr
category: architecture
tags:
  - adr
  - command-line
  - verification
  - archimate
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
  - ADR-005-archimate-exchange-schema-3-1.md
---

# ADR-011: What check and verify Each Establish

## Status

Accepted

## Context

### Background and Problem Statement

Two gaps between what the plan says a command establishes and what could be built.

`check` is meant to say whether a build would succeed. A profile whose output mapping names an attribute that is not in the type's contract passed `check` and then failed in `build`.

`verify` runs each output's declared check on a release directory. The ArchiMate output's full check is validation against the Open Group's 3.1 schema, which needs the schema file and an XML Schema validator. The schema is The Open Group's. This build did not establish that it may be redistributed, so it is fetched by a script into `target/` and is not kept in the repository or the binary. `verify` cannot assume it is present.

### Current Limitations

1. **check passed where build failed.**
2. **No schema validator inside the binary**: `verify` cannot run the full ArchiMate check on its own.

## Decision Drivers

### Primary Decision Drivers

1. **check predicts build.**
2. **verify works offline with the binary alone.**

### Secondary Decision Drivers

1. **Do not redistribute a schema whose terms were not confirmed.**

## Considered Options

### Option 1: check gains the contract test; verify checks ArchiMate structurally (chosen)

**Description**: `check` reports a finding for each mapped attribute outside the contract. `verify` checks that the ArchiMate file is well-formed, is in the exchange format's namespace, carries the release version, has unique identifiers, holds one element for each record of the index, and that every relationship starts and ends at an element. The test suite validates the same file against the fetched schema with `xmllint`.

**Technical Characteristics**:

- `scripts/fetch-archimate-xsd.sh` fetches the schema to `target/`.
- The schema test fails when the tool or schema is missing, unless `MIF_RELEASE_ALLOW_MISSING_TOOLS=1`.

**Advantages**:

- `verify` needs nothing but the binary.
- The full check still runs in the gates.

**Disadvantages**:

- `verify` alone does not prove schema validity.
- This amends ADR-005, which planned to vendor the schema.

**Risk Assessment**:

- **Technical Risk**: Low.
- **Schedule Risk**: Low.
- **Ecosystem Risk**: Low.

### Option 2: Vendor the schema and embed a validator

**Description**: Ship the schema and an XML Schema validator in the binary.

**Technical Characteristics**:

- A large dependency, or a call to an outside tool from the binary.

**Advantages**:

- `verify` proves schema validity.

**Disadvantages**:

- Redistribution terms not confirmed.
- No XML Schema validator is among this workspace's dependencies; none was evaluated.

**Disqualifying Factor**: The redistribution terms are not established and no validator was evaluated.

**Risk Assessment**:

- **Technical Risk**: High.
- **Schedule Risk**: Medium.
- **Ecosystem Risk**: Medium.

## Decision

`check` rejects mapped attributes outside the contract. `verify` checks the ArchiMate file structurally; schema validation is a test in the gates. The reference pages say so.

## Consequences

### Positive

1. **check and build agree** on a profile's mappings.
2. **verify has no outside dependency.**

### Negative

1. **A release verified only by the binary** has not been schema-validated; the output's page states this.

### Neutral

1. If the schema's terms are confirmed, vendoring it can be revisited.

## Decision Outcome

Met when a test shows `check` reports the finding, and the schema validation test passes in the gates.

## Related Decisions

- [ADR-001](ADR-001-seven-versioned-interfaces.md) - the seven interfaces these decisions change or apply.
- [ADR-005](ADR-005-archimate-exchange-schema-3-1.md) - amended here: the schema is fetched, not vendored.

## Links

- [Release format](../reference/release-format.md) - the interface page.
- [Output contract](../reference/output-contract.md) - the interface page.
- [Loader contract](../reference/loader-contract.md) - the interface page.

## More Information

- **Date:** 2026-12-12
- **Source:** The build of the first fixture release and the loader stage in this repository.
- **Related ADRs:** 001, 005

## Audit

### 2026-12-12

**Status:** Pending

**Findings:**

| Finding | Files | Lines | Assessment |
|---------|-------|-------|------------|
| Structural check in verify | crates/mif-release-emit/src/outputs/archimate.rs | - | done |
| Schema test in the gates | crates/mif-release-emit/tests/release.rs | - | done |
| Contract test in check | crates/mif-release-core/src/lib.rs | - | done: `check` tries every selected output; `check_fails_where_build_would_for_a_mapped_attribute_outside_the_contract` |
| ArchiMate types in a mapping | crates/mif-release-emit/src/outputs/archimate.rs | - | done: a mapping that names a type the 3.1 schema lacks is refused by `check` and `build` |

**Summary:** Recorded during the first build. Checked again at the acceptance review.

**Action Required:** None beyond the items in the table.

### 2026-12-24

**Status:** Pending

**Findings:**

| Finding | Files | Lines | Assessment |
|---------|-------|-------|------------|
| The record moved from `docs/decisions/0011-*.md` to this file, references to other records took their three-digit numbers, and blank lines were added around lists. The owner approved the terminology and spacing changes on 2026-12-24 | `docs/adr/ADR-011-check-and-verify-scope.md` | - | wording and layout only |

**Summary:** The decision is unchanged. Only the record's wording, name, and layout changed, to follow the organization's style guide. The status is carried over from the entry of 2026-12-12.

**Action Required:** None.
