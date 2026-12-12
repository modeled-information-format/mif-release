# mif-release-loader-kb

The mif-release loader that carries a release into an Amazon Bedrock managed knowledge base.

It sends one document for each record of a release's `knowledge` output to a Custom data source by direct ingestion, through the installed `aws` command. It never deletes a document. It has never been run against a real Amazon Bedrock knowledge base: see `docs/reference/loaders/kb.md` in the repository for what is not yet verified.

Part of [mif-release](https://github.com/modeled-information-format/mif-release). See the repository's `docs/` for the interfaces this crate implements.
