//! The rules: their list with origin, and the changes of the rule files in `rules.d`.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use dclean_core::{
    Config, Rule, RuleOrigin, Safety, Steps, all_rules, approve_rule, cache_candidates, check_save,
    delete_rule, expand_home, portable_home, project_candidates, read_rules, rules_toml, save_rule,
    save_rules, sourced_rules,
};

use crate::{
    App, AppError, HomePath, RuleImportCheck, RuleImportStatus, RuleKind, RuleMatch, RuleState,
    RuleTest, RuleView, ScanOutcome,
};

/// The most matching paths that a [`RuleTest`] lists; the count and the bytes cover all of them.
const TEST_PATHS_SHOWN: usize = 100;

impl App {
    fn rules_dir(&self) -> std::path::PathBuf {
        self.0.dir.join("rules.d")
    }

    /// Every rule, also the ones switched off, with its origin and what the last scan and the
    /// last cache measure found for it.
    pub fn list_rules(&self) -> Result<Vec<RuleView>, AppError> {
        let mut st = self.lock();
        let rules = st.rule_book(&self.0.dir)?.to_vec();
        Ok(rules
            .into_iter()
            .map(|s| {
                let r = s.rule;
                let (found_count, found_bytes) = st
                    .found
                    .iter()
                    .chain(&st.caches)
                    .filter(|c| c.rule_id == r.id)
                    .fold((0, 0), |(n, b), c| (n + 1, b + c.size));
                let enabled = r.is_on(&st.config.rules.disabled);
                let (state, state_reason) = rule_state(&st, &r, s.origin, found_count);
                RuleView {
                    enabled,
                    kind: if r.is_project_rule() {
                        RuleKind::Project
                    } else {
                        RuleKind::Cache
                    },
                    summary: crate::rule_details::summary(&r),
                    safety_note: crate::rule_details::safety_note(r.safety).to_owned(),
                    report_only: r.reports_only(),
                    description: r.description,
                    origin: s.origin,
                    file: s.file,
                    id: r.id,
                    name: r.name,
                    ecosystem: r.ecosystem,
                    safety: r.safety,
                    markers: r.markers,
                    dirs: r.dirs,
                    paths: r.paths,
                    clean_cmd: r.clean_cmd,
                    docs_url: r.docs_url,
                    manual_cmd: r.manual_cmd,
                    items: r.items,
                    restore: r.restore,
                    min_age_days: r.min_age_days,
                    min_size: r.min_size,
                    keep_newest: r.keep_newest,
                    command_only: r.command_only,
                    disposition: r.disposition,
                    found_bytes,
                    found_count,
                    state,
                    state_reason,
                }
            })
            .collect())
    }

    /// The rule with `id`, also when it is switched off.
    pub fn rule(&self, id: &str) -> Result<Rule, AppError> {
        let config = self.lock().config.rules.clone();
        all_rules(&self.rules_dir(), &config)?
            .into_iter()
            .find(|r| r.id == id)
            .ok_or_else(|| AppError::new(format!("no rule with the id {id}")))
    }

    /// Creates or changes a user rule in `rules.d/<id>.toml`, or overrides a built-in rule.
    pub fn save_rule(&self, rule: &Rule) -> Result<(), AppError> {
        let _write = self.lock_config_write();
        save_rule(&self.rules_dir(), rule)?;
        self.rules_changed(&[rule.id.as_str()])
    }

    /// Removes a custom or proposed rule, or resets an override to the built-in rule.
    pub fn delete_rule(&self, id: &str) -> Result<(), AppError> {
        let _write = self.lock_config_write();
        delete_rule(&self.rules_dir(), id)?;
        self.rules_changed(&[id])
    }

    /// Turns a rule that the MCP server proposed into a user rule that is on.
    pub fn approve_rule(&self, id: &str) -> Result<(), AppError> {
        let _write = self.lock_config_write();
        approve_rule(&self.rules_dir(), id)?;
        self.rules_changed(&[id])
    }

    /// The TOML text of the rules `ids`, one `[[rule]]` table each. With `path`, it also writes
    /// the text to that file. An unknown id fails before the write.
    pub fn export_rules(&self, ids: &[String], path: Option<&str>) -> Result<String, AppError> {
        if ids.is_empty() {
            return Err(AppError::new("give at least one rule id"));
        }
        let config = self.lock().config.rules.clone();
        let all = all_rules(&self.rules_dir(), &config)?;
        let rules = ids
            .iter()
            .map(|id| {
                all.iter()
                    .find(|r| &r.id == id)
                    .cloned()
                    .ok_or_else(|| AppError::new(format!("no rule with the id {id}")))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let text = rules_toml(&rules)?;
        if let Some(path) = path {
            let file = expand_home(path);
            std::fs::write(&file, &text)
                .map_err(|e| AppError::new(format!("{}: {e}", file.display())))?;
        }
        Ok(text)
    }

    /// A draft cache rule for the folder at `path`, for the author to complete. Refuses a path that
    /// is not absolute, does not exist, or is a symlink.
    pub fn rule_draft_from(&self, path: &str) -> Result<Rule, AppError> {
        let fail = |why: &str| Err(AppError::new(format!("{path}: {why}")));
        let folder: PathBuf = Path::new(path).components().collect();
        if !folder.is_absolute() {
            return fail("not an absolute path");
        }
        match std::fs::symlink_metadata(&folder) {
            Err(_) => return fail("does not exist"),
            Ok(meta) if meta.is_symlink() => return fail("is a symlink"),
            Ok(_) => {}
        }
        let name = folder
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let id: String = name
            .to_lowercase()
            .chars()
            .map(|c| {
                if c.is_ascii_lowercase() || c.is_ascii_digit() {
                    c
                } else {
                    '-'
                }
            })
            .take(64)
            .collect();
        let rule = Rule {
            id,
            name,
            ecosystem: String::new(),
            safety: Safety::Caution,
            markers: Vec::new(),
            dirs: Vec::new(),
            paths: vec![portable_home(&folder).unwrap_or_else(|| folder.display().to_string())],
            clean_cmd: None,
            docs_url: None,
            manual_cmd: None,
            items: Vec::new(),
            restore: "TODO: say how this folder comes back after a cleanup.".into(),
            enabled: true,
            min_age_days: 0,
            min_size: 0,
            keep_newest: 0,
            command_only: false,
            disposition: None,
            description: None,
        };
        rule.validate()?;
        Ok(rule)
    }

    /// What an import of a TOML text does with each of its rules: new, replaces a rule with the
    /// same id, or invalid with the reason. Writes nothing.
    pub fn preview_rule_import(&self, text: &str) -> Result<Vec<RuleImportCheck>, AppError> {
        Ok(self.preview_rules(&read_rules(text)?))
    }

    /// The check of [`Self::preview_rule_import`] for rules already read, for example from
    /// several files with [`read_rules`]. A second rule with the same id is invalid.
    pub fn preview_rules(&self, rules: &[Rule]) -> Vec<RuleImportCheck> {
        let dir = self.rules_dir();
        let mut seen = HashSet::new();
        rules
            .iter()
            .map(|rule| {
                let check = if seen.insert(rule.id.as_str()) {
                    check_save(&dir, rule).map_err(|e| e.to_string())
                } else {
                    Err(format!(
                        "rule {:?}: the import holds this id more than once",
                        rule.id
                    ))
                };
                let (status, replaces, reason) = match check {
                    Ok(None) => (RuleImportStatus::New, None, None),
                    Ok(Some(origin)) => (RuleImportStatus::Replaces, Some(origin), None),
                    Err(why) => (RuleImportStatus::Invalid, None, Some(why)),
                };
                RuleImportCheck {
                    id: rule.id.clone(),
                    name: rule.name.clone(),
                    status,
                    replaces,
                    reason,
                }
            })
            .collect()
    }

    /// Saves each rule of a TOML text after [`Self::preview_rule_import`]. With an invalid rule
    /// it writes nothing, unless `only_valid` asks to save the valid rules only. Returns the ids
    /// of the saved rules.
    pub fn import_rules(&self, text: &str, only_valid: bool) -> Result<Vec<String>, AppError> {
        self.import_rule_list(read_rules(text)?, only_valid)
    }

    /// [`Self::import_rules`] for rules already read. It writes every rule file first to a
    /// temporary file, so a failed write saves nothing.
    pub fn import_rule_list(
        &self,
        rules: Vec<Rule>,
        only_valid: bool,
    ) -> Result<Vec<String>, AppError> {
        let _write = self.lock_config_write();
        let checks = self.preview_rules(&rules);
        let invalid: Vec<&str> = checks.iter().filter_map(|c| c.reason.as_deref()).collect();
        if !invalid.is_empty() && !only_valid {
            return Err(AppError::new(format!(
                "nothing imported: {}",
                invalid.join("; ")
            )));
        }
        let rules: Vec<Rule> = rules
            .into_iter()
            .zip(&checks)
            .filter(|(_, c)| c.reason.is_none())
            .map(|(r, _)| r)
            .collect();
        if rules.is_empty() {
            return Err(AppError::new("nothing imported: no rule is valid"));
        }
        let ids: Vec<String> = rules.iter().map(|r| r.id.clone()).collect();
        let (saved, failed) = match save_rules(&self.rules_dir(), &rules) {
            Ok(()) => (ids, None),
            Err((saved, e)) => (saved, Some(e)),
        };
        if !saved.is_empty() {
            let changed: Vec<&str> = saved.iter().map(String::as_str).collect();
            self.rules_changed(&changed)?;
        }
        match failed {
            None => Ok(saved),
            Some(e) if saved.is_empty() => Err(AppError::new(format!("nothing imported: {e}"))),
            Some(e) => Err(AppError::new(format!(
                "imported only {}: {e}",
                saved.join(", ")
            ))),
        }
    }

    /// What a draft rule finds now, without a write: a project rule in the tree of the last scan,
    /// a cache rule at its paths on disk.
    pub fn test_rule(&self, rule: &Rule) -> Result<RuleTest, AppError> {
        rule.validate()?;
        let draft = std::slice::from_ref(rule);
        let config = self.lock().config.clone();
        let (found, scanned) = if rule.is_project_rule() {
            let st = self.lock();
            match st.local_tree() {
                // ponytail: matches under the state lock, like a scan result; move the tree into
                // an Arc if a preview on a huge tree blocks other calls.
                Some(tree) => (project_candidates(tree, draft, &st.config), true),
                None => (Vec::new(), false),
            }
        } else {
            (cache_candidates(draft, &config, &Steps::plain()), true)
        };
        let notes = if !found.is_empty() || !scanned {
            Vec::new()
        } else if rule.is_project_rule() {
            vec![format!(
                "the last scan has no folder named {} next to {}",
                rule.dirs.join(" or "),
                rule.markers.join(" or ")
            )]
        } else {
            cache_notes(rule, &config)
        };
        let home_paths = rule
            .paths
            .iter()
            .filter_map(|p| {
                let portable = portable_home(Path::new(p)).filter(|_| p.starts_with('/'))?;
                Some(HomePath {
                    path: p.clone(),
                    portable,
                })
            })
            .collect();
        Ok(RuleTest {
            scanned,
            count: found.len() as u64,
            bytes: found.iter().map(|c| c.size).sum(),
            paths: found
                .into_iter()
                .take(TEST_PATHS_SHOWN)
                .map(|c| RuleMatch {
                    path: c.path.display().to_string(),
                    bytes: c.size,
                })
                .collect(),
            notes,
            home_paths,
        })
    }

    /// Reads the rules again after a change of `rules.d`, and drops the candidates of the changed
    /// rules, which the next scan finds again with the new rule.
    fn rules_changed(&self, ids: &[&str]) -> Result<(), AppError> {
        let config = self.lock().config.rules.clone();
        let rules = sourced_rules(&self.rules_dir(), &config)?;
        let state = {
            let mut st = self.lock();
            st.found.retain(|c| !ids.contains(&c.rule_id.as_str()));
            st.caches.retain(|c| !ids.contains(&c.rule_id.as_str()));
            st.evaluated.retain(|e| !ids.contains(&e.as_str()));
            st.rules = Some(rules);
            st.cache_epoch += 1;
            st.update_summary();
            st.app_state()
        };
        (self.0.emit)(crate::Event::StateUpdated(state));
        Ok(())
    }
}

/// The state of `rule` from `origin` and the last scan and cache measure in `st`, with its
/// reason. A running, cancelled, or failed scan, and a rule changed since the last scan, leave
/// the rule not evaluated: their results are never shown as current.
fn rule_state(
    st: &crate::State,
    rule: &Rule,
    origin: RuleOrigin,
    found_count: u64,
) -> (RuleState, String) {
    let not_evaluated = |why: &str| (RuleState::NotEvaluated, why.to_owned());
    if st.config.rules.disabled.contains(&rule.id) {
        return (RuleState::Off, "you switched it off".to_owned());
    }
    if !rule.enabled {
        let why = match origin {
            RuleOrigin::Proposed => {
                "proposed by an AI client: approve it to switch it on".to_owned()
            }
            RuleOrigin::Package | RuleOrigin::External
                if !st.config.rules.approved.contains(&rule.id) =>
            {
                "not approved: approve it to switch it on".to_owned()
            }
            _ => rule
                .disposition
                .as_ref()
                .and_then(|d| d.off_reason.clone())
                .unwrap_or_else(|| "its rule file switches it off".to_owned()),
        };
        return (RuleState::Off, why);
    }
    if st.scanning {
        return not_evaluated("a scan is running");
    }
    if rule.is_project_rule() {
        if !st.evaluated.contains(&rule.id) {
            return not_evaluated(match (st.outcome, st.local_tree()) {
                (Some(ScanOutcome::Cancelled), _) => "the last scan was cancelled",
                (Some(ScanOutcome::Failed), _) => "the last scan failed",
                (_, None) => "no scan of this machine yet",
                (_, Some(_)) => "the rule changed after the last scan",
            });
        }
    } else if st.caches_measured != Some(st.cache_epoch) {
        return not_evaluated("the tool caches are not measured since the last change");
    }
    let measure = if rule.is_project_rule() {
        "the last scan"
    } else {
        "the last cache measure"
    };
    if found_count == 0 {
        (RuleState::NoMatch, format!("{measure} found no match"))
    } else if rule.reports_only() {
        (
            RuleState::ReportOnly,
            format!(
                "{measure} found matches that dclean only reports: they stay out of the cleanable total"
            ),
        )
    } else {
        (
            RuleState::Found,
            format!("{measure} found matches that a cleanup can free"),
        )
    }
}

/// Why the cache rule `rule` finds nothing: each path that is missing, is a symlink, is a glob
/// without a match, or is excluded by the config, and the matches that the size or age skip.
fn cache_notes(rule: &Rule, config: &Config) -> Vec<String> {
    let mut notes = Vec::new();
    for path in &rule.paths {
        let Some((pattern, found)) = rule.expand_path(path, config) else {
            continue;
        };
        let real: Vec<PathBuf> = found
            .into_iter()
            .filter(|p| std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir() || m.is_file()))
            .collect();
        if pattern.to_string_lossy().contains(dclean_core::GLOB_CHARS) {
            if real.is_empty() {
                notes.push(format!("{path}: the glob matches no folder or file"));
            }
        } else {
            match std::fs::symlink_metadata(&pattern) {
                Err(_) => notes.push(format!("{path}: does not exist")),
                Ok(meta) if meta.is_symlink() => {
                    notes.push(format!("{path}: is a symlink, which a rule never follows"));
                }
                Ok(_) if real.is_empty() => {
                    notes.push(format!("{path}: a folder on its way is a symlink"));
                }
                Ok(_) => {}
            }
        }
        if !real.is_empty() && real.iter().all(|p| config.is_excluded(p)) {
            notes.push(format!(
                "{path}: is under [protected] or ignored in the config"
            ));
        }
    }
    let kept = rule
        .global_paths(config)
        .filter(|p| !config.is_excluded(p))
        .count();
    if kept > 0 {
        notes.push(format!(
            "{kept} matches exist, but min_age_days or min_size skip all of them"
        ));
    }
    notes
}

#[cfg(test)]
pub(crate) mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::Arc;

    use dclean_core::{Config, RuleOrigin, Safety, proposed_file, rule_toml};

    use super::*;

    pub(crate) fn fixture(name: &str) -> (PathBuf, App) {
        let dir =
            std::env::temp_dir().join(format!("dclean-app-rules-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("projects/web/zig-out")).unwrap();
        fs::write(dir.join("projects/web/build.zig"), "").unwrap();
        fs::write(dir.join("projects/web/zig-out/bin"), vec![1u8; 8 << 10]).unwrap();
        let app = crate::test_app(Config::default(), dir.join("config"), Arc::new(|_| {}));
        (dir, app)
    }

    pub(crate) fn zig() -> Rule {
        Rule {
            id: "myzig".into(),
            name: "Zig output".into(),
            ecosystem: "zig".into(),
            safety: Safety::Safe,
            markers: vec!["build.zig".into()],
            dirs: vec!["zig-out".into()],
            paths: vec![],
            clean_cmd: None,
            docs_url: None,
            manual_cmd: None,
            items: Vec::new(),
            restore: "zig build".into(),
            enabled: true,
            min_age_days: 0,
            min_size: 0,
            keep_newest: 0,
            command_only: false,
            disposition: None,
            description: None,
        }
    }

    fn view(app: &App, id: &str) -> Option<RuleView> {
        app.list_rules().unwrap().into_iter().find(|r| r.id == id)
    }

    #[test]
    fn test_rule_matches_the_last_scan_and_writes_nothing() {
        let (dir, app) = fixture("test");
        let before = app.test_rule(&zig()).unwrap();
        assert!(!before.scanned, "a project rule without a scan");

        app.scan(Some(dir.join("projects").display().to_string()))
            .unwrap();
        let test = app.test_rule(&zig()).unwrap();
        assert!(test.scanned);
        assert_eq!(test.count, 1);
        assert!(test.paths[0].path.ends_with("web/zig-out"));
        assert!(!dir.join("config/rules.d").exists(), "a test wrote a file");

        let bad = Rule {
            dirs: vec!["..".into()],
            ..zig()
        };
        assert!(app.test_rule(&bad).is_err());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn save_delete_and_reset_change_the_rule_list() {
        let (dir, app) = fixture("save");
        app.save_rule(&zig()).unwrap();
        let saved = view(&app, "myzig").unwrap();
        assert_eq!(saved.origin, RuleOrigin::Custom);
        assert_eq!(saved.file.as_deref(), Some("myzig.toml"));
        assert!(
            app.export_rules(&["myzig".into()], None)
                .unwrap()
                .contains("id = \"myzig\"")
        );

        let cargo = Rule {
            safety: Safety::Dangerous,
            ..app.rule("cargo").unwrap()
        };
        app.save_rule(&cargo).unwrap();
        assert_eq!(view(&app, "cargo").unwrap().origin, RuleOrigin::Override);
        app.delete_rule("cargo").unwrap();
        assert_eq!(view(&app, "cargo").unwrap().origin, RuleOrigin::Builtin);
        assert!(
            app.delete_rule("cargo").is_err(),
            "a built-in rule was deleted"
        );

        app.delete_rule("myzig").unwrap();
        assert!(view(&app, "myzig").is_none());

        let escape = Rule {
            id: "../escape".into(),
            ..zig()
        };
        assert!(app.save_rule(&escape).is_err());
        let rules_d = dir.join("config/rules.d");
        assert_eq!(fs::read_dir(&rules_d).unwrap().count(), 0);
        assert!(
            !dir.join("config/escape.toml").exists(),
            "a rule was written outside rules.d"
        );
        fs::remove_dir_all(dir).unwrap();
    }

    /// An app whose config lists a package folder that holds the rule `myzig`.
    fn package_fixture() -> (PathBuf, App, Config) {
        let (dir, _) = fixture("package");
        let pkg = dir.join("team-rules");
        fs::create_dir_all(&pkg).unwrap();
        fs::write(
            pkg.join("dclean-package.toml"),
            "schema = 1\nname = \"team\"\nversion = \"1.0.0\"\nauthor = \"Ops\"\n",
        )
        .unwrap();
        fs::write(pkg.join("zig.toml"), rule_toml(&zig()).unwrap()).unwrap();
        let mut config = Config::default();
        config.rules.packages = vec![pkg.display().to_string()];
        let app = crate::test_app(config.clone(), dir.join("config"), Arc::new(|_| {}));
        (dir, app, config)
    }

    #[test]
    fn package_rule_is_off_until_approved_and_leaves_with_its_package() {
        let (dir, app, mut config) = package_fixture();
        let off = view(&app, "myzig").unwrap();
        assert_eq!(off.origin, RuleOrigin::Package);
        assert_eq!(off.file.as_deref(), Some("team@1.0.0/zig.toml"));
        assert!(!off.enabled);

        app.set_rule_enabled("myzig", true).unwrap();
        assert!(view(&app, "myzig").unwrap().enabled);
        let saved = Config::load_from(&dir.join("config")).unwrap();
        assert_eq!(saved.rules.approved, vec!["myzig".to_string()]);
        assert!(saved.rules.disabled.is_empty());

        app.set_rule_enabled("myzig", false).unwrap();
        assert!(!view(&app, "myzig").unwrap().enabled);
        assert!(app.get_config().config.rules.approved.is_empty());

        config.rules.packages.clear();
        let removed = crate::test_app(config, dir.join("config"), Arc::new(|_| {}));
        assert!(view(&removed, "myzig").is_none());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn external_rule_is_off_until_approved_and_leaves_with_its_file() {
        let (dir, _) = fixture("external");
        let file = dir.join("zig.toml");
        fs::write(&file, rule_toml(&zig()).unwrap()).unwrap();
        let mut config = Config::default();
        config.rules.files = vec![file.display().to_string()];
        let app = crate::test_app(config.clone(), dir.join("config"), Arc::new(|_| {}));

        let off = view(&app, "myzig").unwrap();
        assert_eq!(off.origin, RuleOrigin::External);
        assert_eq!(off.file, Some(file.display().to_string()));
        assert!(!off.enabled);
        app.set_rule_enabled("myzig", true).unwrap();
        assert!(view(&app, "myzig").unwrap().enabled);
        let saved = Config::load_from(&dir.join("config")).unwrap();
        assert_eq!(saved.rules.approved, vec!["myzig".to_string()]);

        config.rules.files.clear();
        let removed = crate::test_app(config, dir.join("config"), Arc::new(|_| {}));
        assert!(view(&removed, "myzig").is_none());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn approve_and_import_rules() {
        let (dir, app) = fixture("approve");
        let rules_d = dir.join("config/rules.d");
        fs::create_dir_all(&rules_d).unwrap();
        let proposal = Rule {
            enabled: false,
            ..zig()
        };
        fs::write(
            rules_d.join(proposed_file("myzig")),
            rule_toml(&proposal).unwrap(),
        )
        .unwrap();
        assert_eq!(view(&app, "myzig").unwrap().origin, RuleOrigin::Proposed);
        app.approve_rule("myzig").unwrap();
        let approved = view(&app, "myzig").unwrap();
        assert_eq!(
            (approved.origin, approved.enabled),
            (RuleOrigin::Custom, true)
        );

        let text = rule_toml(&Rule {
            id: "myodin".into(),
            ..zig()
        })
        .unwrap();
        assert_eq!(
            app.import_rules(&text, false).unwrap(),
            vec!["myodin".to_string()]
        );
        assert!(view(&app, "myodin").is_some());
        assert!(app.import_rules("[[rule]]\nid = \"x\"", false).is_err());
        fs::remove_dir_all(dir).unwrap();
    }

    /// The TOML of `rules`, one `[[rule]]` table each.
    fn import_text(rules: &[Rule]) -> String {
        rules_toml(rules).unwrap()
    }

    /// A cache rule that [`Rule::validate`] refuses: its only path is the home folder.
    fn home_rule() -> Rule {
        Rule {
            id: "myhome".into(),
            markers: vec![],
            dirs: vec![],
            paths: vec!["~".into()],
            ..zig()
        }
    }

    fn rules_d_files(dir: &Path) -> Vec<String> {
        fs::read_dir(dir.join("config/rules.d"))
            .map(|d| {
                d.map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default()
    }

    #[test]
    fn rule_import_preview_shows_new_replaces_and_invalid_and_writes_nothing() {
        let (dir, app) = fixture("preview");
        let cargo = app.rule("cargo").unwrap();
        let text = import_text(&[zig(), cargo, home_rule(), zig()]);
        let checks = app.preview_rule_import(&text).unwrap();
        let got: Vec<_> = checks
            .iter()
            .map(|c| (c.id.as_str(), c.status, c.replaces))
            .collect();
        assert_eq!(
            got,
            vec![
                ("myzig", RuleImportStatus::New, None),
                (
                    "cargo",
                    RuleImportStatus::Replaces,
                    Some(dclean_core::RuleOrigin::Builtin)
                ),
                ("myhome", RuleImportStatus::Invalid, None),
                ("myzig", RuleImportStatus::Invalid, None),
            ]
        );
        assert!(checks[0].reason.is_none() && checks[1].reason.is_none());
        assert!(checks[2].reason.as_deref().unwrap().contains("myhome"));
        assert!(
            checks[3]
                .reason
                .as_deref()
                .unwrap()
                .contains("more than once")
        );
        assert!(rules_d_files(&dir).is_empty(), "the preview wrote a file");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn rule_import_preview_refuses_a_text_that_is_not_toml_an_unknown_field_or_too_large() {
        let (dir, app) = fixture("preview-bad");
        let text = import_text(&[zig()]);
        let unknown = text.replace("restore", "restored");
        let large = format!("{text}#{}\n", "x".repeat(1 << 20));
        for (bad, why) in [
            ("[[rule]\nid = ", "not a rule file"),
            (unknown.as_str(), "unknown field \"restored\""),
            (large.as_str(), "1.0 MiB"),
        ] {
            let err = app.preview_rule_import(bad).unwrap_err().message;
            assert!(err.contains(why), "{err}");
            assert!(app.import_rules(bad, true).is_err());
        }
        assert!(
            rules_d_files(&dir).is_empty(),
            "a refused text wrote a file"
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn rule_import_valid_only_writes_the_valid_rules_and_nothing_without_it() {
        let (dir, app) = fixture("valid-only");
        let text = import_text(&[zig(), home_rule()]);
        let err = app.import_rules(&text, false).unwrap_err().message;
        assert!(
            err.contains("nothing imported") && err.contains("myhome"),
            "{err}"
        );
        assert!(
            rules_d_files(&dir).is_empty(),
            "an invalid import wrote a file"
        );

        assert_eq!(app.import_rules(&text, true).unwrap(), vec!["myzig"]);
        assert_eq!(rules_d_files(&dir), vec!["myzig.toml"]);
        assert!(view(&app, "myhome").is_none());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn rule_import_valid_only_a_failed_write_saves_no_file() {
        let odin = Rule {
            id: "myodin".into(),
            ..zig()
        };
        // The file of the second rule cannot be written: its temporary file or its rule file is
        // a folder.
        for blocker in [".myodin.toml.tmp", "myodin.toml"] {
            let (dir, app) = fixture("failed-write");
            let rules_d = dir.join("config/rules.d");
            fs::create_dir_all(rules_d.join(blocker)).unwrap();
            let err = app
                .import_rules(&import_text(&[zig(), odin.clone()]), true)
                .unwrap_err()
                .message;
            assert!(err.starts_with("nothing imported"), "{blocker}: {err}");
            assert_eq!(rules_d_files(&dir), vec![blocker], "{blocker}");
            fs::remove_dir_all(dir).unwrap();
        }
    }

    #[test]
    fn rule_import_valid_only_refuses_a_text_without_a_valid_rule() {
        let (dir, app) = fixture("valid-only-none");
        let text = import_text(&[home_rule()]);
        assert!(app.import_rules(&text, true).is_err());
        assert!(rules_d_files(&dir).is_empty());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn rule_draft_from_a_home_folder_is_a_cache_rule_with_a_tilde_path() {
        let (dir, app) = fixture("draft");
        let base = expand_home("~/.cache").join(format!("dclean-draft-{}", std::process::id()));
        let folder = base.join("My Cache_1");
        fs::create_dir_all(&folder).unwrap();
        let draft = app.rule_draft_from(&folder.display().to_string());
        fs::remove_dir_all(&base).unwrap();
        let draft = draft.unwrap();
        assert_eq!(draft.id, "my-cache-1");
        assert_eq!(draft.name, "My Cache_1");
        assert_eq!(draft.safety, Safety::Caution);
        assert!(draft.enabled && !draft.restore.is_empty() && draft.markers.is_empty());
        assert_eq!(
            draft.paths,
            vec![format!(
                "~/.cache/dclean-draft-{}/My Cache_1",
                std::process::id()
            )]
        );
        draft.validate().unwrap();

        let outside = dunce::canonicalize(&dir)
            .unwrap()
            .join("projects/web/zig-out");
        let draft = app.rule_draft_from(&outside.display().to_string()).unwrap();
        assert_eq!(draft.paths, vec![outside.display().to_string()]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn rule_draft_refuses_a_missing_relative_or_symlink_path() {
        let (dir, app) = fixture("draft-refused");
        let dir = dunce::canonicalize(&dir).unwrap();
        let link = dir.join("link");
        std::os::unix::fs::symlink(dir.join("projects"), &link).unwrap();
        for (path, why) in [
            (dir.join("gone").display().to_string(), "does not exist"),
            ("projects/web".to_string(), "not an absolute path"),
            (link.display().to_string(), "is a symlink"),
        ] {
            let error = app.rule_draft_from(&path).unwrap_err().message;
            assert!(error.contains(&path) && error.contains(why), "{error}");
        }
        fs::remove_dir_all(dir).unwrap();
    }

    /// A cache rule of `paths`.
    fn cache(paths: Vec<String>) -> Rule {
        Rule {
            id: "mycache".into(),
            markers: vec![],
            dirs: vec![],
            paths,
            ..zig()
        }
    }

    #[test]
    fn test_rule_notes_a_missing_path_a_glob_without_match_and_the_skipped_matches() {
        let (dir, app) = fixture("notes");
        let dir = dunce::canonicalize(&dir).unwrap();
        let missing = dir.join("gone/cache").display().to_string();
        let glob = dir.join("projects/web/*.nothing").display().to_string();
        let test = app
            .test_rule(&cache(vec![missing.clone(), glob.clone()]))
            .unwrap();
        assert_eq!(test.count, 0);
        assert_eq!(
            test.notes,
            vec![
                format!("{missing}: does not exist"),
                format!("{glob}: the glob matches no folder or file"),
            ]
        );

        let big = Rule {
            min_size: 1 << 40,
            ..cache(vec![dir.join("projects/web/zig-out").display().to_string()])
        };
        let test = app.test_rule(&big).unwrap();
        assert_eq!(test.count, 0);
        assert!(test.notes[0].contains("min_size skip"), "{:?}", test.notes);

        let found = app
            .test_rule(&cache(vec![
                dir.join("projects/web/zig-out").display().to_string(),
            ]))
            .unwrap();
        assert_eq!((found.count, found.notes.len()), (1, 0));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn test_rule_previews_a_recursive_glob() {
        let (dir, app) = fixture("recursive");
        let dir = dunce::canonicalize(&dir).unwrap();
        fs::create_dir_all(dir.join("ide/vscode-a/User/p1/CachedData")).unwrap();
        fs::write(
            dir.join("ide/vscode-a/User/p1/CachedData/blob"),
            [1u8; 4096],
        )
        .unwrap();
        fs::create_dir_all(dir.join("ide/vscode-b/CachedData")).unwrap();
        let rule = cache(vec![
            dir.join("ide/vscode-*/**/CachedData").display().to_string(),
        ]);

        let test = app.test_rule(&rule).unwrap();
        let discovered = dclean_core::cache_candidates(
            std::slice::from_ref(&rule),
            &Config::default(),
            &dclean_core::Steps::plain(),
        );
        let none = app
            .test_rule(&cache(vec![
                dir.join("ide/vscode-*/**/Nothing").display().to_string(),
            ]))
            .unwrap();
        let wrote = dir.join("config/rules.d").exists();
        let kept = dir.join("ide/vscode-a/User/p1/CachedData/blob").exists();
        fs::remove_dir_all(&dir).unwrap();

        let mut paths: Vec<&str> = test.paths.iter().map(|m| m.path.as_str()).collect();
        paths.sort_unstable();
        let mut expected: Vec<String> = discovered
            .iter()
            .map(|c| c.path.display().to_string())
            .collect();
        expected.sort_unstable();
        assert_eq!(
            paths, expected,
            "the preview and cache discovery match the same paths"
        );
        assert_eq!(
            expected,
            [
                dir.join("ide/vscode-a/User/p1/CachedData")
                    .display()
                    .to_string(),
                dir.join("ide/vscode-b/CachedData").display().to_string(),
            ]
        );
        assert!(test.bytes >= 4096, "{}", test.bytes);
        assert!(!wrote && kept, "a preview writes and deletes nothing");
        assert_eq!(none.count, 0);
        assert!(
            none.notes[0].ends_with("the glob matches no folder or file"),
            "{:?}",
            none.notes
        );
    }

    #[test]
    fn test_rule_notes_a_project_rule_without_a_match_in_the_last_scan() {
        let (dir, app) = fixture("notes-project");
        app.scan(Some(dir.join("projects").display().to_string()))
            .unwrap();
        let none = Rule {
            dirs: vec!["out".into()],
            ..zig()
        };
        let test = app.test_rule(&none).unwrap();
        assert_eq!(test.count, 0);
        assert_eq!(
            test.notes,
            vec!["the last scan has no folder named out next to build.zig".to_string()]
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn test_rule_lists_a_home_path_with_its_portable_form() {
        let (dir, app) = fixture("home-paths");
        let home = expand_home("~").join("dclean-no-such-folder/cache");
        let other = dunce::canonicalize(&dir)
            .unwrap()
            .join("projects/web/zig-out");
        let paths = vec![home.display().to_string(), other.display().to_string()];
        let test = app.test_rule(&cache(paths)).unwrap();
        assert_eq!(
            test.home_paths,
            vec![HomePath {
                path: home.display().to_string(),
                portable: "~/dclean-no-such-folder/cache".into(),
            }]
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn export_rules_round_trip_through_rules_files() {
        let (dir, app) = fixture("export");
        let web = dunce::canonicalize(&dir).unwrap().join("projects/web");
        let logs = Rule {
            ecosystem: "web".into(),
            safety: Safety::Caution,
            docs_url: Some("https://example.com/logs".into()),
            min_age_days: 7,
            min_size: 1024,
            keep_newest: 1,
            ..cache(vec![web.join("*").display().to_string()])
        };
        app.save_rule(&zig()).unwrap();
        app.save_rule(&logs).unwrap();
        let file = dir.join("exported.toml");
        let ids = vec!["myzig".to_string(), "mycache".to_string()];
        let text = app
            .export_rules(&ids, Some(&file.display().to_string()))
            .unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), text);

        let mut config = Config::default();
        config.rules.files = vec![file.display().to_string()];
        config.rules.approved = ids;
        let loaded = crate::test_app(config, dir.join("fresh"), Arc::new(|_| {}));
        assert_eq!(loaded.rule("myzig").unwrap(), zig());
        assert_eq!(loaded.rule("mycache").unwrap(), logs);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn export_rules_fails_on_an_unknown_id_and_writes_no_file() {
        let (dir, app) = fixture("export-unknown");
        let file = dir.join("exported.toml");
        let ids = vec!["cargo".to_string(), "no-such-rule".to_string()];
        let error = app
            .export_rules(&ids, Some(&file.display().to_string()))
            .unwrap_err();
        assert!(error.message.contains("no-such-rule"), "{}", error.message);
        assert!(!file.exists());
        fs::remove_dir_all(dir).unwrap();
    }
}
