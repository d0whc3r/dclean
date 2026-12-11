//! `check_alerts`: the growth alerts of `config.toml` against the scan history. It reads
//! `scan_snapshots` and writes nothing.

use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

use dclean_core::{AlertRule, AlertScope, expand_home};
use rusqlite::params;

use super::Store;
use super::diff::{NO_SCAN, Row, delta};
use crate::{Alert, AlertCheck, rfc3339};

const NO_BASELINE: &str =
    "No earlier scan of this folder with the same rules: scan it again later to compare.";
const RULES_UNKNOWN: &str =
    "The newest scan has no record of its rules, so no scan can be compared with it.";

impl Store {
    /// `rules` against the newest scan of `root` and the newest earlier scan of `root` with the
    /// same rules.
    pub fn check_alerts(
        &self,
        root: &Path,
        rules: &[AlertRule],
    ) -> Result<AlertCheck, rusqlite::Error> {
        let root_text = root.display().to_string();
        // ponytail: compares only with the newest compatible scan, so slow growth over many scans
        // never alerts; a `window_days` key on the rule would pick an older baseline.
        let rows: Vec<Row> = match &self.db {
            None => Vec::new(),
            Some(db) => db
                .prepare_cached(
                    "SELECT at, total_bytes, cleanable_bytes, ecosystems, projects, rules_hash, groups
                     FROM scan_snapshots
                     WHERE root = ?1 AND rules_hash = (
                         SELECT rules_hash FROM scan_snapshots WHERE root = ?1
                         ORDER BY at DESC, id DESC LIMIT 1)
                     ORDER BY at DESC, id DESC LIMIT 2",
                )?
                .query_map(params![root_text], Row::read)?
                .collect::<Result<_, _>>()?,
        };
        Ok(evaluate(root, &rows, rules))
    }
}

/// `rows` holds the newest scan first, then the newest earlier scan with its `rules_hash`.
fn evaluate(root: &Path, rows: &[Row], rules: &[AlertRule]) -> AlertCheck {
    let at = |row: &Row| rfc3339(UNIX_EPOCH + Duration::from_secs(row.at));
    let mut check = AlertCheck {
        root: root.display().to_string(),
        current_at: rows.first().map(at),
        baseline_at: None,
        reason: None,
        alerts: Vec::new(),
    };
    let reason = match rows {
        [] => NO_SCAN,
        [current, ..] if current.rules_hash.is_empty() => RULES_UNKNOWN,
        [_] => NO_BASELINE,
        [current, baseline, ..] => {
            check.baseline_at = Some(at(baseline));
            check.alerts = rules
                .iter()
                .filter(|r| r.enabled && applies_to(r, root))
                .filter_map(|r| fired(r, root, current, baseline))
                .collect();
            return check;
        }
    };
    check.reason = Some(reason.into());
    check
}

fn applies_to(rule: &AlertRule, root: &Path) -> bool {
    rule.root.as_deref().is_none_or(|r| {
        let path = expand_home(r);
        dunce::canonicalize(&path).unwrap_or(path) == root
    })
}

fn fired(rule: &AlertRule, root: &Path, current: &Row, baseline: &Row) -> Option<Alert> {
    let key = rule.key.as_deref().unwrap_or_default();
    let project = expand_home(key).display().to_string();
    let bytes = |row: &Row| match rule.scope {
        AlertScope::Total => Some(row.total_bytes),
        AlertScope::Cleanable => Some(row.cleanable_bytes),
        AlertScope::Ecosystem => row.ecosystems.get(key).copied(),
        AlertScope::Project => row.projects.get(&project).map(|(b, _)| *b),
    };
    let (now, before) = (bytes(current), bytes(baseline));
    if now.is_none() && before.is_none() {
        return None;
    }
    let d = delta(now.unwrap_or(0), before.unwrap_or(0));
    let by_bytes = rule
        .growth_bytes
        .is_some_and(|t| u64::try_from(d.change).is_ok_and(|c| c >= t));
    let by_percent = rule
        .growth_percent
        .zip(d.percent)
        .is_some_and(|(t, p)| p >= t);
    if d.change <= 0 || !(by_bytes || by_percent) {
        return None;
    }
    let root = shell_word(&root.display().to_string());
    let command = match rule.scope {
        AlertScope::Total | AlertScope::Cleanable => format!("dclean diff {root}"),
        AlertScope::Ecosystem => format!("dclean scan {root} --ecosystem {}", shell_word(key)),
        AlertScope::Project => format!("dclean scan {}", shell_word(&project)),
    };
    Some(Alert {
        rule_id: rule.id.clone(),
        scope: rule.scope,
        // A project path with `~/` expanded, as the snapshot holds it.
        key: match rule.scope {
            AlertScope::Project => Some(project),
            _ => rule.key.clone(),
        },
        baseline: d.previous,
        current: d.current,
        change: d.change,
        percent: d.percent,
        growth_bytes: rule.growth_bytes,
        growth_percent: rule.growth_percent,
        command,
    })
}

/// `word` as one shell word: as is when it is safe, else in single quotes.
fn shell_word(word: &str) -> String {
    let safe = |c: char| c.is_ascii_alphanumeric() || "/._-+:@%=,".contains(c);
    if !word.is_empty() && word.chars().all(safe) {
        word.into()
    } else {
        format!("'{}'", word.replace('\'', r"'\''"))
    }
}

#[cfg(test)]
mod tests {
    use super::super::Snapshot;
    use super::*;

    fn scan(store: &Store, root: &Path, total: u64, rust: Option<u64>, rules_hash: &str) {
        store.snapshot(&Snapshot {
            root,
            total_bytes: total,
            cleanable_bytes: rust.unwrap_or(0),
            candidates: 1,
            ecosystems: rust.map(|b| ("Rust".into(), b)).into_iter().collect(),
            projects: rust
                .map(|b| ("/r/app".into(), (b, 0)))
                .into_iter()
                .collect(),
            groups: std::collections::BTreeMap::new(),
            rules_hash: rules_hash.into(),
            experiments: std::collections::BTreeMap::new(),
        });
    }

    fn rule(id: &str, scope: AlertScope, bytes: Option<u64>, percent: Option<f64>) -> AlertRule {
        AlertRule {
            id: id.into(),
            scope,
            key: match scope {
                AlertScope::Ecosystem => Some("Rust".into()),
                AlertScope::Project => Some("/r/app".into()),
                _ => None,
            },
            growth_bytes: bytes,
            growth_percent: percent,
            ..AlertRule::default()
        }
    }

    fn ids(check: &AlertCheck) -> Vec<&str> {
        check.alerts.iter().map(|a| a.rule_id.as_str()).collect()
    }

    const ROOT: &str = "/r";

    #[test]
    fn alerts_fire_when_growth_crosses_the_threshold() {
        let store = Store::open_memory();
        let root = Path::new(ROOT);
        scan(&store, root, 1000, Some(100), "h");
        scan(&store, root, 1100, Some(150), "h");
        let rules = [
            rule("total-at", AlertScope::Total, Some(100), None),
            rule("total-above", AlertScope::Total, Some(101), None),
            rule("rust-pct", AlertScope::Ecosystem, None, Some(50.0)),
            rule("rust-high", AlertScope::Ecosystem, Some(1000), Some(60.0)),
            rule("app", AlertScope::Project, Some(1000), Some(10.0)),
            rule("clean", AlertScope::Cleanable, Some(50), None),
        ];
        let check = store.check_alerts(root, &rules).unwrap();

        assert_eq!(check.reason, None);
        assert!(check.baseline_at.is_some() && check.current_at.is_some());
        assert_eq!(ids(&check), ["total-at", "rust-pct", "app", "clean"]);
        let rust = &check.alerts[1];
        assert_eq!(
            (rust.baseline, rust.current, rust.change, rust.percent),
            (100, 150, 50, Some(50.0))
        );
        assert_eq!(
            (rust.key.as_deref(), rust.growth_percent),
            (Some("Rust"), Some(50.0))
        );
        assert_eq!(rust.command, "dclean scan /r --ecosystem Rust");
        assert_eq!(check.alerts[0].command, "dclean diff /r");
        assert_eq!(check.alerts[2].command, "dclean scan /r/app");
    }

    #[test]
    fn alerts_reset_after_a_scan_without_growth() {
        let store = Store::open_memory();
        let root = Path::new(ROOT);
        let rules = [rule("total", AlertScope::Total, Some(100), None)];
        scan(&store, root, 1000, None, "h");
        scan(&store, root, 2000, None, "h");
        let grown = store.check_alerts(root, &rules).unwrap();
        scan(&store, root, 2000, None, "h");
        let steady = store.check_alerts(root, &rules).unwrap();
        scan(&store, root, 500, None, "h");
        let shrunk = store.check_alerts(root, &rules).unwrap();

        assert_eq!(ids(&grown), ["total"]);
        assert!(steady.alerts.is_empty() && steady.reason.is_none());
        assert!(shrunk.alerts.is_empty(), "only growth alerts");
    }

    #[test]
    fn alerts_repeated_scans_compare_with_the_newest_compatible_baseline() {
        let store = Store::open_memory();
        let root = Path::new(ROOT);
        let rules = [rule("total", AlertScope::Total, Some(100), None)];
        scan(&store, root, 1000, None, "h");
        scan(&store, root, 1060, None, "h");
        scan(&store, root, 1120, None, "h");
        let small_steps = store.check_alerts(root, &rules).unwrap();
        // A scan under other rules sits between, and is skipped.
        scan(&store, root, 9000, None, "other");
        scan(&store, root, 1230, None, "h");
        let skip_other = store.check_alerts(root, &rules).unwrap();

        assert!(
            small_steps.alerts.is_empty(),
            "60 bytes per scan stays below 100"
        );
        let alert = &skip_other.alerts[0];
        assert_eq!((alert.baseline, alert.current), (1120, 1230));
    }

    #[test]
    fn alerts_missing_data_gives_no_alert() {
        let store = Store::open_memory();
        let root = Path::new(ROOT);
        let rules = [
            rule("total", AlertScope::Total, Some(1), None),
            rule("rust-pct", AlertScope::Ecosystem, None, Some(1.0)),
            rule("rust-bytes", AlertScope::Ecosystem, Some(1), None),
        ];
        let none = store.check_alerts(root, &rules).unwrap();
        scan(&store, root, 1000, None, "h");
        let one = store.check_alerts(root, &rules).unwrap();
        scan(&store, root, 1000, Some(500), "h");
        let new_key = store.check_alerts(root, &rules).unwrap();
        scan(&store, root, 1000, None, "h");
        scan(&store, root, 1000, None, "h");
        let absent = store.check_alerts(root, &rules).unwrap();

        assert_eq!(none.reason.as_deref(), Some(NO_SCAN));
        assert_eq!(none.current_at, None);
        assert_eq!(one.reason.as_deref(), Some(NO_BASELINE));
        assert!(none.alerts.is_empty() && one.alerts.is_empty());
        assert_eq!(
            ids(&new_key),
            ["rust-bytes"],
            "a zero baseline has no percent"
        );
        assert!(absent.alerts.is_empty() && absent.reason.is_none());
    }

    #[test]
    fn alerts_incompatible_baseline_gives_no_alert() {
        let store = Store::open_memory();
        let root = Path::new(ROOT);
        let rules = [rule("total", AlertScope::Total, Some(1), None)];
        scan(&store, root, 1000, None, "h1");
        scan(&store, root, 5000, None, "h2");
        let changed = store.check_alerts(root, &rules).unwrap();
        scan(&store, Path::new("/other"), 1, None, "h3");
        scan(&store, root, 9000, None, "");
        scan(&store, root, 9500, None, "");
        let unknown = store.check_alerts(root, &rules).unwrap();

        assert_eq!(changed.reason.as_deref(), Some(NO_BASELINE));
        assert!(changed.alerts.is_empty() && changed.baseline_at.is_none());
        assert_eq!(unknown.reason.as_deref(), Some(RULES_UNKNOWN));
        assert!(unknown.alerts.is_empty());
    }

    #[test]
    fn alerts_disabled_or_absent_rules_never_alert() {
        let store = Store::open_memory();
        let root = Path::new(ROOT);
        scan(&store, root, 1000, None, "h");
        scan(&store, root, 9000, None, "h");
        let off = AlertRule {
            enabled: false,
            ..rule("off", AlertScope::Total, Some(1), None)
        };
        let elsewhere = AlertRule {
            root: Some("/elsewhere".into()),
            ..rule("elsewhere", AlertScope::Total, Some(1), None)
        };
        let here = AlertRule {
            root: Some(ROOT.into()),
            ..rule("here", AlertScope::Total, Some(1), None)
        };

        assert!(store.check_alerts(root, &[]).unwrap().alerts.is_empty());
        let check = store.check_alerts(root, &[off, elsewhere, here]).unwrap();
        assert_eq!(ids(&check), ["here"]);
    }

    #[test]
    fn shell_word_quotes_only_when_needed() {
        assert_eq!(shell_word("/r/my-app_1"), "/r/my-app_1");
        assert_eq!(shell_word("/r/it's here"), r"'/r/it'\''s here'");
    }
}
