//! The persistent history in `<config dir>/history.db`: the cleanups (`events`), the free space
//! of the volume before and after each cleanup (`clean_space`), the scan totals
//! (`scan_snapshots`), and the MCP tool calls (`mcp_calls`).
//! The app, the CLI, and the MCP server all write through [`App`].
//!
//! [`App`]: crate::App

use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, params};
use rusqlite_migration::{M, Migrations};

mod alerts;
mod analysis;
pub(crate) use analysis::STALE_DAYS;
mod diff;
mod mcp;

use dclean_core::Safety;

use crate::{HistoryEntry, HistoryFilter, HistoryMethod, rfc3339};

/// The schema of `history.db`, one migration for each version in `user_version`. Append an
/// `M::up` for each change of the schema, and never edit a migration that a release applied.
const MIGRATIONS: &[M<'static>] = &[
    M::up(SCHEMA),
    M::up(""),
    M::up(""),
    M::up(""),
    M::up(""),
    M::up(""),
    M::up("ALTER TABLE scan_snapshots ADD COLUMN experiments TEXT NOT NULL DEFAULT '{}';"),
    M::up(
        "CREATE TABLE clean_space (
            run_id INTEGER NOT NULL,
            at INTEGER NOT NULL,
            volume TEXT NOT NULL,
            free_before INTEGER NOT NULL,
            free_after INTEGER NOT NULL
        );
        CREATE INDEX clean_space_run_id ON clean_space (run_id);",
    ),
];

/// The first `user_version` that [`MIGRATIONS`] can migrate. An older file moves to
/// `history.db.bak`.
const BASELINE: usize = 6;

const SCHEMA: &str = "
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
        project TEXT,
        safety TEXT NOT NULL CHECK (safety IN ('safe', 'caution', 'dangerous')),
        command TEXT
    );
    CREATE INDEX events_at ON events (at);
    CREATE TABLE scan_snapshots (
        id INTEGER PRIMARY KEY,
        at INTEGER NOT NULL,
        root TEXT NOT NULL,
        total_bytes INTEGER NOT NULL,
        cleanable_bytes INTEGER NOT NULL,
        candidates INTEGER NOT NULL,
        ecosystems TEXT NOT NULL,
        projects TEXT NOT NULL,
        rules_hash TEXT NOT NULL,
        groups TEXT NOT NULL
    );
    CREATE INDEX scan_snapshots_root_at ON scan_snapshots (root, at);
    CREATE TABLE mcp_calls (
        id INTEGER PRIMARY KEY,
        at INTEGER NOT NULL,
        tool TEXT NOT NULL,
        ok INTEGER NOT NULL,
        error TEXT,
        trashed_bytes INTEGER NOT NULL,
        args TEXT NOT NULL
    );
    CREATE INDEX mcp_calls_at ON mcp_calls (at);
";

/// One cleanup to record.
pub(crate) struct Cleanup<'a> {
    pub path: &'a Path,
    pub method: HistoryMethod,
    pub freed_bytes: u64,
    pub error: Option<&'a str>,
    pub rule_id: &'a str,
    pub ecosystem: &'a str,
    pub project: Option<&'a str>,
    pub safety: Safety,
    /// The exact command of a cleanup by command.
    pub command: Option<&'a str>,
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
    /// Cleanable bytes by project group key (`ProjectGroup::key`), for `scan_diff`.
    pub groups: BTreeMap<String, u64>,
    /// The stale experiments of the scan, for `analysis`.
    pub experiments: Experiments,
    /// The fingerprint of the rules and the exclusions of the scan; see `rules_hash`.
    pub rules_hash: String,
}

/// By project folder: the cleanable bytes and the newest mtime (Unix seconds) of the folder and
/// its markers.
pub(crate) type Projects = BTreeMap<String, (u64, u64)>;

/// By folder: the bytes and the newest mtime (Unix seconds) of a stale experiment
/// (`experiments::stale_experiments`).
pub(crate) type Experiments = BTreeMap<String, (u64, u64)>;

pub(crate) struct Store {
    /// `None` only when SQLite cannot open even in memory; then nothing is recorded.
    db: Option<Connection>,
}

impl Store {
    /// Opens `<dir>/history.db`. When it cannot, it logs the error to stderr and keeps the
    /// history in memory for the life of the process.
    pub fn open(dir: &Path) -> Self {
        let migrations = Migrations::from_slice(MIGRATIONS);
        let file = dir.join("history.db");
        let db = std::fs::create_dir_all(dir)
            .map_err(|e| e.to_string())
            .and_then(|()| open_file(&file, &migrations))
            .or_else(|e| {
                eprintln!(
                    "dclean: cannot open {}: {e}; the history of this run stays in memory",
                    file.display()
                );
                Connection::open_in_memory()
                    .map_err(|e| e.to_string())
                    .and_then(|c| prepare(c, false, &migrations))
            })
            .inspect_err(|e| eprintln!("dclean: no history in this run: {e}"))
            .ok();
        Self { db }
    }

    /// Records a cleanup in `events` and returns its id, or `None` when nothing was recorded.
    pub fn record(&self, c: &Cleanup<'_>) -> Option<i64> {
        let db = self.db.as_ref()?;
        let result = db.execute(
            "INSERT INTO events (at, path, method, freed_bytes, ok, error, rule_id, ecosystem, project, safety, command)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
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
                safety_name(c.safety),
                c.command,
            ],
        );
        match result {
            Ok(_) => Some(db.last_insert_rowid()),
            Err(e) => {
                eprintln!("dclean: cannot record the cleanup of {:?}: {e}", c.path);
                None
            }
        }
    }

    /// Records the free bytes of `volume` before and after the cleanup `run_id` of `events`.
    pub fn record_space(&self, run_id: i64, volume: &str, free_before: u64, free_after: u64) {
        let Some(db) = &self.db else { return };
        let result = db.execute(
            "INSERT INTO clean_space (run_id, at, volume, free_before, free_after)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![run_id, now(), volume, free_before, free_after],
        );
        if let Err(e) = result {
            eprintln!("dclean: cannot record the free space of {volume}: {e}");
        }
    }

    pub fn snapshot(&self, s: &Snapshot<'_>) {
        let Some(db) = &self.db else { return };
        let result = serde_json::to_string(&s.ecosystems)
            .and_then(|e| {
                Ok((
                    e,
                    serde_json::to_string(&s.projects)?,
                    serde_json::to_string(&s.groups)?,
                    serde_json::to_string(&s.experiments)?,
                ))
            })
            .map_err(|e| rusqlite::Error::ToSqlConversionFailure(e.into()))
            .and_then(|(ecosystems, projects, groups, experiments)| {
                db.execute(
                    "INSERT INTO scan_snapshots (at, root, total_bytes, cleanable_bytes, candidates, ecosystems, projects, rules_hash, groups, experiments)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                    params![
                        now(),
                        s.root.display().to_string(),
                        s.total_bytes,
                        s.cleanable_bytes,
                        s.candidates,
                        ecosystems,
                        projects,
                        s.rules_hash,
                        groups,
                        experiments,
                    ],
                )
            });
        if let Err(e) = result {
            eprintln!("dclean: cannot record the scan of {:?}: {e}", s.root);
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
            "SELECT at, path, method, freed_bytes, ok, error, rule_id, ecosystem, project, safety, command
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
                let safety: String = row.get(9)?;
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
                    safety: match safety.as_str() {
                        "safe" => Safety::Safe,
                        "caution" => Safety::Caution,
                        _ => Safety::Dangerous,
                    },
                    command: row.get(10)?,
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
                .map_err(|e| e.to_string())
                .and_then(|c| prepare(c, false, &Migrations::from_slice(MIGRATIONS)))
                .ok(),
        }
    }
}

/// Opens `file` and migrates it to the latest version. Before a pending migration it writes
/// `history.db.bak`. It moves a file older than [`BASELINE`] to `history.db.bak`, and refuses a
/// file from a newer dclean without a change. `history.db.lock` keeps two processes from
/// migrating at the same time.
fn open_file(file: &Path, migrations: &Migrations<'_>) -> Result<Connection, String> {
    let lock = std::fs::File::create(file.with_extension("db.lock")).map_err(|e| e.to_string())?;
    lock.lock().map_err(|e| e.to_string())?;
    if file.exists() {
        let db = Connection::open(file).map_err(|e| e.to_string())?;
        let version = migrations
            .current_version(&db)
            .map(usize::from)
            .map_err(|e| e.to_string())?;
        let pending = migrations
            .pending_migrations(&db)
            .map_err(|e| e.to_string())?;
        let bak = file.with_extension("db.bak");
        if pending < 0 {
            return Err(format!(
                "history schema {version} is from a newer dclean; the file stays as it is"
            ));
        } else if (1..BASELINE).contains(&version) {
            backup(&db, &bak)?;
            drop(db);
            remove_db(file)?;
            eprintln!(
                "dclean: {} has history schema {version}, older than {BASELINE}; it moved to {} and is created again",
                file.display(),
                bak.display()
            );
        } else if version > 0 && pending > 0 {
            backup(&db, &bak)?;
            eprintln!(
                "dclean: {} has history schema {version}; a copy is in {} before the migration",
                file.display(),
                bak.display()
            );
        }
    }
    Connection::open(file)
        .map_err(|e| e.to_string())
        .and_then(|c| prepare(c, true, migrations))
}

/// Writes a copy of `db`, with the rows in its WAL, to `bak`, in place of an older copy. The older
/// copy stays when the copy fails.
fn backup(db: &Connection, bak: &Path) -> Result<(), String> {
    let tmp = bak.with_extension("bak.tmp");
    let copy_err = |e: &dyn std::fmt::Display| format!("cannot copy to {}: {e}", bak.display());
    match std::fs::remove_file(&tmp) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(copy_err(&e)),
        _ => {}
    }
    db.execute("VACUUM INTO ?1", [tmp.display().to_string()])
        .map_err(|e| copy_err(&e))?;
    std::fs::rename(&tmp, bak).map_err(|e| copy_err(&e))
}

/// Removes the database `file` and its WAL files.
fn remove_db(file: &Path) -> Result<(), String> {
    for suffix in ["", "-wal", "-shm"] {
        let path = format!("{}{suffix}", file.display());
        match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                return Err(format!("{path}: {e}"));
            }
            _ => {}
        }
    }
    Ok(())
}

/// Sets WAL mode (for a file) and applies the pending migrations in one transaction.
fn prepare(
    mut db: Connection,
    file: bool,
    migrations: &Migrations<'_>,
) -> Result<Connection, String> {
    // The app, `dclean web`, the CLI, and the MCP server can write at the same time.
    db.busy_timeout(Duration::from_secs(5))
        .map_err(|e| e.to_string())?;
    if file {
        db.pragma_update(None, "journal_mode", "WAL")
            .map_err(|e| e.to_string())?;
    }
    migrations.to_latest(&mut db).map_err(|e| e.to_string())?;
    Ok(db)
}

fn safety_name(safety: Safety) -> &'static str {
    match safety {
        Safety::Safe => "safe",
        Safety::Caution => "caution",
        Safety::Dangerous => "dangerous",
    }
}

fn method_name(method: HistoryMethod) -> &'static str {
    match method {
        HistoryMethod::Trash => "trash",
        HistoryMethod::Delete => "delete",
        HistoryMethod::Command => "command",
    }
}

/// Unix seconds as RFC 3339, UTC.
pub(super) fn time(secs: u64) -> String {
    rfc3339(UNIX_EPOCH + Duration::from_secs(secs))
}

pub(crate) fn now() -> u64 {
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

    #[test]
    fn record_space_reads_back_the_free_bytes_of_the_cleanup() {
        let dir = temp_dir("space");
        let store = Store::open(&dir);
        let run = store
            .record(&cleanup(Path::new("/a"), HistoryMethod::Delete, None))
            .unwrap();

        store.record_space(run, "/v", 10, 20);
        let row: (i64, String, u64, u64) = store
            .db
            .as_ref()
            .unwrap()
            .query_row(
                "SELECT run_id, volume, free_before, free_after FROM clean_space",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .unwrap();
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!(row, (run, "/v".into(), 10, 20));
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
            safety: Safety::Safe,
            command: None,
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
            groups: BTreeMap::new(),
            rules_hash: String::new(),
            experiments: BTreeMap::new(),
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
    fn history_records_the_safety_and_the_command_of_a_cleanup() {
        let store = Store::open_memory();
        store.record(&cleanup(Path::new("/a"), HistoryMethod::Trash, None));
        store.record(&Cleanup {
            safety: Safety::Caution,
            command: Some("cargo clean"),
            ..cleanup(Path::new("/b"), HistoryMethod::Command, None)
        });
        let all = store.list(&HistoryFilter::default()).unwrap();

        assert_eq!(
            (all[0].safety, all[0].command.as_deref()),
            (Safety::Caution, Some("cargo clean"))
        );
        assert_eq!(
            (all[1].safety, all[1].command.as_deref()),
            (Safety::Safe, None)
        );
    }

    fn user_version(file: &Path) -> usize {
        Connection::open(file)
            .unwrap()
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap()
    }

    fn event_paths(file: &Path) -> Vec<String> {
        let db = Connection::open(file).unwrap();
        let mut stmt = db.prepare("SELECT path FROM events ORDER BY id").unwrap();
        stmt.query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    }

    /// A folder with a history.db at the latest version that holds one cleanup of `/a`.
    fn dir_with_one_row(name: &str) -> std::path::PathBuf {
        let dir = temp_dir(name);
        Store::open(&dir).record(&cleanup(Path::new("/a"), HistoryMethod::Trash, None));
        dir
    }

    fn with_extra(extra: &'static str) -> Migrations<'static> {
        let mut ms = MIGRATIONS.to_vec();
        ms.push(M::up(extra));
        Migrations::new(ms)
    }

    #[test]
    fn history_migration_new_file_gets_the_latest_version_without_a_bak() {
        let dir = temp_dir("migration-new");
        drop(Store::open(&dir));
        let version = user_version(&dir.join("history.db"));
        let bak = dir.join("history.db.bak").exists();
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!((version, bak), (MIGRATIONS.len(), false));
    }

    #[test]
    fn history_migration_current_file_keeps_its_rows_without_a_bak() {
        let dir = dir_with_one_row("migration-current");
        let listed = Store::open(&dir).list(&HistoryFilter::default()).unwrap();
        let bak = dir.join("history.db.bak").exists();
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!((listed.len(), bak), (1, false));
    }

    #[test]
    fn history_migration_old_file_moves_to_bak_and_a_new_db_is_created() {
        let dir = temp_dir("migration-old");
        std::fs::create_dir_all(&dir).unwrap();
        let old = Connection::open(dir.join("history.db")).unwrap();
        old.execute_batch(
            "CREATE TABLE events (id INTEGER PRIMARY KEY); INSERT INTO events VALUES (7); PRAGMA user_version = 3;",
        )
        .unwrap();
        drop(old);

        let store = Store::open(&dir);
        store.record(&cleanup(Path::new("/a"), HistoryMethod::Trash, None));
        let listed = store.list(&HistoryFilter::default()).unwrap();
        drop(store);
        let version = user_version(&dir.join("history.db"));
        let bak = dir.join("history.db.bak");
        let bak_version = user_version(&bak);
        let bak_rows: i64 = Connection::open(&bak)
            .unwrap()
            .query_row("SELECT count(*) FROM events", [], |r| r.get(0))
            .unwrap();
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!(
            (version, listed.len(), bak_version, bak_rows),
            (MIGRATIONS.len(), 1, 3, 1)
        );
    }

    #[test]
    fn history_migration_pending_writes_a_bak_then_migrates_and_keeps_the_rows() {
        let dir = dir_with_one_row("migration-pending");
        let file = dir.join("history.db");
        let migrations = with_extra("ALTER TABLE events ADD COLUMN note TEXT;");
        let db = open_file(&file, &migrations).unwrap();
        let note: Option<String> = db
            .query_row("SELECT note FROM events", [], |r| r.get(0))
            .unwrap();
        drop(db);
        let bak = dir.join("history.db.bak");
        let result = (
            user_version(&file),
            event_paths(&file),
            user_version(&bak),
            event_paths(&bak),
            note,
        );
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!(
            result,
            (
                MIGRATIONS.len() + 1,
                vec!["/a".to_owned()],
                MIGRATIONS.len(),
                vec!["/a".to_owned()],
                None
            )
        );
    }

    #[test]
    fn history_migration_newer_file_stays_unchanged_and_the_history_is_unavailable() {
        let dir = dir_with_one_row("migration-newer");
        let file = dir.join("history.db");
        Connection::open(&file)
            .unwrap()
            .pragma_update(None, "user_version", 99)
            .unwrap();
        let before = std::fs::read(&file).unwrap();

        let error = open_file(&file, &Migrations::from_slice(MIGRATIONS)).unwrap_err();
        let store = Store::open(&dir);
        store.record(&cleanup(Path::new("/b"), HistoryMethod::Trash, None));
        let listed = store.list(&HistoryFilter::default()).unwrap();
        drop(store);
        let after = std::fs::read(&file).unwrap();
        let bak = dir.join("history.db.bak").exists();
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(error.contains("newer dclean"), "{error}");
        assert!(before == after, "the file changed");
        assert_eq!(
            (listed.len(), listed[0].path.as_str(), bak),
            (1, "/b", false),
            "the history of the run stays in memory"
        );
    }

    /// A folder with a history.db at version 3 that holds one row in `events`.
    fn dir_with_old_file(name: &str) -> std::path::PathBuf {
        let dir = temp_dir(name);
        std::fs::create_dir_all(&dir).unwrap();
        Connection::open(dir.join("history.db"))
            .unwrap()
            .execute_batch(
                "CREATE TABLE events (id INTEGER PRIMARY KEY, path TEXT); INSERT INTO events (path) VALUES ('/old'); PRAGMA user_version = 3;",
            )
            .unwrap();
        dir
    }

    #[test]
    fn history_migration_old_file_stays_when_the_bak_cannot_be_written() {
        let dir = dir_with_old_file("migration-old-no-bak");
        let file = dir.join("history.db");
        std::fs::create_dir_all(dir.join("history.db.bak/inside")).unwrap();

        let error = open_file(&file, &Migrations::from_slice(MIGRATIONS)).err();
        let result = (file.exists(), user_version(&file), event_paths(&file));
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(error.is_some(), "the copy fails");
        assert_eq!(result, (true, 3, vec!["/old".to_owned()]));
    }

    #[test]
    fn history_migration_pending_replaces_an_existing_bak() {
        let dir = dir_with_one_row("migration-pending-bak");
        let file = dir.join("history.db");
        let bak = dir.join("history.db.bak");
        std::fs::write(&bak, "an older copy").unwrap();

        let migrations = with_extra("ALTER TABLE events ADD COLUMN note TEXT;");
        drop(open_file(&file, &migrations).unwrap());
        let result = (user_version(&bak), event_paths(&bak));
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!(result, (MIGRATIONS.len(), vec!["/a".to_owned()]));
    }

    #[test]
    fn history_migration_failed_rolls_back_and_keeps_the_rows_and_the_bak() {
        let dir = dir_with_one_row("migration-failed");
        let file = dir.join("history.db");
        let migrations =
            with_extra("ALTER TABLE events ADD COLUMN note TEXT; CREATE TABLE events (x);");

        let error = open_file(&file, &migrations).err();
        let bak = dir.join("history.db.bak");
        let result = (user_version(&file), event_paths(&file), event_paths(&bak));
        let columns: i64 = Connection::open(&file)
            .unwrap()
            .query_row(
                "SELECT count(*) FROM pragma_table_info('events') WHERE name = 'note'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(error.is_some(), "the migration fails");
        assert_eq!(
            (result, columns),
            (
                (
                    MIGRATIONS.len(),
                    vec!["/a".to_owned()],
                    vec!["/a".to_owned()]
                ),
                0
            )
        );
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
