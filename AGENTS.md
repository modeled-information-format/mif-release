# AGENTS.md

Instructions for AI coding agents working in this repository. `CLAUDE.md`
imports this file, so there is one set of rules.

## What this is

`mif-release`: a Rust workspace (edition 2024, MSRV 1.95) that turns a MIF bundle
of typed records into numbered, immutable, verifiable releases and carries
each release to consuming systems through loaders. Read `README.md`, then the
seven interface pages under `docs/reference/`.

## Layout

| Path | Holds |
|---|---|
| `crates/mif-release-core` | Profile, source reading, change classification, the release model, `check` |
| `crates/mif-release-emit` | The outputs, the output registry, the output conformance kit |
| `crates/mif-release-loader` | The loader contract and the loader conformance kit |
| `crates/mif-release-loader-opa`, `-site`, `-kb`, `-retrieval-index` | Four loaders. The fifth, `tables`, is the reference loader in `crates/mif-release-loader` |
| `crates/mif-release-cli` | The `mif-release` binary |
| `crates/mif-release-core/schemas/` | The interface schemas and `interfaces.json`, the index of interface versions |
| `fixtures/` | The invented MIF bundle, its expected releases, a second invented MIF bundle under another ontology (`vault-tool-lending`), and the adopter example |
| `docs/` | Reference, how-to, explanation, tutorial, and decision records |
| `site/` | The documentation site: an Astro and Starlight project that reads `docs/` through symlinks |
| `scripts/` | The demo, the acceptance evidence, the adopter dry run, and the content scan |

## Rules

- **Interfaces first.** No output or loader is written before the schema and
  reference page it implements exist. An interface change updates the schema,
  the page, the interface version in
  `crates/mif-release-core/schemas/interfaces.json`, and the tests together.
- **Never reimplement `mif-rs`.** Document parsing, projection, ontology
  resolution, validation, and problem details come from `mif-core`,
  `mif-frontmatter`, `mif-ontology`, `mif-schema`, and `mif-problem`. A change
  needed there is made there and consumed here as a released version from
  crates.io. Git and path dependencies on `mif-rs` are not allowed.
- **Every output is built from the template module under the output
  contract** (`crates/mif-release-emit/src/outputs/template.rs`). None is a
  special case. Adding one touches four places only; see
  `docs/how-to/add-an-output.md`.
- **A loader never deletes**, and data flows one way: from the MIF bundle to the
  release to the consuming system.
- **Consumers match on the permanent key.** Notation is a label and may change.
- **No adopter content.** The fixture is invented. No record, name, count, or
  system detail from a real MIF bundle enters this repository. `just scan` gates it.
- **No credentials** in the repository, a profile, a registry file, or any
  output.
- **No real cloud calls.** Tests never call AWS. The knowledge base loader is
  tested against a stand-in for the `aws` command.
- **Naming.** Write "Amazon Bedrock" in full, never "Bedrock" alone.
- **Never commit to `main`.** Branch, verify, then open a pull request.

## Gates

`just check` runs formatting, clippy (pedantic, nursery, cargo; `-D warnings`),
tests, the documentation build, `cargo deny`, and the content scan. It is what
`.github/workflows/rust.yml` runs. Run it before every commit.

| Command | Use |
|---|---|
| `just check` | Every gate |
| `just msrv` | Build on the minimum supported Rust version |
| `just conformance` | The interface conformance tests, by interface |
| `just acceptance` | Print the evidence for each first-build measure |
| `just demo` | Run every command on the fixture |
| `just adopter-dry-run` | Run the adopter workflow's steps on the fixture |

Lints, `clippy.toml`, `rustfmt.toml`, and `deny.toml` match `mif-rs`; its code
rules apply here: no `unwrap`, `expect`, or `panic!` in library code; no
`panic!` in tests either; no `#[allow]` in library code to silence a lint; doc comments on
every public item; `unsafe` forbidden.

Some tests check an output with an outside tool (`xmllint`, `opa`, `pyshacl`).
A test fails when its tool is missing, unless
`MIF_RELEASE_ALLOW_MISSING_TOOLS=1` is set.

## Workflows

Every `uses:` is pinned to a full commit SHA. `rust.yml`, the build step of
`release.yml`, `adopter-release.yml`, `site.yml`, `deploy.yml`, and
`decisions.yml` are this project's own. `ci.yml`,
`quality-gates.yml`, and the rest of `release.yml` come from the organization's
release template (`docs/instance.md`). `style-gate.yml` calls the
organization's style check on every pull request. `dast.yml` is an unused example. Run
`actionlint` after changing a workflow. `.github/dependabot.yml` proposes
weekly updates to the crates, the workflow pins, and the site's packages; the
`mif-rs` crates move together in one group.

## Documentation

Diátaxis: `reference/`, `how-to/`, `explanation/`, and `tutorials/`, under
`docs/`. A set of MIF documents is a "MIF bundle" and an Open Policy Agent bundle is
an "OPA bundle": never write the word alone. Decisions
are Structured MADR records under `docs/adr/`, named
`ADR-NNN-kebab-title.md`; `decisions.yml` validates
every one with the organization's `structured-madr` action, strictly and at
MIF level 3. Write plainly, and keep a
document true to the code: when behavior changes, the page changes in the same
commit. A change a user will notice gets an entry under `Unreleased` in
`CHANGELOG.md`.

Every page the site serves opens with front matter holding a `title` and a
`description`; `docs/instance.md` has none and is linked to on GitHub. A
link to another page is relative to the file and ends in `.md`, so it works on
GitHub; the site rewrites it when it is built
(`site/src/plugins/remark-repo-links.mjs`). Tests read some of these pages, so
do not rewrite links into site routes.

The site in `site/` serves `docs/` at
<https://modeled-information-format.github.io/mif-release/>. `site.yml` builds
it on every pull request and `deploy.yml` deploys it from `main`. After a
change to `docs/` or `site/`, run:

```bash
cd site && npm ci && npm run build && npm run check-links
```

The build must end with `Complete!`, and the link check must pass. Visual
surfaces follow the organization's style guide
(<https://github.com/modeled-information-format/.github/blob/main/STYLE-GUIDE.md>).
`site/src/styles/mif-brand.css` is a copy of the organization's stylesheet,
and `mif-brand.css.lock` beside it names the commit it came from: never edit
the copy. No other site source file holds a hex color; the home page's hero
art takes its colors from the `.mif-hero` classes. Only the logo and favicon
files carry colors of their own.
