# CLAUDE.md

Guidance for AI coding agents working in this repository.

## What this is

`mif-release`: a Rust workspace (edition 2024, MSRV 1.95) that turns a vault
of typed MIF records into numbered, immutable, verifiable releases and carries
each release to consuming systems through loaders. Read `README.md`, then the
seven interface pages under `docs/reference/`.

## Rules

- **Interfaces first.** No output or loader is written before the schema and
  reference page it implements exist. An interface change updates the schema,
  the page, the interface version in `schemas/interfaces.json`, and the tests
  together.
- **Never reimplement `mif-rs`.** Document parsing, projection, ontology
  resolution, validation, and problem details come from `mif-core`,
  `mif-frontmatter`, `mif-ontology`, `mif-schema`, and `mif-problem`. A change
  needed there is made there and consumed here as a released version.
- **Every output is built from the template under the output contract.** None
  is a special case. Adding one touches four places only.
- **No adopter content.** The fixture is invented. No record, name, count, or
  system detail from a real vault enters this repository. `just scan` gates it.
- **No credentials** in the repository, a profile, a registry file, or any output.
- **Naming.** Write "Amazon Bedrock" in full, never "Bedrock" alone.
- **Never commit to `main`.** Branch, verify, then open a pull request.

## Gates

`just check` runs formatting, clippy (pedantic, nursery, cargo; `-D warnings`),
tests, the documentation build, `cargo deny`, and the content scan. Lints,
`clippy.toml`, `rustfmt.toml`, and `deny.toml` match `mif-rs`; its code rules
apply here (no `unwrap`, `expect`, or `panic!` in library code; no `panic!` in
tests either; doc comments on every public item; `unsafe` forbidden).

## Documentation

Diátaxis: reference, how-to, explanation, tutorial, under `docs/`. Decisions
are Structured MADR records under `docs/decisions/`. Write plainly.
