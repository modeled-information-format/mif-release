---
title: "Template Instantiation and Automation Identities"
description: "The repository was made with copier copy from mif-repo-template; Rust gates follow mif-rs; of the six organization Apps it needs ci and release, wired only after the owner approves."
type: adr
category: infrastructure
tags:
  - adr
  - template
  - ci
  - release
  - github-apps
status: accepted
created: 2026-12-12
updated: 2026-12-24
author: zircote
project: mif-release
audience:
  - developers
  - maintainers
related:
  - ADR-002-consume-mif-rs-from-crates-io.md
  - ADR-004-mit-license.md
---

# ADR-006: Template Instantiation and Automation Identities

## Status

Accepted. The wiring of identities is pending the owner's approval to
create the repository in the organization.

## Context

### Background and Problem Statement

The build plan asks how the organization's attested release template is
instantiated today, and which of the organization's automation identities a
tool repository needs.

Read on 2026-12-12:

<!-- markdownlint-disable-next-line MD036 -->
**Template**

- `repos/mif-repo-template/docs/how-to/instantiate-with-copier.md`
  recommends `copier copy`, which records `.copier-answers.yml` so that
  `copier update` can apply later template changes.
- The template's own documents still call it
  `attested-pipeline-template`. `gh api` returns 404 for that name. The
  repository in the organization is `mif-repo-template`.
- The template has no tags. Its head is commit `a824258`.
- The template is language-agnostic. Its `release.yml` builds a tarball and
  marks the build step to adapt. Its `ci.yml` has a pin check and a
  workflow check, and no language gates.
- `mif-rs` is the organization's Rust example. Its gates are formatting,
  clippy, tests, documentation build, and `cargo deny`, run by `just check`.
  Its `release.yml` builds each binary for each platform and attests them.

<!-- markdownlint-disable-next-line MD036 -->
**Identities**

- `repos/.github/auth/apps.json` lists six GitHub Apps: `ci`, `catalog`,
  `pages`, `automerge`, `release`, and `issues`. Each has a client id
  variable and a private key secret at the organization level.
- `ci` is used by the reusable Scorecard workflow. The mint is skipped when
  the variable or key is absent.
- `release` is used by the release workflows of several repositories for
  the publish step.
- `pages` is used to compose a repository's site into the organization
  site. A repository that deploys its own Pages site does not need it.
- `mif-rs` uses only `ci`, through Scorecard. Its release publishes with
  the run's own token.
- The onboarding workflow
  (`.claude/workflows/attested-delivery-onboard.js`) does not choose Apps
  in code. Its design step suggests `ci` and `release` for a repository of
  this kind.
- Artifact signing uses the run's own token and OIDC. No App signs.

### Current Limitations

1. **Template name mismatch**: the documented `gh:` path does not resolve.
2. **No Rust in the template**: the build step, the gates, and the binary
   matrix have to be added.
3. **Nothing is wired yet**: the repository exists only on this machine.

## Decision Drivers

### Primary Decision Drivers

1. **Stay on the organization's release architecture**: build, attest,
   verify, then publish, with fail-closed verification.
2. **Least privilege**: use only the identities the workflows need.
3. **Outward steps need the owner's approval**: creating the repository and
   wiring Apps are not done without it.

### Secondary Decision Drivers

1. **Template updates should stay possible**: keep the Copier answers file.
2. **Follow the existing Rust example** instead of inventing gates.

## Considered Options

### Option 1: Copier from mif-repo-template, Rust parts from mif-rs (chosen)

**Description**: Instantiate with `copier copy`. Add the Rust workspace,
gates, and build matrix following `mif-rs`.

**Technical Characteristics**:

- `copier copy --vcs-ref HEAD` from
  `https://github.com/modeled-information-format/mif-repo-template.git`,
  recorded at commit `a824258`.
- `deny.toml`, `clippy.toml`, `rustfmt.toml`, the lint tables, and the
  `just check` recipe follow `mif-rs`.
- Identities: `ci` for Scorecard, `release` for the publish step. `pages`
  only if the site is composed into the organization site.

**Advantages**:

- `copier update` works later.
- The gates match the crates the tool is built on.

**Disadvantages**:

- Template updates and the Rust additions may conflict in `release.yml`.

**Risk Assessment**:

- **Technical Risk**: Low. Both sources are in use in the organization.
- **Schedule Risk**: Low.
- **Ecosystem Risk**: Low.

### Option 2: Copy the mif-rs workflows

**Description**: Start from `mif-rs`'s workflow files.

**Technical Characteristics**:

- No Copier answers file.

**Advantages**:

- Rust is already wired.

**Disadvantages**:

- No template updates.
- Carries workflows this tool does not need, such as container and
  Homebrew publishing.
- The build plan says to create the repository from the template.

**Disqualifying Factor**: The build plan names the template.

**Risk Assessment**:

- **Technical Risk**: Medium. Many workflows to prune.
- **Schedule Risk**: Medium.
- **Ecosystem Risk**: Medium. It diverges from the template over time.

## Decision

The repository is instantiated from `mif-repo-template` with Copier at
commit `a824258`. Its Rust build, gates, and binaries follow `mif-rs`.

Identities, once the owner approves creating the repository:

- **`ci`**: passed to the reusable Scorecard workflow. Optional.
- **`release`**: used for the publish step, by the organization's
  onboarding pattern.
- **`pages`**: only if the documentation site is composed into the
  organization site.
- **Signing**: keyless, through the run's own token and OIDC.

Until then no App is wired, nothing is pushed, and no organization
administration file is touched. A change to `auth/apps.json` to list this
repository as a consumer is prepared as a patch for the owner to apply.

## Consequences

### Positive

1. **Standard pipeline**: the tool's own release is attested the same way
   as the organization's other artifacts.
2. **Updatable**: template fixes can be pulled.

### Negative

1. **Dry-run release not yet shown**: the foundation stage's dry run needs
   GitHub Actions, so it waits for the repository to exist in the
   organization.
2. **Stale names in template documents**: the instantiated documents
   mention `attested-pipeline-template`; `docs/instance.md` here names
   `mif-repo-template`.

### Neutral

1. The template's license file is replaced. See ADR-004.

## Decision Outcome

The decision is met when the workspace passes the `mif-rs` gates locally
and, after the repository is created, a dispatched release run builds,
attests, and verifies without publishing.

Mitigations:

- The template's stale name is reported to the owner as a follow-up in the
  template repository.
- Workflow pins are checked with the organization's pin check and
  `actionlint` before any push.

## Related Decisions

- [ADR-002: Consume mif-rs from crates.io](ADR-002-consume-mif-rs-from-crates-io.md) - the dependency policy adopted with the gates.
- [ADR-004: MIT License](ADR-004-mit-license.md) - the license file that differs from the template.

## Links

- [mif-repo-template](https://github.com/modeled-information-format/mif-repo-template) - the template.
- [Copier](https://copier.readthedocs.io/) - the template engine.

## More Information

- **Date:** 2026-12-12
- **Source:** `repos/mif-repo-template` (README, `copier.yml`, `docs/`), `repos/.github/auth/apps.json`, `repos/mif-rs/.github/workflows/`, and `.claude/workflows/attested-delivery-onboard.js` in the workspace, all read 2026-12-12.
- **Related ADRs:** 002, 004

## Audit

### 2026-12-12

**Status:** Pending

**Findings:**

| Finding | Files | Lines | Assessment |
|---------|-------|-------|------------|
| Instantiated at template commit a824258 | `.copier-answers.yml` | - | confirmed |
| Template documents use a name that returns 404 | `docs/how-to/instantiate-with-copier.md` | - | corrected here on 2026-12-12: `docs/instance.md` names and links `mif-repo-template`. An earlier revision of that page still carried the 404 name. The template's own page is unchanged |
| No App wired | `.github/workflows/` | - | pending the owner's approval |

**Summary:** The template and the identities are settled by reading.
Wiring waits for the repository to be created.

**Action Required:** After approval, wire `ci` and `release`, and run a dispatched release as the dry run.

### 2026-12-24

**Status:** Pending

**Findings:**

| Finding | Files | Lines | Assessment |
|---------|-------|-------|------------|
| The record moved from `docs/decisions/0006-*.md` to this file, references to other records took their three-digit numbers, and blank lines were added around lists. The owner approved the terminology and spacing changes on 2026-12-24 | `docs/adr/ADR-006-template-and-automation-identities.md` | - | wording and layout only |

**Summary:** The decision is unchanged. Only the record's wording, name, and layout changed, to follow the organization's style guide. The status is carried over from the entry of 2026-12-12.

**Action Required:** None.
