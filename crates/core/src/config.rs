//! User configuration: `config.toml` and the `rules.d` folder in the config directory.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{Error, Rule, expand_home, load_rules};

pub const EXAMPLE: &str = include_str!("config.example.toml");

#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize, specta::Type)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub scan: ScanConfig,
    pub protected: Vec<String>,
    pub ignored: Vec<String>,
    pub rules: RulesConfig,
    pub mcp: McpConfig,
    pub update: UpdateConfig,
    /// Growth alerts, checked against the scan history. Read-only: an alert never cleans.
    pub alerts: Vec<AlertRule>,
}

/// A growth alert: it fires when a scan grows by at least one of the thresholds since the last
/// comparable scan of the same root.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize, specta::Type)]
#[serde(default, deny_unknown_fields)]
pub struct AlertRule {
    pub id: String,
    pub enabled: bool,
    pub scope: AlertScope,
    /// The ecosystem name or the project path; only for the `ecosystem` and `project` scopes.
    pub key: Option<String>,
    /// The scan root the rule applies to; `~/` is home. Every root when absent.
    pub root: Option<String>,
    pub growth_bytes: Option<u64>,
    pub growth_percent: Option<f64>,
}

/// What an alert measures: the size of the root, its cleanable bytes, or the cleanable bytes of
/// one ecosystem or one project.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum AlertScope {
    #[default]
    Total,
    Cleanable,
    Ecosystem,
    Project,
}

impl Default for AlertRule {
    fn default() -> Self {
        Self {
            id: String::new(),
            enabled: true,
            scope: AlertScope::Total,
            key: None,
            root: None,
            growth_bytes: None,
            growth_percent: None,
        }
    }
}

impl AlertRule {
    /// Refuses a rule without an id, without a threshold, or with a `key` that its scope does
    /// not take or misses.
    pub fn validate(&self) -> Result<(), String> {
        if self.id.trim().is_empty() {
            return Err("an alert needs an id".into());
        }
        let id = &self.id;
        if self.growth_bytes.is_none() && self.growth_percent.is_none() {
            return Err(format!(
                "the alert {id} needs growth_bytes or growth_percent"
            ));
        }
        let keyed = matches!(self.scope, AlertScope::Ecosystem | AlertScope::Project);
        match (keyed, &self.key) {
            (true, None) => Err(format!(
                "the alert {id} needs a key: the ecosystem or the project path"
            )),
            (false, Some(_)) => Err(format!(
                "the alert {id} takes a key only with scope ecosystem or project"
            )),
            _ => Ok(()),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize, specta::Type)]
#[serde(default, deny_unknown_fields)]
pub struct ScanConfig {
    pub roots: Vec<String>,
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
    /// Folders of rule packages, read in this order after the built-in rules.
    pub packages: Vec<String>,
    /// Standalone rule files, read in this order after the packages.
    pub files: Vec<String>,
    /// Ids of the package and external rules that the user switched on.
    pub approved: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, specta::Type)]
#[serde(default, deny_unknown_fields)]
pub struct McpConfig {
    pub enabled: bool,
    pub allow_trash: bool,
    pub gui_link: bool,
}

/// The automatic update from the latest GitHub release.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, specta::Type)]
#[serde(default, deny_unknown_fields)]
pub struct UpdateConfig {
    /// Checks for a newer release: the desktop app, `dclean web`, and the TUI install it and
    /// offer a restart; the other commands print a notice.
    pub auto: bool,
}

impl Default for UpdateConfig {
    fn default() -> Self {
        Self { auto: true }
    }
}

/// Folders under home where developers keep their projects, the most likely first.
const LIKELY_PROJECT_DIRS: [&str; 11] = [
    "projects",
    "Projects",
    "code",
    "Code",
    "dev",
    "Developer",
    "src",
    "workspace",
    "repos",
    "git",
    "github",
];

impl ScanConfig {
    /// The folder to scan when none is named: the first of `roots`; else the working directory,
    /// unless it is `/` or home (a desktop launch or a new terminal says nothing); else the first
    /// likely project folder under home that exists; else home.
    pub fn default_root(&self) -> PathBuf {
        let home = expand_home("~");
        let home = dunce::canonicalize(&home).unwrap_or(home);
        let cwd = std::env::current_dir().ok();
        pick_root(&self.roots, cwd.as_deref(), &home)
    }
}

fn pick_root(roots: &[String], cwd: Option<&Path>, home: &Path) -> PathBuf {
    if let Some(first) = roots.first() {
        return expand_home(first);
    }
    if let Some(cwd) = cwd.filter(|d| *d != Path::new("/") && *d != home) {
        return cwd.to_path_buf();
    }
    LIKELY_PROJECT_DIRS
        .iter()
        .map(|d| home.join(d))
        .find(|d| d.is_dir())
        .unwrap_or_else(|| home.to_path_buf())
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

/// The folder in the environment variable `name`, or `fallback` in `home` when it is unset or not
/// absolute: the XDG Base Directory rule, which ignores a relative path.
pub(crate) fn xdg_root(
    name: &str,
    fallback: &str,
    home: &Path,
    read_env: &impl Fn(&str) -> Option<OsString>,
) -> PathBuf {
    read_env(name)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home.join(fallback))
}

/// The folder in the environment variable `var`, such as `XDG_CACHE_HOME`, or `fallback`, such as
/// `.cache`, in the home folder when it is unset or not absolute.
pub fn xdg_home(var: &str, fallback: &str) -> PathBuf {
    xdg_root(var, fallback, &expand_home("~"), &|name| {
        std::env::var_os(name)
    })
}

/// `$XDG_CONFIG_HOME/dclean`, or `~/.config/dclean`, on macOS and Linux alike.
pub fn config_dir() -> PathBuf {
    xdg_home("XDG_CONFIG_HOME", ".config").join("dclean")
}

impl Config {
    /// Loads `config.toml` from `dir`. A missing file gives the defaults.
    pub fn load_from(dir: &Path) -> Result<Self, Error> {
        let file = dir.join("config.toml");
        match std::fs::read_to_string(&file) {
            Ok(text) => {
                let config: Self = toml::from_str(&text).map_err(|e| Error::parse(&file, e))?;
                for rule in &config.alerts {
                    rule.validate().map_err(|e| Error::parse(&file, e))?;
                }
                Ok(config)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(Error::io(&file, e)),
        }
    }

    /// Writes `config.toml` to `dir`. Comments of a hand-written file are not kept.
    pub fn save_to(&self, dir: &Path) -> Result<(), Error> {
        std::fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
        let file = dir.join("config.toml");
        let text = toml::to_string_pretty(self).map_err(|e| Error::Other(e.to_string()))?;
        crate::user_rules::write_atomic(&file, &text)
    }

    /// The enabled rules: built-in rules merged with `rules.d/*.toml` in `dir`.
    pub fn rules_in(&self, dir: &Path) -> Result<Vec<Rule>, Error> {
        load_rules(&dir.join("rules.d"), &self.rules)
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

    fn temp_home(name: &str, dirs: &[&str]) -> PathBuf {
        let home = std::env::temp_dir().join(format!("dclean-home-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        for d in dirs {
            std::fs::create_dir_all(home.join(d)).unwrap();
        }
        std::fs::create_dir_all(&home).unwrap();
        home
    }

    #[test]
    fn default_root_takes_the_first_configured_root() {
        let home = temp_home("roots", &["code"]);
        let roots = vec!["/w/a".into(), "/w/b".into()];
        assert_eq!(
            pick_root(&roots, Some(Path::new("/w/run")), &home),
            Path::new("/w/a")
        );
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn default_root_takes_the_working_directory() {
        let home = temp_home("cwd", &["code"]);
        assert_eq!(
            pick_root(&[], Some(Path::new("/w/run")), &home),
            Path::new("/w/run")
        );
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn default_root_skips_the_filesystem_root_and_home() {
        let home = temp_home("skip", &["src", "code"]);
        assert_eq!(
            pick_root(&[], Some(Path::new("/")), &home),
            home.join("code")
        );
        assert_eq!(pick_root(&[], Some(&home), &home), home.join("code"));
        assert_eq!(pick_root(&[], None, &home), home.join("code"));
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn default_root_falls_back_to_home() {
        let home = temp_home("none", &["Documents"]);
        assert_eq!(pick_root(&[], Some(Path::new("/")), &home), home);
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn default_root_ignores_a_likely_name_that_is_a_file() {
        let home = temp_home("file", &["dev"]);
        std::fs::write(home.join("projects"), "").unwrap();
        assert_eq!(
            pick_root(&[], Some(Path::new("/")), &home),
            home.join("dev")
        );
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn alert_rules_parse_with_defaults() {
        let config: Config = toml::from_str(
            "[[alerts]]\nid = \"rust\"\nscope = \"ecosystem\"\nkey = \"Rust\"\nroot = \"~/code\"\ngrowth_bytes = 1000\n\n[[alerts]]\nid = \"all\"\ngrowth_percent = 10.5\nenabled = false",
        )
        .unwrap();
        let [rust, all] = config.alerts.as_slice() else {
            panic!("two rules")
        };
        assert_eq!(
            rust,
            &AlertRule {
                id: "rust".into(),
                scope: AlertScope::Ecosystem,
                key: Some("Rust".into()),
                root: Some("~/code".into()),
                growth_bytes: Some(1000),
                ..AlertRule::default()
            }
        );
        assert!(rust.enabled, "a rule is on by default");
        assert_eq!(
            (all.scope, all.enabled, all.growth_percent),
            (AlertScope::Total, false, Some(10.5))
        );
        assert!(rust.validate().is_ok() && all.validate().is_ok());
        assert!(toml::from_str::<Config>(EXAMPLE).unwrap().alerts.is_empty());
    }

    #[test]
    fn alert_rules_refuse_a_rule_without_threshold_or_key() {
        let dir = std::env::temp_dir().join(format!("dclean-alerts-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let load = |text: &str| {
            std::fs::write(dir.join("config.toml"), text).unwrap();
            Config::load_from(&dir).unwrap_err().to_string()
        };
        let no_threshold = load("[[alerts]]\nid = \"quiet\"\nscope = \"cleanable\"");
        let no_key = load("[[alerts]]\nid = \"eco\"\nscope = \"project\"\ngrowth_bytes = 1");
        let stray_key = load("[[alerts]]\nid = \"tot\"\nkey = \"Rust\"\ngrowth_bytes = 1");
        let bad_scope = load("[[alerts]]\nid = \"x\"\nscope = \"disk\"\ngrowth_bytes = 1");
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(no_threshold.contains("quiet") && no_threshold.contains("growth_bytes"));
        assert!(no_key.contains("eco") && no_key.contains("key"));
        assert!(stray_key.contains("tot"));
        assert!(bad_scope.contains("disk"));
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
