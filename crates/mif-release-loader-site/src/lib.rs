//! The `mif-release` loader that generates a static site and Confluence
//! page bodies from a release.
//!
//! The loader writes a small browsable site and the same pages as
//! Confluence storage-format bodies with a page manifest into a directory.
//! It does not post to Confluence: the page manifest is the hand-off to
//! whoever holds the credentials. It is built against the loader contract
//! (`docs/reference/loader-contract.md`); its reference page is
//! `docs/reference/loaders/site.md`.

mod doc;
mod files;
mod model;
mod pages;
mod render;
mod target;

use std::collections::BTreeMap;
use std::path::PathBuf;

use mif_problem::ToProblem;
use mif_release_loader::{
    Action, Description, Difference, DifferenceKind, Drift, Item, LoadError, Loader, Outcome, Plan,
    Run,
};
use serde_json::{Value, json};

use crate::files::File;

/// The loader's name, as the consumer registry and the command line use it.
pub const NAME: &str = "site";

/// The title of the catalog where the configuration gives none.
const DEFAULT_TITLE: &str = "Model catalog";

/// The `site` loader.
pub struct Site;

/// The loader's configuration, read from the configuration file.
struct Config {
    /// The target directory.
    directory: PathBuf,
    /// The title of the catalog.
    title: String,
    /// Whether the static site is written.
    site: bool,
    /// Whether the Confluence page bodies and the page manifest are written.
    confluence: bool,
}

impl Config {
    /// The configuration of a run, which `check_config` has passed.
    fn of(run: &Run<'_>) -> Self {
        let text = |name: &str| run.config.get(name).and_then(Value::as_str);
        let forms = run.config.get("forms").and_then(Value::as_array);
        let asked = |form: &str| {
            forms.is_none_or(|forms| forms.iter().any(|held| held.as_str() == Some(form)))
        };
        Self {
            directory: PathBuf::from(text("directory").unwrap_or_default()),
            title: text("title").unwrap_or(DEFAULT_TITLE).to_owned(),
            site: asked(files::SITE),
            confluence: asked(files::CONFLUENCE),
        }
    }

    /// The directories, within the target, of the forms asked for.
    fn forms(&self) -> impl Iterator<Item = &'static str> {
        let asked = [
            (self.site, files::SITE),
            (self.confluence, files::CONFLUENCE),
        ];
        asked
            .into_iter()
            .filter_map(|(wanted, form)| wanted.then_some(form))
    }

    /// The target, as the configuration names it.
    fn target(&self) -> String {
        self.directory.display().to_string()
    }
}

/// The item for one file: what `apply` would do to it.
fn item(path: &str, file: &File, held: Option<&Vec<u8>>) -> Item {
    let item = match held {
        None => Item::path(Action::Create, path),
        Some(existing) if *existing == file.bytes => Item::path(Action::Unchanged, path),
        Some(existing) if file.retired() && !target::says_retired(existing) => {
            Item::path(Action::Retire, path).because(
                "the release retires the record and the page in the directory does not say so yet",
            )
        },
        Some(_) => Item::path(Action::Update, path)
            .because("the file in the directory differs from the release"),
    };
    match &file.record {
        Some(record) => item.of_record(&record.key, &record.entity_type, &record.notation),
        None => item,
    }
}

/// When a file is written: the file that records the release last, and the
/// static site's catalog, which records it where there is no page manifest,
/// just before.
fn turn(path: &str) -> u8 {
    match path {
        files::MANIFEST => 2,
        files::HOME => 1,
        _ => 0,
    }
}

/// Writes one file of the target, making the directory it lies in.
fn write(config: &Config, path: &str, file: Option<&File>) -> Result<(), LoadError> {
    let failed = |error: std::io::Error| {
        LoadError::target(NAME, format!("{path} cannot be written: {error}"))
    };
    let place = config.directory.join(path);
    if let Some(above) = place.parent() {
        std::fs::create_dir_all(above).map_err(failed)?;
    }
    std::fs::write(
        &place,
        file.map(|file| file.bytes.as_slice()).unwrap_or_default(),
    )
    .map_err(failed)
}

impl Loader for Site {
    fn describe(&self) -> Description {
        Description::new(
            NAME,
            env!("CARGO_PKG_VERSION"),
            "Generates a static site and the same pages as Confluence page bodies with a page manifest, and writes them into a directory.",
            &[],
            json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["directory"],
                "properties": {
                    "directory": {
                        "description": "The directory to write into. It is created if it does not exist. The static site goes under site/ and the Confluence page bodies under confluence/.",
                        "type": "string",
                        "minLength": 1
                    },
                    "title": {
                        "description": "The title of the catalog page, which starts the title of every page that is not a record's.",
                        "type": "string",
                        "minLength": 1,
                        "default": DEFAULT_TITLE
                    },
                    "forms": {
                        "description": "The forms to write: site for the static site, confluence for the page bodies and the page manifest. Both when left out.",
                        "type": "array",
                        "items": { "enum": [files::SITE, files::CONFLUENCE] },
                        "minItems": 1,
                        "uniqueItems": true,
                        "default": [files::SITE, files::CONFLUENCE]
                    }
                }
            }),
            "The release member of confluence/pages.json, a line at the end of every page, and the mif-release meta tag of every page of the static site",
        )
    }

    fn plan(&self, run: &Run<'_>) -> Result<Plan, LoadError> {
        run.check_config(self)?;
        let config = Config::of(run);
        let held = target::held(&config)?;
        let items = files::wanted(run, &config)?
            .iter()
            .map(|(path, file)| item(path, file, held.get(path)))
            .collect();
        Ok(Plan::new(
            NAME,
            run.release,
            &config.target(),
            target::held_release(&held),
            items,
        ))
    }

    fn apply(&self, run: &Run<'_>) -> Result<Outcome, LoadError> {
        let plan = self.plan(run)?;
        let config = Config::of(run);
        let wanted = files::wanted(run, &config)?;
        std::fs::create_dir_all(&config.directory).map_err(|error| {
            LoadError::target(
                NAME,
                format!("{} cannot be created: {error}", config.target()),
            )
        })?;
        let mut changes: Vec<&Item> = plan.changes().collect();
        changes.sort_by_key(|item| turn(&item.id));
        let mut failures = BTreeMap::new();
        let mut skipped = Vec::new();
        for item in changes {
            // After a failure nothing more is written, so the file that
            // records the release is not written over an incomplete target.
            if !failures.is_empty() {
                skipped.push(item.id.clone());
            } else if let Err(error) = write(&config, &item.id, wanted.get(&item.id)) {
                failures.insert(item.id.clone(), error.to_problem());
            }
        }
        Ok(Outcome::of(&plan, failures, &skipped))
    }

    fn drift(&self, run: &Run<'_>) -> Result<Drift, LoadError> {
        let plan = self.plan(run)?;
        let config = Config::of(run);
        let wanted = files::wanted(run, &config)?;
        // A file the release would not generate is reported and left alone.
        let unexpected = target::held(&config)?
            .keys()
            .filter(|path| !wanted.contains_key(*path))
            .map(|path| {
                Difference::new(DifferenceKind::Unexpected, path)
                    .detail("the directory holds a file the release does not generate")
            })
            .collect();
        Ok(Drift::of_plan(&plan, run.release).with(unexpected))
    }
}
