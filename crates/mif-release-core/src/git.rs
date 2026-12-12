//! The source's history, read through the `git` command.
//!
//! A release names the commit it was built from, and the previous release
//! can be rebuilt from the newest release tag. Nothing here writes to the
//! repository.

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
    // be that commit's: nothing changed and nothing untracked.
    let changed = git(root, &["status", "--porcelain", "--", "."])?;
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
    let seconds: i64 = git(root, &["log", "-1", "--format=%ct", "HEAD"])?
        .parse()
        .map_err(|error| failed(format!("the commit date is not a number: {error}")))?;
    Ok(SourceIdentity {
        commit,
        date: crate::text::utc_timestamp(seconds),
        repository: None,
    })
}

/// The release tags, each with its version, lowest first: the tags made of
/// `prefix` followed by a version.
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
            Some((tag.to_owned(), version))
        })
        .collect();
    found.sort_by(|a, b| a.1.cmp(&b.1));
    Ok(found)
}

/// Writes the tree of `tag` under `into` and returns the directory within it
/// that corresponds to `root`.
///
/// # Errors
///
/// Returns [`CoreError::Git`] if the tree cannot be exported, and
/// [`CoreError::Io`] if `into` cannot be written.
pub fn export(root: &Path, tag: &str, into: &Path) -> Result<PathBuf, CoreError> {
    let top = PathBuf::from(git(root, &["rev-parse", "--show-toplevel"])?);
    let within = git(root, &["rev-parse", "--show-prefix"])?;
    std::fs::create_dir_all(into).map_err(|error| CoreError::io(into, &error))?;
    let mut archive = Command::new("git")
        .arg("-C")
        .arg(&top)
        .args(["archive", "--format=tar", tag])
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|error| failed(format!("git archive could not be run: {error}")))?;
    let stream = archive
        .stdout
        .take()
        .ok_or_else(|| failed("git archive gave no output"))?;
    let unpacked = Command::new("tar")
        .arg("-x")
        .arg("-C")
        .arg(into)
        .stdin(stream)
        .status()
        .map_err(|error| failed(format!("tar could not be run: {error}")))?;
    let archived = archive
        .wait()
        .map_err(|error| failed(format!("git archive did not finish: {error}")))?;
    if !archived.success() || !unpacked.success() {
        return Err(failed(format!("the tree of {tag} could not be exported")));
    }
    Ok(into.join(within))
}
