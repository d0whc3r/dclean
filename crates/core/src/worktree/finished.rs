//! The linked worktrees that still exist, and whether their work is done: the state of each one
//! from local Git, the state of its GitHub pull request from `gh` on request, and the removal of
//! a finished one with `git worktree remove`.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::{Entry, GIT_TIMEOUT, NoStatus, entry_folder, git_run, operation_in_progress, status};
use super::{parse_porcelain, repos};
use crate::clean::Steps;
use crate::measure::{RunError, run_until};
use crate::{Config, Error, Tree};

/// The longest wait for one `gh` call.
const GH_TIMEOUT: Duration = Duration::from_secs(15);

/// The refs that can be the default branch, in this order, with their names for a person.
const DEFAULT_REFS: [(&str, &str); 3] = [
    ("refs/remotes/origin/HEAD", "origin/HEAD"),
    ("refs/heads/main", "main"),
    ("refs/heads/master", "master"),
];

/// Whether the work of a linked worktree is done. Only `integrated` and `pr_merged` can be
/// cleaned: the others keep work that is not in the default branch, or could not be checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum WorktreeState {
    /// The head is in the default branch, or its changes are, after a rebase or a squash merge.
    Integrated,
    /// The GitHub pull request of the branch is merged.
    PrMerged,
    /// The GitHub pull request of the branch is closed without a merge.
    PrClosed,
    /// The GitHub pull request of the branch is open.
    PrOpen,
    /// A remote has its commits, but the default branch does not. Check PRs reads its pull
    /// request.
    Pushed,
    /// It has commits that no remote has.
    NotPushed,
    /// It has changes, untracked files, or an operation in progress.
    Dirty,
    /// `git worktree lock` holds it.
    Locked,
    /// The repository config, or the config of a submodule, defines a filter driver, which
    /// `git status` would run, or a git-lfs extension, which git-lfs would run, so it is not
    /// checked.
    Blocked,
    /// A check failed, ran past its time limit, or was cancelled.
    Unknown,
}

impl WorktreeState {
    /// True for the states whose work is in the default branch.
    pub fn cleanable(self) -> bool {
        matches!(self, Self::Integrated | Self::PrMerged)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Integrated => "Integrated",
            Self::PrMerged => "PR merged",
            Self::PrClosed => "PR closed",
            Self::PrOpen => "PR open",
            Self::Pushed => "Pushed",
            Self::NotPushed => "Not pushed",
            Self::Dirty => "Dirty",
            Self::Locked => "Locked",
            Self::Blocked => "Blocked",
            Self::Unknown => "Unknown",
        }
    }
}

/// A linked worktree of a main repository, with its state and the evidence of the state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct Worktree {
    pub path: PathBuf,
    /// The branch checked out, without `refs/heads/`; null for a detached head.
    pub branch: Option<String>,
    /// The commit checked out.
    pub head: String,
    /// The main repository: its folder, or the folder of a bare repository.
    pub repo: PathBuf,
    /// The Git folder of the main repository, where `git worktree` runs.
    pub git_dir: PathBuf,
    /// Disk usage in bytes, each hard-linked file once.
    pub size: u64,
    pub state: WorktreeState,
    /// The name of `state` for a person, as [`WorktreeState::label`] gives it.
    pub label: String,
    /// True when `state` can be removed, as [`WorktreeState::cleanable`] gives it.
    pub cleanable: bool,
    /// Why it has this state, for a person.
    pub evidence: String,
    /// The folder at the check, so a removal never acts on a folder that replaced it.
    pub dev: u64,
    pub ino: u64,
}

impl Worktree {
    /// Sets the state and its evidence, and the label and `cleanable` of the state.
    pub fn set_state(&mut self, state: WorktreeState, evidence: String) {
        self.state = state;
        self.label = state.label().into();
        self.cleanable = state.cleanable();
        self.evidence = evidence;
    }
}

/// The linked worktrees of the main repositories of `tree` and of the folders `hints` (see
/// [`super::worktree_hints`]), without excluded paths, largest first. Each `git` call has the
/// time limit of the artifact guard and stops at the cancel flag of `steps`. A main repository
/// whose `git worktree list` fails has no row to carry the reason, so the reason goes to stderr.
pub fn find_worktrees(
    tree: &Tree,
    config: &Config,
    hints: &[PathBuf],
    steps: &Steps<'_>,
) -> Vec<Worktree> {
    let mut found = Vec::new();
    for git_dir in repos(tree, hints).mains.values() {
        if steps.cancelled() {
            break;
        }
        let entries = list(git_dir, steps).unwrap_or_else(|why| {
            eprintln!("dclean: {}: {why}", git_dir.display());
            Vec::new()
        });
        // The first record is the main worktree, or the bare repository.
        for entry in entries.into_iter().skip(1) {
            if entry.prunable || config.is_excluded(&entry.path) || steps.cancelled() {
                continue;
            }
            let Ok(meta) = std::fs::symlink_metadata(&entry.path) else {
                continue;
            };
            if !meta.is_dir() {
                continue;
            }
            let Ok((dev, ino)) = crate::fsmeta::identity(&entry.path, &meta) else {
                continue;
            };
            let (state, evidence) = local_state(git_dir, &entry, steps);
            // ponytail: the size of a worktree inside the scan is walked twice, once by the scan
            // and once here; reuse the size of its tree node if scans get slow.
            found.push(Worktree {
                size: (steps.measure)(&entry.path, steps.cancel).disk_bytes,
                repo: repo_folder(git_dir),
                git_dir: git_dir.clone(),
                branch: entry.branch,
                head: entry.head.unwrap_or_default(),
                state,
                label: state.label().into(),
                cleanable: state.cleanable(),
                evidence,
                dev,
                ino,
                path: entry.path,
            });
        }
    }
    found.sort_by_key(|w| std::cmp::Reverse(w.size));
    found
}

/// The records of `git worktree list` of the main repository `git_dir`; the error says why git
/// gave none.
fn list(git_dir: &Path, steps: &Steps<'_>) -> Result<Vec<Entry>, String> {
    git_run(
        steps,
        "--git-dir",
        git_dir,
        &["worktree", "list", "--porcelain", "-z"],
    )
    .map(|out| parse_porcelain(out.as_bytes()))
    .map_err(|e| why(&["worktree list"], e))
}

/// The folder of the main repository of `git_dir`: the parent of a `.git` folder, else the bare
/// repository itself.
fn repo_folder(git_dir: &Path) -> PathBuf {
    match git_dir.parent() {
        Some(parent) if git_dir.file_name() == Some(".git".as_ref()) => parent.to_path_buf(),
        _ => git_dir.to_path_buf(),
    }
}

/// The state of the worktree of `entry` from local Git, and its evidence. A check that fails,
/// runs past its time limit, or is cancelled gives `Unknown`, never a state that can be cleaned.
fn local_state(git_dir: &Path, entry: &Entry, steps: &Steps<'_>) -> (WorktreeState, String) {
    if entry.locked {
        return (WorktreeState::Locked, "git worktree lock holds it".into());
    }
    if let Some(op) = entry_folder(git_dir, &entry.path)
        .as_deref()
        .and_then(operation_in_progress)
    {
        return (
            WorktreeState::Dirty,
            format!("an operation is in progress ({op})"),
        );
    }
    checked_state(&entry.path, steps).unwrap_or_else(|why| (WorktreeState::Unknown, why))
}

/// The state of the clean or changed worktree at `path`; the error says which check could not run.
fn checked_state(path: &Path, steps: &Steps<'_>) -> Result<(WorktreeState, String), String> {
    let git = |args: &[&str]| git_run(steps, "-C", path, args).map_err(|e| why(&args[0..1], e));
    match status(steps, path) {
        Err(NoStatus::Blocked(reason)) => return Ok((WorktreeState::Blocked, reason)),
        Err(NoStatus::Failed(command, e)) => return Err(why(&[command], e)),
        Ok(changes) if !changes.is_empty() => {
            return Ok((
                WorktreeState::Dirty,
                "git status shows changes or untracked files".into(),
            ));
        }
        Ok(_) => {}
    }
    let (default, name) = default_branch(path, steps)?;
    let integrated = |evidence: String| Ok((WorktreeState::Integrated, evidence));
    if git(&["rev-list", "--count", &format!("{default}..HEAD")])?.trim() == "0" {
        return integrated(format!("HEAD is in {name}"));
    }
    if !git(&["cherry", &default, "HEAD"])?
        .lines()
        .any(|l| l.starts_with('+'))
    {
        return integrated(format!(
            "each commit of HEAD has the same change in {name} (rebase)"
        ));
    }
    // ponytail: a squash merge counts only when a commit of the default branch has the same files
    // as HEAD, so a squash of a branch that was behind it is not found; compare the merged tree
    // (`git merge-tree`) if that misses too many.
    let tree = git(&["rev-parse", "HEAD^{tree}"])?;
    let squash = git(&["log", "--format=%h %T", &format!("HEAD..{default}")])?
        .lines()
        .find_map(|l| {
            l.split_once(' ')
                .filter(|(_, t)| *t == tree.trim())
                .map(|(h, _)| h.to_string())
        });
    if let Some(commit) = squash {
        return integrated(format!(
            "commit {commit} of {name} has the same files as HEAD (squash merge)"
        ));
    }
    let unpushed = git(&["rev-list", "--count", "HEAD", "--not", "--remotes"])?;
    if unpushed.trim() != "0" {
        return Ok((
            WorktreeState::NotPushed,
            format!("commits that no remote has: {}", unpushed.trim()),
        ));
    }
    Ok((
        WorktreeState::Pushed,
        format!("a remote has its commits, but {name} does not"),
    ))
}

/// The commit of the first ref of [`DEFAULT_REFS`] that exists, and its name.
fn default_branch(path: &Path, steps: &Steps<'_>) -> Result<(String, &'static str), String> {
    for (reference, name) in DEFAULT_REFS {
        let commit = format!("{reference}^{{commit}}");
        match git_run(
            steps,
            "-C",
            path,
            &["rev-parse", "--verify", "--quiet", &commit],
        ) {
            Ok(oid) => return Ok((oid.trim().to_string(), name)),
            // rev-parse --verify fails for a ref that does not exist.
            Err(RunError::Failed) => {}
            Err(e) => return Err(why(&["rev-parse"], e)),
        }
    }
    Err("no default branch: origin/HEAD, main, and master are missing".into())
}

/// Why `git <command>` gave no output, for a person.
pub(super) fn why(command: &[&str], e: RunError) -> String {
    let command = command.join(" ");
    match e {
        RunError::Failed => format!("git {command} failed"),
        RunError::Timeout => format!("git {command} ran past {} s", GIT_TIMEOUT.as_secs()),
        RunError::Cancelled => format!("git {command} was cancelled"),
    }
}

/// The `gh` program: the first in a folder of PATH or in a usual install folder.
pub fn find_gh() -> Option<PathBuf> {
    let path = crate::shell::executable_path();
    crate::containers::find_cli("gh", path.as_deref(), &crate::expand_home("~"))
}

/// Reads the GitHub pull request of the branch of each `pushed` worktree with `gh pr list`, each
/// call with a time limit. The other worktrees keep their state. Without `gh`, without a login,
/// or when `gh` fails, a `pushed` worktree becomes `unknown` with the reason.
pub fn check_prs(worktrees: &mut [Worktree], gh: Option<&Path>, cancel: &AtomicBool) {
    let unknown = |w: &mut Worktree, why: String| w.set_state(WorktreeState::Unknown, why);
    let pushed = worktrees
        .iter_mut()
        .filter(|w| w.state == WorktreeState::Pushed);
    let login = match gh {
        None => Err("gh is not installed".to_string()),
        Some(gh) => run_gh(gh, &["auth", "token"], None, cancel)
            .map(drop)
            .map_err(|e| match e {
                RunError::Failed => "gh is not logged in: run gh auth login".to_string(),
                e => gh_why("auth token", e),
            }),
    };
    let (Some(gh), Ok(())) = (gh, login.as_ref()) else {
        let why = login.err().unwrap_or_default();
        pushed.for_each(|w| unknown(w, why.clone()));
        return;
    };
    for w in pushed {
        let Some(branch) = w.branch.clone() else {
            w.evidence.push_str("; a detached head has no pull request");
            continue;
        };
        let args = [
            "pr",
            "list",
            "--head",
            &branch,
            "--state",
            "all",
            "--json",
            "number,state,url,headRefOid",
            "--limit",
            "1",
        ];
        match run_gh(gh, &args, Some(&w.path), cancel) {
            Err(RunError::Failed) => unknown(
                w,
                "gh pr list failed: offline, or the remote is not on GitHub".into(),
            ),
            Err(e) => unknown(w, gh_why("pr list", e)),
            Ok(out) => match serde_json::from_str::<Vec<PullRequest>>(&out) {
                Err(e) => unknown(w, format!("gh pr list printed no pull request list: {e}")),
                Ok(prs) => match prs.into_iter().next() {
                    None => w.evidence = format!("{}; no pull request for {branch}", w.evidence),
                    Some(pr) => {
                        let (state, word) = match pr.state.as_str() {
                            "MERGED" => (WorktreeState::PrMerged, "merged"),
                            "CLOSED" => (WorktreeState::PrClosed, "closed"),
                            _ => (WorktreeState::PrOpen, "open"),
                        };
                        // The state of the pull request counts only for the commit it holds.
                        if pr.head_ref_oid == w.head {
                            let why = format!("pull request #{} is {word}: {}", pr.number, pr.url);
                            w.set_state(state, why);
                        } else {
                            w.evidence = format!(
                                "{}; pull request #{} was {word} at another commit: {}",
                                w.evidence, pr.number, pr.url
                            );
                        }
                    }
                },
            },
        }
    }
}

/// One row of `gh pr list --json number,state,url,headRefOid`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PullRequest {
    number: u64,
    state: String,
    url: String,
    head_ref_oid: String,
}

fn run_gh(
    gh: &Path,
    args: &[&str],
    dir: Option<&Path>,
    cancel: &AtomicBool,
) -> Result<String, RunError> {
    let mut cmd = Command::new(gh);
    cmd.args(args);
    if let Some(dir) = dir {
        cmd.current_dir(dir);
    }
    run_until(cmd, GH_TIMEOUT, cancel)
}

fn gh_why(command: &str, e: RunError) -> String {
    match e {
        RunError::Failed => format!("gh {command} failed"),
        RunError::Timeout => format!("gh {command} ran past {} s", GH_TIMEOUT.as_secs()),
        RunError::Cancelled => format!("gh {command} was cancelled"),
    }
}

/// Removes the worktree with `git worktree remove`, which refuses changes and untracked files,
/// and returns the command text. First it checks that the folder is the one of the check, and
/// reads the state again: it must still be `integrated`, or `pushed` at the same commit for a
/// worktree whose pull request was merged.
pub fn remove_worktree(wt: &Worktree, steps: &Steps<'_>) -> Result<String, Error> {
    let refuse = |why: String| Error::Other(format!("{}: {why}", wt.path.display()));
    if !wt.state.cleanable() {
        return Err(refuse(format!(
            "{}: only an integrated worktree or one with a merged pull request is removed",
            wt.state.label()
        )));
    }
    let meta = std::fs::symlink_metadata(&wt.path).map_err(|e| Error::io(&wt.path, e))?;
    let same = crate::fsmeta::identity(&wt.path, &meta).is_ok_and(|id| id == (wt.dev, wt.ino));
    if !meta.is_dir() || !same {
        return Err(Error::Changed(wt.path.clone()));
    }
    let entry = list(&wt.git_dir, steps)
        .map_err(&refuse)?
        .into_iter()
        .find(|e| e.path == wt.path)
        .ok_or_else(|| refuse("git worktree list no longer lists it".into()))?;
    let (state, evidence) = local_state(&wt.git_dir, &entry, steps);
    let same_head = entry.head.as_deref() == Some(wt.head.as_str());
    let still = match (wt.state, state) {
        (_, WorktreeState::Integrated) => true,
        (WorktreeState::PrMerged, WorktreeState::Pushed) => same_head,
        _ => false,
    };
    if !still {
        return Err(refuse(format!("{} now: {evidence}", state.label())));
    }
    let path = wt.path.to_string_lossy();
    run_git(&wt.git_dir, &["worktree", "remove", &path], steps)
}

/// Deletes the local branch of the worktree with `git branch -d`, which refuses a branch that is
/// not merged, and returns the command text. Refuses a default branch name.
pub fn delete_branch(wt: &Worktree, steps: &Steps<'_>) -> Result<String, Error> {
    let branch = wt
        .branch
        .as_deref()
        .filter(|b| !DEFAULT_REFS.iter().any(|(_, name)| name == b))
        .ok_or_else(|| {
            Error::Other(format!(
                "{}: no branch to delete, or it is the default branch",
                wt.path.display()
            ))
        })?;
    run_git(&wt.git_dir, &["branch", "-d", branch], steps)
}

/// Runs `git --git-dir <git_dir> <args>` until it ends, and returns its text; the error holds
/// what git printed.
fn run_git(git_dir: &Path, args: &[&str], steps: &Steps<'_>) -> Result<String, Error> {
    let text = format!("git {}", args.join(" "));
    let out = crate::git_command((steps.git)())
        .arg("--git-dir")
        .arg(git_dir)
        .args(args)
        .output()
        .map_err(|e| Error::io(git_dir, e))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(Error::Other(format!("{text} failed: {}", stderr.trim())));
    }
    Ok(text)
}

#[cfg(test)]
mod tests;
