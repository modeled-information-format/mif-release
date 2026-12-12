//! The files the target should hold for a release, in both forms.

use std::collections::BTreeMap;

use mif_release_core::index::Index;
use mif_release_core::text::{json_bytes, sha256};
use mif_release_loader::{LoadError, Run};
use serde_json::{Value, json};

use crate::doc::{self, Page, RecordRef};
use crate::model::Model;
use crate::{Config, NAME, pages, render};

/// The directory of the static site within the target.
pub const SITE: &str = "site";

/// The directory of the Confluence page bodies within the target.
pub const CONFLUENCE: &str = "confluence";

/// The page manifest, within the target.
pub const MANIFEST: &str = "confluence/pages.json";

/// The catalog of the static site, within the target.
pub const HOME: &str = "site/index.html";

/// One file the target should hold.
pub struct File {
    /// The file's bytes.
    pub bytes: Vec<u8>,
    /// The record the file is the page of, for a record page.
    pub record: Option<RecordRef>,
}

impl File {
    fn of(text: String, page: Option<&Page>) -> Self {
        Self {
            bytes: text.into_bytes(),
            record: page.and_then(|page| page.record.clone()),
        }
    }

    /// Whether the file is the page of a record the release marks retired.
    pub fn retired(&self) -> bool {
        self.record
            .as_ref()
            .is_some_and(|record| record.status == "retired")
    }
}

/// Whether a permanent key or a type's name can be part of a file's name
/// and of a page id as it stands.
fn plain(name: &str) -> bool {
    let allowed =
        |character: char| character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.');
    !name.is_empty() && !name.starts_with('.') && name.chars().all(allowed)
}

/// Refuses a release with a key or a type name that cannot name a file.
fn check_names(model: &Model<'_>) -> Result<(), LoadError> {
    let keys = model
        .index
        .records
        .iter()
        .map(|record| ("permanent key", record.key.as_str()));
    let types = model
        .hierarchies()
        .into_iter()
        .map(|name| ("entity type", name));
    let relationships = model
        .relationship_types()
        .into_iter()
        .map(|name| ("relationship type", name));
    keys.chain(types).chain(relationships).find(|(_, name)| !plain(name)).map_or(Ok(()), |(kind, name)| {
        Err(LoadError::release(
            NAME,
            format!("the {kind} {name:?} cannot name a file: it holds a character other than a letter, a digit, '-', '_', or '.'"),
        ))
    })
}

/// The index and the change list of the release.
fn read(run: &Run<'_>) -> Result<(Index, Value), LoadError> {
    let index = run.release.index().ok_or_else(|| {
        LoadError::release(
            NAME,
            "the release has no readable index.json; build the release again",
        )
    })?;
    let changes = run.release.json("changes.json").map_err(|finding| {
        LoadError::release(
            NAME,
            format!(
                "the release's change list cannot be read: {}",
                finding.detail
            ),
        )
    })?;
    Ok((index, changes))
}

/// The page manifest: every page with its id, title, parent, file, and the
/// checksum of its body.
fn manifest(run: &Run<'_>, pages: &[Page], bodies: &BTreeMap<&str, String>) -> Value {
    let entries: Vec<Value> = pages
        .iter()
        .map(|page| {
            let body = bodies
                .get(page.id.as_str())
                .map(String::as_bytes)
                .unwrap_or_default();
            let parent = if page.id == doc::CATALOG {
                Value::Null
            } else {
                json!(doc::CATALOG)
            };
            let mut entry = json!({
                "id": page.id,
                "title": page.title,
                "parent": parent,
                "file": format!("{}.xml", page.id),
                "sha256": sha256(body),
            });
            if let (Some(record), Some(members)) = (&page.record, entry.as_object_mut()) {
                members.insert("key".to_owned(), json!(record.key));
            }
            entry
        })
        .collect();
    json!({
        "release": run.release.version(),
        "manifestSha256": run.release.manifest_sha256,
        "pages": entries,
    })
}

/// Every file the target should hold for the release, by its path within
/// the target.
pub fn wanted(run: &Run<'_>, config: &Config) -> Result<BTreeMap<String, File>, LoadError> {
    let (index, changes) = read(run)?;
    let model = Model::new(&index);
    check_names(&model)?;
    let pages = pages::all(&model, &changes, &config.title);
    let titles: BTreeMap<String, String> = pages
        .iter()
        .map(|page| (page.id.clone(), page.title.clone()))
        .collect();
    let version = run.release.version();
    let mut files = BTreeMap::new();
    if config.site {
        files.insert(
            format!("{SITE}/site.css"),
            File::of(render::CSS.to_owned(), None),
        );
        for page in &pages {
            let path = format!("{SITE}/{}", doc::html_path(&page.id));
            files.insert(
                path,
                File::of(render::html(page, &titles, version), Some(page)),
            );
        }
    }
    if config.confluence {
        let bodies: BTreeMap<&str, String> = pages
            .iter()
            .map(|page| (page.id.as_str(), render::confluence(page, &titles, version)))
            .collect();
        let listed = manifest(run, &pages, &bodies);
        files.insert(
            MANIFEST.to_owned(),
            File {
                bytes: json_bytes(&listed),
                record: None,
            },
        );
        for page in &pages {
            let body = bodies.get(page.id.as_str()).cloned().unwrap_or_default();
            files.insert(
                format!("{CONFLUENCE}/{}.xml", page.id),
                File::of(body, Some(page)),
            );
        }
    }
    Ok(files)
}
