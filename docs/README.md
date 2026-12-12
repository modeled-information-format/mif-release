---
diataxis_type: reference
title: Documentation index
description: Index of the mif-release documentation, by Diátaxis type.
---

# mif-release documentation

Organized by [Diátaxis](https://diataxis.fr/) type. Pages marked "to come" are
written in the build stage that implements what they describe.

## Reference

| Page | Summary |
|---|---|
| [Source contract](reference/source-contract.md) | What a vault must provide to be released |
| [Profile](reference/profile.md) | The `release-profile.yaml` file |
| [Release format](reference/release-format.md) | The release directory, the manifest, the change list, the kinds of change, and the version rules |
| [Output contract](reference/output-contract.md) | What every output declares and the rules it follows |
| [Loader contract](reference/loader-contract.md) | The four verbs, their documents, the rules, and the process protocol |
| [Consumer registry](reference/consumer-registry.md) | The `consumers.yaml` file |
| [Command line](reference/command-line.md) | Commands, options, output, and exit codes |
| [Example documents](reference/examples/) | One valid example of each document, checked in every test run |
| [Quality gates and workflows](reference/gates.md) | The attested pipeline's workflows, as the template ships them |
| [graph](reference/outputs/graph.md), [tables](reference/outputs/tables.md), [vocab](reference/outputs/vocab.md), [archimate](reference/outputs/archimate.md), [policy](reference/outputs/policy.md), [knowledge](reference/outputs/knowledge.md), [schema](reference/outputs/schema.md) | One page for each output |
| [tables](reference/loaders/tables.md), [opa](reference/loaders/opa.md), [site](reference/loaders/site.md), [kb](reference/loaders/kb.md) | One page for each loader |

## How-to

| Page | Summary |
|---|---|
| [Add an output](how-to/add-an-output.md) | Add a new output form by copying the template module |
| [Write a loader](how-to/write-a-loader.md) | Write a loader and hold it to the contract with the conformance kit |

To come: choose between an output and a loader;
adopt `mif-release` in a vault; write a profile for another ontology; verify a
release as a consumer.

## Explanation

| Page | Summary |
|---|---|
| [The attested pipeline model](explanation/attested-pipeline.md) | The build, attest, verify, publish invariant the tool's own releases follow |

To come: why one master and one direction; permanent key and notation; how
change levels are decided.

## Tutorial

To come: build and verify a first release from the fixture vault.

## Decisions

Each is a Structured MADR record in [decisions/](decisions/).

| Record | Status |
|---|---|
| [0001 Seven versioned interfaces](decisions/0001-seven-versioned-interfaces.md) | Accepted |
| [0002 Consume mif-rs from crates.io](decisions/0002-consume-mif-rs-from-crates-io.md) | Accepted |
| [0003 Projection and ontology interfaces of mif-rs](decisions/0003-projection-and-ontology-apis.md) | Proposed |
| [0004 MIT license](decisions/0004-mit-license.md) | Accepted |
| [0005 ArchiMate exchange schema 3.1](decisions/0005-archimate-exchange-schema-3-1.md) | Accepted |
| [0006 Template and automation identities](decisions/0006-template-and-automation-identities.md) | Accepted |
| [0007 Open Policy Agent bundle format](decisions/0007-opa-bundle-format.md) | Accepted |
| [0008 Amazon Bedrock knowledge base ingestion](decisions/0008-amazon-bedrock-knowledge-base-ingestion.md) | Proposed |

The repository was instantiated from the organization's release template; see
[instance.md](instance.md).
