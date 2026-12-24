---
title: "Projection and Ontology APIs in mif-rs"
description: "mif-frontmatter projects one document per library call; mif-ontology gained the entity types and the entity check in 0.14.0, and mif-release calls them instead of keeping its own."
type: adr
category: api
tags:
  - adr
  - mif-rs
  - ontology
  - validation
  - problem-details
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
---

# ADR-003: Projection and Ontology APIs in mif-rs

## Status

Accepted on 2026-12-12. The owner decided that the entity check is made in
`mif-rs` first and consumed here as a released version, so that the rule
"never reimplement `mif-rs`" holds without an exception. That is done:
`mif-rs` 0.14.0 carries the check, this workspace depends on 0.14.0, and the
interim module that `mif-release-core` held is deleted.

## Context

### Background and Problem Statement

The build plan asks whether `mif-frontmatter` exposes projection of many
documents as a library call, or only through the command line. Reading the
crates answered that and raised two further facts.

Read on 2026-12-12, at `mif-rs` version 0.13.0:

**Projection** (`repos/mif-rs/crates/mif-frontmatter/src/lib.rs`):

- `parse_markdown(md_text) -> (Frontmatter, String)`
- `md_to_jsonld(frontmatter, body) -> serde_json::Value`
- `jsonld_to_md(jsonld, shape) -> (Frontmatter, String)`
- `roundtrip_lossless(md_text) -> ()`
- These are plain library functions. Each works on one document. There is
  no function that takes a directory or many documents. No command line is
  needed.

**Ontology** (`repos/mif-rs/crates/mif-ontology/src/lib.rs` and
`entity_type.rs`):

- `load_corpus_from_dir` and `resolve_chain` return `OntologyMetadata`,
  which holds only `id`, `version`, `description`, and `extends`.
- The crate has a public `EntityType` struct with a `schema` field.
- No function reads `entity_types` or `relationships` from a definition.
- No function validates an entity block against a type's schema.
- That logic exists in `mif-rh` (`ontology_pack.rs`, `resolve.rs`). `mif-rh`
  depends on `mif-embed` and `mif-store`, which bring in `candle` and
  `rusqlite`. Its entity validation function is private.

**Problem details** (`repos/mif-rs/crates/mif-problem/src/lib.rs`):

- `ProblemMeta::type_uri()` builds the type from a constant base,
  `https://modeled-information-format.github.io/mif-rs/references/errors`.
- `ProblemDetails::new` takes any type URI.

### Current Limitations

1. **No batch projection**: the caller loops over files.
2. **No public entity validation in a light crate**: the source contract
   says a record's entity block must fit its ontology type. The only code
   that checks this is private and sits behind heavy dependencies.
3. **Error type base is fixed to mif-rs**: errors built through
   `ProblemMeta` would point at `mif-rs` error pages.

## Decision Drivers

### Primary Decision Drivers

1. **Do not reimplement parsing, projection, or validation**: the owner's
   founding decision.
2. **The source contract must be checkable**: `mif-release check` has to
   reject a record whose attributes do not fit its type.
3. **Keep the dependency graph small**: a release tool should not pull in a
   machine learning runtime to check a status value.

### Secondary Decision Drivers

1. **Released versions only**: a change to `mif-rs` is consumed after its
   release.
2. **Error pages belong to the tool that raises the error**.

## Considered Options

### Option 1: Interim check in mif-release-core, with an upstream issue (rejected by the owner)

**Description**: Loop over files in `mif-release`. Read `entity_types` with
`mif_ontology::EntityType`. Check an entity block with `jsonschema`, the
same way `mif-rh` does. Raise an issue in `mif-rs` to move this into
`mif-ontology`, and switch to it when it is released.

**Technical Characteristics**:

- One call to `parse_markdown` and `md_to_jsonld` per record.
- Document validation by `mif_schema::validate_document`.
- The type schema is wrapped as an object schema with `required` and
  `properties`, and extra properties allowed, as `mif-rh` does.
- The interim code is one module, marked for removal.

**Advantages**:

- No heavy dependencies.
- The source contract is enforced from the first build.

**Disadvantages**:

- A small amount of logic exists in two places until `mif-ontology` has it.

**Risk Assessment**:

- **Technical Risk**: Low. The type struct and the schema library are both
  already used by `mif-rs`.
- **Schedule Risk**: Low.
- **Ecosystem Risk**: Medium. The two copies can drift until the upstream
  change is released.

### Option 2: Depend on mif-rh

**Description**: Use `mif-rh`'s public pack loader.

**Technical Characteristics**:

- Adds `mif-rh`, `mif-embed`, `mif-store`, `candle`, and `rusqlite`.

**Advantages**:

- Entity types and relationships come from existing code.

**Disadvantages**:

- The validation function is private, so the check is still missing.
- Large build and a larger supply chain for no use of embeddings.

**Disqualifying Factor**: It does not provide the validation, and the
build plan names five crates that do not include `mif-rh`.

**Risk Assessment**:

- **Technical Risk**: Medium. Heavy native dependencies.
- **Schedule Risk**: Medium. Longer builds on every platform.
- **Ecosystem Risk**: Medium. Ties a release tool to the research engine.

### Option 3: Wait for an upstream release (chosen by the owner)

**Description**: Change `mif-ontology` first and build on the new version.

**Technical Characteristics**:

- No interim code.

**Advantages**:

- One implementation from the start.

**Disadvantages**:

- The interface stage and the release core wait on another repository.

**Risk Assessment**:

- **Technical Risk**: Low.
- **Schedule Risk**: High. The first build blocks on an outside release.
- **Ecosystem Risk**: Low.

## Decision

Settled by reading:

- `mif-release` calls `mif-frontmatter` once per record and loops over the
  selected files itself.
- `mif-release` builds `ProblemDetails::new` with its own base,
  `https://modeled-information-format.github.io/mif-release/reference/problems`.
  It does not use `ProblemMeta::type_uri()`.

Decided by the owner on 2026-12-12:

- `mif-ontology` gains a public reader of entity types and a check of an
  entity block against its type. The work is done in `mif-rs`, reviewed,
  and released there.
- `mif-release` then depends on that release and deletes the interim code
  in `crates/mif-release-core/src/ontology.rs`.
- `mif-release` is not accepted as a first build while the interim code
  remains.

## Consequences

### Positive

1. **Light dependencies**: only the five named crates and `jsonschema`.
2. **Source contract enforced**: a record with a wrong attribute fails
   `check` with a problem details document.

### Negative

1. **Temporary duplication**: the entity check exists here and in `mif-rh`
   until the upstream change lands. The module is kept small and marked.

### Neutral

1. Entity types are not inherited through `extends` in the ontology corpus,
   so the profile's ontology must define the types it selects.

## Decision Outcome

The decision is met when `check` rejects a fixture record with an invalid
attribute, and the workspace depends on no `mif-rs` crate beyond the five.

How it was met:

- `crates/mif-release-core/src/ontology.rs` only calls `mif-ontology`. It
  reads no ontology file and applies no schema itself.
- The fixture releases built with the released check are byte for byte the
  ones built with the interim module, so no output changed.

## Related Decisions

- [ADR-001: Seven Versioned Interfaces Lead the Build](ADR-001-seven-versioned-interfaces.md) - the rule against reimplementing.
- [ADR-002: Consume mif-rs from crates.io](ADR-002-consume-mif-rs-from-crates-io.md) - why an upstream change waits for a release.

## Links

- [mif-rs](https://github.com/modeled-information-format/mif-rs) - where the upstream issue is raised.
- [RFC 9457](https://www.rfc-editor.org/rfc/rfc9457) - Problem Details for HTTP APIs.

## More Information

- **Date:** 2026-12-12
- **Source:** `repos/mif-rs/crates/mif-frontmatter/src/lib.rs`, `repos/mif-rs/crates/mif-ontology/src/lib.rs`, `repos/mif-rs/crates/mif-ontology/src/entity_type.rs`, `repos/mif-rs/crates/mif-rh/src/ontology_pack.rs`, `repos/mif-rs/crates/mif-rh/src/resolve.rs`, `repos/mif-rs/crates/mif-problem/src/lib.rs`, all read 2026-12-12.
- **Related ADRs:** 001, 002

## Audit

### 2026-12-12

**Status:** Pending

**Findings:**

| Finding | Files | Lines | Assessment |
|---------|-------|-------|------------|
| Projection is one document per call | `repos/mif-rs/crates/mif-frontmatter/src/lib.rs` | 316-750 | settled |
| No public entity type reader or entity validation in mif-ontology | `repos/mif-rs/crates/mif-ontology/src/lib.rs` | 53-350 | closed: added to `mif-ontology` in `mif-rs` pull request 228 and released in 0.14.0; the interim code in `crates/mif-release-core/src/ontology.rs` is deleted |
| Problem type base URI is fixed to mif-rs | `repos/mif-rs/crates/mif-problem/src/lib.rs` | 40 | settled; own base used |

**Summary:** Two facts are settled. The owner rejected the interim
entity check as a standing approach. The work is merged in `mif-rs` (pull request 228, commit `f05a4ac`) and released as 0.14.0 on 2026-12-12 (tag `v0.14.0`, all twelve crates on crates.io).

**Action Required:** None. With `mif-rs` 0.14.0 from crates.io and the interim module deleted, `just check` passes with all 155 tests, and `just acceptance` reports no unmet measure.

### 2026-12-24

**Status:** Pending

**Findings:**

| Finding | Files | Lines | Assessment |
|---------|-------|-------|------------|
| The record moved from `docs/decisions/0003-*.md` to this file, references to other records took their three-digit numbers, and blank lines were added around lists. The owner approved the terminology and spacing changes on 2026-12-24 | `docs/adr/ADR-003-projection-and-ontology-apis.md` | - | wording and layout only |

**Summary:** The decision is unchanged. Only the record's wording, name, and layout changed, to follow the organization's style guide. The status is carried over from the entry of 2026-12-12.

**Action Required:** None.
