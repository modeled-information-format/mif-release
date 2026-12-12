//! The bundle, held to the Open Policy Agent itself: `opa` loads it, a rule
//! reads it, and a signed bundle verifies with its key and no other.
//!
//! These tests run the `opa` binary. Where it is missing they fail, unless
//! `MIF_RELEASE_ALLOW_MISSING_TOOLS=1` is set.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::process::Command;

use base64::Engine as _;
use common::{Bundle, bundle_file, entries, repo};
use mif_release_core::release::Release;
use mif_release_loader::kit::{self, Harness, Target};
use mif_release_loader::{Loader, Run};
use mif_release_loader_opa::{Opa, SIGNING_KEY, SIGNING_KEY_ID};
use serde_json::{Value, json};

const KEY: &str = "a-test-signing-key";
const QUERY: &str = "data.brindlemoor.model.release.version";

/// True when `opa` can be run. When it cannot, the test fails, unless
/// `MIF_RELEASE_ALLOW_MISSING_TOOLS=1` lets it pass without the check.
fn has_opa() -> bool {
    let found = Command::new("opa")
        .arg("version")
        .output()
        .is_ok_and(|output| output.status.success());
    let allowed = std::env::var("MIF_RELEASE_ALLOW_MISSING_TOOLS").is_ok_and(|value| value == "1");
    assert!(
        found || allowed,
        "opa is needed by this test and was not found. Install it, or set MIF_RELEASE_ALLOW_MISSING_TOOLS=1 to pass without this check."
    );
    found
}

/// Runs `opa` and returns its standard output, or everything it printed
/// when it failed.
fn opa(arguments: &[&str]) -> Result<String, String> {
    let output = Command::new("opa")
        .args(arguments)
        .output()
        .map_err(|error| format!("opa could not be run: {error}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ))
    }
}

/// Applies `release` to a fresh target and returns the bundle file's path.
fn bundle_of(release: &Release, variables: &[(&str, &str)]) -> (Target, String) {
    let mut target = Bundle.fresh().unwrap();
    for (name, value) in variables {
        target.env = target.env.with(name, value);
    }
    assert!(
        Opa.apply(&Run {
            release,
            config: &target.config,
            env: &target.env
        })
        .unwrap()
        .ok
    );
    let file = bundle_file(&target).to_str().unwrap().to_owned();
    (target, file)
}

/// The value of the first expression `opa eval --format json` printed.
fn value_of(output: &str) -> Value {
    let answer: Value = serde_json::from_str(output).unwrap();
    answer["result"][0]["expressions"][0]["value"].clone()
}

/// Has `opa` verify the bundle's signature with `key`. `opa build` reads the
/// bundle, verifies it, and writes a bundle of its own, which is discarded;
/// `opa eval` has no verification flags in OPA 1.23.0.
fn verify(file: &str, key: &str, more: &[&str]) -> Result<String, String> {
    let out = kit::scratch("opa-verified").unwrap().join("out.tar.gz");
    let mut arguments = vec![
        "build",
        "--bundle",
        file,
        "--verification-key",
        key,
        "--signing-alg",
        "HS256",
        "--output",
        out.to_str().unwrap(),
    ];
    arguments.extend(more);
    opa(&arguments)?;
    // The verified bundle still answers with the release version.
    opa(&[
        "eval",
        "--format",
        "json",
        "--bundle",
        out.to_str().unwrap(),
        QUERY,
    ])
}

/// The fixture release with members in its policy data that a plain
/// serialization would hash differently from OPA: numbers in several
/// spellings, escapes, and members out of order.
fn awkward(release: &Release) -> Release {
    let data = String::from_utf8(release.file("policy/data.json").unwrap().to_vec()).unwrap();
    let extra = r#""zz-awkward": {"b": 1e3, "a": 1.50, "n": -0.0, "big": 12345678901234567890123,
        "s": "é <&> \/     \u0007 \b \f \" \\ 😀", "é": [true, null, {}, []]},
      "release""#;
    let mut changed = release.clone();
    changed.files.insert(
        "policy/data.json".to_owned(),
        data.replacen("\"release\"", extra, 1).into_bytes(),
    );
    changed
}

#[test]
fn opa_loads_the_unsigned_bundle_and_a_rule_reads_it() {
    if !has_opa() {
        return;
    }
    let (first, _) = kit::fixture_releases(&repo()).unwrap();
    let (_, file) = bundle_of(&first, &[]);
    let rule = repo().join("crates/mif-release-emit/tests/data/sample.rego");
    let query = "data.sample.hard_constraints_on[\"VO.2\"]";
    let answer = opa(&[
        "eval",
        "--format",
        "json",
        "--bundle",
        &file,
        "--data",
        rule.to_str().unwrap(),
        query,
    ])
    .unwrap();
    assert_eq!(value_of(&answer), json!(["C-001"]), "{answer}");

    let inspected: Value =
        serde_json::from_str(&opa(&["inspect", "--format", "json", &file]).unwrap()).unwrap();
    assert_eq!(
        inspected["manifest"]["revision"],
        first.version(),
        "{inspected:#}"
    );
    assert_eq!(
        inspected["manifest"]["roots"],
        json!(["brindlemoor/model"]),
        "{inspected:#}"
    );
}

#[test]
fn opa_verifies_the_signed_bundle_with_its_key_and_refuses_another() {
    if !has_opa() {
        return;
    }
    let (first, _) = kit::fixture_releases(&repo()).unwrap();
    let (_, file) = bundle_of(&first, &[(SIGNING_KEY, KEY)]);
    assert!(entries(std::path::Path::new(&file)).contains_key(".signatures.json"));
    assert_eq!(
        value_of(&verify(&file, KEY, &[]).unwrap()),
        json!(first.version())
    );

    // The same release signed with another key does not verify with KEY.
    let (_, other) = bundle_of(&first, &[(SIGNING_KEY, "another-key")]);
    let refused = verify(&other, KEY, &[]).unwrap_err();
    assert!(
        refused.contains("failed to verify JWT signature"),
        "{refused}"
    );
    // Neither does a bundle that is not signed at all.
    let (_, unsigned) = bundle_of(&first, &[]);
    assert!(verify(&unsigned, KEY, &[]).is_err());
}

#[test]
fn opa_verifies_a_bundle_signed_with_a_named_key() {
    if !has_opa() {
        return;
    }
    let (first, _) = kit::fixture_releases(&repo()).unwrap();
    let (_, file) = bundle_of(
        &first,
        &[(SIGNING_KEY, KEY), (SIGNING_KEY_ID, "release-key")],
    );
    let answer = verify(&file, KEY, &["--verification-key-id", "release-key"]).unwrap();
    assert_eq!(value_of(&answer), json!(first.version()));
    // The claim is in the token.
    let signatures: Value =
        serde_json::from_slice(&entries(std::path::Path::new(&file))[".signatures.json"]).unwrap();
    let claims = signatures["signatures"][0]
        .as_str()
        .unwrap()
        .split('.')
        .nth(1)
        .unwrap()
        .to_owned();
    let claims: Value = serde_json::from_slice(
        &base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(claims)
            .unwrap(),
    )
    .unwrap();
    assert_eq!(claims["keyid"], "release-key");
    // The key still decides: the right name with the wrong key is refused.
    assert!(
        verify(
            &file,
            "another-key",
            &["--verification-key-id", "release-key"]
        )
        .is_err()
    );
}

#[test]
fn the_file_hashes_are_the_ones_opa_computes_for_awkward_json() {
    if !has_opa() {
        return;
    }
    let (first, _) = kit::fixture_releases(&repo()).unwrap();
    let (_, file) = bundle_of(&awkward(&first), &[(SIGNING_KEY, KEY)]);
    // OPA accepts the hashes this loader wrote.
    assert_eq!(
        value_of(&verify(&file, KEY, &[]).unwrap()),
        json!(first.version())
    );

    // And `opa sign`, given the same two files, writes the same hashes.
    let held = entries(std::path::Path::new(&file));
    let dir = kit::scratch("opa-sign").unwrap();
    for name in [".manifest", "data.json"] {
        std::fs::write(dir.join(name), &held[name]).unwrap();
    }
    let dir_text = dir.to_str().unwrap();
    opa(&[
        "sign",
        "--signing-key",
        KEY,
        "--signing-alg",
        "HS256",
        "--bundle",
        dir_text,
        "--output-file-path",
        dir_text,
    ])
    .unwrap();
    let payload = |bytes: &[u8]| -> Value {
        let signatures: Value = serde_json::from_slice(bytes).unwrap();
        let token = signatures["signatures"][0].as_str().unwrap().to_owned();
        let claims = token.split('.').nth(1).unwrap().to_owned();
        serde_json::from_slice(
            &base64::engine::general_purpose::URL_SAFE_NO_PAD
                .decode(claims)
                .unwrap(),
        )
        .unwrap()
    };
    let ours = payload(&held[".signatures.json"]);
    let theirs = payload(&std::fs::read(dir.join(".signatures.json")).unwrap());
    assert_eq!(ours["files"], theirs["files"]);
    assert_eq!(ours["files"].as_array().unwrap().len(), 2);
}
