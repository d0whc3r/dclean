//! Cleanup rules: which directories are regenerable caches or build artifacts.

use std::ffi::{OsStr, OsString};
use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::Error;
use crate::config::{Config, RulesConfig};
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
    /// What the other fields cannot say, shown after the text that dclean builds from them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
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
    /// Global rule paths can start with a home or XDG directory. A `*`, `?`, or `[...]` matches
    /// within one level, and a `**` component matches zero or more levels.
    #[serde(default)]
    pub paths: Vec<String>,
    pub clean_cmd: Option<String>,
    /// The official page of the tool that documents `clean_cmd`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub docs_url: Option<String>,
    /// The command of the tool that removes one item by hand, such as `limactl delete <instance>`.
    /// dclean shows it to copy and never runs it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manual_cmd: Option<String>,
    /// What "Remove one" offers: each table lists the items of one kind, such as the images of an
    /// engine, and says how to remove one. dclean lists them only when the user asks.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<crate::items::ItemTable>,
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
    /// The check of the rule against the official documentation of its tool.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disposition: Option<Disposition>,
}

/// What dclean checked for a rule: the official page that names its path or marker, the
/// platforms of that page, what was checked, what a cleanup may do, and why the rule ships off. A
/// built-in rule that is on has `source`, `platform`, `checked`, and `clean`; a built-in rule that
/// is off has `off_reason`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize, specta::Type)]
#[serde(deny_unknown_fields)]
pub struct Disposition {
    /// The official page of the tool that names the path or the marker of the rule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// The platforms that the source names the path for, for example "macOS and Linux".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub platform: Option<String>,
    /// The path or marker checked, and what the source says about it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked: Option<String>,
    /// What a cleanup may do, checked apart from the detection: the clean command and its page,
    /// the move of a regenerable folder to the trash, or why dclean only reports the folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clean: Option<String>,
    /// The official page of the tool that documents `manual_cmd`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manual: Option<String>,
    /// Why the rule ships off, for example "not verified: no official page names the path".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub off_reason: Option<String>,
}

/// The `<placeholder>` spans of a command, such as `<instance>` in `limactl delete <instance>`:
/// a `<`, then letters, digits, `_`, or `-`, then `>`.
pub(crate) fn placeholders(cmd: &str) -> impl Iterator<Item = std::ops::Range<usize>> + '_ {
    cmd.match_indices('<').filter_map(|(start, _)| {
        let len = cmd[start + 1..].find('>')?;
        let name = &cmd[start + 1..start + 1 + len];
        let ok = !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
        ok.then(|| start..start + len + 2)
    })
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
/// The most characters of a rule `description`, so a rule file cannot flood the output.
const MAX_DESCRIPTION_LEN: usize = 500;

/// The id of the built-in rule for a folder with a valid `CACHEDIR.TAG` that no other rule
/// matches.
pub const CACHEDIR_TAG_RULE: &str = "cachedir-tag";

impl Rule {
    /// Global cache folders and files of this rule on this machine, without symlinks and
    /// without the `keep_newest` newest matches of each path. A path that two patterns match, or
    /// that is inside another match, is listed once, as the outer path.
    pub fn global_paths(&self, config: &Config) -> impl Iterator<Item = PathBuf> {
        let home = crate::expand_home("~");
        let found = self.paths.iter().flat_map(|p| {
            let paths =
                match global_rule_path(p, self.keep_newest, &home, |name| std::env::var_os(name)) {
                    Ok(pattern) => expand_glob(&pattern, config),
                    Err(reason) => {
                        eprintln!("rule {:?}: skip path {p:?}: {reason}", self.id);
                        Vec::new()
                    }
                };
            let mut found: Vec<(Option<SystemTime>, PathBuf)> = paths
                .into_iter()
                .filter_map(|path| {
                    let meta = std::fs::symlink_metadata(&path).ok()?;
                    let real = dunce::canonicalize(&path).ok();
                    let allowed =
                        crate::protect::deny_reason(&path, real.as_deref(), &home).is_none();
                    (allowed && (meta.is_dir() || meta.is_file()))
                        .then(|| (meta.modified().ok(), path))
                })
                .collect();
            found.sort_by_key(|a| std::cmp::Reverse(a.0));
            found
                .into_iter()
                .skip(self.keep_newest as usize)
                .map(|(_, path)| path)
        });
        let mut found: Vec<PathBuf> = found.collect();
        // A path sorts right before the paths inside it.
        found.sort();
        let mut outer: Vec<PathBuf> = Vec::with_capacity(found.len());
        for path in found {
            if !outer.last().is_some_and(|o| path.starts_with(o)) {
                outer.push(path);
            }
        }
        outer.into_iter()
    }

    /// The absolute pattern of `path`, a path of this rule, and the entries that it names now,
    /// before the symlink and `keep_newest` filters of [`Rule::global_paths`]. `None` for a path
    /// that [`Rule::validate`] refuses.
    pub fn expand_path(&self, path: &str, config: &Config) -> Option<(PathBuf, Vec<PathBuf>)> {
        let home = crate::expand_home("~");
        let pattern =
            global_rule_path(path, self.keep_newest, &home, |name| std::env::var_os(name)).ok()?;
        let found = expand_glob(&pattern, config);
        Some((pattern, found))
    }

    /// Whether a folder of `size` bytes is big enough for this rule: at least `min_size`.
    pub fn keeps(&self, size: u64) -> bool {
        size >= self.min_size
    }

    /// True when the rule file enables the rule and `disabled` does not list it.
    pub fn is_on(&self, disabled: &[String]) -> bool {
        self.enabled && !disabled.contains(&self.id)
    }

    pub fn is_project_rule(&self) -> bool {
        !self.markers.is_empty()
    }

    /// True when dclean only reports the matches of the rule: it cleans only with its command,
    /// and it has none. The matches stay out of the cleanable totals.
    pub fn reports_only(&self) -> bool {
        self.command_only && self.clean_cmd.is_none()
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
        if self.name.chars().any(char::is_control) {
            return fail("the name holds a control character".into());
        }
        if self
            .description
            .as_ref()
            .is_some_and(|d| d.chars().count() > MAX_DESCRIPTION_LEN)
        {
            return fail(format!(
                "the description is longer than {MAX_DESCRIPTION_LEN} characters"
            ));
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
            if bare.is_empty()
                || bare.contains('/')
                || crate::protect::holds_replacement_char(OsStr::new(bare))
                || [".", ".."].contains(&bare)
            {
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
            .manual_cmd
            .as_ref()
            .is_some_and(|c| c.trim().is_empty())
        {
            return fail("the manual command is empty".into());
        }
        for table in &self.items {
            table
                .validate()
                .or_else(|why| fail(format!("items {:?}: {why}", table.name)))?;
        }
        let not_https = |url: Option<&String>| url.is_some_and(|u| !u.starts_with("https://"));
        if not_https(self.docs_url.as_ref()) {
            return fail("the docs_url is not an https:// link".into());
        }
        let disposition = self.disposition.as_ref();
        if not_https(disposition.and_then(|d| d.source.as_ref())) {
            return fail("the disposition source is not an https:// link".into());
        }
        if not_https(disposition.and_then(|d| d.manual.as_ref())) {
            return fail("the disposition manual page is not an https:// link".into());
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

/// The characters that make a path component a glob.
pub const GLOB_CHARS: [char; 3] = ['*', '?', '['];

/// The roots that a rule path can start with, and their folder in home when unset: the XDG
/// roots, and the local and roaming app data of Windows.
const XDG_ROOTS: [(&str, &str); 5] = [
    ("XDG_CACHE_HOME", ".cache"),
    ("XDG_CONFIG_HOME", ".config"),
    ("XDG_DATA_HOME", ".local/share"),
    ("LOCALAPPDATA", "AppData/Local"),
    ("APPDATA", "AppData/Roaming"),
];

fn xdg_root(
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

fn global_rule_path(
    path: &str,
    keep_newest: u32,
    home: &Path,
    read_env: impl Fn(&str) -> Option<OsString>,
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
            let (name, fallback) = prefix
                .strip_prefix('$')
                .and_then(|p| XDG_ROOTS.iter().find(|(name, _)| *name == p))
                .ok_or(
                    "expected an absolute path, ~/, or a supported root such as $XDG_CACHE_HOME",
                )?;
            xdg_root(name, fallback, home, &read_env)
        };
        if root.to_string_lossy().contains(GLOB_CHARS) {
            return Err("the configured root contains a wildcard");
        }
        root.join(suffix)
    };

    // A rooted path: on Windows a Unix path such as /var/cache names the current drive, where
    // the folder does not exist, so the path matches nothing there.
    if !full.has_root() {
        return Err("expected an absolute path");
    }
    let is_glob = |c: &Component| c.as_os_str().to_string_lossy().contains(GLOB_CHARS);
    let mut recursive = false;
    for part in full.components() {
        let name = part.as_os_str().to_string_lossy();
        if name.contains("**") {
            if name != "**" {
                return Err("** must be a whole path component, as in ~/app/**/cache");
            }
            recursive = true;
        }
        if !classes_closed(&name) {
            return Err("a [ class needs a closing ] and one character or more, as in [0-9]");
        }
    }
    let literal: PathBuf = full.components().take_while(|c| !is_glob(c)).collect();
    if literal.components().count() <= 2
        || home.starts_with(&literal)
        || full.components().any(|c| c == Component::ParentDir)
        || (full.file_name().is_some_and(|n| n == "*") && keep_newest == 0)
    {
        return Err(
            "path targets a top-level or home directory, uses .., or ends in * without keep_newest",
        );
    }
    if full.file_name().is_some_and(|n| n == "**") {
        return Err("a path cannot end in **: name the folder or file to find, as in **/cache");
    }
    let real = dunce::canonicalize(&full).ok();
    if let Some(why) = crate::protect::deny_reason(&full, real.as_deref(), home) {
        return Err(why);
    }
    if recursive
        && XDG_ROOTS
            .iter()
            .any(|(name, fallback)| xdg_root(name, fallback, home, &read_env).starts_with(&literal))
    {
        return Err(
            "** needs a start folder below the home folder or an XDG root, as in ~/.cache/app/**/cache",
        );
    }
    Ok(full)
}

/// The paths that `pattern` names. A `*`, `?`, or `[...]` matches within one component, and a
/// `**` component matches zero or more folder levels. A glob never descends through a symlink.
/// A `**` stays on the device of the folder where it starts, does not enter a folder that
/// `config` excludes, and does not descend into a match.
fn expand_glob(pattern: &Path, config: &Config) -> Vec<PathBuf> {
    let parts: Vec<&OsStr> = pattern.components().map(|c| c.as_os_str()).collect();
    let mut found = Vec::new();
    walk(PathBuf::new(), &parts, None, config, &mut found);
    found.sort();
    found
}

/// Adds to `found` the paths below `dir`, a real folder, that `parts` name. `dev` is the device
/// of the folder where the first `**` started.
// ponytail: no depth cap on `**`; the device, symlink, and exclusion checks bound the walk. Add a
// cap if a deep tree makes a preview slow.
fn walk(
    dir: PathBuf,
    parts: &[&OsStr],
    dev: Option<u64>,
    config: &Config,
    found: &mut Vec<PathBuf>,
) {
    let Some((&part, rest)) = parts.split_first() else {
        return;
    };
    let text = part.to_string_lossy();
    let entries = || std::fs::read_dir(&dir).into_iter().flatten().flatten();
    if text == "**" {
        let Some(dev) = dev.or_else(|| {
            std::fs::symlink_metadata(&dir)
                .ok()
                .map(|m| crate::fsmeta::dev(&m))
        }) else {
            return;
        };
        walk(dir.clone(), rest, Some(dev), config, found);
        for entry in entries() {
            let path = entry.path();
            // DirEntry::file_type does not follow a symlink.
            let descend = entry.file_type().is_ok_and(|t| t.is_dir())
                && std::fs::symlink_metadata(&path).is_ok_and(|m| crate::fsmeta::dev(&m) == dev)
                && !config.is_excluded(&path)
                && !found.contains(&path);
            if descend {
                walk(path, parts, Some(dev), config, found);
            }
        }
    } else if !text.contains(GLOB_CHARS) {
        let path = dir.join(part);
        match std::fs::symlink_metadata(&path) {
            Ok(_) if rest.is_empty() => found.push(path),
            Ok(meta) if meta.is_dir() => walk(path, rest, dev, config, found),
            _ => {}
        }
    } else {
        for entry in entries() {
            if !wildcard(&text, &entry.file_name().to_string_lossy()) {
                continue;
            }
            if rest.is_empty() {
                found.push(entry.path());
            } else if entry.file_type().is_ok_and(|t| t.is_dir()) {
                walk(entry.path(), rest, dev, config, found);
            }
        }
    }
}

/// True when `name` matches `pattern`: `*` matches any run of characters, `?` one character,
/// and `[...]` one character of a class.
fn wildcard(pattern: &str, name: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let n: Vec<char> = name.chars().collect();
    let (mut pi, mut ni) = (0, 0);
    // The position after the last `*`, and the name position it stands for so far.
    let mut star = None;
    while ni < n.len() {
        let step = match p.get(pi) {
            Some('*') => {
                star = Some((pi + 1, ni));
                pi += 1;
                continue;
            }
            Some('?') => Some(1),
            Some('[') => class_len(&p[pi..]).filter(|&len| in_class(&p[pi..pi + len], n[ni])),
            Some(&c) => (c == n[ni]).then_some(1),
            None => None,
        };
        match (step, star) {
            (Some(len), _) => {
                pi += len;
                ni += 1;
            }
            (None, Some((after, at))) => {
                pi = after;
                ni = at + 1;
                star = Some((after, at + 1));
            }
            (None, None) => return false,
        }
    }
    p[pi..].iter().all(|&c| c == '*')
}

/// The length of the `[...]` class at the start of `p`, or `None` without a closing `]` or
/// without a character in it.
fn class_len(p: &[char]) -> Option<usize> {
    let start = if p.get(1) == Some(&'!') { 2 } else { 1 };
    let close = p.get(start..)?.iter().position(|&c| c == ']')?;
    (close > 0).then_some(start + close + 1)
}

/// True when each `[` in `name` starts a valid class.
fn classes_closed(name: &str) -> bool {
    let p: Vec<char> = name.chars().collect();
    let mut i = 0;
    while i < p.len() {
        i += match p[i] {
            '[' => match class_len(&p[i..]) {
                Some(len) => len,
                None => return false,
            },
            _ => 1,
        };
    }
    true
}

/// True when `c` is in `class`, a whole `[...]` class with ranges such as `a-z`. A leading `!`
/// negates the class.
fn in_class(class: &[char], c: char) -> bool {
    let negate = class[1] == '!';
    let items = &class[1 + usize::from(negate)..class.len() - 1];
    let mut found = false;
    let mut i = 0;
    while i < items.len() {
        if items.get(i + 1) == Some(&'-') && i + 2 < items.len() {
            found |= (items[i]..=items[i + 2]).contains(&c);
            i += 3;
        } else {
            found |= items[i] == c;
            i += 1;
        }
    }
    found != negate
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

    #[cfg(unix)]
    #[test]
    fn global_rule_paths_match_one_level_and_skip_symlinks() {
        let dir = dunce::canonicalize(std::env::temp_dir())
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
            .global_paths(&Config::default())
            .collect();
        assert_eq!(
            cache_rule(&dir.join("tmp/link/logs"), 0)
                .global_paths(&Config::default())
                .count(),
            0
        );
        assert_eq!(
            cache_rule(&dir.join("tmp/link/*.log"), 0)
                .global_paths(&Config::default())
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
        let dir = dunce::canonicalize(std::env::temp_dir())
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

        let found: Vec<PathBuf> = cache_rule(&dir.join("*"), 1)
            .global_paths(&Config::default())
            .collect();
        let all = cache_rule(&dir.join("*.*"), 0)
            .global_paths(&Config::default())
            .count();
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
            let resolve = |value: Option<OsString>| {
                global_rule_path(&path, 0, home, |name| {
                    assert_eq!(name, root);
                    value.clone()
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
            "~/app/*",
            "/",
            "/home",
        ] {
            assert!(global_rule_path(path, 0, home, |_| None).is_err(), "{path}");
        }
    }

    #[test]
    fn glob_patterns_validate_with_actionable_errors() {
        let home = Path::new("/home/developer");
        for path in [
            "~/ide-data/vscode-*/**/CachedData",
            "~/.cache/app/**/cache",
            "$XDG_CACHE_HOME/app/**/cache-v?",
            "/opt/tool/**/log[0-9]",
            "~/app/cache[!a-c]",
            "~/.config/*/User/cache",
        ] {
            assert!(global_rule_path(path, 0, home, |_| None).is_ok(), "{path}");
        }
        for (path, reason) in [
            ("~/app/a**/cache", "whole path component"),
            ("~/app/**", "cannot end in **"),
            ("~/app/[0-9/cache", "closing ]"),
            ("~/app/[]/cache", "closing ]"),
            ("~/app/[!]/cache", "closing ]"),
            ("~/app/../**/cache", "uses .."),
            ("~/**/cache", "home directory"),
            ("/**/cache", "top-level"),
            ("/opt/**/cache", "top-level"),
            (
                "$XDG_CACHE_HOME/**/cache",
                "below the home folder or an XDG root",
            ),
            ("~/.cache/**/cache", "below the home folder or an XDG root"),
            ("~/.local/**/cache", "below the home folder or an XDG root"),
        ] {
            let error = global_rule_path(path, 0, home, |_| None).unwrap_err();
            assert!(error.contains(reason), "{path}: {error}");
        }
        let custom = global_rule_path("~/data/**/cache", 0, home, |name| {
            (name == "XDG_DATA_HOME").then(|| "/home/developer/data".into())
        });
        assert!(custom.is_err(), "a ** below a configured XDG root");

        let rule = Rule {
            paths: vec!["~/app/[0-9/cache".into()],
            ..builtin_rules()
                .into_iter()
                .find(|r| r.id == "npm-cache")
                .unwrap()
        };
        let error = rule.validate().unwrap_err().to_string();
        assert!(
            error.contains("npm-cache") && error.contains("[0-9/cache"),
            "{error}"
        );
    }

    #[test]
    fn wildcard_matches_question_marks_and_classes() {
        assert!(wildcard("cache-v?", "cache-v4") && !wildcard("cache-v?", "cache-v10"));
        assert!(wildcard("log[0-9]", "log7") && !wildcard("log[0-9]", "logx"));
        assert!(wildcard("[!a-c]*", "dist") && !wildcard("[!a-c]*", "build"));
        assert!(wildcard("*[xz].?", "a.x.1") && !wildcard("*[xz].?", "a.y.1"));
        assert!(wildcard("[ab-]", "-") && wildcard("*", ".hidden"));
    }

    /// A temp folder for `name`, without a symlink on its way.
    fn temp_dir(name: &str) -> PathBuf {
        let dir = dunce::canonicalize(std::env::temp_dir())
            .unwrap()
            .join(format!("dclean-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn relative(dir: &Path, found: impl IntoIterator<Item = PathBuf>) -> Vec<String> {
        let mut found: Vec<String> = found
            .into_iter()
            .map(|p| p.strip_prefix(dir).unwrap().display().to_string())
            .collect();
        found.sort();
        found
    }

    #[test]
    fn recursive_glob_matches_direct_and_nested_folders() {
        let dir = temp_dir("glob-nested");
        for path in [
            "vscode-a/CachedData/inner/CachedData",
            "vscode-a/User/profiles/p1/CachedData",
            "vscode-a/User/workspaceStorage",
            "vscode-b/x/y/z/CachedData",
            "vscode-c/User",
            "other/CachedData",
        ] {
            fs::create_dir_all(dir.join(path)).unwrap();
        }
        fs::write(dir.join("vscode-c/User/CachedData"), b"file").unwrap();

        let found = cache_rule(&dir.join("vscode-*/**/CachedData"), 0)
            .global_paths(&Config::default())
            .collect::<Vec<_>>();
        let expanded = expand_glob(&dir.join("vscode-*/**/CachedData"), &Config::default());
        let classes = cache_rule(&dir.join("vscode-[a-b]/**/p?"), 0)
            .global_paths(&Config::default())
            .collect::<Vec<_>>();
        fs::remove_dir_all(&dir).unwrap();

        let expected = [
            "vscode-a/CachedData",
            "vscode-a/User/profiles/p1/CachedData",
            "vscode-b/x/y/z/CachedData",
            "vscode-c/User/CachedData",
        ];
        assert_eq!(relative(&dir, found), expected);
        assert_eq!(
            relative(&dir, expanded),
            expected,
            "no descent into a match"
        );
        assert_eq!(relative(&dir, classes), ["vscode-a/User/profiles/p1"]);
    }

    #[cfg(unix)]
    #[test]
    fn recursive_glob_skips_symlinks_other_devices_and_protected_folders() {
        use std::os::unix::fs::MetadataExt;
        let dir = temp_dir("glob-safe");
        for path in [
            "ide/vscode-a/deep/CachedData",
            "ide/vscode-a/keep/CachedData",
            "elsewhere/nested/CachedData",
        ] {
            fs::create_dir_all(dir.join(path)).unwrap();
        }
        std::os::unix::fs::symlink(dir.join("elsewhere"), dir.join("ide/vscode-a/link")).unwrap();
        std::os::unix::fs::symlink(
            dir.join("elsewhere/nested"),
            dir.join("ide/vscode-a/CachedData"),
        )
        .unwrap();
        let pattern = dir.join("ide/vscode-*/**/CachedData");
        let config = Config {
            protected: vec![dir.join("ide/vscode-a/keep").display().to_string()],
            ..Config::default()
        };

        let found = cache_rule(&pattern, 0)
            .global_paths(&Config::default())
            .collect::<Vec<_>>();
        let protected = expand_glob(&pattern, &config);
        let candidates = crate::clean::cache_candidates(
            &[cache_rule(&pattern, 0)],
            &config,
            &crate::Steps::plain(),
        );
        let parts: Vec<&OsStr> = pattern.components().map(|c| c.as_os_str()).collect();
        let mut other_device = Vec::new();
        let start = fs::symlink_metadata(dir.join("ide/vscode-a"))
            .unwrap()
            .dev();
        walk(
            PathBuf::new(),
            &parts,
            Some(start.wrapping_add(1)),
            &Config::default(),
            &mut other_device,
        );
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(
            relative(&dir, found),
            [
                "ide/vscode-a/deep/CachedData",
                "ide/vscode-a/keep/CachedData"
            ],
            "a symlink is never followed and never a match"
        );
        assert!(!protected.contains(&dir.join("ide/vscode-a/keep/CachedData")));
        assert_eq!(
            relative(&dir, candidates.into_iter().map(|c| c.path)),
            ["ide/vscode-a/deep/CachedData"]
        );
        assert_eq!(
            relative(&dir, other_device),
            ["ide/vscode-a/CachedData"],
            "only the zero-level match, without a descent into another device"
        );
    }

    #[test]
    fn overlapping_patterns_list_each_path_once() {
        let dir = temp_dir("glob-overlap");
        for path in [
            "vscode-a/CachedData",
            "vscode-a/User/profiles/p1/CachedData",
            "vscode-b/CachedData",
        ] {
            fs::create_dir_all(dir.join(path)).unwrap();
        }
        let rule = Rule {
            paths: [
                "vscode-*/**/CachedData",
                "vscode-a/CachedData",
                "vscode-?/CachedData",
                "vscode-*/User",
            ]
            .iter()
            .map(|p| dir.join(p).display().to_string())
            .collect(),
            ..cache_rule(&dir, 0)
        };

        let found = rule.global_paths(&Config::default()).collect::<Vec<_>>();
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(
            relative(&dir, found),
            [
                "vscode-a/CachedData",
                "vscode-a/User",
                "vscode-b/CachedData"
            ]
        );
    }

    #[test]
    fn builtin_ide_rules() {
        let dir = dunce::canonicalize(std::env::temp_dir())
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
            let mut found: Vec<_> = rule.global_paths(&Config::default()).collect();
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
    fn validate_refuses_protected_path() {
        let home = crate::expand_home("~");
        let child = |p: &Path| p.join("cache").display().to_string();
        // Each path passes the older checks of `global_rule_path` and reaches the deny list.
        #[cfg(not(windows))]
        let refused = [
            "/usr/lib",
            "/Library/Caches",
            "/var/cache",
            "/private/var",
            "/etc/ssl",
            "/opt/homebrew",
            // On macOS `/var` is a symlink to `/private/var`, so the deny list refuses a folder in
            // its canonical form; on Linux `/private/var` is an ordinary path.
            #[cfg(target_os = "macos")]
            "/private/var/fold*",
        ];
        #[cfg(windows)]
        let refused = [
            r"C:\Windows\System32",
            r"C:\Windows\Temp*",
            r"C:\Program Files\App",
        ];
        for path in refused {
            let err = cache_rule(Path::new(path), 1).validate().unwrap_err();
            assert!(err.to_string().contains(&format!("{path:?}")), "{err}");
            assert!(err.to_string().contains("system folder"), "{err}");
        }
        #[cfg(not(windows))]
        let allowed = [
            "/var/cache/apt/archives".to_string(),
            "/Library/Caches/com.example".into(),
            "/usr/local/lib/node_modules".into(),
            child(&home),
        ];
        #[cfg(windows)]
        let allowed = [r"C:\Windows\Temp\app".to_string(), child(&home)];
        for path in &allowed {
            cache_rule(Path::new(path), 0).validate().unwrap();
        }
    }

    // APFS ignores case, so `/Private/var/fold*` passes the rule check and expands to
    // `/Private/var/folders`, which is a folder directly in `/var` (`/private/var`).
    #[cfg(target_os = "macos")]
    #[test]
    fn global_paths_skip_a_match_on_the_deny_list() {
        let found: Vec<PathBuf> = cache_rule(Path::new("/Private/var/fold*"), 0)
            .global_paths(&Config::default())
            .collect();
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn validate_refuses_replacement_character() {
        let home = crate::expand_home("~");
        let err = cache_rule(&home.join("x\u{FFFD}/cache"), 0)
            .validate()
            .unwrap_err();
        assert!(err.to_string().contains("U+FFFD"), "{err}");
        let mut project = builtin_rules()
            .into_iter()
            .find(|r| r.id == "node")
            .unwrap();
        project.dirs = vec!["node_\u{FFFD}".into()];
        assert!(project.validate().is_err());
    }

    #[test]
    fn builtin_rule_paths_pass_the_deny_list() {
        let home = crate::expand_home("~");
        for rule in builtin_rules().iter().filter(|r| r.enabled) {
            for path in &rule.paths {
                let full = global_rule_path(path, rule.keep_newest, &home, |n| std::env::var_os(n));
                assert!(full.is_ok(), "{}: {path}: {full:?}", rule.id);
            }
        }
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
                || [
                    CACHEDIR_TAG_RULE,
                    PRUNABLE_RULE,
                    ORPHAN_RULE,
                    // Their rows are the container engines: crates/core/src/containers.rs.
                    "docker-system-prune",
                    "podman",
                ]
                .contains(&r.id.as_str()))
                && !r.ecosystem.is_empty()
                && !r.restore.is_empty()
        }));
    }

    /// The built-in rules that shipped off before their check against the official pages of
    /// their tools (GitHub issue #61). Each one keeps a disposition.
    #[rustfmt::skip]
    const CHECKED_RULES: &[&str] = &[
        "torch-hub", "ollama-models", "lmstudio-models", "continue-index",
        "claude-code-downloads", "claude-code-versions", "claude-desktop-cache",
        "claude-desktop-vm", "codex-logs", "codex-temp", "cursor-agent-versions",
        "cursor-state-backup", "codeium-language-servers", "amp-cache", "opencode-cache",
        "opencode-snapshots", "agent-extension-checkpoints", "aider-tags-cache", "npx-cache",
        "android-sdk", "android-avd", "fvm", "carthage-cache", "carthage", "simulator-devices",
        "simulator-runtimes", "xcode-extra-caches", "gcloud-logs", "azure-cli-logs",
        "kubectl-cache", "helm-cache", "pulumi-plugins", "packer-plugins", "packer-cache",
        "podman-machine", "lima-instances", "rancher-desktop", "multipass", "utm", "tart-cache",
        "tart-vms", "virtualbox-vms", "vmware-fusion-vms", "parallels-vms", "libvirt-images",
        "incus-data", "lxd-data", "finch-vm", "vscode-cache", "zed-cache", "neovim-plugins",
        "emacs-eln-cache", "emacs-packages", "bun-cache", "yarn-berry-cache", "turborepo-cache",
        "nx", "electron-cache", "electron-builder-cache", "node-gyp-cache", "cypress-cache",
        "puppeteer-cache", "node-versions", "gradle-wrapper", "konan", "coursier",
        "clojure-cpcache", "clojure", "pants-cache", "pants", "pipx-cache", "pyenv-cache",
        "pyenv-versions", "hatch-cache", "pdm-cache", "ruby-versions", "rvm-archives", "gem",
        "rustup-downloads", "rustup-toolchains", "sccache", "bazelisk", "buck2", "asdf", "opam",
        "julia-compiled", "julia-packages", "r-cache", "macos-crash-reports", "linux-coredumps",
        "apt-cache", "dnf-cache", "pacman-cache", "flatpak-unused", "snap-revisions",
    ];

    /// Why a built-in rule fails its disposition: off without a reason, or on and checked
    /// without a source, a platform, what was checked, and what a cleanup may do.
    fn disposition_gap(rule: &Rule) -> Option<&'static str> {
        let d = rule.disposition.as_ref();
        let has = |f: fn(&Disposition) -> &Option<String>| {
            d.and_then(|d| f(d).as_deref())
                .is_some_and(|t| !t.trim().is_empty())
        };
        if !rule.enabled {
            return (!has(|d| &d.off_reason)).then_some("off with no reason");
        }
        d?;
        if !d
            .and_then(|d| d.source.as_deref())
            .is_some_and(|u| u.starts_with("https://"))
        {
            return Some("on with no https source");
        }
        if !has(|d| &d.platform) || !has(|d| &d.checked) || !has(|d| &d.clean) {
            return Some("on with no platform, checked path, or clean scope");
        }
        if d.and_then(|d| d.off_reason.as_ref()).is_some() {
            return Some("on with an off reason");
        }
        None
    }

    #[test]
    fn rules_disposition_every_checked_rule_has_one_and_off_rules_give_a_reason() {
        let rules = builtin_rules();
        let mut ids: Vec<&str> = rules.iter().map(|r| r.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), rules.len(), "rule ids are unique");
        for id in CHECKED_RULES {
            let rule = rules.iter().find(|r| r.id == *id).unwrap();
            assert!(rule.disposition.is_some(), "{id} has no disposition");
        }
        for rule in &rules {
            assert_eq!(disposition_gap(rule), None, "{}", rule.id);
        }
        // The comment that marked a rule to check is gone: the disposition replaces it.
        for (file, text) in BUILTIN_FILES {
            assert!(!text.contains("# unconfirmed:"), "{file}");
        }
        let on = CHECKED_RULES
            .iter()
            .filter(|id| rules.iter().any(|r| r.id == **id && r.enabled))
            .count();
        assert!(on >= 60, "only {on} checked rules are on");
    }

    #[test]
    fn rules_disposition_check_fails_off_without_reason_and_on_without_source() {
        let checked = Disposition {
            source: Some("https://example.com/cache".into()),
            platform: Some("macOS and Linux".into()),
            checked: Some("~/.cache/x is the default cache".into()),
            clean: Some("dclean moves the folder to the trash".into()),
            manual: None,
            off_reason: None,
        };
        let rule = Rule {
            disposition: Some(checked.clone()),
            ..builtin_rules()
                .into_iter()
                .find(|r| r.id == "bun-cache")
                .unwrap()
        };
        assert_eq!(disposition_gap(&rule), None);
        let off = Rule {
            enabled: false,
            ..rule.clone()
        };
        assert_eq!(disposition_gap(&off), Some("off with no reason"));
        let no_source = Rule {
            disposition: Some(Disposition {
                source: None,
                ..checked.clone()
            }),
            ..rule.clone()
        };
        assert_eq!(disposition_gap(&no_source), Some("on with no https source"));
        let no_clean = Rule {
            disposition: Some(Disposition {
                clean: None,
                ..checked
            }),
            ..rule
        };
        assert!(disposition_gap(&no_clean).is_some());
    }

    #[test]
    fn rules_disposition_keeps_a_clean_command_documented_apart_from_detection() {
        for rule in builtin_rules() {
            if let (Some(cmd), Some(d)) = (&rule.clean_cmd, &rule.disposition) {
                assert!(
                    rule.docs_url.is_some(),
                    "{}: {cmd} has no docs_url",
                    rule.id
                );
                if rule.enabled {
                    assert!(d.clean.is_some(), "{}: {cmd} is not checked", rule.id);
                }
            }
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

    /// The rules whose tool documents a command that removes one item. dclean shows the command
    /// and never runs it.
    const MANUAL_CMD_RULES: [&str; 22] = [
        "ollama-models",
        "android-sdk",
        "android-avd",
        "fvm",
        "docker-system-prune",
        "podman",
        "podman-machine",
        "lima-instances",
        "multipass",
        "utm",
        "virtualbox-vms",
        "parallels-vms",
        "incus-data",
        "lxd-data",
        "finch-vm",
        "node-versions",
        "pyenv-versions",
        "ruby-versions",
        "gem",
        "rustup-toolchains",
        "asdf",
        "snap-revisions",
    ];

    #[test]
    fn rules_manual_cmd_has_a_documented_page() {
        let rules = builtin_rules();
        for id in MANUAL_CMD_RULES {
            let rule = rules.iter().find(|r| r.id == id).expect(id);
            assert!(rule.manual_cmd.is_some(), "{id} has no manual_cmd");
        }
        for rule in rules.iter().filter(|r| r.manual_cmd.is_some()) {
            let page = rule.disposition.as_ref().and_then(|d| d.manual.as_ref());
            assert!(
                page.is_some_and(|u| u.starts_with("https://")),
                "{} has a manual_cmd without its page in disposition.manual",
                rule.id
            );
        }
    }

    #[test]
    fn rules_manual_cmd_validate_refuses_an_empty_command_and_a_page_without_https() {
        let mut rule = builtin_rules()
            .into_iter()
            .find(|r| r.id == "lima-instances")
            .expect("lima-instances");
        rule.validate().unwrap();
        rule.manual_cmd = Some(" ".into());
        assert!(rule.validate().is_err());
        rule.manual_cmd = Some("limactl delete <instance>".into());
        if let Some(d) = rule.disposition.as_mut() {
            d.manual = Some("http://lima-vm.io".into());
        }
        assert!(
            rule.validate()
                .unwrap_err()
                .to_string()
                .contains("manual page is not an https:// link")
        );
    }

    /// The rules whose items tables come from the research on the official pages of their tool.
    const ITEMS_RULES: [&str; 37] = [
        "docker-system-prune",
        "podman",
        "podman-machine",
        "lima-instances",
        "minikube",
        "vagrant-boxes",
        "multipass",
        "utm",
        "tart-vms",
        "virtualbox-vms",
        "incus-data",
        "ruby-versions",
        "gem",
        "rvm-archives",
        "rustup-toolchains",
        "mise",
        "asdf",
        "opam",
        "ghcup-cache",
        "julia-compiled",
        "flatpak-unused",
        "snap-revisions",
        "pulumi-plugins",
        "packer-plugins",
        "pyenv-versions",
        "huggingface",
        "poetry-cache",
        "pyenv-cache",
        "ollama-models",
        "lmstudio-models",
        "gemini-cli-checkpoints",
        "emacs-packages",
        "fvm",
        "gradle-cache",
        "gradle-wrapper",
        "playwright",
        "cypress-cache",
    ];

    #[test]
    fn rules_items_have_a_source() {
        let rules = builtin_rules();
        for id in ITEMS_RULES {
            let rule = rules.iter().find(|r| r.id == id).expect(id);
            assert!(!rule.items.is_empty(), "{id} has no items");
        }
        for rule in &rules {
            for table in &rule.items {
                assert!(
                    table
                        .source
                        .as_ref()
                        .is_some_and(|u| u.starts_with("https://")),
                    "{} items {:?} has no https source",
                    rule.id,
                    table.name
                );
            }
        }
    }

    /// The rules with a `remove_all` command that the official page of their tool documents.
    const REMOVE_ALL_RULES: [&str; 8] = [
        "docker-system-prune",
        "podman",
        "podman-machine",
        "minikube",
        "multipass",
        "flatpak-unused",
        "pulumi-plugins",
        "fvm",
    ];

    #[test]
    fn rules_items_remove_all_have_a_source() {
        let rules = builtin_rules();
        let with_remove_all: Vec<&str> = rules
            .iter()
            .filter(|r| r.items.iter().any(|t| t.remove_all.is_some()))
            .map(|r| r.id.as_str())
            .collect();
        assert_eq!(
            with_remove_all.len(),
            REMOVE_ALL_RULES.len(),
            "{with_remove_all:?}"
        );
        for id in REMOVE_ALL_RULES {
            assert!(with_remove_all.contains(&id), "{id} has no remove_all");
        }
        let engines = ["docker-system-prune", "podman"];
        for rule in rules.iter().filter(|r| engines.contains(&r.id.as_str())) {
            for kind in ["image", "volume"] {
                let table = rule.items.iter().find(|t| t.name == kind).expect(kind);
                assert!(table.remove_all.is_some(), "{} {kind}", rule.id);
            }
        }
    }

    #[test]
    fn rules_disposition_validate_refuses_a_source_without_https() {
        let cargo = builtin_rules()
            .into_iter()
            .find(|r| r.id == "cargo")
            .unwrap();
        let with_source = |source: &str| Rule {
            disposition: Some(Disposition {
                source: Some(source.into()),
                ..Default::default()
            }),
            ..cargo.clone()
        };
        assert!(
            with_source("http://example.com/cache")
                .validate()
                .unwrap_err()
                .to_string()
                .contains("the disposition source is not an https:// link")
        );
        with_source("https://example.com/cache").validate().unwrap();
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
    fn rule_description_limit_refuses_a_longer_description() {
        let cargo = builtin_rules()
            .into_iter()
            .find(|r| r.id == "cargo")
            .unwrap();
        let with = |len| Rule {
            description: Some("d".repeat(len)),
            ..cargo.clone()
        };
        assert!(with(MAX_DESCRIPTION_LEN).validate().is_ok());
        let error = with(MAX_DESCRIPTION_LEN + 1)
            .validate()
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("the description is longer than 500 characters"),
            "{error}"
        );
    }

    #[test]
    fn rule_control_chars_are_refused_in_the_id_and_the_name() {
        let cargo = builtin_rules()
            .into_iter()
            .find(|r| r.id == "cargo")
            .unwrap();
        for name in ["a\u{1b}[31mb", "a\nb", "a\tb"] {
            let rule = Rule {
                name: name.into(),
                ..cargo.clone()
            };
            let error = rule.validate().unwrap_err().to_string();
            assert!(
                error.contains("the name holds a control character"),
                "{error}"
            );
        }
        for id in ["a\u{1b}b", "a\nb", "a\tb"] {
            let rule = Rule {
                id: id.into(),
                ..cargo.clone()
            };
            let error = rule.validate().unwrap_err().to_string();
            assert!(error.contains("the id needs"), "{error}");
        }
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

    #[test]
    fn builtin_syncthing_versions_found_next_to_stfolder_at_any_depth() {
        let dir = temp_dir("syncthing");
        fs::create_dir_all(dir.join("home/sync/photos/.stfolder")).unwrap();
        fs::create_dir_all(dir.join("home/sync/photos/.stversions/old")).unwrap();
        fs::create_dir_all(dir.join("notes/.stversions")).unwrap(); // no .stfolder: not a match

        let tree = crate::scan(&dir).unwrap();
        fs::remove_dir_all(&dir).unwrap();

        let rules = builtin_rules();
        let found = find_artifacts(&tree, &rules);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].rule.id, "syncthing-versions");
        assert_eq!(found[0].rule.safety, Safety::Dangerous);
        assert_eq!(&*tree.nodes[found[0].marker as usize].name, ".stfolder");
        assert!(
            tree.path(found[0].node)
                .ends_with("home/sync/photos/.stversions")
        );
    }

    #[cfg(unix)]
    #[test]
    fn builtin_microsandbox_rule_finds_layers_and_snapshots() {
        let dir = temp_dir("microsandbox");
        let paths = [
            ".microsandbox/layers",
            ".microsandbox/cache/layers",
            ".microsandbox/snapshots",
        ];
        for path in paths {
            fs::create_dir_all(dir.join(path)).unwrap();
        }
        fs::create_dir_all(dir.join(".microsandbox/sandboxes")).unwrap(); // not reported

        let mut rule = builtin_rules()
            .into_iter()
            .find(|r| r.id == "microsandbox")
            .unwrap();
        assert!(rule.is_on(&[]));
        for path in &mut rule.paths {
            *path = global_rule_path(path, 0, &dir, |_| None)
                .unwrap()
                .display()
                .to_string();
        }
        let mut found: Vec<_> = rule.global_paths(&Config::default()).collect();
        found.sort();
        let mut expected: Vec<_> = paths.iter().map(|p| dir.join(p)).collect();
        expected.sort();
        assert_eq!(found, expected);
        fs::remove_dir_all(&dir).unwrap();
    }

    /// `~/Library/Logs` holds the folders of enabled per-tool rules. A cache list measures each
    /// global path apart, so the whole folder would count their bytes twice: the rule ships off.
    #[test]
    fn builtin_library_logs_rule_ships_off_while_per_tool_rules_are_inside_it() {
        let rules = builtin_rules();
        let logs = rules.iter().find(|r| r.id == "macos-library-logs").unwrap();
        assert_eq!(logs.paths, ["~/Library/Logs"]);
        assert_eq!(logs.safety, Safety::Caution);
        assert!(!logs.enabled);
        let inside: Vec<&str> = rules
            .iter()
            .filter(|r| r.enabled && r.paths.iter().any(|p| p.starts_with("~/Library/Logs/")))
            .map(|r| r.id.as_str())
            .collect();
        assert!(!inside.is_empty());
        let reason = logs
            .disposition
            .as_ref()
            .and_then(|d| d.off_reason.as_deref())
            .unwrap();
        for id in inside {
            assert!(reason.contains(id), "the off_reason names {id}");
        }
    }

    fn base_project() -> Rule {
        toml::from_str::<RuleFile>(
            "[[rule]]\nid = \"p\"\nname = \"P\"\nsafety = \"safe\"\nmarkers = [\"m\"]\ndirs = [\"d\"]\n",
        )
        .unwrap()
        .rule
        .remove(0)
    }

    #[test]
    fn validate_refuses_each_malformed_rule_with_its_reason() {
        assert!(base_project().validate().is_ok());
        let cache = Rule {
            markers: vec![],
            dirs: vec![],
            paths: vec!["~/.cache/x".into()],
            ..base_project()
        };
        assert!(cache.validate().is_ok());
        let case = |rule: Rule, want: &str| {
            let error = rule.validate().unwrap_err().to_string();
            assert!(error.contains(want), "{want}: {error}");
        };
        let p = base_project;
        case(
            Rule {
                id: String::new(),
                ..p()
            },
            "the id needs",
        );
        case(
            Rule {
                id: "A".into(),
                ..p()
            },
            "the id needs",
        );
        case(
            Rule {
                id: "a_b".into(),
                ..p()
            },
            "the id needs",
        );
        case(
            Rule {
                id: "a".repeat(MAX_ID_LEN + 1),
                ..p()
            },
            "the id needs",
        );
        assert!(
            Rule {
                id: "a".repeat(MAX_ID_LEN),
                ..p()
            }
            .validate()
            .is_ok()
        );
        assert!(
            Rule {
                id: "a-9".into(),
                ..p()
            }
            .validate()
            .is_ok()
        );
        case(
            Rule {
                name: "  ".into(),
                ..p()
            },
            "the name is empty",
        );
        case(
            Rule {
                paths: vec!["~/.cache/x".into()],
                ..p()
            },
            "not both",
        );
        case(
            Rule {
                dirs: vec![],
                ..p()
            },
            "needs markers and dirs",
        );
        case(
            Rule {
                markers: vec![],
                ..p()
            },
            "needs markers and dirs",
        );
        case(
            Rule {
                markers: vec![],
                dirs: vec![],
                ..p()
            },
            "give markers and dirs",
        );
        for bad in ["", "*", "a/b", ".", ".."] {
            case(
                Rule {
                    markers: vec![bad.into()],
                    ..p()
                },
                "is not a file or folder name",
            );
            case(
                Rule {
                    dirs: vec![bad.into()],
                    ..p()
                },
                "is not a file or folder name",
            );
        }
        assert!(
            Rule {
                markers: vec!["*.sln".into()],
                ..p()
            }
            .validate()
            .is_ok()
        );
        case(
            Rule {
                clean_cmd: Some(" ".into()),
                ..p()
            },
            "the clean command is empty",
        );
        case(
            Rule {
                manual_cmd: Some(" ".into()),
                ..p()
            },
            "the manual command is empty",
        );
        case(
            Rule {
                docs_url: Some("http://x".into()),
                ..p()
            },
            "docs_url",
        );
        assert!(
            Rule {
                docs_url: Some("https://x".into()),
                ..p()
            }
            .validate()
            .is_ok()
        );
        let disposition = |source: Option<&str>, manual: Option<&str>| Rule {
            disposition: Some(Disposition {
                source: source.map(Into::into),
                manual: manual.map(Into::into),
                ..Disposition::default()
            }),
            ..p()
        };
        case(disposition(Some("http://x"), None), "disposition source");
        case(
            disposition(None, Some("http://x")),
            "disposition manual page",
        );
        assert!(
            disposition(Some("https://x"), Some("https://y"))
                .validate()
                .is_ok()
        );
        case(
            Rule {
                paths: vec!["relative/path".into()],
                markers: vec![],
                dirs: vec![],
                ..p()
            },
            "relative/path",
        );
    }

    #[test]
    fn rule_predicates_follow_the_fields() {
        let rule = Rule {
            markers: vec!["package.json".into(), "*.sln".into()],
            min_size: 10,
            ..base_project()
        };
        assert!(rule.matches_marker("package.json") && rule.matches_marker("a.sln"));
        assert!(!rule.matches_marker("package.jsonx") && !rule.matches_marker("sln"));
        assert!(!rule.matches_marker("x.slnx"));
        assert!(rule.keeps(10) && rule.keeps(11) && !rule.keeps(9));
        assert!(rule.is_project_rule());
        assert!(
            !Rule {
                markers: vec![],
                ..rule.clone()
            }
            .is_project_rule()
        );
        let disabled = ["p".to_string()];
        assert!(rule.is_on(&[]) && !rule.is_on(&disabled));
        assert!(
            !Rule {
                enabled: false,
                ..rule.clone()
            }
            .is_on(&[])
        );
        let only = |command_only, cmd: Option<&str>| {
            Rule {
                command_only,
                clean_cmd: cmd.map(Into::into),
                ..rule.clone()
            }
            .reports_only()
        };
        assert!(only(true, None));
        assert!(!only(true, Some("x")) && !only(false, None));
    }

    #[test]
    fn placeholders_span_only_a_well_formed_name() {
        let cmd = "limactl delete <instance> <> <a b> <x_1-y> <open";
        let spans: Vec<_> = placeholders(cmd).map(|r| &cmd[r]).collect();
        assert_eq!(spans, ["<instance>", "<x_1-y>"]);
    }
}
