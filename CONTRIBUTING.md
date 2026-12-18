# Contributing

Thank you for your interest in `mif-release`. This page says how to set up,
what to run before a pull request, and the rules a change is held to. The
rules themselves are in [AGENTS.md](AGENTS.md); they apply to people and to
coding agents alike.

## Prerequisites

- [Rust](https://rustup.rs/) 1.95 or later, installed with `rustup`
- [`just`](https://github.com/casey/just), the task runner
- [`cargo-deny`](https://github.com/EmbarkStudios/cargo-deny), for the dependency checks
- For the documentation site only: Node 24 and npm

Some tests check an output with an outside tool: `xmllint` with the ArchiMate
exchange schema (`just fetch-xsd` fetches it into `target/`), `opa`, and
`pyshacl` or `uvx` to run it. A test fails when its tool is missing. Set
`MIF_RELEASE_ALLOW_MISSING_TOOLS=1` to pass those tests without the tool.

## Getting started

1. Fork the repository and clone your fork:

   ```bash
   git clone https://github.com/YOUR_USERNAME/mif-release.git
   cd mif-release
   ```

2. Create a branch. Never commit to `main`:

   ```bash
   git switch -c feat/your-change
   ```

3. Make the change, then run every gate:

   ```bash
   just check
   ```

`just check` runs formatting, clippy with warnings as errors, the tests, the
documentation build, `cargo deny`, and the content scan. It is what
`.github/workflows/rust.yml` runs.

| Command | Use |
|---|---|
| `just check` | Every gate |
| `just test-single NAME` | One test by name |
| `just conformance` | The interface conformance tests, by interface |
| `just msrv` | Build on the minimum supported Rust version |
| `just demo` | Run every command on the fixture |

## Rules a change is held to

- **Interfaces first.** An interface change updates the schema, the reference
  page, the interface version in
  `crates/mif-release-core/schemas/interfaces.json`, and the tests together.
- **Never reimplement `mif-rs`.** Parsing, projection, ontology resolution,
  and validation come from the `mif-rs` crates.
- **No content from a real vault.** The fixtures are invented. `just scan` is
  the gate.
- **No credentials** anywhere in the repository, and no real cloud calls in
  tests.
- **Code.** No `unwrap`, `expect`, or `panic!` in library code; a doc comment
  on every public item; `unsafe` is forbidden.

To add an output, follow [Add an output](docs/how-to/add-an-output.md). To
write a loader, follow [Write a loader](docs/how-to/write-a-loader.md).

## Documentation

The documentation is in `docs/`, by [Diátaxis](https://diataxis.fr/) type:
`tutorial/`, `how-to/`, `reference/`, and `explanation/`. A decision is a
[Structured MADR](https://smadr.dev/) record under `docs/decisions/`. Keep a
page true to the code: when behavior changes, the page changes in the same
commit.

Every page the site serves opens with front matter that holds a `title` and a
`description`.
Write a link to another page as a path relative to the file, ending in `.md`,
so that it works on GitHub. The site turns it into the page's route when it
is built.

The site is an [Astro](https://astro.build/) and
[Starlight](https://starlight.astro.build/) project in `site/`. It reads
`docs/` through symlinks and copies nothing. To build it and check its links:

```bash
cd site
npm ci
npm run build        # ends with "Complete!"
npm run check-links  # every internal link of the built pages
npm run dev          # serve it at http://localhost:4321/mif-release
```

A new page under one of the four Diátaxis folders or `docs/decisions/` is
picked up without further change. Add a row for it to `docs/README.md`.

## Workflows

Every `uses:` in a workflow is pinned to a full commit SHA, with the version
as a comment. Run `actionlint` after changing a workflow.

## Commits and pull requests

Commits follow [Conventional Commits](https://www.conventionalcommits.org/):
`feat:`, `fix:`, `docs:`, `refactor:`, `test:`, `chore:`, `ci:`. A breaking
change carries `!` and says what breaks.

Before you open a pull request:

- [ ] `just check` passes
- [ ] A change to behavior has a test and updates the page that describes it
- [ ] A change a user will notice has an entry under `Unreleased` in
      [CHANGELOG.md](CHANGELOG.md)
- [ ] A change to `docs/` or `site/` builds, and `npm run check-links` passes
- [ ] A changed workflow passes `actionlint`

## Reporting a vulnerability

Do not open a public issue. Follow [SECURITY.md](SECURITY.md).

## License

By contributing, you agree that your contributions are licensed under the
[MIT License](LICENSE).
