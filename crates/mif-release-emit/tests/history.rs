//! The fixture history, replayed.
//!
//! Each step of `fixtures/history/steps.yaml` is laid over a copy of the
//! fixture vault in a git repository of its own. `diff` is run against the
//! newest release tag and compared with what the step expects, then the step
//! is built, verified, committed, and tagged.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::path::Path;

use mif_problem::ToProblem;
use mif_release_core::{BuildRequest, Previous, Source};
use serde_json::{Value, json};

fn git(dir: &Path, arguments: &[&str]) {
    let mut all = vec![
        "-c",
        "user.name=fixture",
        "-c",
        "user.email=fixture@example.invalid",
        "-c",
        "commit.gpgsign=false",
        "-c",
        "tag.gpgsign=false",
        "-c",
        "init.defaultBranch=main",
    ];
    all.extend(arguments);
    common::run("git", &all, dir).unwrap();
}

fn apply(step: &Value, vault: &Path) {
    let name = step["step"].as_str().unwrap();
    let overlay = common::repo().join("fixtures/history").join(name);
    if overlay.is_dir() {
        common::copy_tree(&overlay, vault);
    }
    for edit in step["edits"].as_array().into_iter().flatten() {
        let file = vault.join(edit["file"].as_str().unwrap());
        let mut text = std::fs::read_to_string(&file).unwrap();
        for pair in edit["replace"].as_array().unwrap() {
            let (from, to) = (pair[0].as_str().unwrap(), pair[1].as_str().unwrap());
            assert!(
                text.contains(from),
                "{name}: {} does not contain {from:?}",
                file.display()
            );
            text = text.replace(from, to);
        }
        std::fs::write(file, text).unwrap();
    }
}

/// The changes as the steps file lists them: kind and consumers, sorted.
fn brief(changes: &Value) -> Vec<(String, Vec<String>)> {
    let mut list: Vec<(String, Vec<String>)> = changes
        .as_array()
        .unwrap()
        .iter()
        .map(|change| {
            let consumers = change["consumers"]
                .as_array()
                .unwrap()
                .iter()
                .map(|consumer| consumer.as_str().unwrap().to_owned())
                .collect();
            (change["kind"].as_str().unwrap().to_owned(), consumers)
        })
        .collect();
    list.sort();
    list
}

#[test]
fn the_fixture_history_yields_the_expected_level_and_consumers_at_every_step() {
    let steps: Value = serde_norway::from_str(
        &std::fs::read_to_string(common::repo().join("fixtures/history/steps.yaml")).unwrap(),
    )
    .unwrap();
    let vault = common::scratch("history-vault");
    let releases = common::scratch("history-releases");
    common::copy_tree(&common::vault(), &vault);
    git(&vault, &["init", "--quiet"]);
    let registry = mif_release_emit::registry();
    let source = Source::at(&vault);
    let build = |version: &str| {
        mif_release_core::build(
            &BuildRequest {
                source: source.clone(),
                version: version.to_owned(),
                out: releases.join(version),
                previous: Previous::NewestTag,
                identity: None,
            },
            &registry,
        )
    };

    // The baseline: with no release tag, the first release.
    git(&vault, &["add", "-A"]);
    git(&vault, &["commit", "--quiet", "-m", "the fixture vault"]);
    let first = mif_release_core::diff(&source, &Previous::NewestTag, &registry).unwrap();
    assert_eq!(first["level"], steps["baseline"]["expect"]["level"]);
    let baseline = steps["baseline"]["version"].as_str().unwrap();
    build(baseline).unwrap();
    git(&vault, &["tag", &format!("v{baseline}")]);

    let mut report = Vec::new();
    for step in steps["steps"].as_array().unwrap() {
        let name = step["step"].as_str().unwrap();
        apply(step, &vault);
        let list = mif_release_core::diff(&source, &Previous::NewestTag, &registry)
            .map_err(|error| format!("{name}: {error}"))
            .unwrap();
        mif_release_core::schema::validate("changes.schema.json", &list).unwrap();
        let expect = &step["expect"];
        report.push(json!({ "step": name, "summary": step["summary"], "changes": list }));

        if let Some(refused) = expect.get("refused") {
            let refusals = list["refusals"].as_array().unwrap();
            assert!(
                refusals
                    .iter()
                    .any(|r| r["kind"] == refused["kind"] && r["notation"] == refused["notation"]),
                "{name}: expected the refusal {refused}, got {refusals:?}"
            );
            assert_eq!(list["minimumVersion"], Value::Null, "{name}");
            // A build is refused at any version while a refusal stands.
            git(&vault, &["add", "-A"]);
            git(&vault, &["commit", "--quiet", "-m", name]);
            let problem = build("9.0.0").unwrap_err().to_problem();
            assert_eq!(problem.exit_code, Some(3), "{name}: {}", problem.detail);
            continue;
        }

        assert_eq!(list["level"], expect["level"], "{name}: {list:#}");
        assert_eq!(list["breaking"], expect["breaking"], "{name}");
        assert_eq!(list["minimumVersion"], expect["minimumVersion"], "{name}");
        assert_eq!(list["refusals"], json!([]), "{name}");
        assert_eq!(
            brief(&list["changes"]),
            brief(&expect["changes"]),
            "{name}: {:#}",
            list["changes"]
        );

        let version = step["version"].as_str().unwrap();
        git(&vault, &["add", "-A"]);
        git(&vault, &["commit", "--quiet", "-m", name]);
        // A version lower than the changes allow is refused.
        let previous = list["previousVersion"].as_str().unwrap();
        let problem = build(previous).unwrap_err().to_problem();
        assert_eq!(problem.exit_code, Some(3), "{name}: {}", problem.detail);
        let check = mif_release_core::check(&source, &registry).unwrap();
        if check["ok"] == true {
            build(version)
                .map_err(|error| format!("{name}: {error}"))
                .unwrap();
            let verified = mif_release_core::verify(&releases.join(version), &registry).unwrap();
            assert_eq!(verified["ok"], true, "{name}: {verified:#}");
            let written: Value = serde_json::from_slice(
                &std::fs::read(releases.join(version).join("changes.json")).unwrap(),
            )
            .unwrap();
            assert_eq!(written["version"], version, "{name}");
            assert_eq!(written["changes"], list["changes"], "{name}");
        } else {
            // The step left the registry naming an attribute the contract no
            // longer holds: `diff` reports who is affected, and `check`
            // stops the build until the registry is brought up to date.
            assert_eq!(
                expect["checkFails"], true,
                "{name}: {:#}",
                check["findings"]
            );
        }
        git(&vault, &["tag", &format!("v{version}")]);
    }

    // The classification report, for people: written when asked for.
    if let Ok(path) = std::env::var("MIF_RELEASE_HISTORY_REPORT") {
        std::fs::write(path, serde_json::to_string_pretty(&report).unwrap()).unwrap();
    }
    let _ = std::fs::remove_dir_all(&vault);
    let _ = std::fs::remove_dir_all(&releases);
}
