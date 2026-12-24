---
diataxis_type: how-to
title: Choose an output or a loader
description: Decide whether what a consumer needs from a release is one more output, a loader, or both.
---

# Choose an output or a loader

A consumer needs something from a release that the release does not give it
yet. This page decides whether to add an output, write a loader, or do both.

## The two things

| | Output | Loader |
|---|---|---|
| What it is | One more form of the release, as files inside the release | Code that carries a verified release into a system |
| Where the result is | A directory of the release, named after the output | The target: a directory, a registry, or a system with an interface |
| Same input, same bytes | Always | Not required of the target; a second `apply` of the same release changes nothing |
| Checked by | `mif-release verify`, on every copy of the release | `plan` before a change and `drift` after it |
| Target | None | One, named in a configuration file the adopter writes |
| Credentials | None | From the environment at run time, when the target needs them |
| Network calls | None | Allowed |
| Verbs | None; it runs inside `build` | `describe`, `plan`, `apply`, `drift` |
| Deletes | Not applicable; each release is written whole | Never. It creates, updates, and retires |
| Contract | [Output contract](../reference/output-contract.md) | [Loader contract](../reference/loader-contract.md) |

## Decide

1. Write down what the consumer needs, in one sentence.

2. Answer these questions about it.

   | Question | If yes |
   |---|---|
   | Could the consumer be handed a file and need nothing else? | Output |
   | Should every holder of the release get the same bytes and be able to check them offline? | Output |
   | Is there a place that has to end up holding the records, and that keeps them between releases? | Loader |
   | Does it need a network call, an address, or a credential? | Loader |
   | Does someone need to ask "what would change?" before a change, or "is the target still what we sent?" after it? | Loader |

   One "yes" in the loader rows makes it a loader. Something that needs a
   network call is never an output.

3. Compare with these cases.

   | The consumer needs | Choose | Why |
   |---|---|---|
   | The records as a spreadsheet file | Output | A file is all it needs. The `tables` output is this. |
   | The model in the file format a modelling tool imports | Output | The tool's user imports the file. The `archimate` output is this. |
   | A schema to validate what it reads from a release | Output | It is a form of the release itself. The `schema` output is this. |
   | The records in a database it queries | Loader | The database is a target that keeps rows between releases. |
   | The policy data served to a policy engine as an OPA bundle | Both | The `policy` output shapes the data; the `opa` loader wraps it into an OPA bundle and records the version. |
   | The records in an Amazon Bedrock knowledge base | Both | The `knowledge` output shapes one document for each record; the `kb` loader ingests them. |
   | The records in an index to search on one machine | Both | The `graph` output carries every record whole; the `retrieval-index` loader indexes them. |
   | Pages on a wiki | Loader | The wiki is a target. The `site` loader writes the page bodies and leaves posting to whoever holds the credentials. |
   | A message to a channel when a release is published | Neither | It carries no records. Do it in the workflow that publishes the release. |

4. Check that the choice is not already built. This lists every output and
   loader in the build:

   ```bash
   mif-release describe --format pretty
   ```

   ```text
   mif-release 0.1.0
   ...
   outputs:
     graph 0.1.0: The JSON-LD projection of every record, in one file, for a reader that wants the whole model with every attribute.
     tables 0.1.0: One flat table for each entity type and one for the relationships, for spreadsheets, reports, and systems that load rows.
     ...
   loaders:
     tables
     opa
     site
     kb
   ```

   A loader states what it reads and which environment variables it takes:

   ```bash
   mif-release load kb describe --format pretty
   ```

   ```text
   loader kb 0.1.0: Ingests one document for each record of a release into a Custom data source of an Amazon Bedrock managed knowledge base, by direct ingestion.
   reads: knowledge
   records the release version in: The release metadata attribute of every document
     environment AWS_ACCESS_KEY_ID, secret: The access key the aws command signs requests with, when no profile or role supplies one.
     ...
   ```

## When both are needed

Split the work at the point where the network starts.

1. Put everything that can be decided from the release alone into an
   output: which records, which attributes, the shape of each file, the
   limits of the target's format. It is then deterministic, it is checked by
   `verify`, and a consumer who has no loader can still use the files.

2. Write the loader so that it reads that output and adds only what needs
   the target: finding what the target holds, sending what differs, recording
   the release version, and reporting drift. The loader lists the output
   under `reads` in its description.

3. Add the output first and release it. Then write the loader against a
   release that holds it.

The `knowledge` output and the `kb` loader are divided this way. The output
writes one document and one metadata file for each record and holds them to
the size limits of an Amazon Bedrock knowledge base. The loader sends those
bytes unchanged. An adopter who does not want the loader can copy the same
directory to an Amazon S3 bucket that the knowledge base reads; see
[the kb loader](../reference/loaders/kb.md#the-amazon-s3-route).

A loader does not always need an output of its own. The `site` loader reads
only `index.json` and `changes.json`, which every release holds.

## Next

- For an output, follow [Add an output](add-an-output.md).
- For a loader, follow [Write a loader](write-a-loader.md).
- Register the consumer in `consumers.yaml`, with the outputs it `reads` and
  the `loader` that carries releases to it; see the
  [Consumer registry](../reference/consumer-registry.md).

## Related

- [Output contract](../reference/output-contract.md)
- [Loader contract](../reference/loader-contract.md)
- [Release format](../reference/release-format.md)
- [The knowledge output](../reference/outputs/knowledge.md)
- [The kb loader](../reference/loaders/kb.md)
- [Add an output](add-an-output.md)
- [Write a loader](write-a-loader.md)
