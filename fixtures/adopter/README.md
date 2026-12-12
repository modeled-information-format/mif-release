# Fixture adopter

What an adopter's repository adds to release its vault with `mif-release`:
the one workflow file under `.github/workflows/`. The vault itself is
`fixtures/vault/` in this repository; a fixture adopter repository is that
vault's files with this workflow beside them.

The commit in the workflow's `uses:` line is a placeholder of zeros, and
`tool-version` is the version the first release is expected to take. Neither
is real until `mif-release` has a published release to pin to.

See [Adopt mif-release in a vault](../../docs/how-to/adopt-in-a-vault.md).
