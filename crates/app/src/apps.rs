//! The installed apps and their uninstall, over `dclean-apps`. An uninstall runs as jobs: one
//! [`crate::JobAction::Uninstall`] job per selected item of the last plan of its app.

use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Instant;

use dclean_apps::{AppSize, InstalledApp, OrphanReport, PartialReason, Plan, find_app};
use dclean_core::Safety;

use crate::jobs::Outcome;
use crate::{
    App, AppError, AppsEnded, AppsFound, AppsProgress, AppsUnreadable, Event, HistoryMethod,
    JobState, State, history,
};

impl App {
    /// The installed apps, by name.
    pub fn list_apps(&self) -> Vec<InstalledApp> {
        dclean_apps::list_apps(&self.0.roots)
    }

    /// The sizes of the installed apps, in no order. Measures, in parallel, only the apps that
    /// have no size yet: the first call is slow, the next ones read the cache.
    pub fn app_sizes(&self) -> Vec<AppSize> {
        let (mut sizes, missing, epoch) = self.cached_and_missing(&self.list_apps());
        let keep = |size: &AppSize| keep_size(&mut self.lock(), size, epoch);
        sizes.extend(dclean_apps::measure_apps(
            &missing,
            &self.0.roots,
            &keep,
            &|| false,
        ));
        sizes
    }

    /// The kept sizes of `apps`, the apps without one, and the epoch of the kept sizes.
    fn cached_and_missing(&self, apps: &[InstalledApp]) -> (Vec<AppSize>, Vec<InstalledApp>, u64) {
        let st = self.lock();
        let (mut cached, mut missing) = (Vec::new(), Vec::new());
        for app in apps {
            match st.app_sizes.get(&app.path) {
                Some(size) => cached.push(size.clone()),
                None => missing.push(app.clone()),
            }
        }
        (cached, missing, st.app_sizes_epoch)
    }

    /// Reads the installed apps and their sizes on a thread. A running read is replaced. The list
    /// and the kept sizes come as [`Event::AppsFound`], each measured size as
    /// [`Event::AppsProgress`], and the end as [`Event::AppsEnded`].
    pub fn start_apps(&self) -> Result<(), AppError> {
        let generation = {
            let mut st = self.lock();
            st.apps_generation += 1;
            st.apps_generation
        };
        let app = self.clone();
        std::thread::Builder::new()
            .name("dclean-apps".into())
            .spawn(move || app.collect_apps(generation))?;
        Ok(())
    }

    fn collect_apps(&self, generation: u64) {
        let started = Instant::now();
        // The events go out under the state lock, so a replaced run sends nothing after the
        // start of the newer one.
        let send = |event: Event| {
            let st = self.lock();
            if st.apps_generation == generation {
                (self.0.emit)(event);
            }
        };
        let dirs = self.0.roots.app_dirs.iter();
        send(Event::AppsStarted(
            dirs.map(|d| d.display().to_string()).collect(),
        ));
        let apps = self.list_apps();
        let (cached, missing, epoch) = self.cached_and_missing(&apps);
        let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        let total = count(apps.len());
        let done = AtomicU32::new(count(cached.len()));
        let partial = Mutex::new(
            cached
                .iter()
                .filter_map(|s| s.partial.clone())
                .collect::<Vec<_>>(),
        );
        send(Event::AppsFound(AppsFound {
            apps: apps.clone(),
            sizes: cached,
        }));
        let report = |size: &AppSize| {
            let mut st = self.lock();
            keep_size(&mut st, size, epoch);
            if st.apps_generation != generation {
                return;
            }
            if let Some(reason) = &size.partial {
                partial.lock().unwrap().push(reason.clone());
            }
            let current = apps.iter().find(|a| a.path == size.path);
            (self.0.emit)(Event::AppsProgress(AppsProgress {
                done: done.fetch_add(1, Ordering::Relaxed) + 1,
                total,
                current: current.map(|a| a.name.clone()).unwrap_or_default(),
                size: size.clone(),
            }));
        };
        let replaced = || self.lock().apps_generation != generation;
        dclean_apps::measure_apps(&missing, &self.0.roots, &report, &replaced);
        let partial = partial.into_inner().unwrap();
        send(Event::AppsEnded(AppsEnded {
            apps: total,
            partial: count(partial.len()),
            unreadable: shared_unreadable(partial),
            duration_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        }));
    }

    /// The dry run of the uninstall of app `id` (without case): the app and its leftovers. It
    /// replaces the last plan of that app; an uninstall job accepts only the items of the last
    /// plans.
    pub fn plan_uninstall(&self, id: &str) -> Result<Plan, AppError> {
        let app = find_app(&self.0.roots, id)
            .ok_or_else(|| AppError::new(format!("no app with the id {id}")))?;
        let plan = dclean_apps::plan_uninstall(&app, &self.0.roots);
        let mut st = self.lock();
        st.plans.retain(|p| p.app.id != plan.app.id);
        st.plans.push(plan.clone());
        Ok(plan)
    }

    /// The folders of apps removed outside dclean, on macOS. It reads only. The app keeps the
    /// last report, so `reveal_path` accepts its items. Off macOS, an empty report with
    /// `supported: false`.
    pub fn orphan_leftovers(&self) -> OrphanReport {
        let report = if cfg!(target_os = "macos") {
            dclean_apps::orphan_leftovers(&self.0.roots)
        } else {
            OrphanReport::default()
        };
        self.lock().orphans.clone_from(&report.items);
        report
    }

    /// The last plan that has an item at `path`.
    pub(crate) fn plan_holding(&self, path: &Path) -> Option<Plan> {
        self.lock()
            .plans
            .iter()
            .find(|p| p.items.iter().any(|i| i.path == path))
            .cloned()
    }

    /// Moves one plan item to the Trash through `dclean_apps::uninstall`, which checks `dev` and
    /// `ino` again, never follows a symlink, and refuses a root item. Records the history with the
    /// method trash, the app id as the rule, and the ecosystem `app`.
    pub(crate) fn uninstall_job(&self, path: &str) -> Outcome {
        let path = dclean_core::expand_home(path);
        let Some(plan) = self.plan_holding(&path) else {
            return (
                JobState::Failed,
                0,
                Some("not an item of an uninstall plan".into()),
            );
        };
        let error = dclean_apps::uninstall(&plan, std::slice::from_ref(&path))
            .pop()
            .and_then(|o| o.error);
        let size = plan
            .items
            .iter()
            .find(|i| i.path == path)
            .map_or(0, |i| i.size);
        let freed_bytes = if error.is_none() { size } else { 0 };
        if error.is_none() {
            let mut st = self.lock();
            for p in &mut st.plans {
                p.items.retain(|i| i.path != path);
            }
            st.app_sizes.remove(&plan.app.path);
            st.app_sizes_epoch += 1;
        }
        self.history_store().record(&history::Cleanup {
            path: &path,
            method: HistoryMethod::Trash,
            freed_bytes,
            error: error.as_deref(),
            rule_id: &plan.app.id,
            ecosystem: "app",
            project: None,
            // An app moves to the Trash, and a reinstall brings it back.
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

/// The folders in `partial` that make two or more sizes incomplete, the most apps first.
fn shared_unreadable(partial: Vec<PartialReason>) -> Vec<AppsUnreadable> {
    let mut groups: Vec<AppsUnreadable> = Vec::new();
    for p in partial {
        match groups.iter_mut().find(|g| g.path == p.path) {
            Some(group) => group.apps += 1,
            None => groups.push(AppsUnreadable {
                path: p.path,
                reason: p.reason,
                apps: 1,
            }),
        }
    }
    groups.retain(|g| g.apps > 1);
    groups.sort_by_key(|g| std::cmp::Reverse(g.apps));
    groups
}

/// Keeps a measured size, unless an uninstall changed the kept sizes since `epoch`: the size can
/// count a leftover that the uninstall moved to the Trash.
fn keep_size(st: &mut State, size: &AppSize, epoch: u64) {
    if st.app_sizes_epoch == epoch {
        st.app_sizes.insert(size.path.clone(), size.clone());
    }
}

// The fixtures set Unix permissions and symlinks.
#[cfg(all(test, unix))]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};
    use std::sync::mpsc::{Receiver, channel};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use dclean_apps::{AppSize, PartialReason, Roots};
    use dclean_core::{Config, UnreadableReason};

    use crate::{
        App, AppsEnded, AppsUnreadable, Emit, Event, HistoryFilter, HistoryMethod, Job, JobAction,
        JobRequest, JobState,
    };

    fn bundle(dir: &Path, name: &str, id: &str) {
        let contents = dir.join(format!("Applications/{name}.app/Contents"));
        fs::create_dir_all(&contents).unwrap();
        fs::write(
            contents.join("Info.plist"),
            format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict><key>CFBundleIdentifier</key><string>{id}</string></dict></plist>"#
            ),
        )
        .unwrap();
    }

    /// A fresh folder with an app folder holding the bundle `Fake.app` (id `com.example.fake`)
    /// and a leftover folder holding `com.example.fake/data`.
    fn fixture(name: &str) -> (PathBuf, App) {
        fixture_with(name, Arc::new(|_| {}))
    }

    fn fixture_with(name: &str, emit: Emit) -> (PathBuf, App) {
        let dir =
            std::env::temp_dir().join(format!("dclean-app-apps-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        bundle(&dir, "Fake", "com.example.fake");
        fs::create_dir_all(dir.join("Caches/com.example.fake")).unwrap();
        fs::write(dir.join("Caches/com.example.fake/data"), "x").unwrap();
        let roots = Roots {
            app_dirs: vec![dir.join("Applications")],
            leftover_dirs: vec![dir.join("Caches")],
            ..Roots::default()
        };
        let app = App::with_roots(Config::default(), dir.join("config"), emit, roots);
        app.lock().engine_clis = Some(dclean_core::EngineClis::default());
        (dir, app)
    }

    /// The fixture with a second bundle `Other.app`, and the receiver of its events.
    fn background_fixture(name: &str) -> (PathBuf, App, Receiver<Event>) {
        let (tx, rx) = channel();
        let tx = Mutex::new(tx);
        let (dir, app) = fixture_with(name, Arc::new(move |e| drop(tx.lock().unwrap().send(e))));
        bundle(&dir, "Other", "com.example.other");
        (dir, app, rx)
    }

    /// The events of one run of `start_apps`, up to its end.
    fn run(app: &App, rx: &Receiver<Event>) -> (Vec<Event>, AppsEnded) {
        app.start_apps().unwrap();
        let mut events = Vec::new();
        loop {
            match rx.recv_timeout(Duration::from_secs(30)).unwrap() {
                Event::AppsEnded(end) => return (events, end),
                event => events.push(event),
            }
        }
    }

    /// The measured sizes of `events`, as `(name, size)`.
    fn measured(events: &[Event]) -> Vec<(String, AppSize)> {
        events
            .iter()
            .filter_map(|e| match e {
                Event::AppsProgress(p) => Some((p.current.clone(), p.size.clone())),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn apps_background_sends_start_found_progress_and_end() {
        let (dir, app, rx) = background_fixture("background");

        let (events, end) = run(&app, &rx);
        // A kept size is not measured again.
        fs::remove_file(dir.join("Caches/com.example.fake/data")).unwrap();
        let (again, _) = run(&app, &rx);
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(
            events[0],
            Event::AppsStarted(vec![dir.join("Applications").display().to_string()])
        );
        let Event::AppsFound(found) = &events[1] else {
            panic!("the list before any size: {:?}", events[1]);
        };
        let names: Vec<&str> = found.apps.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["Fake", "Other"]);
        assert!(found.sizes.is_empty(), "no size is kept yet");
        assert!(
            events[2..]
                .iter()
                .all(|e| matches!(e, Event::AppsProgress(_)))
        );
        let progress: Vec<_> = events[2..]
            .iter()
            .filter_map(|e| match e {
                Event::AppsProgress(p) => Some((p.done, p.total)),
                _ => None,
            })
            .collect();
        assert_eq!(progress, [(1, 2), (2, 2)]);
        let sizes = measured(&events);
        let fake = &sizes.iter().find(|s| s.0 == "Fake").unwrap().1;
        assert_eq!(fake.path, dir.join("Applications/Fake.app"));
        assert!(fake.leftover_bytes > 0);
        assert_eq!((end.apps, end.partial), (2, 0));

        let Event::AppsFound(kept) = &again[1] else {
            panic!("the list before any size: {:?}", again[1]);
        };
        assert_eq!(again.len(), 2, "a second run measures nothing");
        let kept_fake = kept.sizes.iter().find(|s| s.path == fake.path).unwrap();
        assert_eq!(
            kept_fake.leftover_bytes, fake.leftover_bytes,
            "the kept size"
        );
    }

    #[test]
    fn apps_background_replaced_run_sends_nothing() {
        let (dir, app, rx) = background_fixture("replaced");
        let old = app.lock().apps_generation;
        app.lock().apps_generation += 1;

        app.collect_apps(old);
        fs::remove_dir_all(&dir).unwrap();

        assert!(rx.try_recv().is_err(), "a replaced run sends no event");
        assert!(app.lock().app_sizes.is_empty(), "and stops measuring");
    }

    #[test]
    fn apps_background_size_measured_before_an_uninstall_is_not_kept() {
        let (dir, app) = fixture("epoch");
        let path = dir.join("Applications/Fake.app");
        let size = AppSize {
            path: path.clone(),
            app_bytes: None,
            leftover_bytes: 1,
            partial: None,
        };
        let epoch = app.lock().app_sizes_epoch;
        app.lock().app_sizes_epoch += 1;

        super::keep_size(&mut app.lock(), &size, epoch);
        fs::remove_dir_all(&dir).unwrap();

        assert!(!app.lock().app_sizes.contains_key(&path));
    }

    #[cfg(unix)]
    #[test]
    fn app_size_partial_names_the_unreadable_leftover_and_why() {
        let (dir, app, rx) = background_fixture("partial");
        let closed = dir.join("Caches/com.example.fake/Closed");
        fs::create_dir_all(closed.join("inner")).unwrap();
        fs::set_permissions(&closed, fs::Permissions::from_mode(0o000)).unwrap();

        let (events, end) = run(&app, &rx);
        let plan = app.plan_uninstall("com.example.fake").unwrap();
        fs::set_permissions(&closed, fs::Permissions::from_mode(0o755)).unwrap();
        fs::remove_dir_all(&dir).unwrap();

        let leftover = plan.items.iter().find(|i| i.partial.is_some()).unwrap();
        assert_eq!(leftover.path, dir.join("Caches/com.example.fake"));
        let sizes = measured(&events);
        let fake = sizes.iter().find(|s| s.0 == "Fake").unwrap();
        let reason = fake
            .1
            .partial
            .as_ref()
            .expect("the size of Fake is partial");
        assert_eq!(
            (&reason.path, reason.reason),
            (&closed, UnreadableReason::Denied)
        );
        assert_eq!(
            reason.to_string(),
            format!("cannot read {} (permission denied)", closed.display())
        );
        assert!(
            sizes
                .iter()
                .any(|s| s.0 == "Other" && s.1.partial.is_none())
        );
        assert_eq!((end.apps, end.partial), (2, 1));
        assert!(end.unreadable.is_empty(), "one app is not a shared folder");
    }

    #[test]
    fn app_size_partial_shared_folders_come_most_apps_first_without_single_ones() {
        let reason = |path: &str| PartialReason {
            path: path.into(),
            reason: UnreadableReason::Denied,
            more: 0,
        };
        let partial = ["/two", "/one", "/three", "/two", "/three", "/three"].map(reason);

        let shared = super::shared_unreadable(partial.to_vec());

        let found: Vec<_> = shared.iter().map(|g| (g.path.clone(), g.apps)).collect();
        assert_eq!(found, [("/three".into(), 3), ("/two".into(), 2)]);
    }

    #[cfg(unix)]
    #[test]
    fn app_size_partial_groups_a_leftover_folder_of_many_apps() {
        let (dir, app, rx) = background_fixture("partial-root");
        let caches = dir.join("Caches");
        fs::set_permissions(&caches, fs::Permissions::from_mode(0o000)).unwrap();

        let (events, end) = run(&app, &rx);
        fs::set_permissions(&caches, fs::Permissions::from_mode(0o755)).unwrap();
        fs::remove_dir_all(&dir).unwrap();

        let sizes = measured(&events);
        assert_eq!(sizes.len(), 2, "every app still has a size");
        for (name, size) in &sizes {
            let path = size.partial.as_ref().map(|p| &p.path);
            assert_eq!(path, Some(&caches), "{name}");
        }
        assert_eq!((end.apps, end.partial), (2, 2));
        assert_eq!(
            end.unreadable,
            [AppsUnreadable {
                path: caches,
                reason: UnreadableReason::Denied,
                apps: 2,
            }]
        );
    }

    fn uninstall(path: &std::path::Path) -> JobRequest {
        JobRequest {
            path: path.display().to_string(),
            action: JobAction::Uninstall,
        }
    }

    #[test]
    fn list_and_plan_use_the_roots_of_the_app() {
        let (dir, app) = fixture("plan");

        let apps = app.list_apps();
        let plan = app.plan_uninstall("COM.EXAMPLE.FAKE").unwrap();
        let missing = app.plan_uninstall("com.example.missing");
        fs::remove_dir_all(&dir).unwrap();

        let ids: Vec<&str> = apps.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids, ["com.example.fake"]);
        let paths: Vec<PathBuf> = plan.items.iter().map(|i| i.path.clone()).collect();
        assert_eq!(
            paths,
            [
                dir.join("Applications/Fake.app"),
                dir.join("Caches/com.example.fake")
            ]
        );
        assert!(missing.unwrap_err().message.contains("no app with the id"));
    }

    #[test]
    fn app_sizes_measure_once_and_cache() {
        let (dir, app) = fixture("sizes");

        let first = app.app_sizes();
        fs::write(dir.join("Caches/com.example.fake/more"), "y".repeat(65536)).unwrap();
        let cached = app.app_sizes();
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(first.len(), 1);
        assert_eq!(first[0].path, dir.join("Applications/Fake.app"));
        assert!(first[0].leftover_bytes > 0);
        assert_eq!(first, cached, "the second call reads the cache");
    }

    /// No item reaches the Trash: each job fails a safety check, so the test never touches the
    /// Trash of the user.
    #[test]
    fn uninstall_jobs_check_each_item_and_record_history() {
        let (dir, app) = fixture("jobs");
        let leftover = dir.join("Caches/com.example.fake");
        let outside = dir.join("Caches/other");

        let before_plan = app.start_jobs(vec![uninstall(&leftover)]);
        app.plan_uninstall("com.example.fake").unwrap();
        // The folder is replaced after the plan, so its inode changes. The new folder exists
        // before the old one goes, so ext4 cannot give it the old inode.
        let new = dir.join("Caches/new");
        fs::create_dir_all(&new).unwrap();
        fs::remove_dir_all(&leftover).unwrap();
        fs::rename(&new, &leftover).unwrap();
        let started = app.start_jobs(vec![
            uninstall(&leftover),
            uninstall(&leftover.join("data")),
            uninstall(&outside),
        ]);
        let ids: Vec<u32> = started.iter().map(|j| j.id).collect();
        let mut seen = Vec::new();
        let ended = app.wait_jobs(&ids, |j| seen.push(j.id));
        let history = app.history(&HistoryFilter::default()).unwrap();
        let kept = leftover.exists();
        fs::remove_dir_all(&dir).unwrap();

        let error = |j: &Job| j.error.clone().unwrap_or_default();
        assert!(error(&before_plan[0]).contains("plan_uninstall first"));
        assert_eq!(started[1].state, JobState::Failed, "overlaps the first job");
        assert!(error(&started[1]).contains("overlaps job"));
        assert!(error(&started[2]).contains("not an item of an uninstall plan"));
        let changed = ended.iter().find(|j| j.id == started[0].id).unwrap();
        assert_eq!(changed.state, JobState::Failed);
        assert!(
            error(changed).contains("changed since the plan"),
            "{changed:?}"
        );
        assert_eq!(seen.len(), 3, "on_end sees each job once");
        assert!(kept);
        assert_eq!(history.len(), 1, "only the job that ran is recorded");
        assert_eq!(history[0].method, HistoryMethod::Trash);
        assert_eq!(history[0].rule_id, "com.example.fake");
        assert!(!history[0].ok);
    }

    #[test]
    fn an_uninstall_job_refuses_a_root_item() {
        let (dir, app) = fixture("root");
        app.plan_uninstall("com.example.fake").unwrap();
        let leftover = dir.join("Caches/com.example.fake");
        for plan in &mut app.lock().plans {
            plan.items.iter_mut().for_each(|i| i.needs_root = true);
        }

        let job = &app.start_jobs(vec![uninstall(&leftover)])[0];
        let ended = app.wait_jobs(&[job.id], |_| {});
        let kept = leftover.exists();
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(ended[0].state, JobState::Failed);
        assert!(ended[0].error.as_deref().unwrap().starts_with("needs root"));
        assert!(kept);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn orphan_leftovers_reveal_accepts_only_the_items_of_the_report() {
        let (dir, app) = fixture("orphans-reveal");
        let item = dir.join("Caches/com.gone.Editor");
        fs::create_dir_all(&item).unwrap();
        fs::write(item.join("d"), "d").unwrap();
        let at = |path: &Path| app.reveal_command(&path.display().to_string());

        let before = at(&item).is_err();
        let report = app.orphan_leftovers();
        let item_ok = at(&item).is_ok();
        let owned = at(&dir.join("Caches/com.example.fake")).is_err();
        let inside = at(&item.join("d")).is_err();
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(report.items.len(), 1, "{report:?}");
        assert!(before, "not revealable before the report");
        assert!(item_ok, "an item of the report is revealable");
        assert!(owned, "a folder of the installed app is not an item");
        assert!(inside, "a path inside an item is not an item");
    }
}
