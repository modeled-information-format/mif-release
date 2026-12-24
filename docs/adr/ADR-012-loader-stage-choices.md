---
title: "Loader Stage Choices: Registry, Reference Loader, Signing, and Transport"
description: "Four choices made while building the loaders. The last two narrow what the first build supports; the owner accepted them on 2026-12-12."
type: adr
category: architecture
tags:
  - adr
  - loaders
  - opa
  - amazon-bedrock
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
  - ADR-007-opa-bundle-format.md
  - ADR-008-amazon-bedrock-knowledge-base-ingestion.md
---

# ADR-012: Loader Stage Choices: Registry, Reference Loader, Signing, and Transport

## Status

Accepted

## Context

### Background and Problem Statement

The loader contract fixes the four verbs, the documents, and the seven rules. Building against it needed four choices the contract does not make.

Where the list of loaders lives: each loader crate depends on the contract crate, so the contract crate cannot list them. What the kit is first proved against. Which signing algorithms the OPA bundle loader supports. How the knowledge base loader reaches Amazon Bedrock: the AWS SDK for Rust is a large dependency tree, and nothing in this build can be run against a real account.

### Current Limitations

1. **No AWS account in this build**: the knowledge base transport cannot be exercised for real.
2. **Asymmetric signing needs key parsing and further dependencies.**

## Decision Drivers

### Primary Decision Drivers

1. **The kit must be proved on a loader simple enough to read in one sitting.**
2. **Keep the dependency tree and its audit small.**

### Secondary Decision Drivers

1. **Be plain about what was not run.**

## Considered Options

### Option 1: Registry in the command line; `tables` reference loader; HS256 only; `aws` subprocess (chosen)

**Description**: The command line crate holds the one-line-per-loader registry. A `tables` loader, which copies the tables output to a directory, is the reference and the guide's example. The OPA loader signs with HS256 from an environment variable. The knowledge base loader runs the installed `aws` command with a cleared environment holding only the declared variables; a simulated service written from the API reference stands in for tests.

**Technical Characteristics**:

- Request building and response parsing are pure functions, tested without AWS.
- The transport is a trait, so an SDK transport can replace the subprocess without changing the loader.

**Advantages**:

- Small dependency tree.
- Every loader passes the same kit.

**Disadvantages**:

- The real transport has never been run against the service.
- RS256 and ES256 OPA bundle signing are not supported.
- An adopter needs the `aws` command installed.

**Risk Assessment**:

- **Technical Risk**: Medium. The untested transport is the main risk.
- **Schedule Risk**: Low.
- **Ecosystem Risk**: Medium.

### Option 2: AWS SDK for Rust and all OPA signing algorithms

**Description**: Link the SDK; support RS256 and ES256.

**Technical Characteristics**:

- Many more crates to audit under `cargo deny`.

**Advantages**:

- No outside command needed.
- Asymmetric keys.

**Disadvantages**:

- Still untested against a real account.
- Larger build.

**Risk Assessment**:

- **Technical Risk**: Medium.
- **Schedule Risk**: Medium.
- **Ecosystem Risk**: Low.

## Decision

The first option. The registry and the reference loader are settled by the
code's structure.

On 2026-12-12 the owner accepted HS256-only OPA bundle signing for the first
build, with asymmetric signing listed as later work, and accepted the
knowledge base loader running the installed `aws` command, on condition
that the transport stays a trait and the unverified points stay listed.
The confirmation reached this build through the session that commissioned
it.

## Consequences

### Positive

1. **Four loaders pass one kit.**

### Negative

1. **The knowledge base loader is unverified against the real service** until the owner provisions one; ADR-008 and the loader's page list what is unverified.

### Neutral

1. A loader never deletes; the transport trait has no delete operation.

## Decision Outcome

Met when each loader passes the kit, and, later, when the knowledge base loader has been run once against a real knowledge base with the owner's go-ahead.

## Related Decisions

- [ADR-001](ADR-001-seven-versioned-interfaces.md) - the seven interfaces these decisions change or apply.
- [ADR-007](ADR-007-opa-bundle-format.md) - the OPA bundle the OPA loader writes.
- [ADR-008](ADR-008-amazon-bedrock-knowledge-base-ingestion.md) - the ingestion route the knowledge base loader follows.

## Links

- [Release format](../reference/release-format.md) - the interface page.
- [Output contract](../reference/output-contract.md) - the interface page.
- [Loader contract](../reference/loader-contract.md) - the interface page.

## More Information

- **Date:** 2026-12-12
- **Source:** The build of the first fixture release and the loader stage in this repository.
- **Related ADRs:** 001, 007, 008

## Audit

### 2026-12-12

**Status:** Pending

**Findings:**

| Finding | Files | Lines | Assessment |
|---------|-------|-------|------------|
| Owner confirmation of HS256-only and the aws subprocess | - | - | confirmed 2026-12-12, relayed by the commissioning session |
| Asymmetric OPA bundle signing (RS256, ES256) | - | - | later work |
| Run against a real knowledge base | - | - | not done; needs the owner's go-ahead |

**Summary:** Recorded during the first build. Checked again at the acceptance review.

**Action Required:** None beyond the items in the table.

### 2026-12-24

**Status:** Pending

**Findings:**

| Finding | Files | Lines | Assessment |
|---------|-------|-------|------------|
| Terminology: an Open Policy Agent bundle is now always written "OPA bundle". The record moved from `docs/decisions/0012-*.md` to this file, references to other records took their three-digit numbers, and blank lines were added around lists. The owner approved the terminology and spacing changes on 2026-12-24 | `docs/adr/ADR-012-loader-stage-choices.md` | - | wording and layout only |

**Summary:** The decision is unchanged. Only the record's wording, name, and layout changed, to follow the organization's style guide. The status is carried over from the entry of 2026-12-12.

**Action Required:** None.
