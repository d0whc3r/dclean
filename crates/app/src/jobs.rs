//! The cleanup jobs. Each job runs on its own thread, at most [`MAX_RUNNING`] at once, and the
//! rest wait in a queue. A job never starts on a path that is inside, or contains, the path of a
//! queued or running job.
//!
//! Every [`Event::JobUpdated`] is sent under the jobs lock, so the events of a job come in the
//! order of its changes. The emitter must not call the job operations.

use std::io::{BufRead, BufReader};
#[cfg(unix)]
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use dclean_core::{DuplicateGroup, ItemRemoval, Method, clean_cmd_command, expand_home};

use crate::free_space::Batch;
use crate::{App, AppError, Event, Found, HistoryMethod, Job, JobAction, JobRequest, JobState};

const MAX_RUNNING: usize = 4;
// ponytail: a job keeps the last 200 lines of its command, and each event sends all of them.
// Send only the new lines if a command prints a lot.
const OUTPUT_LINES: usize = 200;
// ponytail: the last 100 ended jobs stay in memory; the history keeps the results of the rest.
const KEEP_ENDED: usize = 100;
/// The time between SIGTERM and SIGKILL when a clean command is cancelled.
const KILL_AFTER: Duration = Duration::from_secs(3);

pub(crate) struct Jobs {
    next_id: u32,
    /// Oldest first.
    list: Vec<Entry>,
    /// The most jobs that run at once, 1 to [`MAX_RUNNING`].
    limit: usize,
}

impl Default for Jobs {
    fn default() -> Self {
        Self {
            next_id: 0,
            list: Vec::new(),
            limit: MAX_RUNNING,
        }
    }
}

struct Entry {
    job: Job,
    /// The process group of a running clean command.
    group: Option<u32>,
    cancelled: bool,
    /// A clean command that ended and measures what it left: it holds its path, not a slot.
    measuring: bool,
    /// What a job from [`App::remove_items`] or [`App::remove_all_items`] removes instead of
    /// cleaning the cache.
    item: Option<ItemJob>,
    /// The batch of a trash, delete, or command job of [`App::start_jobs`].
    batch: Option<Arc<Batch>>,
}

/// The part of a cache that an item job removes.
#[derive(Clone)]
enum ItemJob {
    /// The row with these values of the items table.
    Row(String, Vec<String>),
    /// Every item of the items table, with its `remove_all` command.
    All(String),
}

impl Jobs {
    fn get(&mut self, id: u32) -> Option<&mut Entry> {
        self.list.iter_mut().find(|e| e.job.id == id)
    }

    /// The jobs that hold a slot: the running ones, without a command that only measures.
    fn running(&self) -> usize {
        self.list
            .iter()
            .filter(|e| e.job.state == JobState::Running && !e.measuring)
            .count()
    }

    /// Why `path` cannot start: a queued or running job holds it, a path inside it, or a path
    /// around it.
    /// Why a new job on `path` cannot start now: an active job overlaps it. An item job waits
    /// for the item jobs of the same cache instead, so a batch runs one row after another.
    fn overlap(&self, path: &Path, item: bool) -> Option<String> {
        self.list
            .iter()
            .filter(|e| e.job.state.is_active())
            .filter(|e| !(item && e.item.is_some() && expand_home(&e.job.path) == path))
            .find_map(|e| {
                let other = expand_home(&e.job.path);
                (path.starts_with(&other) || other.starts_with(path)).then(|| {
                    format!(
                        "{} overlaps job {} on {}",
                        path.display(),
                        e.job.id,
                        other.display()
                    )
                })
            })
    }

    /// True when the active duplicate jobs and one more would move every member of `group`.
    fn keeps_no_copy(&self, group: &DuplicateGroup) -> bool {
        let moving = self
            .list
            .iter()
            .filter(|e| e.job.state.is_active() && e.job.action == JobAction::Duplicate)
            .filter(|e| {
                let path = expand_home(&e.job.path);
                group.files.iter().any(|f| f.path == path)
            })
            .count();
        moving + 1 >= group.files.len()
    }

    /// Drops the oldest ended jobs beyond [`KEEP_ENDED`].
    fn prune(&mut self) {
        let mut extra = self
            .list
            .iter()
            .filter(|e| !e.job.state.is_active())
            .count()
            .saturating_sub(KEEP_ENDED);
        self.list.retain(|e| {
            let drop = extra > 0 && !e.job.state.is_active();
            extra -= usize::from(drop);
            !drop
        });
    }
}

/// The end of a job: its state, the freed bytes, and the error.
pub(crate) type Outcome = (JobState, u64, Option<String>);

impl App {
    fn jobs(&self) -> MutexGuard<'_, Jobs> {
        self.0.jobs.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Changes job `id` and sends it. Call it with the jobs lock held. When a job of a batch
    /// ends, it ends its item of the batch first, so a waiter sees the rows of a finished batch.
    fn set_job(&self, jobs: &mut Jobs, id: u32, change: impl FnOnce(&mut Job)) {
        if let Some(entry) = jobs.get(id) {
            let was_active = entry.job.state.is_active();
            change(&mut entry.job);
            if was_active
                && !entry.job.state.is_active()
                && let Some(batch) = &entry.batch
            {
                self.end_batch_item(batch);
            }
            (self.0.emit)(Event::JobUpdated(entry.job.clone()));
            self.0.jobs_changed.notify_all();
        }
    }

    /// Queues a job for each item, in order, and starts up to 4 of them. An item whose path
    /// overlaps a job in progress, or that is not a candidate (an item of an uninstall plan for
    /// [`JobAction::Uninstall`]), becomes a failed job with the reason in `error`. Returns the
    /// jobs as they were queued.
    ///
    /// The trash, delete, and command jobs of one call are one batch: it records the free
    /// space of each volume before the first job starts and after the last one ends.
    pub fn start_jobs(&self, items: Vec<JobRequest>) -> Vec<Job> {
        let cleans = |action| {
            matches!(
                action,
                JobAction::Trash | JobAction::Delete | JobAction::Command
            )
        };
        let paths: Vec<&str> = items
            .iter()
            .filter(|i| cleans(i.action))
            .map(|i| i.path.as_str())
            .collect();
        // One more item than the jobs, so no job ends the batch before all are queued.
        let batch = self.start_batch(&paths, paths.len() + 1);
        let jobs: Vec<Job> = items
            .into_iter()
            .map(|item| {
                let of_batch = cleans(item.action).then(|| Arc::clone(&batch));
                self.add_job(item, None, of_batch)
            })
            .collect();
        // A job refused at the queue never runs.
        for _ in jobs
            .iter()
            .filter(|j| cleans(j.action) && j.state == JobState::Failed)
        {
            self.end_batch_item(&batch);
        }
        self.end_batch_item(&batch);
        self.pump();
        jobs
    }

    /// Starts one job for each row in `rows` (its values) of the items table `table` of the
    /// cache at `path`, from [`App::list_items`]: a `trash` job for a subfolder, a `command` job
    /// otherwise. The jobs of one cache run one after another, and a failed row does not stop
    /// the next. Each job lists the table again and fails when its row is not in it.
    pub fn remove_items(&self, path: &str, table: &str, rows: Vec<Vec<String>>) -> Vec<Job> {
        let subfolder = self
            .command_target(&expand_home(path))
            .ok()
            .and_then(|(_, rule, _)| dclean_core::item_table(&rule, table).ok().map(|t| t.format))
            == Some(dclean_core::ItemFormat::Subfolders);
        let action = if subfolder {
            JobAction::Trash
        } else {
            JobAction::Command
        };
        let jobs = rows
            .into_iter()
            .map(|values| {
                let request = JobRequest {
                    path: path.to_owned(),
                    action,
                };
                self.add_job(request, Some(ItemJob::Row(table.to_owned(), values)), None)
            })
            .collect();
        self.pump();
        jobs
    }

    /// Starts a `command` job that runs the `remove_all` command of the items table `table` of
    /// the cache at `path`. The job fails when the table has none.
    pub fn remove_all_items(&self, path: &str, table: &str) -> Job {
        let request = JobRequest {
            path: path.to_owned(),
            action: JobAction::Command,
        };
        let job = self.add_job(request, Some(ItemJob::All(table.to_owned())), None);
        self.pump();
        job
    }

    fn add_job(
        &self,
        item: JobRequest,
        removed: Option<ItemJob>,
        batch: Option<Arc<Batch>>,
    ) -> Job {
        let path = expand_home(&item.path);
        let mut group = None;
        let item = if item.action == JobAction::EmptyTrash {
            JobRequest {
                path: self.home_trash_path(),
                action: item.action,
            }
        } else {
            item
        };
        let missing: Option<String> = if item.action == JobAction::EmptyTrash {
            None
        } else if item.action == JobAction::Uninstall {
            let in_plan = self.plan_holding(&path).is_some();
            (!in_plan).then(|| "not an item of an uninstall plan: call plan_uninstall first".into())
        } else if item.action == JobAction::Entry {
            self.entry_refusal(&path)
        } else if item.action == JobAction::Duplicate {
            group = self.duplicate_group(&path);
            match &group {
                None => Some("not a member of the last find_duplicates result".into()),
                Some(g) => crate::duplicates::reference_copy(g, &path),
            }
        } else {
            self.lock().cleanable(&path).err().map(|e| e.message)
        };
        let mut jobs = self.jobs();
        let error = jobs
            .overlap(&path, removed.is_some())
            .or(missing)
            .or_else(|| {
                group
                    .filter(|g| jobs.keeps_no_copy(g))
                    .map(|_| format!("{} would keep no copy of the group", path.display()))
            });
        jobs.next_id += 1;
        let job = Job {
            id: jobs.next_id,
            path: item.path,
            action: item.action,
            state: if error.is_some() {
                JobState::Failed
            } else {
                JobState::Queued
            },
            freed_bytes: 0,
            error,
            output: Vec::new(),
        };
        (self.0.emit)(Event::JobUpdated(job.clone()));
        jobs.list.push(Entry {
            job: job.clone(),
            group: None,
            cancelled: false,
            measuring: false,
            item: removed,
            batch,
        });
        jobs.prune();
        job
    }

    /// The jobs of this session, oldest first: the queued and running ones, and the last ended ones.
    pub fn list_jobs(&self) -> Vec<Job> {
        self.jobs().list.iter().map(|e| e.job.clone()).collect()
    }

    /// Sets the most jobs that run at once, clamped to 1 to 4. For `dclean clean --jobs`.
    pub fn set_job_limit(&self, limit: usize) {
        self.jobs().limit = limit.clamp(1, MAX_RUNNING);
        self.pump();
    }

    /// Blocks until each job of `ids` ends, and calls `on_end` with each one as it ends, outside
    /// the jobs lock. Returns the ended jobs in the order they ended. An unknown id is skipped.
    /// For the CLI and the MCP server, which have no events.
    pub fn wait_jobs(&self, ids: &[u32], mut on_end: impl FnMut(&Job)) -> Vec<Job> {
        let mut left = ids.to_vec();
        let mut ended = Vec::new();
        let mut jobs = self.jobs();
        while !left.is_empty() {
            let now: Vec<Job> = jobs
                .list
                .iter()
                .filter(|e| left.contains(&e.job.id) && !e.job.state.is_active())
                .map(|e| e.job.clone())
                .collect();
            left.retain(|id| {
                jobs.list
                    .iter()
                    .any(|e| e.job.id == *id && e.job.state.is_active())
            });
            if now.is_empty() {
                if !left.is_empty() {
                    jobs = self
                        .0
                        .jobs_changed
                        .wait(jobs)
                        .unwrap_or_else(PoisonError::into_inner);
                }
                continue;
            }
            drop(jobs);
            now.iter().for_each(&mut on_end);
            ended.extend(now);
            jobs = self.jobs();
        }
        ended
    }

    /// Cancels job `id`. A queued job leaves the queue. A running clean command gets SIGTERM on
    /// its process group, then SIGKILL after 3 s, and ends as cancelled. A running trash or
    /// delete cannot stop midway, so it is refused.
    pub fn cancel_job(&self, id: u32) -> Result<(), AppError> {
        let mut jobs = self.jobs();
        let entry = jobs
            .get(id)
            .ok_or_else(|| AppError::new(format!("no job {id}")))?;
        match (entry.job.state, entry.job.action) {
            (JobState::Queued, _) => {
                self.set_job(&mut jobs, id, |j| j.state = JobState::Cancelled);
                Ok(())
            }
            (JobState::Running, JobAction::Command) if entry.measuring => Err(AppError::new(
                format!("job {id}: the command ended; the job measures what it left"),
            )),
            (JobState::Running, JobAction::Command) => {
                entry.cancelled = true;
                // Without a group the command has not started, and it will not.
                let Some(group) = entry.group else {
                    return Ok(());
                };
                signal(group, "TERM")?;
                let app = self.clone();
                thread::Builder::new()
                    .name("dclean-job-kill".into())
                    .spawn(move || {
                        thread::sleep(KILL_AFTER);
                        // The runner clears the group under this lock when the command ends.
                        let mut jobs = app.jobs();
                        if jobs.get(id).is_some_and(|e| e.group == Some(group))
                            && let Err(e) = signal(group, "KILL")
                        {
                            eprintln!("dclean: cannot kill job {id}: {}", e.message);
                        }
                    })?;
                Ok(())
            }
            (JobState::Running, _) => Err(AppError::new(format!(
                "job {id} is a running trash, delete, or uninstall: it cannot stop midway, and it ends by itself"
            ))),
            _ => Err(AppError::new(format!("job {id} has already ended"))),
        }
    }

    /// Starts queued jobs while fewer than the limit hold a slot.
    fn pump(&self) {
        let mut jobs = self.jobs();
        while jobs.running() < jobs.limit {
            let busy: Vec<String> = jobs
                .list
                .iter()
                .filter(|e| e.item.is_some() && e.job.state == JobState::Running)
                .map(|e| e.job.path.clone())
                .collect();
            let Some(entry) = jobs.list.iter_mut().find(|e| {
                e.job.state == JobState::Queued && !(e.item.is_some() && busy.contains(&e.job.path))
            }) else {
                break;
            };
            let id = entry.job.id;
            self.set_job(&mut jobs, id, |j| j.state = JobState::Running);
            let app = self.clone();
            let spawned = thread::Builder::new()
                .name("dclean-job".into())
                .spawn(move || app.run_job(id));
            if let Err(e) = spawned {
                self.set_job(&mut jobs, id, |j| {
                    j.state = JobState::Failed;
                    j.error = Some(format!("cannot start a thread: {e}"));
                });
            }
        }
    }

    fn run_job(&self, id: u32) {
        let job = self.jobs().get(id).map(|e| e.job.clone());
        let Some(job) = job else { return };
        let removes_an_item = self.jobs().get(id).is_some_and(|e| e.item.is_some());
        let batch = self.jobs().get(id).and_then(|e| e.batch.clone());
        let batch = batch.as_deref();
        let (state, freed_bytes, error) = match job.action {
            _ if removes_an_item => self
                .command_job(id, &job.path, None)
                .unwrap_or_else(|e| (JobState::Failed, 0, Some(e.message))),
            JobAction::Trash => self.clean_job(&job.path, Method::Trash, batch),
            JobAction::Delete => self.clean_job(&job.path, Method::Delete, batch),
            JobAction::Command => self
                .command_job(id, &job.path, batch)
                .unwrap_or_else(|e| (JobState::Failed, 0, Some(e.message))),
            JobAction::Uninstall => self.uninstall_job(&job.path),
            JobAction::EmptyTrash => self.empty_trash_job(),
            JobAction::Duplicate => self.duplicate_job(&job.path),
            JobAction::Entry => {
                self.entry_job(&job.path, &crate::job_mounts(dclean_core::Mounts::read()))
            }
        };
        if matches!(job.action, JobAction::Uninstall | JobAction::Duplicate) {
            self.forget_trash();
        }
        // A batch writes the scan cache when its last job ends.
        if job.action == JobAction::Entry {
            self.save_scan_cache();
        }
        // Any cleanup can change the folders of the last tree, so a later scan reads them again.
        self.lock().graftable = None;
        {
            let mut jobs = self.jobs();
            self.set_job(&mut jobs, id, |j| {
                j.state = state;
                j.freed_bytes = freed_bytes;
                j.error = error;
            });
            jobs.prune();
        }
        self.pump();
    }

    /// A trash or delete through `clean_one`, which records the history.
    fn clean_job(&self, path: &str, method: Method, batch: Option<&Batch>) -> Outcome {
        let result = self.clean_one(
            path,
            method,
            &crate::job_mounts(dclean_core::Mounts::read()),
            batch,
        );
        let state = if result.ok {
            JobState::Done
        } else {
            JobState::Failed
        };
        (state, result.freed_bytes, result.error)
    }

    /// Runs the clean command, or the removal of the item of the job, in its own process group
    /// and streams its output into the job. A subfolder item goes to the Trash instead.
    fn command_job(&self, id: u32, path: &str, batch: Option<&Batch>) -> Result<Outcome, AppError> {
        let mounts = crate::job_mounts(dclean_core::Mounts::read())?;
        let (candidate, rule, generation) = self.command_target(&expand_home(path))?;
        let item = self.jobs().get(id).and_then(|e| e.item.clone());
        let (mut command, text) = match &item {
            Some(ItemJob::Row(table, values)) => {
                match dclean_core::item_removal(&candidate, &rule, table, values, &mounts)? {
                    ItemRemoval::Command(command, text) => (command, text),
                    ItemRemoval::Trash(entry) => {
                        return Ok(self.trash_entry(&candidate, generation, &entry));
                    }
                }
            }
            Some(ItemJob::All(table)) => {
                dclean_core::item_removal_all(&candidate, &rule, table, &mounts)?
            }
            None => clean_cmd_command(&candidate, &rule, &mounts)?,
        };
        let (reader, writer) = std::io::pipe()?;
        command
            .stdin(Stdio::null())
            .stdout(writer.try_clone()?)
            .stderr(writer);
        // Its own group, so a cancel stops the processes that the command started too.
        #[cfg(unix)]
        command.process_group(0);
        let mut child = {
            let mut jobs = self.jobs();
            let entry = jobs
                .get(id)
                .ok_or_else(|| AppError::new(format!("no job {id}")))?;
            if entry.cancelled {
                return Ok((JobState::Cancelled, 0, None));
            }
            let child = command.spawn()?;
            entry.group = Some(child.id());
            child
        };
        // The command holds the write ends of the pipe; the read ends when the last one closes.
        drop(command);
        // ponytail: the read waits for every process that keeps the pipe open, such as a daemon
        // that the command starts; read in a thread and stop at the exit of the command if one does.
        for line in BufReader::new(reader).split(b'\n').map_while(Result::ok) {
            let line = String::from_utf8_lossy(&line).into_owned();
            let mut jobs = self.jobs();
            self.set_job(&mut jobs, id, |j| {
                if j.output.len() == OUTPUT_LINES {
                    j.output.remove(0);
                }
                j.output.push(line);
            });
        }
        let status = child.wait()?;
        let cancelled = self.jobs().get(id).is_some_and(|e| {
            e.group = None;
            e.measuring = true;
            e.cancelled
        });
        // The measure of what the command left runs in this thread; the next job takes the slot.
        self.pump();
        let error = if cancelled {
            Some("cancelled".to_owned())
        } else {
            (!status.success()).then(|| format!("the clean command failed: {status}"))
        };
        let freed_bytes =
            self.finish_command(&candidate, generation, error.as_deref(), &text, batch);
        Ok(if cancelled {
            (JobState::Cancelled, freed_bytes, None)
        } else if status.success() {
            (JobState::Done, freed_bytes, None)
        } else {
            (
                JobState::Failed,
                freed_bytes,
                Some(format!("the clean command failed: {status}")),
            )
        })
    }
}

impl App {
    /// Moves `entry`, a subfolder of the cache `candidate`, to the Trash, then measures what the
    /// cache holds and records the history for the entry.
    fn trash_entry(&self, candidate: &Found, generation: u64, entry: &Path) -> Outcome {
        let error = dclean_core::move_to_trash(entry)
            .err()
            .map(|e| format!("{}: {e}", entry.display()));
        let freed_bytes = self.settle(candidate, generation);
        self.record_at(
            candidate,
            entry,
            HistoryMethod::Trash,
            freed_bytes,
            error.as_deref(),
            None,
        );
        let state = if error.is_none() {
            JobState::Done
        } else {
            JobState::Failed
        };
        (state, freed_bytes, error)
    }
}

/// Sends `name` (TERM or KILL) to the process group `group` through kill(1): the workspace
/// forbids unsafe code, so there is no `libc::kill`. A group that already ended is no error.
#[cfg(unix)]
fn signal(group: u32, name: &str) -> Result<(), AppError> {
    Command::new("kill")
        .args(["-s", name, "--", &format!("-{group}")])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    Ok(())
}

/// Stops the process `group` and the processes that it started with taskkill: TERM asks them to
/// close, KILL ends them. A process that already ended is no error.
#[cfg(windows)]
fn signal(group: u32, name: &str) -> Result<(), AppError> {
    let mut command = Command::new("taskkill");
    command.args(["/T", "/PID", &group.to_string()]);
    if name == "KILL" {
        command.arg("/F");
    }
    command
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Emit, HistoryFilter, HistoryMethod};
    use dclean_core::Config;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::mpsc::{Receiver, channel};
    use std::sync::{Arc, Mutex};
    use std::time::Instant;

    struct Setup {
        dir: PathBuf,
        app: App,
        events: Receiver<Job>,
        /// The `art` folder of each project, as a candidate.
        paths: Vec<String>,
    }

    /// `projects` projects with a `mark` file and an `art` folder, and the rule `slow` that
    /// cleans `art` with `cmd`.
    fn setup(name: &str, projects: usize, cmd: &str) -> Setup {
        let dir = std::env::temp_dir().join(format!("dclean-jobs-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("config/rules.d")).unwrap();
        fs::write(
            dir.join("config/rules.d/slow.toml"),
            format!(
                "[[rule]]\nid = \"slow\"\nname = \"Slow\"\nsafety = \"safe\"\nmarkers = [\"mark\"]\n\
                 dirs = [\"art\"]\nclean_cmd = \"{cmd}\"\n"
            ),
        )
        .unwrap();
        let (tx, events) = channel();
        let tx = Mutex::new(tx);
        let emit: Emit = Arc::new(move |e| {
            if let Event::JobUpdated(job) = e {
                let _ = tx.lock().unwrap().send(job);
            }
        });
        let app = crate::test_app(Config::default(), dir.join("config"), emit);
        let paths = (0..projects)
            .map(|i| {
                let project = dir.join(format!("p{i}"));
                fs::create_dir_all(project.join("art/sub")).unwrap();
                fs::write(project.join("mark"), "").unwrap();
                fs::write(project.join("art/sub/f"), vec![1u8; 8192]).unwrap();
                let art = project.join("art").display().to_string();
                app.add_candidate(&art).unwrap().path
            })
            .collect();
        Setup {
            dir,
            app,
            events,
            paths,
        }
    }

    fn item(path: &str, action: JobAction) -> JobRequest {
        JobRequest {
            path: path.into(),
            action,
        }
    }

    fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
        let start = Instant::now();
        while !done() {
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "timed out: {what}"
            );
            thread::sleep(Duration::from_millis(20));
        }
    }

    /// Cancels every job until none is queued or running, then removes the test folder.
    fn stop_all(s: &Setup) {
        wait_until("every job ends", || {
            let active: Vec<Job> = s
                .app
                .list_jobs()
                .into_iter()
                .filter(|j| j.state.is_active())
                .collect();
            for job in &active {
                let _ = s.app.cancel_job(job.id);
            }
            active.is_empty()
        });
        fs::remove_dir_all(&s.dir).unwrap();
    }

    /// The events of job `id` until it ends.
    fn events_of(events: &Receiver<Job>, id: u32) -> Vec<Job> {
        let mut seen = Vec::new();
        while seen.last().is_none_or(|j: &Job| j.state.is_active()) {
            let job = events.recv_timeout(Duration::from_secs(10)).unwrap();
            if job.id == id {
                seen.push(job);
            }
        }
        seen
    }

    #[test]
    fn overlapping_paths_are_refused() {
        let s = setup("overlap", 2, "sleep 30");
        let parent = Path::new(&s.paths[0])
            .parent()
            .unwrap()
            .display()
            .to_string();

        let first = s
            .app
            .start_jobs(vec![item(&s.paths[0], JobAction::Command)]);
        let next = s.app.start_jobs(vec![
            item(&format!("{}/sub", s.paths[0]), JobAction::Delete),
            item(&parent, JobAction::Delete),
            item(&s.paths[0], JobAction::Command),
            item(&s.paths[1], JobAction::Command),
        ]);
        stop_all(&s);

        assert_eq!(first[0].state, JobState::Queued);
        for refused in &next[..3] {
            assert_eq!(refused.state, JobState::Failed, "{refused:?}");
            assert!(refused.error.as_deref().unwrap().contains("overlaps job"));
        }
        assert_eq!(next[3].state, JobState::Queued, "another path is free");
    }

    #[test]
    fn at_most_four_jobs_run_at_once() {
        let s = setup("queue", 6, "sleep 30");
        let items = s.paths.iter().map(|p| item(p, JobAction::Command));

        let jobs = s.app.start_jobs(items.collect());
        wait_until("4 jobs run", || {
            s.app
                .list_jobs()
                .iter()
                .filter(|j| j.state == JobState::Running)
                .count()
                == 4
        });
        let listed = s.app.list_jobs();
        let last = jobs[5].id;
        s.app.cancel_job(last).unwrap();
        stop_all(&s);
        let events: Vec<Job> = s.events.try_iter().collect();

        let count = |state| listed.iter().filter(|j| j.state == state).count();
        assert_eq!((count(JobState::Running), count(JobState::Queued)), (4, 2));
        // The events come in the order of the changes, so a replay gives the running jobs.
        let mut running = std::collections::HashSet::new();
        for job in &events {
            if job.state == JobState::Running {
                running.insert(job.id);
            } else {
                running.remove(&job.id);
            }
            assert!(running.len() <= MAX_RUNNING, "more than 4 jobs ran at once");
        }
        let last_states: Vec<JobState> = events
            .iter()
            .filter(|j| j.id == last)
            .map(|j| j.state)
            .collect();
        assert_eq!(last_states, [JobState::Queued, JobState::Cancelled]);
    }

    #[test]
    fn cancel_kills_a_running_command() {
        let s = setup("cancel", 1, "sleep 30 & echo $! > sleep.pid; wait");
        let pid_file = s.dir.join("p0/sleep.pid");

        let job = &s
            .app
            .start_jobs(vec![item(&s.paths[0], JobAction::Command)])[0];
        wait_until("the command starts", || {
            fs::read_to_string(&pid_file).is_ok_and(|p| p.ends_with('\n'))
        });
        let pid = fs::read_to_string(&pid_file).unwrap().trim().to_owned();
        let started = Instant::now();
        s.app.cancel_job(job.id).unwrap();
        let end = events_of(&s.events, job.id).pop().unwrap();
        let took = started.elapsed();
        // The killed sleep is an orphan: its zombie stays until the init process reaps it.
        wait_until("the background sleep of the group dies", || {
            !Command::new("kill")
                .args(["-0", &pid])
                .stderr(Stdio::null())
                .status()
                .unwrap()
                .success()
        });
        stop_all(&s);

        assert_eq!(end.state, JobState::Cancelled);
        assert!(took < Duration::from_secs(10), "took {took:?}");
    }

    #[test]
    fn events_come_in_order() {
        let s = setup("events", 2, "echo one; echo two >&2; rm -rf art");

        let jobs = s.app.start_jobs(vec![
            item(&s.paths[0], JobAction::Command),
            item(&s.paths[1], JobAction::Delete),
        ]);
        wait_until("both jobs end", || {
            s.app.list_jobs().iter().all(|j| !j.state.is_active())
        });
        let events: Vec<Job> = s.events.try_iter().collect();
        let of = |id| -> Vec<Job> { events.iter().filter(|j| j.id == id).cloned().collect() };
        let (command, delete) = (of(jobs[0].id), of(jobs[1].id));
        let history = s.app.history(&HistoryFilter::default()).unwrap();
        let gone = !Path::new(&s.paths[0]).exists() && !Path::new(&s.paths[1]).exists();
        stop_all(&s);

        let mut states: Vec<JobState> = command.iter().map(|j| j.state).collect();
        states.dedup();
        assert_eq!(
            states,
            [JobState::Queued, JobState::Running, JobState::Done]
        );
        let end = command.last().unwrap();
        assert_eq!(end.output, ["one", "two"]);
        assert!(end.freed_bytes > 0);
        let delete_states: Vec<JobState> = delete.iter().map(|j| j.state).collect();
        assert_eq!(
            delete_states,
            [JobState::Queued, JobState::Running, JobState::Done]
        );
        assert!(gone);
        let methods: Vec<HistoryMethod> = history.iter().map(|h| h.method).collect();
        assert!(
            methods.contains(&HistoryMethod::Command) && methods.contains(&HistoryMethod::Delete)
        );
        assert!(history.iter().all(|h| h.ok));
    }

    #[test]
    fn cancel_refuses_unknown_and_finished_jobs() {
        let s = setup("refuse", 1, "true");

        let unknown = s.app.cancel_job(999);
        let job = &s.app.start_jobs(vec![item(&s.paths[0], JobAction::Delete)])[0];
        events_of(&s.events, job.id);
        let ended = s.app.cancel_job(job.id);
        stop_all(&s);

        assert!(unknown.unwrap_err().message.contains("no job 999"));
        assert!(ended.unwrap_err().message.contains("already ended"));
    }

    fn git(dir: &Path, args: &[&str]) {
        let ok = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .output()
            .unwrap()
            .status
            .success();
        assert!(ok, "git {args:?}");
    }

    /// The error of each job of `items`, after it ends.
    fn refusals(app: &App, items: Vec<JobRequest>) -> Vec<Option<String>> {
        let ids: Vec<u32> = app.start_jobs(items).iter().map(|j| j.id).collect();
        let ended = app.wait_jobs(&ids, |_| {});
        ids.iter()
            .map(|id| ended.iter().find(|j| j.id == *id).unwrap().error.clone())
            .collect()
    }

    #[test]
    fn artifact_guard_job_refuses_tracked_files_and_a_build_that_started_after_the_review() {
        let s = setup("guard", 1, "true");
        let repo = dunce::canonicalize(&s.dir).unwrap().join("repo");
        fs::create_dir_all(repo.join("web/node_modules")).unwrap();
        fs::write(repo.join("web/package.json"), "{}").unwrap();
        fs::write(repo.join("web/node_modules/fixture.js"), vec![1u8; 8192]).unwrap();
        fs::create_dir_all(repo.join("crate/target/debug")).unwrap();
        fs::write(repo.join("crate/Cargo.toml"), "").unwrap();
        fs::write(repo.join("crate/target/debug/.cargo-lock"), "").unwrap();
        fs::write(repo.join("crate/target/debug/out"), vec![1u8; 8192]).unwrap();
        git(&repo, &["init", "-q"]);
        git(&repo, &["add", "web"]);
        git(&repo, &["commit", "-qm", "init"]);
        let modules = s
            .app
            .add_candidate(&repo.join("web/node_modules").display().to_string());
        let target = s
            .app
            .add_candidate(&repo.join("crate/target").display().to_string());
        let (modules, target) = (modules.unwrap(), target.unwrap());

        // The review saw an idle target; a build takes the lock before the cleanup starts.
        let build = fs::File::open(repo.join("crate/target/debug/.cargo-lock")).unwrap();
        build.lock_shared().unwrap();
        let refused: Vec<Option<String>> = [
            item(&modules.path, JobAction::Trash),
            item(&modules.path, JobAction::Delete),
            item(&target.path, JobAction::Delete),
            item(&target.path, JobAction::Command),
        ]
        .into_iter()
        .flat_map(|one| refusals(&s.app, vec![one]))
        .collect();
        let direct = s
            .app
            .clean(std::slice::from_ref(&target.path), Method::Delete);
        drop(build);
        // A process that another test forks holds a copy of the lock until its exec.
        let lock = repo.join("crate/target/debug/.cargo-lock");
        wait_until("the build lock is free", || {
            fs::File::open(&lock).unwrap().try_lock().is_ok()
        });
        let kept = Path::new(&modules.path).exists() && Path::new(&target.path).exists();
        // Outside Git the guard is unknown: a direct cleanup still runs.
        let unknown = refusals(&s.app, vec![item(&s.paths[0], JobAction::Delete)]);
        let idle = refusals(&s.app, vec![item(&target.path, JobAction::Delete)]);
        let target_gone = !Path::new(&target.path).exists();
        stop_all(&s);

        assert!(
            matches!(
                modules.guard,
                Some(dclean_core::Guard::Tracked { count: 1, .. })
            ),
            "{:?}",
            modules.guard
        );
        assert_eq!(target.guard, Some(dclean_core::Guard::Clear));
        for error in &refused[..2] {
            let error = error.as_deref().unwrap();
            assert!(
                error.contains(
                    "Git tracks 1 file(s) in it, for example web/node_modules/fixture.js"
                ),
                "{error}"
            );
        }
        for error in &refused[2..] {
            let error = error.as_deref().unwrap();
            assert!(error.contains("cargo is using it now"), "{error}");
        }
        assert!(
            direct[0]
                .error
                .as_deref()
                .unwrap()
                .contains("cargo is using it now")
        );
        assert!(kept, "nothing was removed");
        assert_eq!(unknown, [None]);
        assert_eq!(idle, [None]);
        assert!(target_gone, "the released target is cleaned");
    }

    #[test]
    fn job_sizes_freed_is_the_size_before_minus_the_size_after_also_for_a_command() {
        let s = setup(
            "freed",
            2,
            "rm -f art/sub/f; head -c 4096 /dev/zero > art/left",
        );
        let before: Vec<u64> = s
            .app
            .list_candidates()
            .unwrap()
            .iter()
            .map(|c| c.size)
            .collect();

        let jobs = s.app.start_jobs(vec![
            item(&s.paths[0], JobAction::Command),
            item(&s.paths[1], JobAction::Delete),
        ]);
        let ids: Vec<u32> = jobs.iter().map(|j| j.id).collect();
        let ended = s.app.wait_jobs(&ids, |_| {});
        let freed = |id: u32| ended.iter().find(|j| j.id == id).unwrap().freed_bytes;
        let left = dclean_core::measure(Path::new(&s.paths[0])).disk_bytes;
        let kept = s.app.list_candidates().unwrap();
        stop_all(&s);

        assert!(left > 0 && left < before[0], "{left} of {}", before[0]);
        assert_eq!(freed(ids[0]), before[0] - left);
        assert_eq!(freed(ids[1]), before[1]);
        assert_eq!(kept.len(), 1);
        assert_eq!(
            (kept[0].path.as_str(), kept[0].size),
            (s.paths[0].as_str(), left)
        );
    }

    #[test]
    fn job_sizes_freed_measure_after_a_command_does_not_block_the_next_job() {
        let s = setup("measure-slot", 2, "rm -f art/sub/f");
        s.app.set_job_limit(1);
        let release = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let wait = Arc::clone(&release);
        s.app.lock().measure = Arc::new(move |path, mounts, cancel| {
            while !wait.load(std::sync::atomic::Ordering::Relaxed) {
                thread::sleep(Duration::from_millis(10));
            }
            dclean_core::measure_in(path, mounts, cancel)
        });

        let jobs = s.app.start_jobs(vec![
            item(&s.paths[0], JobAction::Command),
            item(&s.paths[1], JobAction::Delete),
        ]);
        let state = |id: u32| s.app.list_jobs().iter().find(|j| j.id == id).unwrap().state;
        wait_until("the delete ends while the command measures", || {
            !state(jobs[1].id).is_active()
        });
        let (next, first_state) = (state(jobs[1].id), state(jobs[0].id));
        let cancel = s.app.cancel_job(jobs[0].id);
        release.store(true, std::sync::atomic::Ordering::Relaxed);
        let first = s.app.wait_jobs(&[jobs[0].id], |_| {});
        stop_all(&s);

        assert_eq!(next, JobState::Done);
        assert_eq!(first_state, JobState::Running, "the command still measures");
        let refused = cancel.unwrap_err().message;
        assert!(refused.contains("measures what it left"), "{refused}");
        assert_eq!(first[0].state, JobState::Done);
        assert!(first[0].freed_bytes > 0);
    }
}
