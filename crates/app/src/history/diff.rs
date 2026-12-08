//! `scan_diff`: the newest snapshot of a root in `scan_snapshots` against the one before it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

use rusqlite::params;

use super::{Projects, Store};
use crate::{Delta, DeltaStatus, GroupDelta, ScanDiff, rfc3339};

pub(super) const NO_SCAN: &str = "No scan of this folder yet.";
const NO_PREVIOUS: &str = "Only one scan of this folder: scan it again later to compare.";
const RULES_CHANGED: &str = "The rules or the protected and ignored folders changed between the two scans, so a change can come from the rules and not from the disk.";
const RULES_UNKNOWN: &str = "The previous scan has no record of its rules, so a change can come from the rules and not from the disk.";

/// One row of `scan_snapshots`.
pub(super) struct Row {
    pub at: u64,
    pub total_bytes: u64,
    pub cleanable_bytes: u64,
    pub ecosystems: BTreeMap<String, u64>,
    pub projects: Projects,
    pub rules_hash: String,
}

impl Row {
    /// The columns `at, total_bytes, cleanable_bytes, ecosystems, projects, rules_hash`.
    pub(super) fn read(r: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            at: r.get(0)?,
            total_bytes: r.get(1)?,
            cleanable_bytes: r.get(2)?,
            ecosystems: json_column(r, 3)?,
            projects: json_column(r, 4)?,
            rules_hash: r.get(5)?,
        })
    }
}

impl Store {
    pub fn scan_diff(&self, root: &Path) -> Result<ScanDiff, rusqlite::Error> {
        let root_text = root.display().to_string();
        let rows = match &self.db {
            None => Vec::new(),
            Some(db) => db
                .prepare_cached(
                    "SELECT at, total_bytes, cleanable_bytes, ecosystems, projects, rules_hash
                     FROM scan_snapshots WHERE root = ?1 ORDER BY at DESC, id DESC LIMIT 2",
                )?
                .query_map(params![root_text], Row::read)?
                .collect::<Result<_, _>>()?,
        };
        Ok(compare(root_text, &rows))
    }
}

fn json_column<T: serde::de::DeserializeOwned>(
    row: &rusqlite::Row<'_>,
    i: usize,
) -> rusqlite::Result<T> {
    let text: String = row.get(i)?;
    serde_json::from_str(&text).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(i, rusqlite::types::Type::Text, e.into())
    })
}

/// `rows` holds the newest snapshot first, then the one before it.
fn compare(root: String, rows: &[Row]) -> ScanDiff {
    let at = |row: &Row| rfc3339(UNIX_EPOCH + Duration::from_secs(row.at));
    let [current, previous, ..] = rows else {
        return ScanDiff {
            root,
            current_at: rows.first().map(at),
            previous_at: None,
            reason: Some(
                if rows.is_empty() {
                    NO_SCAN
                } else {
                    NO_PREVIOUS
                }
                .into(),
            ),
            caution: None,
            total: None,
            cleanable: None,
            by_ecosystem: Vec::new(),
            by_project: Vec::new(),
        };
    };
    let caution = if previous.rules_hash.is_empty() {
        Some(RULES_UNKNOWN)
    } else if previous.rules_hash != current.rules_hash {
        Some(RULES_CHANGED)
    } else {
        None
    };
    let project_bytes = |p: &Projects| -> BTreeMap<String, u64> {
        p.iter()
            .map(|(k, (bytes, _))| (k.clone(), *bytes))
            .collect()
    };
    ScanDiff {
        root,
        current_at: Some(at(current)),
        previous_at: Some(at(previous)),
        reason: None,
        caution: caution.map(Into::into),
        total: Some(delta(current.total_bytes, previous.total_bytes)),
        cleanable: Some(delta(current.cleanable_bytes, previous.cleanable_bytes)),
        by_ecosystem: groups(&current.ecosystems, &previous.ecosystems),
        by_project: groups(
            &project_bytes(&current.projects),
            &project_bytes(&previous.projects),
        ),
    }
}

pub(super) fn delta(current: u64, previous: u64) -> Delta {
    let change = i64::try_from(i128::from(current) - i128::from(previous)).unwrap_or(i64::MAX);
    Delta {
        current,
        previous,
        change,
        #[expect(clippy::cast_precision_loss, reason = "a percent needs no exact bytes")]
        percent: (previous > 0).then(|| change as f64 * 100.0 / previous as f64),
    }
}

/// Each key of either map, largest change first, then by key.
fn groups(current: &BTreeMap<String, u64>, previous: &BTreeMap<String, u64>) -> Vec<GroupDelta> {
    let keys: BTreeSet<&String> = current.keys().chain(previous.keys()).collect();
    let mut groups: Vec<GroupDelta> = keys
        .into_iter()
        .map(|key| {
            let (now, before) = (current.get(key), previous.get(key));
            let delta = delta(now.copied().unwrap_or(0), before.copied().unwrap_or(0));
            let status = match (now, before) {
                (Some(_), None) => DeltaStatus::New,
                (None, _) => DeltaStatus::Gone,
                _ if delta.change > 0 => DeltaStatus::Grown,
                _ if delta.change < 0 => DeltaStatus::Reduced,
                _ => DeltaStatus::Unchanged,
            };
            GroupDelta {
                key: key.clone(),
                status,
                delta,
            }
        })
        .collect();
    groups.sort_by_key(|g| std::cmp::Reverse(g.delta.change.unsigned_abs()));
    groups
}

#[cfg(test)]
mod tests {
    use super::super::Snapshot;
    use super::*;

    fn snapshot<'a>(
        root: &'a Path,
        cleanable: u64,
        ecosystems: &[(&str, u64)],
        projects: &[(&str, u64)],
        rules_hash: &str,
    ) -> Snapshot<'a> {
        Snapshot {
            root,
            total_bytes: cleanable * 10,
            cleanable_bytes: cleanable,
            candidates: 1,
            ecosystems: ecosystems.iter().map(|(k, v)| ((*k).into(), *v)).collect(),
            projects: projects
                .iter()
                .map(|(k, v)| ((*k).into(), (*v, 0)))
                .collect(),
            rules_hash: rules_hash.into(),
        }
    }

    fn group<'a>(groups: &'a [GroupDelta], key: &str) -> &'a GroupDelta {
        groups.iter().find(|g| g.key == key).unwrap()
    }

    #[test]
    fn scan_diff_has_a_reason_without_two_scans_of_the_root() {
        let store = Store::open_memory();
        let root = Path::new("/r");
        let none = store.scan_diff(root).unwrap();
        store.snapshot(&snapshot(root, 10, &[], &[], "h"));
        // A scan of another root is not a previous scan of this one.
        store.snapshot(&snapshot(Path::new("/other"), 10, &[], &[], "h"));
        let one = store.scan_diff(root).unwrap();

        assert_eq!(none.reason.as_deref(), Some(NO_SCAN));
        assert_eq!(none.current_at, None);
        assert_eq!(one.reason.as_deref(), Some(NO_PREVIOUS));
        assert!(one.current_at.is_some());
        assert_eq!(one.total, None);
        assert!(one.by_ecosystem.is_empty() && one.by_project.is_empty());
    }

    #[test]
    fn scan_diff_compares_totals_ecosystems_and_projects() {
        let store = Store::open_memory();
        let root = Path::new("/r");
        store.snapshot(&snapshot(
            root,
            100,
            &[("Rust", 60), ("JavaScript", 40), ("Go", 0)],
            &[("/r/a", 60), ("/r/b", 40), ("/r/old", 5)],
            "h",
        ));
        store.snapshot(&snapshot(
            root,
            130,
            &[("Rust", 90), ("JavaScript", 30), ("Go", 0), ("Python", 10)],
            &[("/r/a", 90), ("/r/b", 30), ("/r/new", 10)],
            "h",
        ));
        let diff = store.scan_diff(root).unwrap();

        assert_eq!(diff.reason, None);
        assert_eq!(diff.caution, None);
        let cleanable = diff.cleanable.unwrap();
        assert_eq!((cleanable.current, cleanable.previous), (130, 100));
        assert_eq!(cleanable.change, 30);
        assert_eq!(cleanable.percent, Some(30.0));
        assert_eq!(diff.total.unwrap().change, 300);

        let rust = group(&diff.by_ecosystem, "Rust");
        assert_eq!(rust.status, DeltaStatus::Grown);
        assert_eq!(rust.delta.percent, Some(50.0));
        let js = group(&diff.by_ecosystem, "JavaScript");
        assert_eq!((js.status, js.delta.change), (DeltaStatus::Reduced, -10));
        let python = group(&diff.by_ecosystem, "Python");
        assert_eq!(python.status, DeltaStatus::New);
        assert_eq!(python.delta.percent, None, "a zero baseline has no percent");
        assert_eq!(
            group(&diff.by_ecosystem, "Go").status,
            DeltaStatus::Unchanged
        );
        assert_eq!(diff.by_ecosystem[0].key, "Rust", "largest change first");

        assert_eq!(group(&diff.by_project, "/r/a").delta.change, 30);
        assert_eq!(group(&diff.by_project, "/r/b").delta.change, -10);
        assert_eq!(group(&diff.by_project, "/r/new").status, DeltaStatus::New);
        let old = group(&diff.by_project, "/r/old");
        assert_eq!((old.status, old.delta.current), (DeltaStatus::Gone, 0));
    }

    #[test]
    fn scan_diff_cautions_when_the_rules_changed_or_are_unknown() {
        let store = Store::open_memory();
        let (a, b) = (Path::new("/a"), Path::new("/b"));
        store.snapshot(&snapshot(a, 10, &[], &[], "h1"));
        store.snapshot(&snapshot(a, 10, &[], &[], "h2"));
        store.snapshot(&snapshot(b, 10, &[], &[], ""));
        store.snapshot(&snapshot(b, 10, &[], &[], "h1"));

        let changed = store.scan_diff(a).unwrap();
        let unknown = store.scan_diff(b).unwrap();

        assert_eq!(changed.caution.as_deref(), Some(RULES_CHANGED));
        assert_eq!(unknown.caution.as_deref(), Some(RULES_UNKNOWN));
        assert!(changed.cleanable.is_some(), "the numbers stay");
    }
}
