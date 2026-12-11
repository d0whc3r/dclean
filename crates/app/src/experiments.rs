//! Stale experiments: the folders named `tries`, `experiments`, or `worktrees` in the scan tree
//! with no write for [`STALE_DAYS`]. They are a report only, never a candidate, because the
//! match is by name only.

use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::{SystemTime, UNIX_EPOCH};

use dclean_core::{Config, Steps, Tree, is_git_dir};

use crate::history::{Experiments, STALE_DAYS};
use crate::{App, StaleExperiment};

/// The names of the folders that agents and people use for scratch work.
const NAMES: [&str; 3] = ["tries", "experiments", "worktrees"];

/// The age check of a folder reads the cancel flag and reports progress after this many entries.
const CHECK_EVERY: usize = 4096;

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
/// stale folder hides the matches inside it. The pass stops at the cancel flag of `steps` and
/// reports its progress there.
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
        if node.is_dir && NAMES.contains(&&*node.name) && !is_git_dir(tree, node.parent) {
            let path = tree.path(idx);
            let skip = config.is_excluded(&path)
                || known
                    .iter()
                    .any(|w| w.starts_with(&path) || path.starts_with(w));
            if !skip && let Some(newest) = newest_write(tree, idx, cutoff, steps) {
                found.insert(path.display().to_string(), (node.size, newest));
                i += node.descendants as usize + 1;
                continue;
            }
        }
        i += 1;
    }
    found
}

/// The newest mtime of node `i` and its subtree, or `None` when it is at `cutoff` or newer. An
/// entry that is gone since the scan counts as no write. Any other error, a cancel, or no known
/// mtime gives `None`, so the folder is not reported as stale.
// ponytail: one lstat syscall for each entry of a matched folder, because the tree holds no
// mtime; keep a u32 mtime in the padding of `Node` (tree.rs) and drop this walk if it gets slow.
fn newest_write(tree: &Tree, i: u32, cutoff: u64, steps: &Steps<'_>) -> Option<u64> {
    let folder = tree.path(i);
    let last = i + tree.nodes[i as usize].descendants;
    let total = u64::from(last - i) + 1;
    let mut newest = 0;
    for (n, j) in (i..=last).enumerate() {
        if n > 0 && n % CHECK_EVERY == 0 {
            if steps.cancel.load(Ordering::Relaxed) {
                return None;
            }
            (steps.progress)(n as u64, total, &folder);
        }
        let path = tree.path(j);
        match std::fs::symlink_metadata(&path).and_then(|m| m.modified()) {
            Ok(t) => {
                let t = unix_secs(t);
                if t >= cutoff {
                    return None;
                }
                newest = newest.max(t);
            }
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => {
                eprintln!(
                    "dclean: {}: {e}; {} is not reported as a stale experiment",
                    path.display(),
                    folder.display()
                );
                return None;
            }
        }
    }
    (newest > 0).then_some(newest)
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

    #[cfg(unix)]
    #[test]
    fn stale_experiments_unreadable_entry_hides_the_folder_and_a_gone_entry_does_not() {
        use std::os::unix::fs::PermissionsExt;
        let dir = temp("unreadable");
        write(&dir.join("locked/experiments/sub/f"));
        write(&dir.join("gone/experiments/f"));
        write(&dir.join("gone/experiments/g"));
        age(&dir, 40);
        let tree = dclean_core::scan(&dir).unwrap();
        fs::remove_file(dir.join("gone/experiments/g")).unwrap();
        age(&dir.join("gone/experiments"), 40);
        let sub = dir.join("locked/experiments/sub");
        fs::set_permissions(&sub, fs::Permissions::from_mode(0o000)).unwrap();
        // A privileged user reads it anyway, so the error path cannot run.
        let privileged = fs::symlink_metadata(sub.join("f")).is_ok();
        let found =
            super::stale_experiments(&tree, &Config::default(), &[], now(), &Steps::plain());
        fs::set_permissions(&sub, fs::Permissions::from_mode(0o755)).unwrap();
        fs::remove_dir_all(&dir).unwrap();

        let gone = dir.join("gone/experiments").display().to_string();
        let locked = dir.join("locked/experiments").display().to_string();
        assert!(found.contains_key(&gone), "{found:?}");
        assert_eq!(found.contains_key(&locked), privileged, "{found:?}");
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
