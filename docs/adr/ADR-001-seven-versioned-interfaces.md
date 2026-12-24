---
title: "Seven Versioned Interfaces Lead the Build"
description: "mif-release is a generic release tool built on the mif-rs crates, led by seven documented, versioned, tested interfaces, with the document id as the permanent key."
type: adr
category: architecture
tags:
  - adr
  - interfaces
  - versioning
  - founding
status: accepted
created: 2026-12-12
updated: 2026-12-24
author: zircote
project: mif-release
audience:
  - developers
  - architects
related:
  - ADR-002-consume-mif-rs-from-crates-io.md
  - ADR-003-projection-and-ontology-apis.md
---

# ADR-001: Seven Versioned Interfaces Lead the Build

## Status

Accepted

## Context

### Background and Problem Statement

`mif-release` turns a MIF bundle of typed records into numbered, immutable,
verifiable releases. It carries each release to consuming systems through
loaders. The owner settled the founding decisions on 2026-12-12, before the
build started. This record states them so that later records can refer to
them.

The tool must serve any MIF bundle. It must also stay open to outputs and
loaders that do not exist yet. Both needs fail if the contracts between the
parts live only in code.

### Current Limitations

1. **No release tool exists**: the organization has crates that parse,
   project, and validate MIF documents, but nothing that builds a release
   from many of them.
2. **Interfaces written after code drift**: a contract that is described
   only after the code exists tends to describe the code's accidents.
3. **Two identifiers per record**: a record has a document `id` and an
   entity identifier. A consumer needs to know which one never changes.

## Decision Drivers

### Primary Decision Drivers

1. **Additions must not be held back by unclear interfaces**: a later output
   or loader is written against documents and a conformance kit, with no
   knowledge of the rest of the code.
2. **Any MIF bundle can adopt the tool**: nothing in the repository names an
   adopter. A profile carries everything specific to an ontology.
3. **Consumers need a key that survives a rename or a move**: matching on a
   name or a hierarchical code breaks when either changes.

### Secondary Decision Drivers

1. **Reuse of the organization's Rust crates**: parsing, projection, and
   validation already exist in `mif-rs`.
2. **Honest numbering**: the tool is proven only on an invented fixture in
   its first build.

## Considered Options

### Option 1: Interfaces first, generic core with profiles (chosen)

**Description**: Write seven interfaces before the code behind them. Keep
the core generic and put ontology specifics in a profile.

**Technical Characteristics**:

- Seven interfaces: source contract, profile, release format, output
  contract, loader contract, consumer registry, command line.
- Each has a schema file, a reference page, its own version, and a test
  that fails when code and schema disagree.
- An interface version changes only when the interface does. It is separate
  from the tool's version and from any release's version.
- Rust, on `mif-core`, `mif-frontmatter`, `mif-ontology`, `mif-schema`, and
  `mif-problem`. Parsing, projection, and validation are never reimplemented.

**Advantages**:

- A new output or loader has a written contract and a kit that names each
  unmet rule.
- The first profile, for the `enterprise-architecture` ontology's
  `business-capability` and `constraint` types, is one profile among many.

**Disadvantages**:

- More documents to write and keep in step before any output exists.
- Seven version numbers to manage.

**Risk Assessment**:

- **Technical Risk**: Low. The schemas are plain JSON Schema.
- **Schedule Risk**: Medium. The interface stage delays the first output.
- **Ecosystem Risk**: Low. The crates it builds on are published.

### Option 2: Build for one ontology, generalize later

**Description**: Write a release tool for the two enterprise architecture
types and extract interfaces once a second use appears.

**Technical Characteristics**:

- Type names and attribute names in code.
- No profile file.

**Advantages**:

- Faster to a first release.

**Disadvantages**:

- A second ontology needs a rewrite, not a profile.
- Outside loaders have nothing stable to build against.

**Disqualifying Factor**: The owner decided the tool is generic.

**Risk Assessment**:

- **Technical Risk**: Medium. Later extraction changes every output.
- **Schedule Risk**: Low at first, high later.
- **Ecosystem Risk**: High. Other MIF bundles could not adopt it.

## Decision

The build follows Option 1. The owner's decisions are:

- **Generic core**: the tool releases any MIF records selected by ontology
  entity type, as a profile declares.
- **Rust on `mif-rs`**: the five crates named above are used and not
  reimplemented.
- **Seven interfaces**: each documented, versioned, and tested in the first
  build.
- **Permanent key**: consumers match on a record's document `id`. The
  entity identifier in the entity block is a notation. It may change, and
  the profile says where earlier notations are kept.
- **One direction**: data flows from the source to each consumer. Nothing
  flows back.
- **No deletion**: a loader creates or updates, and marks retired what a
  release retires. It never deletes in its target.
- **Numbering**: the first release of the tool is below 1.0.

One tension was found while reading. The header comment of the
`enterprise-architecture` ontology, version 0.4.0, says "the stable
identifier of a capability, value stream, or constraint is its `entity_id`"
(`repos/ontologies/ontologies/enterprise-architecture.ontology.yaml`, read
2026-12-12). `mif-release` follows the owner's decision instead: the
document `id` is the permanent key and `entity_id` is the notation. The
ontology comment is not changed from this repository.

## Consequences

### Positive

1. **Clear contracts**: every part of a release and every loader verb has a
   schema that a test holds the code to.
2. **Stable matching**: a record keeps its key through a rename or a move
   to another parent.

### Negative

1. **Reading against the ontology comment**: a reader of the ontology may
   expect `entity_id` to be the key. The source contract page states the
   rule plainly to offset this.
2. **Up-front cost**: the interface stage produces no release.

### Neutral

1. Source references that use a notation, such as a parent or a scope list,
   are resolved to permanent keys when a release is built.

## Decision Outcome

The decision is met when all seven interfaces have a schema, a reference
page, a version, and a passing test that fails when code and schema
disagree.

Mitigations:

- The source contract page states which identifier is the key.
- The ontology comment is raised with the ontology's maintainers as a
  follow-up, in that repository.

## Related Decisions

- [ADR-002: Consume mif-rs from crates.io](ADR-002-consume-mif-rs-from-crates-io.md) - how the crates are taken.
- [ADR-003: Projection and Ontology APIs](ADR-003-projection-and-ontology-apis.md) - what the crates expose and what they do not.

## Links

- [MIF specification](https://mif-spec.dev) - the format the records follow.
- [mif-rs](https://github.com/modeled-information-format/mif-rs) - the crates the tool builds on.

## More Information

- **Date:** 2026-12-12
- **Source:** The build plan and the owner's decisions of 2026-12-12.
- **Related ADRs:** 002, 003

## Audit

### 2026-12-12

**Status:** Pending

**Findings:**

| Finding | Files | Lines | Assessment |
|---------|-------|-------|------------|
| Ontology header comment names `entity_id` as the stable identifier | `repos/ontologies/ontologies/enterprise-architecture.ontology.yaml` | 15-17 | corrected 2026-12-12: the comment names the document `id`, citing the MIF specification, section 4.1. Merged into the ontologies repository as pull request 122 (commit `30199f1`); the fixture copy here is corrected too |
| Seven interfaces implemented, each with a schema, a page, a version, and a test named for it | `scripts/acceptance.sh`, measure 1 | - | done 2026-12-12; 14 tests pass |
| A release built and verified from a real MIF bundle, the measure set before version 1.0 | - | - | done 2026-12-12 with `mif-release` 0.2.0, by the commissioning session, on one machine from a clean clone: `check` passed, `build` wrote all seven outputs, `verify` passed on each, and a second build of the same commit was byte for byte the same. Not attested and not published. Nothing of the MIF bundle is kept here |

**Summary:** Founding decisions recorded. The interfaces are written in the
build's interface stage.

**Action Required:** None.

### 2026-12-24

**Status:** Pending

**Findings:**

| Finding | Files | Lines | Assessment |
|---------|-------|-------|------------|
| Terminology: "vault" became "MIF bundle". The record moved from `docs/decisions/0001-*.md` to this file, references to other records took their three-digit numbers, and blank lines were added around lists. The owner approved the terminology and spacing changes on 2026-12-24 | `docs/adr/ADR-001-seven-versioned-interfaces.md` | - | wording and layout only |

**Summary:** The decision is unchanged. Only the record's wording, name, and layout changed, to follow the organization's style guide. The status is carried over from the entry of 2026-12-12.

**Action Required:** None.
