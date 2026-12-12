//! The target directory: what it holds now, and which release it says it
//! holds.

use std::collections::BTreeMap;
use std::path::Path;

use mif_release_loader::LoadError;
use serde_json::Value;

use crate::files::{HOME, MANIFEST};
use crate::{Config, NAME, render};

fn unreadable(path: &Path, error: &std::io::Error) -> LoadError {
    LoadError::target(NAME, format!("{} cannot be read: {error}", path.display()))
}

/// Reads every file under `dir` into `files`, by its path from the target
/// with forward slashes.
fn walk(dir: &Path, prefix: &str, files: &mut BTreeMap<String, Vec<u8>>) -> Result<(), LoadError> {
    let mut entries = Vec::new();
    for entry in std::fs::read_dir(dir).map_err(|error| unreadable(dir, &error))? {
        entries.push(entry.map_err(|error| unreadable(dir, &error))?.path());
    }
    for path in entries {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let within = format!("{prefix}/{name}");
        if path.is_dir() {
            walk(&path, &within, files)?;
        } else {
            files.insert(
                within,
                std::fs::read(&path).map_err(|error| unreadable(&path, &error))?,
            );
        }
    }
    Ok(())
}

/// The files the target holds now under the directories of the forms the
/// configuration asks for, by path within the target. A directory that does
/// not exist yet holds none.
pub fn held(config: &Config) -> Result<BTreeMap<String, Vec<u8>>, LoadError> {
    let dir = config.directory.as_path();
    let in_the_way = |path: &Path| {
        LoadError::target(
            NAME,
            format!("{} cannot be created: a file is in the way", path.display()),
        )
    };
    if !dir.exists() {
        // It will be created by apply, which needs a directory above it.
        let above = dir.ancestors().skip(1).find(|path| path.exists());
        if above.is_some_and(|path| !path.is_dir() && !path.as_os_str().is_empty()) {
            return Err(in_the_way(dir));
        }
        return Ok(BTreeMap::new());
    }
    if !dir.is_dir() {
        return Err(in_the_way(dir));
    }
    let mut files = BTreeMap::new();
    for form in config.forms() {
        let within = dir.join(form);
        if within.is_dir() {
            walk(&within, form, &mut files)?;
        } else if within.exists() {
            return Err(in_the_way(&within));
        }
    }
    Ok(files)
}

/// The release version the target says it holds: the page manifest's, or
/// where the target has none, the one the static site's catalog carries.
pub fn held_release(held: &BTreeMap<String, Vec<u8>>) -> Option<String> {
    let from_manifest = held.get(MANIFEST).and_then(|bytes| {
        let manifest: Value = serde_json::from_slice(bytes).ok()?;
        manifest.get("release")?.as_str().map(str::to_owned)
    });
    from_manifest.or_else(|| {
        let page = std::str::from_utf8(held.get(HOME)?).ok()?;
        let (_, after) = page.split_once(render::HTML_RELEASE)?;
        let (version, _) = after.split_once('"')?;
        Some(version.to_owned())
    })
}

/// Whether a record page the target holds already says its record is
/// retired.
pub fn says_retired(page: &[u8]) -> bool {
    let holds = |mark: &str| {
        page.windows(mark.len())
            .any(|window| window == mark.as_bytes())
    };
    holds(render::HTML_RETIRED) || holds(render::CONFLUENCE_RETIRED)
}
