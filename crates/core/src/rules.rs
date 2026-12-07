//! Cleanup rules: which directories are regenerable caches or build artifacts.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::Error;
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

#[derive(Debug, Clone, Deserialize, Serialize)]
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
    /// Global rule: cache locations, "~/" is the home directory.
    #[serde(default)]
    pub paths: Vec<String>,
    pub clean_cmd: Option<String>,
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

/// The id of the built-in rule for a folder with a valid `CACHEDIR.TAG` that no other rule
/// matches.
pub const CACHEDIR_TAG_RULE: &str = "cachedir-tag";

impl Rule {
    /// Existing global cache paths of this rule on this machine.
    pub fn global_paths(&self) -> impl Iterator<Item = PathBuf> + '_ {
        self.paths
            .iter()
            .map(|p| crate::expand_home(p))
            .filter(|p| p.exists())
    }

    /// True when the rule file enables the rule and `disabled` does not list it.
    pub fn is_on(&self, disabled: &[String]) -> bool {
        self.enabled && !disabled.contains(&self.id)
    }

    pub fn is_project_rule(&self) -> bool {
        !self.markers.is_empty()
    }

    pub(crate) fn matches_marker(&self, name: &str) -> bool {
        self.markers.iter().any(|m| match m.strip_prefix('*') {
            Some(suffix) => name.ends_with(suffix),
            None => m == name,
        })
    }
}

#[derive(Deserialize, Serialize)]
pub struct RuleFile {
    pub rule: Vec<Rule>,
}

pub fn builtin_rules() -> Vec<Rule> {
    toml::from_str::<RuleFile>(include_str!("rules.toml"))
        .expect("built-in rules.toml is valid")
        .rule
}

/// Built-in rules merged with every `*.toml` file in `rules_dir` (sorted by name).
/// A rule with the id of an earlier rule replaces it. Rules switched off in the file
/// or listed in `disabled` are dropped.
pub fn load_rules(rules_dir: &Path, disabled: &[String]) -> Result<Vec<Rule>, Error> {
    let mut rules = all_rules(rules_dir)?;
    rules.retain(|r| r.is_on(disabled));
    Ok(rules)
}

/// Like [`load_rules`], but keeps the rules that are switched off.
pub fn all_rules(rules_dir: &Path) -> Result<Vec<Rule>, Error> {
    let mut rules = builtin_rules();
    let mut files: Vec<PathBuf> = match std::fs::read_dir(rules_dir) {
        Ok(entries) => entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "toml"))
            .collect(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(Error::io(rules_dir, e)),
    };
    files.sort();
    for file in files {
        let text = std::fs::read_to_string(&file).map_err(|e| Error::io(&file, e))?;
        let parsed: RuleFile = toml::from_str(&text).map_err(|e| Error::parse(&file, e))?;
        for rule in parsed.rule {
            match rules.iter_mut().find(|r| r.id == rule.id) {
                Some(existing) => *existing = rule,
                None => rules.push(rule),
            }
        }
    }
    Ok(rules)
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
        let text = include_str!("rules.toml");
        let mut unconfirmed = 0;
        for (n, line) in text.lines().enumerate() {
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
        let rules = load_rules(&dir, &["node".into()]).unwrap();
        fs::remove_dir_all(&dir).unwrap();

        let cargo = rules.iter().find(|r| r.id == "cargo").unwrap();
        assert_eq!(cargo.safety, Safety::Caution);
        assert!(rules.iter().any(|r| r.id == "bazel"));
        assert!(!rules.iter().any(|r| r.id == "proposed"));
        assert!(!rules.iter().any(|r| r.id == "node"));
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
        let rules = all_rules(&dir).unwrap();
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
