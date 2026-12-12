//! The pages the site loader generates, in both forms.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::collections::{BTreeMap, BTreeSet};

use common::{
    apply, both, files, fresh, is_html, is_xml, releases, well_formed, without_cdata, wrapped,
};
use mif_release_core::release::Release;
use mif_release_core::text::{json_bytes, sha256};
use serde_json::Value;

fn generated(release: &Release) -> BTreeMap<String, String> {
    let target = fresh();
    assert!(apply(release, &target).ok);
    files(&target)
}

fn manifest(files: &BTreeMap<String, String>) -> Value {
    serde_json::from_str(&files["confluence/pages.json"]).unwrap()
}

#[test]
fn the_page_manifest_is_valid_and_names_every_page() {
    let schema: Value =
        serde_json::from_str(include_str!("../schemas/page-manifest.schema.json")).unwrap();
    let validator = jsonschema::validator_for(&schema).unwrap();
    for release in both() {
        let files = generated(&release);
        let manifest = manifest(&files);
        let errors: Vec<String> = validator
            .iter_errors(&manifest)
            .map(|error| error.to_string())
            .collect();
        assert!(
            errors.is_empty(),
            "the page manifest is not valid: {errors:?}"
        );
        assert_eq!(manifest["release"], release.version());
        assert_eq!(manifest["manifestSha256"], release.manifest_sha256.as_str());

        let pages = manifest["pages"].as_array().unwrap();
        let ids: Vec<&str> = pages
            .iter()
            .map(|page| page["id"].as_str().unwrap())
            .collect();
        assert!(
            ids.is_sorted_by(|a, b| a < b),
            "the pages are not sorted by id, or an id repeats"
        );
        let titles: BTreeSet<&str> = pages
            .iter()
            .map(|page| page["title"].as_str().unwrap())
            .collect();
        assert_eq!(titles.len(), pages.len(), "a title repeats");
        let mut bodies = BTreeSet::new();
        for page in pages {
            let file = format!("confluence/{}", page["file"].as_str().unwrap());
            let body = files
                .get(&file)
                .unwrap_or_else(|| unreachable!("{file} is not written"));
            assert_eq!(page["sha256"], sha256(body.as_bytes()).as_str(), "{file}");
            assert!(
                body.ends_with(&format!("<p>Release {}</p>\n", release.version())),
                "{file}"
            );
            bodies.insert(file);
            match page["parent"].as_str() {
                None => assert_eq!(page["id"], "catalog"),
                Some(parent) => assert!(parent == "catalog" && ids.contains(&parent)),
            }
            assert_eq!(
                page["key"].is_string(),
                page["id"].as_str().unwrap().starts_with("record-")
            );
        }
        let written: BTreeSet<String> = files
            .keys()
            .filter(|path| path.starts_with("confluence/") && is_xml(path))
            .cloned()
            .collect();
        assert_eq!(written, bodies, "every body file is a page of the manifest");

        let index = release.index().unwrap();
        for record in &index.records {
            let id = format!("record-{}", record.key);
            let page = pages.iter().find(|page| page["id"] == id.as_str()).unwrap();
            assert_eq!(page["key"], record.key.as_str());
            assert_eq!(
                page["title"],
                format!("{} {}", record.notation, record.name)
            );
        }
        for expected in [
            "catalog",
            "changes",
            "map-business-capability",
            "relationships-constrains",
        ] {
            assert!(ids.contains(&expected), "no page {expected}");
        }
        assert!(
            !ids.contains(&"map-constraint"),
            "a type without a hierarchy has no map"
        );
    }
}

#[test]
fn every_page_is_well_formed_and_carries_the_release_version() {
    let (first, _) = releases();
    let files = generated(&first);
    let meta = format!(
        "<meta name=\"mif-release\" content=\"{}\" />",
        first.version()
    );
    let footer = format!("<footer><p>Release {}</p></footer>", first.version());
    let mut pages = 0;
    for (path, text) in &files {
        if is_html(path) {
            well_formed(text).unwrap_or_else(|error| unreachable!("{path}: {error}"));
            assert!(
                text.starts_with(
                    "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\" />"
                ),
                "{path}"
            );
            assert!(
                text.contains(&meta) && text.contains(&footer),
                "{path} does not carry the release version"
            );
            assert!(
                !text.contains("<script")
                    && !text.contains("http://")
                    && !text.contains("https://"),
                "{path}"
            );
            pages += 1;
        } else if is_xml(path) {
            well_formed(&wrapped(text)).unwrap_or_else(|error| unreachable!("{path}: {error}"));
            pages += 1;
        }
    }
    let records = first.index().unwrap().records.len();
    // The catalog, the change list, one map, one cross table, and the records, twice.
    assert_eq!(pages, 2 * (4 + records));
    assert_eq!(
        files.len(),
        pages + 2,
        "beside the pages: site.css and pages.json"
    );
}

#[test]
fn the_strict_check_refuses_what_is_not_well_formed() {
    for bad in [
        "<p>a & b</p>",
        "<p><b>x</p></b>",
        "<p>x",
        "<p a=b>x</p>",
        "<p>x</p><p>y</p>",
        "<p>a < b</p>",
        "<p>&nbsp;</p>",
    ] {
        assert!(well_formed(bad).is_err(), "{bad} passed");
    }
    assert!(well_formed("<p a=\"1\" b=\"&amp;\">x <br /><![CDATA[<&]]> &#39;</p>\n").is_ok());
}

/// The path a relative link from the page at `from` leads to.
fn resolve(from: &str, href: &str) -> String {
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for part in href.split('/') {
        if part == ".." {
            parts.pop();
        } else {
            parts.push(part);
        }
    }
    parts.join("/")
}

#[test]
fn every_link_of_the_static_site_leads_to_a_generated_file() {
    for release in both() {
        let files = generated(&release);
        let mut links = 0;
        for (path, text) in files.iter().filter(|(path, _)| is_html(path)) {
            for href in text
                .split("href=\"")
                .skip(1)
                .map(|rest| rest.split('"').next().unwrap())
            {
                let leads_to = resolve(path, href);
                assert!(
                    files.contains_key(&leads_to),
                    "{path} links to {href}, which is not generated"
                );
                links += 1;
            }
        }
        assert!(links > 100, "the site holds links");
        // Every page can be reached from the catalog's own links or the pages they lead to.
        let catalog = &files["site/index.html"];
        for record in &release.index().unwrap().records {
            assert!(catalog.contains(&format!("href=\"records/{}.html\"", record.key)));
        }
        for page in [
            "changes.html",
            "map-business-capability.html",
            "relationships-constrains.html",
        ] {
            assert!(catalog.contains(&format!("href=\"{page}\"")));
        }
        // Every link of a Confluence body names a page of the manifest by its title.
        let manifest = manifest(&files);
        let titles: BTreeSet<&str> = manifest["pages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|page| page["title"].as_str().unwrap())
            .collect();
        for (path, text) in files.iter().filter(|(path, _)| is_xml(path)) {
            for title in text
                .split("ri:content-title=\"")
                .skip(1)
                .map(|rest| rest.split('"').next().unwrap())
            {
                assert!(
                    titles.contains(title.replace("&amp;", "&").as_str()),
                    "{path} links to the title {title}"
                );
            }
        }
    }
}

#[test]
fn a_name_with_markup_is_escaped_in_both_forms() {
    let (mut release, _) = releases();
    let hostile = "<script>&\"";
    let mut index: Value = release.json("index.json").unwrap();
    let key = index["records"][0]["key"].as_str().unwrap().to_owned();
    index["records"][0]["name"] = Value::from(hostile);
    index["records"][0]["attributes"]["name"] = Value::from(hostile);
    index["records"][0]["attributes"]["definition"] = Value::from("a ]]> b <i>'x'</i>");
    release
        .files
        .insert("index.json".to_owned(), json_bytes(&index));

    let files = generated(&release);
    let escaped = "&lt;script&gt;&amp;&quot;";
    for (path, text) in &files {
        if is_html(path) {
            well_formed(text).unwrap_or_else(|error| unreachable!("{path}: {error}"));
            assert!(!text.contains("<script"), "{path} holds the name as markup");
        } else if is_xml(path) {
            well_formed(&wrapped(text)).unwrap_or_else(|error| unreachable!("{path}: {error}"));
            assert!(
                !without_cdata(text).contains("<script"),
                "{path} holds the name as markup"
            );
        }
    }
    for path in [
        format!("site/records/{key}.html"),
        format!("confluence/record-{key}.xml"),
        "site/index.html".to_owned(),
    ] {
        assert!(
            files[&path].contains(escaped),
            "{path} does not hold the escaped name"
        );
    }
    assert!(
        files[&format!("site/records/{key}.html")]
            .contains("a ]]&gt; b &lt;i&gt;&#39;x&#39;&lt;/i&gt;")
    );
    // A link to the record carries the name as a title, escaped, and as CDATA.
    let catalog = &files["confluence/catalog.xml"];
    assert!(catalog.contains(&format!(
        "ri:content-title=\"{} {escaped}\"",
        index["records"][0]["notation"].as_str().unwrap()
    )));
    assert!(catalog.contains(&format!("<![CDATA[{hostile}]]>")));
    let manifest = manifest(&files);
    let page = manifest["pages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|page| page["key"] == key.as_str())
        .unwrap();
    assert!(page["title"].as_str().unwrap().ends_with(hostile));
}

#[test]
fn the_same_release_gives_the_same_bytes() {
    let (first, _) = releases();
    assert_eq!(generated(&first), generated(&first));
}
