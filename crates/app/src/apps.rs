//! The installed apps and their uninstall, over `dclean-apps`. An uninstall runs as jobs: one
//! [`crate::JobAction::Uninstall`] job per selected item of the last plan of its app.

use std::path::Path;

use dclean_apps::{AppSize, InstalledApp, Plan, find_app};
use dclean_core::Safety;

use crate::jobs::Outcome;
use crate::{App, AppError, HistoryMethod, JobState, history};

impl App {
    /// The installed apps, by name.
    pub fn list_apps(&self) -> Vec<InstalledApp> {
        dclean_apps::list_apps(&self.0.roots)
    }

    /// The sizes of the installed apps. Measures, in parallel, only the apps that have no size yet:
    /// the first call is slow, the next ones read the cache.
    pub fn app_sizes(&self) -> Vec<AppSize> {
        let apps = self.list_apps();
        let missing: Vec<InstalledApp> = {
            let st = self.lock();
            apps.iter()
                .filter(|a| !st.app_sizes.contains_key(&a.path))
                .cloned()
                .collect()
        };
        let measured = dclean_apps::measure_apps(&missing, &self.0.roots);
        let mut st = self.lock();
        st.app_sizes
            .extend(measured.into_iter().map(|s| (s.path.clone(), s)));
        apps.iter()
            .filter_map(|a| st.app_sizes.get(&a.path).cloned())
            .collect()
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

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::Arc;

    use dclean_apps::Roots;
    use dclean_core::Config;

    use crate::{App, HistoryFilter, HistoryMethod, Job, JobAction, JobRequest, JobState};

    /// A fresh folder with an app folder holding the bundle `Fake.app` (id `com.example.fake`)
    /// and a leftover folder holding `com.example.fake/data`.
    fn fixture(name: &str) -> (PathBuf, App) {
        let dir =
            std::env::temp_dir().join(format!("dclean-app-apps-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let bundle = dir.join("Applications/Fake.app/Contents");
        fs::create_dir_all(&bundle).unwrap();
        fs::write(
            bundle.join("Info.plist"),
            r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict><key>CFBundleIdentifier</key><string>com.example.fake</string></dict></plist>"#,
        )
        .unwrap();
        fs::create_dir_all(dir.join("Caches/com.example.fake")).unwrap();
        fs::write(dir.join("Caches/com.example.fake/data"), "x").unwrap();
        let roots = Roots {
            app_dirs: vec![dir.join("Applications")],
            leftover_dirs: vec![dir.join("Caches")],
            ..Roots::default()
        };
        let app = App::with_roots(
            Config::default(),
            dir.join("config"),
            Arc::new(|_| {}),
            roots,
        );
        (dir, app)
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
        // The folder is replaced after the plan, so its inode changes.
        fs::remove_dir_all(&leftover).unwrap();
        fs::create_dir_all(&leftover).unwrap();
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
}
