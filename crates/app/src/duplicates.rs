//! The duplicate files, over `dclean_core::find_duplicates`. A removal runs as jobs: one
//! [`crate::JobAction::Duplicate`] job per selected member of a group of the last result.

use std::path::Path;
use std::sync::PoisonError;

use dclean_core::{
    DuplicateGroup, Duplicates, Safety, expand_home, move_to_trash, verify_duplicate,
};

use crate::jobs::Outcome;
use crate::{App, AppError, Event, HistoryMethod, JobState, history};

/// The smallest file that `find_duplicates` reads when the request names no size.
const DEFAULT_MIN_SIZE: u64 = 1024 * 1024;

impl App {
    /// The groups of duplicate files of at least `min_size` bytes (1 MiB when `None`) under
    /// `roots`, or under the root of the last scan when `roots` is empty, and under the
    /// `references` folders, whose copies are references. Blocks until the files are read, and
    /// sends the progress as [`Event::DuplicatesProgress`]. It replaces the last result; a
    /// duplicate job accepts only its members that are not references.
    pub fn find_duplicates(
        &self,
        roots: Vec<String>,
        references: Vec<String>,
        min_size: Option<u64>,
    ) -> Result<Duplicates, AppError> {
        let (roots, config) = {
            let st = self.lock();
            let roots = if roots.is_empty() {
                vec![st.root.clone()]
            } else {
                roots.iter().map(|r| expand_home(r)).collect()
            };
            (roots, st.config.clone())
        };
        let references: Vec<_> = references.iter().map(|r| expand_home(r)).collect();
        let emit = &self.0.emit;
        let found = dclean_core::find_duplicates(
            &roots,
            &references,
            min_size.unwrap_or(DEFAULT_MIN_SIZE),
            &config,
            &|p| emit(Event::DuplicatesProgress(p)),
        )?;
        self.lock().duplicates = Some(found.clone());
        Ok(found)
    }

    /// The group of the last result that has a member at `path`.
    pub(crate) fn duplicate_group(&self, path: &Path) -> Option<DuplicateGroup> {
        self.lock()
            .duplicates
            .as_ref()?
            .groups
            .iter()
            .find(|g| g.files.iter().any(|f| f.path == path))
            .cloned()
    }

    /// Moves one member of a group to the Trash when it is not a reference copy, it is still
    /// the file that the find saw, and another member of its group still is too. Records the
    /// history with the method trash and the rule and ecosystem `duplicate`.
    pub(crate) fn duplicate_job(&self, path: &str) -> Outcome {
        let path = expand_home(path);
        let removal = self
            .0
            .duplicate_removal
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let Some(group) = self.duplicate_group(&path) else {
            return (
                JobState::Failed,
                0,
                Some("not a member of the last find_duplicates result".into()),
            );
        };
        let target = group.files.iter().find(|f| f.path == path);
        let kept = group
            .files
            .iter()
            .any(|f| f.path != path && verify_duplicate(f).is_ok());
        let error = reference_copy(&group, &path)
            .or_else(|| {
                target
                    .and_then(|f| verify_duplicate(f).err())
                    .map(|e| e.to_string())
            })
            .or_else(|| {
                (!kept).then(|| {
                    format!(
                        "{}: no other copy of the group is unchanged: find duplicates again",
                        path.display()
                    )
                })
            })
            .or_else(|| move_to_trash(&path).err().map(|e| e.to_string()));
        let freed_bytes = if error.is_none() { group.len } else { 0 };
        if error.is_none()
            && let Some(found) = &mut self.lock().duplicates
        {
            for g in &mut found.groups {
                g.files.retain(|f| f.path != path);
            }
            found.groups.retain(|g| g.files.len() > 1);
        }
        drop(removal);
        self.history_store().record(&history::Cleanup {
            path: &path,
            method: HistoryMethod::Trash,
            freed_bytes,
            error: error.as_deref(),
            rule_id: "duplicate",
            ecosystem: "duplicate",
            project: None,
            // The same content is not always redundant: a copy may belong where it is.
            safety: Safety::Caution,
            command: None,
        });
        let state = if error.is_none() {
            JobState::Done
        } else {
            JobState::Failed
        };
        (state, freed_bytes, error)
    }
}

/// Why the member of `group` at `path` cannot move: it is a reference copy.
pub(crate) fn reference_copy(group: &DuplicateGroup, path: &Path) -> Option<String> {
    group
        .files
        .iter()
        .any(|f| f.path == path && f.reference)
        .then(|| format!("{} is a reference copy: it never moves", path.display()))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};
    use std::time::SystemTime;

    use dclean_core::{Config, DuplicatePhase};

    use crate::{App, Event, HistoryFilter, HistoryMethod, Job, JobAction, JobRequest, JobState};

    /// A fresh folder with the duplicate files `a` and `b`, and the file `other`.
    fn fixture(name: &str) -> (PathBuf, App) {
        let dir =
            std::env::temp_dir().join(format!("dclean-app-dup-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("files")).unwrap();
        let dir = dir.canonicalize().unwrap();
        fs::write(dir.join("files/a"), "same").unwrap();
        fs::write(dir.join("files/b"), "same").unwrap();
        fs::write(dir.join("files/other"), "else").unwrap();
        let app = crate::test_app(Config::default(), dir.join("config"), Arc::new(|_| {}));
        (dir, app)
    }

    fn duplicate(path: &Path) -> JobRequest {
        JobRequest {
            path: path.display().to_string(),
            action: JobAction::Duplicate,
        }
    }

    fn error(job: &Job) -> String {
        job.error.clone().unwrap_or_default()
    }

    #[test]
    fn duplicates_progress_reaches_the_emitter() {
        let (dir, _) = fixture("progress");
        let events = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&events);
        let app = crate::test_app(
            Config::default(),
            dir.join("config"),
            Arc::new(move |e| sink.lock().unwrap().push(e)),
        );
        let found = app
            .find_duplicates(
                vec![dir.join("files").display().to_string()],
                vec![],
                Some(1),
            )
            .unwrap();
        fs::remove_dir_all(&dir).unwrap();

        let events = events.lock().unwrap();
        let Some(Event::DuplicatesProgress(last)) = events.last() else {
            panic!("no progress: {events:?}");
        };
        assert_eq!(last.phase, DuplicatePhase::Hashing);
        assert_eq!(last.groups, found.groups.len() as u64);
        // The three files have one size, so each is read.
        assert_eq!((last.files, last.total), (3, 3));
    }

    #[test]
    fn duplicate_job_refuses_a_path_outside_the_last_result() {
        let (dir, app) = fixture("outside");
        let before = app.start_jobs(vec![duplicate(&dir.join("files/a"))]);
        let found = app
            .find_duplicates(
                vec![dir.join("files").display().to_string()],
                vec![],
                Some(1),
            )
            .unwrap();
        let after = app.start_jobs(vec![duplicate(&dir.join("files/other"))]);
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(found.groups.len(), 1);
        for job in [&before[0], &after[0]] {
            assert_eq!(job.state, JobState::Failed);
            assert!(
                error(job).contains("not a member of the last find_duplicates result"),
                "{job:?}"
            );
        }
    }

    /// No file reaches the Trash: the only job that runs fails its check, so the test never
    /// touches the Trash of the user.
    #[test]
    fn duplicate_job_refuses_the_last_copy_and_a_changed_file() {
        let (dir, app) = fixture("last");
        let (a, b) = (dir.join("files/a"), dir.join("files/b"));
        app.find_duplicates(
            vec![dir.join("files").display().to_string()],
            vec![],
            Some(1),
        )
        .unwrap();
        fs::File::options()
            .write(true)
            .open(&a)
            .unwrap()
            .set_modified(SystemTime::UNIX_EPOCH)
            .unwrap();

        let started = app.start_jobs(vec![duplicate(&a), duplicate(&b)]);
        let ended = app.wait_jobs(&[started[0].id], |_| {});
        let history = app.history(&HistoryFilter::default()).unwrap();
        let kept = a.exists() && b.exists();
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(started[1].state, JobState::Failed);
        assert!(error(&started[1]).contains("would keep no copy"));
        assert_eq!(ended[0].state, JobState::Failed);
        assert!(error(&ended[0]).contains("changed"), "{:?}", ended[0]);
        assert!(kept);
        assert_eq!(history.len(), 1, "only the job that ran is recorded");
        assert_eq!(history[0].method, HistoryMethod::Trash);
        assert_eq!(history[0].rule_id, "duplicate");
        assert!(!history[0].ok);
    }

    fn find_with_reference(app: &App, dir: &Path, reference: &str) {
        app.find_duplicates(
            vec![dir.join("files").display().to_string()],
            vec![dir.join(reference).display().to_string()],
            Some(1),
        )
        .unwrap();
    }

    fn touch_epoch(path: &Path) {
        fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(SystemTime::UNIX_EPOCH)
            .unwrap();
    }

    /// No file reaches the Trash: each job fails its check.
    #[test]
    fn duplicates_reference_guard_refuses_a_reference_copy_also_after_it_changed() {
        let (dir, app) = fixture("ref-copy");
        fs::create_dir_all(dir.join("ref")).unwrap();
        let copy = dir.join("ref/c");
        fs::write(&copy, "same").unwrap();
        find_with_reference(&app, &dir, "ref");

        let started = app.start_jobs(vec![duplicate(&copy)]);
        touch_epoch(&copy);
        let (state, _, removal) = app.duplicate_job(&copy.display().to_string());
        let kept = copy.exists();
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(started[0].state, JobState::Failed);
        let reason = format!("{} is a reference copy: it never moves", copy.display());
        assert!(error(&started[0]).contains(&reason), "{:?}", started[0]);
        assert_eq!(state, JobState::Failed);
        assert!(removal.unwrap_or_default().contains(&reason));
        assert!(kept);
    }

    /// No file reaches the Trash: each job fails its check.
    #[test]
    fn duplicates_reference_guard_refuses_every_copy_of_a_group_of_only_references() {
        let (dir, app) = fixture("ref-only");
        find_with_reference(&app, &dir, "files");

        let started = app.start_jobs(vec![
            duplicate(&dir.join("files/a")),
            duplicate(&dir.join("files/b")),
        ]);
        fs::remove_dir_all(&dir).unwrap();

        for job in &started {
            assert_eq!(job.state, JobState::Failed);
            assert!(error(job).contains("is a reference copy"), "{job:?}");
        }
    }

    /// A group of `files/other` and the reference copy `ref/c`: when the reference copy changed,
    /// the group would keep no unchanged copy, so `files/other` stays.
    #[test]
    fn duplicates_reference_guard_keeps_a_copy_when_the_reference_changed() {
        let (dir, app) = fixture("ref-stale");
        fs::create_dir_all(dir.join("ref")).unwrap();
        fs::write(dir.join("ref/c"), "else").unwrap();
        find_with_reference(&app, &dir, "ref");
        touch_epoch(&dir.join("ref/c"));
        let other = dir.join("files/other");

        let started = app.start_jobs(vec![duplicate(&other)]);
        let ended = app.wait_jobs(&[started[0].id], |_| {});
        let kept = other.exists();
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(ended[0].state, JobState::Failed);
        assert!(
            error(&ended[0]).contains("no other copy of the group is unchanged"),
            "{:?}",
            ended[0]
        );
        assert!(kept);
    }

    /// Two jobs of the group `ref/c`, `files/a`, `files/b` run at once while `ref/c` changed:
    /// the first one moves its copy, and the second sees it gone and keeps its own.
    #[test]
    fn duplicates_reference_guard_keeps_one_copy_when_two_jobs_run_at_once() {
        let (dir, app) = fixture("ref-race");
        fs::create_dir_all(dir.join("ref")).unwrap();
        fs::write(dir.join("ref/c"), "same").unwrap();
        find_with_reference(&app, &dir, "ref");
        touch_epoch(&dir.join("ref/c"));
        let (a, b) = (dir.join("files/a"), dir.join("files/b"));

        let started = app.start_jobs(vec![duplicate(&a), duplicate(&b)]);
        let ids: Vec<u32> = started.iter().map(|j| j.id).collect();
        let ended = app.wait_jobs(&ids, |_| {});
        let kept = usize::from(a.exists()) + usize::from(b.exists());
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(kept, 1, "{ended:?}");
        let done = ended.iter().filter(|j| j.state == JobState::Done).count();
        assert_eq!(done, 1, "{ended:?}");
    }
}
