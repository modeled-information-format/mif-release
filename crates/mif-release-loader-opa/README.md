# mif-release-loader-opa

The mif-release loader that packages a release's policy data as an Open Policy Agent bundle.

It writes one deterministic snapshot OPA bundle, `bundle.tar.gz`, into a directory: the policy data as `data.json`, a `.manifest` whose `revision` is the release version, and a `.signatures.json` signed with HS256 when `MIF_RELEASE_OPA_SIGNING_KEY` is set. Its tests run the `opa` binary (1.23.0 is the version verified); where `opa` is missing they fail unless `MIF_RELEASE_ALLOW_MISSING_TOOLS=1` is set.

Part of [mif-release](https://github.com/modeled-information-format/mif-release). See the repository's `docs/reference/loaders/opa.md` for the loader and `docs/` for the interfaces this crate implements.
