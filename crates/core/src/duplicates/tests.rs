#[cfg(unix)]
use std::os::unix::fs::{PermissionsExt, symlink};

use super::*;

fn fixture(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dclean-dup-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dunce::canonicalize(&dir).unwrap()
}

static NO_STOP: AtomicBool = AtomicBool::new(false);

/// A find to the end without a cache.
fn find_all(
    roots: &[PathBuf],
    references: &[PathBuf],
    min_size: u64,
    config: &Config,
    report: DuplicatesReport<'_>,
) -> Result<Duplicates, Error> {
    find_duplicates(roots, references, min_size, config, report, None, &NO_STOP)
        .map(|found| found.expect("never stopped"))
}

fn find(dir: &Path, min_size: u64) -> Duplicates {
    find_all(
        &[dir.to_path_buf()],
        &[],
        min_size,
        &Config::default(),
        &|_| {},
    )
    .unwrap()
}

fn paths(group: &DuplicateGroup) -> Vec<PathBuf> {
    group.files.iter().map(|f| f.path.clone()).collect()
}

#[test]
fn duplicates_group_only_full_hash_matches() {
    let dir = fixture("group");
    fs::create_dir_all(dir.join("sub")).unwrap();
    fs::write(dir.join("a"), "same content").unwrap();
    fs::write(dir.join("sub/b"), "same content").unwrap();
    fs::write(dir.join("c"), "same contenT").unwrap();
    fs::write(dir.join("small"), "same").unwrap();
    fs::write(dir.join("sub/small"), "same").unwrap();

    let found = find(&dir, 5);
    // A root inside another root is read once.
    let nested = find_all(
        &[dir.clone(), dir.join("sub")],
        &[],
        5,
        &Config::default(),
        &|_| {},
    );
    fs::remove_dir_all(&dir).unwrap();

    assert_eq!(found.groups.len(), 1, "{found:?}");
    let group = &found.groups[0];
    assert_eq!(paths(group), [dir.join("a"), dir.join("sub/b")]);
    assert_eq!(group.len, 12);
    assert_eq!(
        group.hash,
        "a636bd7cd42060a4d07fa1bfbcc010eb7794c2ba721e1e3e4c20335a15b66eaf"
    );
    assert_eq!(nested.unwrap().groups[0].files.len(), 2);
    assert_eq!(found.roots, [dir.display().to_string()]);
}

#[test]
fn duplicates_progress_reports_each_phase_and_the_groups() {
    let dir = fixture("progress");
    fs::write(dir.join("a"), "same content").unwrap();
    fs::write(dir.join("b"), "same content").unwrap();
    fs::write(dir.join("c"), "other").unwrap();
    let reports = Mutex::new(Vec::new());

    let found = find_all(
        std::slice::from_ref(&dir),
        &[],
        1,
        &Config::default(),
        &|p| {
            reports.lock().unwrap().push(p);
        },
    )
    .unwrap();
    fs::remove_dir_all(&dir).unwrap();

    let reports = reports.into_inner().unwrap();
    let mut phases: Vec<DuplicatePhase> = reports.iter().map(|p| p.phase).collect();
    phases.dedup();
    assert_eq!(
        phases,
        [
            DuplicatePhase::Listing,
            DuplicatePhase::Sizes,
            DuplicatePhase::Hashing
        ]
    );
    let sizes = reports
        .iter()
        .find(|p| p.phase == DuplicatePhase::Sizes)
        .unwrap();
    assert_eq!((sizes.files, sizes.bytes), (3, 29));
    let last = reports.last().unwrap();
    assert_eq!(found.groups.len(), 1);
    assert_eq!(
        *last,
        DuplicatesProgress {
            phase: DuplicatePhase::Hashing,
            files: 2,
            bytes: 24,
            total: 2,
            groups: 1,
        }
    );
}

#[test]
fn duplicates_progress_counts_the_full_reads_of_large_files() {
    let dir = fixture("progress-large");
    let content = vec![7; 70 * 1024];
    fs::write(dir.join("a"), &content).unwrap();
    fs::write(dir.join("b"), &content).unwrap();
    let reports = Mutex::new(Vec::new());

    let found = find_all(
        std::slice::from_ref(&dir),
        &[],
        1,
        &Config::default(),
        &|p| {
            reports.lock().unwrap().push(p);
        },
    )
    .unwrap();
    fs::remove_dir_all(&dir).unwrap();

    let reports = reports.into_inner().unwrap();
    assert_eq!(found.groups.len(), 1);
    assert!(
        reports
            .iter()
            .any(|p| p.phase == DuplicatePhase::Hashing && p.total == 2),
        "{reports:?}"
    );
    // Two head reads of 64 KiB, then two full reads of 70 KiB.
    assert_eq!(
        *reports.last().unwrap(),
        DuplicatesProgress {
            phase: DuplicatePhase::Hashing,
            files: 4,
            bytes: 2 * 64 * 1024 + 2 * 70 * 1024,
            total: 4,
            groups: 1,
        }
    );
}

#[test]
fn duplicates_progress_stays_throttled() {
    let reports = AtomicU64::new(0);
    let report = |_| {
        reports.fetch_add(1, Ordering::Relaxed);
    };
    let log = Log::new(&report, &NO_STOP);
    for _ in 0..1000 {
        log.count(DuplicatePhase::Listing, 1);
    }
    assert!(reports.into_inner() < 5);
}

#[test]
fn duplicates_skip_empty_files() {
    let dir = fixture("empty");
    fs::write(dir.join("a"), "").unwrap();
    fs::write(dir.join("b"), "").unwrap();

    let found = find(&dir, 0);
    fs::remove_dir_all(&dir).unwrap();

    assert!(found.groups.is_empty());
    assert!(found.hard_links.is_empty());
}

#[cfg(unix)]
#[test]
fn duplicates_never_follow_symlinks() {
    let dir = fixture("links");
    fs::create_dir_all(dir.join("real")).unwrap();
    fs::write(dir.join("real/a"), "content").unwrap();
    symlink(dir.join("real/a"), dir.join("file-link")).unwrap();
    symlink(dir.join("real"), dir.join("dir-link")).unwrap();

    let found = find(&dir, 1);
    fs::remove_dir_all(&dir).unwrap();

    assert!(found.groups.is_empty(), "{found:?}");
}

#[test]
fn duplicates_large_files_differ_after_the_partial_hash() {
    let dir = fixture("large");
    let len = 4 * BUFFER + 1;
    let sparse = |name: &str, last: u8| {
        let file = fs::File::create(dir.join(name)).unwrap();
        file.set_len(len - 1).unwrap();
        drop(file);
        let mut file = fs::OpenOptions::new()
            .append(true)
            .open(dir.join(name))
            .unwrap();
        std::io::Write::write_all(&mut file, &[last]).unwrap();
    };
    sparse("a", 1);
    sparse("b", 2);
    sparse("c", 1);

    let found = find(&dir, 1);
    fs::remove_dir_all(&dir).unwrap();

    assert_eq!(found.groups.len(), 1, "{found:?}");
    assert_eq!(paths(&found.groups[0]), [dir.join("a"), dir.join("c")]);
    assert_eq!(found.groups[0].len, len);
}

#[test]
fn hard_links_are_reported_apart() {
    let dir = fixture("hard");
    fs::write(dir.join("a"), "linked").unwrap();
    fs::hard_link(dir.join("a"), dir.join("a2")).unwrap();
    fs::write(dir.join("b"), "linked").unwrap();
    fs::write(dir.join("c"), "only links").unwrap();
    fs::hard_link(dir.join("c"), dir.join("c2")).unwrap();

    let found = find(&dir, 1);
    fs::remove_dir_all(&dir).unwrap();

    assert_eq!(found.groups.len(), 1, "{found:?}");
    assert_eq!(paths(&found.groups[0]), [dir.join("a"), dir.join("b")]);
    let sets: Vec<Vec<PathBuf>> = found.hard_links.iter().map(|s| s.paths.clone()).collect();
    assert_eq!(
        sets,
        [
            vec![dir.join("c"), dir.join("c2")],
            vec![dir.join("a"), dir.join("a2")],
        ]
    );
}

#[cfg(unix)]
#[test]
fn unreadable_files_are_listed_with_a_reason() {
    use std::os::unix::fs::MetadataExt;
    let dir = fixture("unreadable");
    fs::write(dir.join("a"), "content").unwrap();
    fs::write(dir.join("b"), "content").unwrap();
    fs::write(dir.join("closed"), "content").unwrap();
    // Root reads every file, so the denial below cannot happen.
    if fs::metadata(&dir).unwrap().uid() == 0 {
        fs::remove_dir_all(&dir).unwrap();
        return;
    }
    fs::set_permissions(dir.join("closed"), fs::Permissions::from_mode(0o000)).unwrap();

    let found = find(&dir, 1);
    fs::remove_dir_all(&dir).unwrap();

    assert_eq!(paths(&found.groups[0]), [dir.join("a"), dir.join("b")]);
    assert_eq!(
        found.unreadable,
        [Unreadable {
            path: dir.join("closed").display().to_string(),
            operation: ReadOp::Read,
            reason: crate::UnreadableReason::Denied,
        }]
    );
    assert_eq!(found.errors, 1);
}

#[cfg(unix)]
#[test]
fn changed_files_are_dropped_and_refused() {
    let dir = fixture("changed");
    for name in ["a", "b", "c"] {
        fs::write(dir.join(name), "content").unwrap();
    }
    let log = Log::new(&|_| {}, &NO_STOP);
    let files = list(
        std::slice::from_ref(&dir),
        &Mounts::none(),
        1,
        &Config::default(),
        &log,
    )
    .unwrap();
    let changed = files
        .iter()
        .find(|f| f.path.ends_with("c"))
        .unwrap()
        .clone();
    // The same size, a new modification time.
    fs::write(dir.join("c"), "CONTENT").unwrap();
    fs::File::options()
        .write(true)
        .open(dir.join("c"))
        .unwrap()
        .set_modified(SystemTime::UNIX_EPOCH)
        .unwrap();

    let (groups, _) = group(files, &log, None).unwrap();
    let refused = verify_duplicate(&changed);
    let kept = verify_duplicate(&groups[0].files[0]);
    fs::remove_dir_all(&dir).unwrap();

    assert_eq!(paths(&groups[0]), [dir.join("a"), dir.join("b")]);
    assert_eq!(log.changed.into_inner(), 1);
    assert!(matches!(refused, Err(Error::Changed(p)) if p == dir.join("c")));
    assert!(kept.is_ok());
}

fn reference_flags(group: &DuplicateGroup) -> Vec<(PathBuf, bool)> {
    group
        .files
        .iter()
        .map(|f| (f.path.clone(), f.reference))
        .collect()
}

#[test]
fn duplicates_reference_marks_the_copies_under_a_reference_folder() {
    let dir = fixture("reference");
    fs::create_dir_all(dir.join("scan")).unwrap();
    fs::create_dir_all(dir.join("ref/sub")).unwrap();
    fs::write(dir.join("scan/a"), "same content").unwrap();
    fs::write(dir.join("scan/near"), "same contenT").unwrap();
    fs::write(dir.join("ref/b"), "same content").unwrap();
    fs::hard_link(dir.join("ref/b"), dir.join("ref/b2")).unwrap();
    fs::write(dir.join("ref/sub/c"), "same content").unwrap();

    let found = find_all(
        &[dir.join("scan")],
        &[dir.join("ref")],
        1,
        &Config::default(),
        &|_| {},
    )
    .unwrap();
    fs::remove_dir_all(&dir).unwrap();

    assert_eq!(found.groups.len(), 1, "{found:?}");
    assert_eq!(
        reference_flags(&found.groups[0]),
        [
            (dir.join("ref/b"), true),
            (dir.join("ref/sub/c"), true),
            (dir.join("scan/a"), false),
        ]
    );
    assert_eq!(
        found.hard_links[0].paths,
        [dir.join("ref/b"), dir.join("ref/b2")]
    );
    assert_eq!(found.roots, [dir.join("scan").display().to_string()]);
    assert_eq!(found.references, [dir.join("ref").display().to_string()]);
}

#[test]
fn duplicates_reference_overlapping_a_root_is_read_once() {
    let dir = fixture("reference-overlap");
    fs::create_dir_all(dir.join("ref")).unwrap();
    fs::write(dir.join("a"), "same content").unwrap();
    fs::write(dir.join("ref/b"), "same content").unwrap();

    let inside = find_all(
        std::slice::from_ref(&dir),
        &[dir.join("ref")],
        1,
        &Config::default(),
        &|_| {},
    )
    .unwrap();
    let around = find_all(
        &[dir.join("ref")],
        std::slice::from_ref(&dir),
        1,
        &Config::default(),
        &|_| {},
    )
    .unwrap();
    fs::remove_dir_all(&dir).unwrap();

    assert_eq!(
        reference_flags(&inside.groups[0]),
        [(dir.join("a"), false), (dir.join("ref/b"), true)]
    );
    assert_eq!(
        reference_flags(&around.groups[0]),
        [(dir.join("a"), true), (dir.join("ref/b"), true)]
    );
}

#[test]
fn duplicates_reference_link_stands_for_its_inode() {
    let dir = fixture("reference-link");
    fs::create_dir_all(dir.join("ref")).unwrap();
    fs::create_dir_all(dir.join("archive")).unwrap();
    fs::write(dir.join("ref/b"), "same content").unwrap();
    fs::hard_link(dir.join("ref/b"), dir.join("archive/a")).unwrap();
    fs::write(dir.join("archive/c"), "same content").unwrap();

    let found = find_all(
        &[dir.join("archive")],
        &[dir.join("ref")],
        1,
        &Config::default(),
        &|_| {},
    )
    .unwrap();
    fs::remove_dir_all(&dir).unwrap();

    // The scan link `archive/a` comes first by path, but the reference link stands.
    assert_eq!(
        reference_flags(&found.groups[0]),
        [(dir.join("archive/c"), false), (dir.join("ref/b"), true)]
    );
    assert_eq!(
        found.hard_links[0].paths,
        [dir.join("archive/a"), dir.join("ref/b")]
    );
}

/// A find of `dir` from all sizes, with `cache` and `stop`, and its reports.
fn find_with(
    dir: &Path,
    cache: &mut HashCache,
    stop: &AtomicBool,
    on_report: impl Fn(&DuplicatesProgress) + Sync,
) -> (Option<Duplicates>, Vec<DuplicatesProgress>) {
    let reports = Mutex::new(Vec::new());
    let found = find_duplicates(
        &[dir.to_path_buf()],
        &[],
        1,
        &Config::default(),
        &|p| {
            on_report(&p);
            reports.lock().unwrap().push(p);
        },
        Some(cache),
        stop,
    )
    .unwrap();
    (found, reports.into_inner().unwrap())
}

#[test]
fn duplicates_pause_resumes_from_the_same_point() {
    let dir = fixture("pause");
    let content = vec![7; 70 * 1024];
    for name in ["a", "b", "c"] {
        fs::write(dir.join(name), &content).unwrap();
    }
    let mut cache = HashCache::default();
    let stop = AtomicBool::new(false);

    // The report after the three head reads, when the three full reads are known.
    let (paused, _) = find_with(&dir, &mut cache, &stop, |p| {
        if p.phase == DuplicatePhase::Hashing && (p.files, p.total) == (3, 6) {
            stop.store(true, Ordering::Relaxed);
        }
    });
    let heads: Vec<bool> = cache.0.values().map(|h| h.full.is_none()).collect();
    let (resumed, reports) = find_with(&dir, &mut cache, &AtomicBool::new(false), |_| {});
    fs::remove_dir_all(&dir).unwrap();

    assert!(paused.is_none());
    assert_eq!(heads, [true; 3], "only the heads are read before the pause");
    assert_eq!(resumed.unwrap().groups[0].files.len(), 3);
    // The resume reads the three files in full and never their heads again.
    assert_eq!(
        *reports.last().unwrap(),
        DuplicatesProgress {
            phase: DuplicatePhase::Hashing,
            files: 6,
            bytes: 3 * 70 * 1024,
            total: 6,
            groups: 1,
        }
    );
}

/// Finds `a`, `b` ("same content"), and `c` ("same contenT") with a cache, lets `change` change
/// the folder, and finds again with that cache. Returns the second result and the bytes it read.
fn found_after(name: &str, change: fn(&Path)) -> (Duplicates, u64) {
    let dir = fixture(name);
    fs::write(dir.join("a"), "same content").unwrap();
    fs::write(dir.join("b"), "same content").unwrap();
    fs::write(dir.join("c"), "same contenT").unwrap();
    let mut cache = HashCache::default();
    let (first, _) = find_with(&dir, &mut cache, &NO_STOP, |_| {});
    // Linux takes ctime from a clock that moves in steps of 1 to 10 ms. Without the wait, a
    // change in the same step as the first find keeps the ctime that the cache holds.
    std::thread::sleep(std::time::Duration::from_millis(20));
    change(&dir);

    let (second, reports) = find_with(&dir, &mut cache, &NO_STOP, |_| {});
    fs::remove_dir_all(&dir).unwrap();

    assert_eq!(
        paths(&first.unwrap().groups[0]),
        [dir.join("a"), dir.join("b")]
    );
    (second.unwrap(), reports.last().unwrap().bytes)
}

fn set_mtime(path: &Path, modified: SystemTime) {
    fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(modified)
        .unwrap();
}

/// Runs `write` on the file at `path`, then gives it back its modification time.
fn keep_mtime(path: &Path, write: impl FnOnce(&Path)) {
    let modified = fs::metadata(path).unwrap().modified().unwrap();
    write(path);
    set_mtime(path, modified);
}

#[test]
fn duplicates_pause_reads_a_file_whose_mtime_changed() {
    let (found, read) = found_after("pause-mtime", |dir| {
        set_mtime(
            &dir.join("c"),
            UNIX_EPOCH + std::time::Duration::from_secs(1000),
        );
    });

    assert_eq!(found.groups.len(), 1, "{found:?}");
    assert_eq!(read, 12, "only `c` is read again");
}

#[test]
fn duplicates_pause_reads_a_file_written_in_place_with_its_old_mtime() {
    let (found, read) = found_after("pause-in-place", |dir| {
        keep_mtime(&dir.join("c"), |c| {
            let mut file = fs::File::options().write(true).open(c).unwrap();
            std::io::Write::write_all(&mut file, b"same content").unwrap();
        });
    });

    assert_eq!(found.groups[0].files.len(), 3, "{found:?}");
    assert_eq!(read, 12, "only `c` is read again");
}

#[test]
fn duplicates_pause_reads_a_file_whose_size_changed_with_its_old_mtime() {
    let (found, read) = found_after("pause-size", |dir| {
        keep_mtime(&dir.join("c"), |c| fs::write(c, "same content!").unwrap());
        fs::write(dir.join("d"), "same content!").unwrap();
    });

    let group = found.groups.iter().find(|g| g.len == 13).unwrap();
    assert_eq!(group.files.len(), 2, "{found:?}");
    assert_eq!(read, 26, "`c` and the new `d` are read");
}

#[test]
fn duplicates_pause_reads_a_file_replaced_with_the_same_size_and_mtime() {
    let (found, read) = found_after("pause-inode", |dir| {
        let modified = fs::metadata(dir.join("c")).unwrap().modified().unwrap();
        fs::write(dir.join("new"), "same content").unwrap();
        set_mtime(&dir.join("new"), modified);
        fs::rename(dir.join("new"), dir.join("c")).unwrap();
    });

    assert_eq!(found.groups[0].files.len(), 3, "{found:?}");
    assert_eq!(read, 12, "only `c` is read again");
}

#[test]
fn duplicates_skip_a_mount_point_folder() {
    let dir = fixture("mount-point");
    fs::create_dir_all(dir.join("bind")).unwrap();
    fs::write(dir.join("own.bin"), "same content").unwrap();
    fs::write(dir.join("bind/on-mount.bin"), "same content").unwrap();
    let mounts = Mounts(vec![PathBuf::from("/"), dir.join("bind")]);
    let log = Log::new(&|_| {}, &NO_STOP);

    let files = list(
        std::slice::from_ref(&dir),
        &mounts,
        1,
        &Config::default(),
        &log,
    )
    .unwrap();
    fs::remove_dir_all(&dir).unwrap();

    let paths: Vec<PathBuf> = files.into_iter().map(|f| f.path).collect();
    assert_eq!(paths, [dir.join("own.bin")]);
}
