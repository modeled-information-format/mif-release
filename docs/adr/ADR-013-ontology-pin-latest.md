---
title: "A Record's Ontology Pin May Say latest"
description: "The source contract accepts the word latest as a record's ontology version, resolves it to the exact version of the MIF bundle's definition at the released commit, and writes that exact version in the manifest and in the pin of each released record."
type: adr
category: architecture
tags:
  - adr
  - source-contract
  - ontology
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
  - ADR-002-consume-mif-rs-from-crates-io.md
  - ADR-011-check-and-verify-scope.md
---

# ADR-013: A Record's Ontology Pin May Say latest

## Status

Accepted

## Context

### Background and Problem Statement

Source contract 0.1.0 requires every record to pin its ontology at a version number the profile accepts. A MIF bundle keeps its ontology definition beside its records, so the number in each record repeats what the definition file already says. When the definition's version rises, every record must be edited to say the new number, and a record that was missed fails `check`.

MIF 1.5.0 (specification section 4.3) adds a second form for an ontology reference's version: the word `latest`, meaning the version of the definition loaded for that id. The owner chose this form for MIF bundles that do not want to repeat the number.

### Current Limitations

- A rise in the ontology's version is a change to every record, though no record's content changed.
- `mif-release` refuses a record that says `latest`: the MIF 1.4.2 schema it validates with does not allow the word, and the pin rule parses the version as a number.

## Decision Drivers

### Primary Decision Drivers

1. **A release states exactly what it was built from.** A release is immutable and is read long after the MIF bundle has moved on. It must not say `latest`.
2. **One place holds the ontology's version.** The MIF bundle's definition file is that place.

### Secondary Decision Drivers

1. **No reimplementation of `mif-rs`.** What `latest` means is decided there.
2. **Existing MIF bundles keep working.** A record that gives a number is checked as before.

## Considered Options

### Option 1: Accept `latest`, resolve it at the released commit, record the exact version (chosen)

**Description**: A record's `ontology.version` is a version number or `latest`. For `latest`, the version is the one the MIF bundle's definition holds at the commit being released, as `mif-core`'s `OntologyReference::resolved_version` gives it. That definition is checked once against the profile's `ontology.versions`. The manifest's `ontology.version` is always the exact version.

**Technical Characteristics**:

- Depends on `mif-rs` 0.15.0 or later: 0.15.0 vendors the MIF 1.5.0 schema.
- The graph output carries each record with its pin. The pin is written there as the exact version, so a release built from records that say `latest` is byte for byte the release built from records that give the number.

**Advantages**:

- A version rise edits one file.
- A release still names an exact version.

**Disadvantages**:

- A record no longer says which version it was written against. The MIF bundle's history does.
- Records that say `latest` are invalid for tools on MIF 1.4.2.

**Risk Assessment**:

- **Technical Risk**: Low. The rule is one branch and the manifest already held the exact version.
- **Schedule Risk**: Low.
- **Ecosystem Risk**: Medium. Every tool that reads the MIF bundle must be on MIF 1.5.0.

### Option 2: Make the version optional and leave it out

**Description**: Drop the requirement that a record gives a version.

**Technical Characteristics**:

- Valid under MIF 1.4.2.

**Advantages**:

- No specification change.

**Disadvantages**:

- A missing version and a forgotten version look the same. The owner wanted a value that says the choice was made.

**Risk Assessment**:

- **Technical Risk**: Low.
- **Schedule Risk**: Low.
- **Ecosystem Risk**: Low.

### Option 3: Keep the number and rewrite every record at each rise

**Description**: No change. A tool edits every record when the ontology's version rises.

**Technical Characteristics**:

- `mif-release` never writes to a MIF bundle, so the tool would be another one.

**Advantages**:

- Each record states its version.

**Disadvantages**:

- Every rise changes every record's file, and the release history shows those edits as source changes.

**Risk Assessment**:

- **Technical Risk**: Low.
- **Schedule Risk**: Low.
- **Ecosystem Risk**: Low.

## Decision

A record's `ontology.version` may be the word `latest`. `check` resolves it to the version of the ontology definition the MIF bundle holds at the commit being released and applies no further rule to the record; the definition's version is checked once against the profile's `ontology.versions`. The manifest's `ontology.version` is the exact version, and so is the pin of every record an output carries. A version number is checked against the profile's range as before. Any other word is not a valid MIF document.

The source contract moves from 0.1.0 to 0.2.0: a MIF bundle that met 0.1.0 meets 0.2.0. The release format does not change.

## Consequences

### Positive

- A rise in the ontology's version edits the definition file alone.
- A release is unchanged in form and still names an exact ontology version.

### Negative

- A MIF bundle whose records say `latest` needs every tool that reads it to be on MIF 1.5.0.

### Neutral

- The pin of a record whose ontology extends the profile's is not version-checked, as before.

## Decision Outcome

Met when the fixture MIF bundle, with every record's pin rewritten to `latest`, passes `check` and builds a release whose manifest is identical to the one built from the pinned records. `crates/mif-release-emit/tests/ontology_pin.rs` holds both.

## Related Decisions

- [ADR-001](ADR-001-seven-versioned-interfaces.md) - the source contract is one of the seven interfaces, and this is a minor version of it.
- [ADR-002](ADR-002-consume-mif-rs-from-crates-io.md) - the meaning of `latest` comes from `mif-rs`.
- [ADR-011](ADR-011-check-and-verify-scope.md) - what `check` establishes.

## Links

- [Source contract](../reference/source-contract.md) - the interface page.
- [Release format](../reference/release-format.md) - the manifest's `ontology` field.
- [MIF specification](https://mif-spec.dev) - section 4.3, ontology reference versions.

## More Information

- **Date:** 2026-12-12
- **Source:** The owner's decision on 2026-12-12 to allow `latest` in the MIF specification, and MIF 1.5.0 which carries it.
- **Related ADRs:** 001, 002, 011

## Audit

### 2026-12-12

**Status:** Pending

**Findings:**

| Finding | Files | Lines | Assessment |
|---------|-------|-------|------------|
| The pin rule resolves `latest` through `mif-core` | `crates/mif-release-core/src/source.rs` | - | to be checked at review |
| A release from `latest` records equals one from pinned records | `crates/mif-release-emit/tests/ontology_pin.rs` | - | to be checked at review |
| A real MIF bundle whose records say `latest` | - | - | done 2026-12-12 with `mif-release` 0.2.0: `check`, `build` and `verify` passed, and the manifest named the exact version of the MIF bundle's ontology definition |

**Summary:** Recorded with the change.

**Action Required:** None beyond the items in the table.

### 2026-12-24

**Status:** Pending

**Findings:**

| Finding | Files | Lines | Assessment |
|---------|-------|-------|------------|
| Terminology: "vault" became "MIF bundle". The record moved from `docs/decisions/0013-*.md` to this file, references to other records took their three-digit numbers, and blank lines were added around lists. The owner approved the terminology and spacing changes on 2026-12-24 | `docs/adr/ADR-013-ontology-pin-latest.md` | - | wording and layout only |

**Summary:** The decision is unchanged. Only the record's wording, name, and layout changed, to follow the organization's style guide. The status is carried over from the entry of 2026-12-12.

**Action Required:** None.
