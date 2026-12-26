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
        ("      definition: redefined\n      source: correction\n", 0),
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

    let ontology = std::fs::read_dir(dir.join("ontologies"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| {
            path.extension()
                .is_some_and(|extension| extension == "yaml")
        })
        .unwrap();
    let name = ontology.file_name().unwrap().to_str().unwrap();
    let text = std::fs::read_to_string(&ontology).unwrap();
    std::fs::write(&ontology, format!("{text}\n# edited\n")).unwrap();
    assert_not_committed(build(&root, "0.1.0"), name);
    git(&dir, &["add", "ontologies"]);
    assert_not_committed(build(&root, "0.1.0"), name);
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
