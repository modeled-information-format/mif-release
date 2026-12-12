//! What the tests of the `opa` loader share: the fixture, the harness, and
//! a reader of the bundle file that does not go through the loader.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::{Path, PathBuf};

use mif_release_loader::kit::{self, Harness, Target};
use mif_release_loader::{Env, Loader};
use mif_release_loader_opa::Opa;
use serde_json::json;

pub fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

/// The bundle file of a target.
pub fn bundle_file(target: &Target) -> PathBuf {
    PathBuf::from(target.config["directory"].as_str().unwrap()).join("bundle.tar.gz")
}

/// The entries of a bundle file, by path with no leading slash, read with
/// the tar and gzip readers directly.
pub fn entries(file: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut found = BTreeMap::new();
    let Ok(bytes) = std::fs::read(file) else {
        return found;
    };
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(bytes.as_slice()));
    for entry in archive.entries().unwrap() {
        let mut entry = entry.unwrap();
        let name = String::from_utf8_lossy(&entry.path_bytes())
            .trim_start_matches('/')
            .to_owned();
        let mut content = Vec::new();
        entry.read_to_end(&mut content).unwrap();
        found.insert(name, content);
    }
    found
}

/// The loader's target is a bundle file in a directory.
pub struct Bundle;

impl Harness for Bundle {
    fn loader(&self) -> &dyn Loader {
        &Opa
    }

    fn fresh(&self) -> Result<Target, String> {
        let dir = kit::scratch("opa")?.join("target");
        Ok(Target {
            config: json!({ "directory": dir }),
            env: Env::new(),
        })
    }

    fn held(&self, target: &Target) -> Result<BTreeSet<String>, String> {
        Ok(entries(&bundle_file(target)).into_keys().collect())
    }

    fn written(&self, target: &Target) -> Result<Vec<Vec<u8>>, String> {
        let file = bundle_file(target);
        let mut written: Vec<Vec<u8>> = entries(&file).into_values().collect();
        // Everything in the directory, the raw bundle bytes among it.
        let directory = file.parent().ok_or("the bundle file has no directory")?;
        written.extend(kit::files_under(directory)?.into_values());
        Ok(written)
    }

    fn unreachable(&self) -> Option<Target> {
        // A directory cannot be made under a path that is a file.
        let file = kit::scratch("opa-blocked").ok()?.join("a-file");
        std::fs::write(&file, "in the way").ok()?;
        Some(Target {
            config: json!({ "directory": file.join("target") }),
            env: Env::new(),
        })
    }
}
