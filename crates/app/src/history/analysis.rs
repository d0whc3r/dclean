//! `analysis`: the metrics of the Analysis section over `events` and `scan_snapshots`.
//! `docs/api.md` defines each metric.

use std::collections::BTreeMap;
use std::path::Path;

use rusqlite::{Connection, ToSql, params_from_iter};

use super::{Experiments, Projects, Store, method_name, time};
use crate::{
    Analysis, AnalysisFilter, DayFreed, GroupTotal, Recommendation, RecommendationKind, Regrowth,
    RuleFailures, StaleExperiment, StaleProject,
};

/// A project with artifacts and no change for this many days is stale.
// ponytail: a fixed threshold and the mtime of the project folder and its marker only; make it a filter, or walk the project, if users ask.
pub(crate) const STALE_DAYS: u64 = 30;
/// Regrowth and stale projects below this size give no recommendation.
const RECOMMEND_BYTES: u64 = 100 << 20;
/// A rule with this many failures gives a recommendation.
const RECOMMEND_FAILURES: u32 = 3;
/// The longest lists: projects, regrowth, and stale projects.
const TOP: usize = 20;

/// The filter of `events`, with parameters `?1` to `?7`.
const WHERE: &str = "WHERE (?1 IS NULL OR at >= ?1) AND (?2 IS NULL OR at < ?2)
    AND (?3 IS NULL OR method = ?3) AND (?4 IS NULL OR ecosystem = ?4)
    AND (?5 IS NULL OR rule_id = ?5) AND (?6 IS NULL OR ok = ?6)
    AND (?7 IS NULL OR instr(project, ?7) > 0)";

impl Store {
    /// The metrics of `filter`; `now` is the Unix time for the age of a stale project.
    pub fn analysis(&self, f: &AnalysisFilter, now: u64) -> Result<Analysis, rusqlite::Error> {
        let Some(db) = &self.db else {
            return Ok(Analysis::default());
        };
        let p: [&dyn ToSql; 7] = [
            &f.since,
            &f.until,
            &f.method.map(method_name),
            &f.ecosystem,
            &f.rule_id,
            &f.ok,
            &f.project,
        ];
        let q = |sql: &str| sql.replace("{WHERE}", WHERE);
        let (freed_bytes, cleanups, failures) = db.query_row(
            &q(
                "SELECT COALESCE(SUM(CASE WHEN ok THEN freed_bytes END), 0), COUNT(*),
                    COALESCE(SUM(NOT ok), 0) FROM events {WHERE}",
            ),
            params_from_iter(p),
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        let by_day = db
            .prepare(&q("SELECT date(at, 'unixepoch') AS d,
                     COALESCE(SUM(CASE WHEN ok THEN freed_bytes END), 0),
                     COALESCE(SUM(CASE WHEN ok AND method = 'trash' THEN freed_bytes END), 0),
                     COALESCE(SUM(CASE WHEN ok AND method = 'command' THEN freed_bytes END), 0),
                     SUM(ok), SUM(NOT ok)
                 FROM events {WHERE} GROUP BY d ORDER BY d"))?
            .query_map(params_from_iter(p), |r| {
                Ok(DayFreed {
                    day: r.get(0)?,
                    freed_bytes: r.get(1)?,
                    trashed_bytes: r.get(2)?,
                    command_bytes: r.get(3)?,
                    cleanups: r.get(4)?,
                    failures: r.get(5)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        let group = |key: &str, limit: i64| -> Result<Vec<GroupTotal>, rusqlite::Error> {
            db.prepare(&q(&format!(
                "SELECT {key}, COALESCE(SUM(CASE WHEN ok THEN freed_bytes END), 0), COUNT(*),
                     SUM(NOT ok) FROM events {{WHERE}} AND {key} IS NOT NULL
                 GROUP BY {key} ORDER BY 2 DESC, 1 LIMIT {limit}"
            )))?
            .query_map(params_from_iter(p), |r| {
                Ok(GroupTotal {
                    key: r.get(0)?,
                    freed_bytes: r.get(1)?,
                    cleanups: r.get(2)?,
                    failures: r.get(3)?,
                })
            })?
            .collect()
        };
        // With one max(), SQLite takes the bare columns from the row of the max: the last failure.
        let failing_rules = db
            .prepare(&q(
                "SELECT rule_id, SUM(NOT ok) AS f, COUNT(*), error, path,
                     MAX(CASE WHEN NOT ok THEN id END)
                 FROM events {WHERE} GROUP BY rule_id HAVING f > 0 ORDER BY f DESC, rule_id",
            ))?
            .query_map(params_from_iter(p), |r| {
                Ok(RuleFailures {
                    rule_id: r.get(0)?,
                    failures: r.get(1)?,
                    cleanups: r.get(2)?,
                    last_error: r.get(3)?,
                    last_path: r.get(4)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let regrowth = regrowth(db, &q, p)?;
        let stale = stale(db, f.project.as_deref(), now)?;
        Ok(Analysis {
            recommendations: recommend(&regrowth, &failing_rules, &stale),
            freed_bytes,
            cleanups,
            failures,
            by_day,
            by_ecosystem: group("ecosystem", -1)?,
            by_project: group("project", TOP as i64)?,
            failing_rules,
            regrowth,
            stale,
            stale_experiments: stale_experiments(db, f.project.as_deref(), now)?,
            ecosystems: distinct(db, "ecosystem")?,
            rule_ids: distinct(db, "rule_id")?,
        })
    }
}

/// Each project with a successful clean in the filter, and its cleanable bytes in the newest
/// later scan of a root that holds it. A project missing from that scan did not regrow.
// ponytail: reads every snapshot after the earliest clean; keep a time window if history.db grows large.
fn regrowth(
    db: &Connection,
    q: &dyn Fn(&str) -> String,
    p: [&dyn ToSql; 7],
) -> Result<Vec<Regrowth>, rusqlite::Error> {
    // The last clean is the row with the largest id: `at` has whole seconds, so it can tie.
    let cleaned: Vec<(String, u64, u64, String, String)> = db
        .prepare(&q(
            "SELECT e.project, e.at, c.freed, e.rule_id, e.ecosystem FROM events e
             JOIN (SELECT MAX(id) AS last, SUM(freed_bytes) AS freed FROM events {WHERE}
                   AND ok AND project IS NOT NULL GROUP BY project) c ON e.id = c.last",
        ))?
        .query_map(params_from_iter(p), |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })?
        .collect::<Result<_, _>>()?;
    let Some(first) = cleaned.iter().map(|c| c.1).min() else {
        return Ok(Vec::new());
    };
    let snapshots: Vec<(u64, String, String)> = db
        .prepare("SELECT at, root, projects FROM scan_snapshots WHERE at > ?1 ORDER BY at DESC")?
        .query_map([first], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    let snapshots: Vec<(u64, &str, Projects)> = snapshots
        .iter()
        .map(|(at, root, json)| (*at, root.as_str(), folder_times(json)))
        .collect();
    let mut out: Vec<Regrowth> = cleaned
        .into_iter()
        .filter_map(|(project, cleaned_at, freed_bytes, rule_id, ecosystem)| {
            let (at, _, projects) = snapshots
                .iter()
                .find(|(at, root, _)| *at > cleaned_at && Path::new(&project).starts_with(root))?;
            let &(bytes, _) = projects.get(&project).filter(|(b, _)| *b > 0)?;
            Some(Regrowth {
                cleaned_at: time(cleaned_at),
                scanned_at: time(*at),
                cleanable_bytes: bytes,
                freed_bytes,
                project,
                rule_id,
                ecosystem,
            })
        })
        .collect();
    out.sort_by_key(|r| std::cmp::Reverse(r.cleanable_bytes));
    out.truncate(TOP);
    Ok(out)
}

/// The projects of the newest scan of each root that did not change for [`STALE_DAYS`].
fn stale(
    db: &Connection,
    filter: Option<&str>,
    now: u64,
) -> Result<Vec<StaleProject>, rusqlite::Error> {
    let mut found: BTreeMap<String, StaleProject> = BTreeMap::new();
    for (_, projects, _) in newest_snapshots(db)? {
        for (project, (bytes, changed)) in projects {
            let days = now.saturating_sub(changed) / 86_400;
            if changed == 0 || days < STALE_DAYS || filter.is_some_and(|f| !project.contains(f)) {
                continue;
            }
            // A newer scan of a nested root replaces the older value.
            found.insert(
                project.clone(),
                StaleProject {
                    project,
                    cleanable_bytes: bytes,
                    days_unchanged: u32::try_from(days).unwrap_or(u32::MAX),
                },
            );
        }
    }
    let mut out: Vec<StaleProject> = found.into_values().collect();
    out.sort_by_key(|r| std::cmp::Reverse(r.cleanable_bytes));
    out.truncate(TOP);
    Ok(out)
}

/// The stale experiments of the newest scan of each root that still had no write for
/// [`STALE_DAYS`] at `now`, largest first.
fn stale_experiments(
    db: &Connection,
    filter: Option<&str>,
    now: u64,
) -> Result<Vec<StaleExperiment>, rusqlite::Error> {
    let mut found = Experiments::new();
    for (root, _, experiments) in newest_snapshots(db)? {
        // A newer scan replaces every older value under its root, also a folder that it no
        // longer reports.
        found.retain(|path, _| !Path::new(path).starts_with(&root));
        found.extend(
            experiments
                .into_iter()
                .filter(|(path, _)| filter.is_none_or(|f| path.contains(f))),
        );
    }
    let mut out: Vec<StaleExperiment> = found
        .into_iter()
        .map(|(path, (size, newest))| StaleExperiment {
            path,
            size,
            days_unwritten: crate::experiments::days_since(newest, now),
        })
        .filter(|e| u64::from(e.days_unwritten) >= STALE_DAYS)
        .collect();
    out.sort_by_key(|e| std::cmp::Reverse(e.size));
    out.truncate(TOP);
    Ok(out)
}

/// The newest snapshot of each root, oldest first: its root, projects, and stale experiments.
fn newest_snapshots(
    db: &Connection,
) -> Result<Vec<(String, Projects, Experiments)>, rusqlite::Error> {
    db.prepare(
        "SELECT root, projects, experiments FROM scan_snapshots s
         WHERE at = (SELECT MAX(at) FROM scan_snapshots WHERE root = s.root) ORDER BY at",
    )?
    .query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            folder_times(&r.get::<_, String>(1)?),
            folder_times(&r.get::<_, String>(2)?),
        ))
    })?
    .collect()
}

/// At most three of each kind, ranked so the first is the best next action: the regrowing and
/// stale projects by size, largest first, then the failing rules, which free nothing until fixed.
fn recommend(
    regrowth: &[Regrowth],
    failing: &[RuleFailures],
    stale: &[StaleProject],
) -> Vec<Recommendation> {
    let regrowing = regrowth
        .iter()
        .filter(|r| r.cleanable_bytes >= RECOMMEND_BYTES)
        .take(3)
        .map(|r| Recommendation {
            kind: RecommendationKind::Regrowing,
            subject: r.project.clone(),
            bytes: r.cleanable_bytes,
            count: 0,
        });
    let failing = failing
        .iter()
        .filter(|f| f.failures >= RECOMMEND_FAILURES)
        .take(3)
        .map(|f| Recommendation {
            kind: RecommendationKind::Failing,
            subject: f.rule_id.clone(),
            bytes: 0,
            count: f.failures,
        });
    let stale = stale
        .iter()
        .filter(|s| s.cleanable_bytes >= RECOMMEND_BYTES)
        .take(3)
        .map(|s| Recommendation {
            kind: RecommendationKind::Stale,
            subject: s.project.clone(),
            bytes: s.cleanable_bytes,
            count: s.days_unchanged,
        });
    let mut by_bytes: Vec<Recommendation> = regrowing.chain(stale).collect();
    by_bytes.sort_by_key(|r| std::cmp::Reverse(r.bytes));
    by_bytes.into_iter().chain(failing).collect()
}

fn distinct(db: &Connection, column: &str) -> Result<Vec<String>, rusqlite::Error> {
    db.prepare(&format!(
        "SELECT DISTINCT {column} FROM events WHERE {column} <> '' ORDER BY 1"
    ))?
    .query_map([], |r| r.get(0))?
    .collect()
}

/// The projects of a scan snapshot. A snapshot that does not parse counts as empty, with a log:
/// one broken row must not hide the others.
/// A JSON map of folder to `[bytes, Unix time]`: the `projects` and the `experiments` of a
/// snapshot have this shape.
fn folder_times(json: &str) -> Projects {
    serde_json::from_str(json)
        .inspect_err(|e| eprintln!("dclean: skipped a scan snapshot that does not parse: {e}"))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::HistoryMethod;
    use rusqlite::params;

    const DAY: u64 = 86_400;
    const MB: u64 = 1 << 20;
    /// 2026-12-07T00:00:00Z.
    const NOW: u64 = 1_796_601_600;

    fn event(
        db: &Connection,
        at: u64,
        project: &str,
        rule: &str,
        eco: &str,
        bytes: u64,
        error: Option<&str>,
    ) {
        db.execute(
            "INSERT INTO events (at, path, method, freed_bytes, ok, error, rule_id, ecosystem, project, safety)
             VALUES (?1, ?2, 'trash', ?3, ?4, ?5, ?6, ?7, ?8, 'safe')",
            params![at, format!("{project}/out"), bytes, error.is_none(), error, rule, eco, project],
        )
        .unwrap();
    }

    fn snapshot(db: &Connection, at: u64, root: &str, projects: &str) {
        db.execute(
            "INSERT INTO scan_snapshots (at, root, total_bytes, cleanable_bytes, candidates, ecosystems, projects, rules_hash, groups)
             VALUES (?1, ?2, 0, 0, 0, '{}', ?3, '', '{}')",
            params![at, root, projects],
        )
        .unwrap();
    }

    fn fixture() -> Store {
        let store = Store::open_memory();
        let db = store.db.as_ref().unwrap();
        let t0 = NOW - 10 * DAY;
        event(db, t0, "/r/a", "node", "JavaScript", 500 * MB, None);
        event(db, t0 + DAY, "/r/b", "cargo", "Rust", 200 * MB, None);
        event(db, t0 + DAY + 60, "/r/b", "cargo", "Rust", 0, Some("busy"));
        for i in 0..3 {
            event(
                db,
                t0 + 2 * DAY + i,
                "/r/c",
                "cargo",
                "Rust",
                0,
                Some("denied"),
            );
        }
        // /r/a regrew to 300 MB; /r/b is not in the later scan. /r/old has not changed for 90 days.
        snapshot(db, t0 - DAY, "/r", r#"{"/r/a":[500000000,0]}"#);
        snapshot(
            db,
            t0 + 5 * DAY,
            "/r",
            &format!(
                r#"{{"/r/a":[{},{}],"/r/old":[{},{}]}}"#,
                300 * MB,
                NOW,
                400 * MB,
                NOW - 90 * DAY
            ),
        );
        store
    }

    #[test]
    fn totals_by_day_ecosystem_and_project() {
        let a = fixture().analysis(&AnalysisFilter::default(), NOW).unwrap();

        assert_eq!((a.freed_bytes, a.cleanups, a.failures), (700 * MB, 6, 4));
        assert_eq!(a.by_day.len(), 3, "a day with failures only counts too");
        assert_eq!(
            a.by_day[0],
            DayFreed {
                day: "2026-11-27".into(),
                freed_bytes: 500 * MB,
                trashed_bytes: 500 * MB,
                command_bytes: 0,
                cleanups: 1,
                failures: 0,
            }
        );
        assert_eq!((a.by_day[1].cleanups, a.by_day[1].failures), (1, 1));
        assert_eq!((a.by_day[2].freed_bytes, a.by_day[2].failures), (0, 3));
        assert_eq!(a.by_ecosystem[0].key, "JavaScript");
        assert_eq!(
            (a.by_ecosystem[1].key.as_str(), a.by_ecosystem[1].failures),
            ("Rust", 4)
        );
        assert_eq!(
            a.by_project
                .iter()
                .map(|g| g.key.as_str())
                .collect::<Vec<_>>(),
            ["/r/a", "/r/b", "/r/c"]
        );
        assert_eq!(a.ecosystems, ["JavaScript", "Rust"]);
        assert_eq!(a.rule_ids, ["cargo", "node"]);
    }

    #[test]
    fn failures_by_rule_keep_the_last_error() {
        let a = fixture().analysis(&AnalysisFilter::default(), NOW).unwrap();

        assert_eq!(a.failing_rules.len(), 1);
        let f = &a.failing_rules[0];
        assert_eq!(
            (f.rule_id.as_str(), f.failures, f.cleanups),
            ("cargo", 4, 5)
        );
        assert_eq!(
            (f.last_error.as_deref(), f.last_path.as_str()),
            (Some("denied"), "/r/c/out")
        );
    }

    #[test]
    fn regrowth_reads_the_newest_later_snapshot() {
        let a = fixture().analysis(&AnalysisFilter::default(), NOW).unwrap();

        assert_eq!(a.regrowth.len(), 1, "/r/b is gone from the later scan");
        let r = &a.regrowth[0];
        assert_eq!(
            (r.project.as_str(), r.freed_bytes, r.cleanable_bytes),
            ("/r/a", 500 * MB, 300 * MB)
        );
        assert_eq!(
            (r.rule_id.as_str(), r.ecosystem.as_str()),
            ("node", "JavaScript")
        );
        assert_eq!(r.cleaned_at, "2026-11-27T00:00:00Z");
    }

    #[test]
    fn regrowth_takes_the_rule_of_the_last_clean_on_a_tie_of_time() {
        let store = fixture();
        let db = store.db.as_ref().unwrap();
        let t = NOW - 10 * DAY;
        // Two cleans of /r/a in the same second as its first clean: the last row wins.
        event(db, t, "/r/a", "pnpm", "JavaScript", 0, None);
        event(db, t, "/r/a", "yarn", "JavaScript", 0, None);

        let a = store.analysis(&AnalysisFilter::default(), NOW).unwrap();

        let r = &a.regrowth[0];
        assert_eq!((r.project.as_str(), r.rule_id.as_str()), ("/r/a", "yarn"));
        assert_eq!(r.cleaned_at, "2026-11-27T00:00:00Z");
        assert_eq!(r.freed_bytes, 500 * MB, "the bytes of every clean add up");
    }

    fn experiments_snapshot(db: &Connection, at: u64, root: &str, experiments: &str) {
        db.execute(
            "INSERT INTO scan_snapshots (at, root, total_bytes, cleanable_bytes, candidates, ecosystems, projects, rules_hash, groups, experiments)
             VALUES (?1, ?2, 0, 0, 0, '{}', '{}', '', '{}', ?3)",
            params![at, root, experiments],
        )
        .unwrap();
    }

    #[test]
    fn stale_experiments_drop_young_folders_and_folders_that_a_newer_scan_left_out() {
        let store = Store::open_memory();
        let db = store.db.as_ref().unwrap();
        // The scan of /r reports /r/a/tries (40 days) and /r/b/experiments, whose newest write
        // is 20 days old. The newer scan of /r/a no longer reports /r/a/tries.
        experiments_snapshot(
            db,
            NOW - 2 * DAY,
            "/r",
            &format!(
                r#"{{"/r/a/tries":[{},{}],"/r/b/experiments":[{},{}],"/r/c/tries":[{},{}]}}"#,
                MB,
                NOW - 40 * DAY,
                MB,
                NOW - 20 * DAY,
                2 * MB,
                NOW - 50 * DAY
            ),
        );
        experiments_snapshot(db, NOW - DAY, "/r/a", "{}");
        let a = store.analysis(&AnalysisFilter::default(), NOW).unwrap();

        assert_eq!(
            a.stale_experiments,
            [StaleExperiment {
                path: "/r/c/tries".into(),
                size: 2 * MB,
                days_unwritten: 50,
            }]
        );
    }

    #[test]
    fn stale_projects_and_recommendations() {
        let a = fixture().analysis(&AnalysisFilter::default(), NOW).unwrap();

        assert_eq!(
            a.stale,
            [StaleProject {
                project: "/r/old".into(),
                cleanable_bytes: 400 * MB,
                days_unchanged: 90
            }]
        );
        let kinds: Vec<_> = a
            .recommendations
            .iter()
            .map(|r| (r.kind, r.subject.as_str()))
            .collect();
        assert_eq!(
            kinds,
            [
                (RecommendationKind::Stale, "/r/old"),
                (RecommendationKind::Regrowing, "/r/a"),
                (RecommendationKind::Failing, "cargo"),
            ],
            "the largest bytes first, the failing rules last"
        );
    }

    #[test]
    fn filters_narrow_every_metric() {
        let store = fixture();
        let only = |f: AnalysisFilter| store.analysis(&f, NOW).unwrap();

        let rust = only(AnalysisFilter {
            ecosystem: Some("Rust".into()),
            ..Default::default()
        });
        let failed = only(AnalysisFilter {
            ok: Some(false),
            ..Default::default()
        });
        let project = only(AnalysisFilter {
            project: Some("/r/a".into()),
            ..Default::default()
        });
        let window = only(AnalysisFilter {
            since: Some(NOW - 9 * DAY),
            until: Some(NOW - 8 * DAY),
            ..Default::default()
        });
        let command = only(AnalysisFilter {
            method: Some(HistoryMethod::Command),
            ..Default::default()
        });
        let rule = only(AnalysisFilter {
            rule_id: Some("node".into()),
            ..Default::default()
        });

        assert_eq!((rust.freed_bytes, rust.cleanups), (200 * MB, 5));
        assert!(rust.regrowth.is_empty());
        assert_eq!((failed.freed_bytes, failed.failures), (0, 4));
        assert_eq!((project.cleanups, project.regrowth.len()), (1, 1));
        assert!(
            project.stale.is_empty(),
            "the project filter applies to stale projects"
        );
        assert_eq!(window.cleanups, 2);
        assert_eq!(command.cleanups, 0);
        assert_eq!(rule.by_project.len(), 1);
    }
}
