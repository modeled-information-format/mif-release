<p align="center">
  <img src=".github/social-preview.png" width="860"
       alt="mif-release, verifiable releases of typed MIF records. The chevron-M mark and
            wordmark on a dark field, the promise Numbered. Immutable. Verifiable., and its
            five working commands (check, diff, build, verify, load) as machine-cyan and
            human-amber chips.">
</p>

# mif-release

<!-- Badges -->
[![Rust](https://github.com/modeled-information-format/mif-release/actions/workflows/rust.yml/badge.svg)](https://github.com/modeled-information-format/mif-release/actions/workflows/rust.yml)
[![CI](https://github.com/modeled-information-format/mif-release/actions/workflows/ci.yml/badge.svg)](https://github.com/modeled-information-format/mif-release/actions/workflows/ci.yml)
[![Quality gates](https://github.com/modeled-information-format/mif-release/actions/workflows/quality-gates.yml/badge.svg)](https://github.com/modeled-information-format/mif-release/actions/workflows/quality-gates.yml)
[![Docs](https://github.com/modeled-information-format/mif-release/actions/workflows/deploy.yml/badge.svg)](https://modeled-information-format.github.io/mif-release/)
[![Release](https://img.shields.io/github/v/release/modeled-information-format/mif-release)](https://github.com/modeled-information-format/mif-release/releases/latest)
[![Rust Version](https://img.shields.io/badge/rust-1.95%2B-dea584?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![License](https://img.shields.io/badge/license-MIT-green)](https://github.com/modeled-information-format/mif-release/blob/main/LICENSE)
[![Dependabot](https://img.shields.io/badge/dependabot-enabled-025e8c?logo=dependabot)](https://docs.github.com/en/code-security/dependabot)

`mif-release` turns a [Modeled Information Format (MIF)](https://mif-spec.dev) bundle
of typed records into numbered, immutable, verifiable releases, and carries each release to the
systems that consume it.

It is independent of any one MIF bundle. What to release, and how to shape each
output, is declared in a profile. The first profile covers the
`business-capability` and `constraint` entity types of the
`enterprise-architecture` ontology.

**Documentation:** <https://modeled-information-format.github.io/mif-release/>

## Status

The latest release is [0.4.0](https://github.com/modeled-information-format/mif-release/releases/tag/v0.4.0),
of 2026-12-16. [CHANGELOG.md](CHANGELOG.md) lists what each release changed.

- **What works.** Every command works on the invented fixture: `check`,
  `diff`, `build`, `verify`, `load`, and `describe`, with seven outputs and
  four loaders.
- **What a release holds.** A Linux x86-64 binary, its checksums, and a
  CycloneDX bill of materials. The binary's attestation verifies; see
  [Verifying a release of the tool](#verifying-a-release-of-the-tool).
- **On a real MIF bundle.** Version 0.2.0 has built and verified a release from a
  real MIF bundle, on one machine, from a clean clone: `check` passed, `verify`
  passed on all seven outputs, and a second build of the same commit was byte
  for byte the same. That release was not attested or published.
- **On `main`, not yet released.** A fifth loader, `retrieval-index`, and
  version 0.2.0 of the `graph` output, which gives the source path of each
  record.
- **Not yet done.** The reusable workflow a MIF bundle calls to release itself has
  not run on GitHub, and the Amazon Bedrock knowledge base loader has not been
  run against a real knowledge base.

## Install

On Linux x86-64, download a release, check its attestation, and unpack it:

```bash
gh release download v0.4.0 --repo modeled-information-format/mif-release \
  --pattern 'mif-release-0.4.0.tar.gz' --dir tool
gh attestation verify tool/mif-release-0.4.0.tar.gz \
  --repo modeled-information-format/mif-release
tar -xzf tool/mif-release-0.4.0.tar.gz -C tool
tool/mif-release --version
```

On any other platform, build it from a checkout. This needs Rust 1.95 or
later:

```bash
git clone https://github.com/modeled-information-format/mif-release
cd mif-release
cargo build --release --locked -p mif-release-cli
target/release/mif-release --version
```

The crates are not published on crates.io.

## Run

In a MIF bundle that holds a `release-profile.yaml`:

```bash
mif-release check                                     # the profile, the registry, and every selected record
mif-release diff                                      # what changed, and the lowest version the next release may take
mif-release build --version 0.1.0 --out release       # write the release directory
mif-release verify release                            # layout, checksums, schemas, and a lossless round trip
mif-release load tables plan --release release --config tables.yaml
mif-release describe                                  # interface versions, outputs, and loaders of this build
```

[Build and verify a first release](docs/tutorials/first-release.md) walks
through each command on the fixture MIF bundle.
[Adopt mif-release in a MIF bundle](docs/how-to/adopt-in-a-bundle.md) takes a MIF bundle
of your own to its first published release, and the
[command line reference](docs/reference/command-line.md) lists every option.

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
| Command line | 0.3.0 | [docs/reference/command-line.md](docs/reference/command-line.md) |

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

The fixture MIF bundle in `fixtures/vault/` is invented. Nothing from a real MIF bundle
may enter this repository; `just scan` is the gate for that.

## Documentation

The documentation site is <https://modeled-information-format.github.io/mif-release/>.
It is built from [docs/](docs/README.md), which follows
[Diátaxis](https://diataxis.fr/): a tutorial, how-to guides, reference, and
explanation. Decisions are recorded in [docs/adr/](docs/adr/) as
[Structured MADR](https://smadr.dev/) records. The site itself is in `site/`;
[CONTRIBUTING.md](CONTRIBUTING.md) says how to build it.

## Verifying a release of the tool

Every release archive carries a build provenance attestation and a CycloneDX
bill of materials, and a signed verdict for each gate that ran on it:

```bash
gh attestation verify mif-release-0.4.0.tar.gz \
  --repo modeled-information-format/mif-release
```

[SECURITY.md](SECURITY.md) gives the command for each attestation and says
what each one proves.

## The MIF ecosystem

| | |
|---|---|
| [MIF specification](https://mif-spec.dev) | The normative specification and the JSON Schemas |
| [modeled-information-format](https://modeled-information-format.github.io/) | The organization's home, with the [ecosystem documentation](https://modeled-information-format.github.io/docs/) |
| [`mif-rs`](https://modeled-information-format.github.io/mif-rs/) | The Rust implementation of MIF that this tool is built on |
| [`mif-retrieval`](https://modeled-information-format.github.io/mif-retrieval/) | Retrieval over MIF documents; the `retrieval-index` loader brings its index up to date with a release |
| [Ontology corpus](https://modeled-information-format.github.io/ontologies/) | The ontologies a MIF bundle's records are typed by |

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). To report a vulnerability, follow
[SECURITY.md](SECURITY.md).

## License

MIT. See [LICENSE](LICENSE).
