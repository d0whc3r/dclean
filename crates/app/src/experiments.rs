//! Stale experiments: the folders named `tries`, `experiments`, or `worktrees` in the scan tree
//! with no write for [`STALE_DAYS`]. They are a report only, never a candidate, because the
//! match is by name only.

use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::{SystemTime, UNIX_EPOCH};

use dclean_core::{Config, Steps, Tree, is_git_dir};

use crate::history::{Experiments, STALE_DAYS};
use crate::{App, StaleExperiment};

/// The names of the folders that agents and people use for scratch work.
const NAMES: [&str; 3] = ["tries", "experiments", "worktrees"];

impl App {
    /// The stale experiments of the last scan, largest first, with their age now.
    pub fn list_stale_experiments(&self) -> Vec<StaleExperiment> {
        let now = unix_secs(SystemTime::now());
        let mut out: Vec<StaleExperiment> = self
            .lock()
            .experiments
            .iter()
            .map(|(path, &(size, newest))| StaleExperiment {
                path: path.clone(),
                size,
                days_unwritten: days_since(newest, now),
            })
            .collect();
        out.sort_by_key(|e| std::cmp::Reverse(e.size));
        out
    }
}

/// Whole days from the Unix time `then` to `now`.
pub(crate) fn days_since(then: u64, now: u64) -> u32 {
    u32::try_from(now.saturating_sub(then) / 86_400).unwrap_or(u32::MAX)
}

fn unix_secs(t: SystemTime) -> u64 {
    t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The stale experiments of `tree` at the Unix time `now`: by path, the size and the newest
/// mtime (Unix seconds) of the folder and everything in it. A folder in a Git folder (as
/// `.git/worktrees`), an excluded folder, and a folder that holds or lies in a linked worktree
/// or orphan worktree folder of `known` are skipped, so their own rows report them once. A
/// stale folder hides the matches inside it. The pass reads only the tree, and it stops at the
/// cancel flag of `steps`.
pub(crate) fn stale_experiments(
    tree: &Tree,
    config: &Config,
    known: &[PathBuf],
    now: u64,
    steps: &Steps<'_>,
) -> Experiments {
    let cutoff = now.saturating_sub(STALE_DAYS * 86_400);
    let mut found = Experiments::new();
    let mut i = 1;
    while i < tree.nodes.len() && !steps.cancel.load(Ordering::Relaxed) {
        let node = &tree.nodes[i];
        let idx = u32::try_from(i).unwrap_or(u32::MAX);
        if node.is_dir && NAMES.contains(&tree.name(idx)) && !is_git_dir(tree, node.parent) {
            let path = tree.path(idx);
            let skip = config.is_excluded(&path)
                || known
                    .iter()
                    .any(|w| w.starts_with(&path) || path.starts_with(w));
            if !skip && let Some(newest) = newest_write(tree, idx, cutoff) {
                found.insert(path.display().to_string(), (node.size, newest));
                i += node.descendants as usize + 1;
                continue;
            }
        }
        i += 1;
    }
    found
}

/// The newest mtime of node `i` and its subtree, from the scan tree, or `None` when it is at
/// `cutoff` or newer, or unknown (see `known_mtime`). It stops at the first entry at `cutoff` or
/// newer.
fn newest_write(tree: &Tree, i: u32, cutoff: u64) -> Option<u64> {
    let last = i + tree.nodes[i as usize].descendants;
    let mut newest = None;
    for node in &tree.nodes[i as usize..=last as usize] {
        if u64::from(node.mtime) >= cutoff {
            return None;
        }
        newest = newest.max(known_mtime(node.mtime));
    }
    newest.map(u64::from)
}

/// The mtime of a node as a write: `None` for 0, which is unknown, or at or before 1970.
fn known_mtime(mtime: u32) -> Option<u32> {
    (mtime > 0).then_some(mtime)
}

/// The files in the subtree of node `i`, and its newest mtime, from the scan tree with no
/// syscall. A subtree whose entries all have an unknown mtime (see `known_mtime`) has none.
// ponytail: one pass over the subtree per call (about 5 ms warm, 30 ms cold for the root of 5M
// nodes, under the state lock); compute it only for the age or file-count mode if a profile shows
// it.
pub(crate) fn subtree_age(tree: &Tree, i: u32) -> (u32, Option<u32>) {
    let last = i + tree.nodes[i as usize].descendants;
    let mut files = 0;
    let mut newest = None;
    for node in &tree.nodes[i as usize..=last as usize] {
        files += u32::from(!node.is_dir);
        newest = newest.max(known_mtime(node.mtime));
    }
    (files, newest)
}

#[cfg(test)]
mod tests {
    use std::fs::{self, File};
    use std::path::Path;
    use std::sync::Arc;
    use std::time::Duration;

    use super::*;
    use crate::{AnalysisFilter, test_app};

    const DAY: u64 = 86_400;

    /// Sets the mtime of `path` and of everything in it to `days` ago.
    fn age(path: &Path, days: u64) {
        if path.is_dir() {
            for e in fs::read_dir(path).unwrap() {
                age(&e.unwrap().path(), days);
            }
        }
        let t = SystemTime::now() - Duration::from_secs(days * DAY);
        File::open(path).unwrap().set_modified(t).unwrap();
    }

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dclean-exp-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dunce::canonicalize(&dir).unwrap()
    }

    fn write(path: &Path) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, vec![1u8; 8192]).unwrap();
    }

    fn now() -> u64 {
        unix_secs(SystemTime::now())
    }

    /// The stale experiments of a scan of `dir`, as paths below `dir`.
    fn found_in(dir: &Path, config: &Config, known: &[PathBuf]) -> Experiments {
        let tree = dclean_core::scan(dir).unwrap();
        super::stale_experiments(&tree, config, known, now(), &Steps::plain())
    }

    /// Unwritten for 40 days: `old/experiments` (with `tries` inside), `old/.git/worktrees`,
    /// `bare/worktrees` of a bare repository, `ign/experiments` (ignored), `wt/worktrees/one` and
    /// `wt2/linked/experiments` (in linked worktrees). `new/tries` has a write now.
    fn fixture(dir: &Path) {
        write(&dir.join("old/experiments/a/f"));
        write(&dir.join("old/experiments/tries/g"));
        write(&dir.join("old/.git/worktrees/x/HEAD"));
        write(&dir.join("old/.git/HEAD"));
        write(&dir.join("bare/HEAD"));
        write(&dir.join("bare/objects/pack/p"));
        write(&dir.join("bare/worktrees/x/HEAD"));
        write(&dir.join("ign/experiments/f"));
        write(&dir.join("wt/worktrees/one/f"));
        write(&dir.join("wt2/linked/experiments/f"));
        for folder in ["old", "bare", "ign", "wt", "wt2"] {
            age(&dir.join(folder), 40);
        }
        write(&dir.join("new/tries/a/f"));
        age(&dir.join("new/tries"), 40);
        write(&dir.join("new/tries/a/fresh"));
    }

    #[test]
    fn stale_experiments_skip_git_ignored_and_worktree_folders_and_recent_writes() {
        let dir = temp("unit");
        fixture(&dir);
        let config = Config {
            ignored: vec![dir.join("ign/experiments").display().to_string()],
            ..Config::default()
        };
        let known = [dir.join("wt/worktrees/one"), dir.join("wt2/linked")];
        let found = found_in(&dir, &config, &known);
        fs::remove_dir_all(&dir).unwrap();

        let paths: Vec<&String> = found.keys().collect();
        assert_eq!(paths, [&dir.join("old/experiments").display().to_string()]);
        let (size, newest) = found.values().next().copied().unwrap();
        assert!(size >= 2 * 8192, "{size}");
        assert!(now() - newest >= 39 * DAY, "{newest}");
    }

    #[test]
    fn stale_experiments_skip_a_folder_with_an_orphan_worktree() {
        let dir = temp("orphan");
        let orphan = dir.join("root/scratch/worktrees/orph");
        fs::create_dir_all(&orphan).unwrap();
        let gone = dir.join("gone/.git/worktrees/orph");
        fs::write(orphan.join(".git"), format!("gitdir: {}\n", gone.display())).unwrap();
        write(&dir.join("root/scratch/worktrees/orph/f"));
        write(&dir.join("root/lab/worktrees/f"));
        age(&dir.join("root"), 45);
        let app = test_app(Config::default(), dir.join("config"), Arc::new(|_| {}));
        app.scan(Some(dir.join("root").display().to_string()))
            .unwrap();
        let orphans: Vec<String> = app
            .list_candidates()
            .unwrap()
            .into_iter()
            .filter(|c| c.rule_id == dclean_core::ORPHAN_RULE)
            .map(|c| c.path)
            .collect();
        let listed: Vec<String> = app
            .list_stale_experiments()
            .into_iter()
            .map(|e| e.path)
            .collect();
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(orphans, [orphan.display().to_string()]);
        assert_eq!(
            listed,
            [dir.join("root/lab/worktrees").display().to_string()]
        );
    }

    #[test]
    fn stale_experiments_read_the_tree_and_an_epoch_mtime_does_not_hide_the_folder() {
        let dir = temp("from-tree");
        write(&dir.join("gone/experiments/f"));
        write(&dir.join("epoch/experiments/sub/f"));
        write(&dir.join("zero/experiments/f"));
        age(&dir, 40);
        let mut tree = dclean_core::scan(&dir).unwrap();
        // The age comes from the scan, so a folder removed since then is still reported.
        fs::remove_dir_all(dir.join("gone")).unwrap();
        let sub = (0..tree.nodes.len())
            .find(|&i| tree.name(i as u32) == "sub")
            .unwrap();
        tree.nodes[sub].mtime = 0;
        let zero = tree.path(0).join("zero/experiments");
        let z = (0..tree.nodes.len())
            .find(|&j| tree.path(j as u32) == zero)
            .unwrap();
        let last = z + tree.nodes[z].descendants as usize;
        for node in &mut tree.nodes[z..=last] {
            node.mtime = 0;
        }
        let found =
            super::stale_experiments(&tree, &Config::default(), &[], now(), &Steps::plain());
        fs::remove_dir_all(&dir).unwrap();

        let paths: Vec<&String> = found.keys().collect();
        let expected = [
            dir.join("epoch/experiments").display().to_string(),
            dir.join("gone/experiments").display().to_string(),
        ];
        assert_eq!(paths, expected.iter().collect::<Vec<_>>());
    }

    #[test]
    fn stale_experiments() {
        let dir = temp("app");
        write(&dir.join("root/proj/experiments/run/out"));
        age(&dir.join("root/proj/experiments"), 45);
        let app = test_app(Config::default(), dir.join("config"), Arc::new(|_| {}));
        app.scan(Some(dir.join("root").display().to_string()))
            .unwrap();
        let listed = app.list_stale_experiments();
        let a = app.analysis(&AnalysisFilter::default()).unwrap();
        fs::remove_dir_all(&dir).unwrap();

        let [found] = listed.as_slice() else {
            panic!("{listed:?}")
        };
        assert_eq!(
            found.path,
            dir.join("root/proj/experiments").display().to_string()
        );
        assert!(found.size >= 8192, "{found:?}");
        assert!((44..=46).contains(&found.days_unwritten), "{found:?}");
        assert_eq!(a.stale_experiments, listed);
    }

    #[test]
    fn stale_experiments_have_no_clean_action() {
        let dir = temp("no-action");
        write(&dir.join("root/proj/tries/run/out"));
        age(&dir.join("root/proj/tries"), 45);
        let app = test_app(Config::default(), dir.join("config"), Arc::new(|_| {}));
        let state = app
            .scan(Some(dir.join("root").display().to_string()))
            .unwrap();
        let candidates = app.list_candidates().unwrap();
        let reported = app.list_stale_experiments().len();
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(reported, 1);
        assert!(candidates.is_empty(), "{candidates:?}");
        assert_eq!(state.summary.map(|s| s.candidates), Some(0));
    }
}
