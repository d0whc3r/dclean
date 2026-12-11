//! The duplicate files, over `dclean_core::find_duplicates`. A removal runs as jobs: one
//! [`crate::JobAction::Duplicate`] job per selected member of a group of the last result. A
//! paused search waits in [`PAUSED_FILE`] in the config folder, with the hashes it read.

use std::fs;
use std::io::{BufReader, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use dclean_core::{
    DuplicateGroup, DuplicatePhase, Duplicates, DuplicatesProgress, HashCache, Safety, expand_home,
    move_to_trash, verify_duplicate, write_atomic_with,
};
use serde::de::{DeserializeOwned, IgnoredAny};
use serde::{Deserialize, Serialize};

use crate::jobs::Outcome;
use crate::{
    App, AppError, DuplicateSearch, Event, HistoryMethod, JobState, PausedDuplicates, history,
};

/// The smallest file that `find_duplicates` reads when the request names no size.
const DEFAULT_MIN_SIZE: u64 = 1024 * 1024;
/// The paused duplicate search, in the config folder.
const PAUSED_FILE: &str = "duplicates-paused.json";
/// How long a paused search stays.
const KEEP_PAUSED: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// What [`PAUSED_FILE`] holds, with the hashes as `H`.
// ponytail: one JSON file with every hash read so far, written whole at each pause; it grows
// with the files read. Write it in parts if searches of millions of files pause often.
#[derive(Serialize, Deserialize)]
struct Saved<H> {
    search: PausedDuplicates,
    hashes: H,
}

/// What a duplicate search reads.
struct Scope {
    roots: Vec<PathBuf>,
    references: Vec<PathBuf>,
    min_size: u64,
}

impl Scope {
    fn is_of(&self, paused: &PausedDuplicates) -> bool {
        self.min_size == paused.min_size
            && display(&self.roots) == paused.roots
            && display(&self.references) == paused.references
    }
}

fn display(paths: &[PathBuf]) -> Vec<String> {
    paths.iter().map(|p| p.display().to_string()).collect()
}

/// Makes `slot` the stop flag of a new run, and stops the run that it held.
fn start_run(slot: &mut Option<Arc<AtomicBool>>) -> Arc<AtomicBool> {
    let stop = Arc::new(AtomicBool::new(false));
    if let Some(old) = slot.replace(Arc::clone(&stop)) {
        old.store(true, Ordering::Relaxed);
    }
    stop
}

impl App {
    /// The groups of duplicate files of at least `min_size` bytes (1 MiB when `None`) under
    /// `roots`, or under the root of the last scan when `roots` is empty, and under the
    /// `references` folders, whose copies are references. Blocks until the files are read, and
    /// sends the progress as [`Event::DuplicatesProgress`]. It cannot pause, and it neither
    /// reads nor writes the paused search. It replaces the last result; a duplicate job accepts
    /// only its members that are not references.
    pub fn find_duplicates(
        &self,
        roots: Vec<String>,
        references: Vec<String>,
        min_size: Option<u64>,
    ) -> Result<Duplicates, AppError> {
        let scope = self.duplicate_scope(roots, references, min_size);
        let found = self
            .run_duplicates(&scope, None, &AtomicBool::new(false), &|_| {})?
            .ok_or_else(|| AppError::new("the search for duplicates stopped before the end"))?;
        self.lock().duplicates = Some(found.clone());
        Ok(found)
    }

    /// As `find_duplicates`, until the files are read or `pause_duplicates` or
    /// `cancel_duplicates` stops it. It cancels a running search and deletes the paused one.
    pub fn start_duplicates(
        &self,
        roots: Vec<String>,
        references: Vec<String>,
        min_size: Option<u64>,
    ) -> Result<DuplicateSearch, AppError> {
        let scope = self.duplicate_scope(roots, references, min_size);
        let stop = {
            let mut run = self.duplicate_run();
            self.remove_paused()?;
            start_run(&mut run)
        };
        self.search_duplicates(&scope, HashCache::default(), &stop)
    }

    /// Continues the paused search, when the request reads the same folders with the same
    /// smallest size, as `start_duplicates` does. It reads again only the files whose device,
    /// inode, size, modification time, or status change time changed since the pause.
    pub fn resume_duplicates(
        &self,
        roots: Vec<String>,
        references: Vec<String>,
        min_size: Option<u64>,
    ) -> Result<DuplicateSearch, AppError> {
        let scope = self.duplicate_scope(roots, references, min_size);
        let (hashes, stop) = {
            let mut run = self.duplicate_run();
            let saved = self.load_paused::<HashCache>()?.ok_or_else(|| {
                AppError::new("no search for duplicates is paused: start a new search")
            })?;
            if !scope.is_of(&saved.search) {
                return Err(AppError::new(
                    "the folders or the smallest size changed since the pause: start a new search",
                ));
            }
            (saved.hashes, start_run(&mut run))
        };
        self.search_duplicates(&scope, hashes, &stop)
    }

    /// Stops the running search and keeps it for `resume_duplicates`. Does nothing when no
    /// search runs, for example when it ended just before.
    pub fn pause_duplicates(&self) -> Result<(), AppError> {
        if let Some(stop) = self.duplicate_run().as_ref() {
            stop.store(true, Ordering::Relaxed);
        }
        Ok(())
    }

    /// Stops the running search, and deletes the paused one.
    pub fn cancel_duplicates(&self) -> Result<(), AppError> {
        let mut run = self.duplicate_run();
        if let Some(stop) = run.take() {
            stop.store(true, Ordering::Relaxed);
        }
        self.remove_paused()
    }

    /// The paused search, without its hashes; `None` when there is none or it paused 7 days
    /// ago or more.
    pub fn paused_duplicates(&self) -> Result<Option<PausedDuplicates>, AppError> {
        let _run = self.duplicate_run();
        Ok(self.load_paused::<IgnoredAny>()?.map(|saved| saved.search))
    }

    fn duplicate_scope(
        &self,
        roots: Vec<String>,
        references: Vec<String>,
        min_size: Option<u64>,
    ) -> Scope {
        let roots = if roots.is_empty() {
            vec![self.lock().root.clone()]
        } else {
            roots.iter().map(|r| expand_home(r)).collect()
        };
        Scope {
            roots,
            references: references.iter().map(|r| expand_home(r)).collect(),
            min_size: min_size.unwrap_or(DEFAULT_MIN_SIZE),
        }
    }

    fn duplicate_run(&self) -> MutexGuard<'_, Option<Arc<AtomicBool>>> {
        self.0
            .duplicate_run
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// The core search of `scope`, with its progress sent as events and to `seen`.
    fn run_duplicates(
        &self,
        scope: &Scope,
        hashes: Option<&mut HashCache>,
        stop: &AtomicBool,
        seen: &(dyn Fn(DuplicatesProgress) + Sync),
    ) -> Result<Option<Duplicates>, AppError> {
        let config = self.lock().config.clone();
        let emit = &self.0.emit;
        Ok(dclean_core::find_duplicates(
            &scope.roots,
            &scope.references,
            scope.min_size,
            &config,
            &|p| {
                seen(p);
                emit(Event::DuplicatesProgress(p));
            },
            hashes,
            stop,
        )?)
    }

    /// Runs the search of `scope` until it ends or `stop` is set. A stop that leaves `stop` the
    /// running flag is a pause: the search and `hashes` go to the paused search file.
    fn search_duplicates(
        &self,
        scope: &Scope,
        mut hashes: HashCache,
        stop: &Arc<AtomicBool>,
    ) -> Result<DuplicateSearch, AppError> {
        let last = Mutex::new(None);
        let found = self.run_duplicates(scope, Some(&mut hashes), stop, &|p| {
            *last.lock().unwrap_or_else(PoisonError::into_inner) = Some(p);
        });
        let mut run = self.duplicate_run();
        let running = run.as_ref().is_some_and(|r| Arc::ptr_eq(r, stop));
        if running {
            *run = None;
        }
        match found? {
            Some(found) => {
                if running {
                    self.remove_paused()?;
                }
                self.lock().duplicates = Some(found.clone());
                Ok(DuplicateSearch::Finished { found })
            }
            None if running => {
                let progress = last.into_inner().unwrap_or_else(PoisonError::into_inner);
                let paused = self.save_paused(scope, progress, hashes)?;
                Ok(DuplicateSearch::Paused { paused })
            }
            None => Ok(DuplicateSearch::Cancelled),
        }
    }

    /// Writes the paused search of `scope` to the paused search file.
    fn save_paused(
        &self,
        scope: &Scope,
        progress: Option<DuplicatesProgress>,
        hashes: HashCache,
    ) -> Result<PausedDuplicates, AppError> {
        let search = PausedDuplicates {
            roots: display(&scope.roots),
            references: display(&scope.references),
            min_size: scope.min_size,
            paused_at: history::now(),
            progress: progress.unwrap_or(DuplicatesProgress {
                phase: DuplicatePhase::Listing,
                files: 0,
                bytes: 0,
                total: 0,
                groups: 0,
            }),
        };
        fs::create_dir_all(&self.0.dir)?;
        let saved = Saved { search, hashes };
        write_atomic_with(&self.paused_path(), |out| {
            Ok(serde_json::to_writer(out, &saved)?)
        })?;
        Ok(saved.search)
    }

    fn paused_path(&self) -> PathBuf {
        self.0.dir.join(PAUSED_FILE)
    }

    /// The paused search file, with its hashes as `H`: [`IgnoredAny`] skips them. Refuses a
    /// damaged file, and deletes one older than 7 days.
    fn load_paused<H: DeserializeOwned>(&self) -> Result<Option<Saved<H>>, AppError> {
        let path = self.paused_path();
        let file = match fs::File::open(&path) {
            Ok(file) => file,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(AppError::new(format!("{}: {e}", path.display()))),
        };
        let saved: Saved<H> = serde_json::from_reader(BufReader::new(file)).map_err(|e| {
            eprintln!(
                "dclean: the paused search {} is damaged: {e}",
                path.display()
            );
            AppError::new("the paused search for duplicates is damaged: start a new search")
        })?;
        if history::now().saturating_sub(saved.search.paused_at) >= KEEP_PAUSED.as_secs() {
            self.remove_paused()?;
            return Ok(None);
        }
        Ok(Some(saved))
    }

    fn remove_paused(&self) -> Result<(), AppError> {
        let path = self.paused_path();
        match fs::remove_file(&path) {
            Err(e) if e.kind() != ErrorKind::NotFound => {
                Err(AppError::new(format!("{}: {e}", path.display())))
            }
            _ => Ok(()),
        }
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
    use std::sync::{Arc, Mutex, OnceLock};
    use std::time::SystemTime;

    use dclean_core::{Config, DuplicatePhase, Duplicates};

    use super::PAUSED_FILE;
    use crate::{
        App, DuplicateSearch, Event, HistoryFilter, HistoryMethod, Job, JobAction, JobRequest,
        JobState,
    };

    fn finished(search: DuplicateSearch) -> Duplicates {
        let DuplicateSearch::Finished { found } = search else {
            panic!("not finished: {search:?}");
        };
        found
    }

    /// A fresh folder with the duplicate files `a` and `b`, and the file `other`.
    fn fixture(name: &str) -> (PathBuf, App) {
        let dir =
            std::env::temp_dir().join(format!("dclean-app-dup-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("files")).unwrap();
        let dir = dunce::canonicalize(&dir).unwrap();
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

    fn files(dir: &Path) -> Vec<String> {
        vec![dir.join("files").display().to_string()]
    }

    /// A search of `files` by an app on `dir/config` that `stop` stops at the first report
    /// after a file is read.
    fn stopped(dir: &Path, stop: fn(&App)) -> DuplicateSearch {
        let handle = Arc::new(OnceLock::<App>::new());
        let me = Arc::clone(&handle);
        let app = App::new(
            Config::default(),
            dir.join("config"),
            Arc::new(move |e| {
                if let Event::DuplicatesProgress(p) = e
                    && p.phase == DuplicatePhase::Hashing
                    && p.files > 0
                {
                    stop(me.get().unwrap());
                }
            }),
        );
        handle.set(app.clone()).ok();
        app.start_duplicates(files(dir), vec![], Some(1)).unwrap()
    }

    fn paused(dir: &Path) -> crate::PausedDuplicates {
        let search = stopped(dir, |app| app.pause_duplicates().unwrap());
        let DuplicateSearch::Paused { paused } = search else {
            panic!("not paused: {search:?}");
        };
        paused
    }

    fn message<T: std::fmt::Debug>(result: Result<T, crate::AppError>) -> String {
        result.unwrap_err().message
    }

    #[test]
    fn duplicates_resume_continues_after_a_restart() {
        let (dir, _) = fixture("resume-restart");
        let paused = paused(&dir);
        let saved = dir.join("config").join(PAUSED_FILE).exists();
        // A new app on the same config folder, as after a restart.
        let events = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&events);
        let app = App::new(
            Config::default(),
            dir.join("config"),
            Arc::new(move |e| sink.lock().unwrap().push(e)),
        );
        let kept = app.paused_duplicates().unwrap();
        let found = finished(app.resume_duplicates(files(&dir), vec![], Some(1)).unwrap());
        let left = app.paused_duplicates().unwrap();
        let removed = !dir.join("config").join(PAUSED_FILE).exists();
        fs::remove_dir_all(&dir).unwrap();

        assert!(saved);
        assert_eq!(paused.roots, files(&dir));
        assert_eq!(paused.progress.phase, DuplicatePhase::Hashing);
        assert!(paused.progress.files > 0);
        assert_eq!(kept, Some(paused));
        assert_eq!(found.groups.len(), 1);
        let events = events.lock().unwrap();
        let Some(Event::DuplicatesProgress(last)) = events.last() else {
            panic!("no progress: {events:?}");
        };
        // The three files hold 12 bytes: a file read before the pause is not read again.
        assert!(last.bytes < 12, "{last:?}");
        assert_eq!(left, None);
        assert!(removed);
    }

    #[test]
    fn duplicates_resume_keeps_the_paused_search_through_a_cli_search() {
        let (dir, app) = fixture("resume-cli");
        let paused = paused(&dir);

        let found = app.find_duplicates(files(&dir), vec![], Some(1)).unwrap();
        let kept = app.paused_duplicates().unwrap();
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(found.groups.len(), 1);
        assert_eq!(kept, Some(paused));
    }

    #[test]
    fn duplicates_resume_pause_after_the_end_is_no_error() {
        let (dir, app) = fixture("resume-late-pause");
        finished(app.start_duplicates(files(&dir), vec![], Some(1)).unwrap());
        let paused = app.pause_duplicates();
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(paused, Ok(()));
    }

    #[test]
    fn duplicates_resume_refuses_a_changed_scope() {
        let (dir, app) = fixture("resume-scope");
        paused(&dir);

        let size = message(app.resume_duplicates(files(&dir), vec![], Some(2)));
        let folder = message(app.resume_duplicates(
            files(&dir),
            vec![dir.join("config").display().to_string()],
            Some(1),
        ));
        let kept = app.paused_duplicates().unwrap();
        fs::remove_dir_all(&dir).unwrap();

        for refused in [size, folder] {
            assert_eq!(
                refused,
                "the folders or the smallest size changed since the pause: start a new search"
            );
        }
        assert!(kept.is_some());
    }

    #[test]
    fn duplicates_resume_refuses_a_damaged_file() {
        let (dir, app) = fixture("resume-damaged");
        fs::create_dir_all(dir.join("config")).unwrap();
        fs::write(dir.join("config").join(PAUSED_FILE), "{\"search\": {").unwrap();

        let resumed = message(app.resume_duplicates(files(&dir), vec![], Some(1)));
        let listed = message(app.paused_duplicates());
        fs::remove_dir_all(&dir).unwrap();

        for refused in [resumed, listed] {
            assert_eq!(
                refused,
                "the paused search for duplicates is damaged: start a new search"
            );
        }
    }

    #[test]
    fn duplicates_resume_state_goes_after_a_new_search_a_cancel_or_7_days() {
        let (dir, app) = fixture("resume-delete");
        let file = dir.join("config").join(PAUSED_FILE);

        paused(&dir);
        finished(app.start_duplicates(files(&dir), vec![], Some(1)).unwrap());
        let after_search = file.exists();

        paused(&dir);
        app.cancel_duplicates().unwrap();
        let after_cancel = file.exists();

        let cancelled = stopped(&dir, |app| app.cancel_duplicates().unwrap());
        let after_running_cancel = file.exists();

        paused(&dir);
        let mut saved: serde_json::Value =
            serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        let eight_days_ago = saved["search"]["paused_at"].as_u64().unwrap() - 8 * 24 * 60 * 60;
        saved["search"]["paused_at"] = eight_days_ago.into();
        fs::write(&file, saved.to_string()).unwrap();
        let expired = app.paused_duplicates().unwrap();
        let after_expiry = file.exists();
        let resumed = message(app.resume_duplicates(files(&dir), vec![], Some(1)));
        fs::remove_dir_all(&dir).unwrap();

        assert!(!after_search, "a new search deletes the paused one");
        assert!(!after_cancel, "a cancel deletes the paused search");
        assert_eq!(cancelled, DuplicateSearch::Cancelled);
        assert!(!after_running_cancel);
        assert_eq!(expired, None);
        assert!(!after_expiry, "a paused search goes after 7 days");
        assert_eq!(
            resumed,
            "no search for duplicates is paused: start a new search"
        );
    }
}
