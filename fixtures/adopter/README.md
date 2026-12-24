# Fixture adopter

What an adopter's repository adds to release its MIF bundle with `mif-release`:
the one workflow file under `.github/workflows/`. The MIF bundle itself is
`fixtures/vault/` in this repository; a fixture adopter repository is that
MIF bundle's files with this workflow beside them.

The commit in the workflow's `uses:` line is the commit of `mif-release`
release 0.4.0, and `tool-version` is `0.4.0`, the version that commit belongs
to. Replace both together when you move to a later release.

See [Adopt mif-release in a MIF bundle](../../docs/how-to/adopt-in-a-bundle.md).
