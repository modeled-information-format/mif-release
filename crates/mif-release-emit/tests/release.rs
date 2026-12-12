//! The fixture release: built, compared with the committed expected result
//! byte for byte, verified, and checked with outside tools.
//!
//! Run with `UPDATE_EXPECTED=1` to write the expected result after a
//! deliberate change to what an output writes.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use mif_release_core::schema::validate;
use serde_json::Value;

fn expected_dir() -> std::path::PathBuf {
    common::repo().join("fixtures/expected/release")
}

#[test]
fn the_fixture_release_matches_the_committed_expected_result() {
    let out = common::scratch("golden");
    common::build_fixture(&out);
    let built = common::files(&out);
    if std::env::var("UPDATE_EXPECTED").is_ok_and(|value| value == "1") {
        let _ = std::fs::remove_dir_all(expected_dir());
        common::copy_tree(&out, &expected_dir());
    }
    let expected = common::files(&expected_dir());
    let _ = std::fs::remove_dir_all(&out);
    let differing: Vec<&String> = built
        .keys()
        .chain(expected.keys())
        .filter(|path| built.get(*path) != expected.get(*path))
        .collect();
    assert!(
        differing.is_empty(),
        "the fixture release differs from fixtures/expected/release in {differing:?}. If the change is meant, run the tests once with UPDATE_EXPECTED=1 and commit the result."
    );
}

/// The second committed release, which the loaders' tests carry after the
/// first.
#[test]
fn the_next_fixture_release_matches_the_committed_expected_result_and_verifies() {
    let out = common::scratch("golden-next");
    common::build_next_fixture(&out);
    let expected_dir = common::repo().join("fixtures/expected/release-next");
    if std::env::var("UPDATE_EXPECTED").is_ok_and(|value| value == "1") {
        let _ = std::fs::remove_dir_all(&expected_dir);
        common::copy_tree(&out, &expected_dir);
    }
    let report = mif_release_core::verify(&out, &mif_release_emit::registry()).unwrap();
    let (built, expected) = (common::files(&out), common::files(&expected_dir));
    let _ = std::fs::remove_dir_all(&out);
    assert_eq!(report["ok"], true, "{report:#}");
    let differing: Vec<&String> = built
        .keys()
        .chain(expected.keys())
        .filter(|path| built.get(*path) != expected.get(*path))
        .collect();
    assert!(
        differing.is_empty(),
        "the next fixture release differs from fixtures/expected/release-next in {differing:?}. If the change is meant, run the tests once with UPDATE_EXPECTED=1 and commit the result."
    );
}

#[test]
fn the_fixture_release_builds_twice_to_identical_bytes_and_verifies() {
    let (first, second) = (common::scratch("twice-a"), common::scratch("twice-b"));
    let (a, b) = (
        common::build_fixture(&first),
        common::build_fixture(&second),
    );
    assert_eq!(a["manifestSha256"], b["manifestSha256"]);
    assert_eq!(common::files(&first), common::files(&second));

    let registry = mif_release_emit::registry();
    let report = mif_release_core::verify(&first, &registry).unwrap();
    let mut document = serde_json::json!({ "command": "verify" });
    document
        .as_object_mut()
        .unwrap()
        .extend(report.as_object().unwrap().clone());
    validate("cli-output.schema.json", &document).unwrap();
    assert_eq!(report["ok"], true, "{report:#}");
    let checked: Vec<&str> = report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    for name in mif_release_emit::registered_outputs()
        .iter()
        .map(|d| d["name"].as_str().unwrap().to_owned())
    {
        assert!(
            checked.contains(&name.as_str()),
            "verify ran no check for {name}"
        );
    }

    // A release that was changed after it was built does not verify.
    let table = second.join("tables/constraint.csv");
    let mut text = std::fs::read_to_string(&table).unwrap();
    text.push_str("extra\n");
    std::fs::write(&table, text).unwrap();
    std::fs::write(second.join("stray.txt"), "stray").unwrap();
    let report = mif_release_core::verify(&second, &registry).unwrap();
    assert_eq!(report["ok"], false);
    let kinds: Vec<String> = report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|check| check["findings"].as_array().unwrap().clone())
        .map(|finding| finding["title"].as_str().unwrap().to_owned())
        .collect();
    assert!(kinds.contains(&"checksum mismatch".to_owned()), "{kinds:?}");
    assert!(kinds.contains(&"unlisted file".to_owned()), "{kinds:?}");
    let _ = std::fs::remove_dir_all(&first);
    let _ = std::fs::remove_dir_all(&second);
}

#[test]
fn every_output_file_validates_against_its_schema() {
    let out = common::scratch("schemas");
    common::build_fixture(&out);
    let json = |path: &str| -> Value {
        serde_json::from_slice(&std::fs::read(out.join(path)).unwrap()).unwrap()
    };
    validate("manifest.schema.json", &json("manifest.json")).unwrap();
    validate("changes.schema.json", &json("changes.json")).unwrap();
    validate("index.schema.json", &json("index.json")).unwrap();
    let mut tables = 0;
    for (path, _) in common::files(&out.join("schema/tables")) {
        let schema = json(&format!("schema/tables/{path}"));
        let table = json(&format!("tables/{}", path.replace(".schema.json", ".json")));
        let validator = jsonschema::validator_for(&schema).unwrap();
        let errors: Vec<String> = validator
            .iter_errors(&table)
            .map(|e| e.to_string())
            .collect();
        assert!(errors.is_empty(), "tables/{path}: {errors:?}");
        tables += 1;
    }
    assert_eq!(tables, 3);
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn a_build_into_a_directory_that_is_not_empty_is_refused() {
    use mif_problem::ToProblem;
    let out = common::scratch("occupied");
    std::fs::write(out.join("something"), "here").unwrap();
    let request = mif_release_core::BuildRequest {
        source: mif_release_core::Source::at(common::vault()),
        version: "0.1.0".to_owned(),
        out: out.clone(),
        previous: mif_release_core::Previous::Initial,
        identity: Some(common::fixture_identity()),
    };
    let problem = mif_release_core::build(&request, &mif_release_emit::registry())
        .unwrap_err()
        .to_problem();
    assert_eq!(problem.exit_code, Some(3));
    let _ = std::fs::remove_dir_all(&out);
}

/// The `ArchiMate` file validates against The Open Group's published 3.1
/// schema. `scripts/fetch-archimate-xsd.sh` puts the schema where this test
/// reads it.
#[test]
fn the_archimate_file_validates_against_the_published_schema() {
    let schema = common::repo().join("target/archimate-xsd/archimate3_Model.xsd");
    if !schema.is_file() || !common::has("xmllint") {
        common::may_skip("xmllint with target/archimate-xsd (run scripts/fetch-archimate-xsd.sh)");
        return;
    }
    let out = common::scratch("archimate");
    common::build_fixture(&out);
    let result = common::run(
        "xmllint",
        &[
            "--noout",
            "--nonet",
            "--schema",
            schema.to_str().unwrap(),
            "archimate/model.xml",
        ],
        &out,
    );
    let _ = std::fs::remove_dir_all(&out);
    result.unwrap();
}

/// The policy data loads into the policy engine and a sample rule reads it.
#[test]
fn the_policy_data_loads_into_the_policy_engine_and_a_rule_reads_it() {
    if !common::has("opa") {
        common::may_skip("opa");
        return;
    }
    let out = common::scratch("policy");
    common::build_fixture(&out);
    let rule = common::repo().join("crates/mif-release-emit/tests/data/sample.rego");
    let query = "data.sample.hard_constraints_on[\"VO.2\"]";
    let result = common::run(
        "opa",
        &[
            "eval",
            "--format",
            "json",
            "--data",
            "policy/data.json",
            "--data",
            rule.to_str().unwrap(),
            query,
        ],
        &out,
    );
    let _ = std::fs::remove_dir_all(&out);
    let answer: Value = serde_json::from_str(&result.unwrap()).unwrap();
    let names = &answer["result"][0]["expressions"][0]["value"];
    assert_eq!(names, &serde_json::json!(["C-001"]), "{answer:#}");
}

/// The vocabulary conforms to the shapes file, run by a SHACL engine:
/// `pyshacl` where it is installed, and otherwise through `uvx`.
#[test]
fn the_vocabulary_conforms_to_the_shapes_file() {
    let shapes = common::repo().join("crates/mif-release-emit/shapes/vocab.shacl.ttl");
    let arguments = [
        "--shacl",
        shapes.to_str().unwrap(),
        "--format",
        "human",
        "vocab/vocabulary.ttl",
    ];
    let command: Vec<&str> = if common::has("pyshacl") {
        std::iter::once("pyshacl").chain(arguments).collect()
    } else if common::has("uvx") {
        ["uvx", "--quiet", "pyshacl@0.40.2"]
            .into_iter()
            .chain(arguments)
            .collect()
    } else {
        common::may_skip("pyshacl, or uvx to run it");
        return;
    };
    let out = common::scratch("vocab");
    common::build_fixture(&out);
    let result = common::run(command[0], &command[1..], &out);
    let _ = std::fs::remove_dir_all(&out);
    let report = result.unwrap();
    assert!(report.contains("Conforms: True"), "{report}");
}
