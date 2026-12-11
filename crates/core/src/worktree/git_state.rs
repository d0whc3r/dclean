//! The Git state of a folder that is a checkout or inside one: the work that its move to the
//! Trash would lose. It uses the safe `git` of [`crate::git_command`] and refuses a repository
//! whose config defines a program that `git status` would run.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::finished::why;
use super::{NoStatus, STATUS, check_config, git_run};
use crate::clean::Steps;

/// The Git state of a folder in a checkout, from local Git only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum GitState {
    /// The work in the folder that its move to the Trash would lose. `changed` and `untracked`
    /// count the files of `git status` in the folder. `stashes` and `unpushed` count only when
    /// the folder is the checkout or its Git folder, because the history stays in the Git folder
    /// otherwise. In a main checkout, `unpushed` counts the commits of HEAD and of the branches
    /// that no remote has. In a linked worktree or a submodule, whose `.git` is a file, the
    /// stashes and the branches stay in the main repository, so `stashes` is 0 and `unpushed`
    /// counts the commits of HEAD that no branch and no remote has.
    Checked {
        root: PathBuf,
        changed: u32,
        untracked: u32,
        stashes: u32,
        unpushed: u32,
    },
    /// The state is unknown: the repository config defines a program that git would run, or a
    /// `git` call failed. `reason` says which, for a person.
    Unknown { root: PathBuf, reason: String },
}

/// The Git state of a folder, and the text that names its work, so that each view shows the same
/// text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct GitReport {
    pub state: GitState,
    /// The work that a move to the Trash would lose ("2 changed files, 1 stash"), or why the
    /// state is unknown; `None` when the folder holds no work.
    pub work: Option<String>,
}

impl GitReport {
    fn new(state: GitState) -> Self {
        let work = work(&state);
        Self { state, work }
    }
}

/// The text of [`GitReport::work`].
fn work(state: &GitState) -> Option<String> {
    let (changed, untracked, stashes, unpushed) = match state {
        GitState::Unknown { reason, .. } => {
            return Some(format!("the Git state is unknown: {reason}"));
        }
        GitState::Checked {
            changed,
            untracked,
            stashes,
            unpushed,
            ..
        } => (*changed, *untracked, *stashes, *unpushed),
    };
    let parts: Vec<String> = [
        (changed, "changed file", "changed files"),
        (untracked, "untracked file", "untracked files"),
        (stashes, "stash", "stashes"),
        (unpushed, "commit not pushed", "commits not pushed"),
    ]
    .into_iter()
    .filter(|(n, _, _)| *n > 0)
    .map(|(n, one, many)| format!("{n} {}", if n == 1 { one } else { many }))
    .collect();
    (!parts.is_empty()).then(|| parts.join(", "))
}

/// The checkout that holds `path`: the nearest folder, `path` included, with a `.git` folder or
/// file. It reads no file and runs no `git`.
fn checkout_root(path: &Path) -> Option<&Path> {
    path.ancestors()
        .find(|dir| std::fs::symlink_metadata(dir.join(".git")).is_ok())
}

/// The Git state of `path`, a folder or a file, when it is a checkout or inside one; `None`
/// otherwise. `path` must be absolute. A checkout whose root is the home folder `home`, such as
/// a `~/.git` of dotfiles, counts as no checkout: every cache in the home folder would be inside
/// it, and its untracked files are not the work of a project.
pub fn git_state(path: &Path, home: &Path, steps: &Steps<'_>) -> Option<GitReport> {
    let root = checkout_root(path)?;
    let canonical = |p: &Path| dunce::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    if root == home || canonical(root) == canonical(home) {
        return None;
    }
    let unknown = |reason: String| GitState::Unknown {
        root: root.to_path_buf(),
        reason,
    };
    Some(GitReport::new(
        checked(root, path, steps).unwrap_or_else(unknown),
    ))
}

/// The [`GitState::Checked`] of `path` in the checkout `root`; the error says why it is unknown.
fn checked(root: &Path, path: &Path, steps: &Steps<'_>) -> Result<GitState, String> {
    let rel = path.strip_prefix(root).unwrap_or(Path::new(""));
    let rel = rel
        .to_str()
        .ok_or_else(|| format!("the path {} is not UTF-8", path.display()))?;
    check_config(steps, root, root).map_err(|e| match e {
        NoStatus::Blocked(reason) => reason,
        NoStatus::Failed(command, e) => why(&[command], e),
    })?;
    // `--literal-pathspecs`: the path is a name, never a pattern. An empty path is the checkout.
    let mut args = vec!["--literal-pathspecs"];
    args.extend(STATUS);
    if !rel.is_empty() {
        args.extend(["--", rel]);
    }
    let status = git_run(steps, "-C", root, &args).map_err(|e| why(&["status"], e))?;
    let (changed, untracked) = count_status(&status);
    let holds_history = rel.is_empty() || Path::new(rel).starts_with(".git");
    let (stashes, unpushed) = if !holds_history {
        (0, 0)
    } else if root.join(".git").is_file() {
        (
            0,
            unpushed(steps, root, &["HEAD", "--not", "--branches", "--remotes"])?,
        )
    } else {
        let stashes = git_run(steps, "-C", root, &["stash", "list", "--format=%H"])
            .map_err(|e| why(&["stash"], e))?
            .lines()
            .count();
        let stashes = u32::try_from(stashes).unwrap_or(u32::MAX);
        (
            stashes,
            unpushed(steps, root, &["HEAD", "--branches", "--not", "--remotes"])?,
        )
    };
    Ok(GitState::Checked {
        root: root.to_path_buf(),
        changed,
        untracked,
        stashes,
        unpushed,
    })
}

/// The output of `git rev-list --count` for `revs` in the checkout `root`. `--ignore-missing`
/// skips HEAD of a repository with no commit, and `--` ends the revisions, so a file named HEAD
/// is never read as a path.
fn unpushed(steps: &Steps<'_>, root: &Path, revs: &[&str]) -> Result<u32, String> {
    let mut args = vec!["rev-list", "--count", "--ignore-missing"];
    args.extend(revs);
    args.push("--");
    let out = git_run(steps, "-C", root, &args).map_err(|e| why(&["rev-list"], e))?;
    out.trim()
        .parse()
        .map_err(|_| format!("git rev-list gave no count: {}", out.trim()))
}

/// The changed files and the untracked files of the output of `git status --porcelain=v1 -z`.
/// Each record is "XY path"; a rename or a copy (`R` or `C` in X) adds the old path as the next
/// record.
fn count_status(out: &str) -> (u32, u32) {
    let (mut changed, mut untracked) = (0, 0);
    let mut records = out.split('\0').filter(|r| !r.is_empty());
    while let Some(record) = records.next() {
        if record.starts_with("??") {
            untracked += 1;
        } else {
            changed += 1;
            if record.starts_with(['R', 'C']) {
                records.next();
            }
        }
    }
    (changed, untracked)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn git_state_home_checkout() {
        let dir = std::env::temp_dir().join(format!("dclean-git-home-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let home = dir.join("home");
        let cache = home.join(".cache/tool");
        let project = home.join("code/app");
        std::fs::create_dir_all(&cache).unwrap();
        std::fs::create_dir_all(&project).unwrap();
        for repo in [&home, &project] {
            super::super::tests::run(repo, &["init", "-q"]);
        }
        let steps = Steps::plain();
        let home_state = git_state(&home, &home, &steps);
        let cache_state = git_state(&cache, &home, &steps);
        // A checkout below the home folder still counts.
        let project_state = git_state(&project, &home, &steps).map(|r| r.state);
        // Without the home rule, the cache is in the dotfiles checkout.
        let other_home = git_state(&cache, &dir, &steps).map(|r| r.state);
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!(home_state, None);
        assert_eq!(cache_state, None);
        assert!(
            matches!(&project_state, Some(GitState::Checked { root, .. }) if *root == project),
            "{project_state:?}"
        );
        assert!(
            matches!(&other_home, Some(GitState::Checked { root, .. }) if *root == home),
            "{other_home:?}"
        );
    }
}
