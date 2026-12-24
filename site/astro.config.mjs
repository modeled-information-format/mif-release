import { existsSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { defineConfig } from "astro/config";
import { unified } from "@astrojs/markdown-remark";
import starlight from "@astrojs/starlight";
import starlightLlmsTxt from "starlight-llms-txt";
import remarkRepoLinks from "./src/plugins/remark-repo-links.mjs";

// mif-release documentation site: Astro + Starlight at the versions the
// organization's style guide pins, with llms.txt and the mif-brand stylesheet.
// Deployed to project Pages at /mif-release. The pages are the repository's own docs/ tree, symlinked under
// src/content/docs (see src/content.config.ts); nothing is copied.
const siteDir = dirname(fileURLToPath(import.meta.url));
const repoRoot = join(siteDir, "..");
const base = "/mif-release";
const githubRepo = "https://github.com/modeled-information-format/mif-release";

// One entry for each crate that has a README, read from crates/, so adding or
// renaming a crate needs no edit here. The READMEs stay on GitHub: one copy.
function crateSidebarItems() {
  const cratesDir = join(repoRoot, "crates");
  return readdirSync(cratesDir)
    .filter((name) => existsSync(join(cratesDir, name, "README.md")))
    .sort()
    .map((name) => ({
      label: name,
      link: `${githubRepo}/blob/main/crates/${name}/README.md`,
    }));
}

// Pages whose address changed when the repository took the organization's
// folder and file names (docs/adr/ADR-NNN-*, docs/tutorials/) and the term
// "MIF bundle". Each old address redirects to the new one; a destination carries
// the base path in full.
const redirects = {
  "/tutorial/first-release/": `${base}/tutorials/first-release/`,
  "/how-to/adopt-in-a-vault/": `${base}/how-to/adopt-in-a-bundle/`,
  "/decisions/0001-seven-versioned-interfaces/": `${base}/adr/adr-001-seven-versioned-interfaces/`,
  "/decisions/0002-consume-mif-rs-from-crates-io/": `${base}/adr/adr-002-consume-mif-rs-from-crates-io/`,
  "/decisions/0003-projection-and-ontology-apis/": `${base}/adr/adr-003-projection-and-ontology-apis/`,
  "/decisions/0004-mit-license/": `${base}/adr/adr-004-mit-license/`,
  "/decisions/0005-archimate-exchange-schema-3-1/": `${base}/adr/adr-005-archimate-exchange-schema-3-1/`,
  "/decisions/0006-template-and-automation-identities/": `${base}/adr/adr-006-template-and-automation-identities/`,
  "/decisions/0007-opa-bundle-format/": `${base}/adr/adr-007-opa-bundle-format/`,
  "/decisions/0008-amazon-bedrock-knowledge-base-ingestion/": `${base}/adr/adr-008-amazon-bedrock-knowledge-base-ingestion/`,
  "/decisions/0009-release-index-and-output-independence/": `${base}/adr/adr-009-release-index-and-output-independence/`,
  "/decisions/0010-change-classification-rules/": `${base}/adr/adr-010-change-classification-rules/`,
  "/decisions/0011-check-and-verify-scope/": `${base}/adr/adr-011-check-and-verify-scope/`,
  "/decisions/0012-loader-stage-choices/": `${base}/adr/adr-012-loader-stage-choices/`,
  "/decisions/0013-ontology-pin-latest/": `${base}/adr/adr-013-ontology-pin-latest/`,
  "/decisions/0014-derived-knowledge-metadata/": `${base}/adr/adr-014-derived-knowledge-metadata/`,
  "/decisions/0015-user-defaults-xdg/": `${base}/adr/adr-015-user-defaults-xdg/`,
};

export default defineConfig({
  site: "https://modeled-information-format.github.io",
  base,
  redirects,
  // docs/ is symlinked into src/content/docs. Without preserveSymlinks, Vite
  // resolves a symlinked file to its real path under the repository root,
  // where the site's node_modules cannot be found.
  vite: { resolve: { preserveSymlinks: true } },
  markdown: {
    // The pages are written to read correctly on GitHub: links between them
    // end in .md and are relative to the file. This plugin turns each into the
    // route the site serves, and a link to a file outside the site into its
    // GitHub address. See src/plugins/remark-repo-links.mjs.
    processor: unified({
      remarkPlugins: [
        [
          remarkRepoLinks,
          {
            repoRoot,
            contentDir: join(siteDir, "src", "content", "docs"),
            base,
            githubRepo,
          },
        ],
      ],
    }),
  },
  integrations: [
    starlight({
      plugins: [starlightLlmsTxt()],
      title: "mif-release",
      description:
        "Numbered, immutable, verifiable releases of typed MIF records, carried to consuming systems through loaders.",
      customCss: ["./src/styles/mif-brand.css"],
      logo: {
        light: "./src/assets/logo-light.svg",
        dark: "./src/assets/logo-dark.svg",
        replacesTitle: true,
      },
      social: [{ icon: "github", label: "GitHub", href: githubRepo }],
      sidebar: [
        { label: "Overview", link: "/overview/" },
        { label: "Tutorials", items: [{ autogenerate: { directory: "tutorials" } }] },
        { label: "How-to guides", items: [{ autogenerate: { directory: "how-to" } }] },
        { label: "Reference", items: [{ autogenerate: { directory: "reference" } }] },
        { label: "Explanation", items: [{ autogenerate: { directory: "explanation" } }] },
        {
          label: "Decisions",
          collapsed: true,
          items: [{ autogenerate: { directory: "adr" } }],
        },
        {
          label: "Project",
          items: [
            { label: "Where the repository came from", link: `${githubRepo}/blob/main/docs/instance.md` },
            { label: "Rust API docs (rustdoc)", link: "/rustdoc/mif_release_core/" },
            { label: "Changelog", link: `${githubRepo}/blob/main/CHANGELOG.md` },
            { label: "Security and verification", link: `${githubRepo}/blob/main/SECURITY.md` },
          ],
        },
        { label: "Crates", collapsed: true, items: crateSidebarItems() },
        {
          label: "MIF ecosystem",
          items: [
            { label: "MIF home", link: "https://modeled-information-format.github.io/" },
            { label: "Ecosystem docs", link: "https://modeled-information-format.github.io/docs/" },
            { label: "mif-rs", link: "https://modeled-information-format.github.io/mif-rs/" },
            { label: "mif-retrieval", link: "https://modeled-information-format.github.io/mif-retrieval/" },
            { label: "mif-docs", link: "https://modeled-information-format.github.io/mif-docs-plugin/" },
            { label: "Ontology corpus", link: "https://modeled-information-format.github.io/ontologies/" },
            { label: "Plugin marketplace", link: "https://modeled-information-format.github.io/claude-code-plugins/" },
            { label: "Structured MADR", link: "https://smadr.dev/" },
            { label: "Specification (mif-spec.dev)", link: "https://mif-spec.dev/introduction/" },
          ],
        },
      ],
    }),
  ],
});
