---
title: "Knowledge Metadata May Be Derived to Fit the List Limit"
description: "The knowledge output accepts derived metadata fields, so that a list longer than the 10 items Amazon Bedrock allows is carried as a roll-up to ancestors at a named level and as a count, and the limit itself stays."
type: adr
category: architecture
tags:
  - adr
  - knowledge-output
  - amazon-bedrock
  - profile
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
  - ADR-008-amazon-bedrock-knowledge-base-ingestion.md
  - ADR-011-check-and-verify-scope.md
---

# ADR-014: Knowledge Metadata May Be Derived to Fit the List Limit

## Status

Accepted

## Context

### Background and Problem Statement

A metadata attribute of an Amazon Bedrock knowledge base document that holds a list may hold 1 to 10 strings ([ADR-008](ADR-008-amazon-bedrock-knowledge-base-ingestion.md) names the source pages). The knowledge output therefore refuses a list of more than 10 items, with a problem that names the record and the attribute.

Knowledge output 0.1.0 carries a field as the release holds it. The field `bound`, the permanent keys of the records a rule binds, is as long as the rule is wide. The first release built from a real MIF bundle had rules that bind more than 10 records, so `bound` could not be carried, and a reader of the knowledge base could not filter rules by what they bind.

A filter is also written by a person or an agent who knows a record by its notation, and the fields that refer to other records (`parent`, `successors`, `bound`) hold permanent keys.

### Current Limitations

- A list field that can pass 10 items cannot be a metadata attribute at all, though most records are under the limit.
- A reference is carried as a permanent key, which a filter's author does not know.
- An attribute that holds one value for each statement of a record repeats values, and uses the list for less than it could say.

## Decision Drivers

### Primary Decision Drivers

1. **A filter still works for wide rules.** A rule that binds many records must be findable by what it binds.
2. **The service's limit is not worked around.** A metadata file that the service would refuse must not be released.
3. **A release is reproducible.** Two builds of one commit are byte for byte the same.

### Secondary Decision Drivers

1. **Existing profiles and releases do not change.** A profile written for 0.1.0 gives the output it gave.
2. **The profile says what is derived.** Nothing is derived that the profile did not ask for, and the profile schema can check the request.
3. **The profile drives, not the tool.** The owner's requirement: the derivation "must not be driven by the mif-release tool directly but by the profile.yaml", or the tool is of no use beyond one model.

## Considered Options

### Option 1: Derived fields, with a roll-up to ancestors at a named level and a count (chosen)

**Description**: A metadata entry in the profile is a field name, as before, or a derived field: an object with the attribute's `name` and one of five keys. `notationOf` writes a reference as notations. `ancestorAt` writes the notation of the record's ancestor at a level of its hierarchy. `rollUp` with `to` writes the ancestors, at that level, of the records a relationship from this record ends at. `countOf` writes the number of those relationships. `distinctOf` writes the distinct values of a list attribute. A derived list holds each value once and is sorted. Every limit applies to a derived value as to any other.

**Technical Characteristics**:

- A level is the depth in the hierarchy the profile declares with `parent`: 1 is a record with no parent.
- The full list stays in the tables output, the graph output, and wherever the record's own text states it.
- A roll-up can still pass 10 values, when a rule binds records under more than 10 ancestors at the level. That fails `check`.

**Advantages**:

- A wide rule is found by a filter on the part of the model it binds, and its width is a number that can be compared.
- A profile chooses the level, so the list's length is bounded by the model's shape at that level and not by a rule's width.
- The output for an existing profile is unchanged.

**Disadvantages**:

- A filter on a rolled-up list finds rules that bind something under the ancestor, not rules that bind one given record.
- A model with more than 10 records at the chosen level can have a rule the roll-up cannot carry.

**Risk Assessment**:

- **Technical Risk**: Low. Each derivation reads the release model the other outputs read.
- **Schedule Risk**: Low.
- **Ecosystem Risk**: Medium. No filter has been run against a real knowledge base, so how a string list filters there is taken from the service's documents.

### Option 2: Split a long list across numbered attributes

**Description**: A list of more than 10 items is written as `bound_1`, `bound_2`, and so on, each of at most 10 items.

**Technical Characteristics**:

- A document may carry at most 50 attributes; a wide rule uses several of them.
- A filter for one record is an OR across every numbered attribute.

**Advantages**:

- Every item is carried, and a filter can match one record exactly.

**Disadvantages**:

- A filter's author must know how many numbered attributes the widest record has.
- The attribute set differs from record to record.
- The items are permanent keys or notations of single records, which is a finer filter than a reader of a knowledge base is likely to write.

**Risk Assessment**:

- **Technical Risk**: Medium. The number of attributes grows with the data.
- **Schedule Risk**: Low.
- **Ecosystem Risk**: Medium. The same untested filter behavior, across more attributes.

### Option 3: Leave long lists to the document text

**Description**: No change. A profile leaves a list that can pass 10 items out of its metadata.

**Technical Characteristics**:

- This is knowledge output 0.1.0.

**Advantages**:

- Nothing to build.

**Disadvantages**:

- Rules cannot be filtered by what they bind, which is the question most often put to a set of rules.

**Risk Assessment**:

- **Technical Risk**: Low.
- **Schedule Risk**: Low.
- **Ecosystem Risk**: Low.

## Decision

The knowledge output accepts derived metadata fields, as Option 1 describes and as [the knowledge output's page](../reference/outputs/knowledge.md) defines them. The limit of 10 items stays, and a derived list over it fails `check` with a problem that names the output, the record, and the attribute.

The knowledge output moves from 0.1.0 to 0.1.1. A profile written for 0.1.0 is valid for 0.1.1 and gives the same files. An output's version says the shape of what it writes ([output contract](../reference/output-contract.md)), and that shape did not change: a metadata file is still one object of attributes whose values are strings, numbers, booleans, and lists of strings. Below 1.0 a rise in an output's minor number is reported as `output-reshaped`, a breaking change, in the next release of every MIF bundle ([version rules](../reference/version-rules.md)). That would be untrue here, so the number that rises is the patch number.

The output contract, the profile interface, and the release format do not change: the option is part of the mapping schema the output declares. A MIF bundle whose profile starts to use a derived field adds attributes to its metadata files; the change list does not report a profile's choice of metadata, as it did not before.

### Design rule

The tool holds operators. The profile holds everything else.

- The knowledge output's code and its defaults name no entity type, no attribute, no relationship type, no attribute name, no level, and no list of attributes. With no `metadata` in a profile, a metadata file holds the six built-in attributes and nothing more.
- A profile declares which entity type carries which fields, each field's name, the operator that derives it, and the operator's arguments: which relationship type, which level, which list attribute, and whether a reference is written as a permanent key (a plain field) or a notation (`notationOf`).
- A MIF bundle with another ontology and another hierarchy gets the same kinds of derived field by writing a profile. It needs no change to the tool.
- The only limits in the tool are the ones the target documents: 10 items in a list, 2048 characters in a string, 50 attributes in a document, and 10240 bytes in a metadata file.
- A profile with no derived field gives the bytes it gave before.

Two fixtures hold the tool to this. The first releases capabilities and constraints, two levels deep, rolled up to level 1. The second, `fixtures/vault-tool-lending`, releases tool classes and lending rules under another ontology, three levels deep, rolled up to level 2, with other names for the parent, the relationship, and every attribute. A test reads the output's source and fails if it holds a name that either profile declares.

## Consequences

### Positive

- A rule's bindings are carried as the part of the model they fall in and as a count.
- A reference can be carried as a notation.
- A profile for 0.1.0 needs no change.

### Negative

- A roll-up answers a coarser question than the full list.
- A rule that binds records under more than 10 ancestors at the chosen level fails `check`. The profile must then choose another level or leave the attribute out, until a form for "binds the whole model" is decided.

### Neutral

- The loaders do not change. They carry whatever attributes a metadata file holds.

## Decision Outcome

Met when the fixture profile uses each of the five derived fields, two builds of the fixture give identical files, a record that binds records under 11 ancestors at the level fails with a problem that names it and the attribute, and `diff` of the fixture release against the one before reports no breaking change.

Not settled here: no knowledge base has been loaded, so no filter has been run against Amazon Bedrock. That is the measure [ADR-008](ADR-008-amazon-bedrock-knowledge-base-ingestion.md) sets before version 1.0.

## Related Decisions

- [ADR-001](ADR-001-seven-versioned-interfaces.md) - an output's options are defined in its schema and page before its code.
- [ADR-008](ADR-008-amazon-bedrock-knowledge-base-ingestion.md) - the limits of a metadata attribute and their sources.
- [ADR-011](ADR-011-check-and-verify-scope.md) - `check` tries a MIF bundle against every output, so a limit fails there.

## Links

- [The knowledge output](../reference/outputs/knowledge.md) - the derived fields, defined.
- [MetadataAttributeValue](https://docs.aws.amazon.com/bedrock/latest/APIReference/API_agent_MetadataAttributeValue.html) - the limit on a string list.

## More Information

- **Date:** 2026-12-12
- **Source:** The owner's decisions on 2026-12-12: bindings are carried as a roll-up to the top level and a count; the plan for derived fields is approved.
- **Related ADRs:** 001, 008, 011

## Audit

### 2026-12-12

**Status:** Pending

**Findings:**

| Finding | Files | Lines | Assessment |
|---------|-------|-------|------------|
| The mapping schema and the page define each derived field | `crates/mif-release-emit/src/outputs/knowledge.rs`, `docs/reference/outputs/knowledge.md` | - | done with this record |
| The output derives each field, and the fixture profile uses each | `crates/mif-release-emit/src/outputs/knowledge.rs`, `fixtures/vault/release-profile.yaml` | - | done 2026-12-12 |
| A derived list is unique and sorted, and the fixture builds twice to the same bytes | `crates/mif-release-emit/tests/knowledge.rs`, `crates/mif-release-emit/tests/release.rs` | - | done 2026-12-12 |
| A record that binds records under 11 top-level ancestors fails, naming the record and the attribute; one under 10 is carried | `crates/mif-release-emit/tests/knowledge.rs` | - | done 2026-12-12 |
| The fixture history reports no `output-reshaped` change | `crates/mif-release-emit/tests/history.rs` | - | done 2026-12-12 |
| A second fixture over another ontology and hierarchy uses the same five forms, builds twice to the same bytes, and verifies; the output's code names nothing either profile declares | `fixtures/vault-tool-lending/`, `crates/mif-release-emit/tests/second_fixture.rs` | - | done 2026-12-12 |
| A filter on a derived attribute, run against a real knowledge base | - | - | not done; the measure ADR-008 sets before version 1.0 |

**Summary:** The interface was merged before the code, as ADR-001 requires, and the code now implements it.

**Action Required:** None beyond the last row.

### 2026-12-24

**Status:** Pending

**Findings:**

| Finding | Files | Lines | Assessment |
|---------|-------|-------|------------|
| Terminology: "vault" became "MIF bundle". The record moved from `docs/decisions/0014-*.md` to this file, references to other records took their three-digit numbers, and blank lines were added around lists. The owner approved the terminology and spacing changes on 2026-12-24 | `docs/adr/ADR-014-derived-knowledge-metadata.md` | - | wording and layout only |

**Summary:** The decision is unchanged. Only the record's wording, name, and layout changed, to follow the organization's style guide. The status is carried over from the entry of 2026-12-12.

**Action Required:** None.
