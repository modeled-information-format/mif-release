---
diataxis_type: reference
title: The vocab output
description: The hierarchy of a release as a SKOS vocabulary, in JSON-LD and Turtle.
---

# The `vocab` output

Output version: 0.1.0

The hierarchy as a Simple Knowledge Organization System (SKOS) vocabulary,
for catalogues and tools that read controlled vocabularies. Each record is a
concept with its notation and its broader concept.

## Files

| File | Media type | Content |
|---|---|---|
| `vocab/vocabulary.jsonld` | `application/ld+json` | The vocabulary in JSON-LD |
| `vocab/vocabulary.ttl` | `text/turtle` | The same vocabulary in Turtle |

The vocabulary holds one `skos:ConceptScheme` and one `skos:Concept` for
each record of the chosen types. A concept's address is `baseIri` followed by
the record's permanent key; the scheme's is `baseIri` followed by `scheme`.

| Property | Value |
|---|---|
| `skos:prefLabel` | The record's name |
| `skos:notation` | The notation |
| `skos:definition` | The record's `definition` attribute, when its type's contract holds one |
| `skos:inScheme` | The scheme |
| `skos:broader` | The parent's concept |
| `skos:topConceptOf` | The scheme, on a record with no parent |
| `owl:deprecated` | `true` on a retired record |

The scheme carries `dct:title`, `owl:versionInfo`, and one
`skos:hasTopConcept` for each record with no parent.

## Profile section

```yaml
outputs:
  vocab:
    scheme: capabilities
    types: [business-capability]
    baseIri: "https://example.org/capabilities/"
```

| Option | Default | Meaning |
|---|---|---|
| `scheme` | The profile's name | The name of the concept scheme. |
| `types` | Every selected type with a hierarchy | The entity types whose records become concepts. |
| `baseIri` | `urn:mif:` | The address each concept's permanent key is appended to. |

## Release version

`owl:versionInfo` on the concept scheme.

## Check

`verify` applies the constraints of
`crates/mif-release-emit/shapes/vocab.shacl.ttl` to the JSON-LD file: one
scheme that carries the release version; each concept in the scheme with one
label, one notation, and either a broader concept that is in the vocabulary
or the scheme as its top. It also checks that the scheme's top concepts are
the concepts that name it, that no concept is in a cycle of broader
concepts, and that the Turtle file holds every concept.

The test suite runs the shapes file itself with a SHACL engine against the
Turtle file.
