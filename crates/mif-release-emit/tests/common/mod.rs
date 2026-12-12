//! What the tests of this crate share: the fixture, and a release of it.
// Each test binary uses a different part of this module.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use mif_release_core::model::{Identity, Model, SourceIdentity};
use mif_release_core::{BuildRequest, Previous, Source};

pub const FIXTURE_COMMIT: &str = "1111111111111111111111111111111111111111";
pub const FIXTURE_DATE: &str = "2026-03-16T09:00:00Z";

pub fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

pub fn vault() -> PathBuf {
    repo().join("fixtures/vault")
}

/// A directory of this test's own, empty.
pub fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mif-release-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

pub fn fixture_identity() -> SourceIdentity {
    SourceIdentity {
        commit: FIXTURE_COMMIT.to_owned(),
        date: FIXTURE_DATE.to_owned(),
        repository: None,
    }
}

/// The release model of the fixture vault at version 0.1.0.
pub fn fixture_model() -> Model {
    let identity = Identity {
        version: "0.1.0".to_owned(),
        previous_version: None,
        date: FIXTURE_DATE.to_owned(),
        source_commit: FIXTURE_COMMIT.to_owned(),
        source_repository: None,
    };
    mif_release_core::model(
        &Source::at(vault()),
        identity,
        &mif_release_emit::registry(),
    )
    .unwrap()
}

/// Builds release 0.1.0 of the fixture vault into `out`.
pub fn build_fixture(out: &Path) -> serde_json::Value {
    let request = BuildRequest {
        source: Source::at(vault()),
        version: "0.1.0".to_owned(),
        out: out.to_owned(),
        previous: Previous::Initial,
        identity: Some(fixture_identity()),
    };
    mif_release_core::build(&request, &mif_release_emit::registry()).unwrap()
}

/// Every file under `dir`, by its path relative to `dir`.
pub fn files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, into: &mut BTreeMap<String, Vec<u8>>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(root, &path, into);
            } else {
                let relative = path
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                into.insert(relative, std::fs::read(&path).unwrap());
            }
        }
    }
    let mut into = BTreeMap::new();
    walk(dir, dir, &mut into);
    into
}

pub fn copy_tree(from: &Path, to: &Path) {
    for (relative, bytes) in files(from) {
        let target = to.join(relative);
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::write(target, bytes).unwrap();
    }
}

/// Runs a command and returns its standard output, or the reason it failed.
pub fn run(program: &str, arguments: &[&str], dir: &Path) -> Result<String, String> {
    let output = Command::new(program)
        .args(arguments)
        .current_dir(dir)
        .output()
        .map_err(|error| format!("{program} could not be run: {error}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(format!(
            "{program} {} failed: {}{}",
            arguments.join(" "),
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ))
    }
}

/// True when a test that needs an outside tool may pass without it. The
/// gates never set this; it is for a machine that lacks the tool.
pub fn may_skip(tool: &str) -> bool {
    let allowed = std::env::var("MIF_RELEASE_ALLOW_MISSING_TOOLS").is_ok_and(|value| value == "1");
    assert!(
        allowed,
        "{tool} is needed by this test and was not found. Install it, or set MIF_RELEASE_ALLOW_MISSING_TOOLS=1 to pass without this check."
    );
    true
}

pub fn has(tool: &str) -> bool {
    ["--version", "version"].iter().any(|flag| {
        Command::new(tool)
            .arg(flag)
            .output()
            .is_ok_and(|output| output.status.success())
    })
}
