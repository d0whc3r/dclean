//! User configuration: `config.toml` and the `rules.d` folder in the config directory.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{Error, Rule, expand_home, load_rules};

pub const EXAMPLE: &str = include_str!("config.example.toml");

#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize, specta::Type)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub scan: ScanConfig,
    pub clean: CleanConfig,
    pub protected: Vec<String>,
    pub ignored: Vec<String>,
    pub rules: RulesConfig,
    pub mcp: McpConfig,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize, specta::Type)]
#[serde(default, deny_unknown_fields)]
pub struct ScanConfig {
    pub roots: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize, specta::Type)]
#[serde(default, deny_unknown_fields)]
pub struct CleanConfig {
    pub method: Method,
    pub prefer_clean_cmd: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum Method {
    #[default]
    Trash,
    Delete,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize, specta::Type)]
#[serde(default, deny_unknown_fields)]
pub struct RulesConfig {
    pub disabled: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize, specta::Type)]
#[serde(default, deny_unknown_fields)]
pub struct McpConfig {
    pub enabled: bool,
    pub allow_trash: bool,
    pub gui_link: bool,
}

impl Default for ScanConfig {
    fn default() -> Self {
        Self {
            roots: vec!["~/projects".into()],
        }
    }
}

impl Default for CleanConfig {
    fn default() -> Self {
        Self {
            method: Method::Trash,
            prefer_clean_cmd: true,
        }
    }
}

impl Default for McpConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            allow_trash: false,
            gui_link: true,
        }
    }
}

/// `$XDG_CONFIG_HOME/dclean`, or `~/.config/dclean`, on macOS and Linux alike.
pub fn config_dir() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| expand_home("~/.config"))
        .join("dclean")
}

impl Config {
    /// Loads `config.toml` from `dir`. A missing file gives the defaults.
    pub fn load_from(dir: &Path) -> Result<Self, Error> {
        let file = dir.join("config.toml");
        match std::fs::read_to_string(&file) {
            Ok(text) => toml::from_str(&text).map_err(|e| Error::parse(&file, e)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(Error::io(&file, e)),
        }
    }

    pub fn load() -> Result<Self, Error> {
        Self::load_from(&config_dir())
    }

    /// Writes `config.toml` to `dir`. Comments of a hand-written file are not kept.
    pub fn save_to(&self, dir: &Path) -> Result<(), Error> {
        std::fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
        let file = dir.join("config.toml");
        let text = toml::to_string_pretty(self).map_err(|e| Error::Other(e.to_string()))?;
        std::fs::write(&file, text).map_err(|e| Error::io(&file, e))
    }

    /// The enabled rules: built-in rules merged with `rules.d/*.toml` in `dir`.
    pub fn rules_in(&self, dir: &Path) -> Result<Vec<Rule>, Error> {
        load_rules(&dir.join("rules.d"), &self.rules.disabled)
    }

    /// True when `path` is protected or ignored, or lies inside a protected folder.
    pub fn is_excluded(&self, path: &Path) -> bool {
        self.protected
            .iter()
            .any(|p| path.starts_with(expand_home(p)))
            || self.ignored.iter().any(|p| path == expand_home(p))
    }
}

/// Creates the config directory with a commented `config.toml` and an empty `rules.d`.
/// Existing files are kept. Returns the config file path.
pub fn init(dir: &Path) -> Result<PathBuf, Error> {
    let rules_dir = dir.join("rules.d");
    std::fs::create_dir_all(&rules_dir).map_err(|e| Error::io(&rules_dir, e))?;
    let file = dir.join("config.toml");
    if !file.exists() {
        std::fs::write(&file, EXAMPLE).map_err(|e| Error::io(&file, e))?;
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn example_parses_to_defaults() {
        let parsed: Config = toml::from_str(EXAMPLE).unwrap();
        assert_eq!(parsed, Config::default());
    }

    #[test]
    fn missing_file_gives_defaults_and_save_round_trips() {
        let dir = std::env::temp_dir().join(format!("dclean-config-{}", std::process::id()));
        assert_eq!(Config::load_from(&dir).unwrap(), Config::default());

        let mut config = Config::default();
        config.mcp.enabled = true;
        config.protected.push("~/work/keep".into());
        config.save_to(&dir).unwrap();
        let loaded = Config::load_from(&dir).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(loaded, config);
    }

    #[test]
    fn unknown_keys_are_errors() {
        assert!(toml::from_str::<Config>("[mcp]\nallow_delete = true").is_err());
    }

    #[test]
    fn exclusions() {
        let config = Config {
            protected: vec!["/w/keep".into()],
            ignored: vec!["/w/app/node_modules".into()],
            ..Config::default()
        };
        assert!(config.is_excluded(Path::new("/w/keep/target")));
        assert!(config.is_excluded(Path::new("/w/app/node_modules")));
        assert!(!config.is_excluded(Path::new("/w/app/node_modules2")));
        assert!(!config.is_excluded(Path::new("/w/other/target")));
    }
}
