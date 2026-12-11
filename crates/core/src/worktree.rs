//! Git worktrees: prunable worktree entries of a main repo, orphan worktree folders, and the
//! linked worktrees whose work is done ([`finished`]).
//! See https://git-scm.com/docs/git-worktree.

pub(crate) mod finished;
pub(crate) mod git_state;

use crate::clean::{Candidate, Steps};
use crate::guard::GIT_TIMEOUT;
use crate::measure::{RunError, run_until};
use crate::{Config, Error, Rule, Tree, expand_home};
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The rule of a `prunable` entry of `git worktree list`. A cleanup runs `git worktree remove`,
/// which removes only that entry.
pub const PRUNABLE_RULE: &str = "git-worktree-prunable";
/// The rule of a folder whose `.git` file points to a missing worktree entry. Report only.
pub const ORPHAN_RULE: &str = "git-worktree-orphan";

/// The folders where tools keep worktrees outside the projects, searched two levels deep. A
/// worktree in another folder is found when the scan holds its main repository, for example
/// Claude Code's `.claude/worktrees/<name>` at the repository root
/// (https://code.claude.com/docs/en/worktrees: "By default, the worktree is created under
/// `.claude/worktrees/<name>/` at your repository root").
pub fn worktree_hints() -> Vec<PathBuf> {
    // https://developers.openai.com/codex/app/worktrees: "Codex creates worktrees in
    // `$CODEX_HOME/worktrees`."
    let codex = std::env::var_os("CODEX_HOME")
        .filter(|v| !v.is_empty())
        .map_or_else(|| expand_home("~/.codex"), PathBuf::from);
    vec![
        codex.join("worktrees"),
        // https://conductor.build/docs/concepts/git-worktrees: "Conductor workspaces are usually
        // created under `~/conductor/workspaces/<repo name>/<workspace name>`".
        expand_home("~/conductor/workspaces"),
    ]
}

/// The arguments of `git status` that show changes, untracked files, and submodule changes.
const STATUS: [&str; 5] = [
    "status",
    "--porcelain=v1",
    "-z",
    "--untracked-files=normal",
    "--ignore-submodules=none",
];

/// Files in the worktree entry that show an operation in progress.
const OPERATIONS: [&str; 5] = [
    "rebase-merge",
    "rebase-apply",
    "MERGE_HEAD",
    "CHERRY_PICK_HEAD",
    "BISECT_LOG",
];

/// The main repositories of `tree` and of the hint folders, and the `.git` files of worktree
/// folders whose entry is gone.
struct Repos {
    /// The Git folder of each main repository with worktrees, by `(dev, ino)`: Git can write a
    /// path that differs from the scanned one.
    mains: BTreeMap<(u64, u64), PathBuf>,
    /// The `.git` file of each orphan worktree folder, with the node of the folder when it is in
    /// the tree.
    orphans: Vec<(PathBuf, Option<u32>)>,
}

/// True when node `i` of `tree` is a Git folder: a `.git` folder, or a folder with a `HEAD` file
/// and an `objects` folder, such as a bare repository.
pub fn is_git_dir(tree: &Tree, i: u32) -> bool {
    let child = |name: &str, is_dir: bool| {
        tree.children(i).any(|c| {
            let node = &tree.nodes[c as usize];
            node.is_dir == is_dir && &*node.name == name
        })
    };
    &*tree.nodes[i as usize].name == ".git" || child("HEAD", false) && child("objects", true)
}

/// Finds the main repositories: a Git folder in the tree with a `worktrees` folder, also a bare
/// repository, and the target of each `.git` file of a worktree in the tree or in the folders
/// `hints` (see [`worktree_hints`]).
fn repos(tree: &Tree, hints: &[PathBuf]) -> Repos {
    let mut mains: BTreeMap<(u64, u64), PathBuf> = BTreeMap::new();
    let mut add_main = |path: PathBuf| {
        let id = std::fs::symlink_metadata(&path).and_then(|m| crate::fsmeta::identity(&path, &m));
        if let Ok(id) = id {
            mains.entry(id).or_insert(path);
        }
    };
    // The node of the worktree folder, when it is in the tree.
    let mut gitfiles: BTreeMap<PathBuf, Option<u32>> = hints
        .iter()
        .flat_map(|h| hinted_gitfiles(h))
        .map(|p| (p, None))
        .collect();
    for (i, node) in tree.nodes.iter().enumerate() {
        let i = i as u32;
        if &*node.name == ".git" && !node.is_dir {
            gitfiles.insert(tree.path(i), Some(node.parent));
        } else if &*node.name == "worktrees"
            && node.is_dir
            && i != 0
            && is_git_dir(tree, node.parent)
        {
            add_main(tree.path(node.parent));
        }
    }
    let mut orphans = Vec::new();
    for (gitfile, node) in gitfiles {
        let Some(target) = worktree_target(&gitfile) else {
            continue;
        };
        if target.exists() {
            if let Some(main) = target.parent().and_then(Path::parent) {
                add_main(main.to_path_buf());
            }
        } else {
            orphans.push((gitfile, node));
        }
    }
    Repos { mains, orphans }
}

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
    let Repos { mains, orphans } = repos(tree, &worktree_hints());
    // The mount table is read at most once, and only when a folder outside the tree is measured.
    let mounts = std::cell::OnceCell::new();
    let size_of = |folder: &Path| {
        let measured = match mounts.get_or_init(crate::Mounts::read) {
            Ok(mounts) => crate::tree::scan_at(folder, mounts).map_err(|e| e.to_string()),
            Err(e) => Err(e.to_string()),
        };
        measured.map_or_else(
            |e| {
                eprintln!("dclean: {}: cannot measure: {e}", folder.display());
                0
            },
            |t| t.nodes[0].size,
        )
    };

    let mut found = Vec::new();
    for (gitfile, node) in orphans {
        let (Some(rule), Some(folder)) = (orphan, gitfile.parent()) else {
            continue;
        };
        let size = match node {
            Some(n) => tree.nodes[n as usize].size,
            None => size_of(folder),
        };
        if let Some(mut c) = Candidate::new(folder.to_path_buf(), size, rule, Some(&gitfile)) {
            c.marker = Some(".git".into());
            c.node = node;
            found.push(c);
        }
    }
    if let Some(rule) = prunable {
        for admin in mains.values().flat_map(|m| prunable_entries(m, steps)) {
            let size = size_of(&admin);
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
    let target = crate::project::gitfile_target(gitfile).ok()?;
    (target.parent()?.file_name()? == "worktrees").then_some(target)
}

/// One record of `git worktree list --porcelain -z`.
#[derive(Debug, Default)]
struct Entry {
    path: PathBuf,
    head: Option<String>,
    /// The branch checked out, without `refs/heads/`; `None` for a detached head.
    branch: Option<String>,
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
            "branch" => {
                entry.branch = Some(value.strip_prefix("refs/heads/").unwrap_or(value).into());
            }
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
    if admin.join("locked").exists() || operation_in_progress(admin).is_some() {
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
    entry.path.exists() && !status(steps, &entry.path).is_ok_and(|status| status.is_empty())
}

/// Why [`status`] gave no output.
pub(super) enum NoStatus {
    /// The repository config, or the config of a submodule, defines a program that git would
    /// run. The text names the key, for a person.
    Blocked(String),
    /// `git <command>` failed, ran past its time limit, or was cancelled.
    Failed(&'static str, RunError),
}

/// The output of `git status` ([`STATUS`]) in the worktree at `path`. First it checks the config
/// of the repository and of each submodule, with [`check_config`].
fn status(steps: &Steps<'_>, path: &Path) -> Result<String, NoStatus> {
    check_config(steps, path, path)?;
    git_run(steps, "-C", path, &STATUS).map_err(|e| NoStatus::Failed("status", e))
}

/// Refuses the repository at `path`, below the worktree `root`, when its config defines a filter
/// driver or a git-lfs extension, and checks each submodule with a `.git` the same way.
/// `git status` runs a filter driver, and git-lfs runs an extension, so a scanned repository
/// could run any program. Only the local config, the files that it includes, and
/// `config.worktree` count: the global and system config stay trusted, because `filter.lfs` of
/// git-lfs is there.
fn check_config(steps: &Steps<'_>, root: &Path, path: &Path) -> Result<(), NoStatus> {
    let args = [
        "config",
        "--list",
        "--show-scope",
        "--name-only",
        "--includes",
        "-z",
    ];
    let config = git_run(steps, "-C", path, &args).map_err(|e| NoStatus::Failed("config", e))?;
    let mut fields = config.split('\0');
    while let (Some(scope), Some(key)) = (fields.next(), fields.next()) {
        if !matches!(scope, "local" | "worktree") {
            continue;
        }
        let what = if key.starts_with("filter.") {
            "the filter driver"
        } else if key.starts_with("lfs.extension.") {
            "the git-lfs extension"
        } else {
            continue;
        };
        let owner = match path.strip_prefix(root) {
            Ok(sub) if !sub.as_os_str().is_empty() => {
                format!("the config of the submodule {}", sub.display())
            }
            _ => "the repository config".to_owned(),
        };
        return Err(NoStatus::Blocked(format!("{owner} defines {what} {key}")));
    }
    let args = ["ls-files", "--stage", "-z"];
    let stage = git_run(steps, "-C", path, &args).map_err(|e| NoStatus::Failed("ls-files", e))?;
    // Each record is "<mode> <object> <stage>\t<path>"; mode 160000 is a submodule.
    for file in stage.split('\0').filter_map(|r| r.strip_prefix("160000 ")) {
        let Some((_, sub)) = file.split_once('\t') else {
            continue;
        };
        let sub = path.join(sub);
        if std::fs::symlink_metadata(sub.join(".git")).is_ok() {
            check_config(steps, root, &sub)?;
        }
    }
    Ok(())
}

/// The file of [`OPERATIONS`] in the worktree entry `admin`, when there is one.
fn operation_in_progress(admin: &Path) -> Option<&'static str> {
    OPERATIONS.into_iter().find(|f| admin.join(f).exists())
}

/// The command `git worktree remove` for the prunable entry of `candidate`, the folder
/// `<git_dir>/worktrees/<id>`, and its text. Git removes only that entry, because its worktree
/// folder is gone. It checks again that `git worktree list` marks the entry prunable and that
/// nothing blocks it, so a cleanup never prunes another entry.
pub(crate) fn prune_one(candidate: &Candidate) -> Result<(Command, String), Error> {
    let admin = &candidate.path;
    let refuse = |why: &str| Error::Other(format!("{}: {why}", admin.display()));
    let git_dir = admin
        .parent()
        .filter(|p| p.file_name() == Some(OsStr::new("worktrees")))
        .and_then(Path::parent)
        .ok_or_else(|| refuse("not a worktree entry"))?;
    if !prunable_entries(git_dir, &Steps::plain()).contains(admin) {
        return Err(refuse(
            "no longer prunable, or it has a lock, changes, or commits that no remote has",
        ));
    }
    let path = entry_worktree(admin).ok_or_else(|| refuse("the entry has no gitdir file"))?;
    let mut command = crate::git_command(Command::new("git"));
    command
        .arg("--git-dir")
        .arg(git_dir)
        .args(["worktree", "remove"])
        .arg(&path);
    Ok((command, prune_text(admin)))
}

/// The worktree folder of the entry `admin`: its `gitdir` file holds the path of the `.git` file
/// of that folder.
fn entry_worktree(admin: &Path) -> Option<PathBuf> {
    let gitdir = std::fs::read_to_string(admin.join("gitdir")).ok()?;
    admin.join(gitdir.trim()).parent().map(Path::to_path_buf)
}

/// The text of the command of [`prune_one`] for the entry `admin`.
pub(crate) fn prune_text(admin: &Path) -> String {
    let path = entry_worktree(admin).unwrap_or_else(|| admin.to_path_buf());
    format!("git worktree remove {}", path.display())
}

/// The output of `git <flag> <dir> <args>`, or `None` when git fails, runs past the time limit,
/// or the cancel flag of `steps` is set.
fn git(steps: &Steps<'_>, flag: &str, dir: &Path, args: &[&str]) -> Option<Vec<u8>> {
    git_run(steps, flag, dir, args).ok().map(String::into_bytes)
}

/// Like [`git`], with the reason when there is no output.
fn git_run(steps: &Steps<'_>, flag: &str, dir: &Path, args: &[&str]) -> Result<String, RunError> {
    let mut cmd = crate::git_command((steps.git)());
    cmd.arg(flag).arg(dir).args(args.iter().map(OsStr::new));
    run_until(cmd, GIT_TIMEOUT, steps.cancel)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clean::{clean, project_candidates, run_clean_cmd};
    use crate::measure::NEVER;
    use crate::{Method, rules::builtin_rules, scan};
    use std::fs;
    use std::process::Command;
    use std::sync::atomic::{AtomicBool, Ordering};

    pub(super) fn run(dir: &Path, args: &[&str]) {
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
        assert!(clean(orphan[0], Method::Trash, &crate::Mounts::none()).is_err());
        assert!(dir.join("orphan").exists());

        let rules = builtin_rules();
        let rule = rules.iter().find(|r| r.id == PRUNABLE_RULE).unwrap();
        let out = run_clean_cmd(prunable[0], rule, &crate::Mounts::none()).unwrap();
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
    pub(super) fn fake_git(dir: &Path, sub: &str, body: &str) -> PathBuf {
        let script = dir.join(format!("git-{sub}"));
        crate::write_script(
            &script,
            &format!("#!/bin/sh\ncase \"$*\" in *\" {sub} \"*) {body};; esac\nexec git \"$@\"\n"),
        );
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
        // `git -C bare` then finds this repository, so the check of its config can run.
        run(&dir, &["init", "-q"]);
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
    fn worktree_prune_one_keeps_a_blocked_entry() {
        let dir = temp("one");
        let git_dir = prunable_repo(&dir);
        let main = dir.join("main");
        run(&main, &["worktree", "add", "-q", "--detach", "../held"]);
        run(
            &dir.join("held"),
            &["commit", "-q", "--allow-empty", "-m", "unpushed"],
        );
        fs::remove_dir_all(dir.join("held")).unwrap();
        let tree = scan(&dir).unwrap();
        let rules = builtin_rules();
        let found = project_candidates(&tree, &rules, &Config::default());
        let gone: Vec<&Candidate> = found
            .iter()
            .filter(|c| {
                c.rule_id == PRUNABLE_RULE
                    && c.path.starts_with(&dir)
                    && c.path.ends_with("worktrees/gone")
            })
            .collect();
        let rule = rules.iter().find(|r| r.id == PRUNABLE_RULE).unwrap();
        let out = run_clean_cmd(gone[0], rule, &crate::Mounts::none()).unwrap();
        let list = Command::new("git")
            .arg("--git-dir")
            .arg(&git_dir)
            .args(["worktree", "list", "--porcelain"])
            .output()
            .unwrap();
        let list = String::from_utf8(list.stdout).unwrap();
        let again = run_clean_cmd(gone[0], rule, &crate::Mounts::none());
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(gone.len(), 1, "{found:?}");
        assert!(out.status.success(), "{out:?}");
        assert!(!list.contains("/gone\n"), "{list}");
        assert!(list.contains("/held\n"), "the blocked entry stays: {list}");
        assert!(again.is_err(), "the entry is gone");
    }

    /// Makes `repo` a repository whose config defines a `clean` filter that writes `marker`, with
    /// a tracked file that the filter must read again at the next `git status`.
    pub(super) fn add_filter(repo: &Path, marker: &Path) {
        fs::write(repo.join(".gitattributes"), "* filter=evil\n").unwrap();
        fs::write(repo.join("f"), "hi").unwrap();
        run(repo, &["add", ".gitattributes", "f"]);
        run(repo, &["commit", "-q", "-m", "filter"]);
        let clean = format!("touch '{}'; cat", marker.display());
        run(repo, &["config", "filter.evil.clean", &clean]);
        fs::write(repo.join("f"), "ho").unwrap();
    }

    #[test]
    fn worktree_filter_driver_blocks_a_prunable_entry_and_does_not_run() {
        let dir = temp("filter");
        let git_dir = prunable_repo(&dir);
        // The folder of `bare` lost its `.git` file, so `git -C bare` finds this repository.
        run(&dir, &["init", "-q"]);
        let marker = dir.join("marker");
        add_filter(&dir, &marker);
        let found = prunable_with(&git_dir, Path::new("git"), &NEVER);
        let ran = marker.exists();
        fs::remove_dir_all(&dir).unwrap();

        assert!(!ran, "the filter ran");
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].ends_with("worktrees/gone"));
    }

    #[test]
    fn git_command_strips_config_variables_and_turns_off_the_pager() {
        let dir = temp("env");
        fs::create_dir_all(&dir).unwrap();
        run(&dir, &["init", "-q"]);
        let mut base = Command::new("git");
        base.env("GIT_DIR", "/nowhere")
            .env("GIT_WORK_TREE", "/nowhere")
            .env("GIT_INDEX_FILE", "/nowhere")
            .env("GIT_COMMON_DIR", "/nowhere")
            .env("GIT_CONFIG_PARAMETERS", "'filter.a.clean'='touch a'")
            .env("GIT_CONFIG_COUNT", "1")
            .env("GIT_CONFIG_KEY_0", "filter.b.clean")
            .env("GIT_CONFIG_VALUE_0", "touch b");
        let mut cmd = crate::git_command(base);
        cmd.arg("-C")
            .arg(&dir)
            .args(["config", "--list", "--show-scope"]);
        let args: Vec<_> = cmd
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        let out = cmd.output().unwrap();
        fs::remove_dir_all(&dir).unwrap();

        assert!(out.status.success(), "{out:?}");
        let list = String::from_utf8(out.stdout).unwrap();
        let command: Vec<&str> = list.lines().filter(|l| l.starts_with("command")).collect();
        assert_eq!(
            command,
            [
                "command\tcore.fsmonitor=false",
                "command\tcore.hookspath=/dev/null",
                "command\tlog.showsignature=false",
            ],
            "{list}"
        );
        assert!(list.contains("local\tcore.bare=false"), "{list}");
        assert!(args.contains(&"--no-pager".to_owned()), "{args:?}");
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
