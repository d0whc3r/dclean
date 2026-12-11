//! The Explorer move to the Trash against real mounts (issue #136): it refuses an entry that is a
//! mount point or holds one, with the reason text of a cleanup. `make test-mounts` runs this test
//! on Linux in an unprivileged user and mount namespace, after `scripts/test-mounts.sh` builds the
//! folder of `crates/core/tests/real_mounts.rs` in `DCLEAN_MOUNT_TEST_DIR`.
#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use dclean_app::{App, Job, JobAction, JobRequest, JobState};
use dclean_core::Config;

const MOUNTS: [&str; 2] = ["tmpfs", "bind"];
const ON_MOUNT: &str = "on-mount.bin";

/// The folder that the script built. The test is ignored by default, so a run without the folder
/// is a mistake and fails.
fn folder() -> PathBuf {
    let dir = std::env::var_os("DCLEAN_MOUNT_TEST_DIR")
        .expect("DCLEAN_MOUNT_TEST_DIR is not set: run this test with `make test-mounts`");
    PathBuf::from(dir)
}

/// The entry job on `path`, after it ends.
fn entry(app: &App, path: &Path) -> Job {
    let started = app.start_jobs(vec![JobRequest {
        path: path.display().to_string(),
        action: JobAction::Entry,
    }]);
    app.wait_jobs(&[started[0].id], |_| {}).remove(0)
}

/// The refusal of a cleanup for `path` and one of the mount points `mounts`.
fn is_mount_refusal(job: &Job, path: &Path, mounts: &[PathBuf]) -> bool {
    job.state == JobState::Failed
        && mounts.iter().any(|mount| {
            let reason = dclean_core::Error::Mounted {
                path: path.to_path_buf(),
                mount: mount.clone(),
            };
            job.error.as_deref() == Some(reason.to_string().as_str())
        })
}

#[test]
#[ignore = "needs the mounts of `make test-mounts`"]
fn explorer_refuses_a_real_mount() {
    let dir = folder();
    let modules = dir.join("app/node_modules");
    let mut config = Config::default();
    config.scan.roots = vec![dir.display().to_string()];
    let config_dir = dir.parent().unwrap().join("config");
    let app = App::new(config, config_dir, Arc::new(|_| {}));
    app.list_folder(dir.join("app").to_str().unwrap()).unwrap();
    app.list_folder(modules.to_str().unwrap()).unwrap();
    let nested: Vec<PathBuf> = MOUNTS.iter().map(|m| modules.join(m)).collect();

    let holder = entry(&app, &modules);
    let points: Vec<Job> = nested.iter().map(|m| entry(&app, m)).collect();

    assert!(is_mount_refusal(&holder, &modules, &nested), "{holder:?}");
    for (job, mount) in points.iter().zip(&nested) {
        assert!(
            is_mount_refusal(job, mount, std::slice::from_ref(mount)),
            "{job:?}"
        );
    }
    assert!(modules.join("own.bin").is_file());
    for mount in &nested {
        assert!(mount.join(ON_MOUNT).is_file(), "{}", mount.display());
    }
}

/// The Explorer listing does not walk into the bind mount (issue #138): the `bind` child keeps
/// its own size, and the size of `node_modules` leaves out the bytes of the bind mount.
#[test]
#[ignore = "needs the mounts of `make test-mounts`"]
fn list_folder_skips_a_same_filesystem_bind_mount() {
    let dir = folder();
    let app = App::new(
        Config::default(),
        dir.parent().unwrap().join("config"),
        Arc::new(|_| {}),
    );
    let size_of = |folder: &Path, child: &str| {
        app.list_folder(folder.to_str().unwrap())
            .unwrap()
            .into_iter()
            .find(|e| e.name == child)
            .unwrap()
            .size
    };

    let bind = size_of(&dir.join("app/node_modules"), "bind");
    let modules = size_of(&dir.join("app"), "node_modules");

    // Each file on a mount is 1 MiB; own.bin is 4 KiB.
    assert!(bind < 1024 * 1024, "{bind}");
    assert!(modules < 1024 * 1024, "{modules}");
}
