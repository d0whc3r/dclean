//! The project group of each candidate: the Git repository and the checkout that hold it, read
//! from the Git metadata files once per checkout, else the folder of its marker, else its folder.
//! See https://git-scm.com/docs/gitrepository-layout and https://git-scm.com/docs/git-worktree.

use std::collections::HashMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{Candidate, Tree};

/// What decides the group of a candidate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum GroupSource {
    /// The common Git folder of the checkout that holds the candidate.
    Git,
    /// The folder of the marker that the rule matched, without a verified Git identity.
    Marker,
    /// The parent folder of the candidate: a global cache, or no marker and no Git identity.
    Folder,
}

/// The project of a candidate. Linked worktrees and the main checkout of one repository share
/// `key`; `checkout` tells them apart.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct ProjectGroup {
    /// The repository for `git`: the main checkout folder, or the Git folder of a bare
    /// repository or a submodule, after symlinks. Else the folder of `source`.
    pub key: PathBuf,
    /// The last part of `key`, without `.git`.
    pub name: String,
    pub source: GroupSource,
    /// The checkout folder (main or linked worktree) that holds the candidate; null without Git.
    pub checkout: Option<PathBuf>,
    /// Why there is no Git identity, when the Git metadata is missing, unreadable, or invalid.
    pub reason: Option<String>,
}

impl ProjectGroup {
    /// The group without Git: the folder of the marker for a project candidate, else the parent
    /// folder.
    pub fn fallback(candidate: &Candidate, reason: Option<String>) -> Self {
        let folder = candidate.path.parent().unwrap_or(&candidate.path);
        let source = if candidate.marker.is_some() {
            GroupSource::Marker
        } else {
            GroupSource::Folder
        };
        Self::new(folder.to_path_buf(), source, None, reason)
    }

    fn new(
        key: PathBuf,
        source: GroupSource,
        checkout: Option<PathBuf>,
        reason: Option<String>,
    ) -> Self {
        let name = key.file_name().map_or_else(
            || key.display().to_string(),
            |n| {
                let n = n.to_string_lossy();
                n.strip_suffix(".git")
                    .filter(|s| !s.is_empty())
                    .unwrap_or(&n)
                    .to_owned()
            },
        );
        Self {
            key,
            name,
            source,
            checkout,
            reason,
        }
    }
}

const NO_GIT: &str = "no Git metadata in the project or a folder above it";

/// Sets the group of each candidate of `found` from the checkouts of `tree`: a folder with a
/// `.git` entry. The nearest checkout that holds a candidate decides. A candidate without a node
/// in `tree` (a worktree entry) looks for `.git` in the folders above it, once per folder.
/// Returns the checkouts whose metadata it read, each once.
pub(crate) fn set_groups(tree: &Tree, found: &mut [Candidate]) -> usize {
    // The root has no parent node.
    let mut checkouts: Vec<u32> = (1..tree.nodes.len() as u32)
        .filter(|&i| tree.name(i) == ".git")
        .map(|i| tree.nodes[i as usize].parent)
        .collect();
    checkouts.sort_unstable();
    checkouts.dedup();
    let mut identities: HashMap<PathBuf, Result<PathBuf, String>> = HashMap::new();
    let mut above: HashMap<PathBuf, Option<PathBuf>> = HashMap::new();
    let root_dev = std::fs::symlink_metadata(&tree.root).map_or(0, |m| crate::fsmeta::dev(&m));
    let mut find_above = |dir: &Path| -> Option<PathBuf> {
        above
            .entry(dir.to_path_buf())
            .or_insert_with(|| find_up(dir, root_dev))
            .clone()
    };
    // The checkout above the scan root, for a scan inside a checkout.
    let root_checkout = tree.root.parent().and_then(&mut find_above);
    for c in found.iter_mut() {
        let checkout = match c.node.filter(|&n| (n as usize) < tree.nodes.len()) {
            Some(node) => {
                // The checkouts are sorted, so the nearest one that holds `node` is the last one
                // at or before it whose subtree reaches it.
                let before = checkouts.partition_point(|&k| k <= node);
                checkouts[..before]
                    .iter()
                    .rev()
                    .find(|&&k| node <= k + tree.nodes[k as usize].descendants)
                    .map(|&k| tree.path(k))
                    .or_else(|| root_checkout.clone())
            }
            None => c.path.parent().and_then(&mut find_above),
        };
        c.group = Some(match checkout {
            None => ProjectGroup::fallback(c, Some(NO_GIT.into())),
            Some(checkout) => match identities
                .entry(checkout.clone())
                .or_insert_with(|| git_identity(&checkout))
            {
                Ok(key) => ProjectGroup::new(key.clone(), GroupSource::Git, Some(checkout), None),
                Err(reason) => ProjectGroup::fallback(c, Some(reason.clone())),
            },
        });
    }
    identities.len()
}

/// The nearest folder from `dir` up that has a `.git` entry, on the device `dev`, as Git looks
/// for a repository without `GIT_DISCOVERY_ACROSS_FILESYSTEM`.
fn find_up(dir: &Path, dev: u64) -> Option<PathBuf> {
    dir.ancestors()
        .take_while(|d| std::fs::symlink_metadata(d).is_ok_and(|m| crate::fsmeta::dev(&m) == dev))
        .find(|d| std::fs::symlink_metadata(d.join(".git")).is_ok())
        .map(Path::to_path_buf)
}

/// The repository of the checkout `dir`: its common Git folder after symlinks, or the main
/// checkout folder when that folder is `<main>/.git`. Reads `.git`, then `commondir` when the
/// Git folder has one (a linked worktree, whose `gitdir` must point back to `dir`), and checks
/// `HEAD` and `objects`. Else why not.
fn git_identity(dir: &Path) -> Result<PathBuf, String> {
    let dotgit = dir.join(".git");
    let shown = |p: &Path, e: &dyn std::fmt::Display| format!("{}: {e}", p.display());
    let meta = std::fs::symlink_metadata(&dotgit).map_err(|e| shown(&dotgit, &e))?;
    let git_dir = if meta.is_dir() {
        dotgit
    } else if meta.is_file() {
        gitfile_target(&dotgit)?
    } else {
        return Err(shown(&dotgit, &"a symlink, not a Git folder or file"));
    };
    let common = match read_small(&git_dir.join("commondir")) {
        Ok(text) => {
            // A linked worktree: its Git folder must point back to this checkout.
            let back = git_dir.join("gitdir");
            let target = read_small(&back).map_err(|e| shown(&back, &e))?;
            let target = git_dir.join(target.trim());
            let ours = dir.join(".git");
            let same = matches!((dunce::canonicalize(&target), dunce::canonicalize(&ours)), (Ok(a), Ok(b)) if a == b);
            if !same {
                return Err(shown(
                    &back,
                    &format!("points to {}, not this checkout", target.display()),
                ));
            }
            git_dir.join(text.trim())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => git_dir.clone(),
        Err(e) => return Err(shown(&git_dir.join("commondir"), &e)),
    };
    if !git_dir.join("HEAD").is_file() {
        return Err(shown(&git_dir, &"no HEAD file, so not a Git folder"));
    }
    let common = dunce::canonicalize(&common).map_err(|e| shown(&common, &e))?;
    if !common.join("objects").is_dir() {
        return Err(shown(&common, &"no objects folder, so not a Git folder"));
    }
    Ok(match common.file_name() {
        Some(n) if n == OsStr::new(".git") => {
            common.parent().map_or(common.clone(), Path::to_path_buf)
        }
        _ => common,
    })
}

/// The Git folder that the `.git` file `gitfile` names (`gitdir: <path>`), relative to its folder.
pub(crate) fn gitfile_target(gitfile: &Path) -> Result<PathBuf, String> {
    let text = read_small(gitfile).map_err(|e| format!("{}: {e}", gitfile.display()))?;
    let target = text
        .lines()
        .next()
        .and_then(|l| l.strip_prefix("gitdir:"))
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .ok_or_else(|| format!("{}: no gitdir line", gitfile.display()))?;
    Ok(gitfile.parent().unwrap_or(gitfile).join(target))
}

/// The text of the small regular file `p`, at most 4 KiB, so a FIFO, a device, or a huge file
/// that a hostile repository names cannot block or fill the scan.
fn read_small(p: &Path) -> std::io::Result<String> {
    use std::io::Read;
    if !std::fs::metadata(p)?.is_file() {
        return Err(std::io::Error::other("not a regular file"));
    }
    let mut text = String::new();
    std::fs::File::open(p)?
        .take(4096)
        .read_to_string(&mut text)?;
    Ok(text)
}

#[cfg(test)]
mod tests;
