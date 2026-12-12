//! The reference loader, `tables`: it copies the tables of a release into a
//! directory.
//!
//! It is the smallest loader that meets the contract, and the one to copy
//! when writing another. Its target is a directory, so each item is a file,
//! identified by its path. Beside the files it writes a marker,
//! `.mif-release.json`, which records the release the directory holds.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use mif_problem::ToProblem;
use mif_release_core::text::{json_bytes, sha256};
use serde_json::{Value, json};

use crate::{
    Action, Description, Difference, DifferenceKind, Drift, Item, LoadError, Loader, Outcome, Plan,
    Run,
};

/// The loader's name, as the consumer registry and the command line use it.
pub const NAME: &str = "tables";

/// The output of a release this loader reads.
const OUTPUT: &str = "tables";

/// The file that records which release the directory holds.
const MARKER: &str = ".mif-release.json";

/// The reference loader.
pub struct Tables;

/// The target directory the configuration names.
fn directory(run: &Run<'_>) -> PathBuf {
    PathBuf::from(
        run.config
            .get("directory")
            .and_then(Value::as_str)
            .unwrap_or_default(),
    )
}

/// The files the directory should hold for the release: every table, and
/// the marker.
fn wanted(run: &Run<'_>) -> Result<BTreeMap<String, Vec<u8>>, LoadError> {
    let mut files = run.output(NAME, OUTPUT)?;
    let checksums: BTreeMap<&String, String> = files
        .iter()
        .map(|(path, bytes)| (path, sha256(bytes)))
        .collect();
    let marker = json!({
        "release": run.release.version(),
        "manifestSha256": run.release.manifest_sha256,
        "files": checksums,
    });
    files.insert(MARKER.to_owned(), json_bytes(&marker));
    Ok(files)
}

/// The files the directory holds now, by path. A directory that does not
/// exist yet holds none.
fn held(dir: &Path) -> Result<BTreeMap<String, Vec<u8>>, LoadError> {
    if !dir.exists() {
        // It will be created by apply, which needs a directory above it.
        let above = dir.ancestors().skip(1).find(|path| path.exists());
        if above.is_some_and(|path| !path.is_dir() && !path.as_os_str().is_empty()) {
            return Err(LoadError::target(
                NAME,
                format!("{} cannot be created: a file is in the way", dir.display()),
            ));
        }
        return Ok(BTreeMap::new());
    }
    let unreadable = |error: std::io::Error| {
        LoadError::target(NAME, format!("{} cannot be read: {error}", dir.display()))
    };
    let mut files = BTreeMap::new();
    for entry in std::fs::read_dir(dir).map_err(unreadable)? {
        let path = entry.map_err(unreadable)?.path();
        if path.is_file() {
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            files.insert(name, std::fs::read(&path).map_err(unreadable)?);
        }
    }
    Ok(files)
}

/// The release version the marker in the directory states.
fn held_release(held: &BTreeMap<String, Vec<u8>>) -> Option<String> {
    let marker: Value = serde_json::from_slice(held.get(MARKER)?).ok()?;
    marker.get("release")?.as_str().map(str::to_owned)
}

impl Loader for Tables {
    fn describe(&self) -> Description {
        Description::new(
            NAME,
            env!("CARGO_PKG_VERSION"),
            "Copies the tables of a release into a directory, for readers that take the files as they are.",
            &[OUTPUT],
            json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["directory"],
                "properties": {
                    "directory": {
                        "description": "The directory to write the tables into. It is created if it does not exist.",
                        "type": "string",
                        "minLength": 1
                    }
                }
            }),
            "The release member of .mif-release.json in the directory",
        )
    }

    fn plan(&self, run: &Run<'_>) -> Result<Plan, LoadError> {
        run.check_config(self)?;
        let dir = directory(run);
        let held = held(&dir)?;
        let items = wanted(run)?
            .iter()
            .map(|(path, bytes)| match held.get(path) {
                None => Item::path(Action::Create, path),
                Some(existing) if existing == bytes => Item::path(Action::Unchanged, path),
                Some(_) => Item::path(Action::Update, path)
                    .because("the file in the directory differs from the release"),
            })
            .collect();
        Ok(Plan::new(
            NAME,
            run.release,
            &dir.display().to_string(),
            held_release(&held),
            items,
        ))
    }

    fn apply(&self, run: &Run<'_>) -> Result<Outcome, LoadError> {
        let plan = self.plan(run)?;
        let dir = directory(run);
        let wanted = wanted(run)?;
        std::fs::create_dir_all(&dir).map_err(|error| {
            LoadError::target(
                NAME,
                format!("{} cannot be created: {error}", dir.display()),
            )
        })?;
        // The marker is written last, and only when every other file was,
        // so a directory whose marker names a release holds all of it.
        let mut changes: Vec<&Item> = plan.changes().collect();
        changes.sort_by_key(|item| item.id == MARKER);
        let mut failures = BTreeMap::new();
        let mut skipped = Vec::new();
        for item in changes {
            if item.id == MARKER && !failures.is_empty() {
                skipped.push(item.id.clone());
                continue;
            }
            let bytes = wanted.get(&item.id).map(Vec::as_slice).unwrap_or_default();
            if let Err(error) = std::fs::write(dir.join(&item.id), bytes) {
                let problem =
                    LoadError::target(NAME, format!("{} cannot be written: {error}", item.id))
                        .to_problem();
                failures.insert(item.id.clone(), problem);
            }
        }
        Ok(Outcome::of(&plan, failures, &skipped))
    }

    fn drift(&self, run: &Run<'_>) -> Result<Drift, LoadError> {
        let plan = self.plan(run)?;
        let wanted = wanted(run)?;
        // A file the release does not hold is reported and left alone.
        let unexpected = held(&directory(run))?
            .keys()
            .filter(|path| !wanted.contains_key(*path))
            .map(|path| {
                Difference::new(DifferenceKind::Unexpected, path)
                    .detail("the directory holds a file the release does not")
            })
            .collect();
        Ok(Drift::of_plan(&plan, run.release).with(unexpected))
    }
}
