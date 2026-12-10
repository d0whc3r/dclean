//! The end of a scan: Stop and Rescan in each phase, the progress inside each phase, and the
//! history write after `scan_ended`.

use std::os::unix::fs::PermissionsExt;
use std::sync::atomic::AtomicUsize;
use std::sync::mpsc;

use super::*;

/// How long a slow fake step takes when nothing stops it.
const SLOW: &str = "2";
/// The longest time from a Stop to `scan_ended`.
const STOP_LIMIT: Duration = Duration::from_secs(1);

type Events = mpsc::Receiver<(Instant, Event)>;

fn setup(name: &str) -> (PathBuf, App, Events) {
    setup_with(name, Duration::ZERO)
}

/// A temp folder with the project `projects/web` and its `node_modules`, and an app that sends
/// every event, with its time, to the returned receiver; each preview takes `found_delay`. The
/// home caches stay out of the scan.
fn setup_with(name: &str, found_delay: Duration) -> (PathBuf, App, Events) {
    let dir = std::env::temp_dir()
        .canonicalize()
        .unwrap()
        .join(format!("dclean-scan-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("projects/web/node_modules/dep")).unwrap();
    std::fs::create_dir_all(dir.join("config")).unwrap();
    std::fs::write(dir.join("projects/web/package.json"), "{}").unwrap();
    std::fs::write(dir.join("projects/web/node_modules/dep/a.js"), "x").unwrap();
    let (tx, rx) = mpsc::channel();
    let tx = Mutex::new(tx);
    let emit: Emit = Arc::new(move |e: Event| {
        if matches!(e, Event::ScanFound(_)) {
            std::thread::sleep(found_delay);
        }
        let _ = tx.lock().unwrap().send((Instant::now(), e));
    });
    let config = Config {
        protected: vec!["~".into()],
        ..Config::default()
    };
    let app = crate::test_app(config, dir.join("config"), emit);
    (dir, app, rx)
}

/// An executable `dir/name` that writes its process id to `dir/pids`, then runs `body`.
fn script(dir: &Path, name: &str, body: &str) -> PathBuf {
    let file = dir.join(name);
    let pids = dir.join("pids");
    std::fs::write(
        &file,
        format!("#!/bin/sh\necho $$ >> '{}'\n{body}\n", pids.display()),
    )
    .unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
    file
}

/// Makes the app read one local Docker engine whose `system df` sleeps for `SLOW` seconds.
fn slow_docker(dir: &Path, app: &App) {
    let socket = dir.join("engine.sock");
    std::fs::write(&socket, "").unwrap();
    let context = format!(
        r#"{{"DockerEndpoint":"unix://{}","Name":"local"}}"#,
        socket.display()
    );
    let docker = script(
        dir,
        "docker",
        &format!("if [ \"$1\" = context ]; then echo '{context}'; exit 0; fi\nexec sleep {SLOW}"),
    );
    app.lock().engine_clis = Some(EngineClis {
        docker: Some(docker),
        podman: None,
    });
}

/// Makes the guard read `projects` as a Git repository with a `git` that sleeps for `SLOW`
/// seconds.
fn slow_git(dir: &Path, app: &App) {
    std::fs::create_dir_all(dir.join("projects/.git")).unwrap();
    app.lock().git = script(dir, "git", &format!("exec sleep {SLOW}"));
}

/// Makes each measure of the app take `limit`, or end at the cancel. Returns the measures that
/// run now and the most that ran at the same time.
fn slow_measure(app: &App, limit: Duration) -> Arc<(AtomicUsize, AtomicUsize)> {
    let counts: Arc<(AtomicUsize, AtomicUsize)> = Arc::default();
    let shared = Arc::clone(&counts);
    app.lock().measure = Arc::new(move |path, cancel| {
        let (running, most) = &*shared;
        most.fetch_max(running.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
        let start = Instant::now();
        while !cancel.load(Ordering::Relaxed) && start.elapsed() < limit {
            std::thread::sleep(Duration::from_millis(5));
        }
        running.fetch_sub(1, Ordering::SeqCst);
        measure_with(path, cancel)
    });
    counts
}

fn wait_for(done: impl Fn() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < Duration::from_secs(10), "waited 10 s");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// True while the process `pid` runs.
fn alive(pid: &str) -> bool {
    std::process::Command::new("kill")
        .args(["-0", pid])
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// The process ids that the fake scripts wrote.
fn pids(dir: &Path) -> Vec<String> {
    std::fs::read_to_string(dir.join("pids"))
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

/// The next event that `pick` accepts, with its time; fails after 10 s.
fn next<T>(rx: &Events, pick: impl Fn(&Event) -> Option<T>) -> (Instant, T) {
    loop {
        let (at, event) = rx.recv_timeout(Duration::from_secs(10)).unwrap();
        if let Some(found) = pick(&event) {
            return (at, found);
        }
    }
}

fn phase_start(phase: ScanPhase) -> impl Fn(&Event) -> Option<()> {
    move |e| matches!(e, Event::ScanProgress(p) if p.phase == phase).then_some(())
}

fn scan_end(e: &Event) -> Option<AppState> {
    match e {
        Event::ScanEnded(state) => Some(state.clone()),
        _ => None,
    }
}

fn start(app: &App, dir: &Path) {
    app.start_scan(Some(dir.join("projects").display().to_string()))
        .unwrap();
}

#[test]
fn scan_cancel_repro_stop_in_the_caches_phase_waits_for_the_engine_cli() {
    let (dir, app, rx) = setup("repro-stop");
    slow_docker(&dir, &app);

    start(&app, &dir);
    next(&rx, phase_start(ScanPhase::Caches));
    let stop = Instant::now();
    app.cancel_scan();
    let (at, state) = next(&rx, scan_end);
    std::fs::remove_dir_all(&dir).unwrap();

    assert_eq!(state.outcome, Some(ScanOutcome::Cancelled));
    let waited = at.duration_since(stop);
    assert!(waited < STOP_LIMIT, "scan_ended came {waited:?} after Stop");
}

#[test]
fn scan_cancel_repro_rescan_leaves_the_old_run_working() {
    let (dir, app, rx) = setup("repro-rescan");
    slow_docker(&dir, &app);

    start(&app, &dir);
    next(&rx, phase_start(ScanPhase::Caches));
    // `system df` of the first run runs now.
    while pids(&dir).len() < 2 {
        std::thread::sleep(Duration::from_millis(10));
    }
    // Only the processes of the first run: the new run can start its own engine CLI.
    let old = pids(&dir);
    start(&app, &dir);
    next(&rx, phase_start(ScanPhase::Tree));
    let working: Vec<String> = old.into_iter().filter(|p| alive(p)).collect();
    next(&rx, scan_end);
    std::fs::remove_dir_all(&dir).unwrap();

    assert!(
        working.is_empty(),
        "the replaced scan still runs {working:?} when the new scan reads the tree"
    );
}

/// Starts a scan, waits for `phase` and then for `running`, then Stops. Returns the time from
/// the Stop to `scan_ended`, and the state of `scan_ended`.
fn stop_in(
    app: &App,
    dir: &Path,
    rx: &Events,
    phase: ScanPhase,
    running: impl Fn() -> bool,
) -> (Duration, AppState) {
    start(app, dir);
    next(rx, phase_start(phase));
    wait_for(running);
    let stop = Instant::now();
    app.cancel_scan();
    let (at, state) = next(rx, scan_end);
    (at.duration_since(stop), state)
}

fn assert_cancelled_in_time(waited: Duration, state: &AppState) {
    assert_eq!(state.outcome, Some(ScanOutcome::Cancelled));
    assert!(!state.scanning && state.summary.is_none());
    assert!(waited < STOP_LIMIT, "scan_ended came {waited:?} after Stop");
}

#[test]
fn scan_cancel_phase_tree() {
    // Each preview takes 10 ms, so the tree phase of 200 projects takes 2 s.
    let (dir, app, rx) = setup_with("phase-tree", Duration::from_millis(10));
    for i in 0..200 {
        std::fs::create_dir_all(dir.join(format!("projects/p{i}/node_modules"))).unwrap();
        std::fs::write(dir.join(format!("projects/p{i}/package.json")), "{}").unwrap();
    }

    start(&app, &dir);
    // The flag itself, as `cancel_scan` sets it: the previews hold the state lock.
    let cancel = Arc::clone(&app.lock().cancel);
    next(&rx, |e| matches!(e, Event::ScanFound(_)).then_some(()));
    let stop = Instant::now();
    cancel.store(true, Ordering::Relaxed);
    let (at, state) = next(&rx, scan_end);
    std::fs::remove_dir_all(&dir).unwrap();

    assert_cancelled_in_time(at.duration_since(stop), &state);
}

#[test]
fn scan_cancel_phase_matching_kills_the_git_of_the_guard() {
    let (dir, app, rx) = setup("phase-matching");
    slow_git(&dir, &app);

    let (waited, state) = stop_in(&app, &dir, &rx, ScanPhase::Matching, || {
        !pids(&dir).is_empty()
    });
    let running: Vec<String> = pids(&dir).into_iter().filter(|p| alive(p)).collect();
    std::fs::remove_dir_all(&dir).unwrap();

    assert_cancelled_in_time(waited, &state);
    assert!(running.is_empty(), "git still runs: {running:?}");
}

#[test]
fn scan_cancel_phase_measuring_stops_the_measure() {
    let (dir, app, rx) = setup("phase-measuring");
    let counts = slow_measure(&app, Duration::from_secs(2));

    let (waited, state) = stop_in(&app, &dir, &rx, ScanPhase::Measuring, || {
        counts.0.load(Ordering::SeqCst) > 0
    });
    std::fs::remove_dir_all(&dir).unwrap();

    assert_cancelled_in_time(waited, &state);
    assert_eq!(counts.0.load(Ordering::SeqCst), 0, "a measure still runs");
}

#[test]
fn scan_cancel_phase_caches_kills_the_engine_cli() {
    let (dir, app, rx) = setup("phase-caches");
    slow_docker(&dir, &app);

    // The first id is `context ls`; the second is `system df`.
    let (waited, state) = stop_in(&app, &dir, &rx, ScanPhase::Caches, || pids(&dir).len() > 1);
    let running: Vec<String> = pids(&dir).into_iter().filter(|p| alive(p)).collect();
    std::fs::remove_dir_all(&dir).unwrap();

    assert_cancelled_in_time(waited, &state);
    assert!(running.is_empty(), "the engine CLI still runs: {running:?}");
}

/// Starts a scan, waits for `running` in `phase`, then starts a new scan. Returns the fake
/// processes of the first scan that still ran when the new scan sent its first event, which is
/// from the tree.
fn rescan_in(
    app: &App,
    dir: &Path,
    rx: &Events,
    phase: ScanPhase,
    running: impl Fn() -> bool,
) -> Vec<String> {
    start(app, dir);
    next(rx, phase_start(phase));
    wait_for(running);
    let old = pids(dir);
    // The channel still holds the progress that the old scan sent before the restart, such as
    // the measure of a host cache like /var/cache/apt on Linux.
    let restart = Instant::now();
    start(app, dir);
    let first = loop {
        let (at, phase) = next(rx, |e| match e {
            Event::ScanProgress(p) => Some(p.phase),
            Event::ScanFound(_) => Some(ScanPhase::Tree),
            _ => None,
        });
        if at >= restart {
            break phase;
        }
    };
    let overlap = old.into_iter().filter(|p| alive(p)).collect();
    app.cancel_scan();
    next(rx, scan_end);
    assert_eq!(first, ScanPhase::Tree);
    overlap
}

#[test]
fn scan_rescan_in_matching_kills_the_old_git_before_the_new_tree() {
    let (dir, app, rx) = setup("rescan-matching");
    slow_git(&dir, &app);

    let overlap = rescan_in(&app, &dir, &rx, ScanPhase::Matching, || {
        !pids(&dir).is_empty()
    });
    std::fs::remove_dir_all(&dir).unwrap();

    assert!(
        overlap.is_empty(),
        "the git of the old scan ran during the new tree"
    );
}

#[test]
fn scan_rescan_in_measuring_stops_the_old_measure_before_the_new_tree() {
    let (dir, app, rx) = setup("rescan-measuring");
    let counts = slow_measure(&app, Duration::from_secs(2));

    rescan_in(&app, &dir, &rx, ScanPhase::Measuring, || {
        counts.0.load(Ordering::SeqCst) > 0
    });
    std::fs::remove_dir_all(&dir).unwrap();

    // The new scan measures only after the old measure stopped.
    assert_eq!(
        counts.1.load(Ordering::SeqCst),
        1,
        "two measures ran at once"
    );
}

#[test]
fn scan_rescan_in_caches_kills_the_old_engine_cli_before_the_new_tree() {
    let (dir, app, rx) = setup("rescan-caches");
    slow_docker(&dir, &app);

    let overlap = rescan_in(&app, &dir, &rx, ScanPhase::Caches, || pids(&dir).len() > 1);
    std::fs::remove_dir_all(&dir).unwrap();

    assert!(
        overlap.is_empty(),
        "the engine CLI of the old scan ran during the new tree"
    );
}

#[test]
fn scan_rescan_several_in_a_row_leave_one_run() {
    let (dir, app, rx) = setup("rescan-several");
    let counts = slow_measure(&app, Duration::from_millis(500));

    start(&app, &dir);
    next(&rx, phase_start(ScanPhase::Measuring));
    wait_for(|| counts.0.load(Ordering::SeqCst) > 0);
    for _ in 0..5 {
        start(&app, &dir);
    }
    let (_, state) = next(&rx, scan_end);
    let later = rx.recv_timeout(Duration::from_millis(300));
    let candidates = app.list_candidates().unwrap();
    std::fs::remove_dir_all(&dir).unwrap();

    assert_eq!(state.outcome, Some(ScanOutcome::Finished));
    assert!(later.is_err(), "an event after the end: {later:?}");
    assert_eq!(
        counts.1.load(Ordering::SeqCst),
        1,
        "two measures ran at once"
    );
    assert_eq!(candidates.len(), 1);
}

#[test]
fn scan_progress_phase_reports_the_items_done_of_the_total() {
    let (dir, app, rx) = setup("progress");
    std::fs::create_dir_all(dir.join("projects/api/node_modules")).unwrap();
    std::fs::write(dir.join("projects/api/package.json"), "{}").unwrap();
    std::fs::create_dir_all(dir.join("projects/.git")).unwrap();
    app.lock().git = script(&dir, "git", "exit 0");
    std::fs::create_dir_all(dir.join("config/rules.d")).unwrap();
    for name in ["c1", "c2"] {
        std::fs::create_dir_all(dir.join(name)).unwrap();
    }
    std::fs::write(
        dir.join("config/rules.d/tmp.toml"),
        format!(
            "[[rule]]\nid = \"tmp-cache\"\nname = \"Tmp\"\nsafety = \"safe\"\npaths = [\"{}\", \"{}\"]\n",
            dir.join("c1").display(),
            dir.join("c2").display()
        ),
    )
    .unwrap();

    start(&app, &dir);
    let mut progress = Vec::new();
    loop {
        match rx.recv_timeout(Duration::from_secs(10)).unwrap().1 {
            Event::ScanProgress(p) => progress.push(p),
            Event::ScanEnded(_) => break,
            _ => {}
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();

    let last = |phase| {
        let p = progress.iter().rfind(|p| p.phase == phase).unwrap();
        (p.done, p.total)
    };
    // One repository, two candidates, and the two cache folders of the rule.
    assert_eq!(last(ScanPhase::Matching), (1, 1));
    assert_eq!(last(ScanPhase::Measuring), (2, 2));
    let (done, total) = last(ScanPhase::Caches);
    assert!(done == total && total >= 2, "{done} of {total}");
}

#[test]
fn scan_end_history_a_locked_history_db_does_not_delay_scan_ended() {
    let (dir, app, rx) = setup("history");
    // Another dclean process writes to history.db.
    let db = rusqlite::Connection::open(dir.join("config/history.db")).unwrap();
    db.execute_batch("BEGIN EXCLUSIVE").unwrap();

    let root = dir.join("projects").display().to_string();
    let scan = std::thread::spawn({
        let app = app.clone();
        move || app.scan(Some(root))
    });
    let (caches, ()) = next(&rx, phase_start(ScanPhase::Caches));
    let (ended, state) = next(&rx, scan_end);
    db.execute_batch("COMMIT").unwrap();
    let returned = scan.join().unwrap();
    std::fs::remove_dir_all(&dir).unwrap();

    assert_eq!(state.outcome, Some(ScanOutcome::Finished));
    assert!(returned.is_ok());
    let waited = ended.duration_since(caches);
    assert!(
        waited < STOP_LIMIT,
        "scan_ended came {waited:?} after the caches"
    );
}

#[test]
fn scan_cancel_commands_kill_the_git_worktree_list_of_the_worktree_finder() {
    let (dir, app, rx) = setup("commands-worktree");
    // A main repository with a worktree entry: the finder runs `git worktree list` on it.
    std::fs::create_dir_all(dir.join("projects/web/.git/worktrees/feature")).unwrap();
    let listing = dir.join("worktree-list");
    app.lock().git = script(
        &dir,
        "git",
        &format!(
            "case \"$*\" in *\" worktree list \"*) touch '{}'; exec sleep {SLOW};; esac",
            listing.display()
        ),
    );

    let (waited, state) = stop_in(&app, &dir, &rx, ScanPhase::Matching, || listing.exists());
    let running: Vec<String> = pids(&dir).into_iter().filter(|p| alive(p)).collect();
    std::fs::remove_dir_all(&dir).unwrap();

    assert_cancelled_in_time(waited, &state);
    assert!(running.is_empty(), "git still runs: {running:?}");
}

/// Holds every worker of the global rayon pool, as a duplicate search can, until it is dropped.
/// One test at a time holds the pool, so two holds cannot wait for each other's workers.
struct HoldGlobalPool {
    release: Arc<AtomicBool>,
    _turn: std::sync::MutexGuard<'static, ()>,
}

impl HoldGlobalPool {
    fn new() -> Self {
        static HOLD: Mutex<()> = Mutex::new(());
        let turn = HOLD
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let release = Arc::<AtomicBool>::default();
        let started = Arc::new(AtomicUsize::new(0));
        let workers = rayon::current_num_threads();
        for _ in 0..workers {
            let (release, started) = (Arc::clone(&release), Arc::clone(&started));
            rayon::spawn(move || {
                started.fetch_add(1, Ordering::SeqCst);
                while !release.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(5));
                }
            });
        }
        let hold = Self {
            release,
            _turn: turn,
        };
        wait_for(|| started.load(Ordering::SeqCst) == workers);
        hold
    }
}

impl Drop for HoldGlobalPool {
    fn drop(&mut self) {
        self.release.store(true, Ordering::Relaxed);
    }
}

/// Adds 20 projects, so the loops of the scan split across the workers of a pool.
fn many_projects(dir: &Path) {
    for i in 0..20 {
        std::fs::create_dir_all(dir.join(format!("projects/p{i}/node_modules"))).unwrap();
        std::fs::write(dir.join(format!("projects/p{i}/package.json")), "{}").unwrap();
    }
}

#[test]
fn scan_own_pool_a_scan_ends_while_another_job_holds_the_global_pool() {
    let (dir, app, rx) = setup("own-pool-end");
    many_projects(&dir);
    let held = HoldGlobalPool::new();

    let begin = Instant::now();
    start(&app, &dir);
    let (at, state) = next(&rx, scan_end);
    drop(held);
    std::fs::remove_dir_all(&dir).unwrap();

    assert_eq!(state.outcome, Some(ScanOutcome::Finished));
    let took = at.duration_since(begin);
    assert!(took < Duration::from_secs(5), "the scan took {took:?}");
}

#[test]
fn scan_own_pool_stop_ends_a_scan_while_another_job_holds_the_global_pool() {
    let (dir, app, rx) = setup("own-pool-stop");
    many_projects(&dir);
    let counts = slow_measure(&app, Duration::from_secs(2));
    let held = HoldGlobalPool::new();

    let (waited, state) = stop_in(&app, &dir, &rx, ScanPhase::Measuring, || {
        counts.0.load(Ordering::SeqCst) > 0
    });
    drop(held);
    std::fs::remove_dir_all(&dir).unwrap();

    assert_cancelled_in_time(waited, &state);
}
