//! The sizes after a job: the candidates, the tree, and the stored caches follow what the job
//! freed, without a scan.

use std::os::unix::fs::PermissionsExt;

use dclean_core::measure;

use super::*;

const KIB: usize = 1024;

/// A scanned folder with the project `proj` (a `mark` file and an `art` folder with `art/big` of
/// 64 KiB and `art/small` of 4 KiB) and the cache folder `cache` (`a` of 4 KiB and `b` of 16 KiB).
/// `rules` is the text of `rules.d/test.toml`; `{dir}` in it is the folder.
fn setup(name: &str, rules: &str) -> (PathBuf, App) {
    let dir = std::env::temp_dir()
        .canonicalize()
        .unwrap()
        .join(format!("dclean-job-sizes-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("config/rules.d")).unwrap();
    std::fs::create_dir_all(dir.join("proj/art")).unwrap();
    std::fs::create_dir_all(dir.join("cache")).unwrap();
    std::fs::write(dir.join("proj/mark"), "").unwrap();
    std::fs::write(dir.join("proj/art/big"), vec![1u8; 64 * KIB]).unwrap();
    std::fs::write(dir.join("proj/art/small"), vec![2u8; 4 * KIB]).unwrap();
    std::fs::write(dir.join("cache/a"), vec![3u8; 4 * KIB]).unwrap();
    std::fs::write(dir.join("cache/b"), vec![4u8; 16 * KIB]).unwrap();
    let rules = rules.replace("{dir}", &dir.display().to_string());
    std::fs::write(dir.join("config/rules.d/test.toml"), rules).unwrap();
    // Keeps the real caches in the home folder out of the test.
    let config = Config {
        protected: vec!["~".into()],
        ..Config::default()
    };
    let app = crate::test_app(config, dir.join("config"), Arc::new(|_| {}));
    app.scan(Some(dir.display().to_string())).unwrap();
    (dir, app)
}

const ART: &str = "[[rule]]\nid = \"art\"\nname = \"Art\"\nsafety = \"safe\"\nmarkers = [\"mark\"]\n\
                   dirs = [\"art\"]\n";
const CACHE: &str =
    "[[rule]]\nid = \"cache\"\nname = \"Cache\"\nsafety = \"safe\"\npaths = [\"{dir}/cache\"]\n";

/// Runs one job and returns it after it ends.
fn run(app: &App, path: &Path, action: JobAction) -> Job {
    let request = JobRequest {
        path: path.display().to_string(),
        action,
    };
    let id = app.start_jobs(vec![request])[0].id;
    app.wait_jobs(&[id], |_| {}).remove(0)
}

fn size_at(app: &App, path: &Path) -> u64 {
    app.entry_at(&path.display().to_string()).unwrap().size
}

fn cache_size(app: &App) -> Option<u64> {
    app.list_caches()
        .unwrap()
        .into_iter()
        .find(|c| c.rule_id == "cache")
        .map(|c| c.size)
}

fn total(app: &App) -> u64 {
    app.get_state().summary.unwrap().total_bytes
}

#[test]
fn job_sizes_deleted_items_leave_the_lists_and_the_totals_go_down() {
    let (dir, app) = setup("delete", &format!("{ART}{CACHE}"));
    let art = app.list_candidates().unwrap()[0].clone();
    let cache_before = cache_size(&app).unwrap();
    let (total_before, proj_before) = (total(&app), size_at(&app, &dir.join("proj")));

    let art_job = run(&app, Path::new(&art.path), JobAction::Delete);
    let cache_job = run(&app, &dir.join("cache"), JobAction::Delete);
    let candidates = app.list_candidates().unwrap();
    let cache_after = cache_size(&app);
    let summary = app.get_state().summary.unwrap();
    let proj_after = size_at(&app, &dir.join("proj"));
    std::fs::remove_dir_all(&dir).unwrap();

    assert_eq!(art_job.freed_bytes, art.size);
    assert_eq!(cache_job.freed_bytes, cache_before);
    assert!(candidates.is_empty());
    assert_eq!(
        cache_after, None,
        "the stored caches forget the deleted cache"
    );
    assert_eq!((summary.candidates, summary.cleanable_bytes), (0, 0));
    assert_eq!(summary.total_bytes, total_before - art.size - cache_before);
    assert_eq!(proj_after, proj_before - art.size);
}

#[test]
fn job_sizes_command_keeps_the_new_size_in_the_tree_and_the_stored_caches() {
    let cmd = format!("{CACHE}clean_cmd = \"rm -f {{dir}}/cache/b\"\n");
    let (dir, app) = setup("command", &cmd);
    let cache = dir.join("cache");
    let (before, total_before) = (cache_size(&app).unwrap(), total(&app));

    let job = run(&app, &cache, JobAction::Command);
    let left = measure(&cache).disk_bytes;
    let (listed, tree, total_after) = (cache_size(&app), size_at(&app, &cache), total(&app));
    std::fs::remove_dir_all(&dir).unwrap();

    assert_eq!(job.state, JobState::Done);
    assert!(left > 0 && left < before, "{left} of {before}");
    assert_eq!(job.freed_bytes, before - left);
    assert_eq!(listed, Some(left), "list_caches shows the new size");
    assert_eq!(tree, before - job.freed_bytes);
    assert_eq!(total_after, total_before - job.freed_bytes);
}

#[test]
fn job_sizes_command_that_leaves_less_than_the_rule_minimum_drops_the_item() {
    let rule = format!("{ART}min_size = 32768\nclean_cmd = \"rm -f art/big\"\n");
    let (dir, app) = setup("minimum", &rule);
    let art = dir.join("proj/art");
    assert_eq!(app.list_candidates().unwrap().len(), 1);

    let job = run(&app, &art, JobAction::Command);
    let candidates = app.list_candidates().unwrap();
    let tree = size_at(&app, &art);
    std::fs::remove_dir_all(&dir).unwrap();

    assert_eq!(job.state, JobState::Done);
    assert!(candidates.is_empty(), "{candidates:?}");
    assert!(tree > 0, "the folder stays in the tree with what is left");
}

#[test]
fn job_sizes_failed_command_keeps_the_item_with_its_measured_size_and_the_reason() {
    let rule = format!("{ART}clean_cmd = \"rm -f art/big; exit 3\"\n");
    let (dir, app) = setup("failed", &rule);
    let art = dir.join("proj/art");
    let before = app.list_candidates().unwrap()[0].size;

    let job = run(&app, &art, JobAction::Command);
    let left = measure(&art).disk_bytes;
    let candidates = app.list_candidates().unwrap();
    std::fs::remove_dir_all(&dir).unwrap();

    assert_eq!(job.state, JobState::Failed);
    assert!(job.error.as_deref().unwrap().contains("failed"), "{job:?}");
    assert_eq!(job.freed_bytes, before - left);
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0].size, left);
}

#[test]
fn job_sizes_partial_delete_reports_what_it_freed_and_the_reason() {
    let (dir, app) = setup("partial", ART);
    let (proj, art) = (dir.join("proj"), dir.join("proj/art"));
    let before = app.list_candidates().unwrap()[0].size;
    let total_before = total(&app);
    // The delete empties `art`, then cannot remove it from a folder without write permission.
    std::fs::set_permissions(&proj, std::fs::Permissions::from_mode(0o555)).unwrap();

    let job = run(&app, &art, JobAction::Delete);
    let (emptied, total_after) = (art.exists(), total(&app));
    std::fs::set_permissions(&proj, std::fs::Permissions::from_mode(0o755)).unwrap();
    let candidates = app.list_candidates().unwrap();
    std::fs::remove_dir_all(&dir).unwrap();

    // root ignores the permission, so the delete works and there is nothing partial to check.
    if job.state == JobState::Done {
        return;
    }
    assert_eq!(job.state, JobState::Failed);
    assert!(
        job.error.as_deref().unwrap().contains("Permission denied"),
        "{job:?}"
    );
    assert!(emptied, "the folder stays");
    assert_eq!(job.freed_bytes, before);
    assert_eq!(total_after, total_before - before);
    assert!(
        candidates.is_empty(),
        "an empty folder leaves the candidates"
    );
}

#[test]
fn job_sizes_gone_folder_removed_by_hand_frees_nothing() {
    let (dir, app) = setup("gone-by-hand", ART);
    let art = dir.join("proj/art");
    std::fs::remove_dir_all(&art).unwrap();

    let job = run(&app, &art, JobAction::Delete);
    let history = app.history(&HistoryFilter::default()).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();

    assert_eq!(job.state, JobState::Failed);
    assert!(job.error.as_deref().unwrap().contains("changed"), "{job:?}");
    assert_eq!(job.freed_bytes, 0);
    assert_eq!(history[0].freed_bytes, 0);
    assert!(!history[0].ok);
}

#[test]
fn job_sizes_gone_unreadable_folder_stays_in_the_tree() {
    let (dir, app) = setup("gone-unreadable", ART);
    let (proj, art) = (dir.join("proj"), dir.join("proj/art"));
    let total_before = total(&app);
    // Without search permission on `proj`, the stat of `art` fails.
    std::fs::set_permissions(&proj, std::fs::Permissions::from_mode(0o000)).unwrap();

    let job = run(&app, &art, JobAction::Delete);
    std::fs::set_permissions(&proj, std::fs::Permissions::from_mode(0o755)).unwrap();
    let (candidates, art_size) = (app.list_candidates().unwrap(), size_at(&app, &art));
    let proj_node = app.entry_at(&proj.display().to_string()).unwrap().node;
    let children: Vec<String> = app
        .list_children(proj_node)
        .unwrap()
        .into_iter()
        .map(|e| e.name)
        .collect();
    let total_after = total(&app);
    std::fs::remove_dir_all(&dir).unwrap();

    // root reads the folder anyway, so the delete works and there is nothing to check.
    if job.state == JobState::Done {
        return;
    }
    assert_eq!(job.freed_bytes, 0, "{job:?}");
    assert!(children.contains(&"art".to_string()), "{children:?}");
    assert_eq!((candidates.len(), total_after), (1, total_before));
    assert!(art_size > 0);
}

#[test]
fn job_sizes_after_a_new_scan_leave_the_new_tree_and_candidates_alone() {
    let rule = format!("{ART}clean_cmd = \"rm -f art/big\"\n");
    let (dir, app) = setup("new-scan", &rule);
    let art = dir.join("proj/art");
    // The first measure is the one after the command: it waits until the test lets it go.
    let (entered, release) = (
        Arc::new(AtomicBool::new(false)),
        Arc::new(AtomicBool::new(false)),
    );
    let (seen, wait) = (Arc::clone(&entered), Arc::clone(&release));
    app.lock().measure = Arc::new(move |path, cancel| {
        if !seen.swap(true, Ordering::SeqCst) {
            while !wait.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        measure_with(path, cancel)
    });

    let id = app.start_jobs(vec![JobRequest {
        path: art.display().to_string(),
        action: JobAction::Command,
    }])[0]
        .id;
    let start = Instant::now();
    while !entered.load(Ordering::SeqCst) {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "the job never measures"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    app.scan(Some(dir.display().to_string())).unwrap();
    let (scanned_candidates, scanned_proj) = (
        app.list_candidates().unwrap(),
        size_at(&app, &dir.join("proj")),
    );
    release.store(true, Ordering::SeqCst);
    let job = app.wait_jobs(&[id], |_| {}).remove(0);
    let (candidates, proj) = (
        app.list_candidates().unwrap(),
        size_at(&app, &dir.join("proj")),
    );
    let history = app.history(&HistoryFilter::default()).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();

    assert_eq!(job.state, JobState::Done);
    assert!(job.freed_bytes > 0);
    assert_eq!(candidates, scanned_candidates);
    assert_eq!(
        proj, scanned_proj,
        "the new tree keeps the sizes of its scan"
    );
    assert_eq!(history[0].freed_bytes, job.freed_bytes);
}
