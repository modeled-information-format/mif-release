//! What a build reads and what it makes of it: git state and settings, links,
//! references, and the names a contract may use. Each test runs on a copy of
//! the fixture vault with one thing changed.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::path::{Path, PathBuf};

use mif_problem::ToProblem;
use mif_release_core::{BuildRequest, CoreError, Previous, Source};
use serde_json::{Value, json};

const REST: &str = "records/constraints/crew-rest.md";
const PROFILE: &str = "release-profile.yaml";

fn git(dir: &Path, arguments: &[&str]) {
    let mut all = vec![
        "-c",
        "user.name=fixture",
        "-c",
        "user.email=fixture@example.invalid",
        "-c",
        "init.defaultBranch=main",
    ];
    if !arguments.contains(&"-S") {
        all.extend(["-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false"]);
    }
    all.extend(arguments);
    common::run("git", &all, dir).unwrap();
}

fn vault(name: &str) -> PathBuf {
    let dir = common::scratch(name);
    common::copy_tree(&common::vault(), &dir);
    dir
}

fn commit(dir: &Path) {
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "--quiet", "-m", "a change"]);
}

fn committed_vault(name: &str) -> PathBuf {
    let dir = vault(name);
    git(&dir, &["init", "--quiet"]);
    commit(&dir);
    dir
}

fn replace(file: &Path, from: &str, to: &str) {
    let text = std::fs::read_to_string(file).unwrap();
    assert!(text.contains(from), "{} lacks {from:?}", file.display());
    std::fs::write(file, text.replacen(from, to, 1)).unwrap();
}

fn build(dir: &Path, version: &str) -> Result<PathBuf, CoreError> {
    let out = common::scratch(&format!(
        "{}-out-{version}",
        dir.file_name().unwrap().to_string_lossy()
    ));
    let request = BuildRequest {
        source: Source::at(dir),
        version: version.to_owned(),
        out: out.clone(),
        previous: Previous::NewestTag,
        identity: None,
    };
    mif_release_core::build(&request, &mif_release_emit::registry()).map(|_| out)
}

fn json_file(path: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

/// The title of each finding of `check`, with its detail.
fn findings(dir: &Path) -> Vec<(String, String)> {
    let report = mif_release_core::check(&Source::at(dir), &mif_release_emit::registry()).unwrap();
    report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| {
            let text = |field: &str| finding[field].as_str().unwrap().to_owned();
            (text("title"), text("detail"))
        })
        .collect()
}

fn diff(dir: &Path) -> Value {
    mif_release_core::diff(
        &Source::at(dir),
        &Previous::NewestTag,
        &mif_release_emit::registry(),
    )
    .unwrap()
}

fn assert_not_committed(result: Result<PathBuf, CoreError>, names: &str) {
    let problem = result.unwrap_err().to_problem();
    assert!(
        problem.problem_type.contains("source-not-committed"),
        "{problem:?}"
    );
    assert!(problem.detail.contains(names), "{}", problem.detail);
}

#[test]
fn a_file_git_ignores_or_is_told_not_to_show_stops_the_build() {
    let dir = committed_vault("ignored");
    // An ignored file the build does not read is no matter.
    std::fs::write(dir.join(".gitignore"), "hidden-*\n").unwrap();
    commit(&dir);
    std::fs::write(dir.join("hidden-notes.md"), "not a record").unwrap();
    build(&dir, "0.1.0").unwrap();

    let record = std::fs::read_to_string(dir.join(REST))
        .unwrap()
        .replace("64a5548b", "64a5548c")
        .replace("C-001", "C-901");
    let ignored = "records/constraints/hidden-rule.md";
    std::fs::write(dir.join(ignored), &record).unwrap();
    assert_not_committed(build(&dir, "0.1.0"), ignored);
    std::fs::remove_file(dir.join(ignored)).unwrap();

    git(&dir, &["config", "status.showUntrackedFiles", "no"]);
    std::fs::write(dir.join("records/constraints/new-rule.md"), record).unwrap();
    assert_not_committed(build(&dir, "0.1.0"), "new-rule.md");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_signed_commit_builds_when_git_is_set_to_show_signatures() {
    if !common::has_on_path("ssh-keygen") {
        common::may_skip("ssh-keygen");
        return;
    }
    let dir = vault("signed");
    let keys = common::scratch("signed-keys");
    common::run(
        "ssh-keygen",
        &["-q", "-t", "ed25519", "-N", "", "-f", "key"],
        &keys,
    )
    .unwrap();
    git(&dir, &["init", "--quiet"]);
    let key = keys.join("key.pub");
    let public = std::fs::read_to_string(&key).unwrap();
    let signers = keys.join("signers");
    std::fs::write(&signers, format!("fixture@example.invalid {public}")).unwrap();
    for (name, value) in [
        ("gpg.format", "ssh"),
        ("user.signingkey", key.to_str().unwrap()),
        ("gpg.ssh.allowedSignersFile", signers.to_str().unwrap()),
        ("log.showSignature", "true"),
    ] {
        git(&dir, &["config", name, value]);
    }
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "--quiet", "-S", "-m", "signed"]);
    build(&dir, "0.1.0").unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&keys);
}

#[test]
fn a_version_whose_tag_names_another_commit_is_refused() {
    let dir = committed_vault("taken");
    // An annotated tag is an object of its own, and names the commit.
    git(&dir, &["tag", "-a", "-m", "the first release", "v0.1.0"]);
    let first = build(&dir, "0.1.0").unwrap();
    git(&dir, &["tag", "v0.2.0"]);
    replace(&dir.join(REST), "\n---\n", "\n---\n\nA new line.\n");
    commit(&dir);

    let refusal = |previous: Previous, version: &str| {
        let request = BuildRequest {
            source: Source::at(&dir),
            version: version.to_owned(),
            out: common::scratch(&format!("taken-again-{version}")),
            previous,
            identity: None,
        };
        let error = mif_release_core::build(&request, &mif_release_emit::registry()).unwrap_err();
        assert!(!request.out.join("manifest.json").exists());
        error.to_string()
    };
    let given = refusal(Previous::Directory(first), "0.2.0");
    assert!(given.contains("v0.2.0 names the commit"), "{given}");
    git(&dir, &["tag", "-d", "v0.2.0"]);
    let found = refusal(Previous::NewestTag, "0.1.0");
    assert!(found.contains("v0.1.0 names the commit"), "{found}");
    // The version above it is free.
    build(&dir, "0.2.0").unwrap();
}

#[test]
fn a_pre_release_tag_is_not_a_release() {
    let dir = committed_vault("pre-release");
    git(&dir, &["tag", "v1.0.0-rc.1"]);
    assert_eq!(diff(&dir)["level"], "initial");
    build(&dir, "0.9.1").unwrap();
    build(&dir, "1.0.0").unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_tagged_tree_is_read_whole_and_by_two_comparisons_at_once() {
    let dir = committed_vault("attributes");
    std::fs::write(
        dir.join(".gitattributes"),
        format!("{REST} export-ignore\n*.md export-subst\n"),
    )
    .unwrap();
    commit(&dir);
    git(&dir, &["tag", "v0.1.0"]);
    let before = std::fs::read(dir.join(".git/index")).unwrap();
    std::thread::scope(|scope| {
        let runs: Vec<_> = (0..4).map(|_| scope.spawn(|| diff(&dir))).collect();
        for run in runs {
            let list = run.join().unwrap();
            assert_eq!(list["changes"], json!([]), "{list:#}");
        }
    });
    assert_eq!(before, std::fs::read(dir.join(".git/index")).unwrap());
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_link_is_followed_within_the_source_and_refused_out_of_it() {
    use std::os::unix::fs::symlink;
    let dir = vault("links");
    let outside = common::scratch("links-outside");
    std::fs::copy(dir.join(REST), outside.join("rule.md")).unwrap();
    // Within: a folder, a file, and a folder that holds the link itself.
    symlink("constraints", dir.join("records/again")).unwrap();
    symlink("constraints/crew-rest.md", dir.join("records/rest.md")).unwrap();
    symlink(".", dir.join("records/loop")).unwrap();
    assert_eq!(findings(&dir), []);
    symlink(&outside, dir.join("records/elsewhere")).unwrap();
    symlink(outside.join("rule.md"), dir.join("records/rule.md")).unwrap();
    let titles: Vec<String> = findings(&dir).into_iter().map(|(title, _)| title).collect();
    assert_eq!(titles, ["outside source", "outside source"]);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&outside);
}

#[cfg(unix)]
#[test]
fn a_registry_that_is_a_broken_link_is_an_error_and_an_absent_one_is_empty() {
    let dir = vault("registry");
    let registry = dir.join("consumers.yaml");
    std::fs::remove_file(&registry).unwrap();
    assert_eq!(findings(&dir), []);
    std::os::unix::fs::symlink("nowhere.yaml", &registry).unwrap();
    let error = mif_release_core::check(&Source::at(&dir), &mif_release_emit::registry());
    assert!(matches!(error, Err(CoreError::Io { .. })), "{error:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_relationship_of_the_document_may_name_its_target_by_path_or_by_key() {
    let dir = vault("paths");
    replace(
        &dir.join(PROFILE),
        "      attribute: scope\n      refersTo: notation\n",
        "      frontmatter: true\n",
    );
    for target in [
        "/records/capabilities/vessel-crewing.md",
        "/records/capabilities/no-such.md",
    ] {
        let rest = common::vault().join(REST);
        let text = std::fs::read_to_string(rest).unwrap().replacen(
            "entity:\n",
            &format!("relationships:\n  - type: constrains\n    target: {target}\nentity:\n"),
            1,
        );
        std::fs::write(dir.join(REST), text).unwrap();
        let unresolved = findings(&dir)
            .iter()
            .filter(|(title, _)| title == "unresolved reference")
            .count();
        assert_eq!(
            unresolved,
            usize::from(target.contains("no-such")),
            "{target}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn two_rules_that_read_one_source_may_end_at_different_types() {
    let dir = vault("two-ends");
    replace(
        &dir.join(PROFILE),
        "relationships:\n",
        "relationships:\n  - type: constrains\n    from: constraint\n    to: constraint\n    source:\n      attribute: scope\n      refersTo: notation\n    binding: true\n",
    );
    replace(&dir.join(REST), "    - VO.2\n", "    - VO.2\n    - C-002\n");
    // The fixture's knowledge output cannot roll up over the added rule; that
    // is another finding.
    let unresolved = || -> Vec<(String, String)> {
        let mut found = findings(&dir);
        found.retain(|(title, _)| title == "unresolved reference");
        found
    };
    assert_eq!(unresolved(), []);
    replace(&dir.join(REST), "    - C-002\n", "    - C-902\n");
    let found = unresolved();
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].1.contains("C-902"), "{found:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_successor_named_twice_is_one_successor() {
    let dir = committed_vault("successors");
    git(&dir, &["tag", "v0.1.0"]);
    replace(
        &dir.join(REST),
        "  status: active\n",
        "  status: retired\n  successors:\n    - C-002\n    - C-002\n",
    );
    let list = diff(&dir);
    assert_eq!(list["changes"][0]["kind"], "retired", "{list:#}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_contract_may_hold_the_notation_and_the_type_and_gets_their_values() {
    let dir = committed_vault("entity-id");
    replace(
        &dir.join(PROFILE),
        "      - statements\n",
        "      - statements\n      - entity_id\n      - entity_type\n",
    );
    commit(&dir);
    let out = build(&dir, "0.1.0").unwrap();
    let index = json_file(&out.join("index.json"));
    let rest = index["records"]
        .as_array()
        .unwrap()
        .iter()
        .find(|record| record["notation"] == "C-001")
        .unwrap();
    assert_eq!(rest["attributes"]["entity_id"], "C-001");
    assert_eq!(rest["attributes"]["entity_type"], "constraint");
    git(&dir, &["tag", "v0.1.0"]);

    // A new notation is one change, not one for the field and one for the
    // attribute.
    replace(&dir.join(REST), "C-001", "C-801");
    let list = diff(&dir);
    assert_eq!(list["changes"].as_array().unwrap().len(), 1, "{list:#}");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn a_contract_attribute_with_the_name_of_another_field_is_refused() {
    let dir = vault("names");
    replace(
        &dir.join(PROFILE),
        "      - statements\n",
        "      - statements\n      - successors\n",
    );
    // The field is made from the attribute of that name.
    assert_eq!(findings(&dir), []);
    replace(
        &dir.join(PROFILE),
        "      - statements\n",
        "      - statements\n      - type\n      - bound\n",
    );
    let found = findings(&dir);
    for name in ["type", "bound"] {
        let text = format!("names {name}, which is the name of a field");
        assert!(
            found
                .iter()
                .any(|(title, detail)| title == "invalid profile" && detail.contains(&text)),
            "{found:?}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Changes one file of a release and brings its entry in the manifest up to
/// date, as the tool that wrote it would have.
fn rewrite(out: &Path, path: &str, change: impl Fn(&mut Value)) {
    let mut value = json_file(&out.join(path));
    change(&mut value);
    let bytes = mif_release_core::text::json_bytes(&value);
    std::fs::write(out.join(path), &bytes).unwrap();
    let mut manifest = json_file(&out.join("manifest.json"));
    let files = manifest["files"].as_array_mut().unwrap();
    if let Some(entry) = files.iter_mut().find(|file| file["path"] == path) {
        entry["size"] = json!(bytes.len());
        entry["sha256"] = json!(mif_release_core::text::sha256(&bytes));
        let bytes = mif_release_core::text::json_bytes(&manifest);
        std::fs::write(out.join("manifest.json"), bytes).unwrap();
    }
}

#[test]
fn verify_reads_a_later_minor_format_and_ignores_what_it_does_not_know() {
    let out = common::scratch("later");
    common::build_fixture(&out);
    let verify = || mif_release_core::verify(&out, &mif_release_emit::registry()).unwrap();
    let add = |value: &mut Value| value["added"] = json!("by a later version");
    let change = json!({
        "kind": "reworded", "level": "minor", "breaking": false,
        "summary": "A kind of change this build does not know.", "consumers": [],
    });
    rewrite(&out, "manifest.json", add);
    rewrite(&out, "index.json", add);
    rewrite(&out, "changes.json", |value| {
        value["changes"] = json!([change]);
    });
    // In this build's own version the fields and the kind are faults.
    assert_eq!(verify()["ok"], false);
    let later = |value: &mut Value| value["formatVersion"] = json!("0.9.0");
    rewrite(&out, "manifest.json", later);
    let report = verify();
    assert_eq!(report["checks"][0]["findings"], json!([]), "{report:#}");
    assert_eq!(report["ok"], true, "{report:#}");
    // What is wrong in any version is still found.
    rewrite(&out, "manifest.json", |value| {
        value["release"]["date"] = json!("yesterday");
    });
    assert_eq!(verify()["ok"], false);
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn verify_of_a_manifest_without_a_version_prints_a_valid_document() {
    let out = common::scratch("no-version");
    common::build_fixture(&out);
    for version in [json!(null), json!("one"), json!("1.0.0-rc.1")] {
        rewrite(&out, "manifest.json", |value| {
            value["release"]["version"] = version.clone();
        });
        let mut document = mif_release_core::verify(&out, &mif_release_emit::registry()).unwrap();
        assert_eq!(document["ok"], false);
        assert_eq!(document["version"], json!(null));
        document["command"] = json!("verify");
        mif_release_core::schema::validate("cli-output.schema.json", &document).unwrap();
    }
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn a_status_attribute_of_another_name_carries_the_release_status() {
    let root = common::vault().with_file_name("vault-tool-lending");
    let model = mif_release_core::model(
        &Source::at(root),
        common::fixture_model().identity,
        &mif_release_emit::registry(),
    )
    .unwrap();
    for record in &model.records {
        assert_eq!(
            model.field(record, "state"),
            Some(json!(record.status.as_str()))
        );
    }
}

#[test]
fn release_tags_are_found_when_git_is_set_to_print_columns() {
    let dir = committed_vault("columns");
    for tag in ["v0.1.0", "v0.2.0", "v0.3.0"] {
        git(&dir, &["tag", tag]);
    }
    git(&dir, &["config", "column.ui", "always"]);
    assert_eq!(diff(&dir)["previousVersion"], "0.3.0");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The details of the `invalid profile` findings after one change to the
/// fixture's profile.
fn profile_faults(name: &str, from: &str, to: &str) -> Vec<String> {
    let dir = vault(name);
    replace(&dir.join(PROFILE), from, to);
    let mut found = findings(&dir);
    found.retain(|(title, _)| title == "invalid profile");
    let _ = std::fs::remove_dir_all(&dir);
    found.into_iter().map(|(_, detail)| detail).collect()
}

#[test]
fn check_refuses_a_kind_of_change_that_does_not_fit_its_attribute() {
    let from = "      definition: redefined\n";
    for (index, (line, faults)) in [
        ("      definition: correction\n", 1),
        ("      definition: retired\n", 1),
        ("      definition: output-added\n", 1),
        ("      definition: attribute-changed\n", 0),
        // Outside the contract, a correction is what it is.
        ("      definition: redefined\n      health: correction\n", 0),
    ]
    .into_iter()
    .enumerate()
    {
        let found = profile_faults(&format!("kinds-{index}"), from, line);
        assert_eq!(found.len(), faults, "{line}: {found:?}");
    }
}

#[test]
fn check_refuses_an_attribute_in_the_contract_and_under_omit() {
    let found = profile_faults("omit", "    omit: []\n", "    omit: [outcome]\n");
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("outcome"), "{found:?}");
}

#[test]
fn check_refuses_a_reference_attribute_no_record_can_carry() {
    for (index, (from, to)) in [
        ("      attribute: scope\n", "      attribute: scpoe\n"),
        ("      attribute: parent_id\n", "      attribute: parnet\n"),
    ]
    .into_iter()
    .enumerate()
    {
        let found = profile_faults(&format!("misspelled-{index}"), from, to);
        let name = to.trim().trim_start_matches("attribute: ");
        assert!(
            found.iter().any(|detail| detail.contains(name)),
            "{name}: {found:?}"
        );
    }
}

#[test]
fn a_registry_for_another_major_version_is_refused() {
    let dir = vault("registry-version");
    let text = std::fs::read_to_string(dir.join("consumers.yaml")).unwrap();
    let line = text
        .lines()
        .find(|line| line.starts_with("interfaceVersion:"))
        .unwrap();
    replace(&dir.join("consumers.yaml"), line, "interfaceVersion: 7.0.0");
    let titles: Vec<String> = findings(&dir).into_iter().map(|(title, _)| title).collect();
    assert_eq!(titles, ["unsupported interface version"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_tag_that_todays_rules_refuse_can_still_be_followed() {
    let dir = vault("old-tag");
    let good = std::fs::read_to_string(dir.join(PROFILE)).unwrap();
    replace(
        &dir.join(PROFILE),
        "      - statements\n",
        "      - statements\n      - type\n",
    );
    git(&dir, &["init", "--quiet"]);
    commit(&dir);
    git(&dir, &["tag", "v0.1.0"]);
    std::fs::write(dir.join(PROFILE), good).unwrap();
    commit(&dir);
    assert_eq!(diff(&dir)["previousVersion"], "0.1.0");

    // Records that cannot be read as they were stop it, and the tag is named.
    replace(&dir.join(REST), "    - VO.2\n", "    - VO.902\n");
    commit(&dir);
    git(&dir, &["tag", "v0.2.0"]);
    replace(&dir.join(REST), "    - VO.902\n", "    - VO.2\n");
    commit(&dir);
    let error = mif_release_core::diff(
        &Source::at(&dir),
        &Previous::NewestTag,
        &mif_release_emit::registry(),
    )
    .unwrap_err()
    .to_string();
    assert!(
        error.contains("v0.2.0") && error.contains("--previous"),
        "{error}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_change_outside_the_source_root_that_the_build_reads_stops_it() {
    let dir = common::scratch("monorepo");
    let root = dir.join("vault");
    common::copy_tree(&common::vault(), &root);
    std::fs::rename(root.join("ontologies"), dir.join("ontologies")).unwrap();
    replace(
        &root.join(PROFILE),
        "corpus: ontologies",
        "corpus: ../ontologies",
    );
    std::fs::write(dir.join("notes.md"), "one").unwrap();
    git(&dir, &["init", "--quiet"]);
    commit(&dir);
    // A change the build does not read is no matter.
    std::fs::write(dir.join("notes.md"), "two").unwrap();
    build(&root, "0.1.0").unwrap();

    let ontology = dir.join("ontologies/mif-base.ontology.yaml");
    let text = std::fs::read_to_string(&ontology).unwrap();
    replace(&ontology, "description: \"", "description: \"Later. ");
    assert_not_committed(build(&root, "0.1.0"), "../ontologies differs");
    git(&dir, &["add", "ontologies"]);
    assert_not_committed(build(&root, "0.1.0"), "../ontologies differs");
    std::fs::write(&ontology, &text).unwrap();
    git(&dir, &["add", "ontologies"]);
    build(&root, "0.1.1").unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_corpus_in_a_submodule_is_held_to_the_commit_of_the_submodule() {
    let corpus = common::scratch("submodule-corpus");
    common::copy_tree(&common::vault().join("ontologies"), &corpus);
    git(&corpus, &["init", "--quiet"]);
    commit(&corpus);
    let dir = vault("submodule");
    std::fs::remove_dir_all(dir.join("ontologies")).unwrap();
    git(&dir, &["init", "--quiet"]);
    git(
        &dir,
        &[
            "-c",
            "protocol.file.allow=always",
            "submodule",
            "--quiet",
            "add",
            corpus.to_str().unwrap(),
            "ontologies",
        ],
    );
    commit(&dir);
    build(&dir, "0.1.0").unwrap();
    std::fs::write(dir.join("ontologies/new.ontology.yaml"), "{}").unwrap();
    git(&dir, &["config", "submodule.ontologies.ignore", "all"]);
    assert!(build(&dir, "0.1.1").is_err());
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&corpus);
}

#[cfg(unix)]
#[test]
fn a_root_that_passes_through_a_link_out_of_the_source_is_refused() {
    let dir = vault("root-link");
    let outside = common::scratch("root-link-outside");
    common::copy_tree(&dir.join("records"), &outside.join("sub"));
    std::os::unix::fs::symlink(&outside, dir.join("link")).unwrap();
    replace(
        &dir.join(PROFILE),
        "    - records\n",
        "    - records\n    - link/sub\n",
    );
    let titles: Vec<String> = findings(&dir).into_iter().map(|(title, _)| title).collect();
    assert_eq!(titles, ["outside source"]);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&outside);
}

#[cfg(unix)]
#[test]
fn a_release_that_holds_a_link_is_not_read() {
    use std::os::unix::fs::symlink;
    let out = common::scratch("release-link");
    common::build_fixture(&out);
    for target in [".", "/etc/hosts"] {
        let link = out.join("graph/link");
        symlink(target, &link).unwrap();
        let error = mif_release_core::verify(&out, &mif_release_emit::registry()).unwrap_err();
        assert!(matches!(error, CoreError::Input { .. }), "{error:?}");
        std::fs::remove_file(&link).unwrap();
    }
    let _ = std::fs::remove_dir_all(&out);
}

/// Moves the ontologies of the fixture into a repository of their own and
/// adds it to `dir` as the submodule `ontologies`.
fn with_ontology_submodule(name: &str) -> (PathBuf, PathBuf) {
    let corpus = common::scratch(&format!("{name}-corpus"));
    common::copy_tree(&common::vault().join("ontologies"), &corpus);
    git(&corpus, &["init", "--quiet"]);
    commit(&corpus);
    let dir = vault(name);
    std::fs::remove_dir_all(dir.join("ontologies")).unwrap();
    git(&dir, &["init", "--quiet"]);
    let add = ["submodule", "--quiet", "add"];
    let mut all = vec!["-c", "protocol.file.allow=always"];
    all.extend(add);
    all.extend([corpus.to_str().unwrap(), "ontologies"]);
    git(&dir, &all);
    commit(&dir);
    (dir, corpus)
}

#[test]
fn a_file_git_was_told_not_to_look_at_stops_the_build() {
    for flag in ["--skip-worktree", "--assume-unchanged"] {
        let dir = committed_vault(&format!("hidden{flag}"));
        git(&dir, &["update-index", flag, PROFILE, REST]);
        build(&dir, "0.1.0").unwrap();
        let text = std::fs::read_to_string(dir.join(PROFILE)).unwrap();
        replace(&dir.join(PROFILE), "      - outcome\n", "");
        assert_not_committed(build(&dir, "0.1.1"), PROFILE);
        std::fs::write(dir.join(PROFILE), text).unwrap();
        // A record that is not there is a change as well.
        std::fs::remove_file(dir.join(REST)).unwrap();
        assert_not_committed(build(&dir, "0.1.1"), REST);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(unix)]
#[test]
fn a_link_git_ignores_stops_the_build() {
    let dir = vault("ignored-link");
    std::fs::rename(dir.join("consumers.yaml"), dir.join("registry.yaml")).unwrap();
    std::fs::create_dir(dir.join("kept")).unwrap();
    std::fs::rename(dir.join(REST), dir.join("kept/crew-rest.md")).unwrap();
    std::fs::write(
        dir.join(".gitignore"),
        format!("/consumers.yaml\n/{REST}\n"),
    )
    .unwrap();
    git(&dir, &["init", "--quiet"]);
    commit(&dir);
    std::os::unix::fs::symlink("registry.yaml", dir.join("consumers.yaml")).unwrap();
    std::os::unix::fs::symlink("../../kept/crew-rest.md", dir.join(REST)).unwrap();
    assert_not_committed(build(&dir, "0.1.0"), "consumers.yaml");
    git(&dir, &["add", "-f", "consumers.yaml"]);
    git(&dir, &["commit", "--quiet", "-m", "the registry"]);
    // The link to the record is the only one left that no commit holds.
    assert_not_committed(build(&dir, "0.1.0"), "kept/crew-rest.md");
    git(&dir, &["add", "-f", REST]);
    // Staged is not committed.
    assert_not_committed(build(&dir, "0.1.0"), "");
    git(&dir, &["commit", "--quiet", "-m", "the record"]);
    build(&dir, "0.1.0").unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_submodule_at_another_commit_than_the_recorded_one_stops_the_build() {
    let (dir, corpus) = with_ontology_submodule("moved-submodule");
    let inside = dir.join("ontologies");
    // A definition the build reads. The outer repository is told not to say
    // that the submodule moved.
    git(&dir, &["config", "submodule.ontologies.ignore", "all"]);
    replace(
        &inside.join("mif-base.ontology.yaml"),
        "description: \"",
        "description: \"Later. ",
    );
    commit(&inside);
    assert_not_committed(build(&dir, "0.1.0"), "ontologies");
    commit(&dir);
    build(&dir, "0.1.0").unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&corpus);
}

#[test]
fn a_tag_is_read_with_its_submodules_at_the_commits_it_records() {
    let (dir, corpus) = with_ontology_submodule("tagged-submodule");
    git(&dir, &["tag", "v0.1.0"]);
    assert_eq!(diff(&dir)["level"], "none");

    // Where the recorded commit is not to be had, the error says so.
    git(&dir, &["rm", "--quiet", "-f", "ontologies"]);
    common::copy_tree(&common::vault().join("ontologies"), &dir.join("ontologies"));
    commit(&dir);
    let error = compare(&dir, PROFILE).unwrap_err().to_string();
    assert!(error.contains("submodule ontologies"), "{error}");
    assert!(
        error.contains("v0.1.0") && error.contains("--previous"),
        "{error}"
    );
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&corpus);
}

fn compare(dir: &Path, profile: impl Into<PathBuf>) -> Result<Value, CoreError> {
    let mut source = Source::at(dir);
    source.profile = profile.into();
    mif_release_core::diff(&source, &Previous::NewestTag, &mif_release_emit::registry())
}

#[test]
fn an_absolute_profile_path_reads_the_profile_of_the_tag() {
    let dir = committed_vault("absolute-profile");
    git(&dir, &["tag", "v0.1.0"]);
    replace(&dir.join(PROFILE), "      - outcome\n", "");
    let relative = compare(&dir, PROFILE).unwrap();
    assert_eq!(relative["level"], "major");
    assert_eq!(compare(&dir, dir.join(PROFILE)).unwrap(), relative);

    let elsewhere = common::scratch("absolute-profile-elsewhere");
    std::fs::copy(dir.join(PROFILE), elsewhere.join(PROFILE)).unwrap();
    let error = compare(&dir, elsewhere.join(PROFILE))
        .unwrap_err()
        .to_string();
    assert!(error.contains("outside the repository"), "{error}");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&elsewhere);
}

#[test]
fn an_absolute_corpus_is_refused() {
    let dir = vault("absolute-corpus");
    let to = format!("  corpus: {}\n", dir.join("ontologies").display());
    replace(&dir.join(PROFILE), "  corpus: ontologies\n", &to);
    let found = findings(&dir);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].1.contains("absolute"), "{found:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_tag_is_followed_whatever_its_registry_and_named_when_it_has_no_profile() {
    let dir = vault("tag-registry");
    let registry = std::fs::read_to_string(dir.join("consumers.yaml")).unwrap();
    let profile = std::fs::read_to_string(dir.join(PROFILE)).unwrap();
    std::fs::write(dir.join("consumers.yaml"), "no: registry\n").unwrap();
    git(&dir, &["init", "--quiet"]);
    commit(&dir);
    git(&dir, &["tag", "v0.1.0"]);
    std::fs::write(dir.join("consumers.yaml"), registry).unwrap();
    assert_eq!(diff(&dir)["level"], "none");

    std::fs::remove_file(dir.join(PROFILE)).unwrap();
    commit(&dir);
    git(&dir, &["tag", "v1.0.0"]);
    std::fs::write(dir.join(PROFILE), profile).unwrap();
    let error = compare(&dir, PROFILE).unwrap_err().to_string();
    for part in ["v1.0.0", PROFILE, "--previous", "release.tagPrefix"] {
        assert!(error.contains(part), "{part}: {error}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_previous_release_with_an_invalid_index_is_refused() {
    let dir = committed_vault("bad-index");
    let out = build(&dir, "0.1.0").unwrap();
    let file = out.join("index.json");
    let good = json_file(&file);
    let compare = |index: &Value| {
        std::fs::write(&file, serde_json::to_vec(index).unwrap()).unwrap();
        mif_release_core::diff(
            &Source::at(&dir),
            &Previous::Directory(out.clone()),
            &mif_release_emit::registry(),
        )
    };
    assert_eq!(compare(&good).unwrap()["level"], "none");
    for (field, value) in [("version", "v0.1.0"), ("formatVersion", "9.0.0")] {
        let mut bad = good.clone();
        bad[field] = json!(value);
        let error = compare(&bad).unwrap_err();
        assert!(matches!(error, CoreError::Input { .. }), "{field}: {error}");
        assert!(error.to_string().contains("index.json"), "{error}");
    }
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn a_source_folder_whose_name_ends_with_a_space_is_read() {
    let outer = common::scratch("spaced");
    let dir = outer.join("vault ");
    common::copy_tree(&common::vault(), &dir);
    git(&outer, &["init", "--quiet"]);
    commit(&outer);
    git(&outer, &["tag", "v0.1.0"]);
    assert_eq!(diff(&dir)["level"], "none");
    let _ = std::fs::remove_dir_all(&outer);
}

#[test]
fn a_relationship_two_rules_read_is_one_and_binds_when_either_does() {
    let dir = vault("two-rules");
    let profile = std::fs::read_to_string(dir.join(PROFILE)).unwrap();
    let start = profile.find("\nrelationships:\n").unwrap() + "\nrelationships:\n".len();
    let first = profile[start..].find("  - type:").unwrap() + start;
    let rest = &profile[first + 4..];
    let end = rest
        .find("\n  - ")
        .unwrap_or_else(|| rest.find("\n\n").unwrap_or(rest.len()));
    let rule = &profile[first..first + 4 + end];
    assert!(rule.contains("binding: true"), "{rule}");
    let twin = rule.replace("binding: true", "binding: false");
    let text = format!(
        "{}{rule}\n{twin}{}",
        &profile[..first],
        &profile[first + 4 + end..]
    );
    std::fs::write(dir.join(PROFILE), text).unwrap();
    let registry = mif_release_emit::registry();
    let twice = mif_release_core::source::read(&Source::at(&dir), &registry).unwrap();
    let once = mif_release_core::source::read(&Source::at(common::vault()), &registry).unwrap();
    assert_eq!(twice.relationships, once.relationships);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_hierarchy_that_leaves_the_profile_is_reported() {
    let dir = committed_vault("no-parent");
    git(&dir, &["tag", "v0.1.0"]);
    replace(
        &dir.join(PROFILE),
        "    parent:\n      attribute: parent_id\n      refersTo: notation\n",
        "",
    );
    let list = diff(&dir);
    let changes = list["changes"].as_array().unwrap();
    assert!(!changes.is_empty());
    for change in changes {
        assert_eq!(change["kind"], "moved", "{change}");
        assert_eq!(change["attribute"], "parent_id");
        assert!(change["to"].is_null());
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_registry_outside_the_repository_stops_the_build() {
    let dir = committed_vault("outside-registry");
    let elsewhere = common::scratch("outside-registry-elsewhere");
    let build_with = |registry: PathBuf| {
        let mut source = Source::at(&dir);
        source.consumers = registry;
        let request = BuildRequest {
            source,
            version: "0.1.0".to_owned(),
            out: common::scratch("outside-registry-out"),
            previous: Previous::NewestTag,
            identity: None,
        };
        mif_release_core::build(&request, &mif_release_emit::registry()).map(|_| dir.clone())
    };
    build_with(dir.join("consumers.yaml")).unwrap();
    let outside = elsewhere.join("consumers.yaml");
    std::fs::copy(dir.join("consumers.yaml"), &outside).unwrap();
    assert_not_committed(build_with(outside), "outside the repository");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&elsewhere);
}

#[cfg(unix)]
#[test]
fn a_committed_link_that_leads_out_of_the_repository_is_not_the_commit() {
    for name in [
        PROFILE,
        "consumers.yaml",
        "ontologies",
        "ontologies/mif-base.ontology.yaml",
    ] {
        let dir = vault("link-out");
        let elsewhere = common::scratch("link-out-elsewhere").join("live");
        std::fs::rename(dir.join(name), &elsewhere).unwrap();
        std::os::unix::fs::symlink(&elsewhere, dir.join(name)).unwrap();
        git(&dir, &["init", "--quiet"]);
        commit(&dir);
        assert_not_committed(build(&dir, "0.1.0"), "leads out of the repository");
        if name != "consumers.yaml" {
            // Nor does it stand for the release a tag names.
            git(&dir, &["tag", "v0.1.0"]);
            let error = compare(&dir, PROFILE).unwrap_err().to_string();
            assert!(
                error.contains("leads out") && error.contains("v0.1.0"),
                "{error}"
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn a_submodule_that_is_not_checked_out_stops_a_build_that_may_read_it() {
    let (dir, corpus) = with_ontology_submodule("not-checked-out");
    // The ontologies stay; a second submodule holds one of the records.
    let records = common::scratch("not-checked-out-records");
    std::fs::rename(dir.join(REST), records.join("crew-rest.md")).unwrap();
    git(&records, &["init", "--quiet"]);
    commit(&records);
    let add = |to: &str| {
        let from = records.to_str().unwrap();
        let all = [
            "-c",
            "protocol.file.allow=always",
            "submodule",
            "--quiet",
            "add",
            from,
            to,
        ];
        git(&dir, &all);
    };
    add("records/more");
    add("theme");
    commit(&dir);
    build(&dir, "0.1.0").unwrap();
    // One outside the selected folders is no matter.
    git(&dir, &["submodule", "--quiet", "deinit", "-f", "theme"]);
    build(&dir, "0.1.0").unwrap();
    git(
        &dir,
        &["submodule", "--quiet", "deinit", "-f", "records/more"],
    );
    assert_not_committed(
        build(&dir, "0.1.0"),
        "git submodule update --init records/more",
    );
    for used in [&dir, &corpus, &records] {
        let _ = std::fs::remove_dir_all(used);
    }
}

#[test]
fn a_fault_of_the_registry_is_a_finding_and_not_a_missing_commit() {
    let dir = vault("registry-fault");
    replace(
        &dir.join("consumers.yaml"),
        "[name, definition, tier]",
        "[name, definitoin, tier]",
    );
    git(&dir, &["init", "--quiet"]);
    commit(&dir);
    let error = build(&dir, "0.1.0").unwrap_err();
    assert!(matches!(error, CoreError::Findings { .. }), "{error}");
    assert!(error.to_string().contains("definitoin"), "{error}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_reference_that_is_a_number_is_a_finding() {
    for (file, from, to, attribute) in [
        (
            "records/constraints/paper-manifest.md",
            "    - C-002\n",
            "    - 1.2\n",
            "successors",
        ),
        (
            "records/capabilities/berth-upkeep.md",
            "  parent_id: HM\n",
            "  parent_id: 1.2\n",
            "parent_id",
        ),
        (
            REST,
            "  hardness: hard\n",
            "  hardness: hard\n  former_ids: [C-900, 1.2]\n",
            "former_ids",
        ),
    ] {
        let dir = vault("number");
        replace(&dir.join(file), from, to);
        let found = findings(&dir);
        assert!(
            found
                .iter()
                .any(|(title, detail)| title == "unresolved reference"
                    && detail.starts_with(attribute)
                    && detail.contains("not text")),
            "{attribute}: {found:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn check_refuses_what_a_profile_names_and_no_release_can_honor() {
    for (index, (from, to, says)) in [
        (
            "    omit: []\n",
            "    omit: [entity_id]\n",
            "cannot be left out",
        ),
        (
            "    omit: []\n",
            "    omit: [outcmoe]\n",
            "omit of business-capability names outcmoe",
        ),
        (
            "      name: renamed\n",
            "      nmae: renamed\n",
            "changes of business-capability names nmae",
        ),
        (
            "    - records\n",
            "    - /records\n",
            "/records is an absolute path",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let dir = vault(&format!("unhonored-{index}"));
        std::fs::create_dir_all(dir.join("records")).unwrap();
        let to = to.replace("/records", &format!("{}/records", dir.display()));
        replace(&dir.join(PROFILE), from, &to);
        let found = findings(&dir);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].0, "invalid profile");
        assert!(found[0].1.contains(says), "{found:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // An attribute that only a record carries, and that the profile leaves out.
    let dir = vault("honored");
    replace(
        &dir.join(REST),
        "  hardness: hard\n",
        "  hardness: hard\n  draft_note: internal\n",
    );
    let profile = std::fs::read_to_string(dir.join(PROFILE)).unwrap();
    let last = profile.rfind("    omit: []").unwrap();
    let text = format!(
        "{}    omit: [draft_note]{}",
        &profile[..last],
        &profile[last + 12..]
    );
    std::fs::write(dir.join(PROFILE), text).unwrap();
    assert_eq!(findings(&dir), Vec::<(String, String)>::new());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_status_that_is_not_text_is_not_called_absent() {
    let dir = vault("status-number");
    replace(&dir.join(REST), "  status: active\n", "  status: true\n");
    let found = findings(&dir);
    let status = found
        .iter()
        .find(|(title, _)| title == "unmapped status")
        .unwrap();
    assert!(status.1.contains("true, which is not text"), "{found:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_values_of_an_attribute_that_is_left_out_are_not_in_the_change_list() {
    let dir = committed_vault("left-out");
    git(&dir, &["tag", "v0.1.0"]);
    let profile = dir.join(PROFILE);
    replace(&profile, "      - outcome\n", "");
    replace(&profile, "    omit: []\n", "    omit: [outcome]\n");
    replace(
        &profile,
        "      definition: redefined\n",
        "      definition: redefined\n      outcome: redefined\n",
    );
    let list = diff(&dir);
    let changes = list["changes"].as_array().unwrap();
    assert!(
        changes
            .iter()
            .any(|change| change["kind"] == "contract-attribute-removed")
    );
    assert!(
        !list
            .to_string()
            .contains("Every berth passes its inspection")
    );
    let registry = mif_release_emit::registry();
    let read = mif_release_core::source::read(&Source::at(&dir), &registry).unwrap();
    let index = mif_release_core::index::Index::of(
        &read.profile,
        &read.records,
        &read.relationships,
        "0.2.0",
        &registry,
    );
    assert!(!index.records.is_empty());
    assert!(
        index
            .records
            .iter()
            .all(|r| !r.attributes.contains_key("outcome"))
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_local_replacement_of_a_commit_is_not_the_commit() {
    let dir = committed_vault("replaced");
    let record = dir.join("records/capabilities/berth-upkeep.md");
    replace(&record, "Berth Upkeep", "Berth Care");
    commit(&dir);
    git(&dir, &["replace", "HEAD~1", "HEAD"]);
    // The folder now holds the files of the second commit, under the first.
    git(&dir, &["checkout", "--quiet", "HEAD~1"]);
    assert!(
        std::fs::read_to_string(&record)
            .unwrap()
            .contains("Berth Care")
    );
    assert_not_committed(build(&dir, "0.1.0"), "berth-upkeep.md");
    let _ = std::fs::remove_dir_all(&dir);
}
