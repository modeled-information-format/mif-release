//! The source's history, read through the `git` command.
//!
//! A release names the commit it was built from, and the previous release
//! can be rebuilt from the newest release tag. Nothing here writes to the
//! repository.

use std::path::{Path, PathBuf};
use std::process::Command;

use semver::Version;

use crate::CoreError;
use crate::model::SourceIdentity;

fn failed(detail: impl Into<String>) -> CoreError {
    CoreError::Git {
        detail: detail.into(),
    }
}

/// The `git` command, held to the folder it is given. Git sets these variables
/// for a hook and for `git rebase --exec`, and each of them comes before the
/// folder: the command would answer for another repository or another index.
fn git_command() -> Command {
    let mut command = Command::new("git");
    for name in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_COMMON_DIR",
        "GIT_IMPLICIT_WORK_TREE",
        "GIT_PREFIX",
        "GIT_INDEX_FILE",
        "GIT_OBJECT_DIRECTORY",
        "GIT_ALTERNATE_OBJECT_DIRECTORIES",
        "GIT_SHALLOW_FILE",
        "GIT_NAMESPACE",
    ] {
        command.env_remove(name);
    }
    // A local `git replace` shows another object under a commit's name. No
    // clone has it, so the release would not be what the commit holds.
    command.env("GIT_NO_REPLACE_OBJECTS", "1");
    command
}

fn git(root: &Path, arguments: &[&str]) -> Result<String, CoreError> {
    let output = git_command()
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

    fn git(&self, arguments: &[&str]) -> Result<String, CoreError> {
        self.run(arguments.iter().map(std::ffi::OsStr::new))
    }

    fn run<'b>(
        &self,
        arguments: impl Iterator<Item = &'b std::ffi::OsStr>,
    ) -> Result<String, CoreError> {
        let output = git_command()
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
            .env("GIT_INDEX_FILE", &self.file)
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

/// The commit checked out at `root` and its committer date.
///
/// # Errors
///
/// Returns [`CoreError::Git`] if `root` is not in a git repository with at
/// least one commit, and [`CoreError::Refused`] if the source holds changes
/// that are not committed.
pub fn identity(root: &Path) -> Result<SourceIdentity, CoreError> {
    let commit = git(root, &["rev-parse", "HEAD"])?;
    // The build reads the commit, not these files. A change that is not
    // committed would be left out of the release, so it stops the build.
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

/// The tree of a commit, written to a folder.
#[derive(Debug)]
pub struct Exported {
    /// The top folder of the tree.
    pub top: PathBuf,
    /// The folder within it that corresponds to the source root.
    pub root: PathBuf,
    /// The submodules whose files are not there, because this copy of the
    /// repository does not hold the commit recorded for them.
    pub missing: Vec<PathBuf>,
}

/// Writes the tree of `commit`, a name git knows a commit by, under `into`, an empty directory, with the files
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
pub fn export(root: &Path, commit: &str, into: &Path) -> Result<Exported, CoreError> {
    let top = PathBuf::from(git(root, &["rev-parse", "--show-toplevel"])?);
    let within = git(root, &["rev-parse", "--show-prefix"])?;
    let tree = into.join("tree");
    let mut missing = Vec::new();
    write_tree(&top, commit, into, &tree, &mut missing)?;
    Ok(Exported {
        root: tree.join(within),
        top: tree,
        missing,
    })
}

/// Writes one commit of the repository at `top` to the folder `tree`, then
/// each submodule at the commit recorded for it.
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
        // A folder that is not a checkout of its own would answer for the
        // repository around it.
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
