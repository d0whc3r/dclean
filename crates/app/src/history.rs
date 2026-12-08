//! The persistent history in `<config dir>/history.db`: the cleanups (`events`) and the scan
//! totals (`scan_snapshots`). The app, the CLI, and the MCP server all write through [`App`].
//!
//! [`App`]: crate::App

use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, params};

mod analysis;
mod diff;

use crate::{HistoryEntry, HistoryFilter, HistoryMethod, rfc3339};

/// Each entry migrates the schema from version `index` to `index + 1`. Append, never edit.
const MIGRATIONS: &[&str] = &[
    "
    CREATE TABLE events (
        id INTEGER PRIMARY KEY,
        at INTEGER NOT NULL,
        path TEXT NOT NULL,
        method TEXT NOT NULL CHECK (method IN ('trash', 'delete', 'command')),
        freed_bytes INTEGER NOT NULL,
        ok INTEGER NOT NULL,
        error TEXT,
        rule_id TEXT NOT NULL,
        ecosystem TEXT NOT NULL,
        project TEXT
    );
    CREATE INDEX events_at ON events (at);
    CREATE TABLE scan_snapshots (
        id INTEGER PRIMARY KEY,
        at INTEGER NOT NULL,
        root TEXT NOT NULL,
        total_bytes INTEGER NOT NULL,
        cleanable_bytes INTEGER NOT NULL,
        candidates INTEGER NOT NULL,
        ecosystems TEXT NOT NULL
    );
    CREATE INDEX scan_snapshots_root_at ON scan_snapshots (root, at);
",
    "
    ALTER TABLE scan_snapshots ADD COLUMN projects TEXT NOT NULL DEFAULT '{}';
",
    "
    ALTER TABLE scan_snapshots ADD COLUMN rules_hash TEXT NOT NULL DEFAULT '';
",
];

/// One cleanup to record.
pub(crate) struct Cleanup<'a> {
    pub path: &'a Path,
    pub method: HistoryMethod,
    pub freed_bytes: u64,
    pub error: Option<&'a str>,
    pub rule_id: &'a str,
    pub ecosystem: &'a str,
    pub project: Option<&'a str>,
}

/// One finished scan to record.
pub(crate) struct Snapshot<'a> {
    pub root: &'a Path,
    pub total_bytes: u64,
    pub cleanable_bytes: u64,
    pub candidates: u64,
    /// Cleanable bytes by ecosystem.
    pub ecosystems: BTreeMap<String, u64>,
    /// By project folder: the cleanable bytes and the newest mtime (Unix seconds) of the
    /// folder and its marker.
    pub projects: Projects,
    /// The fingerprint of the rules and the exclusions of the scan; see `rules_hash`.
    pub rules_hash: String,
}

/// By project folder: the cleanable bytes and the newest mtime (Unix seconds) of the folder and
/// its markers.
pub(crate) type Projects = BTreeMap<String, (u64, u64)>;

pub(crate) struct Store {
    /// `None` only when SQLite cannot open even in memory; then nothing is recorded.
    db: Option<Connection>,
}

impl Store {
    /// Opens `<dir>/history.db`. When it cannot, it logs the error to stderr and keeps the
    /// history in memory for the life of the process.
    pub fn open(dir: &Path) -> Self {
        let file = dir.join("history.db");
        let db = std::fs::create_dir_all(dir)
            .map_err(|e| e.to_string())
            .and_then(|()| {
                Connection::open(&file)
                    .and_then(|c| prepare(c, true))
                    .map_err(|e| e.to_string())
            })
            .or_else(|e| {
                eprintln!(
                    "dclean: cannot open {}: {e}; the history of this run stays in memory",
                    file.display()
                );
                Connection::open_in_memory().and_then(|c| prepare(c, false))
            })
            .inspect_err(|e| eprintln!("dclean: no history in this run: {e}"))
            .ok();
        Self { db }
    }

    pub fn record(&self, c: &Cleanup<'_>) {
        let Some(db) = &self.db else { return };
        let result = db.execute(
            "INSERT INTO events (at, path, method, freed_bytes, ok, error, rule_id, ecosystem, project)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                now(),
                c.path.display().to_string(),
                method_name(c.method),
                c.freed_bytes,
                c.error.is_none(),
                c.error,
                c.rule_id,
                c.ecosystem,
                c.project,
            ],
        );
        if let Err(e) = result {
            eprintln!(
                "dclean: cannot record the cleanup of {}: {e}",
                c.path.display()
            );
        }
    }

    pub fn snapshot(&self, s: &Snapshot<'_>) {
        let Some(db) = &self.db else { return };
        let result = serde_json::to_string(&s.ecosystems)
            .and_then(|e| Ok((e, serde_json::to_string(&s.projects)?)))
            .map_err(|e| rusqlite::Error::ToSqlConversionFailure(e.into()))
            .and_then(|(ecosystems, projects)| {
                db.execute(
                    "INSERT INTO scan_snapshots (at, root, total_bytes, cleanable_bytes, candidates, ecosystems, projects, rules_hash)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    params![
                        now(),
                        s.root.display().to_string(),
                        s.total_bytes,
                        s.cleanable_bytes,
                        s.candidates,
                        ecosystems,
                        projects,
                        s.rules_hash,
                    ],
                )
            });
        if let Err(e) = result {
            eprintln!(
                "dclean: cannot record the scan of {}: {e}",
                s.root.display()
            );
        }
    }

    /// The cleanable artifact bytes from the newest scan snapshot of `root`, if one exists.
    pub fn latest_cleanable(&self, root: &Path) -> Option<u64> {
        let db = self.db.as_ref()?;
        db.query_row(
            "SELECT cleanable_bytes FROM scan_snapshots WHERE root = ?1 ORDER BY at DESC, id DESC LIMIT 1",
            params![root.display().to_string()],
            |row| row.get::<_, i64>(0),
        )
        .ok()
        .and_then(|v| u64::try_from(v).ok())
    }

    /// The cleanups that match `filter`, newest first.
    pub fn list(&self, filter: &HistoryFilter) -> Result<Vec<HistoryEntry>, rusqlite::Error> {
        let Some(db) = &self.db else {
            return Ok(Vec::new());
        };
        let mut stmt = db.prepare_cached(
            "SELECT at, path, method, freed_bytes, ok, error, rule_id, ecosystem, project
             FROM events
             WHERE (?1 IS NULL OR at >= ?1) AND (?2 IS NULL OR method = ?2) AND (?3 IS NULL OR ok = ?3)
             ORDER BY at DESC, id DESC
             LIMIT ?4",
        )?;
        let limit = filter.limit.map_or(-1, i64::from);
        let rows = stmt.query_map(
            params![
                filter.since,
                filter.method.map(method_name),
                filter.ok,
                limit
            ],
            |row| {
                let at: u64 = row.get(0)?;
                let method: String = row.get(2)?;
                Ok(HistoryEntry {
                    at: rfc3339(UNIX_EPOCH + Duration::from_secs(at)),
                    path: row.get(1)?,
                    method: match method.as_str() {
                        "trash" => HistoryMethod::Trash,
                        "delete" => HistoryMethod::Delete,
                        _ => HistoryMethod::Command,
                    },
                    freed_bytes: row.get(3)?,
                    ok: row.get(4)?,
                    error: row.get(5)?,
                    rule_id: row.get(6)?,
                    ecosystem: row.get(7)?,
                    project: row.get(8)?,
                })
            },
        )?;
        rows.collect()
    }
}

#[cfg(test)]
impl Store {
    pub fn open_memory() -> Self {
        Self {
            db: Connection::open_in_memory()
                .and_then(|c| prepare(c, false))
                .ok(),
        }
    }
}

/// Sets WAL mode (for a file) and migrates the schema to the last version.
fn prepare(mut db: Connection, file: bool) -> Result<Connection, rusqlite::Error> {
    // The app, `dclean web`, the CLI, and the MCP server can write at the same time.
    db.busy_timeout(Duration::from_secs(5))?;
    if file {
        db.pragma_update(None, "journal_mode", "WAL")?;
    }
    let version: usize = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(version) {
        let tx = db.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", i + 1)?;
        tx.commit()?;
    }
    Ok(db)
}

fn method_name(method: HistoryMethod) -> &'static str {
    match method {
        HistoryMethod::Trash => "trash",
        HistoryMethod::Delete => "delete",
        HistoryMethod::Command => "command",
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("dclean-history-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn cleanup<'a>(path: &'a Path, method: HistoryMethod, error: Option<&'a str>) -> Cleanup<'a> {
        Cleanup {
            path,
            method,
            freed_bytes: 10,
            error,
            rule_id: "node",
            ecosystem: "JavaScript",
            project: Some("/p"),
        }
    }

    #[test]
    fn history_persists_across_opens_and_filters() {
        let dir = temp_dir("persist");
        let store = Store::open(&dir);
        store.record(&cleanup(Path::new("/a"), HistoryMethod::Trash, None));
        store.record(&cleanup(
            Path::new("/b"),
            HistoryMethod::Delete,
            Some("busy"),
        ));
        store.record(&cleanup(Path::new("/c"), HistoryMethod::Command, None));
        drop(store);

        let store = Store::open(&dir);
        let all = store.list(&HistoryFilter::default()).unwrap();
        let failed = store
            .list(&HistoryFilter {
                ok: Some(false),
                ..HistoryFilter::default()
            })
            .unwrap();
        let trash = store
            .list(&HistoryFilter {
                method: Some(HistoryMethod::Trash),
                ..HistoryFilter::default()
            })
            .unwrap();
        let limited = store
            .list(&HistoryFilter {
                limit: Some(1),
                ..HistoryFilter::default()
            })
            .unwrap();
        let future = store
            .list(&HistoryFilter {
                since: Some(now() + 60),
                ..HistoryFilter::default()
            })
            .unwrap();
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!(all.len(), 3);
        assert_eq!(all[0].path, "/c", "newest first");
        assert_eq!(failed.len(), 1);
        assert_eq!(failed[0].error.as_deref(), Some("busy"));
        assert_eq!(trash[0].ecosystem, "JavaScript");
        assert_eq!(limited.len(), 1);
        assert!(future.is_empty());
    }

    #[test]
    fn history_db_uses_wal_and_records_its_schema_version() {
        let dir = temp_dir("wal");
        let store = Store::open(&dir);
        let db = store.db.as_ref().unwrap();
        let mode: String = db
            .pragma_query_value(None, "journal_mode", |r| r.get(0))
            .unwrap();
        let version: usize = db
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        drop(store);
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!(mode, "wal");
        assert_eq!(version, MIGRATIONS.len());
    }

    #[test]
    fn scan_snapshot_is_stored_with_ecosystem_totals() {
        let dir = temp_dir("snapshot");
        let store = Store::open(&dir);
        store.snapshot(&Snapshot {
            root: Path::new("/r"),
            total_bytes: 100,
            cleanable_bytes: 40,
            candidates: 2,
            ecosystems: BTreeMap::from([("Rust".into(), 30), ("JavaScript".into(), 10)]),
            projects: BTreeMap::new(),
            rules_hash: String::new(),
        });
        let row: (String, u64, String) = store
            .db
            .as_ref()
            .unwrap()
            .query_row(
                "SELECT root, cleanable_bytes, ecosystems FROM scan_snapshots",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        drop(store);
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!(
            row,
            ("/r".into(), 40, r#"{"JavaScript":10,"Rust":30}"#.into())
        );
    }

    #[test]
    fn history_migrates_a_version_2_database_and_keeps_its_snapshots() {
        let dir = temp_dir("migrate");
        std::fs::create_dir_all(&dir).unwrap();
        let old = Connection::open(dir.join("history.db")).unwrap();
        old.execute_batch(&MIGRATIONS[..2].concat()).unwrap();
        old.pragma_update(None, "user_version", 2).unwrap();
        old.execute(
            "INSERT INTO scan_snapshots (at, root, total_bytes, cleanable_bytes, candidates, ecosystems)
             VALUES (1, '/r', 100, 40, 2, '{}')",
            [],
        )
        .unwrap();
        drop(old);

        let store = Store::open(&dir);
        let db = store.db.as_ref().unwrap();
        let version: usize = db
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        let hash: String = db
            .query_row("SELECT rules_hash FROM scan_snapshots", [], |r| r.get(0))
            .unwrap();
        drop(store);
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!(version, MIGRATIONS.len());
        assert_eq!(hash, "", "an old snapshot has no fingerprint");
    }

    #[test]
    fn history_falls_back_to_memory_when_the_db_cannot_open() {
        let dir = temp_dir("fallback");
        // A file where the folder should be makes create_dir_all fail.
        std::fs::write(&dir, "not a folder").unwrap();
        let store = Store::open(&dir);
        store.record(&cleanup(Path::new("/a"), HistoryMethod::Trash, None));
        let listed = store.list(&HistoryFilter::default()).unwrap();
        std::fs::remove_file(&dir).unwrap();

        assert_eq!(listed.len(), 1);
    }
}
