---
title: "Consume mif-rs from crates.io"
description: "mif-release depends on the published mif-rs crates at version 0.13.0 from crates.io, not on a git revision."
type: adr
category: integration
tags:
  - adr
  - dependencies
  - mif-rs
  - supply-chain
status: accepted
created: 2026-12-12
updated: 2026-12-24
author: zircote
project: mif-release
audience:
  - developers
related:
  - ADR-001-seven-versioned-interfaces.md
  - ADR-003-projection-and-ontology-apis.md
---

# ADR-002: Consume mif-rs from crates.io

## Status

Accepted

## Context

### Background and Problem Statement

The build plan asks how other repositories consume the `mif-rs` crates: a
registry, or a tagged git dependency. This is a fact to read, not a choice
to invent.

Read on 2026-12-12:

- `repos/mif-rs/Cargo.toml` sets the workspace version to `0.13.0`. No
  crate sets `publish = false`.
- `repos/mif-rs/.github/workflows/publish.yml` publishes to crates.io on a
  `v*.*.*` tag, using crates.io Trusted Publishing. It then attests the
  published `.crate` files.
- `cargo search mif-` shows all twelve workspace crates on crates.io at
  `0.13.0`. `cargo search mif-frontmatter` returned `0.13.0` again the same
  day.
- The latest tag in `repos/mif-rs` is `v0.13.0`.
- One Cargo manifest outside `mif-rs` depends on the crates:
  `repos/obsidian-plugin/spikes/mif-wasm/Cargo.toml`. It pins a git
  revision. It is a spike with `publish = false`.
- Other consumers use the released binaries, by `cargo install` or by
  `gh release download` with `gh attestation verify`.
- `repos/mif-rs/deny.toml` sets `unknown-git = "deny"` and allows only the
  crates.io registry.

### Current Limitations

1. **The one Cargo dependent uses a git pin**: it is not a pattern a
   released tool can follow under the organization's dependency policy.
2. **No path dependency is possible**: `mif-release` is its own repository.

## Decision Drivers

### Primary Decision Drivers

1. **The dependency policy this repository adopts**: `mif-release` uses the
   same `deny.toml` as `mif-rs`, which denies git sources.
2. **Released versions only**: the build plan says a change the tool needs
   in `mif-rs` is made there and consumed here as a released version.

### Secondary Decision Drivers

1. **Publishability**: a crate with a git dependency cannot be published to
   crates.io.
2. **Reproducible builds**: a registry version with a lock file is fixed.

## Considered Options

### Option 1: crates.io version requirements (chosen)

**Description**: Declare the five crates in `[workspace.dependencies]` with
version `0.13.0`.

**Technical Characteristics**:

- `mif-core`, `mif-frontmatter`, `mif-ontology`, `mif-schema`,
  `mif-problem`, each `"0.13.0"`.
- `Cargo.lock` is committed.

**Advantages**:

- Passes `cargo deny check sources` unchanged.
- The crates stay publishable.

**Disadvantages**:

- A fix in `mif-rs` reaches this repository only after a `mif-rs` release.

**Risk Assessment**:

- **Technical Risk**: Low. The crates are published and attested.
- **Schedule Risk**: Low to medium. A needed upstream change waits for a
  release.
- **Ecosystem Risk**: Low. Below 1.0, a `mif-rs` minor version may break
  the API, so the requirement is updated on purpose.

### Option 2: Git dependency pinned to a tag or revision

**Description**: Depend on the `mif-rs` repository at `v0.13.0` or a commit.

**Technical Characteristics**:

- `git = "..."` with `tag` or `rev`.

**Advantages**:

- An unreleased fix can be used at once.

**Disadvantages**:

- Fails `cargo deny check sources`.
- Blocks publishing.

**Disqualifying Factor**: Denied by the adopted dependency policy.

**Risk Assessment**:

- **Technical Risk**: Medium. An unreleased revision has no attestation.
- **Schedule Risk**: Low.
- **Ecosystem Risk**: High. It departs from the organization's policy.

## Decision

`mif-release` takes `mif-core`, `mif-frontmatter`, `mif-ontology`,
`mif-schema`, and `mif-problem` from crates.io at version `0.13.0`.

The implementation will use:

- **`[workspace.dependencies]`** for the five version requirements.
- **`deny.toml`** from `mif-rs`, with git sources denied.

## Consequences

### Positive

1. **Policy held**: the dependency gate passes without an exception.
2. **Known inputs**: every `mif-rs` crate in the build is a published,
   attested version.

### Negative

1. **Upstream lag**: a change needed in `mif-rs` requires a release there
   first. See ADR-003 for the first such case.

### Neutral

1. `mif-rs` vendors the MIF schemas of specification version 1.4.2, so
   `mif-release` validates against that version until the requirement moves.

## Decision Outcome

The decision is met when the workspace builds with the five crates resolved
from crates.io and `cargo deny check` passes.

Mitigations:

- A needed upstream change is raised as an issue in `mif-rs` and tracked in
  the decision record that needs it.

## Related Decisions

- [ADR-001: Seven Versioned Interfaces Lead the Build](ADR-001-seven-versioned-interfaces.md) - names the crates the tool builds on.
- [ADR-003: Projection and Ontology APIs](ADR-003-projection-and-ontology-apis.md) - what those crates expose.

## Links

- [mif-frontmatter on crates.io](https://crates.io/crates/mif-frontmatter) - one of the five crates.
- [mif-rs](https://github.com/modeled-information-format/mif-rs) - source and release workflows.

## More Information

- **Date:** 2026-12-12
- **Source:** `repos/mif-rs/Cargo.toml`, `repos/mif-rs/.github/workflows/publish.yml`, `repos/mif-rs/deny.toml`, `repos/obsidian-plugin/spikes/mif-wasm/Cargo.toml`, and `cargo search`, all read 2026-12-12.
- **Related ADRs:** 001, 003

## Audit

### 2026-12-12

**Status:** Pending

**Findings:**

| Finding | Files | Lines | Assessment |
|---------|-------|-------|------------|
| All twelve mif-rs crates published at 0.13.0 | `repos/mif-rs/Cargo.toml` | 18-24 | confirmed by `cargo search` |
| Git sources denied by the adopted policy | `repos/mif-rs/deny.toml` | - | confirmed |

**Summary:** The fact is settled by reading. The workspace manifest follows it.

**Update, 2026-12-12:** the five crates are now taken at `0.14.0`, the release that carries the entity check of decision 003. The decision is unchanged: crates.io only, no git or path source.

**Action Required:** None. `cargo deny check` passes in `just check` (advisories, bans, licenses, sources), last run 2026-12-12.

### 2026-12-24

**Status:** Pending

**Findings:**

| Finding | Files | Lines | Assessment |
|---------|-------|-------|------------|
| The record moved from `docs/decisions/0002-*.md` to this file, references to other records took their three-digit numbers, and blank lines were added around lists. The owner approved the terminology and spacing changes on 2026-12-24 | `docs/adr/ADR-002-consume-mif-rs-from-crates-io.md` | - | wording and layout only |

**Summary:** The decision is unchanged. Only the record's wording, name, and layout changed, to follow the organization's style guide. The status is carried over from the entry of 2026-12-12.

**Action Required:** None.
