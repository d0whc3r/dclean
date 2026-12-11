//! The sizes after a job: the candidates, the tree, and the stored caches follow what the job
//! freed, without a scan.

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

use dclean_core::measure;

use super::*;

const KIB: usize = 1024;

/// A scanned folder with the project `proj` (a `mark` file and an `art` folder with `art/big` of
/// 64 KiB and `art/small` of 4 KiB) and the cache folder `cache` (`a` of 4 KiB and `b` of 16 KiB).
/// `rules` is the text of `rules.d/test.toml`; `{dir}` in it is the folder.
fn setup(name: &str, rules: &str) -> (PathBuf, App) {
    let dir = dunce::canonicalize(std::env::temp_dir())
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

#[cfg(unix)]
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
    // The empty folder keeps its own blocks: 0 on APFS, 4 KiB on ext4.
    let left = measure(&art).disk_bytes;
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
    assert_eq!(job.freed_bytes, before - left);
    assert_eq!(total_after, total_before - job.freed_bytes);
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

#[cfg(unix)]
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
    app.lock().measure = Arc::new(move |path, mounts, cancel| {
        if !seen.swap(true, Ordering::SeqCst) {
            while !wait.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        measure_in(path, mounts, cancel)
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

/// A report-only cache whose items are its files: `ls` lists them and `rm -f` removes one; the
/// second table offers the same files as subfolders, which go to the Trash.
const ITEMS: &str = "[[rule]]\nid = \"cache\"\nname = \"Cache\"\nsafety = \"dangerous\"\n\
                     paths = [\"{dir}/cache\"]\ncommand_only = true\n\
                     [[rule.items]]\nname = \"file\"\nlist = \"ls {dir}/cache\"\n\
                     remove = \"rm -f {dir}/cache/<file>\"\n\
                     [[rule.items]]\nname = \"entry\"\nformat = \"subfolders\"\n";

fn remove_item(app: &App, path: &Path, table: &str, value: &str) -> Job {
    remove_rows(app, path, table, &[value]).remove(0)
}

fn remove_rows(app: &App, path: &Path, table: &str, values: &[&str]) -> Vec<Job> {
    let rows = values.iter().map(|v| vec![(*v).to_owned()]).collect();
    let ids: Vec<u32> = app
        .remove_items(&path.display().to_string(), table, rows)
        .iter()
        .map(|j| j.id)
        .collect();
    app.wait_jobs(&ids, |_| {})
}

/// A cache whose removal logs its start and its end, and whose `remove_all` empties it.
const LOGGED: &str = "[[rule]]\nid = \"cache\"\nname = \"Cache\"\nsafety = \"dangerous\"\n\
                      paths = [\"{dir}/cache\"]\ncommand_only = true\n\
                      [[rule.items]]\nname = \"file\"\nlist = \"ls {dir}/cache\"\n\
                      remove = \"f=<file>; echo start $f >> {dir}/log; sleep 0.2; echo end $f >> {dir}/log; rm -f {dir}/cache/$f\"\n\
                      remove_all = \"rm -f {dir}/cache/a {dir}/cache/b\"\n\
                      [[rule.items]]\nname = \"entry\"\nformat = \"subfolders\"\n";

#[test]
fn remove_items_jobs_of_one_cache_run_in_order_and_go_on_after_a_failure() {
    let (dir, app) = setup("items-order", LOGGED);
    let cache = dir.join("cache");

    let jobs = remove_rows(&app, &cache, "file", &["a", "zz", "b"]);
    let log = std::fs::read_to_string(dir.join("log")).unwrap_or_default();
    let history = app.history(&HistoryFilter::default()).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();

    let states: Vec<_> = jobs.iter().map(|j| j.state).collect();
    assert_eq!(
        states,
        [JobState::Done, JobState::Failed, JobState::Done],
        "{jobs:?}"
    );
    assert_eq!(log, "start a\nend a\nstart b\nend b\n");
    assert_eq!(
        history.iter().filter(|h| h.error.is_none()).count(),
        2,
        "{history:?}"
    );
}

#[test]
fn remove_all_items_job_runs_the_remove_all_command() {
    let (dir, app) = setup("items-all", LOGGED);
    let cache = dir.join("cache");

    let id = app
        .remove_all_items(&cache.display().to_string(), "file")
        .id;
    let job = app.wait_jobs(&[id], |_| {}).remove(0);
    let history = app.history(&HistoryFilter::default()).unwrap();
    let left = (cache.join("a").exists(), cache.join("b").exists());
    std::fs::remove_dir_all(&dir).unwrap();

    assert_eq!(job.state, JobState::Done, "{job:?}");
    assert_eq!(left, (false, false));
    let recorded = format!("rm -f {0}/cache/a {0}/cache/b", dir.display());
    assert_eq!(history[0].command.as_deref(), Some(recorded.as_str()));
}

#[test]
fn remove_all_items_job_fails_without_remove_all() {
    let (dir, app) = setup("items-all-none", LOGGED);
    let cache = dir.join("cache");

    let id = app
        .remove_all_items(&cache.display().to_string(), "entry")
        .id;
    let job = app.wait_jobs(&[id], |_| {}).remove(0);
    let left = cache.join("a").exists();
    std::fs::remove_dir_all(&dir).unwrap();

    assert_eq!(job.state, JobState::Failed);
    assert!(
        job.error.as_deref().unwrap().contains("no remove_all"),
        "{job:?}"
    );
    assert!(left);
}

#[test]
fn remove_item_job_runs_the_filled_command_and_records_it() {
    let (dir, app) = setup("item", ITEMS);
    let cache = dir.join("cache");
    let lists = app.list_items(&cache.display().to_string()).unwrap();

    let job = remove_item(&app, &cache, "file", "b");
    let left = cache_size(&app);
    let history = app.history(&HistoryFilter::default()).unwrap();
    let report_only = run(&app, &cache, JobAction::Command);
    let b_exists = cache.join("b").exists();
    std::fs::remove_dir_all(&dir).unwrap();

    let values = |n: usize| {
        lists[n]
            .rows
            .iter()
            .map(|r| r.values[0].clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        (lists[0].name.as_str(), values(0)),
        ("file", vec!["a".into(), "b".into()])
    );
    assert_eq!(lists[0].fields, ["file"]);
    assert_eq!(lists[1].rows[1].size, Some(16 * KIB as u64));
    assert_eq!(job.state, JobState::Done, "{job:?}");
    assert_eq!(job.action, JobAction::Command);
    assert!(!b_exists);
    assert!(job.freed_bytes >= 16 * KIB as u64, "{job:?}");
    assert!(left.is_some(), "the cache keeps the other item");
    let recorded = format!("rm -f {}/cache/b", dir.display());
    assert_eq!(history[0].command.as_deref(), Some(recorded.as_str()));
    assert_eq!(report_only.state, JobState::Failed, "{report_only:?}");
}

#[test]
fn remove_item_job_trashes_a_subfolder() {
    let (dir, app) = setup("item-trash", ITEMS);
    let cache = dir.join("cache");

    let job = remove_item(&app, &cache, "entry", "a");
    let history = app.history(&HistoryFilter::default()).unwrap();
    let (a_exists, b_exists) = (cache.join("a").exists(), cache.join("b").exists());
    std::fs::remove_dir_all(&dir).unwrap();

    assert_eq!(job.state, JobState::Done, "{job:?}");
    assert_eq!(job.action, JobAction::Trash);
    assert!(!a_exists && b_exists);
    assert_eq!(history[0].method, HistoryMethod::Trash);
    assert_eq!(history[0].path, cache.join("a").display().to_string());
    assert_eq!(history[0].command, None);
}

#[test]
fn remove_item_job_refuses_a_row_not_in_the_list() {
    let (dir, app) = setup("item-missing", ITEMS);
    let cache = dir.join("cache");

    let job = remove_item(&app, &cache, "file", "../proj");
    let outside = remove_item(&app, &cache, "entry", "../proj");
    let proj_exists = dir.join("proj").exists();
    std::fs::remove_dir_all(&dir).unwrap();

    for job in [job, outside] {
        assert_eq!(job.state, JobState::Failed);
        assert!(
            job.error.as_deref().unwrap().contains("not an item"),
            "{job:?}"
        );
    }
    assert!(proj_exists);
}

#[test]
fn refresh_caches_measures_again_what_changed_outside_dclean() {
    let (dir, app) = setup("refresh", CACHE);
    let before = cache_size(&app).expect("the cache is listed");
    std::fs::write(dir.join("cache/c"), vec![5u8; 32 * KIB]).unwrap();
    assert_eq!(
        cache_size(&app),
        Some(before),
        "list_caches keeps its last result"
    );

    let refreshed = app
        .refresh_caches()
        .unwrap()
        .into_iter()
        .find(|c| c.rule_id == "cache")
        .map(|c| c.size);

    assert!(
        refreshed.unwrap() > before,
        "refresh_caches reads the folder again"
    );
    assert_eq!(
        cache_size(&app),
        refreshed,
        "list_caches then keeps the new result"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
