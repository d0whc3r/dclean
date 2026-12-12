//! The mount-point rules against real mounts: the scan does not cross a mount, and the mount check
//! of the clean (issue #106) refuses a candidate that holds one. The device check of the delete
//! (issue #105) has its unit test `delete_stops_at_another_device_and_names_the_child` in
//! `src/trash.rs`. `make test-mounts` runs these tests on Linux in an
//! unprivileged user and mount namespace, after `scripts/test-mounts.sh` builds this folder in
//! `DCLEAN_MOUNT_TEST_DIR`:
//!
//! ```text
//! app/package.json
//! app/node_modules/own.bin       on the filesystem of the folder
//! app/node_modules/tmpfs/        a tmpfs mount, which holds on-mount.bin
//! app/node_modules/bind/         a bind mount of ../other/data, a folder outside the scan on the
//!                                filesystem of the folder, which holds on-mount.bin
//! ```
#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};

use std::sync::atomic::AtomicBool;

use dclean_core::{
    Candidate, Config, Error, Method, Mounts, all_rules, clean, find_duplicates, measure,
    project_candidates, scan,
};

const MOUNTS: [&str; 2] = ["tmpfs", "bind"];
const ON_MOUNT: &str = "on-mount.bin";

/// The folder that the script built. The tests are ignored by default, so a run without the
/// folder is a mistake and fails.
fn folder() -> PathBuf {
    let dir = std::env::var_os("DCLEAN_MOUNT_TEST_DIR")
        .expect("DCLEAN_MOUNT_TEST_DIR is not set: run these tests with `make test-mounts`");
    PathBuf::from(dir)
}

/// The candidate `app/node_modules` of the built-in rule "node", found by a scan of `dir`.
fn node_modules(dir: &Path) -> Candidate {
    let rules = all_rules(Path::new("/nonexistent"), &Default::default()).unwrap();
    let tree = scan(dir).unwrap();
    project_candidates(&tree, &rules, &Config::default())
        .into_iter()
        .find(|c| c.path.ends_with("app/node_modules"))
        .expect("the scan finds app/node_modules")
}

/// Cleans the candidate that holds the mounts with `method`, and checks that the clean is refused
/// with the first nested mount and that every file stays.
fn assert_refused(method: Method) {
    let dir = folder();
    let candidate = node_modules(&dir);
    let mounts = Mounts::read().unwrap();

    let result = clean(&candidate, method, &mounts);

    let nested: Vec<PathBuf> = MOUNTS.iter().map(|m| candidate.path.join(m)).collect();
    assert!(
        matches!(&result, Err(Error::Mounted { mount, .. }) if nested.contains(mount)),
        "{result:?}"
    );
    assert!(candidate.path.join("own.bin").is_file());
    for mount in &nested {
        assert!(mount.join(ON_MOUNT).is_file(), "{}", mount.display());
    }
}

#[test]
#[ignore = "needs the mounts of `make test-mounts`"]
fn scan_stops_at_a_real_mount() {
    let dir = folder();

    let tree = scan(&dir).unwrap();

    let names: Vec<&str> = (0..tree.nodes.len() as u32).map(|i| tree.name(i)).collect();
    assert!(names.contains(&"own.bin"), "{names:?}");
    assert!(!names.contains(&ON_MOUNT), "{names:?}");
    // Each file on a mount is 1 MiB; the files of the folder itself are much smaller.
    assert!(tree.nodes[0].size < 1024 * 1024, "{}", tree.nodes[0].size);
}

/// A bind mount keeps the device of its source, so only the mount table shows it (issue #132).
#[test]
#[ignore = "needs the mounts of `make test-mounts`"]
fn scan_skips_a_same_filesystem_bind_mount() {
    use std::os::unix::fs::MetadataExt;
    let dir = folder();
    let dev = |p: &Path| std::fs::metadata(p).unwrap().dev();
    assert_eq!(dev(&dir.join("app/node_modules/bind")), dev(&dir));

    let tree = scan(&dir).unwrap();

    let names: Vec<&str> = (0..tree.nodes.len() as u32).map(|i| tree.name(i)).collect();
    assert!(!names.contains(&"bind"), "{names:?}");
}

/// The size walk of a candidate does not enter the bind mount (issue #138).
#[test]
#[ignore = "needs the mounts of `make test-mounts`"]
fn walk_skips_a_same_filesystem_bind_mount() {
    let dir = folder();

    let m = measure(&dir.join("app/node_modules"));

    // Each file on a mount is 1 MiB; own.bin is 4 KiB.
    assert!(m.logical_bytes < 1024 * 1024, "{m:?}");
}

/// The duplicate listing does not enter the bind mount (issue #138). Its source is a root too: a
/// listing through the bind path would report the two paths of one inode as hard links.
#[test]
#[ignore = "needs the mounts of `make test-mounts`"]
fn duplicates_skip_a_same_filesystem_bind_mount() {
    let dir = folder();
    let source = dir.parent().unwrap().join("other/data");
    let roots = [dir.join("app/node_modules"), source];

    let found = find_duplicates(
        &roots,
        &[],
        1,
        &Config::default(),
        &|_| {},
        None,
        &AtomicBool::new(false),
    )
    .unwrap()
    .unwrap();

    let bind = dir.join("app/node_modules/bind");
    let paths: Vec<&PathBuf> = found
        .groups
        .iter()
        .flat_map(|g| g.files.iter().map(|f| &f.path))
        .chain(found.hard_links.iter().flat_map(|h| &h.paths))
        .collect();
    assert!(paths.iter().all(|p| !p.starts_with(&bind)), "{paths:?}");
}

/// The refusal comes before the move, so the test needs no Trash folder that works.
#[test]
#[ignore = "needs the mounts of `make test-mounts`"]
fn trash_refuses_a_real_mount() {
    assert_refused(Method::Trash);
}

#[test]
#[ignore = "needs the mounts of `make test-mounts`"]
fn delete_refuses_a_real_mount() {
    assert_refused(Method::Delete);
}
