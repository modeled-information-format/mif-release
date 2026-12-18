# mif-release-loader-retrieval-index

The mif-release loader that carries a release into a mif-retrieval index.

It brings the SQLite index that `mif-retrieval` searches up to date with a release: each record is matched on its permanent key, only what differs is written, and a record the release retires stays in the index with the date from which it no longer holds.

The `mif-retrieval` crates are not on crates.io, so it is built against the [mif-retrieval](https://github.com/modeled-information-format/mif-retrieval) repository at the commit that the workspace's `Cargo.toml` names.

Part of [mif-release](https://github.com/modeled-information-format/mif-release). The loader's reference page is `docs/reference/loaders/retrieval-index.md`; the contract it meets is `docs/reference/loader-contract.md`.
