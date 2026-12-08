//! The rules: their list with origin, and the changes of the rule files in `rules.d`.

use dclean_core::{
    Rule, all_rules, approve_rule, cache_candidates, delete_rule, parse_rules, project_candidates,
    rule_toml, save_rule, sourced_rules,
};

use crate::{App, AppError, RuleKind, RuleMatch, RuleTest, RuleView};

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
                let found = st
                    .found
                    .iter()
                    .chain(&st.caches)
                    .filter(|c| c.rule_id == r.id);
                let (found_count, found_bytes) =
                    found.fold((0, 0), |(n, b), c| (n + 1, b + c.size));
                RuleView {
                    enabled: r.is_on(&st.config.rules.disabled),
                    kind: if r.is_project_rule() {
                        RuleKind::Project
                    } else {
                        RuleKind::Cache
                    },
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
                    restore: r.restore,
                    min_age_days: r.min_age_days,
                    min_size: r.min_size,
                    keep_newest: r.keep_newest,
                    command_only: r.command_only,
                    found_bytes,
                    found_count,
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

    /// The TOML text of a rule, in the form of a file in `rules.d`.
    pub fn export_rule(&self, id: &str) -> Result<String, AppError> {
        Ok(rule_toml(&self.rule(id)?)?)
    }

    /// Saves each rule of a TOML text. Checks every rule before it writes the first one.
    /// Returns the ids of the saved rules.
    pub fn import_rules(&self, text: &str) -> Result<Vec<String>, AppError> {
        let rules = parse_rules(text)?;
        let _write = self.lock_config_write();
        for rule in &rules {
            save_rule(&self.rules_dir(), rule)?;
        }
        let ids: Vec<&str> = rules.iter().map(|r| r.id.as_str()).collect();
        self.rules_changed(&ids)?;
        Ok(rules.into_iter().map(|r| r.id).collect())
    }

    /// What a draft rule finds now, without a write: a project rule in the tree of the last scan,
    /// a cache rule at its paths on disk.
    pub fn test_rule(&self, rule: &Rule) -> Result<RuleTest, AppError> {
        rule.validate()?;
        let draft = std::slice::from_ref(rule);
        let (found, scanned) = if rule.is_project_rule() {
            let st = self.lock();
            match &st.tree {
                // ponytail: matches under the state lock, like a scan result; move the tree into
                // an Arc if a preview on a huge tree blocks other calls.
                Some(tree) => (project_candidates(tree, draft, &st.config), true),
                None => (Vec::new(), false),
            }
        } else {
            let config = self.lock().config.clone();
            (cache_candidates(draft, &config), true)
        };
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
            st.rules = Some(rules);
            st.cache_epoch += 1;
            st.update_summary();
            st.app_state()
        };
        (self.0.emit)(crate::Event::StateUpdated(state));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::Arc;

    use dclean_core::{Config, RuleOrigin, Safety, proposed_file, rule_toml};

    use super::*;

    fn fixture(name: &str) -> (PathBuf, App) {
        let dir =
            std::env::temp_dir().join(format!("dclean-app-rules-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("projects/web/zig-out")).unwrap();
        fs::write(dir.join("projects/web/build.zig"), "").unwrap();
        fs::write(dir.join("projects/web/zig-out/bin"), vec![1u8; 8 << 10]).unwrap();
        let app = App::new(Config::default(), dir.join("config"), Arc::new(|_| {}));
        (dir, app)
    }

    fn zig() -> Rule {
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
            restore: "zig build".into(),
            enabled: true,
            min_age_days: 0,
            min_size: 0,
            keep_newest: 0,
            command_only: false,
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
        assert!(app.export_rule("myzig").unwrap().contains("id = \"myzig\""));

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
        let app = App::new(config.clone(), dir.join("config"), Arc::new(|_| {}));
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
        let removed = App::new(config, dir.join("config"), Arc::new(|_| {}));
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
        let app = App::new(config.clone(), dir.join("config"), Arc::new(|_| {}));

        let off = view(&app, "myzig").unwrap();
        assert_eq!(off.origin, RuleOrigin::External);
        assert_eq!(off.file, Some(file.display().to_string()));
        assert!(!off.enabled);
        app.set_rule_enabled("myzig", true).unwrap();
        assert!(view(&app, "myzig").unwrap().enabled);
        let saved = Config::load_from(&dir.join("config")).unwrap();
        assert_eq!(saved.rules.approved, vec!["myzig".to_string()]);

        config.rules.files.clear();
        let removed = App::new(config, dir.join("config"), Arc::new(|_| {}));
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
        assert_eq!(app.import_rules(&text).unwrap(), vec!["myodin".to_string()]);
        assert!(view(&app, "myodin").is_some());
        assert!(app.import_rules("[[rule]]\nid = \"x\"").is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
