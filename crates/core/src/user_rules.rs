//! Writes, removes, and approves the rule files of the user in `rules.d`.
//!
//! Each rule that dclean writes lives alone in `rules.d/<id>.toml`. A rule from a file that holds
//! other rules, such as a team file, stays a manual edit, so dclean never drops a rule that it
//! did not write.

use std::fs;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use crate::Error;
use crate::config::RulesConfig;
use crate::rules::{
    PROPOSED_PREFIX, Rule, RuleFile, RuleOrigin, SourcedRule, read_rule_file, sourced_rules,
};

/// The TOML text of `rule`, in the form of a file in `rules.d`.
pub fn rule_toml(rule: &Rule) -> Result<String, Error> {
    rules_toml(std::slice::from_ref(rule))
}

/// The TOML text of `rules`, one `[[rule]]` table each.
pub fn rules_toml(rules: &[Rule]) -> Result<String, Error> {
    let file = RuleFile {
        rule: rules.to_vec(),
    };
    toml::to_string_pretty(&file).map_err(|e| Error::Other(e.to_string()))
}

/// The largest TOML text of rules that dclean reads for an import.
pub const MAX_RULES_TEXT: usize = 1 << 20;

/// The keys of a `[[rule]]` table.
const RULE_KEYS: &[&str] = &[
    "id",
    "name",
    "description",
    "ecosystem",
    "safety",
    "markers",
    "dirs",
    "paths",
    "clean_cmd",
    "docs_url",
    "restore",
    "enabled",
    "min_age_days",
    "min_size",
    "keep_newest",
    "command_only",
    "disposition",
];

/// The rules of a TOML text in the form of a file in `rules.d`, not yet checked with
/// [`Rule::validate`]. Refuses a text over [`MAX_RULES_TEXT`], a text that is not TOML, a text
/// without a `[[rule]]`, and an unknown key.
pub fn read_rules(text: &str) -> Result<Vec<Rule>, Error> {
    if text.len() > MAX_RULES_TEXT {
        return Err(Error::Other(format!(
            "the text has {} bytes, more than the limit of {}",
            text.len(),
            crate::format_size(MAX_RULES_TEXT as u64)
        )));
    }
    let not_toml = |e: toml::de::Error| Error::Other(format!("not a rule file: {e}"));
    let table: toml::Table = toml::from_str(text).map_err(not_toml)?;
    if let Some(key) = table.keys().find(|k| *k != "rule") {
        return Err(Error::Other(format!(
            "unknown key {key:?}: a rule file holds only [[rule]] tables"
        )));
    }
    let tables = table.get("rule").and_then(toml::Value::as_array);
    for (n, rule) in tables.into_iter().flatten().enumerate() {
        let unknown = rule
            .as_table()
            .and_then(|t| t.keys().find(|k| !RULE_KEYS.contains(&k.as_str())));
        if let Some(key) = unknown {
            return Err(Error::Other(format!(
                "[[rule]] {}: unknown field {key:?}",
                n + 1
            )));
        }
    }
    let file: RuleFile = toml::Value::Table(table).try_into().map_err(not_toml)?;
    if file.rule.is_empty() {
        return Err(Error::Other("the text holds no [[rule]]".into()));
    }
    Ok(file.rule)
}

/// The rules of a TOML text in the form of a file in `rules.d`, each one valid.
pub fn parse_rules(text: &str) -> Result<Vec<Rule>, Error> {
    let rules = read_rules(text)?;
    for rule in &rules {
        rule.validate()?;
    }
    Ok(rules)
}

/// Checks what [`save_rule`] checks, and writes nothing. Returns the origin of the rule with the
/// same id that the save replaces, if there is one.
pub fn check_save(rules_dir: &Path, rule: &Rule) -> Result<Option<RuleOrigin>, Error> {
    rule.validate()?;
    let target = own_file(&rule.id);
    let current = find(rules_dir, &rule.id)?;
    if let Some(current) = &current {
        match (current.origin, &current.file) {
            (RuleOrigin::Proposed, _) => {
                return Err(Error::Other(format!(
                    "the rule {} is a proposal: approve or discard it first",
                    rule.id
                )));
            }
            (_, Some(file)) if *file != target => return Err(other_file(&rule.id, file)),
            _ => {}
        }
    }
    holds_only(&rules_dir.join(&target), &rule.id)?;
    Ok(current.map(|c| c.origin))
}

/// Writes `rule` to `rules.d/<id>.toml`: a new rule, a change of a user rule, or an override of a
/// built-in rule. Refuses an invalid rule, a proposal, and a rule that another file defines.
pub fn save_rule(rules_dir: &Path, rule: &Rule) -> Result<PathBuf, Error> {
    check_save(rules_dir, rule)?;
    write_alone(rules_dir, &own_file(&rule.id), rule)
}

/// Writes each rule of `rules` to `rules.d/<id>.toml` after [`check_save`], in two phases: every
/// temporary file first, then the renames. A failed check or temporary write removes the
/// temporary files and saves nothing. A failed rename returns the ids already renamed into place
/// with the error.
pub fn save_rules(rules_dir: &Path, rules: &[Rule]) -> Result<(), (Vec<String>, Error)> {
    let none = |e| (Vec::new(), e);
    for rule in rules {
        check_save(rules_dir, rule).map_err(none)?;
    }
    fs::create_dir_all(rules_dir).map_err(|e| none(Error::io(rules_dir, e)))?;
    let temp = |rule: &Rule| rules_dir.join(format!(".{}.tmp", own_file(&rule.id)));
    let remove = |rules: &[Rule]| {
        for rule in rules {
            let _ = fs::remove_file(temp(rule));
        }
    };
    for (n, rule) in rules.iter().enumerate() {
        let path = temp(rule);
        let written = rule_toml(rule)
            .and_then(|text| fs::write(&path, text).map_err(|e| Error::io(&path, e)));
        if let Err(e) = written {
            remove(&rules[..n]);
            return Err(none(e));
        }
    }
    let mut saved = Vec::new();
    for (n, rule) in rules.iter().enumerate() {
        let path = rules_dir.join(own_file(&rule.id));
        if let Err(e) = fs::rename(temp(rule), &path) {
            remove(&rules[n..]);
            return Err((saved, Error::io(&path, e)));
        }
        saved.push(rule.id.clone());
    }
    Ok(())
}

/// Removes the file of a custom or proposed rule, or of an override, which brings back the
/// built-in rule. Refuses a built-in rule.
pub fn delete_rule(rules_dir: &Path, id: &str) -> Result<RuleOrigin, Error> {
    let current = find(rules_dir, id)?.ok_or_else(|| no_rule(id))?;
    let Some(file) = current.file else {
        return Err(Error::Other(format!(
            "the rule {id} is built in: switch it off instead"
        )));
    };
    let path = rules_dir.join(&file);
    holds_only(&path, id)?;
    fs::remove_file(&path).map_err(|e| Error::io(&path, e))?;
    Ok(current.origin)
}

/// Turns a proposed rule into a user rule: writes it to `rules.d/<id>.toml` with `enabled = true`
/// and removes its `proposed-*.toml` file.
pub fn approve_rule(rules_dir: &Path, id: &str) -> Result<PathBuf, Error> {
    let current = find(rules_dir, id)?.ok_or_else(|| no_rule(id))?;
    let Some(file) = current
        .file
        .filter(|_| current.origin == RuleOrigin::Proposed)
    else {
        return Err(Error::Other(format!("the rule {id} is not a proposal")));
    };
    let proposal = rules_dir.join(&file);
    holds_only(&proposal, id)?;
    let rule = Rule {
        enabled: true,
        ..current.rule
    };
    rule.validate()?;
    let written = write_alone(rules_dir, &own_file(id), &rule)?;
    fs::remove_file(&proposal).map_err(|e| Error::io(&proposal, e))?;
    Ok(written)
}

/// The file name of a proposal for `id`.
pub fn proposed_file(id: &str) -> String {
    format!("{PROPOSED_PREFIX}{id}.toml")
}

fn own_file(id: &str) -> String {
    format!("{id}.toml")
}

/// The rule `id` from the built-in rules and `rules_dir`. A package rule is not looked up:
/// dclean writes only `rules.d`, where a file overrides the package rule.
fn find(rules_dir: &Path, id: &str) -> Result<Option<SourcedRule>, Error> {
    Ok(sourced_rules(rules_dir, &RulesConfig::default())?
        .into_iter()
        .find(|s| s.rule.id == id))
}

fn no_rule(id: &str) -> Error {
    Error::Other(format!("no rule with the id {id}"))
}

fn other_file(id: &str, file: &str) -> Error {
    Error::Other(format!(
        "the rule {id} comes from rules.d/{file}, which holds other rules: edit that file"
    ))
}

/// Refuses `path` when it holds a rule other than `id`. A missing file holds none.
fn holds_only(path: &Path, id: &str) -> Result<(), Error> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    match read_rule_file(path) {
        Ok(file) if file.rule.iter().any(|r| r.id != id) => Err(other_file(id, &name)),
        Ok(_) => Ok(()),
        Err(Error::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

/// Writes `rule` alone to `rules_dir/name` through a temporary file and a rename, so a reader
/// never sees half a file.
fn write_alone(rules_dir: &Path, name: &str, rule: &Rule) -> Result<PathBuf, Error> {
    let path = rules_dir.join(name);
    holds_only(&path, &rule.id)?;
    fs::create_dir_all(rules_dir).map_err(|e| Error::io(rules_dir, e))?;
    write_atomic(&path, &rule_toml(rule)?)?;
    Ok(path)
}

/// Writes `text` to `path` through `.<name>.tmp` in the same folder and a rename, so a reader
/// never sees half a file and a failed write leaves the old file whole.
pub fn write_atomic(path: &Path, text: &str) -> Result<(), Error> {
    write_atomic_with(path, |out| out.write_all(text.as_bytes()))
}

/// As [`write_atomic`], with what `write` writes to a buffered temporary file.
pub fn write_atomic_with(
    path: &Path,
    write: impl FnOnce(&mut dyn Write) -> std::io::Result<()>,
) -> Result<(), Error> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    // The `.tmp` extension keeps the half-written file out of the rule files.
    let temp = path.with_file_name(format!(".{name}.tmp"));
    let mut out = BufWriter::new(fs::File::create(&temp).map_err(|e| Error::io(&temp, e))?);
    write(&mut out)
        .and_then(|()| out.flush())
        .map_err(|e| Error::io(&temp, e))?;
    fs::rename(&temp, path).map_err(|e| Error::io(path, e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Safety;

    fn temp(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("dclean-userrules-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn project(id: &str) -> Rule {
        Rule {
            id: id.into(),
            name: "Zig".into(),
            ecosystem: "myzig".into(),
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

    fn cache(path: &str) -> Rule {
        Rule {
            markers: vec![],
            dirs: vec![],
            paths: vec![path.into()],
            ..project("myzig-cache")
        }
    }

    fn origin(dir: &Path, id: &str) -> Option<RuleOrigin> {
        find(dir, id).unwrap().map(|s| s.origin)
    }

    #[test]
    fn rules_validate_refuses_dangerous_rules() {
        for bad in [
            "~",
            "~/",
            "/",
            "/Users",
            "/home",
            "~/../x",
            "~/.cache/*",
            "~/*/cache",
            "~/.cache/**/logs",
            "/opt/*/cache",
            "relative",
        ] {
            assert!(cache(bad).validate().is_err(), "{bad} passed");
        }
        assert!(cache("~/.cache/zig").validate().is_ok());
        assert!(cache("~/.gemini/tmp/*/logs").validate().is_ok());
        let versions = Rule {
            keep_newest: 1,
            ..cache("~/.local/share/tool/versions/*")
        };
        assert!(versions.validate().is_ok());
        let mut rule = project("../evil");
        assert!(rule.validate().is_err(), "an id with ../ passed");
        rule.id = "myzig".into();
        rule.dirs = vec!["..".into()];
        assert!(rule.validate().is_err(), "a dir .. passed");
        rule.dirs = vec!["a/b".into()];
        assert!(rule.validate().is_err(), "a dir with / passed");
        rule.dirs = vec![];
        assert!(
            rule.validate().is_err(),
            "a project rule without dirs passed"
        );
        let both = Rule {
            paths: vec!["~/.zig".into()],
            ..project("myzig")
        };
        assert!(
            both.validate().is_err(),
            "a rule with markers and paths passed"
        );
    }

    #[test]
    fn rules_save_writes_own_file_and_delete_resets_an_override() {
        let dir = temp("save");
        save_rule(&dir, &project("myzig")).unwrap();
        assert!(dir.join("myzig.toml").is_file());
        assert_eq!(origin(&dir, "myzig"), Some(RuleOrigin::Custom));

        let cargo = Rule {
            safety: Safety::Caution,
            ..find(&dir, "cargo").unwrap().unwrap().rule
        };
        save_rule(&dir, &cargo).unwrap();
        assert_eq!(origin(&dir, "cargo"), Some(RuleOrigin::Override));
        assert_eq!(delete_rule(&dir, "cargo").unwrap(), RuleOrigin::Override);
        assert_eq!(origin(&dir, "cargo"), Some(RuleOrigin::Builtin));

        assert!(
            delete_rule(&dir, "cargo").is_err(),
            "a built-in rule was deleted"
        );
        assert_eq!(delete_rule(&dir, "myzig").unwrap(), RuleOrigin::Custom);
        assert_eq!(origin(&dir, "myzig"), None);
        assert!(save_rule(&dir, &cache("~")).is_err());
        assert_eq!(
            fs::read_dir(&dir).unwrap().count(),
            0,
            "a refused rule wrote a file"
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn rules_of_a_shared_file_are_not_written_or_deleted() {
        let dir = temp("shared");
        let file = RuleFile {
            rule: vec![project("myzig"), project("odin")],
        };
        fs::write(dir.join("team.toml"), toml::to_string(&file).unwrap()).unwrap();
        assert!(save_rule(&dir, &project("myzig")).is_err());
        assert!(delete_rule(&dir, "myzig").is_err());
        assert!(dir.join("team.toml").is_file());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn rules_approve_turns_a_proposal_into_a_rule_that_is_on() {
        let dir = temp("approve");
        let proposal = Rule {
            enabled: false,
            ..project("myzig")
        };
        fs::write(
            dir.join(proposed_file("myzig")),
            rule_toml(&proposal).unwrap(),
        )
        .unwrap();
        assert_eq!(origin(&dir, "myzig"), Some(RuleOrigin::Proposed));
        assert!(
            save_rule(&dir, &project("myzig")).is_err(),
            "a proposal was edited"
        );

        approve_rule(&dir, "myzig").unwrap();
        let approved = find(&dir, "myzig").unwrap().unwrap();
        assert_eq!(approved.origin, RuleOrigin::Custom);
        assert!(approved.rule.enabled);
        assert!(!dir.join(proposed_file("myzig")).exists());
        assert!(
            approve_rule(&dir, "myzig").is_err(),
            "a rule that is not a proposal was approved"
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn rules_export_and_parse_round_trip() {
        let rule = project("myzig");
        let text = rule_toml(&rule).unwrap();
        assert_eq!(parse_rules(&text).unwrap(), vec![rule]);
        assert!(parse_rules("").is_err());
        assert!(parse_rules(&rule_toml(&cache("/")).unwrap()).is_err());
    }

    #[test]
    fn read_rules_knows_every_field_of_a_rule_and_refuses_others() {
        let full = Rule {
            clean_cmd: Some("zig clean".into()),
            docs_url: Some("https://ziglang.org".into()),
            description: Some("Zig keeps its build output here.".into()),
            min_age_days: 1,
            min_size: 1,
            keep_newest: 1,
            command_only: true,
            disposition: Some(crate::Disposition {
                source: Some("https://ziglang.org".into()),
                ..Default::default()
            }),
            ..project("myzig")
        };
        let text = rule_toml(&full).unwrap();
        let table: toml::Table = toml::from_str(&text).unwrap();
        let mut keys: Vec<&str> = table["rule"][0]
            .as_table()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        let mut known = RULE_KEYS.to_vec();
        known.sort_unstable();
        assert_eq!(keys, known);
        assert_eq!(read_rules(&text).unwrap(), vec![full]);

        let typo = text.replace("min_size", "minsize");
        assert!(
            read_rules(&typo)
                .unwrap_err()
                .to_string()
                .contains("minsize")
        );
        assert!(read_rules(&format!("x = 1\n{text}")).is_err());
        assert!(read_rules(&" ".repeat(MAX_RULES_TEXT + 1)).is_err());
    }
}
