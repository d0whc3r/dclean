use std::path::PathBuf;
use std::sync::Arc;

use dclean_core::{Config, WorktreeState};

use super::*;
use crate::HistoryFilter;

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

/// A main repo pushed to a remote, with the worktree `done` merged into `main` and pushed, and
/// the worktree `wip` with a commit that no remote has. Both have a Cargo `target` folder.
fn repo(name: &str) -> (PathBuf, App) {
    let dir = dunce::canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!("dclean-app-wt-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("config")).unwrap();
    git(&dir, &["init", "-q", "-b", "main", "main"]);
    git(&dir, &["init", "-q", "--bare", "remote.git"]);
    let main = dir.join("main");
    std::fs::write(main.join(".gitignore"), "target\n").unwrap();
    git(&main, &["add", ".gitignore"]);
    git(&main, &["commit", "-q", "-m", "one"]);
    git(&main, &["remote", "add", "origin", "../remote.git"]);
    for name in ["done", "wip"] {
        git(
            &main,
            &["worktree", "add", "-q", "-b", name, &format!("../{name}")],
        );
        let wt = dir.join(name);
        std::fs::write(wt.join("Cargo.toml"), name).unwrap();
        git(&wt, &["add", "Cargo.toml"]);
        git(&wt, &["commit", "-q", "-m", name]);
        std::fs::create_dir_all(wt.join("target")).unwrap();
        std::fs::write(wt.join("target/out"), vec![1u8; 8192]).unwrap();
    }
    git(&main, &["merge", "-q", "done"]);
    git(&main, &["push", "-q", "origin", "main"]);
    git(&main, &["remote", "set-head", "origin", "main"]);
    let app = crate::test_app(Config::default(), dir.join("config"), Arc::new(|_| {}));
    app.scan(Some(dir.display().to_string())).unwrap();
    (dir, app)
}

#[test]
fn worktree_clean_removes_only_a_finished_worktree_and_records_the_history() {
    let (dir, app) = repo("clean");
    // Only the rows of the temp folder: the hint folders of the real HOME can add others.
    let mine = |paths: Vec<PathBuf>| paths.into_iter().filter(|p| p.starts_with(&dir)).count();
    let listed = app.list_worktrees();
    let path = |name: &str| dir.join(name).display().to_string();
    let artifacts_before = app.list_candidates().unwrap();
    let results = app.clean_worktrees(&[path("done"), path("wip")], true);
    let history = app.history(&HistoryFilter::default()).unwrap();
    let worktrees_after = app.list_worktrees();
    let artifacts_after = app.list_candidates().unwrap();
    let done_gone = !dir.join("done").exists();
    let wip_kept = dir.join("wip/target/out").exists();
    std::fs::remove_dir_all(&dir).unwrap();

    let state = |name: &str| {
        listed
            .iter()
            .find(|w| w.path.ends_with(name))
            .unwrap()
            .state
    };
    assert_eq!(state("done"), WorktreeState::Integrated);
    assert_eq!(state("wip"), WorktreeState::NotPushed);
    assert!(results[0].ok && results[0].error.is_none(), "{results:?}");
    assert!(results[0].freed_bytes >= 8192);
    assert!(!results[1].ok);
    assert!(results[1].error.as_deref().unwrap().contains("Not pushed"));
    assert!(done_gone && wip_kept);
    assert_eq!(
        mine(worktrees_after.into_iter().map(|w| w.path).collect()),
        1
    );
    // The artifact of the removed worktree leaves the list; the one of `wip` stays cleanable.
    let paths = |found: &[crate::Candidate]| found.iter().map(|c| PathBuf::from(&c.path)).collect();
    assert_eq!(mine(paths(&artifacts_before)), 2, "{artifacts_before:?}");
    assert_eq!(mine(paths(&artifacts_after)), 1);
    assert!(
        artifacts_after
            .iter()
            .any(|c| c.path.ends_with("wip/target"))
    );
    let commands: Vec<&str> = history
        .iter()
        .filter_map(|h| h.command.as_deref())
        .collect();
    assert!(
        commands.contains(&format!("git worktree remove {}", path("done")).as_str()),
        "{history:?}"
    );
    assert!(commands.contains(&"git branch -d done"), "{history:?}");
    assert!(history.iter().all(|h| h.method == HistoryMethod::Command));
    assert_eq!(
        history.iter().filter(|h| !h.ok).count(),
        1,
        "the refused wip"
    );
}

#[test]
fn worktree_clean_keeps_the_branch_unless_asked_and_refuses_an_unknown_path() {
    let (dir, app) = repo("branch");
    let done = dir.join("done").display().to_string();
    let results = app.clean_worktrees(&[done, "/no/such/worktree".into()], false);
    let branch = Command::new("git")
        .arg("-C")
        .arg(dir.join("main"))
        .args(["rev-parse", "--verify", "--quiet", "refs/heads/done"])
        .status()
        .unwrap();
    std::fs::remove_dir_all(&dir).unwrap();

    assert!(results[0].ok, "{results:?}");
    assert!(branch.success(), "git branch -d runs only when asked");
    assert_eq!(
        results[1].error.as_deref(),
        Some("not a worktree of the last scan")
    );
}

#[test]
fn scan_cache_is_written_again_after_a_worktree_removal() {
    let (dir, app) = repo("cache");
    app.cache_scans_in(dir.join("cache"));
    let results = app.clean_worktrees(&[dir.join("done").display().to_string()], false);
    let cached = crate::scan_cache::load(&crate::scan_cache::file(&dir.join("cache"), &dir), &dir);
    std::fs::remove_dir_all(&dir).unwrap();

    assert!(results[0].ok, "{results:?}");
    let (tree, _) = cached.unwrap().expect("the removal writes the cache");
    let top: Vec<&str> = tree.children(0).map(|i| tree.name(i)).collect();
    assert!(!top.contains(&"done") && top.contains(&"wip"), "{top:?}");
}
