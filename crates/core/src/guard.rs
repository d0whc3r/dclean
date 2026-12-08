//! The guard of a candidate: for a project artifact, files that Git tracks in it, or a build or
//! install that uses it now; for an Xcode entry, its version or archive identity and whether
//! dclean keeps it. A scan or cache list reads it for review, and a cleanup reads it again when
//! it starts.

use std::collections::BTreeMap;
use std::fs::{File, TryLockError};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU64;
use std::time::{Duration, SystemTime};

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::clean::Steps;
use crate::measure::run_until;
use crate::{Candidate, ContainerEngine, EngineState, RunError};

/// What the guard of a project artifact or of an Xcode entry found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Guard {
    /// Git tracks no file in it, and no supported tool uses it.
    Clear,
    /// Git tracks `count` files in it; `examples` holds the first few, relative to the repository.
    Tracked { count: u64, examples: Vec<String> },
    /// `tool` holds the lock file `scope`: a build or an install runs in the artifact now.
    Busy { tool: String, scope: String },
    /// A check could not run.
    Unknown { reason: String },
    /// A version folder of an Xcode DeviceSupport folder of the OS `family`. `version` is null
    /// when dclean cannot read it from the folder name. dclean keeps the newest version.
    #[serde(rename = "device_support")]
    DeviceSupport {
        family: String,
        version: Option<String>,
        newest: bool,
    },
    /// An Xcode archive, which dclean only lists.
    Archive(Box<XcodeArchive>),
    /// A container engine: the row holds what its `system df` reported.
    #[serde(rename = "container_engine")]
    ContainerEngine(Box<ContainerEngine>),
}

/// What the `Info.plist` or the date folder of an Xcode archive tells.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct XcodeArchive {
    pub name: Option<String>,
    pub version: Option<String>,
    pub build: Option<String>,
    pub date: Option<String>,
}

impl Guard {
    /// Why a cleanup must not start: Git tracks files in the artifact, a tool uses it, it is the
    /// newest DeviceSupport version or one whose version dclean cannot read, or it is an archive.
    pub fn refusal(&self) -> Option<String> {
        match self {
            Self::Tracked { count, examples } => Some(format!(
                "Git tracks {count} file(s) in it, for example {}",
                examples.join(", ")
            )),
            Self::Busy { tool, scope } => Some(format!("{tool} is using it now ({scope})")),
            Self::DeviceSupport {
                family,
                version: None,
                ..
            } => Some(format!(
                "dclean cannot read the {family} version from the folder name, so it only reports it"
            )),
            Self::DeviceSupport {
                family,
                newest: true,
                ..
            } => Some(format!(
                "it is the newest {family} DeviceSupport version, which dclean keeps"
            )),
            Self::Archive(_) => Some(
                "an Xcode archive holds the app and the dSYMs that symbolicate the crash reports of \
                 that build, so dclean only lists it"
                    .into(),
            ),
            Self::ContainerEngine(engine) => match engine.state {
                EngineState::Ok => None,
                EngineState::Remote => Some(
                    "the engine is not on this machine, so dclean never reads it or runs a command on it"
                        .into(),
                ),
                EngineState::Unavailable => {
                    Some("the engine is stopped or refuses access".into())
                }
                EngineState::Timeout => {
                    Some("the engine did not answer within the time limit".into())
                }
                EngineState::Unsupported => {
                    Some("dclean cannot read the output of system df".into())
                }
            },
            Self::Clear | Self::Unknown { .. } | Self::DeviceSupport { .. } => None,
        }
    }

    /// What the guard found, for a person; `None` when it is clear.
    pub fn describe(&self) -> Option<String> {
        match self {
            Self::Unknown { reason } => Some(format!("dclean could not check it: {reason}")),
            Self::DeviceSupport {
                family,
                version: Some(version),
                newest: false,
            } => Some(format!(
                "{family} {version}, older than the newest {family} version that dclean keeps"
            )),
            other => other.refusal(),
        }
    }
}

/// The longest wait for `git ls-files` in one repository.
pub(crate) const GIT_TIMEOUT: Duration = Duration::from_secs(10);
/// The tracked paths that a guard keeps as examples.
const EXAMPLES: usize = 3;
/// The lock file of a Cargo build in `<target>/[<triple>/]<profile>/`, held with `flock`:
/// https://github.com/rust-lang/cargo/blob/master/src/compiler/layout.rs
const CARGO_LOCK: &str = ".cargo-lock";
/// The lock folder of `yarn --mutex file` in the project folder: Yarn locks the file
/// `.yarn-single-instance` (https://classic.yarnpkg.com/en/docs/cli/#toc-concurrency-and-mutex)
/// with proper-lockfile, which creates `<file>.lock` and touches it while Yarn runs.
const YARN_LOCK: &str = ".yarn-single-instance.lock";
/// proper-lockfile counts a lock older than this as stale: Yarn ended without removing it.
const YARN_STALE: Duration = Duration::from_secs(10);

/// Sets the guard of each candidate: one `git ls-files` for each repository, and a check of
/// the lock files of Cargo and Yarn in each artifact. Only for project artifacts: an Xcode entry
/// gets its guard from [`artifact_guard`] or the cache list.
pub fn set_guards(candidates: &mut [Candidate]) {
    set_guards_with(candidates, &Steps::plain());
}

/// The guard of `candidate` now, for the start of a cleanup: an Xcode entry is read again, and a
/// project artifact is checked again. A container engine keeps the state of its cache list.
pub fn artifact_guard(candidate: &Candidate) -> Guard {
    if let Some(engine @ Guard::ContainerEngine(_)) = &candidate.guard {
        return engine.clone();
    }
    if let Some(guard) = crate::xcode::guard(&candidate.path) {
        return guard;
    }
    let mut one = [candidate.clone()];
    set_guards(&mut one);
    one[0].guard.take().unwrap_or(Guard::Clear)
}

/// The count of tracked files in an artifact and the first few, or why Git could not tell.
type Tracked = Result<(u64, Vec<String>), String>;

/// Like [`set_guards`], with the `git` program, the cancel flag, and the progress of `steps`:
/// the repositories read of the total. A cancel leaves the guards unset.
pub(crate) fn set_guards_with(candidates: &mut [Candidate], steps: &Steps<'_>) {
    let mut repos: BTreeMap<PathBuf, Vec<usize>> = BTreeMap::new();
    for (i, c) in candidates.iter().enumerate() {
        if let Some(root) = repo_root(&c.path) {
            repos.entry(root).or_default().push(i);
        }
    }
    let mut tracked: Vec<Tracked> = vec![Err("not in a Git repository".into()); candidates.len()];
    let (done, total) = (AtomicU64::new(0), repos.len() as u64);
    let found: Vec<(usize, Tracked)> = repos
        .par_iter()
        .filter(|_| !steps.cancelled())
        .flat_map_iter(|(root, ids)| {
            let paths: Vec<&Path> = ids.iter().map(|&i| candidates[i].path.as_path()).collect();
            let result = ls_files(steps, root, &paths);
            steps.count(&done, total, root);
            ids.iter().enumerate().map(move |(k, &i)| {
                (
                    i,
                    result.as_ref().map(|r| r[k].clone()).map_err(Clone::clone),
                )
            })
        })
        .collect();
    if let Some(last) = repos.keys().next_back() {
        steps.finish(done, total, last);
    }
    if steps.cancelled() {
        return;
    }
    for (i, result) in found {
        tracked[i] = result;
    }
    for (c, tracked) in candidates.iter_mut().zip(tracked) {
        let busy = activity(c);
        c.guard = Some(match (busy, tracked) {
            (Ok(Some(busy)), _) => busy,
            (_, Ok((count, examples))) if count > 0 => Guard::Tracked { count, examples },
            (Err(reason), _) | (_, Err(reason)) => Guard::Unknown { reason },
            (Ok(None), Ok(_)) => Guard::Clear,
        });
    }
}

/// The nearest folder above `path` with a `.git` folder, or a `.git` file of a linked worktree.
fn repo_root(path: &Path) -> Option<PathBuf> {
    path.ancestors()
        .skip(1)
        .find(|dir| std::fs::symlink_metadata(dir.join(".git")).is_ok())
        .map(Path::to_path_buf)
}

/// The tracked files under each of `paths`, in order, from one `git ls-files` in `root`.
fn ls_files(
    steps: &Steps<'_>,
    root: &Path,
    paths: &[&Path],
) -> Result<Vec<(u64, Vec<String>)>, String> {
    let relative: Vec<&Path> = paths
        .iter()
        .map(|p| p.strip_prefix(root).unwrap_or(p))
        .collect();
    let mut cmd = crate::git_command((steps.git)());
    cmd.arg("-C")
        .arg(root)
        .args(["ls-files", "-z", "--"])
        .args(&relative)
        .env("GIT_LITERAL_PATHSPECS", "1");
    let out = run_until(cmd, GIT_TIMEOUT, steps.cancel).map_err(|e| match e {
        RunError::Failed => "git ls-files failed, or git is not installed".to_owned(),
        RunError::Timeout => format!("git ls-files ran past {} s", GIT_TIMEOUT.as_secs()),
        RunError::Cancelled => "the scan was cancelled".to_owned(),
    })?;
    let mut tracked = vec![(0, Vec::new()); paths.len()];
    for file in out.split('\0').filter(|f| !f.is_empty()) {
        if let Some(k) = relative.iter().position(|r| Path::new(file).starts_with(r)) {
            let (count, examples) = &mut tracked[k];
            *count += 1;
            if examples.len() < EXAMPLES {
                examples.push(file.to_owned());
            }
        }
    }
    Ok(tracked)
}

/// A Cargo build in a target folder, or a Yarn install in the project folder.
fn activity(c: &Candidate) -> Result<Option<Guard>, String> {
    if c.marker.as_deref() == Some("Cargo.toml") {
        for lock in cargo_locks(&c.path) {
            let file = match File::open(&lock) {
                Ok(file) => file,
                Err(e) if e.kind() == ErrorKind::NotFound => continue,
                Err(e) => return Err(format!("cannot open {}: {e}", lock.display())),
            };
            // The same flock that Cargo takes; it fails while a build holds the lock.
            match file.try_lock() {
                Ok(()) => {}
                Err(TryLockError::WouldBlock) => {
                    return Ok(Some(Guard::Busy {
                        tool: "cargo".into(),
                        scope: lock.display().to_string(),
                    }));
                }
                Err(TryLockError::Error(e)) => {
                    return Err(format!("cannot lock {}: {e}", lock.display()));
                }
            }
        }
    }
    let Some(project) = c.path.parent().filter(|_| c.marker.is_some()) else {
        return Ok(None);
    };
    let lock = project.join(YARN_LOCK);
    match std::fs::symlink_metadata(&lock).and_then(|m| m.modified()) {
        Ok(touched) => {
            let age = SystemTime::now()
                .duration_since(touched)
                .unwrap_or_default();
            Ok((age < YARN_STALE).then(|| Guard::Busy {
                tool: "yarn".into(),
                scope: lock.display().to_string(),
            }))
        }
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("cannot read {}: {e}", lock.display())),
    }
}

/// The `.cargo-lock` files of a target folder: `<profile>/.cargo-lock`, and
/// `<triple>/<profile>/.cargo-lock` for a build with `--target`.
fn cargo_locks(target: &Path) -> Vec<PathBuf> {
    let dirs = |dir: &Path| -> Vec<PathBuf> {
        std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .map(|e| e.path())
            .collect()
    };
    let mut locks = Vec::new();
    for dir in dirs(target) {
        let lock = dir.join(CARGO_LOCK);
        if lock.exists() {
            locks.push(lock);
        } else {
            locks.extend(
                dirs(&dir)
                    .into_iter()
                    .map(|d| d.join(CARGO_LOCK))
                    .filter(|l| l.exists()),
            );
        }
    }
    locks
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::process::Command;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("dclean-guard-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn git(dir: &Path, args: &[&str]) {
        let ok = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .output()
            .unwrap()
            .status
            .success();
        assert!(ok, "git {args:?}");
    }

    fn artifact(path: PathBuf, marker: &str) -> Candidate {
        let rule = crate::rules::builtin_rules()
            .into_iter()
            .find(|r| r.id == "node")
            .unwrap();
        let mut c = Candidate::new(path, 0, &rule, None).unwrap();
        c.marker = Some(marker.into());
        c
    }

    fn guard_of(git_bin: &str, c: &Candidate) -> Guard {
        let mut one = [c.clone()];
        let git = || Command::new(git_bin);
        set_guards_with(
            &mut one,
            &Steps {
                git: &git,
                ..Steps::plain()
            },
        );
        one[0].guard.take().unwrap()
    }

    /// A repository with `app/node_modules/fixture.js` tracked, and an untracked `app/dist`.
    fn repo(dir: &Path) {
        fs::create_dir_all(dir.join("app/node_modules")).unwrap();
        fs::create_dir_all(dir.join("app/dist")).unwrap();
        fs::write(dir.join("app/package.json"), "{}").unwrap();
        fs::write(dir.join("app/node_modules/fixture.js"), "1").unwrap();
        fs::write(dir.join("app/dist/out.js"), "1").unwrap();
        git(dir, &["init", "-q"]);
        git(
            dir,
            &["add", "app/package.json", "app/node_modules/fixture.js"],
        );
        git(dir, &["commit", "-qm", "init"]);
    }

    #[test]
    fn artifact_tracked_files_in_a_repository_and_a_linked_worktree() {
        let dir = temp("tracked");
        let main = dir.join("main");
        fs::create_dir_all(&main).unwrap();
        repo(&main);
        git(&main, &["worktree", "add", "-q", "../linked"]);
        let linked = dir.join("linked");
        assert!(
            linked.join(".git").is_file(),
            "a linked worktree has a .git file"
        );
        fs::create_dir_all(linked.join("app/dist")).unwrap();

        let mut found = vec![
            artifact(main.join("app/node_modules"), "package.json"),
            artifact(main.join("app/dist"), "package.json"),
            artifact(linked.join("app/node_modules"), "package.json"),
            artifact(linked.join("app/dist"), "package.json"),
        ];
        set_guards(&mut found);
        let guards: Vec<Guard> = found.into_iter().map(|c| c.guard.unwrap()).collect();
        fs::remove_dir_all(&dir).unwrap();

        let tracked = Guard::Tracked {
            count: 1,
            examples: vec!["app/node_modules/fixture.js".into()],
        };
        assert_eq!(
            guards,
            [tracked.clone(), Guard::Clear, tracked, Guard::Clear]
        );
    }

    #[test]
    fn artifact_tracked_never_runs_the_fsmonitor_of_the_repository() {
        use std::os::unix::fs::PermissionsExt;
        let dir = temp("fsmonitor");
        let repo_dir = dir.join("repo");
        fs::create_dir_all(&repo_dir).unwrap();
        repo(&repo_dir);
        let fired = dir.join("fired");
        let hook = dir.join("hook.sh");
        fs::write(&hook, format!("#!/bin/sh\ntouch '{}'\n", fired.display())).unwrap();
        fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
        git(
            &repo_dir,
            &["config", "core.fsmonitor", &hook.display().to_string()],
        );

        let mut found = [artifact(repo_dir.join("app/node_modules"), "package.json")];
        set_guards(&mut found);
        let ran = fired.exists();
        fs::remove_dir_all(&dir).unwrap();

        assert!(!ran, "the fsmonitor hook ran");
        assert!(
            matches!(found[0].guard, Some(Guard::Tracked { count: 1, .. })),
            "{:?}",
            found[0].guard
        );
    }

    #[test]
    fn artifact_tracked_ignores_an_inherited_git_dir() {
        let dir = temp("gitdir");
        let repo_dir = dir.join("repo");
        let other = dir.join("other");
        fs::create_dir_all(&repo_dir).unwrap();
        fs::create_dir_all(&other).unwrap();
        repo(&repo_dir);
        git(&other, &["init", "-q"]);
        let modules = artifact(repo_dir.join("app/node_modules"), "package.json");

        let mut one = [modules];
        let elsewhere = other.join(".git");
        let git = || {
            let mut git = Command::new("git");
            git.env("GIT_DIR", &elsewhere)
                .env("GIT_WORK_TREE", &other)
                .env("GIT_INDEX_FILE", elsewhere.join("index"));
            git
        };
        set_guards_with(
            &mut one,
            &Steps {
                git: &git,
                ..Steps::plain()
            },
        );
        fs::remove_dir_all(&dir).unwrap();

        assert!(
            matches!(one[0].guard, Some(Guard::Tracked { count: 1, .. })),
            "{:?}",
            one[0].guard
        );
    }

    #[test]
    fn artifact_tracked_is_unknown_outside_git_and_without_git() {
        let dir = temp("nogit");
        fs::create_dir_all(dir.join("app/node_modules")).unwrap();
        let outside = artifact(dir.join("app/node_modules"), "package.json");
        let repo_dir = dir.join("repo");
        fs::create_dir_all(&repo_dir).unwrap();
        repo(&repo_dir);
        let inside = artifact(repo_dir.join("app/node_modules"), "package.json");

        let no_repo = guard_of("git", &outside);
        let no_git = guard_of("/nonexistent/git", &inside);
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(
            no_repo,
            Guard::Unknown {
                reason: "not in a Git repository".into()
            }
        );
        assert!(
            matches!(&no_git, Guard::Unknown { reason } if reason.contains("git is not installed")),
            "{no_git:?}"
        );
    }

    #[test]
    fn artifact_activity_cargo_lock_held_is_busy_and_released_is_not() {
        let dir = temp("cargo");
        for profile in ["target/debug", "target/x86_64-unknown-linux-gnu/release"] {
            fs::create_dir_all(dir.join(profile)).unwrap();
            fs::write(dir.join(profile).join(CARGO_LOCK), "").unwrap();
        }
        let target = artifact(dir.join("target"), "Cargo.toml");
        let idle = guard_of("/nonexistent/git", &target);

        // Cargo takes a shared or an exclusive flock while it builds.
        let held =
            File::open(dir.join("target/x86_64-unknown-linux-gnu/release/.cargo-lock")).unwrap();
        held.lock_shared().unwrap();
        let busy = artifact_guard(&target);
        drop(held);
        // A process that another test forks holds a copy of the lock until its exec, so wait
        // a little for the release.
        let mut after = guard_of("/nonexistent/git", &target);
        for _ in 0..50 {
            if !matches!(after, Guard::Busy { .. }) {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
            after = guard_of("/nonexistent/git", &target);
        }
        fs::remove_dir_all(&dir).unwrap();

        assert!(matches!(idle, Guard::Unknown { .. }), "no git: {idle:?}");
        assert!(
            matches!(&busy, Guard::Busy { tool, scope } if tool == "cargo" && scope.ends_with("release/.cargo-lock")),
            "{busy:?}"
        );
        assert!(
            matches!(after, Guard::Unknown { .. }),
            "released: {after:?}"
        );
    }

    #[test]
    fn artifact_activity_yarn_mutex_is_busy_until_stale() {
        let dir = temp("yarn");
        fs::create_dir_all(dir.join("node_modules")).unwrap();
        let modules = artifact(dir.join("node_modules"), "package.json");
        let before = activity(&modules);
        fs::create_dir(dir.join(YARN_LOCK)).unwrap();
        let running = activity(&modules);
        File::open(dir.join(YARN_LOCK))
            .unwrap()
            .set_modified(SystemTime::now() - Duration::from_secs(60))
            .unwrap();
        let stale = activity(&modules);
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(before, Ok(None));
        assert!(
            matches!(&running, Ok(Some(Guard::Busy { tool, .. })) if tool == "yarn"),
            "{running:?}"
        );
        assert_eq!(stale, Ok(None));
    }

    #[test]
    fn artifact_activity_unreadable_lock_is_unknown() {
        use std::os::unix::fs::PermissionsExt;
        let dir = temp("unreadable");
        fs::create_dir_all(dir.join("target/debug")).unwrap();
        let lock = dir.join("target/debug").join(CARGO_LOCK);
        fs::write(&lock, "").unwrap();
        fs::set_permissions(&lock, fs::Permissions::from_mode(0o000)).unwrap();
        let readable = File::open(&lock).is_ok(); // root reads it anyway.
        let result = activity(&artifact(dir.join("target"), "Cargo.toml"));
        fs::remove_dir_all(&dir).unwrap();

        if !readable {
            assert!(matches!(result, Err(reason) if reason.contains("cannot open")));
        }
    }
}
