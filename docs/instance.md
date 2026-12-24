# mif-release: where the repository came from

This repository was instantiated with [Copier](https://copier.readthedocs.io/)
from the organization's release template,
[modeled-information-format/mif-repo-template](https://github.com/modeled-information-format/mif-repo-template),
at template commit `a824258`. `.copier-answers.yml` records that.

| Field | Value |
|---|---|
| Project | `mif-release` |
| Owner | `modeled-information-format` |
| Description | Numbered, immutable, verifiable releases of typed MIF records, carried to consuming systems through loaders |

## What came from the template and what did not

| From the template | Written for this project |
|---|---|
| `ci.yml`, `quality-gates.yml`, and the attestation, verification, and publish jobs of `release.yml` | The build step of `release.yml`, which compiles the `mif-release` binary |
| `dast.yml`, kept as an unused example (see [Quality gates and workflows](reference/gates.md)) | `rust.yml`, the Rust gates, which follow `mif-rs` |
| The layout of `SECURITY.md` | `adopter-release.yml`, the workflow a MIF bundle calls |
| | The workspace, the fixture, and every document under `docs/` |

CodeQL scans `actions` and `rust` here; the template scans `actions` only.

## Taking later template changes

Run `copier update` in a worktree, never the primary checkout, and review the
result before merging: it rewrites the template-owned files listed above.
[Decision 006](adr/ADR-006-template-and-automation-identities.md) records
why the repository was made this way.
