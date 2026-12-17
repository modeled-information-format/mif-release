# mif-release

`mif-release` turns a vault of typed Modeled Information Format (MIF) records
into numbered, immutable, verifiable releases, and carries each release to the
systems that consume it.

It is independent of any one vault. What to release, and how to shape each
output, is declared in a profile. The first profile covers the
`business-capability` and `constraint` entity types of the
`enterprise-architecture` ontology.

> **Status: version 0.4.0, released on 2026-12-16.** Every command works on
> the invented fixture: `check`, `diff`, `build`, `verify`, `load`, and
> `describe`, with seven outputs and four loaders. The release holds a Linux
> x86-64 binary, its checksums, and a CycloneDX bill of materials, and the
> binary's attestation verifies; see
> [Verifying a release of the tool](#verifying-a-release-of-the-tool). Version 0.2.0 has
> built and verified a release from a real vault, on one machine, from a
> clean clone: `check` passed, `verify` passed on all seven outputs, and a
> second build of the same commit was byte for byte the same. That release
> was not attested or published. Not yet done: the reusable workflow a vault
> calls to release itself has not run on GitHub, and the Amazon Bedrock
> knowledge base loader has not been run against a real knowledge base.

## How it works

1. **Select** the records the profile names.
2. **Validate** them against the source contract.
3. **Build** a release: a directory with a fixed layout and a manifest.
4. **Verify** it: layout, checksums, schemas, and a lossless round trip.
5. **Publish** it, attested, as release assets.
6. **Load** it into each consumer through a loader.

Data flows one way, from the source to each consumer. A loader never deletes
in its target. Consumers match on a record's permanent key, the document `id`,
and treat its code as a notation.

## The seven interfaces

The build is led by its interfaces. Each has a schema, a reference page, a
version of its own, and tests that fail when the code and the schema disagree.

| Interface | Version | Reference |
|---|---|---|
| Source contract | 0.2.0 | [docs/reference/source-contract.md](docs/reference/source-contract.md) |
| Profile | 0.1.0 | [docs/reference/profile.md](docs/reference/profile.md) |
| Release format | 0.2.0 | [docs/reference/release-format.md](docs/reference/release-format.md) |
| Output contract | 0.1.0 | [docs/reference/output-contract.md](docs/reference/output-contract.md) |
| Loader contract | 0.1.0 | [docs/reference/loader-contract.md](docs/reference/loader-contract.md) |
| Consumer registry | 0.1.0 | [docs/reference/consumer-registry.md](docs/reference/consumer-registry.md) |
| Command line | 0.2.0 | [docs/reference/command-line.md](docs/reference/command-line.md) |

The schemas are in `crates/mif-release-core/schemas/`, indexed by
`interfaces.json`.

## Workspace

| Crate | Holds |
|---|---|
| `mif-release-core` | The profile model, record selection, the release model, the manifest, change classification, and version rules |
| `mif-release-emit` | The output contract, the registry of outputs, the output conformance kit, and one module for each output |
| `mif-release-loader` | The loader contract, the plan, result, and drift documents, and the conformance kit |
| `mif-release-loader-opa` | The Open Policy Agent bundle loader |
| `mif-release-loader-site` | The static site and Confluence body loader |
| `mif-release-loader-kb` | The Amazon Bedrock knowledge base loader |
| `mif-release-loader-retrieval-index` | The `mif-retrieval` index loader |
| `mif-release-cli` | The `mif-release` binary |

The crates are built on the [`mif-rs`](https://github.com/modeled-information-format/mif-rs)
crates: `mif-core`, `mif-frontmatter`, `mif-ontology`, `mif-schema`, and
`mif-problem`. Document parsing, projection, and validation are never
reimplemented here.

## Develop

```bash
just check        # format, lints, tests, documentation build, dependency checks, content scan
just conformance  # the interface conformance tests, by interface
```

Some tests check an output with an outside tool: `xmllint` with the ArchiMate
exchange schema (`just fetch-xsd` fetches it into `target/`), `opa`, and
`pyshacl` or `uvx` to run it. A test fails when its tool is missing. Set
`MIF_RELEASE_ALLOW_MISSING_TOOLS=1` to pass those tests without the tool.

To add an output, follow [Add an output](docs/how-to/add-an-output.md). To
write a loader, follow [Write a loader](docs/how-to/write-a-loader.md).
`bash scripts/demo.sh` runs every command on the fixture.

The fixture vault in `fixtures/vault/` is invented. Nothing from a real vault
may enter this repository; `just scan` is the gate for that.

## Documentation

See [docs/README.md](docs/README.md). Decisions are recorded in
[docs/decisions/](docs/decisions/).

## Verifying a release of the tool

See [SECURITY.md](SECURITY.md).

## License

MIT. See [LICENSE](LICENSE).
