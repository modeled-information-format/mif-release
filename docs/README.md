---
diataxis_type: reference
title: Documentation index
description: Index of the mif-release documentation, by Diátaxis type.
---

# mif-release documentation

Organized by [Diátaxis](https://diataxis.fr/) type. The same pages are served
as a site at <https://modeled-information-format.github.io/mif-release/>.

## Reference

| Page | Summary |
|---|---|
| [Source contract](reference/source-contract.md) | What a MIF bundle must provide to be released |
| [Profile](reference/profile.md) | The `release-profile.yaml` file |
| [Release format](reference/release-format.md) | The release directory, the manifest, the change list, the kinds of change, and the version rules |
| [Output contract](reference/output-contract.md) | What every output declares and the rules it follows |
| [Loader contract](reference/loader-contract.md) | The four verbs, their documents, the rules, and the process protocol |
| [Consumer registry](reference/consumer-registry.md) | The `consumers.yaml` file |
| [Command line](reference/command-line.md) | Commands, options, output, and exit codes |
| [Version rules](reference/version-rules.md) | Every kind of change, its level, the next version, and the refusals |
| [Exit codes](reference/exit-codes.md) | Every exit code, by command, with the problem that carries it |
| [Example documents](reference/examples/) | One valid example of each document, checked in every test run |
| [Quality gates and workflows](reference/gates.md) | The workflows of the tool's own attested pipeline |
| [graph](reference/outputs/graph.md), [tables](reference/outputs/tables.md), [vocab](reference/outputs/vocab.md), [archimate](reference/outputs/archimate.md), [policy](reference/outputs/policy.md), [knowledge](reference/outputs/knowledge.md), [schema](reference/outputs/schema.md) | One page for each output |
| [tables](reference/loaders/tables.md), [opa](reference/loaders/opa.md), [site](reference/loaders/site.md), [kb](reference/loaders/kb.md), [retrieval-index](reference/loaders/retrieval-index.md) | One page for each loader |

## How-to

| Page | Summary |
|---|---|
| [Add an output](how-to/add-an-output.md) | Add a new output form by copying the template module |
| [Write a loader](how-to/write-a-loader.md) | Write a loader and hold it to the contract with the conformance kit |
| [Choose an output or a loader](how-to/choose-an-output-or-a-loader.md) | Decide which of the two a new need calls for |
| [Adopt mif-release in a MIF bundle](how-to/adopt-in-a-bundle.md) | Release a MIF bundle: the profile, the registry, the commands, and the workflow |
| [Write a profile](how-to/write-a-profile.md) | Write a profile for another ontology |
| [Verify a release](how-to/verify-a-release.md) | Check a release you received, as a consumer |
| [Run the guide checks](how-to/run-the-guide-checks.md) | Repeat the fresh-session check of the two guides |

## Explanation

| Page | Summary |
|---|---|
| [The attested pipeline model](explanation/attested-pipeline.md) | The build, attest, verify, publish invariant the tool's own releases follow |
| [One master, one direction](explanation/one-master-one-direction.md) | Why the MIF bundle is the only master and nothing flows back |
| [Permanent key and notation](explanation/permanent-key-and-notation.md) | Why consumers match on the key and the notation is a label |
| [How change levels are decided](explanation/how-change-levels-are-decided.md) | How two releases become a level and a version |

## Tutorial

| Page | Summary |
|---|---|
| [A first release](tutorials/first-release.md) | Build and verify a first release from the fixture MIF bundle |

## Decisions

Each is a Structured MADR record in [adr/](adr/).

| Record | Status |
|---|---|
| [ADR-001 Seven versioned interfaces](adr/ADR-001-seven-versioned-interfaces.md) | Accepted |
| [ADR-002 Consume mif-rs from crates.io](adr/ADR-002-consume-mif-rs-from-crates-io.md) | Accepted |
| [ADR-003 Projection and ontology interfaces of mif-rs](adr/ADR-003-projection-and-ontology-apis.md) | Accepted |
| [ADR-004 MIT license](adr/ADR-004-mit-license.md) | Accepted |
| [ADR-005 ArchiMate exchange schema 3.1](adr/ADR-005-archimate-exchange-schema-3-1.md) | Accepted |
| [ADR-006 Template and automation identities](adr/ADR-006-template-and-automation-identities.md) | Accepted |
| [ADR-007 Open Policy Agent bundle format](adr/ADR-007-opa-bundle-format.md) | Accepted |
| [ADR-008 Amazon Bedrock knowledge base ingestion](adr/ADR-008-amazon-bedrock-knowledge-base-ingestion.md) | Accepted |
| [ADR-009 A release carries an index; adding an output changes no interface version](adr/ADR-009-release-index-and-output-independence.md) | Accepted |
| [ADR-010 Change classification rules](adr/ADR-010-change-classification-rules.md) | Accepted |
| [ADR-011 What check and verify each establish](adr/ADR-011-check-and-verify-scope.md) | Accepted |
| [ADR-012 Loader stage choices](adr/ADR-012-loader-stage-choices.md) | Accepted |
| [ADR-013 A record's ontology pin may say latest](adr/ADR-013-ontology-pin-latest.md) | Accepted |
| [ADR-014 Knowledge metadata may be derived to fit the list limit](adr/ADR-014-derived-knowledge-metadata.md) | Accepted |
| [ADR-015 User defaults in the XDG configuration folder](adr/ADR-015-user-defaults-xdg.md) | Accepted |
| [ADR-016 A build reads the commit](adr/ADR-016-build-reads-the-commit.md) | Accepted |

## Project

| Page | Summary |
|---|---|
| [Changelog](../CHANGELOG.md) | What each release of the tool changed |
| [Contributing](../CONTRIBUTING.md) | How to set up, what to run, and how to build the site |
| [Security](../SECURITY.md) | How to report a vulnerability and how to verify a release of the tool |
| [Where the repository came from](instance.md) | The organization's release template and what it supplied |
