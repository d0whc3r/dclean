//! The linked worktrees of the last scan: their list, the check of their GitHub pull requests,
//! and the removal of a finished one.

use std::path::Path;
use std::process::Command;
use std::sync::atomic::AtomicBool;

use dclean_core::{
    Safety, Steps, Worktree, check_prs, delete_branch, expand_home, find_gh, remove_worktree,
};

use crate::history::Cleanup;
use crate::{App, AppError, CleanResult, Event, HistoryMethod};

/// The rule and the ecosystem of a worktree removal in the history: no rule finds worktrees.
const HISTORY_RULE: &str = "git-worktree";
const HISTORY_ECOSYSTEM: &str = "git";

impl App {
    /// The linked worktrees of the last scan, largest first, with their states.
    pub fn list_worktrees(&self) -> Vec<Worktree> {
        self.lock().worktrees.clone()
    }

    /// Reads the GitHub pull request of each `pushed` worktree of the last scan with `gh`, keeps
    /// the new states, and returns the list. A scan never runs it.
    pub fn check_worktree_prs(&self) -> Result<Vec<Worktree>, AppError> {
        let (mut rows, generation) = {
            let st = self.lock();
            if st.scanning {
                return Err(AppError::new("a scan is running: wait for it to end"));
            }
            (st.worktrees.clone(), st.generation)
        };
        check_prs(&mut rows, find_gh().as_deref(), &AtomicBool::new(false));
        let mut st = self.lock();
        if st.generation == generation {
            st.worktrees.clone_from(&rows);
        }
        Ok(rows)
    }

    /// Removes each worktree of the last scan at `paths` with `git worktree remove`, after the
    /// checks of [`remove_worktree`], and, with `with_branch`, its local branch with
    /// `git branch -d`. Records each command in the history.
    pub fn clean_worktrees(&self, paths: &[String], with_branch: bool) -> Vec<CleanResult> {
        paths
            .iter()
            .map(|p| self.clean_worktree(p, with_branch))
            .collect()
    }

    fn clean_worktree(&self, path: &str, with_branch: bool) -> CleanResult {
        let failed = |error: String| CleanResult {
            path: path.into(),
            ok: false,
            freed_bytes: 0,
            error: Some(error),
        };
        let (wt, git) = {
            let st = self.lock();
            if st.scanning {
                return failed("a scan is running: wait for it to end".into());
            }
            let wanted = expand_home(path);
            let Some(wt) = st.worktrees.iter().find(|w| w.path == wanted).cloned() else {
                return failed("not a worktree of the last scan".into());
            };
            (wt, st.git.clone())
        };
        let make = || Command::new(&git);
        let steps = Steps {
            git: &make,
            ..Steps::plain()
        };
        let removed = remove_worktree(&wt, &steps);
        let freed_bytes = if removed.is_ok() { wt.size } else { 0 };
        self.record_worktree(&wt.path, &wt, freed_bytes, &removed);
        if let Err(e) = removed {
            return failed(e.to_string());
        }
        self.forget_worktree(&wt);
        let branch_error = (with_branch && wt.branch.is_some())
            .then(|| {
                let deleted = delete_branch(&wt, &steps);
                self.record_worktree(&wt.repo, &wt, 0, &deleted);
                deleted.err()
            })
            .flatten()
            .map(|e| format!("the worktree is removed, but the branch stays: {e}"));
        CleanResult {
            path: path.into(),
            ok: true,
            freed_bytes,
            error: branch_error,
        }
    }

    /// Drops a removed worktree, the candidates inside it, and its node, and sends the new state.
    fn forget_worktree(&self, wt: &Worktree) {
        let state = {
            let mut st = self.lock();
            st.worktrees.retain(|w| w.path != wt.path);
            st.found.retain(|c| !c.path.starts_with(&wt.path));
            let node = st.path_node(&wt.path);
            st.shrink_tree(node, wt.size);
            st.drop_node(node);
            st.update_summary();
            st.app_state()
        };
        (self.0.emit)(Event::StateUpdated(state));
        self.save_scan_cache();
    }

    /// Records one git command on the worktree `wt` in the history, by its `path`.
    fn record_worktree(
        &self,
        path: &Path,
        wt: &Worktree,
        freed_bytes: u64,
        result: &Result<String, dclean_core::Error>,
    ) {
        let error = result.as_ref().err().map(ToString::to_string);
        let project = wt.repo.display().to_string();
        self.history_store().record(&Cleanup {
            path,
            method: HistoryMethod::Command,
            freed_bytes,
            error: error.as_deref(),
            rule_id: HISTORY_RULE,
            ecosystem: HISTORY_ECOSYSTEM,
            project: Some(&project),
            safety: Safety::Caution,
            command: result.as_deref().ok(),
        });
    }
}

#[cfg(test)]
mod tests;
