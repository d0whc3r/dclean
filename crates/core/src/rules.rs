//! Cleanup rules: which directories are regenerable caches or build artifacts.

use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::Error;
use crate::config::RulesConfig;
use crate::tree::{NO_PARENT, Tree};

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize, specta::Type,
)]
#[serde(rename_all = "lowercase")]
pub enum Safety {
    Safe,
    Caution,
    Dangerous,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, specta::Type)]
pub struct Rule {
    pub id: String,
    pub name: String,
    /// Groups rules in the UI: js, rust, go, apple, python, jvm, brew.
    #[serde(default)]
    pub ecosystem: String,
    pub safety: Safety,
    /// Project rule: sibling entries that identify the project.
    #[serde(default)]
    pub markers: Vec<String>,
    /// Project rule: artifact directory names.
    #[serde(default)]
    pub dirs: Vec<String>,
    /// Global rule paths can start with a home or XDG directory. A `*` matches within one level.
    #[serde(default)]
    pub paths: Vec<String>,
    pub clean_cmd: Option<String>,
    /// The official page of the tool that documents `clean_cmd`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub docs_url: Option<String>,
    /// How the content comes back after a cleanup, shown to the user.
    #[serde(default)]
    pub restore: String,
    /// A rule file can ship a rule switched off, for example a rule proposed by an AI client.
    #[serde(default = "enabled_default")]
    pub enabled: bool,
    /// Skips a candidate modified fewer than this many days ago. 0 keeps every candidate.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub min_age_days: u32,
    /// Skips a candidate smaller than this many bytes. 0 keeps every candidate.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub min_size: u64,
    /// Global rule: for each path, the newest matches by mtime are not candidates, for example
    /// the installed version of a tool next to its old versions. 0 keeps every match.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub keep_newest: u32,
    /// The rule cleans only with `clean_cmd`. dclean never moves or deletes the folder by path.
    /// Without `clean_cmd`, the rule only reports the folder.
    #[serde(default, skip_serializing_if = "is_false")]
    pub command_only: bool,
}

fn enabled_default() -> bool {
    true
}

fn is_zero<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

fn is_false(value: &bool) -> bool {
    !value
}

const MAX_ID_LEN: usize = 64;

/// The id of the built-in rule for a folder with a valid `CACHEDIR.TAG` that no other rule
/// matches.
pub const CACHEDIR_TAG_RULE: &str = "cachedir-tag";

impl Rule {
    /// Global cache folders and files of this rule on this machine, without symlinks and
    /// without the `keep_newest` newest matches of each path.
    pub fn global_paths(&self) -> impl Iterator<Item = PathBuf> + '_ {
        let home = crate::expand_home("~");
        self.paths.iter().flat_map(move |p| {
            let paths =
                match global_rule_path(p, self.keep_newest, &home, |name| std::env::var_os(name)) {
                    Ok(pattern) => expand_glob(&pattern),
                    Err(reason) => {
                        eprintln!("rule {:?}: skip path {p:?}: {reason}", self.id);
                        Vec::new()
                    }
                };
            let mut found: Vec<(Option<SystemTime>, PathBuf)> = paths
                .into_iter()
                .filter_map(|path| {
                    let meta = std::fs::symlink_metadata(&path).ok()?;
                    (meta.is_dir() || meta.is_file()).then(|| (meta.modified().ok(), path))
                })
                .collect();
            found.sort_by_key(|a| std::cmp::Reverse(a.0));
            found
                .into_iter()
                .skip(self.keep_newest as usize)
                .map(|(_, path)| path)
        })
    }

    /// The absolute pattern of `path`, a path of this rule, and the entries that it names now,
    /// before the symlink and `keep_newest` filters of [`Rule::global_paths`]. `None` for a path
    /// that [`Rule::validate`] refuses.
    pub fn expand_path(&self, path: &str) -> Option<(PathBuf, Vec<PathBuf>)> {
        let home = crate::expand_home("~");
        let pattern =
            global_rule_path(path, self.keep_newest, &home, |name| std::env::var_os(name)).ok()?;
        let found = expand_glob(&pattern);
        Some((pattern, found))
    }

    /// True when the rule file enables the rule and `disabled` does not list it.
    pub fn is_on(&self, disabled: &[String]) -> bool {
        self.enabled && !disabled.contains(&self.id)
    }

    pub fn is_project_rule(&self) -> bool {
        !self.markers.is_empty()
    }

    /// Checks a rule from a person or an AI client before it is written to `rules.d`.
    pub fn validate(&self) -> Result<(), Error> {
        let fail = |why: String| Err(Error::Other(format!("rule {:?}: {why}", self.id)));
        let id_ok = !self.id.is_empty()
            && self.id.len() <= MAX_ID_LEN
            && self
                .id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        if !id_ok {
            return fail(format!(
                "the id needs 1 to {MAX_ID_LEN} lowercase letters, digits, or dashes"
            ));
        }
        if self.name.trim().is_empty() {
            return fail("the name is empty".into());
        }
        let project = !self.markers.is_empty() || !self.dirs.is_empty();
        if project && !self.paths.is_empty() {
            return fail(
                "give markers and dirs (project rule) or paths (cache rule), not both".into(),
            );
        }
        if project && (self.markers.is_empty() || self.dirs.is_empty()) {
            return fail("a project rule needs markers and dirs".into());
        }
        if !project && self.paths.is_empty() {
            return fail("give markers and dirs (project rule) or paths (cache rule)".into());
        }
        for name in self.markers.iter().chain(&self.dirs) {
            let bare = name.strip_prefix('*').unwrap_or(name);
            if bare.is_empty() || bare.contains('/') || [".", ".."].contains(&bare) {
                return fail(format!("{name:?} is not a file or folder name"));
            }
        }
        let home = crate::expand_home("~");
        for path in &self.paths {
            global_rule_path(path, self.keep_newest, &home, |name| std::env::var_os(name))
                .map_err(|reason| {
                    Error::Other(format!("rule {:?}: {path:?}: {reason}", self.id))
                })?;
        }
        if self.clean_cmd.as_ref().is_some_and(|c| c.trim().is_empty()) {
            return fail("the clean command is empty".into());
        }
        if self
            .docs_url
            .as_ref()
            .is_some_and(|u| !u.starts_with("https://"))
        {
            return fail("the docs_url is not an https:// link".into());
        }
        Ok(())
    }

    pub(crate) fn matches_marker(&self, name: &str) -> bool {
        self.markers.iter().any(|m| match m.strip_prefix('*') {
            Some(suffix) => name.ends_with(suffix),
            None => m == name,
        })
    }
}

fn global_rule_path(
    path: &str,
    keep_newest: u32,
    home: &Path,
    read_env: impl FnOnce(&str) -> Option<OsString>,
) -> Result<PathBuf, &'static str> {
    let full = if path.starts_with('/') {
        PathBuf::from(path)
    } else {
        let (prefix, suffix) = path.split_once('/').ok_or("expected a rooted path")?;
        if suffix.is_empty() || suffix.starts_with('/') {
            return Err("expected a path below the root");
        }
        let root = if prefix == "~" {
            home.to_path_buf()
        } else {
            let fallback = match prefix {
                "$XDG_CACHE_HOME" => ".cache",
                "$XDG_CONFIG_HOME" => ".config",
                "$XDG_DATA_HOME" => ".local/share",
                _ => return Err("expected an absolute path, ~/, or a supported XDG root"),
            };
            read_env(&prefix[1..])
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .unwrap_or_else(|| home.join(fallback))
        };
        if root.as_os_str().as_encoded_bytes().contains(&b'*') {
            return Err("the configured root contains a wildcard");
        }
        root.join(suffix)
    };

    if path.contains("**") || !full.is_absolute() {
        return Err("expected an absolute path without **");
    }
    let literal: PathBuf = full
        .components()
        .take_while(|c| !c.as_os_str().as_encoded_bytes().contains(&b'*'))
        .collect();
    if literal.components().count() <= 2
        || home.starts_with(&literal)
        || full.components().any(|c| c == Component::ParentDir)
        || (full.file_name().is_some_and(|n| n == "*") && keep_newest == 0)
    {
        return Err(
            "path targets a top-level or home directory, uses .., or ends in * without keep_newest",
        );
    }
    Ok(full)
}

/// The paths that `pattern` names: a `*` in a component matches the names of one folder level.
/// A glob never descends through a symlink.
fn expand_glob(pattern: &Path) -> Vec<PathBuf> {
    let mut found = vec![PathBuf::new()];
    let last = pattern.components().count().saturating_sub(1);
    for (i, part) in pattern.components().enumerate() {
        let name = part.as_os_str();
        if !name.as_encoded_bytes().contains(&b'*') {
            found.iter_mut().for_each(|p| p.push(name));
            if i != last {
                found.retain(|p| std::fs::symlink_metadata(p).is_ok_and(|meta| meta.is_dir()));
            }
            continue;
        }
        let part = name.to_string_lossy();
        found = found
            .iter()
            .filter_map(|dir| std::fs::read_dir(dir).ok())
            .flatten()
            .filter_map(Result::ok)
            .filter(|e| wildcard(&part, &e.file_name().to_string_lossy()))
            // DirEntry::file_type does not follow a symlink.
            .filter(|e| i == last || e.file_type().is_ok_and(|t| t.is_dir()))
            .map(|e| e.path())
            .collect();
        found.sort();
    }
    found
}

/// True when `name` matches `pattern`, where `*` matches any run of characters.
fn wildcard(pattern: &str, name: &str) -> bool {
    let mut parts = pattern.split('*');
    let first = parts.next().unwrap_or_default();
    let Some(mut rest) = name.strip_prefix(first) else {
        return false;
    };
    let mut parts: Vec<&str> = parts.collect();
    let last = parts.pop().unwrap_or_default();
    for part in parts {
        match rest.find(part) {
            Some(at) => rest = &rest[at + part.len()..],
            None => return false,
        }
    }
    rest.len() >= last.len() && rest.ends_with(last)
}

#[derive(Deserialize, Serialize)]
pub struct RuleFile {
    pub rule: Vec<Rule>,
}

/// The built-in catalog: one file of `src/rules` for each ecosystem, in name order.
const BUILTIN_FILES: &[(&str, &str)] = &[
    ("ai.toml", include_str!("rules/ai.toml")),
    ("apple.toml", include_str!("rules/apple.toml")),
    ("brew.toml", include_str!("rules/brew.toml")),
    ("cache.toml", include_str!("rules/cache.toml")),
    ("cloud.toml", include_str!("rules/cloud.toml")),
    ("containers.toml", include_str!("rules/containers.toml")),
    ("editors.toml", include_str!("rules/editors.toml")),
    ("git.toml", include_str!("rules/git.toml")),
    ("go.toml", include_str!("rules/go.toml")),
    ("js.toml", include_str!("rules/js.toml")),
    ("jvm.toml", include_str!("rules/jvm.toml")),
    ("python.toml", include_str!("rules/python.toml")),
    ("ruby.toml", include_str!("rules/ruby.toml")),
    ("rust.toml", include_str!("rules/rust.toml")),
    ("system.toml", include_str!("rules/system.toml")),
];

pub fn builtin_rules() -> Vec<Rule> {
    catalog(BUILTIN_FILES).expect("the built-in rule files are valid")
}

/// The rules of `files`, each a name and its TOML text, in order. A rule id that two files
/// define fails with both file names.
fn catalog(files: &[(&str, &str)]) -> Result<Vec<Rule>, Error> {
    let mut rules: Vec<(Rule, &str)> = Vec::new();
    for (name, text) in files {
        let file: RuleFile = toml::from_str(text).map_err(|e| Error::parse(Path::new(name), e))?;
        for rule in file.rule {
            if let Some((_, other)) = rules.iter().find(|(r, _)| r.id == rule.id) {
                return Err(Error::Other(format!(
                    "the rule {:?} is in both {other} and {name}",
                    rule.id
                )));
            }
            rules.push((rule, name));
        }
    }
    Ok(rules.into_iter().map(|(rule, _)| rule).collect())
}

/// Built-in rules, then the rules of the packages in `config.packages`, then the rule files of
/// `config.files`, then every `*.toml` file in `rules_dir` (sorted by name). A rule of
/// `rules_dir` with the id of an earlier rule replaces it. Rules switched off in the file,
/// listed in `config.disabled`, or from a package or an external file and not in
/// `config.approved` are dropped.
pub fn load_rules(rules_dir: &Path, config: &RulesConfig) -> Result<Vec<Rule>, Error> {
    let mut rules = all_rules(rules_dir, config)?;
    rules.retain(|r| r.is_on(&config.disabled));
    Ok(rules)
}

/// Like [`load_rules`], but keeps the rules that are switched off.
pub fn all_rules(rules_dir: &Path, config: &RulesConfig) -> Result<Vec<Rule>, Error> {
    Ok(sourced_rules(rules_dir, config)?
        .into_iter()
        .map(|s| s.rule)
        .collect())
}

/// The file name prefix of a rule that an AI client proposed through the MCP server.
pub const PROPOSED_PREFIX: &str = "proposed-";

/// The manifest file of a rule package folder.
pub const PACKAGE_MANIFEST: &str = "dclean-package.toml";

/// The only `schema` of [`PACKAGE_MANIFEST`] that this dclean reads.
const PACKAGE_SCHEMA: u32 = 1;

/// Where a rule comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum RuleOrigin {
    /// Built into dclean, not changed by a file in `rules.d`.
    Builtin,
    /// A file in `rules.d` replaces a built-in rule or a package rule with the same id.
    Override,
    /// A file in `rules.d` adds the rule.
    Custom,
    /// A `proposed-*.toml` file in `rules.d`, written by the MCP server.
    Proposed,
    /// A rule package folder of `[rules] packages`.
    Package,
    /// A standalone rule file of `[rules] files`.
    External,
}

/// A rule with its origin and its file: the name of a file in `rules.d`, or
/// `<name>@<version>/<file>` for a package rule.
#[derive(Debug, Clone)]
pub struct SourcedRule {
    pub rule: Rule,
    pub origin: RuleOrigin,
    pub file: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PackageManifest {
    schema: u32,
    name: String,
    version: String,
    #[allow(
        dead_code,
        reason = "the manifest requires it; dclean does not show it yet"
    )]
    author: String,
}

/// Like [`all_rules`], with the origin of each rule. A file in `rules.d` that is read later
/// (by name) replaces a rule with the same id.
pub fn sourced_rules(rules_dir: &Path, config: &RulesConfig) -> Result<Vec<SourcedRule>, Error> {
    let mut rules: Vec<SourcedRule> = builtin_rules()
        .into_iter()
        .map(|rule| SourcedRule {
            rule,
            origin: RuleOrigin::Builtin,
            file: None,
        })
        .collect();
    for folder in &config.packages {
        let package = package_rules(&crate::expand_home(folder), &rules, &config.approved)?;
        rules.extend(package);
    }
    for file in &config.files {
        let external = external_rules(&crate::expand_home(file), &rules, &config.approved)?;
        rules.extend(external);
    }
    let shipped = rules.len();
    for file in rule_files(rules_dir)? {
        let name = file
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        for rule in read_rule_file(&file)?.rule {
            let at = rules.iter().position(|r| r.rule.id == rule.id);
            let origin = if name.starts_with(PROPOSED_PREFIX) {
                RuleOrigin::Proposed
            } else if at.is_some_and(|i| i < shipped) {
                RuleOrigin::Override
            } else {
                RuleOrigin::Custom
            };
            let sourced = SourcedRule {
                rule,
                origin,
                file: Some(name.clone()),
            };
            match at {
                Some(i) => rules[i] = sourced,
                None => rules.push(sourced),
            }
        }
    }
    Ok(rules)
}

/// The rules of the package in `folder`. A package holds data only, so a rule with a
/// `clean_cmd` is refused, and so is a rule with the id of a rule in `earlier`. A rule is on
/// only when `approved` lists its id.
fn package_rules(
    folder: &Path,
    earlier: &[SourcedRule],
    approved: &[String],
) -> Result<Vec<SourcedRule>, Error> {
    let fail = |why: String| Error::Other(format!("rule package {}: {why}", folder.display()));
    let manifest_file = folder.join(PACKAGE_MANIFEST);
    let text = std::fs::read_to_string(&manifest_file).map_err(|e| Error::io(&manifest_file, e))?;
    let manifest: PackageManifest =
        toml::from_str(&text).map_err(|e| Error::parse(&manifest_file, e))?;
    if manifest.schema != PACKAGE_SCHEMA {
        return Err(fail(format!(
            "schema {} is not supported; this dclean reads schema {PACKAGE_SCHEMA}",
            manifest.schema
        )));
    }
    let mut rules: Vec<SourcedRule> = Vec::new();
    for file in rule_files(folder)? {
        let name = file
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        if name == PACKAGE_MANIFEST {
            continue;
        }
        let label = format!("{}@{}/{name}", manifest.name, manifest.version);
        for rule in read_rule_file(&file)?.rule {
            let shared = shared_rule(rule, &label, RuleOrigin::Package, earlier, &rules, approved)
                .map_err(|why| fail(format!("{name}: {why}")))?;
            rules.push(shared);
        }
    }
    Ok(rules)
}

/// The rules of the standalone rule file `file` of `[rules] files`, with the checks of a
/// package rule.
fn external_rules(
    file: &Path,
    earlier: &[SourcedRule],
    approved: &[String],
) -> Result<Vec<SourcedRule>, Error> {
    let label = file.display().to_string();
    let mut rules: Vec<SourcedRule> = Vec::new();
    for rule in read_rule_file(file)?.rule {
        let shared = shared_rule(
            rule,
            &label,
            RuleOrigin::External,
            earlier,
            &rules,
            approved,
        )
        .map_err(|why| Error::Other(format!("rule file {label}: {why}")))?;
        rules.push(shared);
    }
    Ok(rules)
}

/// A rule of a shared source, a package or an external file: it must be valid, hold data only
/// (no `clean_cmd`), and have an id that no rule of `earlier` or `loaded` has. It is on only
/// when `approved` lists its id.
fn shared_rule(
    mut rule: Rule,
    file: &str,
    origin: RuleOrigin,
    earlier: &[SourcedRule],
    loaded: &[SourcedRule],
    approved: &[String],
) -> Result<SourcedRule, String> {
    rule.validate().map_err(|e| e.to_string())?;
    if rule.clean_cmd.is_some() {
        return Err(format!(
            "rule {:?} has a clean_cmd, and a shared rule holds data only",
            rule.id
        ));
    }
    if let Some(other) = earlier.iter().chain(loaded).find(|r| r.rule.id == rule.id) {
        let from = other.file.as_deref().unwrap_or("the built-in rules");
        return Err(format!(
            "rule {:?} has the id of a rule from {from}",
            rule.id
        ));
    }
    rule.enabled = rule.enabled && approved.contains(&rule.id);
    Ok(SourcedRule {
        rule,
        origin,
        file: Some(file.to_string()),
    })
}

/// The `*.toml` files of `rules_dir`, sorted by name. A missing folder has none.
pub(crate) fn rule_files(rules_dir: &Path) -> Result<Vec<PathBuf>, Error> {
    let mut files: Vec<PathBuf> = match std::fs::read_dir(rules_dir) {
        Ok(entries) => entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "toml"))
            .collect(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(Error::io(rules_dir, e)),
    };
    files.sort();
    Ok(files)
}

pub(crate) fn read_rule_file(file: &Path) -> Result<RuleFile, Error> {
    let text = std::fs::read_to_string(file).map_err(|e| Error::io(file, e))?;
    toml::from_str(&text).map_err(|e| Error::parse(file, e))
}

#[derive(Debug, Clone, Copy)]
pub struct Match<'r> {
    pub node: u32,
    pub rule: &'r Rule,
    /// The sibling entry that matched a marker of the rule.
    pub marker: u32,
}

/// Finds artifact directories in `tree`. Does not report matches nested inside another match.
pub fn find_artifacts<'r>(tree: &Tree, rules: &'r [Rule]) -> Vec<Match<'r>> {
    let mut found = Vec::new();
    let mut i = 1;
    while i < tree.nodes.len() {
        let node = &tree.nodes[i];
        let named = || {
            rules.iter().find_map(|r| {
                if !r.dirs.iter().any(|d| **d == *node.name) {
                    return None;
                }
                tree.children(node.parent)
                    .find(|&s| r.matches_marker(&tree.nodes[s as usize].name))
                    .map(|marker| (r, marker))
            })
        };
        // A tag is only a hint, so a named rule wins over it.
        let tagged = || {
            let rule = rules.iter().find(|r| r.id == CACHEDIR_TAG_RULE)?;
            let tag = tree
                .children(i as u32)
                .find(|&c| &*tree.nodes[c as usize].name == "CACHEDIR.TAG")?;
            Some((rule, tag))
        };
        let matched = (node.is_dir && node.parent != NO_PARENT)
            .then(|| named().or_else(|| node.cache_tag.then(tagged).flatten()))
            .flatten();
        match matched {
            Some((rule, marker)) => {
                found.push(Match {
                    node: i as u32,
                    rule,
                    marker,
                });
                i += node.descendants as usize + 1;
            }
            None => i += 1,
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::worktree::{ORPHAN_RULE, PRUNABLE_RULE};
    use std::fs;

    fn cache_rule(path: &Path, keep_newest: u32) -> Rule {
        Rule {
            paths: vec![format!("{}", path.display())],
            keep_newest,
            ..builtin_rules()
                .into_iter()
                .find(|r| r.id == "npm-cache")
                .unwrap()
        }
    }

    #[test]
    fn global_rule_paths_match_one_level_and_skip_symlinks() {
        let dir = std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("dclean-glob-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        for project in ["a", "b", "c"] {
            fs::create_dir_all(dir.join(format!("tmp/{project}"))).unwrap();
        }
        fs::create_dir_all(dir.join("tmp/a/logs")).unwrap();
        fs::create_dir_all(dir.join("tmp/b/logs")).unwrap();
        fs::create_dir_all(dir.join("elsewhere/logs")).unwrap();
        fs::write(dir.join("elsewhere/idea.log"), b"log").unwrap();
        std::os::unix::fs::symlink(dir.join("elsewhere"), dir.join("tmp/link")).unwrap();

        let found: Vec<PathBuf> = cache_rule(&dir.join("tmp/*/logs"), 0)
            .global_paths()
            .collect();
        assert_eq!(
            cache_rule(&dir.join("tmp/link/logs"), 0)
                .global_paths()
                .count(),
            0
        );
        assert_eq!(
            cache_rule(&dir.join("tmp/link/*.log"), 0)
                .global_paths()
                .count(),
            0
        );
        fs::remove_dir_all(&dir).unwrap();

        let mut found: Vec<String> = found
            .iter()
            .map(|p| p.strip_prefix(&dir).unwrap().display().to_string())
            .collect();
        found.sort();
        assert_eq!(found, ["tmp/a/logs", "tmp/b/logs"]);
        assert!(wildcard(".aider.tags.cache.v*", ".aider.tags.cache.v4"));
        assert!(wildcard("*.log", "a.log") && !wildcard("*.log", "a.log.gz"));
        assert!(!wildcard("ab*b", "ab"));
    }

    #[test]
    fn global_rule_paths_keep_newest_matches() {
        let dir = std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("dclean-keep-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let now = SystemTime::now();
        for (name, days_ago) in [("1.0", 30u64), ("1.2", 1), ("1.1", 10)] {
            let file = fs::File::create(dir.join(name)).unwrap();
            file.set_modified(now - std::time::Duration::from_secs(days_ago * 86_400))
                .unwrap();
        }

        let found: Vec<PathBuf> = cache_rule(&dir.join("*"), 1).global_paths().collect();
        let all = cache_rule(&dir.join("*.*"), 0).global_paths().count();
        fs::remove_dir_all(&dir).unwrap();

        let mut names: Vec<_> = found.iter().map(|p| p.file_name().unwrap()).collect();
        names.sort();
        assert_eq!(names, ["1.0", "1.1"], "the newest version 1.2 stays");
        assert_eq!(all, 3);
    }

    #[test]
    fn global_rule_paths_resolve_xdg_and_reject_unsafe_patterns() {
        let home = Path::new("/home/developer");
        for (root, fallback) in [
            ("XDG_CACHE_HOME", ".cache"),
            ("XDG_CONFIG_HOME", ".config"),
            ("XDG_DATA_HOME", ".local/share"),
        ] {
            let path = format!("${root}/app*/cache");
            let resolve = |value| {
                global_rule_path(&path, 0, home, |name| {
                    assert_eq!(name, root);
                    value
                })
            };
            assert_eq!(
                resolve(Some("/mnt/ide-data".into())).unwrap(),
                Path::new("/mnt/ide-data/app*/cache")
            );
            for value in [None, Some("relative".into()), Some("".into())] {
                assert_eq!(
                    resolve(value).unwrap(),
                    home.join(fallback).join("app*/cache")
                );
            }
            assert!(resolve(Some("/mnt/*/data".into())).is_err());
            assert!(resolve(Some("/mnt/../data".into())).is_err());
        }
        for path in [
            "$UNKNOWN/cache",
            "$XDG_CACHE_HOME",
            "$XDG_CACHE_HOME//absolute",
            "$XDG_CACHE_HOME/../cache",
            "~/app/**/cache",
            "~/app/*",
            "/",
            "/home",
        ] {
            assert!(global_rule_path(path, 0, home, |_| None).is_err(), "{path}");
        }
    }

    #[test]
    fn builtin_ide_rules() {
        let dir = std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("dclean-ide-rules-{}", std::process::id()));
        let matches = [
            (
                "jetbrains",
                "Library/Logs/JetBrains/IntelliJIdea2026.1/idea.log",
            ),
            (
                "jetbrains",
                ".cache/JetBrains/WebStorm2026.1/log/idea.log.1",
            ),
            (
                "android-studio-logs",
                "Library/Logs/Google/AndroidStudioPreview2026.1/idea.log",
            ),
            (
                "android-studio-logs",
                ".cache/Google/AndroidStudio2026.1/log/idea.log",
            ),
            (
                "vscode-cache",
                "Library/Application Support/Code - Insiders/CachedData",
            ),
            ("vscode-cache", ".config/Code - Insiders/Code Cache"),
            ("zed-cache", "Library/Application Support/Zed/languages"),
            ("zed-cache", ".local/share/zed/languages"),
            ("zed-cache", ".var/app/dev.zed.Zed/data/zed/languages"),
            ("neovim-plugins", ".cache/nvim"),
        ];
        for (_, path) in matches {
            fs::create_dir_all(dir.join(path)).unwrap();
        }
        for path in [
            "Library/Caches/JetBrains/IntelliJIdea2026.1/LocalHistory",
            ".cache/JetBrains/WebStorm2026.1/LocalHistory",
            ".cache/Google/AndroidStudio2026.1/LocalHistory",
            ".android/avd",
            ".config/Code - Insiders/User/workspaceStorage",
            "Library/Application Support/Code - Insiders/User/profiles",
            "Library/Application Support/Zed/db",
            ".local/state/nvim/undo",
        ] {
            fs::create_dir_all(dir.join(path)).unwrap();
        }

        let mut rules = builtin_rules();
        for id in [
            "jetbrains",
            "android-studio-logs",
            "vscode-cache",
            "zed-cache",
            "neovim-plugins",
        ] {
            let rule = rules.iter_mut().find(|r| r.id == id).unwrap();
            for path in &mut rule.paths {
                *path = global_rule_path(path, rule.keep_newest, &dir, |_| None)
                    .unwrap()
                    .display()
                    .to_string();
            }
            let mut found: Vec<_> = rule.global_paths().collect();
            found.sort();
            let mut expected: Vec<_> = matches
                .iter()
                .filter(|(rule_id, _)| *rule_id == id)
                .map(|(_, path)| dir.join(path))
                .collect();
            expected.sort();
            assert_eq!(found, expected, "{}", rule.id);
        }
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn builtin_rules_validate_and_ai_rules_skip_user_data() {
        let rules = builtin_rules();
        for rule in rules
            .iter()
            .filter(|r| !r.dirs.is_empty() || !r.paths.is_empty())
        {
            rule.validate().unwrap();
        }
        // The folders and files of AI tools that hold sessions, memory, settings, or credentials.
        let user_data = [
            "/.claude",
            "/.claude/projects",
            "/.claude/jobs",
            "/.claude/plugins",
            "/.claude/agent-memory",
            "/.claude/daemon",
            "/.claude/file-history",
            "/.claude.json",
            "/.codex",
            "/.codex/sessions",
            "/.codex/auth.json",
            "/.codex/config.toml",
            "/state.vscdb",
            "/.gemini",
            "/chats",
            "/.mcp-auth",
            "/cascade",
            "/memories",
            "/storage",
            "/tasks",
            "/session-state",
            "/Application Support/Claude",
        ];
        for rule in rules.iter().filter(|r| r.ecosystem == "ai") {
            for path in &rule.paths {
                assert!(
                    !user_data.iter().any(|d| path.ends_with(d)),
                    "{} names user data: {path}",
                    rule.id
                );
            }
        }
    }

    #[test]
    fn builtin_rules_parse() {
        let rules = builtin_rules();
        assert!(rules.iter().any(|r| r.id == "cargo"));
        assert!(rules.iter().all(|r| {
            (!r.dirs.is_empty()
                || !r.paths.is_empty()
                || [CACHEDIR_TAG_RULE, PRUNABLE_RULE, ORPHAN_RULE].contains(&r.id.as_str()))
                && !r.ecosystem.is_empty()
                && !r.restore.is_empty()
        }));
    }

    #[test]
    fn research_rules_from_unconfirmed_rows_are_off() {
        let rules = builtin_rules();
        let mut ids: Vec<&str> = rules.iter().map(|r| r.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), rules.len(), "rule ids are unique");

        // Each rule after a "# unconfirmed:" comment ships switched off.
        let mut unconfirmed = 0;
        for (n, line, text) in BUILTIN_FILES
            .iter()
            .flat_map(|(_, text)| text.lines().enumerate().map(move |(n, l)| (n, l, *text)))
        {
            if !line.starts_with("# unconfirmed: https://") {
                continue;
            }
            let id = text
                .lines()
                .skip(n)
                .find_map(|l| l.strip_prefix("id = \""))
                .and_then(|l| l.strip_suffix('"'))
                .unwrap();
            let rule = rules.iter().find(|r| r.id == id).unwrap();
            assert!(!rule.enabled, "{id} comes from an unconfirmed row");
            unconfirmed += 1;
        }
        assert!(unconfirmed >= 60, "found {unconfirmed} unconfirmed rules");
        // Rules from confirmed rows stay on.
        for id in [
            "deno-cache",
            "ccache",
            "conda-pkgs",
            "pre-commit",
            "ghcup-cache",
            "nix-store",
        ] {
            assert!(rules.iter().any(|r| r.id == id && r.enabled), "{id}");
        }
    }

    #[test]
    fn cachedir_tag_folder_without_rule_is_a_candidate() {
        let dir = std::env::temp_dir().join(format!("dclean-tagrule-{}", std::process::id()));
        let mut tag = crate::tree::CACHEDIR_SIGNATURE.to_vec();
        tag.push(b'\n');
        // A tagged folder that no rule names, and a Cargo target that also has a tag.
        fs::create_dir_all(dir.join("tool/cache/blobs")).unwrap();
        fs::write(dir.join("tool/cache/CACHEDIR.TAG"), &tag).unwrap();
        fs::create_dir_all(dir.join("crate/target")).unwrap();
        fs::write(dir.join("crate/Cargo.toml"), "").unwrap();
        fs::write(dir.join("crate/target/CACHEDIR.TAG"), &tag).unwrap();

        let tree = crate::scan(&dir).unwrap();
        fs::remove_dir_all(&dir).unwrap();

        let rules = builtin_rules();
        let found = find_artifacts(&tree, &rules);
        let rule_of = |end: &str| {
            found
                .iter()
                .find(|m| tree.path(m.node).ends_with(end))
                .map(|m| m.rule.id.as_str())
        };
        assert_eq!(rule_of("tool/cache"), Some(CACHEDIR_TAG_RULE));
        assert_eq!(rule_of("crate/target"), Some("cargo"));
        let tag_rule = rules.iter().find(|r| r.id == CACHEDIR_TAG_RULE).unwrap();
        assert_eq!(tag_rule.name, "Tagged cache, no rule");

        // Switched off, the tag rule finds nothing.
        let without: Vec<Rule> = rules
            .into_iter()
            .filter(|r| r.id != CACHEDIR_TAG_RULE)
            .collect();
        let found = find_artifacts(&tree, &without);
        assert!(
            !found
                .iter()
                .any(|m| tree.path(m.node).ends_with("tool/cache"))
        );
    }

    #[test]
    fn user_rules_override_add_and_disable() {
        let dir = std::env::temp_dir().join(format!("dclean-rulesd-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("team.toml"),
            r#"
[[rule]]
id = "cargo"
name = "Rust (team)"
safety = "caution"
markers = ["Cargo.toml"]
dirs = ["target"]

[[rule]]
id = "bazel"
name = "Bazel"
safety = "safe"
markers = ["WORKSPACE"]
dirs = ["bazel-out"]

[[rule]]
id = "proposed"
name = "Proposed by AI"
safety = "safe"
markers = ["x"]
dirs = ["y"]
enabled = false
"#,
        )
        .unwrap();
        let rules = load_rules(
            &dir,
            &RulesConfig {
                disabled: vec!["node".into()],
                ..RulesConfig::default()
            },
        )
        .unwrap();
        fs::remove_dir_all(&dir).unwrap();

        let cargo = rules.iter().find(|r| r.id == "cargo").unwrap();
        assert_eq!(cargo.safety, Safety::Caution);
        assert!(rules.iter().any(|r| r.id == "bazel"));
        assert!(!rules.iter().any(|r| r.id == "proposed"));
        assert!(!rules.iter().any(|r| r.id == "node"));
    }

    const BAZEL: &str = "[[rule]]\nid = \"bazel\"\nname = \"Bazel\"\nsafety = \"safe\"\nmarkers = [\"WORKSPACE\"]\ndirs = [\"bazel-out\"]\n";

    /// A package folder in a fresh temp folder, with `manifest` and `bazel.toml` holding `rules`.
    fn package(name: &str, manifest: &str, rules: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("dclean-package-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        if !manifest.is_empty() {
            fs::write(dir.join(PACKAGE_MANIFEST), manifest).unwrap();
        }
        fs::write(dir.join("bazel.toml"), rules).unwrap();
        dir
    }

    fn manifest(version: &str) -> String {
        format!("schema = 1\nname = \"team\"\nversion = \"{version}\"\nauthor = \"Ops\"\n")
    }

    fn with_packages(folders: &[&Path], approved: &[&str]) -> RulesConfig {
        RulesConfig {
            packages: folders.iter().map(|f| f.display().to_string()).collect(),
            approved: approved.iter().map(|a| (*a).into()).collect(),
            ..RulesConfig::default()
        }
    }

    fn load_error(config: &RulesConfig) -> String {
        let empty = std::env::temp_dir().join("dclean-package-no-rules-d");
        sourced_rules(&empty, config).unwrap_err().to_string()
    }

    #[test]
    fn package_rules_load_off_until_approved_and_rules_d_overrides_them() {
        let pkg = package("valid", &manifest("1.0.0"), BAZEL);
        let rules_d = pkg.join("rules.d-user");
        let none = std::env::temp_dir().join("dclean-package-no-rules-d");

        let off = sourced_rules(&none, &with_packages(&[&pkg], &[])).unwrap();
        let bazel = off.iter().find(|r| r.rule.id == "bazel").unwrap();
        assert_eq!(bazel.origin, RuleOrigin::Package);
        assert_eq!(bazel.file.as_deref(), Some("team@1.0.0/bazel.toml"));
        assert!(!bazel.rule.enabled);

        let on = load_rules(&none, &with_packages(&[&pkg], &["bazel"])).unwrap();
        assert!(on.iter().any(|r| r.id == "bazel"));

        fs::write(pkg.join(PACKAGE_MANIFEST), manifest("2.0.0")).unwrap();
        let updated = sourced_rules(&none, &with_packages(&[&pkg], &["bazel"])).unwrap();
        let bazel = updated.iter().find(|r| r.rule.id == "bazel").unwrap();
        assert_eq!(bazel.file.as_deref(), Some("team@2.0.0/bazel.toml"));
        assert!(bazel.rule.enabled);

        fs::create_dir_all(&rules_d).unwrap();
        fs::write(rules_d.join("bazel.toml"), BAZEL.replace("Bazel", "Mine")).unwrap();
        let user = sourced_rules(&rules_d, &with_packages(&[&pkg], &[])).unwrap();
        fs::remove_dir_all(&pkg).unwrap();
        let bazel = user.iter().find(|r| r.rule.id == "bazel").unwrap();
        assert_eq!(bazel.origin, RuleOrigin::Override);
        assert_eq!(bazel.rule.name, "Mine");
    }

    #[test]
    fn package_without_or_with_a_bad_manifest_fails_the_load() {
        let missing = package("missing", "", BAZEL);
        let malformed = package("malformed", "schema = 1\nname = \"team\"\n", BAZEL);
        let future = package(
            "future",
            &manifest("1.0.0").replace("schema = 1", "schema = 2"),
            BAZEL,
        );

        let errors = [&missing, &malformed, &future].map(|p| load_error(&with_packages(&[p], &[])));
        for p in [&missing, &malformed, &future] {
            fs::remove_dir_all(p).unwrap();
        }
        assert!(
            errors[0].contains(&missing.join(PACKAGE_MANIFEST).display().to_string()),
            "{}",
            errors[0]
        );
        assert!(
            errors[1].contains(&malformed.join(PACKAGE_MANIFEST).display().to_string()),
            "{}",
            errors[1]
        );
        assert!(errors[1].contains("version"), "{}", errors[1]);
        assert!(
            errors[2].contains(&future.display().to_string()),
            "{}",
            errors[2]
        );
        assert!(
            errors[2].contains("schema 2 is not supported"),
            "{}",
            errors[2]
        );
    }

    #[test]
    fn package_rule_with_a_clean_cmd_or_a_taken_id_fails_the_load() {
        let command = package(
            "command",
            &manifest("1.0.0"),
            &format!("{BAZEL}clean_cmd = \"rm -rf bazel-out\"\n"),
        );
        let builtin = package(
            "builtin",
            &manifest("1.0.0"),
            &BAZEL.replace("\"bazel\"", "\"cargo\""),
        );
        let first = package("first", &manifest("1.0.0"), BAZEL);
        let second = package("second", &manifest("1.0.0"), BAZEL);

        let command_error = load_error(&with_packages(&[&command], &[]));
        let builtin_error = load_error(&with_packages(&[&builtin], &[]));
        let twice_error = load_error(&with_packages(&[&first, &second], &[]));
        for p in [&command, &builtin, &first, &second] {
            fs::remove_dir_all(p).unwrap();
        }
        assert!(
            command_error.contains(&command.display().to_string()),
            "{command_error}"
        );
        assert!(command_error.contains("clean_cmd"), "{command_error}");
        assert!(
            builtin_error.contains("the built-in rules"),
            "{builtin_error}"
        );
        assert!(
            twice_error.contains(&second.display().to_string()),
            "{twice_error}"
        );
        assert!(
            twice_error.contains("team@1.0.0/bazel.toml"),
            "{twice_error}"
        );
    }

    #[test]
    fn builtin_rules_document_their_command_and_restore() {
        for rule in builtin_rules() {
            assert!(
                !rule.restore.trim().is_empty(),
                "{} has no restore",
                rule.id
            );
            if rule.clean_cmd.is_some() {
                assert!(
                    rule.docs_url.is_some(),
                    "{} has a clean_cmd without docs_url",
                    rule.id
                );
            }
        }
    }

    #[test]
    fn builtin_rules_validate_refuses_a_docs_url_without_https() {
        let rule = Rule {
            docs_url: Some("http://example.com/clean".into()),
            ..builtin_rules()
                .into_iter()
                .find(|r| r.id == "cargo")
                .unwrap()
        };
        assert!(
            rule.validate()
                .unwrap_err()
                .to_string()
                .contains("docs_url")
        );
    }

    #[test]
    fn builtin_catalog_files_hold_the_rules_of_their_ecosystem() {
        for (name, text) in BUILTIN_FILES {
            let ecosystem = name.strip_suffix(".toml").unwrap();
            let file: RuleFile = toml::from_str(text).unwrap();
            assert!(!file.rule.is_empty(), "{name} is empty");
            for rule in file.rule {
                assert_eq!(rule.ecosystem, ecosystem, "{} in {name}", rule.id);
            }
        }
        assert!(BUILTIN_FILES.is_sorted_by_key(|(name, _)| *name));
    }

    #[test]
    fn builtin_catalog_project_rules_never_share_a_dir_and_a_marker() {
        let project: Vec<Rule> = builtin_rules()
            .into_iter()
            .filter(Rule::is_project_rule)
            .collect();
        for (i, a) in project.iter().enumerate() {
            for b in &project[i + 1..] {
                let dir = a.dirs.iter().find(|d| b.dirs.contains(d));
                let marker = a.markers.iter().find(|m| b.markers.contains(m));
                assert!(
                    dir.is_none() || marker.is_none(),
                    "{} and {} share {dir:?} and {marker:?}",
                    a.id,
                    b.id
                );
            }
        }
    }

    #[test]
    fn builtin_catalog_refuses_a_duplicate_id_across_files() {
        let error = catalog(&[("a.toml", BAZEL), ("b.toml", BAZEL)])
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("a.toml") && error.contains("b.toml"),
            "{error}"
        );
    }

    fn external_config(files: &[&Path], approved: &[&str]) -> RulesConfig {
        RulesConfig {
            files: files.iter().map(|f| f.display().to_string()).collect(),
            approved: approved.iter().map(|a| (*a).into()).collect(),
            ..RulesConfig::default()
        }
    }

    #[test]
    fn external_files_load_off_until_approved_and_rules_d_overrides_them() {
        let dir = package("external", &manifest("1.0.0"), BAZEL);
        let file = dir.join("bazel.toml");
        let none = std::env::temp_dir().join("dclean-package-no-rules-d");

        let off = sourced_rules(&none, &external_config(&[&file], &[])).unwrap();
        let bazel = off.iter().find(|r| r.rule.id == "bazel").unwrap();
        assert_eq!(bazel.origin, RuleOrigin::External);
        assert_eq!(
            bazel.file.as_deref(),
            Some(file.display().to_string().as_str())
        );
        assert!(!bazel.rule.enabled);
        let on = load_rules(&none, &external_config(&[&file], &["bazel"])).unwrap();
        assert!(on.iter().any(|r| r.id == "bazel"));
        let removed = sourced_rules(&none, &external_config(&[], &["bazel"])).unwrap();
        assert!(!removed.iter().any(|r| r.rule.id == "bazel"));

        let rules_d = dir.join("rules.d-user");
        fs::create_dir_all(&rules_d).unwrap();
        fs::write(rules_d.join("bazel.toml"), BAZEL.replace("Bazel", "Mine")).unwrap();
        let user = sourced_rules(&rules_d, &external_config(&[&file], &[])).unwrap();
        fs::remove_dir_all(&dir).unwrap();
        let bazel = user.iter().find(|r| r.rule.id == "bazel").unwrap();
        assert_eq!(
            (bazel.origin, bazel.rule.name.as_str()),
            (RuleOrigin::Override, "Mine")
        );
    }

    #[test]
    fn external_file_errors_name_the_file_and_the_conflict() {
        let dir = package("external-bad", &manifest("1.0.0"), BAZEL);
        let file = dir.join("bazel.toml");
        let bad = dir.join("bad");
        fs::create_dir_all(&bad).unwrap();
        let broken = bad.join("broken.toml");
        fs::write(&broken, "[[rule]\nid = ").unwrap();
        let command = bad.join("command.toml");
        fs::write(
            &command,
            format!("{BAZEL}clean_cmd = \"rm -rf bazel-out\"\n").replace("\"bazel\"", "\"cmd\""),
        )
        .unwrap();
        let missing = dir.join("missing.toml");

        let errors: Vec<String> = [
            external_config(&[&missing], &[]),
            external_config(&[&broken], &[]),
            external_config(&[&command], &[]),
            external_config(&[&file, &file], &[]),
            RulesConfig {
                packages: vec![dir.display().to_string()],
                ..external_config(&[&file], &[])
            },
        ]
        .iter()
        .map(load_error)
        .collect();
        fs::remove_dir_all(&dir).unwrap();

        assert!(
            errors[0].contains(&missing.display().to_string()),
            "{}",
            errors[0]
        );
        assert!(
            errors[1].contains(&broken.display().to_string()),
            "{}",
            errors[1]
        );
        assert!(errors[2].contains("clean_cmd"), "{}", errors[2]);
        let both =
            |e: &str, other: &str| e.contains(&file.display().to_string()) && e.contains(other);
        assert!(
            both(&errors[3], &file.display().to_string()),
            "{}",
            errors[3]
        );
        assert!(both(&errors[4], "team@1.0.0/bazel.toml"), "{}", errors[4]);
    }

    #[test]
    fn all_rules_keeps_rules_switched_off() {
        let dir = std::env::temp_dir().join(format!("dclean-allrules-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("p.toml"),
            "[[rule]]\nid = \"p\"\nname = \"P\"\nsafety = \"safe\"\nmarkers = [\"x\"]\ndirs = [\"y\"]\nenabled = false\n",
        )
        .unwrap();
        let rules = all_rules(&dir, &RulesConfig::default()).unwrap();
        fs::remove_dir_all(&dir).unwrap();
        assert!(rules.iter().any(|r| r.id == "p" && !r.enabled));
    }

    #[test]
    fn finds_artifacts_next_to_markers_only() {
        let dir = std::env::temp_dir().join(format!("dclean-rules-{}", std::process::id()));
        fs::create_dir_all(dir.join("app/node_modules/dep/node_modules")).unwrap();
        fs::write(dir.join("app/package.json"), "{}").unwrap();
        fs::create_dir_all(dir.join("notes/target")).unwrap(); // no Cargo.toml: not an artifact

        let tree = crate::scan(&dir).unwrap();
        fs::remove_dir_all(&dir).unwrap();

        let rules = builtin_rules();
        let found = find_artifacts(&tree, &rules);
        assert_eq!(found.len(), 1, "nested node_modules is not reported twice");
        assert_eq!(found[0].rule.id, "node");
        assert_eq!(&*tree.nodes[found[0].marker as usize].name, "package.json");
        assert!(tree.path(found[0].node).ends_with("app/node_modules"));
    }
}
