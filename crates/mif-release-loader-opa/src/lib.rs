//! The `mif-release` loader `opa`: it packages a release's policy data as an
//! Open Policy Agent bundle.
//!
//! The target is one bundle file in a directory. The bundle is a gzipped tar
//! that holds the policy data as `data.json`, a `.manifest` whose `revision`
//! is the release version and whose `roots` is the path the data sits under,
//! and, when a signing key is in the environment, a `.signatures.json`. Each
//! item is one entry of the bundle, identified by its path within it.
//!
//! The bundle format is decided in `docs/decisions/0007-opa-bundle-format.md`
//! and the loader is described in `docs/reference/loaders/opa.md`.

mod bundle;
mod sign;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use mif_release_core::text::json_bytes;
use mif_release_loader::{
    Action, Description, Difference, DifferenceKind, Drift, Item, LoadError, Loader, Outcome, Plan,
    Run, Variable,
};
use serde_json::{Value, json};

/// The loader's name, as the consumer registry and the command line use it.
pub const NAME: &str = "opa";

/// The environment variable that holds the key a bundle is signed with.
pub const SIGNING_KEY: &str = "MIF_RELEASE_OPA_SIGNING_KEY";

/// The environment variable that names the signing key to the verifier. Its
/// own name avoids the word KEY, which the conformance kit takes as the mark
/// of a credential.
pub const SIGNING_KEY_ID: &str = "MIF_RELEASE_OPA_SIGNING_KID";

/// The output of a release this loader reads.
const OUTPUT: &str = "policy";

/// The policy data, in the output and in the bundle.
const DATA: &str = "data.json";

/// The bundle's manifest, which records the release the bundle holds.
const MANIFEST: &str = ".manifest";

/// The bundle's signatures file.
const SIGNATURES: &str = ".signatures.json";

/// The bundle file's name when the configuration gives none.
const DEFAULT_FILE: &str = "bundle.tar.gz";

/// The `opa` loader.
pub struct Opa;

/// Where the configuration puts the bundle.
struct Place {
    /// The directory the bundle is written into.
    directory: PathBuf,
    /// The bundle file's name.
    name: String,
}

impl Place {
    fn of(run: &Run<'_>) -> Self {
        let text = |field: &str| run.config.get(field).and_then(Value::as_str);
        Self {
            directory: PathBuf::from(text("directory").unwrap_or_default()),
            name: text("file").unwrap_or(DEFAULT_FILE).to_owned(),
        }
    }

    fn file(&self) -> PathBuf {
        self.directory.join(&self.name)
    }

    /// The name the bundle is written under before it takes its own.
    fn temporary(&self) -> PathBuf {
        self.directory.join(format!(".{}.tmp", self.name))
    }
}

/// The path the policy data sits under, with slashes: the names of the
/// single-member objects above the object that holds `release` and
/// `records`.
fn root_of(data: &Value) -> Option<String> {
    let mut segments: Vec<&str> = Vec::new();
    let mut at = data.as_object()?;
    while !(at.contains_key("release") && at.contains_key("records")) {
        if at.len() != 1 {
            return None;
        }
        let (name, inner) = at.iter().next()?;
        segments.push(name);
        at = inner.as_object()?;
    }
    Some(segments.join("/"))
}

/// The entries the bundle should hold for the release, in the order they
/// are written.
fn wanted(run: &Run<'_>) -> Result<Vec<(String, Vec<u8>)>, LoadError> {
    let data = run.output(NAME, OUTPUT)?.remove(DATA).ok_or_else(|| {
        LoadError::release(
            NAME,
            format!("the {OUTPUT} output of the release does not hold {DATA}"),
        )
    })?;
    let root = serde_json::from_slice::<Value>(&data)
        .ok()
        .as_ref()
        .and_then(root_of)
        .ok_or_else(|| {
            LoadError::release(
                NAME,
                format!(
                    "{OUTPUT}/{DATA} does not hold the release and the records under one root path"
                ),
            )
        })?;
    let manifest = json!({
        "revision": run.release.version(),
        "roots": [root],
        "metadata": {
            "release": run.release.version(),
            "profile": run.release.manifest.get("profile").cloned().unwrap_or(Value::Null),
        },
    });
    let mut entries = vec![
        (MANIFEST.to_owned(), json_bytes(&manifest)),
        (DATA.to_owned(), data),
    ];
    if let Some(key) = run.env.get(SIGNING_KEY) {
        let signatures =
            sign::signatures(&entries, key, run.env.get(SIGNING_KEY_ID)).ok_or_else(|| {
                LoadError::release(
                    NAME,
                    format!("{OUTPUT}/{DATA} cannot be hashed for signing"),
                )
            })?;
        entries.push((SIGNATURES.to_owned(), json_bytes(&signatures)));
    }
    Ok(entries)
}

/// The entries of the bundle the directory holds now, or `None` when it
/// holds no bundle yet.
fn held(place: &Place) -> Result<Option<BTreeMap<String, Vec<u8>>>, LoadError> {
    let file = place.file();
    if !file.exists() {
        // The directory will be created by apply, which needs a directory
        // above it.
        let above = file.ancestors().skip(1).find(|path| path.exists());
        if above.is_some_and(|path| !path.is_dir() && !path.as_os_str().is_empty()) {
            return Err(LoadError::target(
                NAME,
                format!(
                    "{} cannot be created: a file is in the way",
                    place.directory.display()
                ),
            ));
        }
        return Ok(None);
    }
    let unreadable = |error: std::io::Error| {
        LoadError::target(
            NAME,
            format!(
                "{} cannot be read as a gzipped tar: {error}",
                file.display()
            ),
        )
    };
    let bytes = std::fs::read(&file).map_err(unreadable)?;
    bundle::unpack(&bytes).map(Some).map_err(unreadable)
}

/// The release version the manifest of the held bundle states.
fn held_release(held: &BTreeMap<String, Vec<u8>>) -> Option<String> {
    let manifest: Value = serde_json::from_slice(held.get(MANIFEST)?).ok()?;
    manifest.get("revision")?.as_str().map(str::to_owned)
}

/// Writes the bundle under a temporary name beside its own, then renames it.
fn write(place: &Place, bytes: &[u8]) -> Result<(), LoadError> {
    let directory = &place.directory;
    std::fs::create_dir_all(directory).map_err(|error| {
        LoadError::target(
            NAME,
            format!("{} cannot be created: {error}", directory.display()),
        )
    })?;
    let temporary = place.temporary();
    let moved =
        std::fs::write(&temporary, bytes).and_then(|()| std::fs::rename(&temporary, place.file()));
    moved.map_err(|error| {
        let _ = std::fs::remove_file(&temporary);
        LoadError::target(
            NAME,
            format!("{} cannot be written: {error}", place.file().display()),
        )
    })
}

/// The plan, with what it was made from: where the bundle goes, the entries
/// wanted, and the entries held.
struct Compared {
    plan: Plan,
    place: Place,
    wanted: Vec<(String, Vec<u8>)>,
    held: BTreeMap<String, Vec<u8>>,
}

fn compare(loader: &Opa, run: &Run<'_>) -> Result<Compared, LoadError> {
    run.check_config(loader)?;
    let place = Place::of(run);
    let held = held(&place)?.unwrap_or_default();
    let wanted = wanted(run)?;
    let items = wanted
        .iter()
        .map(|(path, bytes)| match held.get(path) {
            None => Item::path(Action::Create, path),
            Some(existing) if existing == bytes => Item::path(Action::Unchanged, path),
            Some(_) => Item::path(Action::Update, path)
                .because("the entry in the bundle differs from the release"),
        })
        .collect();
    let plan = Plan::new(
        NAME,
        run.release,
        &display(&place.file()),
        held_release(&held),
        items,
    );
    Ok(Compared {
        plan,
        place,
        wanted,
        held,
    })
}

fn display(path: &Path) -> String {
    path.display().to_string()
}

impl Loader for Opa {
    fn describe(&self) -> Description {
        Description::new(
            NAME,
            env!("CARGO_PKG_VERSION"),
            "Packages the policy data of a release as an Open Policy Agent bundle and writes it to a directory.",
            &[OUTPUT],
            json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["directory"],
                "properties": {
                    "directory": {
                        "description": "The directory to write the bundle into. It is created if it does not exist.",
                        "type": "string",
                        "minLength": 1
                    },
                    "file": {
                        "description": "The name of the bundle file within the directory.",
                        "type": "string",
                        "pattern": "^[^/\\\\]+$",
                        "default": DEFAULT_FILE
                    }
                }
            }),
            "The revision member of .manifest in the bundle",
        )
        .with_variable(Variable::secret(
            SIGNING_KEY,
            false,
            "The key the bundle is signed with, by HMAC SHA-256 (HS256). When it is not set the bundle is not signed.",
        ))
        .with_variable(Variable::plain(SIGNING_KEY_ID, false, "The name of the signing key, written to the signature as keyid."))
    }

    fn plan(&self, run: &Run<'_>) -> Result<Plan, LoadError> {
        Ok(compare(self, run)?.plan)
    }

    fn apply(&self, run: &Run<'_>) -> Result<Outcome, LoadError> {
        let Compared {
            plan,
            place,
            wanted,
            ..
        } = compare(self, run)?;
        // The bundle is one file, so every change is carried out by writing
        // it whole. The manifest, which names the release, is inside it.
        if plan.changes().next().is_some() {
            let bytes = bundle::pack(&wanted).map_err(|error| {
                LoadError::target(NAME, format!("the bundle cannot be packed: {error}"))
            })?;
            write(&place, &bytes)?;
        }
        Ok(Outcome::done(&plan))
    }

    fn drift(&self, run: &Run<'_>) -> Result<Drift, LoadError> {
        let Compared {
            plan, wanted, held, ..
        } = compare(self, run)?;
        // An entry the release does not give is reported and left alone.
        let unexpected = held
            .keys()
            .filter(|path| !wanted.iter().any(|(name, _)| name == *path))
            .map(|path| {
                Difference::new(DifferenceKind::Unexpected, path)
                    .detail("the bundle holds an entry the release does not give")
            })
            .collect();
        Ok(Drift::of_plan(&plan, run.release).with(unexpected))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_root_is_the_path_above_the_release_and_the_records() {
        let nested = json!({ "org": { "model": { "release": {}, "records": {} } } });
        assert_eq!(root_of(&nested).as_deref(), Some("org/model"));
        assert_eq!(
            root_of(&json!({ "release": {}, "records": {} })).as_deref(),
            Some("")
        );
        assert_eq!(root_of(&json!({ "a": { "release": {} }, "b": {} })), None);
        assert_eq!(root_of(&json!({ "a": 1 })), None);
    }
}
