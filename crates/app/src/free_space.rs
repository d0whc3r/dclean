//! The sizes of a selection and the free space of each volume after its cleanup, in one walk,
//! and the free space of each volume that a batch of cleanups measures before and after. The
//! Cleanup selection bar, the TUI, and `dclean clean --dry-run` use [`App::measure_plan`].

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use dclean_core::{Measure, Mounts, measure_paths};
use serde::{Deserialize, Serialize};
use specta::Type;

use crate::{App, AppError, Found, Guard, JobAction, JobRequest, SelectionSize, free_bytes_of};

/// The free space of each volume after a cleanup of a selection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct FreeAfter {
    /// One entry for each volume that holds a selected item, by mount point.
    pub volumes: Vec<VolumeFree>,
    /// The items whose volume could not be read. No volume counts them.
    pub left_out: Vec<String>,
}

/// The free space of one volume now and after the cleanup of its selected items.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct VolumeFree {
    pub mount: String,
    /// The free bytes now.
    pub free_bytes: u64,
    /// The free bytes after a delete or a clean command removes the items of `removed`.
    pub free_after: u64,
    /// The items that a delete or a clean command removes.
    pub removed: u64,
    /// The items that move to the Trash. The Trash keeps them on this disk, so they free space
    /// only when the Trash is emptied, and `free_after` does not count them.
    pub trashed: u64,
    pub trashed_bytes: u64,
}

/// The selected items of one volume.
#[derive(Default)]
struct Volume {
    removed: Vec<PathBuf>,
    trashed: Vec<PathBuf>,
}

impl Volume {
    /// The measure of all the items together, the bytes that the removed items free, and the
    /// bytes that move to the Trash.
    fn measure(&self, mounts: &Mounts) -> (Measure, u64, u64) {
        let all: Vec<PathBuf> = self.removed.iter().chain(&self.trashed).cloned().collect();
        let union = measure_paths(&all, mounts);
        let (removed, trashed) = match (self.removed.is_empty(), self.trashed.is_empty()) {
            (_, true) => (union.reclaimable_bytes, 0),
            (true, false) => (0, union.disk_bytes),
            // ponytail: a volume with both actions walks its removed items twice; keep the
            // bytes of each root in the walk if a mixed cleanup is too slow.
            (false, false) => {
                let removed = measure_paths(&self.removed, mounts);
                (
                    removed.reclaimable_bytes,
                    union.disk_bytes.saturating_sub(removed.disk_bytes),
                )
            }
        };
        (union, removed, trashed)
    }
}

impl App {
    /// Measures the candidates at `paths` together, as a permanent delete of each: see
    /// [`App::measure_plan`].
    pub fn measure_selection(&self, paths: &[String]) -> Result<SelectionSize, AppError> {
        let items: Vec<JobRequest> = paths
            .iter()
            .map(|path| JobRequest {
                path: path.clone(),
                action: JobAction::Delete,
            })
            .collect();
        self.measure_plan(&items)
    }

    /// Measures the candidates of `items` together, and the free space of each volume after
    /// their cleanup, in one walk of each volume. A repeated or nested path counts once, and a
    /// hard-linked file is reclaimable only when all its links are selected. An item counts only
    /// for the volume of its path, found by its device. A delete or a clean command adds its
    /// reclaimable bytes to the free space after; the other actions move the item to the Trash,
    /// on the same disk. The walk does not enter a mount point of the mount table, which it reads
    /// once; a failed read fails the call with its reason. Only candidates of the last scan or
    /// cache list are accepted, as in [`App::clean`].
    pub fn measure_plan(&self, items: &[JobRequest]) -> Result<SelectionSize, AppError> {
        let mut found = {
            let st = self.lock();
            items
                .iter()
                .map(|item| Ok((st.selected(&item.path)?.path, item.action)))
                .collect::<Result<Vec<_>, AppError>>()?
        };
        found.sort_by(|a, b| a.0.cmp(&b.0));
        found.dedup_by(|a, b| a.0 == b.0);
        let count = found.len() as u64;
        // `None` holds the items whose device is unknown: they count in the sizes only.
        let mut groups: BTreeMap<Option<u64>, Volume> = BTreeMap::new();
        for (path, action) in found {
            let volume = groups.entry(device(&path)).or_default();
            match action {
                JobAction::Delete | JobAction::Command => volume.removed.push(path),
                _ => volume.trashed.push(path),
            }
        }
        let mounts = Mounts::read()?;
        let mut total = Measure::default();
        let mut volumes = Vec::new();
        let mut left_out = Vec::new();
        for (dev, volume) in groups {
            let (measure, removed, trashed_bytes) = volume.measure(&mounts);
            add(&mut total, measure);
            let any = volume.removed.iter().chain(&volume.trashed).next();
            match (dev, any.map(|p| free_bytes_of(p))) {
                (Some(_), Some(Ok((mount, free_bytes)))) => volumes.push(VolumeFree {
                    mount,
                    free_bytes,
                    free_after: free_bytes.saturating_add(removed),
                    removed: volume.removed.len() as u64,
                    trashed: volume.trashed.len() as u64,
                    trashed_bytes,
                }),
                _ => left_out.extend(
                    volume
                        .removed
                        .iter()
                        .chain(&volume.trashed)
                        .map(|p| p.display().to_string()),
                ),
            }
        }
        volumes.sort_by(|a, b| a.mount.cmp(&b.mount));
        Ok(SelectionSize {
            count,
            size: total.disk_bytes,
            logical_bytes: total.logical_bytes,
            reclaimable_bytes: total.reclaimable_bytes,
            estimated: total.estimated(),
            size_notes: total.notes,
            free: FreeAfter { volumes, left_out },
        })
    }
}

/// A batch of cleanups: one [`App::clean`] call, one [`App::run_clean_command`], or the
/// cleanups of one `start_jobs` call. It measures the free space of each volume of its items
/// before the first item starts, and writes one `clean_space` row for each volume after the last
/// item ends. Its run id is the first `events` id of its items.
pub(crate) struct Batch {
    /// The mount point and the free bytes before the batch, of each volume once.
    before: Vec<(String, u64)>,
    state: Mutex<BatchState>,
}

struct BatchState {
    /// The smallest `events` id of the items so far.
    run: Option<i64>,
    /// The items that have not ended yet.
    left: usize,
}

impl Batch {
    /// Notes the `events` id of a cleanup of the batch.
    pub(crate) fn note(&self, run: Option<i64>) {
        let mut st = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(run) = run {
            st.run = Some(st.run.map_or(run, |r| r.min(run)));
        }
    }
}

impl App {
    /// Starts a batch of `left` cleanups of the candidates at `paths`: measures the free space of
    /// each volume that holds one of them.
    pub(crate) fn start_batch(&self, paths: &[&str], left: usize) -> Arc<Batch> {
        let found: Vec<Found> = {
            let st = self.lock();
            paths.iter().filter_map(|p| st.selected(p).ok()).collect()
        };
        let mut before: Vec<(String, u64)> = Vec::new();
        for (mount, free) in found.iter().filter_map(space_before) {
            if !before.iter().any(|(m, _)| *m == mount) {
                before.push((mount, free));
            }
        }
        Arc::new(Batch {
            before,
            state: Mutex::new(BatchState { run: None, left }),
        })
    }

    /// Ends one cleanup of `batch`. After the last one, it writes the scan cache, measures each
    /// volume again, and writes its `clean_space` row. A batch that recorded no event writes none.
    pub(crate) fn end_batch_item(&self, batch: &Batch) {
        let run = {
            let mut st = batch.state.lock().unwrap_or_else(PoisonError::into_inner);
            st.left = st.left.saturating_sub(1);
            if st.left > 0 {
                return;
            }
            st.run
        };
        self.save_scan_cache();
        let Some(run) = run else { return };
        for (mount, free_before) in &batch.before {
            // The cleaned folders can be gone, so the mount point names the volume now.
            match free_bytes_of(Path::new(mount)) {
                Ok((_, free_after)) => {
                    self.history_store()
                        .record_space(run, mount, *free_before, free_after);
                }
                Err(e) => eprintln!(
                    "dclean: cannot measure the free space of {mount}: {}",
                    e.message
                ),
            }
        }
    }
}

/// The mount point and the free bytes of the volume of `candidate` before a clean, or `None`
/// when they cannot be read. A container engine prune frees space in its VM disk, which is no
/// folder of the candidate, so it has no measure.
fn space_before(candidate: &Found) -> Option<(String, u64)> {
    if matches!(candidate.guard, Some(Guard::ContainerEngine(_))) {
        return None;
    }
    let path = &candidate.path;
    free_bytes_of(path)
        .inspect_err(|e| {
            eprintln!(
                "dclean: cannot measure the free space of {}: {}",
                path.display(),
                e.message
            );
        })
        .ok()
}

/// The device of `path`, without following a symlink.
fn device(path: &Path) -> Option<u64> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    dclean_core::fsmeta::identity(path, &meta)
        .ok()
        .map(|(dev, _)| dev)
}

/// Adds the measure of one volume to `total`. Two volumes share no file, so the sizes add up.
fn add(total: &mut Measure, m: Measure) {
    total.logical_bytes += m.logical_bytes;
    total.disk_bytes += m.disk_bytes;
    total.reclaimable_bytes += m.reclaimable_bytes;
    total.notes.extend(m.notes);
    total.notes.sort();
    total.notes.dedup();
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use dclean_core::{Config, measure};

    use super::*;

    #[test]
    fn free_after_selection() {
        let dir = dunce::canonicalize(std::env::temp_dir())
            .unwrap()
            .join(format!("dclean-free-after-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for project in ["web", "api", "gone"] {
            std::fs::create_dir_all(dir.join(project).join("node_modules/dep")).unwrap();
            std::fs::write(dir.join(project).join("package.json"), "{}").unwrap();
            std::fs::write(
                dir.join(project).join("node_modules/dep/f"),
                vec![1u8; 64 * 1024],
            )
            .unwrap();
        }
        let app = crate::test_app(Config::default(), dir.join("config"), Arc::new(|_| {}));
        let add = |project: &str, action| JobRequest {
            path: app
                .add_candidate(&dir.join(project).join("node_modules").display().to_string())
                .unwrap()
                .path,
            action,
        };
        let items = [
            add("web", JobAction::Delete),
            add("api", JobAction::Trash),
            add("gone", JobAction::Delete),
        ];
        std::fs::remove_dir_all(dir.join("gone")).unwrap();
        let web = measure(&dir.join("web/node_modules"));
        let api = measure(&dir.join("api/node_modules"));
        let mount = crate::disk_usage_of(&dir).unwrap().mount;

        let plan = app.measure_plan(&items).unwrap();
        let free = &plan.free;
        let refused = app.measure_plan(&[JobRequest {
            path: dir.join("config").display().to_string(),
            action: JobAction::Delete,
        }]);
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!(free.volumes.len(), 1, "{free:?}");
        let volume = &free.volumes[0];
        assert_eq!(volume.mount, mount);
        assert_eq!(
            volume.free_after - volume.free_bytes,
            web.reclaimable_bytes,
            "only the deleted item frees space"
        );
        assert_eq!((volume.removed, volume.trashed), (1, 1));
        assert_eq!(volume.trashed_bytes, api.disk_bytes);
        assert_eq!(free.left_out, [items[2].path.clone()]);
        assert_eq!(plan.count, 3);
        assert_eq!(
            plan.size,
            web.disk_bytes + api.disk_bytes,
            "one walk gives the sizes too"
        );
        assert!(refused.unwrap_err().message.contains("not a candidate"));
    }

    /// A folder with two projects, `web` and `api`, each with a `node_modules` candidate, and the
    /// app with both added.
    fn two_projects(name: &str) -> (PathBuf, crate::App, Vec<String>) {
        let dir = dunce::canonicalize(std::env::temp_dir())
            .unwrap()
            .join(format!("dclean-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for project in ["web", "api"] {
            std::fs::create_dir_all(dir.join(project).join("node_modules/dep")).unwrap();
            std::fs::write(dir.join(project).join("package.json"), "{}").unwrap();
        }
        let app = crate::test_app(Config::default(), dir.join("config"), Arc::new(|_| {}));
        let paths = ["web", "api"]
            .map(|p| {
                app.add_candidate(&dir.join(p).join("node_modules").display().to_string())
                    .unwrap()
                    .path
            })
            .to_vec();
        (dir, app, paths)
    }

    /// The `clean_space` rows as `(run_id, volume)`, and the `events` ids, of the history in `dir`.
    fn space_rows(dir: &Path) -> (Vec<(i64, String)>, Vec<i64>) {
        let db = rusqlite::Connection::open(dir.join("config/history.db")).unwrap();
        let rows = db
            .prepare("SELECT run_id, volume FROM clean_space")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        let events = db
            .prepare("SELECT id FROM events ORDER BY id")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        (rows, events)
    }

    #[test]
    fn clean_records_free_space() {
        let (dir, app, paths) = two_projects("clean-space");
        let mount = crate::disk_usage_of(&dir).unwrap().mount;

        let results = app.clean(&paths, crate::Method::Delete);
        let (rows, events) = space_rows(&dir);
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(results.iter().all(|r| r.ok), "{results:?}");
        assert_eq!(events.len(), 2);
        assert_eq!(
            rows,
            [(events[0], mount)],
            "one row for the volume of the batch, with the first event id"
        );
    }

    #[test]
    fn start_jobs_records_free_space_once_for_the_batch() {
        let (dir, app, paths) = two_projects("jobs-space");
        let mount = crate::disk_usage_of(&dir).unwrap().mount;

        let jobs = app.start_jobs(
            paths
                .iter()
                .map(|path| JobRequest {
                    path: path.clone(),
                    action: JobAction::Delete,
                })
                .collect(),
        );
        let ids: Vec<u32> = jobs.iter().map(|j| j.id).collect();
        let ended = app.wait_jobs(&ids, |_| {});
        let (rows, events) = space_rows(&dir);
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(
            ended.iter().all(|j| j.state == crate::JobState::Done),
            "{ended:?}"
        );
        assert_eq!(events.len(), 2);
        assert_eq!(
            rows,
            [(events[0], mount)],
            "one row when both jobs are done"
        );
    }
}
