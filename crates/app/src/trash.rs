//! The Trash of the user: its measure, cached until a job changes it, and the empty-trash job.

use std::path::PathBuf;
use std::sync::{MutexGuard, PoisonError};

use dclean_core::{Safety, TrashDir, TrashStatus, empty_trash, trash_dirs, trash_status};

use crate::jobs::Outcome;
use crate::{App, HistoryMethod, JobState, history};

#[derive(Default)]
pub(crate) struct TrashCache {
    /// The Trash folders; `None` means the folders of this system, from [`trash_dirs`].
    dirs: Option<Vec<TrashDir>>,
    /// The last measure; `None` until measured, and again after a job changes the Trash.
    status: Option<TrashStatus>,
}

impl App {
    fn trash_cache(&self) -> MutexGuard<'_, TrashCache> {
        self.0.trash.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The home Trash, and the Trash of the volume of the scan root when it is another volume.
    fn trash_folders(&self) -> Vec<TrashDir> {
        if let Some(dirs) = &self.trash_cache().dirs {
            return dirs.clone();
        }
        let mounts: Vec<PathBuf> = self
            .disk_usage(None)
            .map(|d| vec![PathBuf::from(d.mount)])
            .unwrap_or_default();
        trash_dirs(&mounts)
    }

    /// The size and item count of the Trash. Measured once, and again after a trash, uninstall,
    /// or empty-trash job, or when `refresh` is true.
    pub fn trash_status(&self, refresh: bool) -> TrashStatus {
        if !refresh && let Some(status) = &self.trash_cache().status {
            return status.clone();
        }
        let status = trash_status(&self.trash_folders());
        self.trash_cache().status = Some(status.clone());
        status
    }

    /// Makes the next [`App::trash_status`] measure the Trash again.
    pub(crate) fn forget_trash(&self) {
        self.trash_cache().status = None;
    }

    /// The path of the home Trash, the path of an empty-trash job.
    pub(crate) fn home_trash_path(&self) -> String {
        self.trash_folders()
            .first()
            .map(|d| d.items.display().to_string())
            .unwrap_or_default()
    }

    /// Empties the Trash and records the freed bytes in the history as a delete of the rule
    /// `trash`: emptying the Trash deletes for good.
    pub(crate) fn empty_trash_job(&self) -> Outcome {
        let dirs = self.trash_folders();
        let result = crate::job_mounts(dclean_core::Mounts::read())
            .and_then(|mounts| Ok(empty_trash(&dirs, &mounts)?));
        self.forget_trash();
        let (freed_bytes, error) = match result {
            Ok(freed) => (freed, None),
            Err(e) => (0, Some(e.message)),
        };
        self.history_store().record(&history::Cleanup {
            path: &dirs.first().map(|d| d.items.clone()).unwrap_or_default(),
            method: HistoryMethod::Delete,
            freed_bytes,
            error: error.as_deref(),
            rule_id: "trash",
            ecosystem: "trash",
            project: None,
            // Emptying the Trash deletes for good.
            safety: Safety::Dangerous,
            command: None,
        });
        let state = if error.is_none() {
            JobState::Done
        } else {
            JobState::Failed
        };
        (state, freed_bytes, error)
    }

    #[cfg(test)]
    pub(crate) fn set_trash_dirs(&self, dirs: Vec<TrashDir>) {
        *self.trash_cache() = TrashCache {
            dirs: Some(dirs),
            status: None,
        };
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;
    use std::sync::Arc;

    use dclean_core::Config;

    use super::*;
    use crate::{HistoryFilter, JobAction, JobRequest};

    fn fixture(name: &str) -> (PathBuf, PathBuf, App) {
        let dir =
            std::env::temp_dir().join(format!("dclean-app-trash-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let items = dir.join("Trash/files");
        fs::create_dir_all(&items).unwrap();
        let app = crate::test_app(Config::default(), dir.join("config"), Arc::new(|_| {}));
        app.set_trash_dirs(vec![TrashDir {
            items: items.clone(),
            info: None,
        }]);
        (dir, items, app)
    }

    fn trashed(items: &Path, name: &str) {
        fs::write(items.join(name), vec![1u8; 16 << 10]).unwrap();
    }

    fn empty_trash_request() -> JobRequest {
        JobRequest {
            path: "ignored".into(),
            action: JobAction::EmptyTrash,
        }
    }

    #[test]
    fn trash_status_is_cached_until_a_refresh() {
        let (dir, items, app) = fixture("cache");
        trashed(&items, "a");

        let first = app.trash_status(false);
        trashed(&items, "b");
        let cached = app.trash_status(false);
        let refreshed = app.trash_status(true);
        fs::remove_dir_all(dir).unwrap();

        assert_eq!(first.items, 1);
        assert_eq!(cached, first);
        assert_eq!(refreshed.items, 2);
    }

    #[test]
    fn empty_trash_job_empties_measures_again_and_records_history() {
        let (dir, items, app) = fixture("empty");
        trashed(&items, "a");
        assert_eq!(app.trash_status(false).items, 1);

        let ids: Vec<u32> = app
            .start_jobs(vec![empty_trash_request()])
            .iter()
            .map(|j| j.id)
            .collect();
        let ended = app.wait_jobs(&ids, |_| {});
        let status = app.trash_status(false);
        let history = app.history(&HistoryFilter::default()).unwrap();
        fs::remove_dir_all(dir).unwrap();

        assert_eq!(ended[0].state, JobState::Done, "{:?}", ended[0].error);
        assert_eq!(ended[0].path, items.display().to_string());
        assert!(ended[0].freed_bytes >= 16 << 10);
        assert_eq!(status.items, 0);
        assert_eq!(history[0].method, HistoryMethod::Delete);
        assert_eq!(history[0].rule_id, "trash");
        assert_eq!(history[0].freed_bytes, ended[0].freed_bytes);
    }
}
