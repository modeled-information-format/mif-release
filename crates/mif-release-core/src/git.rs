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
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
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
        &["status", "--porcelain", "--untracked-files=all", "--", "."],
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

/// Refuses the build if one of `files` cannot be in a commit of the
/// repository at `root`: git ignores it, which `git status` does not say, or
/// it lies outside the repository. A relative path starts at `root`.
///
/// # Errors
///
/// Returns [`CoreError::Refused`] naming the first such file,
/// [`CoreError::Io`] if a file is not there, and [`CoreError::Git`] if git
/// cannot tell.
pub fn refuse_uncommitted(root: &Path, files: &[PathBuf]) -> Result<(), CoreError> {
    let refused = |file: &str, why: &str| CoreError::Refused {
        reason: "source-not-committed",
        detail: format!(
            "the build reads {file}, which {why}, so no commit of the source holds it; commit it or leave it out of the source, then build"
        ),
    };
    let real = |path: &Path| {
        path.canonicalize()
            .map_err(|error| CoreError::io(path, &error))
    };
    let unreadable = |error: std::io::Error| failed(format!("git check-ignore failed: {error}"));
    let top = real(Path::new(&git(root, &["rev-parse", "--show-toplevel"])?))?;
    // The list goes through a file, so that neither side waits on a full
    // pipe. Each path is the real one: git does not look through a link.
    let mut list = tempfile::tempfile().map_err(unreadable)?;
    for file in files {
        let path = real(&root.join(file))?;
        if !path.starts_with(&top) {
            return Err(refused(
                &file.display().to_string(),
                "lies outside the repository",
            ));
        }
        list.write_all(path.as_os_str().as_encoded_bytes())
            .and_then(|()| list.write_all(b"\0"))
            .map_err(unreadable)?;
    }
    list.rewind().map_err(unreadable)?;
    let output = Command::new("git")
        .arg("-C")
        .arg(&top)
        .args(["check-ignore", "-z", "--stdin"])
        .stdin(Stdio::from(list))
        .output()
        .map_err(unreadable)?;
    // 0: at least one is ignored. 1: none is.
    if !matches!(output.status.code(), Some(0 | 1)) {
        return Err(failed(format!(
            "git check-ignore failed in {}: {}",
            root.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    let ignored = String::from_utf8_lossy(&output.stdout).into_owned();
    ignored
        .split('\0')
        .find(|file| !file.is_empty())
        .map_or(Ok(()), |first| {
            let shown = Path::new(first).strip_prefix(&top);
            let shown = shown.map_or_else(|_| first.to_owned(), |path| path.display().to_string());
            Err(refused(&shown, "git ignores"))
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
    let tags = git(root, &["tag", "--list", &format!("{prefix}*")])?;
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

/// Writes the tree of `tag` under `into`, an empty directory, and returns the
/// directory within it that corresponds to `root`.
///
/// The files are written through an index of their own, not with
/// `git archive`, which leaves out and rewrites files as `.gitattributes`
/// says: the previous release was built from all of them.
///
/// # Errors
///
/// Returns [`CoreError::Git`] if the tree cannot be exported, and
/// [`CoreError::Io`] if `into` cannot be written.
pub fn export(root: &Path, tag: &str, into: &Path) -> Result<PathBuf, CoreError> {
    let top = PathBuf::from(git(root, &["rev-parse", "--show-toplevel"])?);
    let within = git(root, &["rev-parse", "--show-prefix"])?;
    let tree = into.join("tree");
    std::fs::create_dir_all(&tree).map_err(|error| CoreError::io(&tree, &error))?;
    // git takes the prefix as text and puts it before each path as it is.
    let mut prefix = std::ffi::OsString::from("--prefix=");
    prefix.push(tree.join(""));
    let run = |arguments: &[&std::ffi::OsStr]| {
        let output = Command::new("git")
            .arg("-C")
            .arg(&top)
            // Neither setting may write beside the repository's own index.
            .args(["-c", "core.splitIndex=false", "-c", "core.fsmonitor=false"])
            .args(arguments)
            .env("GIT_INDEX_FILE", into.join("index"))
            .output()
            .map_err(|error| failed(format!("git could not be run: {error}")))?;
        if output.status.success() {
            Ok(())
        } else {
            Err(failed(format!(
                "the tree of {tag} could not be exported: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            )))
        }
    };
    let reference = format!("refs/tags/{tag}");
    run(&[
        "read-tree".as_ref(),
        "--no-sparse-checkout".as_ref(),
        reference.as_ref(),
    ])?;
    run(&["checkout-index".as_ref(), "--all".as_ref(), &prefix])?;
    Ok(tree.join(within))
}
