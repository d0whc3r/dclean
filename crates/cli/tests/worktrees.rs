//! `dclean worktrees` on a repository in a temporary HOME: the state of each worktree, and the
//! removal of an integrated one and the refusal of one that is not pushed.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn dclean(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_dclean"))
        .env("HOME", dir.join("home"))
        .env("XDG_CONFIG_HOME", common::no_engines(dir.join("config")))
        .env_remove("CODEX_HOME")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(args)
        .env("HOME", dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// `home/work/main` pushed to `home/work/remote.git`, with the worktree `done` merged into `main`
/// and the worktree `wip` with a commit that no remote has.
fn setup(name: &str) -> (PathBuf, PathBuf) {
    let dir = std::env::temp_dir()
        .canonicalize()
        .unwrap()
        .join(format!("dclean-cli-wt-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let work = dir.join("home/work");
    fs::create_dir_all(&work).unwrap();
    git(&work, &["init", "-q", "-b", "main", "main"]);
    git(&work, &["init", "-q", "--bare", "remote.git"]);
    let main = work.join("main");
    fs::write(main.join("README"), "one").unwrap();
    git(&main, &["add", "README"]);
    git(&main, &["commit", "-q", "-m", "one"]);
    git(&main, &["remote", "add", "origin", "../remote.git"]);
    for wt in ["done", "wip"] {
        git(
            &main,
            &["worktree", "add", "-q", "-b", wt, &format!("../{wt}")],
        );
        let path = work.join(wt);
        fs::write(path.join(wt), wt).unwrap();
        git(&path, &["add", wt]);
        git(&path, &["commit", "-q", "-m", wt]);
    }
    git(&main, &["merge", "-q", "done"]);
    git(&main, &["push", "-q", "origin", "main"]);
    git(&main, &["remote", "set-head", "origin", "main"]);
    (dir, work)
}

#[test]
fn worktree_cli_lists_each_state_with_its_evidence() {
    let (dir, work) = setup("list");
    let out = dclean(&dir, &["worktrees", work.to_str().unwrap()]);
    fs::remove_dir_all(&dir).unwrap();

    let stdout = text(&out.stdout);
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert!(stdout.contains("Integrated"), "{stdout}");
    assert!(stdout.contains("HEAD is in origin/HEAD"), "{stdout}");
    assert!(stdout.contains("Not pushed"), "{stdout}");
    assert!(stdout.contains("commits that no remote has: 1"), "{stdout}");
}

#[test]
fn worktree_cli_removes_an_integrated_worktree_and_refuses_one_not_pushed() {
    let (dir, work) = setup("remove");
    let scan = work.to_str().unwrap();
    let done = work.join("done");
    let wip = work.join("wip");
    let removed = dclean(
        &dir,
        &[
            "worktrees",
            scan,
            "--remove",
            done.to_str().unwrap(),
            "--yes",
        ],
    );
    let refused = dclean(
        &dir,
        &[
            "worktrees",
            scan,
            "--remove",
            wip.to_str().unwrap(),
            "--yes",
        ],
    );
    let done_gone = !done.exists();
    let wip_kept = wip.exists();
    fs::remove_dir_all(&dir).unwrap();

    assert!(removed.status.success(), "{}", text(&removed.stderr));
    assert!(text(&removed.stdout).contains("removed"));
    assert!(done_gone);
    assert!(!refused.status.success());
    assert!(
        text(&refused.stderr).contains("Not pushed"),
        "{}",
        text(&refused.stderr)
    );
    assert!(wip_kept);
}

#[test]
fn worktree_cli_json_failure_prints_one_document_and_exits_non_zero() {
    let (dir, work) = setup("json-fail");
    let wip = work.join("wip");
    let out = dclean(
        &dir,
        &[
            "worktrees",
            work.to_str().unwrap(),
            "--remove",
            wip.to_str().unwrap(),
            "--yes",
            "--json",
        ],
    );
    fs::remove_dir_all(&dir).unwrap();

    assert!(!out.status.success());
    let document: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "stdout is not one JSON document: {e}\n{}",
            text(&out.stdout)
        )
    });
    assert!(document["schema_version"].is_number());
    assert_eq!(document["results"][0]["ok"], false);
}
