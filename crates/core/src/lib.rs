mod clean;
mod config;
pub mod ipc;
mod rules;
mod tree;

use std::path::{Path, PathBuf};

pub use clean::{Candidate, cache_candidates, clean, project_candidates, run_clean_cmd};
pub use config::{
    CleanConfig, Config, EXAMPLE as CONFIG_EXAMPLE, McpConfig, Method, RulesConfig, ScanConfig,
    config_dir, init as init_config,
};
pub use rules::{
    Match, Rule, RuleFile, Safety, all_rules, builtin_rules, find_artifacts, load_rules,
};
pub use tree::{NO_PARENT, Node, Progress, REPORT_EVERY_MS, Tree, scan, scan_with};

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

/// Replaces a leading "~/" (or a lone "~") with the home directory.
pub fn expand_home(path: &str) -> PathBuf {
    let home = || {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default()
    };
    match path.strip_prefix("~/") {
        Some(rest) => home().join(rest),
        None if path == "~" => home(),
        None => PathBuf::from(path),
    }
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
