# mif-release-loader-site

The mif-release loader that generates a static site and Confluence page bodies from a release.

It writes both into a directory: a small site to browse under `site/`, and under `confluence/` the same pages as Confluence storage-format bodies with a page manifest, `pages.json`. It does not post to Confluence; the page manifest is the hand-off to a publisher that holds the credentials.

Part of [mif-release](https://github.com/modeled-information-format/mif-release). The loader's reference page is `docs/reference/loaders/site.md`; the contract it meets is `docs/reference/loader-contract.md`.
