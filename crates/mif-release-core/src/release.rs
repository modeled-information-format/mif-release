//! A release directory: writing one, reading one, and verifying one.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use semver::Version;
use serde_json::{Map, Value, json};

use crate::changes::{ChangeList, classify, markdown};
use crate::consumers::Consumers;
use crate::index::Index;
use crate::model::{Identity, Model, SourceIdentity};
use crate::output::{Outputs, name_of, version_of};
use crate::profile::Profile;
use crate::source::{Checked, Source, read, read_with};
use crate::text::{json_bytes, sha256};
use crate::{CoreError, Finding};

/// Where the previous release comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Previous {
    /// There is none: this is the first release.
    Initial,
    /// A directory that holds it.
    Directory(PathBuf),
    /// It is rebuilt from the newest release tag. With no release tag, this
    /// is the first release.
    NewestTag,
}

/// What `build` is asked to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildRequest {
    /// The vault.
    pub source: Source,
    /// The version of the release to build.
    pub version: String,
    /// The directory to write. It must not exist or must be empty.
    pub out: PathBuf,
    /// Where the previous release comes from.
    pub previous: Previous,
    /// The commit the release is built from. `None` reads it from git.
    pub identity: Option<SourceIdentity>,
}

/// One file of a release, before it is written.
struct Pending {
    path: String,
    media_type: String,
    output: Option<String>,
    bytes: Vec<u8>,
}

/// A release, read into memory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    /// The manifest.
    pub manifest: Value,
    /// Every other file, by its path relative to the release root.
    pub files: BTreeMap<String, Vec<u8>>,
    /// The SHA-256 checksum of the bytes of `manifest.json`, which
    /// identifies the release.
    pub manifest_sha256: String,
}

impl Release {
    /// Reads the release at `dir`.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::Io`] if the directory or its manifest cannot be
    /// read, and [`CoreError::Input`] if the manifest is not JSON or the
    /// directory holds a symbolic link, which could lead out of the release.
    pub fn open(dir: &Path) -> Result<Self, CoreError> {
        let manifest_path = dir.join("manifest.json");
        let mut files = BTreeMap::new();
        collect(dir, dir, &mut files)?;
        let bytes = files.remove("manifest.json").ok_or_else(|| {
            CoreError::io(
                &manifest_path,
                &std::io::Error::from(std::io::ErrorKind::NotFound),
            )
        })?;
        let manifest = serde_json::from_slice(&bytes)
            .map_err(|error| CoreError::input(&manifest_path, &error))?;
        Ok(Self {
            manifest,
            files,
            manifest_sha256: sha256(&bytes),
        })
    }

    /// The release version the manifest states.
    pub fn version(&self) -> &str {
        self.manifest
            .pointer("/release/version")
            .and_then(Value::as_str)
            .unwrap_or_default()
    }

    /// The bytes of one file.
    pub fn file(&self, path: &str) -> Option<&[u8]> {
        self.files.get(path).map(Vec::as_slice)
    }

    /// One file, parsed as JSON.
    ///
    /// # Errors
    ///
    /// Returns a finding if the file is missing or is not JSON.
    pub fn json(&self, path: &str) -> Result<Value, Box<Finding>> {
        let bytes = self
            .file(path)
            .ok_or_else(|| Finding::new("missing-file", format!("{path} is missing")).at(path))?;
        serde_json::from_slice(bytes).map_err(|error| {
            Box::new(
                Finding::new("unreadable-file", format!("{path} is not JSON: {error}")).at(path),
            )
        })
    }

    /// The files of one output, each with its path relative to the output's
    /// own directory.
    pub fn files_of<'a>(&'a self, output: &str) -> impl Iterator<Item = (&'a str, &'a [u8])> {
        let prefix = format!("{output}/");
        self.files.iter().filter_map(move |(path, bytes)| {
            Some((path.strip_prefix(prefix.as_str())?, bytes.as_slice()))
        })
    }

    /// The release index, when the release holds a readable one.
    pub fn index(&self) -> Option<Index> {
        serde_json::from_slice(self.file("index.json")?).ok()
    }
}

fn collect(root: &Path, dir: &Path, into: &mut BTreeMap<String, Vec<u8>>) -> Result<(), CoreError> {
    let entries = std::fs::read_dir(dir).map_err(|error| CoreError::io(dir, &error))?;
    for entry in entries {
        let entry = entry.map_err(|error| CoreError::io(dir, &error))?;
        let path = entry.path();
        let kind = entry
            .file_type()
            .map_err(|error| CoreError::io(&path, &error))?;
        if !kind.is_dir() && !kind.is_file() {
            return Err(CoreError::Input {
                path: path.display().to_string(),
                detail: "a release holds files and folders only, and this is a symbolic link or a special file".to_owned(),
            });
        }
        if kind.is_dir() {
            collect(root, &path, into)?;
            continue;
        }
        let relative = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .components()
            .map(|component| component.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/");
        let bytes = std::fs::read(&path).map_err(|error| CoreError::io(&path, &error))?;
        into.insert(relative, bytes);
    }
    Ok(())
}

/// Findings that stop a comparison of the source. A registry that still names an attribute
/// the profile has dropped is reported by `check`, and does not stop `diff`:
/// `diff` is how the owner learns which consumers the drop affects.
fn blocking(checked: &Checked) -> Option<CoreError> {
    let findings: Vec<&Finding> = checked
        .findings
        .iter()
        .filter(|finding| finding.slug() != "invalid-registry")
        .collect();
    findings.first().map(|first| CoreError::Findings {
        command: "check",
        count: findings.len(),
        first: first.detail.clone(),
    })
}

/// Findings that stop a comparison with the source of the release tag `tag`.
///
/// The rules for the form of a profile are for the source that can still be
/// changed. The tagged one was released as it is, and the comparison takes its
/// rules from the source.
fn blocking_in_tag(checked: &Checked, tag: &str) -> Option<CoreError> {
    let findings: Vec<&Finding> = checked
        .findings
        .iter()
        .filter(|finding| {
            !matches!(
                finding.slug(),
                "invalid-profile" | "unknown-contract-attribute"
            )
        })
        .collect();
    findings.first().map(|first| CoreError::Findings {
        command: "check",
        count: findings.len(),
        first: format!(
            "the source of the release tag {tag}, not the source as it stands: {}; {USE_PREVIOUS}",
            first.detail
        ),
    })
}

/// The way past a release tag that cannot be read.
const USE_PREVIOUS: &str = "compare with the published release instead, with --previous";

/// Why the source could not be read at a commit.
enum Unread {
    /// What is wrong with the source the commit holds.
    Fault(String),
    /// Anything else.
    Failed(CoreError),
}

impl From<CoreError> for Unread {
    fn from(error: CoreError) -> Self {
        Self::Failed(error)
    }
}

/// Reads the source as `commit` holds it, whatever stands in its folder: from
/// the tree of the commit, written to a new folder that only this user can
/// open. The folder is removed whether or not the read works.
///
/// `registry` says whether to read the consumer registry too.
fn read_commit(
    source: &Source,
    outputs: &Outputs,
    commit: &str,
    registry: bool,
) -> Result<Checked, Unread> {
    let scratch = tempfile::Builder::new()
        .prefix("mif-release-source-")
        .tempdir()
        .map_err(|error| CoreError::io(&std::env::temp_dir(), &error))?;
    let exported = crate::git::export(&source.root, commit, scratch.path())?;
    // The folder is gone when the error is read, so the error names none.
    let within = format!("{}/", exported.top.display());
    let fault = |error: CoreError| Unread::Fault(error.to_string().replace(&within, ""));

    // A path is relative to the source root, and stays so. An absolute one is
    // found again from the top folder of the repository.
    let place = |file: &PathBuf| {
        if !file.is_absolute() {
            return Ok(file.clone());
        }
        crate::git::place(&source.root, file)?.map_or_else(
            || {
                let file = file.display();
                Err(Unread::Fault(format!("{file} lies outside the repository")))
            },
            |place| Ok(exported.top.join(place)),
        )
    };
    let held = Source {
        root: exported.root.clone(),
        profile: place(&source.profile)?,
        consumers: if registry {
            place(&source.consumers)?
        } else {
            source.consumers.clone()
        },
    };
    let file = held.root.join(&held.profile);
    if file.symlink_metadata().is_err() {
        let file = source.profile.display();
        return Err(Unread::Fault(format!("it holds no profile {file}")));
    }
    refuse_link_out(&exported, &file)?;
    let profile = Profile::load(&file).map_err(fault)?;
    if let Some(submodule) = missing_submodule(&exported, &held, &profile, registry) {
        return Err(Unread::Fault(format!(
            "this copy of the repository does not hold the commit recorded for the submodule {submodule}, which the build may read; get it with 'git submodule update --init {submodule}', or name folders without it in selection.roots",
            submodule = submodule.display()
        )));
    }
    // The records are held to the source root where they are selected.
    let corpus = held.root.join(&profile.ontology.corpus);
    refuse_link_out(&exported, &corpus)?;
    for definition in std::fs::read_dir(&corpus).into_iter().flatten().flatten() {
        refuse_link_out(&exported, &definition.path())?;
    }
    let consumers = if registry {
        let file = held.root.join(&held.consumers);
        refuse_link_out(&exported, &file)?;
        Consumers::load(&file).map_err(fault)?
    } else {
        Consumers::default()
    };
    read_with(&held, outputs, profile, consumers).map_err(fault)
}

/// Refuses a path that leads out of the exported tree through a symbolic
/// link: what stands there is not the commit's. A path that leads nowhere is
/// left to the reading of it.
fn refuse_link_out(exported: &crate::git::Exported, path: &Path) -> Result<(), Unread> {
    let (Ok(top), Ok(real)) = (exported.top.canonicalize(), path.canonicalize()) else {
        return Ok(());
    };
    if real.starts_with(&top) {
        return Ok(());
    }
    let shown = path.strip_prefix(&exported.top).unwrap_or(path).display();
    Err(Unread::Fault(format!(
        "{shown} is a link that leads out of the repository"
    )))
}

/// True for a path within a selected folder that the walk over the folder goes
/// into: it passes over a hidden name.
fn walked(within: &Path) -> bool {
    !within
        .iter()
        .any(|part| part.as_encoded_bytes().starts_with(b"."))
}

/// A submodule whose files could not be exported and that the build may read
/// from. Records, definitions, or consumers that are not there would look like
/// ones the commit never had.
fn missing_submodule<'a>(
    exported: &'a crate::git::Exported,
    held: &Source,
    profile: &Profile,
    registry: bool,
) -> Option<&'a Path> {
    let registry = registry
        .then(|| held.root.join(&held.consumers))
        .and_then(|file| file.parent()?.canonicalize().ok());
    let folders: Vec<PathBuf> = std::iter::once(&profile.ontology.corpus)
        .chain(&profile.selection.roots)
        .filter_map(|folder| held.root.join(folder).canonicalize().ok())
        .collect();
    let submodule = exported.missing.iter().find(|submodule| {
        submodule.canonicalize().is_ok_and(|submodule| {
            let holds = |folder: &PathBuf| folder.starts_with(&submodule);
            let selected = |folder: &PathBuf| submodule.strip_prefix(folder).is_ok_and(walked);
            registry.as_ref().is_some_and(holds)
                || folders
                    .iter()
                    .any(|folder| holds(folder) || selected(folder))
        })
    })?;
    Some(submodule.strip_prefix(&exported.top).unwrap_or(submodule))
}

/// The index of the release `tag`, made again from the tree of the tag. The
/// comparison takes its consumers from the source, so the registry of the tag
/// is not read.
fn index_of_tag(
    source: &Source,
    outputs: &Outputs,
    tag: &str,
    version: &Version,
) -> Result<Index, CoreError> {
    let checked = read_commit(source, outputs, &format!("refs/tags/{tag}"), false).map_err(
        |unread| match unread {
            Unread::Failed(error) => error,
            Unread::Fault(detail) => CoreError::Input {
                path: format!("the release tag {tag}"),
                detail: format!(
                    "{detail}; {USE_PREVIOUS}, or, if the tag was made before this tool was used, set another release.tagPrefix in the profile"
                ),
            },
        },
    )?;
    blocking_in_tag(&checked, tag).map_or(Ok(()), Err)?;
    Ok(Index::of(
        &checked.profile,
        &checked.records,
        &checked.relationships,
        &version.to_string(),
        outputs,
    ))
}

/// The source as `commit` holds it, for the release that names the commit.
///
/// The user has seen `check` and `diff` for the source as it stands, `seen`.
/// Where the two differ, for whatever reason, the build stops: a file git
/// ignores or was told not to look at, a link or a submodule that is not
/// committed, or a file outside the repository.
fn read_as_committed(
    source: &Source,
    outputs: &Outputs,
    commit: &str,
    seen: &Checked,
) -> Result<Checked, CoreError> {
    let differs = |what: &str| {
        refused(
            "source-not-committed",
            format!(
                "the source as it stands is not the one the commit {commit} holds: {what}; commit what the build reads, or leave it out of the source, then build"
            ),
        )
    };
    let held = read_commit(source, outputs, commit, true).map_err(|unread| match unread {
        Unread::Failed(error) => error,
        Unread::Fault(detail) => differs(&detail),
    })?;
    difference(seen, &held, source).map_or(Ok(held), |what| Err(differs(&what)))
}

/// The first part of the source that is not the same in both.
fn difference(seen: &Checked, held: &Checked, source: &Source) -> Option<String> {
    if seen.profile != held.profile {
        return Some(format!("{} differs", source.profile.display()));
    }
    if seen.consumers != held.consumers {
        return Some(format!("{} differs", source.consumers.display()));
    }
    if seen.ontology != held.ontology {
        return Some(format!("{} differs", seen.profile.ontology.corpus));
    }
    let by_path = |checked: &Checked| -> BTreeMap<String, crate::model::Record> {
        let records = checked.records.iter();
        records.map(|r| (r.path.clone(), r.clone())).collect()
    };
    let (ours, theirs) = (by_path(seen), by_path(held));
    let path = ours
        .iter()
        .find(|(path, record)| theirs.get(*path) != Some(record))
        .or_else(|| theirs.iter().find(|(path, _)| !ours.contains_key(*path)));
    if let Some((path, _)) = path {
        return Some(format!("{path} differs"));
    }
    if seen.relationships != held.relationships {
        return Some("the relationships differ".to_owned());
    }
    // A finding in both is a fault of the source, and is reported as one.
    let own = |finding: &&Finding| seen.findings.iter().all(|f| f.detail != finding.detail);
    let finding = held.findings.iter().find(own);
    finding.map(|finding| finding.detail.clone())
}

/// The index of the release in the directory `dir`.
fn index_in(dir: &Path) -> Result<Index, CoreError> {
    let release = Release::open(dir)?;
    let path = dir.join("index.json");
    let value = release.json("index.json").map_err(|_| CoreError::Input {
        path: path.display().to_string(),
        detail: "the previous release has no readable index".to_owned(),
    })?;
    let format = value
        .get("formatVersion")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let supported = crate::interfaces::version_of("release-format").unwrap_or_default();
    validator_for(format, &supported)("index.schema.json", &value)
        .map_err(|error| CoreError::input(&path, &error))?;
    if major(format) != major(&supported) {
        return Err(CoreError::input(
            &path,
            &format!("the release follows format {format}; this build reads {supported}"),
        ));
    }
    serde_json::from_value(value).map_err(|error| CoreError::input(&path, &error))
}

fn major(version: &str) -> Option<u64> {
    Version::parse(version).ok().map(|version| version.major)
}

type Validate = fn(&str, &Value) -> Result<(), CoreError>;

/// How a file of a release of this format version is held to its schema. A
/// reader takes any release whose major number it knows, and ignores what a
/// later minor version added.
fn validator_for(format: &str, supported: &str) -> Validate {
    let later = Version::parse(format)
        .ok()
        .zip(Version::parse(supported).ok())
        .is_some_and(|(format, supported)| {
            format.major == supported.major && format.minor > supported.minor
        });
    if later {
        crate::schema::validate_later
    } else {
        crate::schema::validate
    }
}

/// The release tag a build or a comparison follows. Without a version it is
/// the newest. With one it is the newest below that version, so that a
/// release can be built at the commit its own tag names; a tag above the
/// version means the version is too low.
fn tag_before(
    source: &Source,
    prefix: &str,
    version: Option<&str>,
) -> Result<Option<(String, Version)>, CoreError> {
    let mut tags = crate::git::release_tags(&source.root, prefix)?;
    let Some(version) = version.and_then(|version| Version::parse(version).ok()) else {
        return Ok(tags.pop());
    };
    if let Some((tag, _)) = tags.iter().find(|(_, tagged)| *tagged > version) {
        return Err(CoreError::Refused {
            reason: "version-too-low",
            detail: format!("{version} is below the release tag {tag}"),
        });
    }
    Ok(tags.into_iter().rfind(|(_, tagged)| *tagged < version))
}

/// The index of the previous release.
fn prior(
    source: &Source,
    previous: &Previous,
    outputs: &Outputs,
    version: Option<&str>,
) -> Result<Option<Index>, CoreError> {
    match previous {
        Previous::Initial => Ok(None),
        Previous::Directory(dir) => index_in(dir).map(Some),
        Previous::NewestTag => {
            let profile = Profile::load(&source.root.join(&source.profile))?;
            tag_before(source, &profile.release.tag_prefix, version)?
                .map(|(tag, version)| index_of_tag(source, outputs, &tag, &version))
                .transpose()
        },
    }
}

/// Compares the vault with the previous release.
///
/// # Errors
///
/// Returns an error if the vault or the previous release cannot be read, and
/// [`CoreError::Findings`] if the vault does not pass `check`.
pub fn compare(
    source: &Source,
    previous: &Previous,
    outputs: &Outputs,
    version: Option<&str>,
) -> Result<(Checked, Index, ChangeList), CoreError> {
    let checked = read(source, outputs)?;
    blocking(&checked).map_or(Ok(()), Err)?;
    let earlier = prior(source, previous, outputs, version)?;
    let index = Index::of(
        &checked.profile,
        &checked.records,
        &checked.relationships,
        version.unwrap_or("0.0.0"),
        outputs,
    );
    let list = classify(
        earlier.as_ref(),
        &index,
        &checked.profile,
        &checked.consumers,
        version,
    );
    Ok((checked, index, list))
}

const fn refused(reason: &'static str, detail: String) -> CoreError {
    CoreError::Refused { reason, detail }
}

/// Applies the version rules to the version a build was asked for: the check
/// [`build`] makes before it writes anything.
///
/// # Errors
///
/// Returns [`CoreError::Refused`] if the change list holds a refusal, if the
/// version does not follow the previous release, or if it is lower than the
/// lowest version the changes allow.
pub fn check_version(version: &Version, list: &ChangeList) -> Result<(), CoreError> {
    if let Some(first) = list.refusals.first() {
        return Err(refused(first.kind, first.summary.clone()));
    }
    let parse = |text: &Option<String>| text.as_deref().and_then(|text| Version::parse(text).ok());
    if let Some(previous) = parse(&list.previous_version).filter(|previous| version <= previous) {
        return Err(refused(
            "version-too-low",
            format!("{version} does not follow the previous release {previous}"),
        ));
    }
    if let Some(minimum) = parse(&list.minimum_version).filter(|minimum| version < minimum) {
        return Err(refused(
            "version-too-low",
            format!(
                "{version} is lower than {minimum}, the lowest version these changes allow (level {})",
                list.level
            ),
        ));
    }
    Ok(())
}

fn check_out(out: &Path) -> Result<(), CoreError> {
    let occupied = match std::fs::read_dir(out) {
        Ok(mut entries) => entries.next().is_some(),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
        Err(error) => return Err(CoreError::io(out, &error)),
    };
    if occupied {
        return Err(refused(
            "output-directory-not-empty",
            format!("{} exists and is not empty", out.display()),
        ));
    }
    Ok(())
}

/// Every file of the release except the manifest.
fn pending(
    model: &Model,
    outputs: &Outputs,
    index: &Index,
    list: &ChangeList,
) -> Result<Vec<Pending>, CoreError> {
    let own = |path: &str, media_type: &str, bytes: Vec<u8>| Pending {
        path: path.to_owned(),
        media_type: media_type.to_owned(),
        output: None,
        bytes,
    };
    let mut files = vec![
        own(
            "changes.json",
            "application/json",
            json_bytes(&serde_json::to_value(list).unwrap_or(Value::Null)),
        ),
        own("CHANGES.md", "text/markdown", markdown(list).into_bytes()),
        own(
            "index.json",
            "application/json",
            json_bytes(&serde_json::to_value(index).unwrap_or(Value::Null)),
        ),
    ];
    let mut paths = BTreeSet::new();
    for (name, mapping) in &model.profile.outputs {
        let output = outputs.get(name).ok_or_else(|| CoreError::Output {
            output: name.clone(),
            key: None,
            attribute: None,
            detail: "this build does not register the output".to_owned(),
        })?;
        for file in output.emit(model, mapping)? {
            let safe = !file.path.is_empty()
                && !file.path.starts_with('/')
                && !file.path.contains('\\')
                && file
                    .path
                    .split('/')
                    .all(|part| !part.is_empty() && part != "." && part != "..");
            let path = format!("{name}/{}", file.path);
            if !safe || !paths.insert(path.clone()) {
                return Err(CoreError::Output {
                    output: name.clone(),
                    key: None,
                    attribute: None,
                    detail: format!(
                        "it wrote '{}', which is outside its directory or written twice",
                        file.path
                    ),
                });
            }
            files.push(Pending {
                path,
                media_type: file.media_type,
                output: Some(name.clone()),
                bytes: file.bytes,
            });
        }
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(files)
}

fn manifest(model: &Model, outputs: &Outputs, files: &[Pending]) -> Value {
    let mut release = Map::new();
    release.insert("version".to_owned(), json!(model.identity.version));
    release.insert(
        "previousVersion".to_owned(),
        json!(model.identity.previous_version),
    );
    release.insert("date".to_owned(), json!(model.identity.date));
    release.insert(
        "sourceCommit".to_owned(),
        json!(model.identity.source_commit),
    );
    if let Some(repository) = &model.identity.source_repository {
        release.insert("sourceRepository".to_owned(), json!(repository));
    }
    let mut listed: Vec<Value> = model
        .profile
        .outputs
        .keys()
        .filter_map(|name| outputs.get(name))
        .map(|output| json!({ "name": name_of(output), "version": version_of(output) }))
        .collect();
    listed.sort_by_key(|output| output["name"].as_str().map(str::to_owned));
    let files: Vec<Value> = files
        .iter()
        .map(|file| {
            let mut entry = Map::new();
            entry.insert("path".to_owned(), json!(file.path));
            entry.insert("size".to_owned(), json!(file.bytes.len()));
            entry.insert("sha256".to_owned(), json!(sha256(&file.bytes)));
            entry.insert("mediaType".to_owned(), json!(file.media_type));
            if let Some(output) = &file.output {
                entry.insert("output".to_owned(), json!(output));
            }
            Value::Object(entry)
        })
        .collect();
    json!({
        "formatVersion": crate::interfaces::version_of("release-format").unwrap_or_default(),
        "release": release,
        "profile": {
            "name": model.profile.name,
            "version": model.profile.version,
            "interfaceVersion": model.profile.interface_version,
        },
        "ontology": { "id": model.ontology.id, "version": model.ontology.version },
        "tool": { "name": "mif-release", "version": env!("CARGO_PKG_VERSION") },
        "counts": {
            "records": model.record_counts(),
            "relationships": model.relationship_counts(),
        },
        "outputs": listed,
        "files": files,
    })
}

/// Builds a release directory.
///
/// # Errors
///
/// Returns [`CoreError::Findings`] if the vault does not pass `check`,
/// [`CoreError::Refused`] if the version rules or the output directory
/// forbid the build, and an input or output error otherwise.
pub fn build(request: &BuildRequest, outputs: &Outputs) -> Result<Value, CoreError> {
    let version = Version::parse(&request.version)
        .ok()
        .filter(|version| version.pre.is_empty() && version.build.is_empty())
        .ok_or_else(|| CoreError::Input {
            path: "--version".to_owned(),
            detail: format!(
                "'{}' is not three numbers separated by full stops",
                request.version
            ),
        })?;
    let (checked, index, list) = compare(
        &request.source,
        &request.previous,
        outputs,
        Some(&request.version),
    )?;
    check_version(&version, &list)?;
    check_out(&request.out)?;
    // A caller that states the commit answers for the files it gives.
    let (checked, source) = if let Some(identity) = &request.identity {
        (checked, identity.clone())
    } else {
        let root = &request.source.root;
        let identity = crate::git::identity(root)?;
        let prefix = &checked.profile.release.tag_prefix;
        crate::git::refuse_tagged_elsewhere(root, prefix, &version, &identity.commit)?;
        let held = read_as_committed(&request.source, outputs, &identity.commit, &checked)?;
        (held, identity)
    };
    let model = checked.into_model(Identity {
        version: request.version.clone(),
        previous_version: list.previous_version.clone(),
        date: source.date,
        source_commit: source.commit,
        source_repository: source.repository,
    })?;
    let files = pending(&model, outputs, &index, &list)?;
    let manifest_bytes = json_bytes(&manifest(&model, outputs, &files));
    crate::schema::validate(
        "manifest.schema.json",
        &serde_json::from_slice(&manifest_bytes).unwrap_or(Value::Null),
    )?;
    write_release(&request.out, &files, &manifest_bytes)?;
    Ok(json!({
        "version": request.version,
        "directory": request.out.display().to_string(),
        "manifestSha256": sha256(&manifest_bytes),
        "files": files.len(),
    }))
}

/// Writes every file of the release, the manifest last. When one cannot be
/// written, those already written are removed, so that the next build finds
/// the directory as this one did.
fn write_release(out: &Path, files: &[Pending], manifest: &[u8]) -> Result<(), CoreError> {
    let existed = out.is_dir();
    let all = files
        .iter()
        .map(|file| (file.path.as_str(), file.bytes.as_slice()))
        .chain([("manifest.json", manifest)]);
    let mut attempted = Vec::new();
    for (path, bytes) in all {
        attempted.push(path);
        if let Err(error) = write(&out.join(path), bytes) {
            clear(out, &attempted, existed);
            return Err(error);
        }
    }
    Ok(())
}

/// Removes the files at `paths` and the folders that then hold nothing. What
/// cannot be removed stays: the error that led here is the one to report.
fn clear(out: &Path, paths: &[&str], keep_out: bool) {
    for path in paths {
        let _ = std::fs::remove_file(out.join(path));
    }
    let folders: BTreeSet<&Path> = paths
        .iter()
        .flat_map(|path| Path::new(path).ancestors().skip(1))
        .filter(|folder| !(keep_out && folder.as_os_str().is_empty()))
        .collect();
    // The deepest first; `remove_dir` leaves a folder that is not empty.
    for folder in folders.iter().rev() {
        let _ = std::fs::remove_dir(out.join(folder));
    }
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), CoreError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| CoreError::io(parent, &error))?;
    }
    std::fs::write(path, bytes).map_err(|error| CoreError::io(path, &error))
}

fn check(name: &str, findings: &[Finding]) -> Value {
    json!({ "name": name, "ok": findings.is_empty(), "findings": findings })
}

fn layout(release: &Release) -> Vec<Finding> {
    let mut findings = Vec::new();
    let supported = crate::interfaces::version_of("release-format").unwrap_or_default();
    let format = release
        .manifest
        .get("formatVersion")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let validate = validator_for(format, &supported);
    let invalid = |path: &str, schema: &str, value: &Value| {
        validate(schema, value)
            .err()
            .map(|error| Finding::new("invalid-release-file", error.to_string()).at(path))
    };
    findings.extend(invalid(
        "manifest.json",
        "manifest.schema.json",
        &release.manifest,
    ));
    for (path, schema) in [
        ("changes.json", "changes.schema.json"),
        ("index.json", "index.schema.json"),
    ] {
        match release.json(path) {
            Ok(value) => {
                findings.extend(invalid(path, schema, &value));
                if value.get("version").and_then(Value::as_str) != Some(release.version()) {
                    findings.push(
                        Finding::new(
                            "version-mismatch",
                            format!(
                                "{path} does not carry the release version {}",
                                release.version()
                            ),
                        )
                        .at(path),
                    );
                }
            },
            Err(finding) => findings.push(*finding),
        }
    }
    if major(format) != major(&supported) {
        findings.push(
            Finding::new(
                "unsupported-format-version",
                format!("the release follows format {format}; this build reads {supported}"),
            )
            .at("manifest.json"),
        );
    }
    findings.extend(placement(release));
    findings
}

/// Compares the files in the directory with the files the manifest lists:
/// every file is listed, every listed file is there, and each sits in the
/// directory of an output the manifest lists.
fn placement(release: &Release) -> Vec<Finding> {
    let mut findings = Vec::new();
    let listed: BTreeMap<&str, &Value> = release
        .manifest
        .get("files")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|file| Some((file.get("path")?.as_str()?, file)))
        .collect();
    let outputs: BTreeSet<&str> = release
        .manifest
        .get("outputs")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|output| output.get("name")?.as_str())
        .collect();
    for path in release
        .files
        .keys()
        .filter(|path| !listed.contains_key(path.as_str()))
    {
        findings.push(
            Finding::new(
                "unlisted-file",
                format!("{path} is not listed in the manifest"),
            )
            .at(path),
        );
    }
    for (path, file) in &listed {
        if !release.files.contains_key(*path) {
            findings.push(
                Finding::new(
                    "missing-file",
                    format!("{path} is listed in the manifest and is missing"),
                )
                .at(*path),
            );
        }
        let owner = file.get("output").and_then(Value::as_str);
        let directory = path.split_once('/').map(|(directory, _)| directory);
        if owner != directory || owner.is_some_and(|owner| !outputs.contains(owner)) {
            findings.push(
                Finding::new(
                    "misplaced-file",
                    format!("{path} is not in the directory of an output the manifest lists"),
                )
                .at(*path),
            );
        }
    }
    findings
}

fn checksums(release: &Release) -> Vec<Finding> {
    let mut findings = Vec::new();
    let files = release.manifest.get("files").and_then(Value::as_array);
    for file in files.into_iter().flatten() {
        let Some(path) = file.get("path").and_then(Value::as_str) else {
            continue;
        };
        let Some(bytes) = release.file(path) else {
            continue;
        };
        let size = file.get("size").and_then(Value::as_u64);
        let sum = file.get("sha256").and_then(Value::as_str);
        if size != u64::try_from(bytes.len()).ok() || sum != Some(sha256(bytes).as_str()) {
            findings.push(
                Finding::new(
                    "checksum-mismatch",
                    format!("{path} does not match the size and checksum in the manifest"),
                )
                .at(path),
            );
        }
    }
    findings
}

/// Verifies the release at `dir`, reading nothing else.
///
/// # Errors
///
/// Returns an error only if the directory or its manifest cannot be read.
/// Everything else that is wrong is a finding in the returned document.
pub fn verify(dir: &Path, outputs: &Outputs) -> Result<Value, CoreError> {
    let release = Release::open(dir)?;
    let manifest_path = dir.join("manifest.json");
    let manifest_bytes =
        std::fs::read(&manifest_path).map_err(|error| CoreError::io(&manifest_path, &error))?;
    let mut checks = vec![
        check("layout", &layout(&release)),
        check("checksums", &checksums(&release)),
    ];
    let listed = release.manifest.get("outputs").and_then(Value::as_array);
    for output in listed.into_iter().flatten() {
        let name = output
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default();
        // An output this build does not know is left alone, as the release
        // format tells every reader to do.
        if let Some(output) = outputs.get(name) {
            checks.push(check(name, &output.verify(&release)));
        }
    }
    let ok = checks.iter().all(|check| check["ok"] == true);
    // A damaged manifest may hold no version, or text that is not one.
    let version = Version::parse(release.version())
        .ok()
        .filter(|version| version.pre.is_empty() && version.build.is_empty())
        .map(|version| version.to_string());
    Ok(json!({
        "ok": ok,
        "version": version,
        "manifestSha256": sha256(&manifest_bytes),
        "checks": checks,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pending_file(path: &str) -> Pending {
        Pending {
            path: path.to_owned(),
            media_type: "text/plain".to_owned(),
            output: None,
            bytes: b"x".to_vec(),
        }
    }

    /// The second file cannot be written, because the first has the name of
    /// its folder. Nothing of the release is left, and what was there before
    /// is.
    #[test]
    fn a_release_that_cannot_be_written_whole_leaves_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let files = ["deep/er/one", "deep/er/one/two"].map(pending_file);
        let absent = dir.path().join("absent");
        assert!(write_release(&absent, &files, b"{}").is_err());
        assert!(!absent.exists());
        let empty = dir.path().join("empty");
        std::fs::create_dir(&empty).unwrap();
        assert!(write_release(&empty, &files, b"{}").is_err());
        assert!(check_out(&empty).is_ok() && empty.is_dir());
        assert!(write_release(&empty, &files[..1], b"{}").is_ok());
        assert!(empty.join("manifest.json").is_file());
    }
}
