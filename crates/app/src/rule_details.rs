//! The details of a rule, built from its fields as the one source, and what the last scan found.

use dclean_core::{Rule, RuleOrigin, Safety, format_size};

use crate::{App, AppError, RuleDetails, RuleKind, RuleMatch, RulePath, RuleView};

/// The largest matches that [`RuleDetails`] lists.
const DETAILS_PATHS_SHOWN: usize = 5;

impl App {
    /// The details of the rule `id`, built from its fields, and what the last scan and the last
    /// cache measure found for it.
    pub fn rule_details(&self, id: &str) -> Result<RuleDetails, AppError> {
        let rule = self
            .list_rules()?
            .into_iter()
            .find(|r| r.id == id)
            .ok_or_else(|| AppError::new(format!("no rule with the id {id}")))?;
        let (config, mut largest) = {
            let st = self.lock();
            let found: Vec<RuleMatch> = st
                .found
                .iter()
                .chain(&st.caches)
                .filter(|c| c.rule_id == id)
                .map(|c| RuleMatch {
                    path: c.path.display().to_string(),
                    bytes: c.size,
                })
                .collect();
            (st.config.clone(), found)
        };
        largest.sort_by_key(|m| std::cmp::Reverse(m.bytes));
        largest.truncate(DETAILS_PATHS_SHOWN);
        let core = self.rule(id)?;
        let paths = core
            .paths
            .iter()
            .map(|path| {
                let expanded = core.expand_path(path, &config);
                RulePath {
                    path: path.clone(),
                    exists: expanded
                        .as_ref()
                        .is_some_and(|(_, found)| !found.is_empty()),
                    expanded: expanded.map(|(pattern, _)| pattern.display().to_string()),
                }
            })
            .collect();
        Ok(RuleDetails {
            paths,
            cleaning: rule.cleaning(),
            limits: rule.limits(),
            source: rule.source(),
            largest,
            rule,
        })
    }
}

fn level(safety: Safety) -> &'static str {
    match safety {
        Safety::Safe => "safe",
        Safety::Caution => "caution",
        Safety::Dangerous => "dangerous",
    }
}

/// One line from the fields of `rule`: what it matches and how safe it is to free.
pub(crate) fn summary(rule: &Rule) -> String {
    let what = if rule.is_project_rule() {
        format!(
            "{} folders next to {}",
            rule.dirs.join(" or "),
            rule.markers.join(" or ")
        )
    } else {
        match rule.paths.as_slice() {
            [] => format!("what {} reports", rule.name),
            [one] => format!("the cache {one}"),
            many => format!("{} cache paths of {}", many.len(), rule.name),
        }
    };
    let mut line = format!("Matches {what}; {}", level(rule.safety));
    if rule.command_only {
        line.push_str(if rule.clean_cmd.is_some() {
            ", cleaned by its command only"
        } else {
            ", reported only"
        });
    }
    line.push('.');
    line
}

/// What a safety level means for the space of a rule. The Rules page shows these texts too.
pub(crate) fn safety_note(safety: Safety) -> &'static str {
    match safety {
        Safety::Safe => "The tool creates it again by itself on the next build or install.",
        Safety::Caution => "It comes back, but with a large download or some lost local state.",
        Safety::Dangerous => {
            "It can hold data that does not come back. Cleanup hides it unless you show it."
        }
    }
}

impl RuleView {
    /// What a cleanup with the rule does.
    pub fn cleaning(&self) -> String {
        let at = if self.kind == RuleKind::Project {
            "the project folder"
        } else {
            "the home folder"
        };
        match (&self.clean_cmd, self.command_only) {
            (Some(cmd), true) => format!(
                "Runs `{cmd}` with sh in {at}. dclean never moves or deletes the folder itself."
            ),
            (None, true) => "Reports only: dclean never moves or deletes the folder.".to_owned(),
            (Some(cmd), false) => format!(
                "Moves each match to the Trash, or deletes it when you choose Delete. Run command runs `{cmd}` with sh in {at} instead."
            ),
            (None, false) => {
                "Moves each match to the Trash, or deletes it when you choose Delete.".to_owned()
            }
        }
    }

    /// The limits of the rule in words.
    pub fn limits(&self) -> String {
        let mut only = Vec::new();
        if self.min_age_days > 0 {
            only.push(format!("older than {} days", self.min_age_days));
        }
        if self.min_size > 0 {
            only.push(format!("larger than {}", format_size(self.min_size)));
        }
        let mut parts = Vec::new();
        if !only.is_empty() {
            parts.push(format!("only matches {}", only.join(" and ")));
        }
        if self.keep_newest > 0 {
            parts.push(format!(
                "keeps the {} newest of each path",
                self.keep_newest
            ));
        }
        if parts.is_empty() {
            return "No limits: every match is a candidate.".to_owned();
        }
        let mut text = parts.join("; ");
        text[..1].make_ascii_uppercase();
        text.push('.');
        text
    }

    /// Where the rule comes from.
    pub fn source(&self) -> String {
        let file = self.file.as_deref().unwrap_or_default();
        match self.origin {
            RuleOrigin::Builtin => "Built into dclean.".to_owned(),
            RuleOrigin::Override => format!("rules.d/{file}, which replaces the built-in rule."),
            RuleOrigin::Custom => format!("rules.d/{file}, a rule of yours."),
            RuleOrigin::Proposed => format!(
                "Proposed by an AI client through MCP, in rules.d/{file}. It stays off until you approve it."
            ),
            RuleOrigin::Package => format!("The rule package {file}."),
            RuleOrigin::External => format!("The rule file {file} of [rules] files."),
        }
    }

    /// The details that the fields give, as labeled lines. A cache rule has its paths in
    /// [`RuleDetails::lines`], expanded for this machine.
    pub fn detail_lines(&self) -> Vec<(&'static str, String)> {
        let mut lines = vec![("summary", self.summary.clone())];
        if let Some(text) = &self.description {
            lines.push(("about", text.clone()));
        }
        lines.push((
            "safety",
            format!("{}: {}", level(self.safety), self.safety_note),
        ));
        if self.kind == RuleKind::Project {
            let what = format!(
                "{} next to {}",
                self.dirs.join(", "),
                self.markers.join(", ")
            );
            lines.push(("matches", what));
        }
        lines.push(("cleaning", self.cleaning()));
        if !self.restore.is_empty() {
            lines.push(("restore", self.restore.clone()));
        }
        lines.push(("limits", self.limits()));
        if let Some(url) = &self.docs_url {
            lines.push(("docs", url.clone()));
        }
        lines.push(("source", self.source()));
        let found = match &self.not_evaluated {
            Some(why) => format!("not evaluated: {why}"),
            None if self.found_count == 0 => "no match".to_owned(),
            None => format!(
                "{} {}, {}",
                self.found_count,
                if self.found_count == 1 {
                    "match"
                } else {
                    "matches"
                },
                format_size(self.found_bytes)
            ),
        };
        lines.push(("last scan", found));
        lines
    }
}

impl RuleDetails {
    /// Every detail as labeled lines, for the CLI and the TUI: the lines of the fields, each cache
    /// path expanded for this machine after the safety line, and the largest matches at the end.
    pub fn lines(&self) -> Vec<(&'static str, String)> {
        let mut lines = self.rule.detail_lines();
        let at = lines
            .iter()
            .position(|(label, _)| *label == "cleaning")
            .unwrap_or(lines.len());
        let paths = self.paths.iter().map(|p| {
            let expanded = p.expanded.as_deref().unwrap_or("refused by the rule check");
            let state = if p.exists { "exists" } else { "missing" };
            ("path", format!("{expanded} ({state})"))
        });
        lines.splice(at..at, paths);
        lines.extend(
            self.largest
                .iter()
                .map(|m| ("largest", format!("{}  {}", format_size(m.bytes), m.path))),
        );
        lines
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use dclean_core::{proposed_file, rule_toml};

    use super::*;
    use crate::rules::tests::{fixture, zig};

    #[test]
    fn rule_details_build_each_section_from_the_fields() {
        let (dir, app) = fixture("details");
        fs::create_dir_all(dir.join("tool/cache")).unwrap();
        // A rule path never goes through a symlink, and the temp folder is one on macOS.
        let real = dir.canonicalize().unwrap();
        let cache = Rule {
            id: "toolcache".into(),
            name: "Tool cache".into(),
            description: Some("The tool keeps one folder per version.".into()),
            markers: vec![],
            dirs: vec![],
            paths: vec![
                real.join("tool/cache").display().to_string(),
                real.join("tool/missing").display().to_string(),
            ],
            clean_cmd: Some("tool cache clean".into()),
            docs_url: Some("https://example.com/tool".into()),
            restore: "tool fetch".into(),
            min_age_days: 30,
            min_size: 50 << 20,
            keep_newest: 2,
            ..zig()
        };
        app.save_rule(&cache).unwrap();
        let d = app.rule_details("toolcache").unwrap();
        assert_eq!(d.rule.summary, "Matches 2 cache paths of Tool cache; safe.");
        assert_eq!(
            d.rule.description.as_deref(),
            Some("The tool keeps one folder per version.")
        );
        assert_eq!(d.paths.len(), 2);
        assert!(d.paths[0].exists, "{:?}", d.paths[0]);
        assert!(!d.paths[1].exists, "{:?}", d.paths[1]);
        assert_eq!(
            d.paths[0].expanded.as_deref(),
            Some(cache.paths[0].as_str())
        );
        assert!(
            d.cleaning
                .contains("`tool cache clean` with sh in the home folder")
        );
        assert!(d.cleaning.contains("Trash"));
        assert_eq!(d.rule.restore, "tool fetch");
        assert_eq!(
            d.limits,
            "Only matches older than 30 days and larger than 50.0 MiB; keeps the 2 newest of each path."
        );
        assert_eq!(d.rule.docs_url.as_deref(), Some("https://example.com/tool"));
        assert_eq!(d.source, "rules.d/toolcache.toml, a rule of yours.");
        assert_eq!(d.rule.safety_note, safety_note(Safety::Safe));

        let lines = d.lines();
        let path_lines: Vec<&String> = lines
            .iter()
            .filter(|(label, _)| *label == "path")
            .map(|(_, text)| text)
            .collect();
        assert_eq!(
            path_lines,
            [
                &format!("{} (exists)", cache.paths[0]),
                &format!("{} (missing)", cache.paths[1]),
            ],
            "each cache path once, expanded"
        );

        let cargo = app.rule_details("cargo").unwrap();
        assert_eq!(cargo.source, "Built into dclean.");
        assert!(
            cargo
                .rule
                .summary
                .starts_with("Matches target or .xwin-cache folders next to Cargo.toml")
        );
        assert!(cargo.paths.is_empty());
        assert_eq!(cargo.limits, "No limits: every match is a candidate.");

        let rules_d = dir.join("config/rules.d");
        fs::write(
            rules_d.join(proposed_file("myzig")),
            rule_toml(&zig()).unwrap(),
        )
        .unwrap();
        app.delete_rule("toolcache").unwrap();
        let proposed = app.rule_details("myzig").unwrap();
        assert!(
            proposed
                .source
                .starts_with("Proposed by an AI client through MCP")
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn rule_details_unknown_id_fails_with_the_id() {
        let (dir, app) = fixture("details-unknown");
        let error = app.rule_details("nothing").unwrap_err();
        assert_eq!(error.message, "no rule with the id nothing");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn rule_details_matches_count_the_last_scan_apart_from_not_evaluated() {
        let (dir, app) = fixture("details-matches");
        let before = app.rule_details("zig").unwrap();
        assert_eq!(
            before.rule.not_evaluated.as_deref(),
            Some("no scan of this machine yet")
        );
        let cache_id = app
            .list_rules()
            .unwrap()
            .into_iter()
            .find(|r| r.kind == RuleKind::Cache && r.enabled)
            .unwrap()
            .id;
        let unmeasured = app.rule_details(&cache_id).unwrap();
        assert_eq!(
            unmeasured.rule.not_evaluated.as_deref(),
            Some("the tool caches are not measured since the last change")
        );

        app.scan(Some(dir.join("projects").display().to_string()))
            .unwrap();
        app.list_caches().unwrap();
        let measured = app.rule_details(&cache_id).unwrap();
        assert_eq!(measured.rule.not_evaluated, None, "a measured cache rule");

        let after = app.rule_details("zig").unwrap();
        assert_eq!(after.rule.not_evaluated, None);
        assert_eq!(after.rule.found_count, 1);
        assert!(after.rule.found_bytes >= 8 << 10);
        assert!(after.largest[0].path.ends_with("web/zig-out"));

        let none = app.rule_details("cargo").unwrap();
        assert_eq!(
            none.rule.not_evaluated, None,
            "a scanned rule with no match"
        );
        assert_eq!(none.rule.found_count, 0);

        app.set_rule_enabled("zig", false).unwrap();
        let off = app.rule_details("zig").unwrap();
        assert_eq!(off.rule.not_evaluated.as_deref(), Some("the rule is off"));
        fs::remove_dir_all(dir).unwrap();
    }
}
