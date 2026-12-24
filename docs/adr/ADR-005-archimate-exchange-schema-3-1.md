---
title: "ArchiMate Exchange Output Targets the 3.1 Schema"
description: "No ArchiMate 4 exchange schema was found; the ArchiMate output is written and validated against the 3.1 model exchange schema, with the element per type set by the profile."
type: adr
category: integration
tags:
  - adr
  - archimate
  - outputs
  - schema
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

# ADR-005: ArchiMate Exchange Output Targets the 3.1 Schema

## Status

Accepted

## Context

### Background and Problem Statement

A release contains an ArchiMate Model Exchange File. The build plan asks
whether an exchange schema for ArchiMate 4 has been published, since the
one read before covered 3.1 and 3.2.

Read on 2026-12-12:

- The Open Group's page on the exchange format
  (<https://www.opengroup.org/open-group-archimate-model-exchange-file-format>)
  says the standard for exchange of ArchiMate 3.x models applies to both
  the 3.1 and 3.2 versions of the specification. Its footer reads version
  1.10, October 2022.
- The schema directory (<https://www.opengroup.org/xsd/archimate/>) is
  titled for ArchiMate 3.1/3.2 and was last updated 15 November 2019. It
  lists three schemas for 3.1: `3.1/archimate3_Model.xsd`,
  `3.1/archimate3_View.xsd`, and `3.1/archimate3_Diagram.xsd`. It lists no
  3.2 or 4.0 directory.
- `https://www.opengroup.org/xsd/archimate/3.1/archimate3_Model.xsd`
  returned the schema. Its target namespace is
  `http://www.opengroup.org/xsd/archimate/3.0/` and its version is `3.1`.
- `https://www.opengroup.org/xsd/archimate/3.2/archimate3_Model.xsd` and
  `https://www.opengroup.org/xsd/archimate/4.0/` both returned 404.
- The 3.1 model schema defines the element types `Capability` and
  `Constraint`, and the relationship types `Composition` and `Aggregation`.
  The root `model` element needs an `identifier` and a `name`, and may hold
  `properties`, `metadata`, `elements`, `relationships`, `organizations`,
  and `propertyDefinitions`, in that order.
- A vendor's account of ArchiMate 4
  (<https://bizzdesign.com/blog/archimate-4-changes>, dated 2026-08-20)
  says version 4 removes the Constraint concept and treats a constraint as
  a requirement. The ArchiMate 4 specification itself was not read.

The tail of the 3.1 schema was read through a summary, not verbatim. The
relationship type names beyond `Composition` and `Aggregation` come from
that summary and are checked against the vendored file when the output is
built.

### Current Limitations

1. **No ArchiMate 4 exchange schema found**: there is nothing to validate a
   version 4 file against.
2. **The Constraint element may not exist in tools on version 4**: a
   constraint sent to such a tool may need to arrive as a requirement.

## Decision Drivers

### Primary Decision Drivers

1. **Every output has a declared check**: the output contract requires a
   validator. Only the 3.1 schema is published.
2. **Offline, repeatable validation**: a build must not fetch a schema.

### Secondary Decision Drivers

1. **Tools differ on version**: the element used for a type should be a
   mapping, not a constant.

## Considered Options

### Option 1: Emit against the 3.1 model schema, element set by the profile (chosen)

**Description**: Write a model exchange file in the 3.0 namespace, valid
against the 3.1 model schema. Vendor that schema. Take the element for each
entity type from the profile.

**Technical Characteristics**:

- Namespace `http://www.opengroup.org/xsd/archimate/3.0/`.
- The model schema is vendored into the repository with its source URL and
  checksum.
- The profile maps each entity type to an element type, and each
  relationship type to a relationship type.
- The permanent key and the release version travel as properties.

**Advantages**:

- The output can be checked.
- A profile can map `constraint` to `Requirement` for tools on version 4.

**Disadvantages**:

- The file is a 3.x file. A version 4 format may differ when published.

**Risk Assessment**:

- **Technical Risk**: Low. The schema is published and stable since 2019.
- **Schedule Risk**: Low.
- **Ecosystem Risk**: Medium. A version 4 exchange schema would be a new
  output version.

### Option 2: Wait for an ArchiMate 4 exchange schema

**Description**: Leave the ArchiMate output out of the first build.

**Technical Characteristics**:

- No `archimate/` part in a release.

**Advantages**:

- No rework later.

**Disadvantages**:

- The owner's first build includes every file output.
- No date is known for a version 4 schema.

**Disqualifying Factor**: The first build must deliver the output.

**Risk Assessment**:

- **Technical Risk**: Low.
- **Schedule Risk**: High. Unknown wait.
- **Ecosystem Risk**: Medium. Modeling tools get nothing.

## Decision

The ArchiMate output is written against the ArchiMate 3.1 model exchange
schema, which the Open Group says applies to 3.1 and 3.2.

The implementation will use:

- **The 3.1 model schema**, vendored, for the output's declared check.
- **A profile mapping** for the element of each entity type. The
  `enterprise-architecture` profile maps `business-capability` to
  `Capability` and `constraint` to `Constraint` by default, and a profile
  may map `constraint` to `Requirement`.

## Consequences

### Positive

1. **Checked output**: every emitted file is validated offline.
2. **No constant tied to one ArchiMate version**: the element is data.

### Negative

1. **Later change likely**: when a version 4 exchange schema is published,
   supporting it reshapes this output. Under the output contract that is a
   new output version.

### Neutral

1. Only the model schema is used. The view and diagram schemas are not
   needed, since a release carries elements and relationships, not diagrams.

## Decision Outcome

The decision is met when the fixture release's exchange file validates
against the vendored 3.1 model schema.

Mitigations:

- The vendored schema records its source URL, fetch date, and checksum.
- The relationship type names taken from a summary are checked against the
  vendored file before the output is written.

## Related Decisions

- [ADR-001: Seven Versioned Interfaces Lead the Build](ADR-001-seven-versioned-interfaces.md) - the output contract this output follows.

## Links

- [ArchiMate Model Exchange File Format](https://www.opengroup.org/open-group-archimate-model-exchange-file-format) - the Open Group's page, read 2026-12-12.
- [Exchange format schemas](https://www.opengroup.org/xsd/archimate/) - the schema directory, read 2026-12-12.
- [ArchiMate 4 changes](https://bizzdesign.com/blog/archimate-4-changes) - a vendor's account, read 2026-12-12.

## More Information

- **Date:** 2026-12-12
- **Source:** The three pages above and the 3.1 model schema, read 2026-12-12.
- **Related ADRs:** 001

## Audit

### 2026-12-12

**Status:** Pending

**Findings:**

| Finding | Files | Lines | Assessment |
|---------|-------|-------|------------|
| No ArchiMate 4 exchange schema on the pages read | - | - | not found; 3.2 and 4.0 URLs return 404 |
| ArchiMate 4 specification not read | - | - | the removal of Constraint rests on a vendor's account |
| Schema is fetched, not vendored | `scripts/fetch-archimate-xsd.sh` | - | done: `just fetch-xsd` downloads it and checks its checksum; the output's tests validate against it and hold the type lists to it |

**Summary:** The fact is settled as far as the public pages allow. The
output targets 3.1.

**Action Required:** None. The 60 element and 11 relationship type names are held to the schema by a test.

### 2026-12-24

**Status:** Pending

**Findings:**

| Finding | Files | Lines | Assessment |
|---------|-------|-------|------------|
| The record moved from `docs/decisions/0005-*.md` to this file, references to other records took their three-digit numbers, and blank lines were added around lists. The owner approved the terminology and spacing changes on 2026-12-24 | `docs/adr/ADR-005-archimate-exchange-schema-3-1.md` | - | wording and layout only |

**Summary:** The decision is unchanged. Only the record's wording, name, and layout changed, to follow the organization's style guide. The status is carried over from the entry of 2026-12-12.

**Action Required:** None.
