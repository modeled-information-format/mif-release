//! The commands of the binary, run as a person or a pipeline runs them.
// Helper functions in an integration test are outside the test-only
// exemptions of clippy.toml, which cover `#[test]` functions alone.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn run(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mif-release"))
        .args(arguments)
        .output()
        .unwrap()
}

/// The document a command printed, checked against the output schema.
fn document(output: &Output) -> Value {
    let document: Value = serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("{error}: {}", String::from_utf8_lossy(&output.stderr)))
        .unwrap();
    mif_release_core::schema::validate("cli-output.schema.json", &document).unwrap();
    document
}

/// The problem a failed command printed on standard error.
fn problem(output: &Output) -> Value {
    assert!(
        output.stdout.is_empty(),
        "a failed command prints nothing on standard output"
    );
    let problem: Value = serde_json::from_slice(&output.stderr).unwrap();
    for member in ["type", "title", "status", "detail", "instance"] {
        assert!(
            problem.get(member).is_some(),
            "the problem has no {member}: {problem:#}"
        );
    }
    problem
}

fn definitions() -> Value {
    serde_json::from_str(mif_release_core::schema::CLI_COMMANDS).unwrap()
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mif-release-cli-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let target = to.join(path.file_name().unwrap());
        if path.is_dir() {
            copy_tree(&path, &target);
        } else {
            std::fs::copy(&path, &target).unwrap();
        }
    }
}

#[test]
fn interface_command_line_help_and_the_reference_page_hold_every_command_and_option() {
    let definitions = definitions();
    let page = std::fs::read_to_string(repo().join("docs/reference/command-line.md")).unwrap();
    let top = String::from_utf8(run(&["--help"]).stdout).unwrap();
    for command in definitions["commands"].as_array().unwrap() {
        let name = command["name"].as_str().unwrap();
        assert!(top.contains(name), "--help does not list {name}");
        assert!(
            page.contains(&format!("### `{name}`")),
            "the page has no section for {name}"
        );
        let help = run(&[name, "--help"]);
        assert!(help.status.success(), "{name} --help must exit 0");
        let help = String::from_utf8(help.stdout).unwrap();
        assert!(
            help.contains(
                command["summary"]
                    .as_str()
                    .unwrap()
                    .split('.')
                    .next()
                    .unwrap()
            ),
            "{name}: summary"
        );
        let options = command["options"].as_array().unwrap().iter();
        for option in options.chain(definitions["globalOptions"].as_array().unwrap()) {
            let flag = format!(
                "--{} <{}>",
                option["long"].as_str().unwrap(),
                option["value"].as_str().unwrap()
            );
            assert!(help.contains(&flag), "{name} --help does not show {flag}");
            let documented = format!(
                "`--{} {}`",
                option["long"].as_str().unwrap(),
                option["value"].as_str().unwrap()
            );
            assert!(
                page.contains(&documented),
                "the page does not document {documented} for {name}"
            );
        }
        for positional in command["positionals"].as_array().into_iter().flatten() {
            let positional = positional["name"].as_str().unwrap();
            assert!(
                help.contains(&format!("<{positional}>")),
                "{name} --help does not show {positional}"
            );
        }
    }
}

#[test]
fn check_accepts_the_fixture_vault_in_both_forms() {
    let vault = repo().join("fixtures/vault");
    let output = run(&[
        "check",
        "--source",
        vault.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert_eq!(output.status.code(), Some(0));
    let document = document(&output);
    assert_eq!(document["command"], "check");
    assert_eq!(document["ok"], true);

    let output = run(&[
        "check",
        "--source",
        vault.to_str().unwrap(),
        "--format",
        "pretty",
    ]);
    assert_eq!(output.status.code(), Some(0));
    assert!(
        String::from_utf8(output.stdout)
            .unwrap()
            .starts_with("check ok")
    );
}

#[test]
fn check_exits_1_with_findings_that_name_the_file_at_fault() {
    let vault = scratch("broken");
    copy_tree(&repo().join("fixtures/vault"), &vault);
    let profile = vault.join("release-profile.yaml");
    let text = std::fs::read_to_string(&profile).unwrap();
    std::fs::write(
        &profile,
        text.replace("  graph: {}", "  graph: {}\n  nonesuch: {}"),
    )
    .unwrap();
    let output = run(&[
        "check",
        "--source",
        vault.to_str().unwrap(),
        "--format",
        "json",
    ]);
    let _ = std::fs::remove_dir_all(&vault);
    assert_eq!(output.status.code(), Some(1));
    let document = document(&output);
    assert_eq!(document["ok"], false);
    let findings = document["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|finding| finding["detail"].as_str().unwrap().contains("nonesuch")),
        "{findings:#?}"
    );
}

#[test]
fn verify_accepts_the_committed_fixture_release() {
    let release = repo().join("fixtures/expected/release");
    let output = run(&["verify", release.to_str().unwrap(), "--format", "json"]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    let document = document(&output);
    assert_eq!(document["ok"], true);
    assert_eq!(document["version"], "0.1.0");
}

#[test]
fn verify_exits_1_for_a_release_that_was_changed() {
    let release = scratch("changed");
    copy_tree(&repo().join("fixtures/expected/release"), &release);
    std::fs::write(release.join("CHANGES.md"), "changed\n").unwrap();
    let output = run(&["verify", release.to_str().unwrap(), "--format", "json"]);
    let _ = std::fs::remove_dir_all(&release);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(document(&output)["ok"], false);
}

#[test]
fn diff_against_the_committed_release_finds_no_change() {
    let (vault, release) = (
        repo().join("fixtures/vault"),
        repo().join("fixtures/expected/release"),
    );
    let output = run(&[
        "diff",
        "--source",
        vault.to_str().unwrap(),
        "--previous",
        release.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let document = document(&output);
    assert_eq!(document["changes"]["level"], "none");
    assert_eq!(document["changes"]["previousVersion"], "0.1.0");
}

#[test]
fn build_refuses_a_version_that_is_not_above_the_previous_release() {
    let (vault, release) = (
        repo().join("fixtures/vault"),
        repo().join("fixtures/expected/release"),
    );
    let out = scratch("refused");
    let output = run(&[
        "build",
        "--source",
        vault.to_str().unwrap(),
        "--previous",
        release.to_str().unwrap(),
        "--version",
        "0.1.0",
        "--out",
        out.to_str().unwrap(),
    ]);
    assert_eq!(
        output.status.code(),
        Some(3),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        problem(&output)["detail"]
            .as_str()
            .unwrap()
            .contains("0.1.0")
    );
    assert!(
        !out.join("manifest.json").exists(),
        "a refused build writes no release"
    );
}

#[test]
fn a_usage_error_exits_2_and_a_missing_input_exits_4_each_with_a_problem() {
    let output = run(&["build", "--nonesuch"]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(problem(&output)["title"], "usage");

    let output = run(&["verify", "/nonexistent/mif-release/release"]);
    assert_eq!(output.status.code(), Some(4));
    problem(&output);

    let output = run(&["check", "--source", "/nonexistent/mif-release/vault"]);
    assert_eq!(output.status.code(), Some(4));
    problem(&output);
}

#[test]
fn describe_lists_every_registered_output_with_a_valid_descriptor() {
    let document = document(&run(&["describe", "--format", "json"]));
    let outputs = document["outputs"].as_array().unwrap();
    assert_eq!(outputs.len(), mif_release_emit::registered_outputs().len());
    for descriptor in outputs {
        mif_release_core::schema::validate("output-descriptor.schema.json", descriptor).unwrap();
    }
}
