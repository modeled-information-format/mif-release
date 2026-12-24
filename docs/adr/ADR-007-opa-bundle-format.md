---
title: "OPA Bundle Format for the Policy Loader"
description: "The policy loader writes data-only snapshot OPA bundles with the release version as revision and the profile's roots, with optional signing, verified against OPA 1.23.0."
type: adr
category: integration
tags:
  - adr
  - opa
  - policy
  - loaders
  - signing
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

# ADR-007: OPA Bundle Format for the Policy Loader

## Status

Accepted

## Context

### Background and Problem Statement

The OPA bundle loader packages a release's policy data as an Open Policy
Agent (OPA) bundle. The build plan asks for the current OPA bundle manifest and
signing format.

Read on 2026-12-12 from <https://www.openpolicyagent.org/docs/management-bundles>.
The page shows no OPA version number. The format is verified against OPA
1.23.0, installed locally at `/opt/homebrew/bin/opa`.

<!-- markdownlint-disable-next-line MD036 -->
**OPA bundle file**

- An OPA bundle is a gzipped tarball.
- Data files are named `data.json` or `data.yaml`. Other JSON and YAML
  files are ignored. The directory a data file sits in gives its place
  under `data`. A `data.json` at the root loads into the root.
- `.manifest`, `.signatures.json`, and `patch.json` must be at the root.
- The page says OPA bundles contain policies and/or data, so an OPA bundle with data
  and no policy is allowed.

**Manifest** (`.manifest`, a JSON object; every field is optional)

- `revision`: a string that identifies the revision.
- `roots`: an array of path prefixes the OPA bundle owns. When absent it is
  `[""]`, which claims all data and policy.
- `metadata`: an object of free metadata.
- `rego_version` and `file_rego_versions`: the Rego version of policy files.
- `wasm`: entries for compiled modules.
- Roots in one manifest must not overlap. Data and policy in the OPA bundle
  must fall under the roots. With roots set, OPA replaces only what is
  under them.

<!-- markdownlint-disable-next-line MD036 -->
**Signing**

- A signed OPA bundle has a `.signatures.json` file with a `signatures` array.
  Only one signature is supported.
- The signature is a JSON Web Token. Its payload has a `files` array. Each
  entry has `name`, `hash`, and `algorithm`. Optional claims are `scope`,
  `iat`, `iss`, and `keyid`.
- A structured file, JSON or YAML, is hashed after it is parsed and its
  object keys are sorted. Any other file is hashed as its bytes.
- The page lists hash algorithms including SHA-256. Its examples use HS256
  and RS256 for the token.
- `opa build` takes `--signing-key` and `--claims-file`. `opa sign` writes
  a `.signatures.json`.
- OPA activates a signed OPA bundle only if the token verifies, the files list
  matches the OPA bundle's files exactly, and every hash matches.

<!-- markdownlint-disable-next-line MD036 -->
**Delta OPA bundles**

- A delta OPA bundle holds a `patch.json` and updates data only.
- Delta OPA bundles do not support signing.

### Current Limitations

1. **The documentation is not versioned**: the page read gives no version.
2. **No field for a model version** beyond `revision` and `metadata`.
3. **Delta OPA bundles cannot be signed**.

## Decision Drivers

### Primary Decision Drivers

1. **Every decision can name its model version**: the OPA bundle must carry the
   release version where OPA exposes it.
2. **Data only**: rules stay with whoever writes the checks.
3. **An OPA bundle must not claim data it does not own**: roots come from the
   profile.

### Secondary Decision Drivers

1. **Testable with no outside system**: the loader's tests run a local OPA.
2. **Signing must work when a key is supplied**.

## Considered Options

### Option 1: Signed-capable snapshot OPA bundles (chosen)

**Description**: Write a full snapshot OPA bundle for each release.

**Technical Characteristics**:

- `.manifest` with `revision` set to the release version and `roots` set
  from the profile.
- The release version and profile identity also go in `metadata`.
- Data placed in `data.json` files under the roots.
- No `.rego` files.
- When a signing key is present in the environment, a `.signatures.json`
  is written in the documented format.
- Deterministic archive: fixed entry order, fixed timestamps, fixed modes.

**Advantages**:

- Same input gives the same OPA bundle bytes.
- Signing is available.
- `plan` and `drift` compare an OPA bundle's manifest revision and files.

**Disadvantages**:

- Each release ships all the data, not a difference.

**Risk Assessment**:

- **Technical Risk**: Low. Verified with the local OPA.
- **Schedule Risk**: Low.
- **Ecosystem Risk**: Low. The format is long-standing.

### Option 2: Delta OPA bundles

**Description**: Ship a `patch.json` with the changes since the last
release.

**Technical Characteristics**:

- Upsert and remove operations by JSON pointer.

**Advantages**:

- Smaller downloads.

**Disadvantages**:

- Cannot be signed.
- A consumer needs the previous snapshot to apply it.
- A remove operation works against the rule that a loader never deletes.

**Disqualifying Factor**: No signing.

**Risk Assessment**:

- **Technical Risk**: Medium. State depends on the order of application.
- **Schedule Risk**: Low.
- **Ecosystem Risk**: Medium. Unsigned policy data.

## Decision

The OPA bundle loader writes snapshot OPA bundles only.

The implementation will use:

- **`revision`** for the release version.
- **`roots`** from the profile's policy data layout.
- **`.signatures.json`** when a key is supplied in the environment, with
  SHA-256 file hashes computed as the documentation describes.
- **The local `opa` binary** in tests, to load the OPA bundle and to run a
  sample rule that reads the data. OPA 1.23.0 is the version verified.

## Consequences

### Positive

1. **Traceable decisions**: a policy decision can report the OPA bundle
   revision, which is the release version.
2. **Bounded ownership**: the OPA bundle replaces only data under its roots.

### Negative

1. **Tests need OPA installed**: a test that loads the OPA bundle is skipped
   with a clear message, or fails in the gates, where `opa` is absent. The
   gates install a pinned version.

### Neutral

1. The loader writes an OPA bundle to a directory or a location given in
   configuration. Serving it to OPA instances is the adopter's choice.

## Decision Outcome

The decision is met when the fixture OPA bundle loads into OPA 1.23.0, a sample
rule reads the data and the revision, and a signed OPA bundle verifies with
`opa` using the matching key.

Mitigations:

- The verified OPA version is recorded here and in the loader's reference
  page, and is changed on purpose.
- The structured-file hash is tested against an OPA bundle signed by `opa sign`.

## Related Decisions

- [ADR-001: Seven Versioned Interfaces Lead the Build](ADR-001-seven-versioned-interfaces.md) - the loader contract this loader follows.

## Links

- [OPA bundles, Open Policy Agent documentation](https://www.openpolicyagent.org/docs/management-bundles) - read 2026-12-12.
- [OPA bundle manifest JSON Schema](https://openpolicyagent.org/schemas/bundle/v1/manifest.schema.json) - named by the documentation.

## More Information

- **Date:** 2026-12-12
- **Source:** The OPA bundle documentation, read 2026-12-12; `opa version` on this machine, 1.23.0.
- **Related ADRs:** 001

## Audit

### 2026-12-12

**Status:** Pending

**Findings:**

| Finding | Files | Lines | Assessment |
|---------|-------|-------|------------|
| Documentation page shows no OPA version | - | - | format verified against local OPA 1.23.0 |
| Second half of the page read through a summary | - | - | confirmed: `crates/mif-release-loader-opa/tests/opa.rs` shows OPA 1.23.0 accepts the loader's HS256 signature, rejects a wrong key, and that `opa sign` gives the same file hashes |
| Loader built | crates/mif-release-loader-opa | - | done; passes the loader kit. HS256 only; the key id is not enforced by OPA's command line |

**Summary:** The manifest and signing format are settled by reading. The
loader's tests confirm them against the local binary.

**Action Required:** None. The loader's OPA bundle and signing tests pass. Asymmetric signing is later work, recorded in decision 012.

### 2026-12-24

**Status:** Pending

**Findings:**

| Finding | Files | Lines | Assessment |
|---------|-------|-------|------------|
| Terminology: an Open Policy Agent bundle is now always written "OPA bundle". The record moved from `docs/decisions/0007-*.md` to this file, references to other records took their three-digit numbers, and blank lines were added around lists. The owner approved the terminology and spacing changes on 2026-12-24 | `docs/adr/ADR-007-opa-bundle-format.md` | - | wording and layout only |

**Summary:** The decision is unchanged. Only the record's wording, name, and layout changed, to follow the organization's style guide. The status is carried over from the entry of 2026-12-12.

**Action Required:** None.
