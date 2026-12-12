mod clean;
mod config;
mod containers;
mod duplicates;
pub mod fsmeta;
mod guard;
mod items;
mod measure;
mod mounts;
mod project;
mod protect;
mod rules;
pub mod shell;
mod trash;
mod tree;
mod user_rules;
mod worktree;
mod xcode;

/// Writes the executable script `path` through a child `sh`. When a test writes the file
/// itself, a fork of another test thread can inherit the open file, and the exec of the
/// script then fails with ETXTBSY on Linux.
#[cfg(test)]
pub(crate) fn write_script(path: &std::path::Path, text: &str) {
    use std::io::Write;
    let mut child = std::process::Command::new("/bin/sh")
        .args(["-c", "cat > \"$0\" && chmod 755 \"$0\""])
        .arg(path)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(text.as_bytes())
        .unwrap();
    assert!(child.wait().unwrap().success(), "cannot write {path:?}");
}

use std::path::{Path, PathBuf};

pub use clean::{
    Candidate, Steps, cache_candidates, candidate_at, clean, clean_cmd_command, cleanable_bytes,
    match_candidates, measure_candidates, move_to_trash, project_candidates, run_clean_cmd,
};
pub use config::{
    AlertRule, AlertScope, Config, McpConfig, Method, RulesConfig, ScanConfig, UpdateConfig,
    config_dir, init as init_config, xdg_home,
};
pub use containers::{
    ContainerEngine, EngineClis, EngineState, StorageCategory, StorageKind, engine_candidates,
};
pub use duplicates::{
    DuplicateFile, DuplicateGroup, DuplicatePhase, Duplicates, DuplicatesProgress,
    DuplicatesReport, HardLinkSet, HashCache, find_duplicates, verify_duplicate,
};
pub use guard::{Guard, XcodeArchive, artifact_guard, set_guards};
pub use items::{
    ItemField, ItemFormat, ItemRemoval, ItemRow, ItemTable, item_removal, item_removal_all,
    item_table, list_rows,
};
pub use measure::{
    Measure, MeasureFn, RunError, SizeNote, local_snapshots, measure, measure_in, measure_or_note,
    measure_paths, measure_with, mount_point, run_with_timeout,
};
pub use mounts::{Mounts, volumes};
pub use project::{GroupSource, ProjectGroup};
pub use protect::deny_reason;
use rules::load_rules;
pub use rules::{
    CACHEDIR_TAG_RULE, Disposition, GLOB_CHARS, Rule, RuleFile, RuleOrigin, Safety, SourcedRule,
    all_rules, sourced_rules,
};
pub use trash::{TrashDir, TrashStatus, empty_trash, trash_dirs, trash_status};
pub use tree::{
    Graft, NO_PARENT, Node, ReadOp, Throttle, Tree, UNREADABLE_SAMPLE, Unreadable,
    UnreadableReason, scan, scan_with_graft,
};
pub use user_rules::{
    approve_rule, check_save, delete_rule, parse_rules, proposed_file, read_rules, rule_toml,
    rules_toml, save_rule, save_rules, write_atomic, write_atomic_with,
};
pub use worktree::finished::{
    Worktree, WorktreeState, check_prs, delete_branch, find_gh, find_worktrees, remove_worktree,
};
pub use worktree::git_state::{GitReport, GitState, git_state};
pub use worktree::{ORPHAN_RULE, is_git_dir, worktree_hints};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{path}: {message}")]
    Parse { path: PathBuf, message: String },
    #[error("{0} changed since the scan; scan again before cleaning it")]
    Changed(PathBuf),
    #[error("{path} is or holds the mount point {mount}; unmount it before you clean it")]
    Mounted { path: PathBuf, mount: PathBuf },
    #[error("{0}")]
    Other(String),
}

impl Error {
    pub(crate) fn io(path: &Path, source: std::io::Error) -> Self {
        Self::Io {
            path: path.to_path_buf(),
            source,
        }
    }

    pub(crate) fn parse(path: &Path, err: impl std::fmt::Display) -> Self {
        Self::Parse {
            path: path.to_path_buf(),
            message: err.to_string(),
        }
    }
}

/// `base`, the `git` program, made safe for a scanned repository: the Git variables of the
/// environment cannot point it to another repository or add config, and the repository config
/// cannot run a program through `core.fsmonitor`, a hook, `gpg.program` (for
/// `log.showSignature`), or a pager. A filter driver can still run: see `worktree::status`.
pub(crate) fn git_command(mut base: std::process::Command) -> std::process::Command {
    shell::apply_desktop_path(&mut base);
    let config_vars: Vec<std::ffi::OsString> = std::env::vars_os()
        .map(|(key, _)| key)
        .chain(base.get_envs().map(|(key, _)| key.to_os_string()))
        .filter(|key| {
            key.to_str().is_some_and(|key| {
                key.starts_with("GIT_CONFIG_KEY_") || key.starts_with("GIT_CONFIG_VALUE_")
            })
        })
        .collect();
    for var in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_COMMON_DIR",
        "GIT_CONFIG_PARAMETERS",
        "GIT_CONFIG_COUNT",
    ] {
        base.env_remove(var);
    }
    for var in config_vars {
        base.env_remove(var);
    }
    base.args([
        "--no-pager",
        "-c",
        "core.fsmonitor=false",
        "-c",
        "core.hooksPath=/dev/null",
        "-c",
        "log.showSignature=false",
    ]);
    base
}

/// Replaces a leading "~/" (or a lone "~") with the home directory.
pub fn expand_home(path: &str) -> PathBuf {
    // HOME first, so a test or a user can move it; Windows sets USERPROFILE instead.
    let home = || {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .or_else(std::env::home_dir)
            .unwrap_or_default()
    };
    match path.strip_prefix("~/") {
        Some(rest) => home().join(rest),
        None if path == "~" => home(),
        None => PathBuf::from(path),
    }
}

/// The `~/` form of an absolute `path` below the home directory, the inverse of [`expand_home`].
pub fn portable_home(path: &Path) -> Option<String> {
    let home = expand_home("~");
    let rest = path.strip_prefix(&home).ok()?;
    (home.is_absolute() && !rest.as_os_str().is_empty()).then(|| format!("~/{}", rest.display()))
}

/// Formats a byte count with binary units, for example "1.5 GiB".
pub fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 6] = ["B", "KiB", "MiB", "GiB", "TiB", "PiB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}
