use super::*;
use crate::clean::project_candidates;
use crate::measure::NEVER;
use crate::rules::builtin_rules;
use crate::scan;
use crate::worktree::tests::{add_filter, fake_git, run};
use std::fs;
use std::sync::atomic::Ordering;

/// A fresh folder for one test, with its real path: Git records real paths.
fn temp(name: &str) -> PathBuf {
    let dir = dunce::canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!("dclean-fin-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn commit(dir: &Path, file: &str) {
    fs::write(dir.join(file), file).unwrap();
    run(dir, &["add", file]);
    run(dir, &["commit", "-q", "-m", file]);
}

/// `dir/main` on `main` with one commit, pushed to `dir/remote.git`, with `origin/HEAD`.
fn main_repo(dir: &Path) -> PathBuf {
    run(dir, &["init", "-q", "-b", "main", "main"]);
    run(dir, &["init", "-q", "--bare", "remote.git"]);
    let main = dir.join("main");
    commit(&main, "one");
    run(&main, &["remote", "add", "origin", "../remote.git"]);
    run(&main, &["push", "-q", "origin", "main"]);
    run(&main, &["remote", "set-head", "origin", "main"]);
    main
}

/// Adds the worktree `../<name>` on a new branch `<name>` of `main`.
fn add(main: &Path, name: &str) -> PathBuf {
    run(
        main,
        &["worktree", "add", "-q", "-b", name, &format!("../{name}")],
    );
    main.parent().unwrap().join(name)
}

/// A main repo with a worktree for each state of local Git.
fn states_repo(dir: &Path) -> PathBuf {
    let main = main_repo(dir);
    let squash = add(&main, "squash");
    commit(&squash, "s1");
    commit(&squash, "s2");
    run(&main, &["merge", "-q", "--squash", "squash"]);
    run(&main, &["commit", "-q", "-m", "squash"]);
    let merged = add(&main, "merged");
    commit(&merged, "m");
    run(&main, &["merge", "-q", "--no-ff", "-m", "merge", "merged"]);
    let rebased = add(&main, "rebased");
    commit(&rebased, "r");
    commit(&main, "other");
    run(&main, &["cherry-pick", "rebased"]);
    let unpushed = add(&main, "unpushed");
    commit(&unpushed, "u");
    let pushed = add(&main, "pushed");
    commit(&pushed, "p");
    run(&pushed, &["push", "-q", "origin", "pushed"]);
    let dirty = add(&main, "dirty");
    fs::write(dirty.join("notes.txt"), "work").unwrap();
    add(&main, "locked");
    run(&main, &["worktree", "lock", "../locked"]);
    run(&main, &["push", "-q", "origin", "main"]);
    main
}

fn find(dir: &Path, steps: &Steps<'_>) -> Vec<Worktree> {
    find_worktrees(&scan(dir).unwrap(), &Config::default(), &[], steps)
}

fn named<'a>(found: &'a [Worktree], name: &str) -> &'a Worktree {
    found
        .iter()
        .find(|w| w.path.file_name() == Some(name.as_ref()))
        .unwrap_or_else(|| panic!("no worktree {name}: {found:?}"))
}

#[test]
fn worktree_finished_lists_each_linked_worktree_with_path_branch_size_and_repo() {
    let dir = temp("list");
    let main = main_repo(&dir);
    let wt = add(&main, "feature");
    fs::write(wt.join("big"), vec![1u8; 64 * 1024]).unwrap();
    let found = find(&dir, &Steps::plain());
    fs::remove_dir_all(&dir).unwrap();

    assert_eq!(found.len(), 1, "{found:?}");
    let w = &found[0];
    assert_eq!(w.path, wt);
    assert_eq!(w.branch.as_deref(), Some("feature"));
    assert_eq!(w.repo, main);
    assert_eq!(w.git_dir, main.join(".git"));
    assert!(w.size >= 64 * 1024, "{w:?}");
    assert_eq!(w.head.len(), 40);
}

#[test]
fn worktree_finished_finds_a_bare_repository_and_a_worktree_outside_the_scan() {
    let dir = temp("bare");
    main_repo(&dir);
    fs::create_dir_all(dir.join("repos")).unwrap();
    run(
        &dir,
        &["clone", "-q", "--bare", "main", "repos/project.git"],
    );
    let bare = dir.join("repos/project.git");
    run(
        &bare,
        &["worktree", "add", "-q", "-b", "topic", "../../outside"],
    );
    let found = find(&dir.join("repos"), &Steps::plain());
    fs::remove_dir_all(&dir).unwrap();

    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].path, dir.join("outside"));
    assert_eq!(found[0].repo, bare);
    assert_eq!(found[0].branch.as_deref(), Some("topic"));
}

#[test]
fn worktree_state_from_local_git_with_its_evidence() {
    let dir = temp("states");
    states_repo(&dir);
    let found = find(&dir, &Steps::plain());
    fs::remove_dir_all(&dir).unwrap();

    let state = |name| {
        let w = named(&found, name);
        (w.state, w.evidence.clone())
    };
    let (merged, why) = state("merged");
    assert_eq!(merged, WorktreeState::Integrated, "{why}");
    assert_eq!(why, "HEAD is in origin/HEAD");
    let (squash, why) = state("squash");
    assert_eq!(squash, WorktreeState::Integrated, "{why}");
    assert!(why.contains("squash merge"), "{why}");
    let (rebased, why) = state("rebased");
    assert_eq!(rebased, WorktreeState::Integrated, "{why}");
    assert!(why.contains("rebase"), "{why}");
    let (unpushed, why) = state("unpushed");
    assert_eq!(unpushed, WorktreeState::NotPushed, "{why}");
    assert_eq!(why, "commits that no remote has: 1");
    assert_eq!(state("pushed").0, WorktreeState::Pushed);
    assert_eq!(state("dirty").0, WorktreeState::Dirty);
    assert_eq!(state("locked").0, WorktreeState::Locked);
    assert!(found.iter().filter(|w| w.state.cleanable()).count() == 3);
}

#[test]
fn worktree_state_is_dirty_during_an_operation() {
    let dir = temp("op");
    let main = main_repo(&dir);
    add(&main, "op");
    fs::write(main.join(".git/worktrees/op/MERGE_HEAD"), "x").unwrap();
    let found = find(&dir, &Steps::plain());
    fs::remove_dir_all(&dir).unwrap();

    assert_eq!(found[0].state, WorktreeState::Dirty);
    assert!(found[0].evidence.contains("MERGE_HEAD"), "{found:?}");
}

#[test]
fn worktree_filter_driver_blocks_the_worktree_and_does_not_run() {
    let dir = temp("filter");
    let main = main_repo(&dir);
    let wt = add(&main, "evil");
    let marker = dir.join("marker");
    add_filter(&wt, &marker);
    let found = find(&dir, &Steps::plain());
    let ran = marker.exists();
    fs::remove_dir_all(&dir).unwrap();

    assert!(!ran, "the filter ran");
    assert_eq!(found[0].state, WorktreeState::Blocked, "{found:?}");
    assert!(!found[0].cleanable);
    assert_eq!(
        found[0].evidence,
        "the repository config defines the filter driver filter.evil.clean"
    );
}

#[test]
fn worktree_included_filter_blocks_the_worktree() {
    let dir = temp("include");
    let main = main_repo(&dir);
    add(&main, "inc");
    fs::write(
        dir.join("evil.cfg"),
        "[filter \"evil\"]\n\tsmudge = touch x\n",
    )
    .unwrap();
    let include = dir.join("evil.cfg");
    run(
        &main,
        &["config", "include.path", &include.to_string_lossy()],
    );
    let found = find(&dir, &Steps::plain());
    fs::remove_dir_all(&dir).unwrap();

    assert_eq!(found[0].state, WorktreeState::Blocked, "{found:?}");
    assert!(
        found[0].evidence.ends_with("filter.evil.smudge"),
        "{found:?}"
    );
}

#[test]
fn worktree_global_filter_does_not_block_the_worktree() {
    let dir = temp("global");
    let main = main_repo(&dir);
    add(&main, "lfs");
    let global = dir.join("global.cfg");
    fs::write(&global, "[filter \"lfs\"]\n\tclean = git-lfs clean -- %f\n").unwrap();
    let make = || {
        let mut git = Command::new("git");
        git.env("GIT_CONFIG_GLOBAL", &global);
        git
    };
    let steps = Steps {
        git: &make,
        ..Steps::plain()
    };
    let found = find(&dir, &steps);
    fs::remove_dir_all(&dir).unwrap();

    assert_eq!(found[0].state, WorktreeState::Integrated, "{found:?}");
}

fn with_git(git: &Path, cancel: &AtomicBool, dir: &Path) -> Vec<Worktree> {
    let make = || Command::new(git);
    let steps = Steps {
        cancel,
        git: &make,
        ..Steps::plain()
    };
    find(dir, &steps)
}

#[test]
fn worktree_state_is_unknown_when_a_git_check_fails() {
    let dir = temp("fail");
    let main = main_repo(&dir);
    add(&main, "done");
    let real = with_git(Path::new("git"), &NEVER, &dir);
    let failed = with_git(&fake_git(&dir, "rev-list", "exit 1"), &NEVER, &dir);
    let status = with_git(&fake_git(&dir, "status", "exit 1"), &NEVER, &dir);
    fs::remove_dir_all(&dir).unwrap();

    assert_eq!(real[0].state, WorktreeState::Integrated, "{real:?}");
    assert_eq!(failed[0].state, WorktreeState::Unknown);
    assert_eq!(failed[0].evidence, "git rev-list failed");
    assert_eq!(status[0].state, WorktreeState::Unknown);
    assert_eq!(status[0].evidence, "git status failed");
}

#[test]
fn worktree_state_is_unknown_when_the_cancel_stops_git() {
    let dir = temp("cancel");
    let main = main_repo(&dir);
    add(&main, "slow");
    let git = fake_git(&dir, "status", "exec sleep 5");
    let cancel = AtomicBool::new(false);
    let begin = std::time::Instant::now();
    let found = std::thread::scope(|s| {
        s.spawn(|| {
            std::thread::sleep(Duration::from_millis(200));
            cancel.store(true, Ordering::Relaxed);
        });
        let make = || Command::new(&git);
        let steps = Steps {
            cancel: &cancel,
            git: &make,
            ..Steps::plain()
        };
        // The tree is read before the cancel, so only git sees it.
        find_worktrees(&scan(&dir).unwrap(), &Config::default(), &[], &steps)
    });
    let waited = begin.elapsed();
    fs::remove_dir_all(&dir).unwrap();

    assert!(waited.as_secs() < 3, "git ran {waited:?}");
    assert!(
        found.iter().all(|w| !w.state.cleanable()),
        "a cancelled check is never cleanable: {found:?}"
    );
}

/// A `gh` that exits `auth` for `gh auth token` and runs `pr` for `gh pr list`.
fn fake_gh(dir: &Path, auth: &str, pr: &str) -> PathBuf {
    let script = dir.join("gh");
    crate::write_script(
        &script,
        &format!(
            "#!/bin/sh\ncase \"$1 $2\" in\n\"auth token\") exit {auth};;\n\"pr list\") {pr};;\nesac\n"
        ),
    );
    script
}

fn pushed(dir: &Path) -> Worktree {
    Worktree {
        path: dir.to_path_buf(),
        branch: Some("topic".into()),
        head: "abc".into(),
        repo: dir.to_path_buf(),
        git_dir: dir.join(".git"),
        size: 0,
        state: WorktreeState::Pushed,
        label: "Pushed".into(),
        cleanable: false,
        evidence: "a remote has its commits, but origin/HEAD does not".into(),
        dev: 0,
        ino: 0,
    }
}

fn check(gh: Option<&Path>, mut rows: Vec<Worktree>) -> Vec<Worktree> {
    check_prs(&mut rows, gh, &NEVER);
    rows
}

#[test]
fn worktree_pr_states_come_from_gh() {
    let dir = temp("gh");
    let json = |state: &str| {
        format!(
            "echo '[{{\"number\":7,\"state\":\"{state}\",\"url\":\"https://github.com/o/r/pull/7\",\"headRefOid\":\"abc\"}}]'"
        )
    };
    let mut dirty = pushed(&dir);
    dirty.state = WorktreeState::Dirty;
    let merged = check(
        Some(&fake_gh(&dir, "0", &json("MERGED"))),
        vec![pushed(&dir), dirty],
    );
    let closed = check(
        Some(&fake_gh(&dir, "0", &json("CLOSED"))),
        vec![pushed(&dir)],
    );
    let open = check(Some(&fake_gh(&dir, "0", &json("OPEN"))), vec![pushed(&dir)]);
    let none = check(Some(&fake_gh(&dir, "0", "echo '[]'")), vec![pushed(&dir)]);
    fs::remove_dir_all(&dir).unwrap();

    assert_eq!(merged[0].state, WorktreeState::PrMerged);
    assert_eq!(
        merged[0].evidence,
        "pull request #7 is merged: https://github.com/o/r/pull/7"
    );
    assert_eq!(
        merged[1].state,
        WorktreeState::Dirty,
        "only a pushed one is read"
    );
    assert_eq!(closed[0].state, WorktreeState::PrClosed);
    assert_eq!(open[0].state, WorktreeState::PrOpen);
    assert_eq!(none[0].state, WorktreeState::Pushed);
    assert!(none[0].evidence.ends_with("no pull request for topic"));
}

#[test]
fn worktree_pr_is_unknown_with_the_reason_when_gh_cannot_answer() {
    let dir = temp("gh-fail");
    let missing = check(None, vec![pushed(&dir)]);
    let logged_out = check(Some(&fake_gh(&dir, "1", "exit 0")), vec![pushed(&dir)]);
    let offline = check(Some(&fake_gh(&dir, "0", "exit 1")), vec![pushed(&dir)]);
    let not_json = check(Some(&fake_gh(&dir, "0", "echo oops")), vec![pushed(&dir)]);
    fs::remove_dir_all(&dir).unwrap();

    for (rows, why) in [
        (&missing, "gh is not installed"),
        (&logged_out, "gh is not logged in: run gh auth login"),
        (
            &offline,
            "gh pr list failed: offline, or the remote is not on GitHub",
        ),
    ] {
        assert_eq!(rows[0].state, WorktreeState::Unknown, "{why}");
        assert_eq!(rows[0].evidence, why);
    }
    assert_eq!(not_json[0].state, WorktreeState::Unknown);
}

#[test]
fn worktree_pr_check_stops_at_the_cancel() {
    let dir = temp("gh-slow");
    let gh = fake_gh(&dir, "0", "exec sleep 5");
    let cancel = AtomicBool::new(false);
    let mut rows = vec![pushed(&dir)];
    std::thread::scope(|s| {
        s.spawn(|| {
            std::thread::sleep(Duration::from_millis(200));
            cancel.store(true, Ordering::Relaxed);
        });
        check_prs(&mut rows, Some(&gh), &cancel);
    });
    fs::remove_dir_all(&dir).unwrap();

    assert_eq!(rows[0].state, WorktreeState::Unknown);
    assert!(rows[0].evidence.ends_with("was cancelled"), "{rows:?}");
}

fn listed(main: &Path) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(main)
        .args(["worktree", "list"])
        .output()
        .unwrap();
    String::from_utf8(out.stdout).unwrap()
}

fn has_branch(main: &Path, branch: &str) -> bool {
    Command::new("git")
        .arg("-C")
        .arg(main)
        .args([
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("refs/heads/{branch}"),
        ])
        .status()
        .unwrap()
        .success()
}

#[test]
fn worktree_clean_removes_an_integrated_worktree_and_its_branch() {
    let dir = temp("clean");
    let main = main_repo(&dir);
    let wt = add(&main, "done");
    commit(&wt, "d");
    fs::create_dir_all(wt.join("target")).unwrap();
    fs::write(wt.join(".gitignore"), "target\n").unwrap();
    run(&wt, &["add", ".gitignore"]);
    run(&wt, &["commit", "-q", "-m", "ignore"]);
    fs::write(wt.join("target/out"), "build").unwrap();
    run(&main, &["merge", "-q", "done"]);
    run(&main, &["push", "-q", "origin", "main"]);
    let found = find(&dir, &Steps::plain());
    let removed = remove_worktree(&found[0], &Steps::plain());
    let branch = delete_branch(&found[0], &Steps::plain());
    let gone = !wt.exists();
    let list = listed(&main);
    let kept_branch = has_branch(&main, "done");
    fs::remove_dir_all(&dir).unwrap();

    assert_eq!(found[0].state, WorktreeState::Integrated);
    assert_eq!(
        removed.unwrap(),
        format!("git worktree remove {}", wt.display())
    );
    assert!(gone, "the ignored build output goes with it");
    assert!(!list.contains("done"), "{list}");
    assert_eq!(branch.unwrap(), "git branch -d done");
    assert!(!kept_branch);
}

#[test]
fn worktree_clean_checks_the_state_again_and_refuses_a_change() {
    let dir = temp("recheck");
    let main = main_repo(&dir);
    let wt = add(&main, "done");
    let found = find(&dir, &Steps::plain());
    fs::write(wt.join("new.txt"), "work since the scan").unwrap();
    let dirty = remove_worktree(&found[0], &Steps::plain());
    let kept = wt.join("new.txt").exists();
    fs::remove_dir_all(&dir).unwrap();

    assert_eq!(found[0].state, WorktreeState::Integrated);
    let error = dirty.unwrap_err().to_string();
    assert!(error.contains("Dirty now"), "{error}");
    assert!(kept);
}

#[test]
fn worktree_clean_refuses_a_worktree_that_is_not_done_and_keeps_its_artifacts_cleanable() {
    let dir = temp("notdone");
    let main = main_repo(&dir);
    let wt = add(&main, "wip");
    fs::write(wt.join(".gitignore"), "target\n").unwrap();
    run(&wt, &["add", ".gitignore"]);
    commit(&wt, "Cargo.toml");
    fs::create_dir_all(wt.join("target/debug")).unwrap();
    fs::write(wt.join("target/debug/bin"), vec![1u8; 8192]).unwrap();
    let tree = scan(&dir).unwrap();
    let found = find_worktrees(&tree, &Config::default(), &[], &Steps::plain());
    let mut merged = found[0].clone();
    merged.set_state(WorktreeState::PrMerged, "pull request #1 is merged".into());
    let refused = remove_worktree(&found[0], &Steps::plain());
    let moved = remove_worktree(&merged, &Steps::plain());
    let artifacts = project_candidates(&tree, &builtin_rules(), &Config::default());
    let kept = wt.exists();
    fs::remove_dir_all(&dir).unwrap();

    assert_eq!(found[0].state, WorktreeState::NotPushed);
    assert!(refused.unwrap_err().to_string().contains("Not pushed"));
    // A merged pull request does not cover commits that no remote has.
    assert!(moved.unwrap_err().to_string().contains("Not pushed now"));
    assert!(kept);
    assert!(
        artifacts
            .iter()
            .any(|c| c.rule_id == "cargo" && c.path == wt.join("target")),
        "{artifacts:?}"
    );
}

#[test]
fn worktree_clean_refuses_a_replaced_folder_and_a_default_branch() {
    let dir = temp("replaced");
    let main = main_repo(&dir);
    add(&main, "done");
    let mut found = find(&dir, &Steps::plain());
    found[0].ino += 1;
    let replaced = remove_worktree(&found[0], &Steps::plain());
    found[0].branch = Some("main".into());
    let default = delete_branch(&found[0], &Steps::plain());
    fs::remove_dir_all(&dir).unwrap();

    assert!(matches!(replaced, Err(Error::Changed(_))));
    assert!(default.unwrap_err().to_string().contains("default branch"));
}

/// A `gh` whose `pr list` prints one pull request with the state `state` at the commit `head`.
fn gh_at(dir: &Path, state: &str, head: &str) -> PathBuf {
    let row = format!(
        "echo '[{{\"number\":9,\"state\":\"{state}\",\"url\":\"https://github.com/o/r/pull/9\",\"headRefOid\":\"{head}\"}}]'"
    );
    fake_gh(dir, "0", &row)
}

#[test]
fn worktree_pr_at_another_commit_keeps_the_pushed_state() {
    let dir = temp("gh-other");
    let rows = check(Some(&gh_at(&dir, "MERGED", "def")), vec![pushed(&dir)]);
    fs::remove_dir_all(&dir).unwrap();

    assert_eq!(rows[0].state, WorktreeState::Pushed);
    assert!(!rows[0].cleanable);
    assert!(
        rows[0].evidence.ends_with(
            "pull request #9 was merged at another commit: https://github.com/o/r/pull/9"
        ),
        "{rows:?}"
    );
}

/// A main repo with the worktree `topic`, whose commit a remote has and `main` does not, and
/// its row after Check PRs with a merged pull request at its head.
fn merged_pr(dir: &Path) -> (PathBuf, Worktree) {
    let main = main_repo(dir);
    let wt = add(&main, "topic");
    commit(&wt, "t");
    run(&wt, &["push", "-q", "origin", "topic"]);
    let found = find(dir, &Steps::plain());
    let mut rows = found.clone();
    check_prs(
        &mut rows,
        Some(&gh_at(dir, "MERGED", &found[0].head)),
        &NEVER,
    );
    (wt, rows.remove(0))
}

#[test]
fn worktree_clean_removes_a_merged_pr_at_the_same_head() {
    let dir = temp("pr-same");
    let (wt, row) = merged_pr(&dir);
    let removed = remove_worktree(&row, &Steps::plain());
    let gone = !wt.exists();
    fs::remove_dir_all(&dir).unwrap();

    assert_eq!(row.state, WorktreeState::PrMerged, "{row:?}");
    assert!(row.cleanable);
    assert_eq!(row.label, "PR merged");
    assert!(removed.is_ok(), "{removed:?}");
    assert!(gone);
}

#[test]
fn worktree_clean_refuses_a_merged_pr_after_a_new_push() {
    let dir = temp("pr-new");
    let (wt, row) = merged_pr(&dir);
    commit(&wt, "later");
    run(&wt, &["push", "-q", "origin", "topic"]);
    let refused = remove_worktree(&row, &Steps::plain());
    let kept = wt.exists();
    fs::remove_dir_all(&dir).unwrap();

    assert_eq!(row.state, WorktreeState::PrMerged);
    let error = refused.unwrap_err().to_string();
    assert!(error.contains("Pushed now"), "{error}");
    assert!(kept);
}

#[test]
fn worktree_clean_gives_the_reason_when_git_worktree_list_fails() {
    let dir = temp("list-fail");
    let main = main_repo(&dir);
    add(&main, "done");
    let found = find(&dir, &Steps::plain());
    let git = fake_git(&dir, "worktree", "exit 1");
    let make = || Command::new(&git);
    let steps = Steps {
        git: &make,
        ..Steps::plain()
    };
    let refused = remove_worktree(&found[0], &steps);
    let none = find(&dir, &steps);
    fs::remove_dir_all(&dir).unwrap();

    let error = refused.unwrap_err().to_string();
    assert!(error.contains("git worktree list failed"), "{error}");
    assert!(none.is_empty());
}

/// Writes the hook `name` of the main repository `main`, which writes `marker`.
fn hook(main: &Path, name: &str, marker: &Path) {
    let hooks = main.join(".git/hooks");
    fs::create_dir_all(&hooks).unwrap();
    crate::write_script(
        &hooks.join(name),
        &format!("#!/bin/sh\ntouch '{}'\n", marker.display()),
    );
}

#[test]
fn worktree_repository_hook_does_not_run() {
    let dir = temp("hook");
    let main = main_repo(&dir);
    let wt = add(&main, "done");
    commit(&wt, "d");
    run(&main, &["merge", "-q", "done"]);
    run(&main, &["push", "-q", "origin", "main"]);
    let marker = dir.join("marker");
    hook(&main, "post-index-change", &marker);
    hook(&main, "reference-transaction", &marker);
    // The same text with a new mtime, so `git status` refreshes the index.
    std::thread::sleep(std::time::Duration::from_millis(20));
    fs::write(wt.join("d"), "d").unwrap();
    let found = find(&dir, &Steps::plain());
    let removed = remove_worktree(&found[0], &Steps::plain());
    let branch = delete_branch(&found[0], &Steps::plain());
    let ran = marker.exists();
    fs::remove_dir_all(&dir).unwrap();

    assert!(!ran, "a hook ran");
    assert_eq!(found[0].state, WorktreeState::Integrated, "{found:?}");
    assert!(removed.is_ok(), "{removed:?}");
    assert!(branch.is_ok(), "{branch:?}");
}

#[test]
fn worktree_show_signature_does_not_run_gpg() {
    let dir = temp("sig");
    let main = main_repo(&dir);
    let wt = add(&main, "topic");
    commit(&wt, "t");
    let marker = dir.join("marker");
    let gpg = dir.join("gpg");
    crate::write_script(
        &gpg,
        &format!("#!/bin/sh\ntouch '{}'\nexit 1\n", marker.display()),
    );
    // A commit on origin/main with a gpgsig header, so `git log HEAD..origin/main` reads it.
    let out = Command::new("git")
        .arg("-C")
        .arg(&main)
        .args(["cat-file", "commit", "HEAD"])
        .output()
        .unwrap();
    let head = String::from_utf8(out.stdout).unwrap();
    let parent = String::from_utf8(
        Command::new("git")
            .arg("-C")
            .arg(&main)
            .args(["rev-parse", "HEAD"])
            .output()
            .unwrap()
            .stdout,
    )
    .unwrap();
    let (headers, _) = head.split_once("\n\n").unwrap();
    let tree = headers.lines().next().unwrap();
    let people: Vec<&str> = headers
        .lines()
        .filter(|l| l.starts_with("author ") || l.starts_with("committer "))
        .collect();
    let signed = format!(
        "{tree}\nparent {}\n{}\ngpgsig -----BEGIN PGP SIGNATURE-----\n \n x\n -----END PGP SIGNATURE-----\n\nsigned\n",
        parent.trim(),
        people.join("\n")
    );
    let object = dir.join("object");
    fs::write(&object, signed).unwrap();
    let oid = Command::new("git")
        .arg("-C")
        .arg(&main)
        .args(["hash-object", "-t", "commit", "-w"])
        .arg(&object)
        .output()
        .unwrap();
    let oid = String::from_utf8(oid.stdout).unwrap();
    run(
        &main,
        &["update-ref", "refs/remotes/origin/main", oid.trim()],
    );
    run(&main, &["config", "log.showSignature", "true"]);
    run(&main, &["config", "gpg.program", &gpg.to_string_lossy()]);
    let found = find(&dir, &Steps::plain());
    let ran = marker.exists();
    fs::remove_dir_all(&dir).unwrap();

    assert!(!ran, "gpg ran");
    assert_eq!(found[0].state, WorktreeState::NotPushed, "{found:?}");
}

#[test]
fn worktree_lfs_extension_blocks_the_worktree_and_does_not_run() {
    if !Command::new("git")
        .args(["lfs", "version"])
        .output()
        .is_ok_and(|o| o.status.success())
    {
        println!("skipped: git lfs version fails");
        return;
    }
    let dir = temp("lfs");
    let main = main_repo(&dir);
    let wt = add(&main, "big");
    commit(&wt, "f");
    fs::write(wt.join(".gitattributes"), "f filter=lfs\n").unwrap();
    run(&wt, &["add", ".gitattributes"]);
    run(&wt, &["commit", "-q", "-m", "lfs"]);
    let marker = dir.join("marker");
    let ext = dir.join("ext");
    crate::write_script(
        &ext,
        &format!("#!/bin/sh\ntouch '{}'\ncat\n", marker.display()),
    );
    let ext = format!("{} %f", ext.display());
    run(&main, &["config", "lfs.extension.evil.clean", &ext]);
    run(&main, &["config", "lfs.extension.evil.smudge", "cat"]);
    run(&main, &["config", "lfs.extension.evil.priority", "0"]);
    std::thread::sleep(std::time::Duration::from_millis(20));
    fs::write(wt.join("f"), "g").unwrap();
    let global = dir.join("global.cfg");
    fs::write(
        &global,
        "[filter \"lfs\"]\n\tclean = git-lfs clean -- %f\n\tsmudge = git-lfs smudge -- %f\n\tprocess = git-lfs filter-process\n\trequired = true\n",
    )
    .unwrap();
    let make = || {
        let mut git = Command::new("git");
        git.env("GIT_CONFIG_GLOBAL", &global);
        git
    };
    let steps = Steps {
        git: &make,
        ..Steps::plain()
    };
    let found = find(&dir, &steps);
    let ran = marker.exists();
    fs::remove_dir_all(&dir).unwrap();

    assert!(!ran, "the lfs extension ran");
    assert_eq!(found[0].state, WorktreeState::Blocked, "{found:?}");
    assert_eq!(
        found[0].evidence,
        "the repository config defines the git-lfs extension lfs.extension.evil.clean"
    );
}

#[test]
fn worktree_submodule_filter_blocks_the_worktree_and_does_not_run() {
    let dir = temp("sub");
    let main = main_repo(&dir);
    run(&dir, &["init", "-q", "lib"]);
    commit(&dir.join("lib"), "l");
    let wt = add(&main, "outer");
    let lib = dir.join("lib");
    run(
        &wt,
        &[
            "-c",
            "protocol.file.allow=always",
            "submodule",
            "add",
            "-q",
            &lib.to_string_lossy(),
            "lib",
        ],
    );
    run(&wt, &["commit", "-q", "-m", "sub"]);
    let marker = dir.join("marker");
    add_filter(&wt.join("lib"), &marker);
    let found = find(&dir, &Steps::plain());
    let ran = marker.exists();
    fs::remove_dir_all(&dir).unwrap();

    assert!(!ran, "the filter ran");
    let outer = named(&found, "outer");
    assert_eq!(outer.state, WorktreeState::Blocked, "{found:?}");
    assert_eq!(
        outer.evidence,
        "the config of the submodule lib defines the filter driver filter.evil.clean"
    );
}

#[test]
fn worktree_worktree_scope_filter_blocks_the_worktree() {
    let dir = temp("wtcfg");
    let main = main_repo(&dir);
    let wt = add(&main, "own");
    run(&main, &["config", "extensions.worktreeConfig", "true"]);
    run(&wt, &["config", "--worktree", "filter.x.clean", "touch x"]);
    let found = find(&dir, &Steps::plain());
    fs::remove_dir_all(&dir).unwrap();

    assert_eq!(found[0].state, WorktreeState::Blocked, "{found:?}");
    assert_eq!(
        found[0].evidence,
        "the repository config defines the filter driver filter.x.clean"
    );
}
