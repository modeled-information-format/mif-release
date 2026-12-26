//! The source's history, read through the `git` command.
//!
//! A release names the commit it was built from, and the previous release
//! can be rebuilt from the newest release tag. Nothing here writes to the
//! repository.

use std::io::{Seek as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use semver::Version;

use crate::CoreError;
use crate::model::SourceIdentity;

fn failed(detail: impl Into<String>) -> CoreError {
    CoreError::Git {
        detail: detail.into(),
    }
}

fn git(root: &Path, arguments: &[&str]) -> Result<String, CoreError> {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(arguments)
        .output()
        .map_err(|error| failed(format!("git could not be run: {error}")))?;
    if !output.status.success() {
        return Err(failed(format!(
            "git {} failed in {}: {}",
            arguments.join(" "),
            root.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    Ok(text(&output.stdout))
}

/// What git wrote, without the line ending after it. A space may belong to a
/// path.
fn text(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    text.strip_suffix('\n').unwrap_or(&text).to_owned()
}

/// An index of its own, in `file`, that holds the tree of one commit of the
/// repository whose top folder is `top`.
///
/// The user's index may mark a file as one not to look at, may hold what is
/// staged and not committed, and must not be written to.
struct OwnIndex<'a> {
    top: &'a Path,
    file: PathBuf,
}

impl<'a> OwnIndex<'a> {
    fn of(top: &'a Path, treeish: &str, file: PathBuf) -> Result<Self, CoreError> {
        let index = Self { top, file };
        index.git(&["read-tree", "--no-sparse-checkout", treeish])?;
        Ok(index)
    }

    fn command(&self) -> Command {
        let mut command = Command::new("git");
        command
            .arg("-C")
            .arg(self.top)
            // None of these may write beside the repository's own index, or
            // mark a file as one not to look at.
            .args(["-c", "core.splitIndex=false", "-c", "core.fsmonitor=false"])
            .args([
                "-c",
                "core.ignoreStat=false",
                "-c",
                "core.sparseCheckout=false",
            ])
            .env("GIT_INDEX_FILE", &self.file);
        command
    }

    fn git(&self, arguments: &[&str]) -> Result<String, CoreError> {
        self.run(arguments.iter().map(std::ffi::OsStr::new))
    }

    fn run<'b>(
        &self,
        arguments: impl Iterator<Item = &'b std::ffi::OsStr>,
    ) -> Result<String, CoreError> {
        let output = self
            .command()
            .args(arguments)
            .output()
            .map_err(|error| failed(format!("git could not be run: {error}")))?;
        if output.status.success() {
            Ok(text(&output.stdout))
        } else {
            Err(failed(format!(
                "a commit of {} could not be read: {}",
                self.top.display(),
                String::from_utf8_lossy(&output.stderr).trim()
            )))
        }
    }

    /// Each submodule: the commit recorded for it, and its path from the top
    /// folder.
    fn submodules(&self) -> Result<Vec<(String, String)>, CoreError> {
        let listed = self.git(&["ls-files", "--stage", "-z"])?;
        Ok(listed
            .split('\0')
            .filter_map(|entry| {
                let (about, path) = entry.strip_prefix("160000 ")?.split_once('\t')?;
                let (commit, _) = about.split_once(' ')?;
                Some((commit.to_owned(), path.to_owned()))
            })
            .collect())
    }
}

/// An empty folder that only this user can open. It is removed when the value
/// goes.
fn scratch() -> Result<tempfile::TempDir, CoreError> {
    tempfile::Builder::new()
        .prefix("mif-release-index-")
        .tempdir()
        .map_err(|error| CoreError::io(&std::env::temp_dir(), &error))
}

/// The commit checked out at `root` and its committer date.
///
/// # Errors
///
/// Returns [`CoreError::Git`] if `root` is not in a git repository with at
/// least one commit, and [`CoreError::Refused`] if the source holds changes
/// that are not committed.
pub fn identity(root: &Path) -> Result<SourceIdentity, CoreError> {
    let commit = git(root, &["rev-parse", "HEAD"])?;
    // A release states the commit it was built from, so the files read must
    // be that commit's: nothing changed and nothing untracked, whatever the
    // user's configuration hides.
    let changed = git(
        root,
        &[
            "status",
            "--porcelain",
            "--untracked-files=all",
            "--ignore-submodules=none",
            "--",
            ".",
        ],
    )?;
    if let Some(first) = changed.lines().next() {
        return Err(CoreError::Refused {
            reason: "source-not-committed",
            detail: format!(
                "the source has {} change(s) that are not committed, the first being '{}'; commit them, then build",
                changed.lines().count(),
                first.trim()
            ),
        });
    }
    let seconds: i64 = git(
        root,
        &["log", "-1", "--no-show-signature", "--format=%ct", "HEAD"],
    )?
    .parse()
    .map_err(|error| failed(format!("the commit date is not a number: {error}")))?;
    Ok(SourceIdentity {
        commit,
        date: crate::text::utc_timestamp(seconds),
        repository: None,
    })
}

fn not_committed(file: &str, why: &str) -> CoreError {
    CoreError::Refused {
        reason: "source-not-committed",
        detail: format!(
            "the build reads {file}, which {why}, so no commit of the source holds it as it is; commit it or leave it out of the source, then build"
        ),
    }
}

/// What a build read, as paths that start at the source root where they are
/// relative.
#[derive(Debug, Default)]
pub struct Read {
    /// The files.
    pub files: Vec<PathBuf>,
    /// The paths whose symbolic links were followed.
    pub links: Vec<PathBuf>,
    /// The folders whose records are all read.
    pub folders: Vec<PathBuf>,
}

/// Refuses the build if the commit checked out at `root` does not hold what
/// was read as it is.
///
/// That is so when git ignores a file or a link that leads to one, which
/// `git status` does not say; when a file lies outside the repository; when
/// it has a change, also one git was told not to look at; when a record the
/// commit holds is not there; and when a submodule stands at another commit.
///
/// # Errors
///
/// Returns [`CoreError::Refused`] naming the first such file,
/// [`CoreError::Io`] if a file is not there, and [`CoreError::Git`] if git
/// cannot tell.
pub fn refuse_uncommitted(root: &Path, what: &Read) -> Result<(), CoreError> {
    let real = |path: &Path| {
        path.canonicalize()
            .map_err(|error| CoreError::io(path, &error))
    };
    let top = real(Path::new(&git(root, &["rev-parse", "--show-toplevel"])?))?;
    // Each path is the real one: git does not look through a link.
    let mut paths = Vec::new();
    for file in &what.files {
        let path = real(&root.join(file))?;
        if !path.starts_with(&top) {
            return Err(not_committed(
                &file.display().to_string(),
                "lies outside the repository",
            ));
        }
        paths.push(path);
    }
    for path in what.files.iter().chain(&what.links) {
        paths.extend(
            links_of(root, path)?
                .into_iter()
                .filter(|link| link.starts_with(&top)),
        );
    }
    paths.sort();
    paths.dedup();
    let folders = what
        .folders
        .iter()
        .filter_map(|folder| root.join(folder).canonicalize().ok())
        .collect::<Vec<_>>();
    refuse_within(&top, paths, &folders)
}

/// Each symbolic link on the way from `root` to `path`, by the real path of
/// the folder it is in.
fn links_of(root: &Path, path: &Path) -> Result<Vec<PathBuf>, CoreError> {
    let mut links = Vec::new();
    let path = root.join(path);
    for step in path.ancestors().take_while(|step| *step != root) {
        let linked = step
            .symlink_metadata()
            .is_ok_and(|about| about.file_type().is_symlink());
        if let (true, Some(folder), Some(name)) = (linked, step.parent(), step.file_name()) {
            let folder = folder
                .canonicalize()
                .map_err(|error| CoreError::io(folder, &error))?;
            links.push(folder.join(name));
        }
    }
    Ok(links)
}

/// [`refuse_uncommitted`] for real paths within the repository whose top
/// folder is `top`. The files of a submodule are asked of the submodule, once
/// it stands at the commit the repository around it records.
fn refuse_within(
    top: &Path,
    mut files: Vec<PathBuf>,
    folders: &[PathBuf],
) -> Result<(), CoreError> {
    let scratch = scratch()?;
    let index = OwnIndex::of(top, "HEAD", scratch.path().join("index"))?;
    for (commit, path) in index.submodules()? {
        let submodule = top.join(&path);
        let (inside, outside) = files.into_iter().partition(|f| f.starts_with(&submodule));
        files = outside;
        let inside: Vec<PathBuf> = inside;
        if inside.is_empty() {
            continue;
        }
        if git(&submodule, &["rev-parse", "HEAD"])? != commit {
            return Err(not_committed(
                &path,
                "is a submodule at another commit than the one recorded for it",
            ));
        }
        refuse_within(&submodule, inside, folders)?;
    }
    refuse_changed(&index, &files, folders)?;
    refuse_ignored(&index, &files)
}

/// Refuses a file that differs from the one the commit holds, a file deleted
/// from a folder the build reads, and a record deleted from one of `folders`.
fn refuse_changed(
    index: &OwnIndex<'_>,
    files: &[PathBuf],
    folders: &[PathBuf],
) -> Result<(), CoreError> {
    let changed = index.git(&[
        "status",
        "--porcelain",
        "--no-renames",
        "--untracked-files=all",
        "--ignore-submodules=all",
        "-z",
    ])?;
    let record_of = |path: &Path| {
        path.extension().is_some_and(|extension| extension == "md")
            && folders.iter().any(|folder| {
                path.strip_prefix(folder).is_ok_and(|within| {
                    // The build passes over a name that starts with a full stop.
                    !within
                        .iter()
                        .any(|part| part.as_encoded_bytes().starts_with(b"."))
                })
            })
    };
    for entry in changed.split('\0') {
        // Two letters of state, a space, and the path from the top folder.
        let (Some(state), Some(path)) = (entry.get(..2), entry.get(3..)) else {
            continue;
        };
        let path = index.top.join(path);
        let gone = state.contains('D');
        let hit =
            |file: &PathBuf| file.starts_with(&path) || (gone && file.parent() == path.parent());
        if files.iter().any(hit) || (gone && record_of(&path)) {
            let shown = path.strip_prefix(index.top).unwrap_or(&path).display();
            return Err(not_committed(
                &shown.to_string(),
                "has a change that is not committed",
            ));
        }
    }
    Ok(())
}

/// Refuses a file that git ignores.
fn refuse_ignored(index: &OwnIndex<'_>, files: &[PathBuf]) -> Result<(), CoreError> {
    let unreadable = |error: std::io::Error| failed(format!("git check-ignore failed: {error}"));
    // The list goes through a file, so that neither side waits on a full
    // pipe.
    let mut list = tempfile::tempfile().map_err(unreadable)?;
    for path in files {
        list.write_all(path.as_os_str().as_encoded_bytes())
            .and_then(|()| list.write_all(b"\0"))
            .map_err(unreadable)?;
    }
    list.rewind().map_err(unreadable)?;
    let output = index
        .command()
        .args(["check-ignore", "-z", "--stdin"])
        .stdin(Stdio::from(list))
        .output()
        .map_err(unreadable)?;
    // 0: at least one is ignored. 1: none is.
    if !matches!(output.status.code(), Some(0 | 1)) {
        return Err(failed(format!(
            "git check-ignore failed in {}: {}",
            index.top.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    let ignored = String::from_utf8_lossy(&output.stdout).into_owned();
    ignored
        .split('\0')
        .find(|file| !file.is_empty())
        .map_or(Ok(()), |first| {
            let shown = Path::new(first).strip_prefix(index.top);
            let shown = shown.map_or_else(|_| first.to_owned(), |path| path.display().to_string());
            Err(not_committed(&shown, "git ignores"))
        })
}

/// The release tags, each with its version, lowest first: the tags made of
/// `prefix` followed by three numbers. A pre-release tag is not a release:
/// `build` never makes one.
///
/// # Errors
///
/// Returns [`CoreError::Git`] if the tags cannot be listed.
pub fn release_tags(root: &Path, prefix: &str) -> Result<Vec<(String, Version)>, CoreError> {
    // Not `git tag`, which puts several tags on a line where the user's
    // configuration asks for columns.
    let tags = git(
        root,
        &["for-each-ref", "--format=%(refname:strip=2)", "refs/tags"],
    )?;
    let mut found: Vec<(String, Version)> = tags
        .lines()
        .filter_map(|tag| {
            let version = Version::parse(tag.strip_prefix(prefix)?).ok()?;
            (version.pre.is_empty() && version.build.is_empty()).then(|| (tag.to_owned(), version))
        })
        .collect();
    found.sort_by(|a, b| a.1.cmp(&b.1));
    Ok(found)
}

/// Refuses to build `version` from `commit` when the release tag of that
/// version names another commit: the version is taken, and one version never
/// stands for two sources.
///
/// # Errors
///
/// Returns [`CoreError::Refused`] if the tag names another commit, and
/// [`CoreError::Git`] if the tags cannot be read.
pub fn refuse_tagged_elsewhere(
    root: &Path,
    prefix: &str,
    version: &Version,
    commit: &str,
) -> Result<(), CoreError> {
    let tags = release_tags(root, prefix)?;
    let Some((tag, _)) = tags.iter().find(|(_, tagged)| tagged == version) else {
        return Ok(());
    };
    let named = git(
        root,
        &[
            "rev-parse",
            "--verify",
            &format!("refs/tags/{tag}^{{commit}}"),
        ],
    )?;
    if named == commit {
        return Ok(());
    }
    Err(CoreError::Refused {
        reason: "version-too-low",
        detail: format!(
            "the release tag {tag} names the commit {named}, and the source is at {commit}; build at the commit of the tag, or build a higher version"
        ),
    })
}

/// The path of `file` from the top folder of the repository at `root`, or
/// `None` when it lies outside.
///
/// # Errors
///
/// Returns [`CoreError::Git`] if `root` is not in a repository, and
/// [`CoreError::Io`] if the folder of `file` is not there.
pub fn place(root: &Path, file: &Path) -> Result<Option<PathBuf>, CoreError> {
    let real = |path: &Path| {
        path.canonicalize()
            .map_err(|error| CoreError::io(path, &error))
    };
    let top = real(Path::new(&git(root, &["rev-parse", "--show-toplevel"])?))?;
    let (Some(folder), Some(name)) = (file.parent(), file.file_name()) else {
        return Ok(None);
    };
    let path = real(folder)?.join(name);
    Ok(path.strip_prefix(&top).ok().map(Path::to_owned))
}

/// The tree of a release tag, written to a folder.
#[derive(Debug)]
pub struct Exported {
    /// The top folder of the tree.
    pub top: PathBuf,
    /// The folder within it that corresponds to the source root.
    pub root: PathBuf,
    /// The submodules whose files are not there, because this copy of the
    /// repository does not hold the commit the tag records for them.
    pub missing: Vec<PathBuf>,
}

/// Writes the tree of `tag` under `into`, an empty directory, with the files
/// of its submodules.
///
/// The files are written through an index of their own, not with
/// `git archive`, which leaves out and rewrites files as `.gitattributes`
/// says: the previous release was built from all of them.
///
/// # Errors
///
/// Returns [`CoreError::Git`] if the tree cannot be exported, and
/// [`CoreError::Io`] if `into` cannot be written.
pub fn export(root: &Path, tag: &str, into: &Path) -> Result<Exported, CoreError> {
    let top = PathBuf::from(git(root, &["rev-parse", "--show-toplevel"])?);
    let within = git(root, &["rev-parse", "--show-prefix"])?;
    let tree = into.join("tree");
    let mut missing = Vec::new();
    write_tree(&top, &format!("refs/tags/{tag}"), into, &tree, &mut missing)?;
    Ok(Exported {
        root: tree.join(within),
        top: tree,
        missing,
    })
}

/// Writes one commit of the repository at `top` to the folder `tree`, then
/// each submodule at the commit recorded for it.
///
/// A submodule that is not checked out is left empty, as it is in the source.
fn write_tree(
    top: &Path,
    treeish: &str,
    into: &Path,
    tree: &Path,
    missing: &mut Vec<PathBuf>,
) -> Result<(), CoreError> {
    std::fs::create_dir_all(tree).map_err(|error| CoreError::io(tree, &error))?;
    let index = OwnIndex::of(top, treeish, into.join("index"))?;
    // git takes the prefix as text and puts it before each path as it is.
    let mut prefix = std::ffi::OsString::from("--prefix=");
    prefix.push(tree.join(""));
    index.run(
        [
            "checkout-index".as_ref(),
            "--all".as_ref(),
            prefix.as_os_str(),
        ]
        .into_iter(),
    )?;
    for (commit, path) in index.submodules()? {
        let (submodule, folder) = (top.join(&path), tree.join(&path));
        let empty = std::fs::read_dir(&submodule).is_ok_and(|mut files| files.next().is_none());
        if empty {
            continue;
        }
        let commit = format!("{commit}^{{commit}}");
        if submodule.join(".git").exists() && git(&submodule, &["cat-file", "-e", &commit]).is_ok()
        {
            write_tree(&submodule, &commit, into, &folder, missing)?;
        } else {
            missing.push(folder);
        }
    }
    Ok(())
}
