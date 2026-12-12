//! The scan cache: the tree of the last finished scan of each root, in the scan export format
//! (docs/api.md, Scan cache). The next scan of that root shows it at once, read-only, until the
//! scan ends.

use std::fs::File;
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};

use dclean_core::{Tree, xdg_home};
use sha2::{Digest, Sha256};

use crate::scan_file::{self, MAX_EXPORT_BYTES, write_private};

/// The most entries of a tree that the scan cache keeps and loads.
// ponytail: a scan of a cached root holds two trees, the cached one and the new one, so its peak
// memory is twice the tree; the cap keeps that peak small. Reuse the fresh subtrees of the cached
// tree (issue #115) if a larger cap must stay at one tree.
pub(crate) const MAX_NODES: usize = 2_000_000;

/// `$XDG_CACHE_HOME/dclean/scans`, or `~/.cache/dclean/scans`, as `config_dir` resolves the
/// config folder.
pub fn scan_cache_dir() -> PathBuf {
    xdg_home("XDG_CACHE_HOME", ".cache").join("dclean/scans")
}

/// The cache file of `root` in `dir`: the SHA-256 of the root path, in hex.
pub(crate) fn file(dir: &Path, root: &Path) -> PathBuf {
    let hash: String = Sha256::digest(root.as_os_str().as_encoded_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    dir.join(format!("{hash}.json"))
}

/// True when a tree of `nodes` entries is above the cap: the scan cache neither keeps nor loads it.
pub(crate) fn over_cap(nodes: usize) -> bool {
    nodes > MAX_NODES
}

/// The tree and the scan time in `file`, the cache file of `root`; `None` when there is no file.
/// The error is the log line of a file that is not a regular file, cannot be read, is malformed,
/// is above the cap, or holds the scan of another root.
pub(crate) fn load(file: &Path, root: &Path) -> Result<Option<(Tree, String)>, String> {
    let why = |e: &dyn std::fmt::Display| format!("the scan cache {}: {e}", file.display());
    match std::fs::symlink_metadata(file) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(why(&e)),
        Ok(meta) if !meta.is_file() => return Err(why(&"it is not a regular file")),
        Ok(_) => {}
    }
    let mut text = String::new();
    // One byte over the limit, so `read` refuses a larger file without reading all of it.
    File::open(file)
        .and_then(|f| {
            f.take(MAX_EXPORT_BYTES as u64 + 1)
                .read_to_string(&mut text)
        })
        .map_err(|e| why(&e))?;
    let (tree, scanned_at) =
        scan_file::read::<MAX_NODES>(&text, MAX_EXPORT_BYTES).map_err(|e| why(&e.message))?;
    if tree.root != root {
        return Err(why(&format!(
            "it holds the scan of {}",
            tree.root.display()
        )));
    }
    Ok(Some((tree, scanned_at)))
}

/// Writes `text` to `file` with mode 0600, or removes `file` when `text` is `None`, for a tree
/// above the cap. The error is the log line of a failure.
pub(crate) fn store(file: &Path, text: Option<&str>) -> Result<(), String> {
    let why = |e: std::io::Error| format!("cannot write the scan cache {}: {e}", file.display());
    let Some(text) = text else {
        return match std::fs::remove_file(file) {
            Err(e) if e.kind() != ErrorKind::NotFound => Err(why(e)),
            _ => Ok(()),
        };
    };
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(why)?;
    }
    write_private(file, text.as_bytes()).map_err(why)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex, mpsc};
    use std::time::Duration;

    use dclean_core::{Config, Measure, Method, Mounts};

    use super::*;
    use crate::{App, Event, ImportedScan, JobAction, JobRequest, ScanOutcome};

    /// A project with a `node_modules` artifact in `dir/root`, and an app that keeps its scans in
    /// `dir/cache` and sends every event to the receiver.
    fn setup(name: &str) -> (PathBuf, PathBuf, App, mpsc::Receiver<Event>) {
        let dir = dunce::canonicalize(std::env::temp_dir())
            .unwrap()
            .join(format!("dclean-scan-cache-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let root = dir.join("root");
        std::fs::create_dir_all(root.join("web/node_modules/dep")).unwrap();
        std::fs::write(root.join("web/package.json"), "{}").unwrap();
        std::fs::write(root.join("web/node_modules/dep/a.js"), vec![1u8; 8192]).unwrap();
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        let emit = Arc::new(move |e: Event| {
            let _ = tx.lock().unwrap().send(e);
        });
        // Keeps the real caches in the home folder out of the scan.
        let config = Config {
            protected: vec!["~".into()],
            ..Config::default()
        };
        let app = crate::test_app(config, dir.join("config"), emit);
        app.cache_scans_in(dir.join("cache"));
        (dir, root, app, rx)
    }

    fn cached(dir: &Path, root: &Path) -> Result<Option<(Tree, String)>, String> {
        load(&file(&dir.join("cache"), root), root)
    }

    fn scan(app: &App, root: &Path) {
        app.scan(Some(root.display().to_string())).unwrap();
    }

    fn names(tree: &Tree) -> Vec<&str> {
        (0..tree.nodes.len() as u32).map(|i| tree.name(i)).collect()
    }

    #[test]
    fn scan_cache_shows_the_last_tree_before_the_scan_reads() {
        let (dir, root, app, rx) = setup("shows");
        scan(&app, &root);
        let first = app.get_state().summary.unwrap().total_bytes;
        let (_, scanned_at) = cached(&dir, &root).unwrap().unwrap();
        std::fs::write(root.join("new.bin"), vec![1u8; 64 * 1024]).unwrap();
        while rx.try_recv().is_ok() {}

        scan(&app, &root);
        let events: Vec<Event> = rx.try_iter().collect();
        let after = app.get_state();
        std::fs::remove_dir_all(&dir).unwrap();

        let Some(Event::StateUpdated(shown)) = events.first() else {
            panic!("the first event is not the cached tree: {events:?}");
        };
        assert!(shown.scanning);
        assert_eq!(
            shown.imported,
            Some(ImportedScan {
                root: root.display().to_string(),
                scanned_at,
                cached: true,
            })
        );
        assert_eq!(shown.summary.as_ref().unwrap().total_bytes, first);
        assert_eq!(after.imported, None);
        assert!(after.summary.unwrap().total_bytes > first);
    }

    #[test]
    fn scan_cache_skips_a_tree_above_the_cap() {
        let (dir, root, app, _rx) = setup("cap");
        scan(&app, &root);
        let file = file(&dir.join("cache"), &root);
        let written = file.exists();
        // A tree above the cap stores `None`: the old file goes, and no new one comes.
        let stored = store(&file, None);
        let left = file.exists();
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(!over_cap(MAX_NODES));
        assert!(over_cap(MAX_NODES + 1));
        assert!(written);
        assert_eq!(stored, Ok(()));
        assert!(!left);
    }

    #[cfg(unix)]
    #[test]
    fn scan_cache_refuses_a_symlink() {
        let (dir, root, app, _rx) = setup("symlink");
        scan(&app, &root);
        let file = file(&dir.join("cache"), &root);
        let target = dir.join("elsewhere.json");
        std::fs::rename(&file, &target).unwrap();
        std::os::unix::fs::symlink(&target, &file).unwrap();
        let loaded = cached(&dir, &root);
        std::fs::remove_dir_all(&dir).unwrap();

        let error = loaded.unwrap_err();
        assert!(error.contains("not a regular file"), "{error}");
    }

    #[test]
    fn scan_cache_ignores_a_malformed_file_with_a_log() {
        let (dir, root, app, rx) = setup("malformed");
        let file = file(&dir.join("cache"), &root);
        let missing = cached(&dir, &root);
        std::fs::create_dir_all(dir.join("cache")).unwrap();
        std::fs::write(&file, "{not json").unwrap();
        let malformed = cached(&dir, &root);
        let state = app.scan(Some(root.display().to_string()));
        let events: Vec<Event> = rx.try_iter().collect();
        let rewritten = cached(&dir, &root);
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(matches!(missing, Ok(None)), "a missing file is no error");
        let error = malformed.unwrap_err();
        assert!(
            error.contains(&file.display().to_string())
                && error.contains("not a dclean scan export"),
            "{error}"
        );
        assert_eq!(state.unwrap().outcome, Some(ScanOutcome::Finished));
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::StateUpdated(s) if s.imported.is_some())),
            "{events:?}"
        );
        assert!(
            rewritten.unwrap().is_some(),
            "the finished scan writes it again"
        );
    }

    #[test]
    fn scan_cache_gives_no_candidates() {
        let (dir, root, app, rx) = setup("candidates");
        scan(&app, &root);
        let artifact = root.join("web/node_modules").display().to_string();
        // The scan waits in its measure until it is cancelled.
        app.lock().measure = Arc::new(|_: &Path, _: &Mounts, cancel: &AtomicBool| {
            while !cancel.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(5));
            }
            Measure::default()
        });
        while rx.try_recv().is_ok() {}
        app.start_scan(Some(root.display().to_string())).unwrap();
        loop {
            match rx.recv_timeout(Duration::from_secs(10)).unwrap() {
                Event::StateUpdated(s) if s.imported.is_some() => break,
                _ => {}
            }
        }
        let web = app
            .list_children(0)
            .unwrap()
            .into_iter()
            .find(|e| e.name == "web")
            .unwrap();
        let cleaned = app.clean(std::slice::from_ref(&artifact), Method::Trash);
        // The cached tree lists the folder, but no entry job can act on what it lists.
        app.list_children(web.node).unwrap();
        let entry = app
            .start_jobs(vec![JobRequest {
                path: artifact.clone(),
                action: JobAction::Entry,
            }])
            .remove(0);
        app.cancel_scan();
        let ended = loop {
            if let Event::ScanEnded(s) = rx.recv_timeout(Duration::from_secs(10)).unwrap() {
                break s;
            }
        };
        let candidates = app.list_candidates().unwrap();
        let children = app.list_children(0);
        let kept = Path::new(&artifact).exists();
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!(web.cleanable_bytes, 0, "the cached tree marks no candidate");
        assert!(!cleaned[0].ok, "{cleaned:?}");
        let refusal = entry.error.unwrap_or_default();
        assert!(
            refusal.contains("not an entry that the Explorer listed"),
            "{refusal}"
        );
        assert!(kept);
        assert_eq!(ended.outcome, Some(ScanOutcome::Cancelled));
        assert_eq!((ended.summary, ended.imported), (None, None));
        assert!(candidates.is_empty());
        assert!(children.is_err(), "a cancelled scan keeps no cached tree");
    }

    #[test]
    fn scan_cache_is_written_again_after_a_clean() {
        let (dir, root, app, _rx) = setup("clean");
        std::fs::create_dir_all(root.join("web/build")).unwrap();
        std::fs::write(root.join("web/build/x.bin"), vec![1u8; 8192]).unwrap();
        scan(&app, &root);
        let (before, _) = cached(&dir, &root).unwrap().unwrap();
        let run = |path: PathBuf, action| {
            let jobs = app.start_jobs(vec![JobRequest {
                path: path.display().to_string(),
                action,
            }]);
            app.wait_jobs(&[jobs[0].id], |_| {}).remove(0)
        };
        let deleted = run(root.join("web/node_modules"), JobAction::Delete);
        let (after_delete, _) = cached(&dir, &root).unwrap().unwrap();
        let web = app
            .entry_at(&root.join("web").display().to_string())
            .unwrap();
        app.list_children(web.node).unwrap();
        let trashed = run(root.join("web/build"), JobAction::Entry);
        let (after_entry, _) = cached(&dir, &root).unwrap().unwrap();
        let total = app.get_state().summary.unwrap().total_bytes;
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!((deleted.error, trashed.error), (None, None));
        assert!(names(&before).contains(&"node_modules"));
        assert!(names(&before).contains(&"build"));
        assert!(!names(&after_delete).contains(&"node_modules"));
        assert!(names(&after_delete).contains(&"build"));
        assert_eq!(
            names(&after_entry),
            [root.to_str().unwrap(), "web", "package.json"]
        );
        assert_eq!(after_entry.nodes[0].size, total);
        assert!(total < before.nodes[0].size);
    }
}
