//! Git worktrees: prunable worktree entries of a main repo and orphan worktree folders.
//! See https://git-scm.com/docs/git-worktree.

use crate::clean::{Candidate, Steps};
use crate::guard::GIT_TIMEOUT;
use crate::measure::run_until;
use crate::{Config, Rule, Tree, expand_home, scan};
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// The rule of a `prunable` entry of `git worktree list`, cleaned with `git worktree prune`.
pub const PRUNABLE_RULE: &str = "git-worktree-prunable";
/// The rule of a folder whose `.git` file points to a missing worktree entry. Report only.
pub const ORPHAN_RULE: &str = "git-worktree-orphan";

/// Folders where tools keep worktrees outside the projects, searched two levels deep.
const HINTS: [&str; 2] = ["~/.codex/worktrees", "~/conductor/workspaces"];

/// Files in the worktree entry that show an operation in progress.
const OPERATIONS: [&str; 5] = [
    "rebase-merge",
    "rebase-apply",
    "MERGE_HEAD",
    "CHERRY_PICK_HEAD",
    "BISECT_LOG",
];

/// The worktree candidates of `tree` and of the hint folders, without excluded paths.
/// Runs `git` once per main repo that has worktrees, and a few times per prunable entry, with
/// the program and the cancel flag of `steps`.
pub(crate) fn worktree_candidates(
    tree: &Tree,
    rules: &[Rule],
    config: &Config,
    steps: &Steps<'_>,
) -> Vec<Candidate> {
    let prunable = rules.iter().find(|r| r.id == PRUNABLE_RULE);
    let orphan = rules.iter().find(|r| r.id == ORPHAN_RULE);
    if prunable.is_none() && orphan.is_none() {
        return Vec::new();
    }

    // Main repos by (dev, ino): Git can write a path that differs from the scanned one.
    let mut mains: BTreeMap<(u64, u64), PathBuf> = BTreeMap::new();
    let mut add_main = |path: PathBuf| {
        if let Ok(m) = std::fs::symlink_metadata(&path) {
            mains.entry((m.dev(), m.ino())).or_insert(path);
        }
    };
    // The node of the worktree folder, when it is in the tree.
    let mut gitfiles: BTreeMap<PathBuf, Option<u32>> = HINTS
        .iter()
        .flat_map(|h| hinted_gitfiles(&expand_home(h)))
        .map(|p| (p, None))
        .collect();
    for (i, node) in tree.nodes.iter().enumerate() {
        if &*node.name != ".git" {
            continue;
        }
        let i = i as u32;
        if !node.is_dir {
            gitfiles.insert(tree.path(i), Some(node.parent));
        } else if tree.children(i).any(|c| {
            let child = &tree.nodes[c as usize];
            child.is_dir && &*child.name == "worktrees"
        }) {
            add_main(tree.path(i));
        }
    }

    let mut found = Vec::new();
    for (gitfile, node) in gitfiles {
        let Some(target) = worktree_target(&gitfile) else {
            continue;
        };
        if target.exists() {
            if let Some(main) = target.parent().and_then(Path::parent) {
                add_main(main.to_path_buf());
            }
            continue;
        }
        let (Some(rule), Some(folder)) = (orphan, gitfile.parent()) else {
            continue;
        };
        let size = match node {
            Some(n) => tree.nodes[n as usize].size,
            None => scan(folder).map_or(0, |t| t.nodes[0].size),
        };
        if let Some(mut c) = Candidate::new(folder.to_path_buf(), size, rule, Some(&gitfile)) {
            c.marker = Some(".git".into());
            c.node = node;
            found.push(c);
        }
    }
    if let Some(rule) = prunable {
        for admin in mains.values().flat_map(|m| prunable_entries(m, steps)) {
            let size = scan(&admin).map_or(0, |t| t.nodes[0].size);
            if let Some(mut c) = Candidate::new(admin, size, rule, None) {
                c.marker = Some("gitdir".into());
                found.push(c);
            }
        }
    }
    found.retain(|c| !config.is_excluded(&c.path));
    found
}

/// The `.git` files one and two levels below `hint`. Does not follow symlinks.
fn hinted_gitfiles(hint: &Path) -> Vec<PathBuf> {
    let subdirs = |dir: &Path| -> Vec<PathBuf> {
        std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .map(|e| e.path())
            .collect()
    };
    subdirs(hint)
        .into_iter()
        .flat_map(|d| {
            let mut dirs = subdirs(&d);
            dirs.push(d);
            dirs
        })
        .map(|d| d.join(".git"))
        .filter(|g| std::fs::symlink_metadata(g).is_ok_and(|m| m.is_file()))
        .collect()
}

/// The worktree entry that the `.git` file `gitfile` points to (`gitdir: <main>/worktrees/<id>`).
/// `None` for a submodule, a symlink, or an unreadable file.
fn worktree_target(gitfile: &Path) -> Option<PathBuf> {
    if !std::fs::symlink_metadata(gitfile).ok()?.is_file() {
        return None;
    }
    let text = std::fs::read_to_string(gitfile).ok()?;
    let target = text.lines().next()?.strip_prefix("gitdir:")?.trim();
    let target = gitfile.parent()?.join(target);
    (target.parent()?.file_name()? == "worktrees").then_some(target)
}

/// One record of `git worktree list --porcelain -z`.
#[derive(Debug, Default)]
struct Entry {
    path: PathBuf,
    head: Option<String>,
    locked: bool,
    prunable: bool,
}

fn parse_porcelain(out: &[u8]) -> Vec<Entry> {
    let mut entries = Vec::new();
    let mut entry = Entry::default();
    for field in out.split(|&b| b == 0) {
        let field = String::from_utf8_lossy(field);
        let (key, value) = field.split_once(' ').unwrap_or((&field, ""));
        match key {
            "" => {
                if !entry.path.as_os_str().is_empty() {
                    entries.push(std::mem::take(&mut entry));
                }
            }
            "worktree" => entry.path = PathBuf::from(value),
            "HEAD" => entry.head = Some(value.to_string()),
            "locked" => entry.locked = true,
            "prunable" => entry.prunable = true,
            _ => {}
        }
    }
    entries
}

/// The worktree entries of the main repo `git_dir` that `git worktree prune` removes and
/// that pass every safety check. An older Git without `prunable` in its output gives none.
fn prunable_entries(git_dir: &Path, steps: &Steps<'_>) -> Vec<PathBuf> {
    let Some(out) = git(
        steps,
        "--git-dir",
        git_dir,
        &["worktree", "list", "--porcelain", "-z"],
    ) else {
        return Vec::new();
    };
    parse_porcelain(&out)
        .into_iter()
        .filter(|e| e.prunable && !e.locked)
        .filter_map(|e| {
            let admin = entry_folder(git_dir, &e.path)?;
            (!blocked(git_dir, &admin, &e, steps)).then_some(admin)
        })
        .collect()
}

/// The folder `<git_dir>/worktrees/<id>` of the worktree at `path`.
fn entry_folder(git_dir: &Path, path: &Path) -> Option<PathBuf> {
    std::fs::read_dir(git_dir.join("worktrees"))
        .ok()?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .find(|admin| {
            std::fs::read_to_string(admin.join("gitdir"))
                .is_ok_and(|g| admin.join(g.trim()).parent() == Some(path))
        })
}

/// True when pruning the entry could lose work: a lock, an operation in progress, commits
/// that no remote has, or, when the folder still exists, changes, untracked files, or
/// submodule changes. A failed check counts as blocked.
fn blocked(git_dir: &Path, admin: &Path, entry: &Entry, steps: &Steps<'_>) -> bool {
    if admin.join("locked").exists() || OPERATIONS.iter().any(|f| admin.join(f).exists()) {
        return true;
    }
    let unpushed = entry.head.as_deref().and_then(|head| {
        git(
            steps,
            "--git-dir",
            git_dir,
            &["rev-list", "--count", head, "--not", "--remotes"],
        )
    });
    if unpushed.is_none_or(|n| n.trim_ascii() != b"0") {
        return true;
    }
    entry.path.exists()
        && git(
            steps,
            "-C",
            &entry.path,
            &[
                "status",
                "--porcelain=v1",
                "-z",
                "--untracked-files=normal",
                "--ignore-submodules=none",
            ],
        )
        .is_none_or(|status| !status.is_empty())
}

/// The output of `git <flag> <dir> <args>`, or `None` when git fails, runs past the time limit,
/// or the cancel flag of `steps` is set.
fn git(steps: &Steps<'_>, flag: &str, dir: &Path, args: &[&str]) -> Option<Vec<u8>> {
    let mut cmd = crate::git_command((steps.git)());
    cmd.arg(flag).arg(dir).args(args.iter().map(OsStr::new));
    run_until(cmd, GIT_TIMEOUT, steps.cancel)
        .ok()
        .map(String::into_bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clean::{clean, project_candidates, run_clean_cmd};
    use crate::measure::NEVER;
    use crate::{Method, rules::builtin_rules};
    use std::fs;
    use std::process::Command;
    use std::sync::atomic::{AtomicBool, Ordering};

    fn run(dir: &Path, args: &[&str]) {
        let status = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args(args)
            .output()
            .unwrap();
        assert!(status.status.success(), "git {args:?}: {status:?}");
    }

    #[test]
    fn worktree_prunable_locked_and_orphan() {
        let dir = std::env::temp_dir().join(format!("dclean-wt-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        run(&dir, &["init", "-q", "main"]);
        run(&dir, &["init", "-q", "--bare", "remote.git"]);
        let main = dir.join("main");
        run(&main, &["commit", "-q", "--allow-empty", "-m", "one"]);
        run(&main, &["remote", "add", "origin", "../remote.git"]);
        run(&main, &["push", "-q", "origin", "HEAD:main"]);
        for wt in ["gone", "locked", "orphan", "unpushed", "kept"] {
            run(
                &main,
                &["worktree", "add", "-q", "--detach", &format!("../{wt}")],
            );
        }
        run(&main, &["worktree", "lock", "../locked"]);
        run(
            &dir.join("unpushed"),
            &["commit", "-q", "--allow-empty", "-m", "two"],
        );
        for wt in ["gone", "locked", "unpushed"] {
            fs::remove_dir_all(dir.join(wt)).unwrap();
        }
        fs::remove_dir_all(main.join(".git/worktrees/orphan")).unwrap();

        let tree = scan(&dir).unwrap();
        let found = project_candidates(&tree, &builtin_rules(), &Config::default());
        let of = |rule: &str| -> Vec<&Candidate> {
            found.iter().filter(|c| c.rule_id == rule).collect()
        };

        // Only the entry of the removed folder without a lock and without unpushed commits.
        let prunable = of(PRUNABLE_RULE);
        assert_eq!(prunable.len(), 1, "{prunable:?}");
        assert!(prunable[0].path.ends_with(".git/worktrees/gone"));
        // The folder whose entry is gone is reported, and clean refuses it.
        let orphan = of(ORPHAN_RULE);
        assert_eq!(orphan.len(), 1, "{orphan:?}");
        assert!(orphan[0].path.ends_with("orphan"));
        assert!(clean(orphan[0], Method::Trash).is_err());
        assert!(dir.join("orphan").exists());

        let rules = builtin_rules();
        let rule = rules.iter().find(|r| r.id == PRUNABLE_RULE).unwrap();
        let out = run_clean_cmd(prunable[0], rule).unwrap();
        assert!(out.status.success(), "{out:?}");
        assert!(!main.join(".git/worktrees/gone").exists());
        assert!(main.join(".git/worktrees/locked").exists());
        assert!(main.join(".git/worktrees/kept").exists());
        fs::remove_dir_all(&dir).unwrap();
    }

    /// A repo with two prunable entries whose commits a remote has: `gone`, without its folder,
    /// and `bare`, whose folder lost its `.git` file. Returns the git dir of the main repo.
    fn prunable_repo(dir: &Path) -> PathBuf {
        let _ = fs::remove_dir_all(dir);
        fs::create_dir_all(dir).unwrap();
        run(dir, &["init", "-q", "main"]);
        run(dir, &["init", "-q", "--bare", "remote.git"]);
        let main = dir.join("main");
        run(&main, &["commit", "-q", "--allow-empty", "-m", "one"]);
        run(&main, &["remote", "add", "origin", "../remote.git"]);
        run(&main, &["push", "-q", "origin", "HEAD:main"]);
        for wt in ["gone", "bare"] {
            run(
                &main,
                &["worktree", "add", "-q", "--detach", &format!("../{wt}")],
            );
        }
        fs::remove_dir_all(dir.join("gone")).unwrap();
        fs::remove_file(dir.join("bare/.git")).unwrap();
        main.join(".git")
    }

    /// A `git` that runs `body` for the git subcommand `sub` and the real git for the others.
    fn fake_git(dir: &Path, sub: &str, body: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let script = dir.join(format!("git-{sub}"));
        fs::write(
            &script,
            format!("#!/bin/sh\ncase \"$*\" in *\" {sub} \"*) {body};; esac\nexec git \"$@\"\n"),
        )
        .unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        script
    }

    fn prunable_with(git_dir: &Path, git: &Path, cancel: &AtomicBool) -> Vec<PathBuf> {
        let make = || Command::new(git);
        let steps = Steps {
            cancel,
            git: &make,
            ..Steps::plain()
        };
        prunable_entries(git_dir, &steps)
    }

    fn temp(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("dclean-wt-{name}-{}", std::process::id()))
    }

    #[test]
    fn worktree_git_fails_rev_list_blocks_the_entry() {
        let dir = temp("a");
        let git_dir = prunable_repo(&dir);
        let real = prunable_with(&git_dir, Path::new("git"), &NEVER);
        let failed = prunable_with(&git_dir, &fake_git(&dir, "rev-list", "exit 1"), &NEVER);
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(real.len(), 1, "{real:?}");
        assert!(real[0].ends_with("worktrees/gone"));
        assert!(failed.is_empty(), "{failed:?}");
    }

    #[test]
    fn worktree_git_fails_status_blocks_the_entry() {
        let dir = temp("b");
        let git_dir = prunable_repo(&dir);
        let printed = prunable_with(&git_dir, &fake_git(&dir, "status", "exit 0"), &NEVER);
        let failed = prunable_with(&git_dir, &fake_git(&dir, "status", "exit 1"), &NEVER);
        fs::remove_dir_all(&dir).unwrap();

        // An empty status lets `bare` through, so only the failure blocks it.
        assert_eq!(printed.len(), 2, "{printed:?}");
        assert_eq!(failed.len(), 1, "{failed:?}");
        assert!(failed[0].ends_with("worktrees/gone"));
    }

    #[test]
    fn worktree_git_fails_past_the_cancel_blocks_the_entry() {
        let dir = temp("c");
        let git_dir = prunable_repo(&dir);
        let git = fake_git(&dir, "rev-list", "exec sleep 5");
        let cancel = AtomicBool::new(false);
        let begin = std::time::Instant::now();
        let found = std::thread::scope(|s| {
            s.spawn(|| {
                std::thread::sleep(std::time::Duration::from_millis(100));
                cancel.store(true, Ordering::Relaxed);
            });
            prunable_with(&git_dir, &git, &cancel)
        });
        let waited = begin.elapsed();
        fs::remove_dir_all(&dir).unwrap();

        assert!(found.is_empty(), "{found:?}");
        assert!(waited.as_secs() < 2, "git ran {waited:?}");
    }

    #[test]
    fn worktree_porcelain_parses_records() {
        let out = b"worktree /r\0HEAD abc\0branch refs/heads/main\0\0worktree /w\0HEAD def\0detached\0locked\0prunable gitdir file points to non-existent location\0\0";
        let entries = parse_porcelain(out);
        assert_eq!(entries.len(), 2);
        assert!(!entries[0].prunable && !entries[0].locked);
        assert!(entries[1].prunable && entries[1].locked);
        assert_eq!(entries[1].head.as_deref(), Some("def"));
    }
}
