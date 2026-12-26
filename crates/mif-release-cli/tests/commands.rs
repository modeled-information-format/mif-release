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
        // Not the settings of whoever runs the tests.
        .env("XDG_CONFIG_HOME", repo().join("fixtures"))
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

/// Rewrites every Markdown file under `dir` as `change` gives it.
fn rewrite_markdown(dir: &Path, change: &dyn Fn(&str) -> String) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rewrite_markdown(&path, change);
        } else if path.extension().is_some_and(|extension| extension == "md") {
            let text = std::fs::read_to_string(&path).unwrap();
            std::fs::write(&path, change(&text)).unwrap();
        }
    }
}

#[test]
fn a_checkout_with_other_line_endings_or_a_byte_order_mark_is_the_same_release() {
    let vault = scratch("line-endings");
    copy_tree(&repo().join("fixtures/vault"), &vault);
    let release = repo().join("fixtures/expected/release");
    let changes: [&dyn Fn(&str) -> String; 2] = [
        // What `core.autocrlf=true` gives on Windows.
        &|text| {
            assert!(!text.contains('\r'), "the fixture vault already has \\r");
            text.replace('\n', "\r\n")
        },
        &|text| format!("\u{feff}{text}"),
    ];
    for change in changes {
        rewrite_markdown(&vault.join("records"), change);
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
        assert_eq!(document(&output)["changes"]["level"], "none");
    }
    let _ = std::fs::remove_dir_all(&vault);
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

#[test]
fn check_fails_where_build_would_for_a_mapped_attribute_outside_the_contract() {
    let vault = scratch("off-contract");
    copy_tree(&repo().join("fixtures/vault"), &vault);
    let profile = vault.join("release-profile.yaml");
    let text = std::fs::read_to_string(&profile).unwrap();
    let changed = text.replace(
        "        - hardness\n        - bound\n",
        "        - nonesuch_field\n",
    );
    assert_ne!(
        text, changed,
        "the fixture profile no longer holds the mapping this test edits"
    );
    std::fs::write(&profile, changed).unwrap();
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
    let findings = document["findings"].as_array().unwrap();
    assert!(
        findings.iter().any(|finding| finding["detail"]
            .as_str()
            .unwrap()
            .contains("nonesuch_field")),
        "{findings:#?}"
    );
}

#[test]
fn load_plans_applies_and_reports_drift_with_the_exit_codes_the_page_states() {
    let work = scratch("load");
    std::fs::create_dir_all(&work).unwrap();
    let config = work.join("tables.yaml");
    std::fs::write(
        &config,
        format!("directory: {}\n", work.join("target").display()),
    )
    .unwrap();
    let release = |name: &str| repo().join("fixtures/expected").join(name);
    let load = |verb: &str, name: &str| {
        let release = release(name);
        run(&[
            "load",
            "tables",
            verb,
            "--release",
            release.to_str().unwrap(),
            "--config",
            config.to_str().unwrap(),
            "--format",
            "json",
        ])
    };
    let plan = load("plan", "release");
    assert_eq!(plan.status.code(), Some(0));
    let plan = document(&plan);
    assert_eq!(
        (plan["command"].as_str(), plan["verb"].as_str()),
        (Some("load"), Some("plan"))
    );
    mif_release_core::schema::validate("cli-output.schema.json", &plan).unwrap();
    assert!(plan["document"]["summary"]["create"].as_u64().unwrap() > 0);
    assert!(
        !work.join("target").exists(),
        "plan must not change the target"
    );

    assert_eq!(load("apply", "release").status.code(), Some(0));
    assert_eq!(load("drift", "release").status.code(), Some(0));
    let stale = load("drift", "release-next");
    assert_eq!(
        stale.status.code(),
        Some(1),
        "drift that reports a difference exits 1"
    );
    assert_eq!(document(&stale)["document"]["targetRelease"], "0.1.0");

    let unknown = run(&["load", "nonesuch", "describe"]);
    assert_eq!(unknown.status.code(), Some(2));

    std::fs::write(&config, "directory: somewhere\nextra: true\n").unwrap();
    assert_eq!(
        load("plan", "release").status.code(),
        Some(4),
        "an invalid configuration exits 4"
    );

    let tampered = work.join("tampered");
    copy_tree(&release("release"), &tampered);
    std::fs::write(tampered.join("CHANGES.md"), "changed\n").unwrap();
    std::fs::write(
        &config,
        format!("directory: {}\n", work.join("other").display()),
    )
    .unwrap();
    let refused = run(&[
        "load",
        "tables",
        "plan",
        "--release",
        tampered.to_str().unwrap(),
        "--config",
        config.to_str().unwrap(),
    ]);
    let _ = std::fs::remove_dir_all(&work);
    assert_eq!(
        refused.status.code(),
        Some(3),
        "a release that does not verify is refused"
    );
}

fn git(dir: &Path, arguments: &[&str]) {
    let status = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=fixture",
            "-c",
            "user.email=fixture@example.invalid",
        ])
        .args(arguments)
        .output()
        .unwrap();
    assert!(
        status.status.success(),
        "git {arguments:?}: {}",
        String::from_utf8_lossy(&status.stderr)
    );
}

#[test]
fn build_at_a_commit_its_own_tag_names_follows_the_tag_below_it() {
    let work = scratch("tagged");
    let vault = work.join("vault");
    copy_tree(&repo().join("fixtures/vault"), &vault);
    git(&vault, &["init", "--quiet", "--initial-branch", "main"]);
    git(&vault, &["add", "-A"]);
    git(&vault, &["commit", "--quiet", "-m", "the fixture vault"]);
    let build = |version: &str| {
        let out = work.join(format!("release-{version}"));
        run(&[
            "build",
            "--source",
            vault.to_str().unwrap(),
            "--version",
            version,
            "--out",
            out.to_str().unwrap(),
        ])
    };

    // The first release, built at the commit its tag names.
    git(&vault, &["tag", "v0.1.0"]);
    let first = build("0.1.0");
    assert_eq!(
        first.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );

    // The next, tagged before it is built, follows v0.1.0 and not itself.
    let record = vault.join("records/capabilities/berth-upkeep.md");
    let text = std::fs::read_to_string(&record).unwrap();
    std::fs::write(&record, text.replace("Berth Upkeep", "Berth Care")).unwrap();
    git(&vault, &["commit", "--quiet", "-am", "rename a record"]);
    git(&vault, &["tag", "v0.2.0"]);
    let second = build("0.2.0");
    assert_eq!(
        second.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&second.stderr)
    );
    let changes = std::fs::read_to_string(work.join("release-0.2.0/CHANGES.md")).unwrap();
    assert!(changes.contains("Compared with 0.1.0"), "{changes}");

    // A version below an existing release tag is refused.
    let low = build("0.1.5");
    let _ = std::fs::remove_dir_all(&work);
    assert_eq!(low.status.code(), Some(3));
    assert!(problem(&low)["detail"].as_str().unwrap().contains("v0.2.0"));
}

/// Runs `check` on a copy of the fixture vault whose profile was edited,
/// and returns the exit code and the kinds of the findings.
fn check_with(name: &str, from: &str, to: &str) -> (Option<i32>, Vec<String>) {
    let vault = scratch(name);
    copy_tree(&repo().join("fixtures/vault"), &vault);
    let profile = vault.join("release-profile.yaml");
    let text = std::fs::read_to_string(&profile).unwrap();
    assert!(
        text.contains(from),
        "the fixture profile no longer holds '{from}'"
    );
    std::fs::write(&profile, text.replacen(from, to, 1)).unwrap();
    let output = run(&[
        "check",
        "--source",
        vault.to_str().unwrap(),
        "--format",
        "json",
    ]);
    let _ = std::fs::remove_dir_all(&vault);
    let kinds = document(&output)["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["title"].as_str().unwrap().to_owned())
        .collect();
    (output.status.code(), kinds)
}

#[test]
fn check_reports_a_contract_attribute_no_record_carries_and_the_ontology_does_not_define() {
    let (code, kinds) = check_with(
        "typo",
        "    contract:\n      - name\n      - level",
        "    contract:\n      - name\n      - levle",
    );
    assert_eq!(code, Some(1));
    assert!(
        kinds.contains(&"unknown contract attribute".to_owned()),
        "{kinds:?}"
    );
}

#[test]
fn check_reports_a_selected_type_with_no_records() {
    let (code, kinds) = check_with(
        "empty",
        "  roots:\n    - records",
        "  roots:\n    - records/constraints",
    );
    assert_eq!(code, Some(1));
    assert!(
        kinds.contains(&"no records selected".to_owned()),
        "{kinds:?}"
    );
}

#[test]
fn check_leaves_a_fault_in_a_mapping_to_the_output_that_owns_it() {
    let vault = scratch("shared-fault");
    copy_tree(&repo().join("fixtures/vault"), &vault);
    let profile = vault.join("release-profile.yaml");
    let text = std::fs::read_to_string(&profile).unwrap();
    let from = "outcome, tier, status]";
    assert!(
        text.contains(from),
        "the fixture profile no longer holds '{from}'"
    );
    std::fs::write(
        &profile,
        text.replacen(from, "outcome, tier, colour, status]", 1),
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
    let report = document(&output);
    let findings = report["findings"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert!(findings[0]["detail"].as_str().unwrap().contains("colour"));
}

#[test]
fn interface_command_line_user_defaults_come_before_the_built_in_ones_only() {
    let folder = scratch("settings");
    let file = folder.join("mif-release/config.toml");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let run = |settings: &str, arguments: &[&str]| {
        std::fs::write(&file, settings).unwrap();
        Command::new(env!("CARGO_BIN_EXE_mif-release"))
            .args(arguments)
            .env("XDG_CONFIG_HOME", &folder)
            .output()
            .unwrap()
    };
    let vault = repo().join("fixtures/vault");
    let settings = format!(
        "source = '{}'
format = 'pretty'",
        vault.display()
    );
    let output = run(&settings, &["check"]);
    assert_eq!(output.status.code(), Some(0));
    let printed = String::from_utf8(output.stdout).unwrap();
    let line = format!("--source {} (user default)", vault.display());
    assert!(printed.starts_with(&line), "{printed}");

    let output = run(&settings, &["check", "--format", "json"]);
    let checked = document(&output);
    assert_eq!(checked["ok"], true);
    assert_eq!(checked["userDefaults"]["source"], vault.to_str().unwrap());
    let nowhere = folder.to_str().unwrap();
    let output = run(&settings, &["check", "--source", nowhere]);
    assert_ne!(output.status.code(), Some(0));

    // Only what the definitions allow: not, for one, the version to build.
    for refused in [
        "version = '1.0.0'",
        "sauce = '.'",
        "format = 'xml'",
        "source = 1",
        "=",
    ] {
        let output = run(refused, &["describe"]);
        assert_eq!(output.status.code(), Some(4), "{refused}");
        assert!(
            problem(&output)["type"]
                .as_str()
                .unwrap()
                .ends_with("/user-config-invalid/v1")
        );
    }
    // A file that cannot be used stops only a command that needs it.
    let given = [
        ["--source", vault.to_str().unwrap()],
        ["--profile", "release-profile.yaml"],
        ["--consumers", "consumers.yaml"],
        ["--format", "json"],
    ];
    let given: Vec<&str> = std::iter::once("check").chain(given.concat()).collect();
    for arguments in [
        &["--help"][..],
        &["--version"],
        &["build", "--help"],
        &given,
    ] {
        let output = run("sauce = '.'", arguments);
        assert_eq!(output.status.code(), Some(0), "{arguments:?}");
    }
    assert!(
        document(&run("sauce = '.'", &given))
            .get("userDefaults")
            .is_none()
    );
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Git sets these variables for a hook and for `git rebase --exec`.
#[test]
fn the_variables_of_another_repository_do_not_lead_the_tool_there() {
    let work = scratch("git-variables");
    let bundle = work.join("mine/bundle");
    let other = work.join("other");
    for (at, top, tag) in [
        (&bundle, work.join("mine"), "v0.1.0"),
        (&other, other.clone(), "v9.0.0"),
    ] {
        copy_tree(&repo().join("fixtures/vault"), at);
        git(&top, &["init", "--quiet", "--initial-branch", "main"]);
        git(&top, &["add", "-A"]);
        git(&top, &["commit", "--quiet", "-m", "the fixture"]);
        git(&top, &["tag", tag]);
    }
    let run_in = |git_dir: PathBuf, arguments: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_mif-release"))
            .args(arguments)
            .args(["--source", bundle.to_str().unwrap()])
            .env("XDG_CONFIG_HOME", repo().join("fixtures"))
            .env("GIT_INDEX_FILE", git_dir.join("index"))
            .env("GIT_DIR", git_dir)
            .output()
            .unwrap()
    };
    let diff = document(&run_in(other.join(".git"), &["diff", "--format", "json"]));
    assert_eq!(diff["changes"]["previousVersion"], "0.1.0");
    let out = work.join("release");
    let arguments = [
        "build",
        "--version",
        "0.2.0",
        "--out",
        out.to_str().unwrap(),
    ];
    let built = run_in(work.join("mine/.git"), &arguments);
    assert_eq!(
        built.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let _ = std::fs::remove_dir_all(&work);
}
