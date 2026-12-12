//! The loader contract, held to the site loader, and what the loader does
//! from one release to the next.
// Helper functions in an integration test are outside the test-only
// exemptions of clippy.toml, which cover `#[test]` functions alone.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::collections::BTreeSet;

use common::{apply, directory, drift, files, fresh, plan, releases, repo};
use mif_release_core::index::Index;
use mif_release_core::profile::Status;
use mif_release_loader::kit::{self, Harness, Kit, Target};
use mif_release_loader::{Action, DifferenceKind, Env, Loader};
use mif_release_loader_site::Site;
use serde_json::json;

/// The site loader's target is a directory.
struct Directory;

impl Harness for Directory {
    fn loader(&self) -> &dyn Loader {
        &Site
    }

    fn fresh(&self) -> Result<Target, String> {
        Ok(fresh())
    }

    fn held(&self, target: &Target) -> Result<BTreeSet<String>, String> {
        Ok(kit::files_under(&directory(target))?.into_keys().collect())
    }

    fn written(&self, target: &Target) -> Result<Vec<Vec<u8>>, String> {
        Ok(kit::files_under(&directory(target))?
            .into_values()
            .collect())
    }

    fn unreachable(&self) -> Option<Target> {
        // A directory cannot be made under a path that is a file.
        let file = kit::scratch("site-blocked").ok()?.join("a-file");
        std::fs::write(&file, "in the way").ok()?;
        Some(Target {
            config: json!({ "directory": file.join("target") }),
            env: Env::new(),
        })
    }
}

#[test]
fn interface_loader_contract_the_site_loader_passes_the_kit() {
    let (first, second) = releases();
    let results = kit::run(
        &Directory,
        &Kit {
            first: &first,
            second: &second,
        },
    );
    assert_eq!(results.len(), 7);
    let failures: Vec<String> = results
        .iter()
        .filter(|result| !result.ok)
        .map(|result| format!("rule {}: {}", result.rule, result.detail))
        .collect();
    assert!(
        failures.is_empty(),
        "interface loader-contract 0.1.0: the site loader does not meet the contract:\n{}",
        failures.join("\n")
    );
}

#[test]
fn it_reads_no_output_and_no_environment_variable() {
    let description = Site.describe();
    assert!(description.reads.is_empty());
    assert!(description.environment.is_empty());
    assert_eq!(description.loader.name, "site");
    let page = std::fs::read_to_string(repo().join("docs/reference/loaders/site.md")).unwrap();
    assert!(page.contains(&format!("Loader version: {}", description.loader.version)));
    for field in description.configuration["properties"]
        .as_object()
        .unwrap()
        .keys()
    {
        assert!(
            page.contains(&format!("`{field}`")),
            "the reference page does not name the field {field}"
        );
    }
}

/// The keys of the records the later release retires and the earlier one
/// held as not retired.
fn newly_retired(before: &Index, after: &Index) -> Vec<String> {
    after
        .records
        .iter()
        .filter(|record| record.status == Status::Retired)
        .filter(|record| {
            before
                .record(&record.key)
                .is_some_and(|earlier| earlier.status != Status::Retired)
        })
        .map(|record| record.key.clone())
        .collect()
}

#[test]
fn a_newly_retired_record_is_planned_as_retire_and_keeps_its_pages() {
    let (first, second) = releases();
    let (before, after) = (first.index().unwrap(), second.index().unwrap());
    let target = fresh();
    assert!(apply(&first, &target).ok);
    let retired = newly_retired(&before, &after);
    assert!(!retired.is_empty(), "the fixture retires a record");

    let planned = plan(&second, &target);
    assert_eq!(planned.target_release.as_deref(), Some(first.version()));
    for key in &retired {
        let items: Vec<_> = planned
            .items
            .iter()
            .filter(|item| item.key.as_ref() == Some(key))
            .collect();
        assert_eq!(items.len(), 2, "one page in each form for {key}");
        assert!(
            items.iter().all(|item| item.action == Action::Retire),
            "{key} is not planned as retire"
        );
        assert!(items.iter().all(|item| item.id.contains(key.as_str())));
        assert!(
            items
                .iter()
                .all(|item| item.notation.is_some() && item.entity_type.is_some())
        );
    }
    // A record that was retired already is updated, not retired again.
    let already = before
        .records
        .iter()
        .find(|record| record.status == Status::Retired)
        .unwrap();
    let mut items = planned
        .items
        .iter()
        .filter(|item| item.key.as_ref() == Some(&already.key));
    assert!(items.all(|item| item.action == Action::Update));

    let result = apply(&second, &target);
    assert!(result.ok);
    assert_eq!(result.summary.retire, retired.len() * 2);
    let held = files(&target);
    for key in &retired {
        let page = &held[&format!("site/records/{key}.html")];
        assert!(page.contains("<meta name=\"mif-status\" content=\"retired\" />"));
        assert!(
            held[&format!("confluence/record-{key}.xml")]
                .contains("<th>Status</th><td>retired</td>")
        );
        assert!(
            held["site/index.html"].contains(&format!("records/{key}.html")),
            "the catalog lost {key}"
        );
    }
    assert!(drift(&second, &target).in_sync);
    assert_eq!(plan(&second, &target).summary.changes(), 0);
}

#[test]
fn a_renamed_record_keeps_its_page_id_and_nothing_is_deleted() {
    let (first, second) = releases();
    let (before, after) = (first.index().unwrap(), second.index().unwrap());
    let target = fresh();
    assert!(apply(&first, &target).ok);
    let held_first = files(&target);
    let renamed = after
        .records
        .iter()
        .find(|record| {
            before
                .record(&record.key)
                .is_some_and(|earlier| earlier.name != record.name)
        })
        .expect("the fixture renames a record");
    let page = format!("site/records/{}.html", renamed.key);
    let body = format!("confluence/record-{}.xml", renamed.key);
    assert!(held_first.contains_key(&page) && held_first.contains_key(&body));

    std::fs::write(directory(&target).join("site/stray.html"), "stray\n").unwrap();
    assert!(apply(&second, &target).ok);
    let held_second = files(&target);
    assert!(
        held_first.keys().all(|path| held_second.contains_key(path)),
        "apply deleted a file"
    );
    assert_eq!(
        held_second["site/stray.html"], "stray\n",
        "apply must leave a file it does not know"
    );

    // The renamed record: the same id, the same files, the new name.
    let manifest: serde_json::Value =
        serde_json::from_str(&held_second["confluence/pages.json"]).unwrap();
    let pages = manifest["pages"].as_array().unwrap();
    let entry = pages
        .iter()
        .find(|entry| entry["key"] == renamed.key.as_str())
        .unwrap();
    assert_eq!(entry["id"], format!("record-{}", renamed.key));
    assert_eq!(entry["file"], format!("record-{}.xml", renamed.key));
    assert_eq!(
        entry["title"],
        format!("{} {}", renamed.notation, renamed.name)
    );
    assert!(
        held_second[&page].contains(&renamed.name) && held_second[&body].contains(&renamed.name)
    );

    // Drift is in sync but for the stray file, which is reported and left.
    let found = drift(&second, &target);
    assert_eq!(found.target_release.as_deref(), Some(second.version()));
    let differences: Vec<(&str, DifferenceKind)> = found
        .differences
        .iter()
        .map(|d| (d.id.as_str(), d.kind))
        .collect();
    assert_eq!(
        differences,
        [("site/stray.html", DifferenceKind::Unexpected)]
    );
    assert!(directory(&target).join("site/stray.html").is_file());
}

#[test]
fn drift_reports_a_changed_file_and_a_missing_file() {
    let (first, _) = releases();
    let target = fresh();
    apply(&first, &target);
    let dir = directory(&target);
    std::fs::write(dir.join("site/changes.html"), "changed\n").unwrap();
    std::fs::remove_file(dir.join("confluence/changes.xml")).unwrap();
    let found = drift(&first, &target);
    let differences: Vec<(&str, DifferenceKind)> = found
        .differences
        .iter()
        .map(|d| (d.id.as_str(), d.kind))
        .collect();
    assert_eq!(
        differences,
        [
            ("confluence/changes.xml", DifferenceKind::Missing),
            ("site/changes.html", DifferenceKind::Changed)
        ]
    );
    let result = apply(&first, &target);
    assert_eq!((result.summary.create, result.summary.update), (1, 1));
    assert!(drift(&first, &target).in_sync);
}

#[test]
fn one_form_alone_is_written_and_records_the_release() {
    let (first, second) = releases();
    let mut target = fresh();
    target.config["forms"] = json!(["site"]);
    target.config["title"] = json!("Ferry model");
    assert_eq!(plan(&first, &target).target_release, None);
    apply(&first, &target);
    let held = files(&target);
    assert!(held.keys().all(|path| path.starts_with("site/")));
    assert!(held["site/index.html"].contains("<title>Ferry model</title>"));
    assert_eq!(
        plan(&first, &target).target_release.as_deref(),
        Some(first.version())
    );
    let stale = drift(&second, &target);
    assert!(
        stale
            .differences
            .iter()
            .any(|difference| difference.kind == DifferenceKind::VersionMismatch)
    );

    target.config["forms"] = json!(["confluence"]);
    apply(&second, &target);
    // The site is not this configuration's to report on, and it is left.
    assert!(drift(&second, &target).in_sync);
    assert_eq!(
        plan(&second, &target).target_release.as_deref(),
        Some(second.version())
    );
    assert!(files(&target).contains_key("site/index.html"));
}
