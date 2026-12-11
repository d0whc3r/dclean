//! The Explorer outside the last scan: `list_folder` reads one folder from disk with the size of
//! each child, and a [`crate::JobAction::Entry`] job moves any entry that the Explorer listed to
//! the Trash.

use dclean_core::fsmeta;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use dclean_apps::Roots;
use dclean_core::{Mounts, Safety, deny_reason, expand_home, measure_in, move_to_trash};
use rayon::prelude::*;

use crate::jobs::Outcome;
use crate::{App, AppError, FolderEntry, HistoryMethod, JobState, State, history};

// ponytail: the Explorer remembers the entries of its last listings only; an entry of an older
// listing must be listed again before it can move. Keep one list per folder if users hit it.
const LISTED_MAX: usize = 20_000;

/// An entry that `list_folder` or `list_children` showed, with its `dev` and `ino` then.
pub(crate) struct Listed {
    path: PathBuf,
    dev: u64,
    ino: u64,
}

impl State {
    /// Remembers the children of `folder` as listed now, in place of an older listing of it.
    pub(crate) fn remember_listing(&mut self, folder: &Path, entries: Vec<Listed>) {
        let folder = canonical(folder);
        self.listed
            .retain(|l| l.path.parent() != Some(folder.as_path()));
        self.listed.extend(entries);
        let extra = self.listed.len().saturating_sub(LISTED_MAX);
        self.listed.drain(..extra);
    }

    /// The real path of the entry at `path` when it can move to the Trash; else why not. An app
    /// bundle of `roots`, a path inside one, and a folder that holds one are refused, because the
    /// apps uninstall also removes the leftovers of an app.
    fn entry_target(&self, path: &Path, roots: &Roots) -> Result<PathBuf, String> {
        let shown = path.display();
        if !path.is_absolute() || path.components().any(|c| c == Component::ParentDir) {
            return Err(format!("{shown} is not an absolute path"));
        }
        let real = real_entry(path);
        if let Some(why) = roots
            .bundle_reason(path)
            .or_else(|| roots.bundle_reason(&real))
        {
            return Err(format!(
                "{shown}: refused: {why}; uninstall it in the Apps tab or `dclean apps`, which also removes its leftovers"
            ));
        }
        let home = expand_home("~");
        if let Some(why) = deny_reason(path, Some(&real), &home) {
            return Err(format!("{shown}: refused: {why}"));
        }
        let home = canonical(&home);
        let root = canonical(&self.root);
        if root.starts_with(&real) {
            return Err(format!("{shown}: refused: it is the scan root or holds it"));
        }
        if !real.starts_with(&home) && !real.starts_with(&root) {
            return Err(format!(
                "{shown} is outside the home folder and the scan root"
            ));
        }
        let Some(listed) = self.listed.iter().find(|l| l.path == real) else {
            return Err(format!(
                "{shown} is not an entry that the Explorer listed: open its folder first"
            ));
        };
        match std::fs::symlink_metadata(&real) {
            Err(_) => Err(format!("{shown} no longer exists")),
            Ok(m) if m.file_type().is_symlink() => {
                Err(format!("{shown} is a symlink; dclean does not follow it"))
            }
            Ok(m) if fsmeta::identity(&real, &m).ok() != Some((listed.dev, listed.ino)) => Err(
                format!("{shown} changed since the Explorer listed it: open its folder again"),
            ),
            Ok(_) => Ok(real),
        }
    }

    /// After `path` left the disk: its node and every finding inside it go.
    fn forget_entry(&mut self, path: &Path, freed_bytes: u64) {
        let node = self.path_node(path);
        self.shrink_tree(node, freed_bytes);
        self.drop_node(node);
        self.found.retain(|c| !c.path.starts_with(path));
        self.caches.retain(|c| !c.path.starts_with(path));
        self.listed.retain(|l| !l.path.starts_with(path));
        self.update_summary();
    }
}

/// `path` with its symlinks resolved, such as `/var` to `/private/var` on macOS; `path` when it
/// cannot resolve.
fn canonical(path: &Path) -> PathBuf {
    dunce::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// `path` with the symlinks of its parent resolved. The entry itself can be a symlink, which
/// must not resolve.
fn real_entry(path: &Path) -> PathBuf {
    match (path.parent(), path.file_name()) {
        (Some(parent), Some(name)) => canonical(parent).join(name),
        _ => path.to_path_buf(),
    }
}

/// The `(dev, ino)` of the children `names` of `folder`, as listed now.
pub(crate) fn listed_children<'a>(
    folder: &Path,
    names: impl Iterator<Item = &'a str>,
) -> Vec<Listed> {
    names
        .filter_map(|name| {
            let path = canonical(folder).join(name);
            let meta = std::fs::symlink_metadata(&path).ok()?;
            let (dev, ino) = fsmeta::identity(&path, &meta).ok()?;
            Some(Listed { path, dev, ino })
        })
        .collect()
}

impl App {
    /// The children of the folder at `path`, read from disk now, largest first. It works for a
    /// folder outside the last scan too. A size is the disk usage of the child: no symlink is
    /// followed, no mount point is crossed, and a hard-linked file counts once. A symlink child
    /// and a mount point keep their own size. A missing path, a symlink, or a file is refused.
    /// Reads the mount table once; a failed read fails the call with its reason.
    pub fn list_folder(&self, path: &str) -> Result<Vec<FolderEntry>, AppError> {
        let dir = expand_home(path);
        if !dir.is_absolute() {
            return Err(AppError::new(format!(
                "{} is not an absolute path",
                dir.display()
            )));
        }
        let meta = std::fs::symlink_metadata(&dir)
            .map_err(|_| AppError::new(format!("{} does not exist", dir.display())))?;
        if meta.file_type().is_symlink() {
            return Err(AppError::new(format!(
                "{} is a symlink; dclean does not follow it",
                dir.display()
            )));
        }
        if !meta.is_dir() {
            return Err(AppError::new(format!("{} is not a folder", dir.display())));
        }
        let mounts = Mounts::read()?;
        let mount_points = mounts.below(&dir)?;
        // `DirEntry::metadata` does not follow symlinks.
        let children: Vec<(PathBuf, std::fs::Metadata)> = std::fs::read_dir(&dir)?
            .filter_map(Result::ok)
            .filter_map(|e| Some((e.path(), e.metadata().ok()?)))
            .collect();
        let mut entries: Vec<FolderEntry> = children
            .par_iter()
            .map(|(child, m)| {
                // A child on another device or in the mount table is a mount point: its own
                // size only.
                let walk = !m.file_type().is_symlink()
                    && fsmeta::dev(m) == fsmeta::dev(&meta)
                    && !mount_points.contains(child);
                let size = if walk {
                    measure_in(child, &mounts, &AtomicBool::new(false)).disk_bytes
                } else {
                    fsmeta::disk_bytes(m)
                };
                FolderEntry {
                    name: child
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                    path: child.display().to_string(),
                    size,
                    is_dir: m.is_dir(),
                }
            })
            .collect();
        entries.sort_by_key(|e| std::cmp::Reverse(e.size));
        let real = canonical(&dir);
        let listed = children
            .into_iter()
            .filter_map(|(path, m)| {
                let (dev, ino) = fsmeta::identity(&path, &m).ok()?;
                Some(Listed {
                    path: real.join(path.file_name().unwrap_or_default()),
                    dev,
                    ino,
                })
            })
            .collect();
        self.lock().remember_listing(&dir, listed);
        Ok(entries)
    }

    /// Why an entry job on `path` fails at once; `None` when it can queue.
    pub(crate) fn entry_refusal(&self, path: &Path) -> Option<String> {
        self.lock().entry_target(path, &self.0.roots).err()
    }

    /// Moves the entry at `path` to the Trash after its checks, and records it in the history
    /// with the rule id `explorer`. `mounts` is the mount table of the job: an entry that is a
    /// mount point or holds one is refused, and a job whose table could not be read moves nothing.
    pub(crate) fn entry_job(&self, path: &str, mounts: &Result<Mounts, AppError>) -> Outcome {
        let requested = expand_home(path);
        let target = mounts
            .as_ref()
            .map_err(|e| e.message.clone())
            .and_then(|mounts| {
                let real = self.lock().entry_target(&requested, &self.0.roots)?;
                // `real` is canonical: `entry_target` refuses a symlink entry.
                mounts
                    .refuse(&requested, &real)
                    .map_err(|e| e.to_string())?;
                Ok(real)
            });
        let path = target.clone().unwrap_or(requested);
        let size = match (&target, mounts) {
            (Ok(_), Ok(mounts)) => {
                let measure = Arc::clone(&self.lock().measure);
                measure(&path, mounts, &AtomicBool::new(false)).disk_bytes
            }
            _ => 0,
        };
        let error = target
            .err()
            .or_else(|| move_to_trash(&path).err().map(|e| e.to_string()));
        let freed_bytes = if error.is_none() { size } else { 0 };
        if error.is_none() {
            self.forget_trash();
            let state = {
                let mut st = self.lock();
                st.forget_entry(&path, freed_bytes);
                st.app_state()
            };
            (self.0.emit)(crate::Event::StateUpdated(state));
        }
        self.history_store().record(&history::Cleanup {
            path: &path,
            method: HistoryMethod::Trash,
            freed_bytes,
            error: error.as_deref(),
            rule_id: "explorer",
            ecosystem: "explorer",
            project: None,
            // No rule vouches for this entry: the user chose it.
            safety: Safety::Dangerous,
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

    use dclean_core::Config;

    use crate::{HistoryFilter, Job, JobAction, JobRequest, test_app};

    use super::*;

    fn fixture(name: &str) -> (PathBuf, App) {
        let dir = std::env::temp_dir().join(format!("dclean-browse-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("root/big/inner")).unwrap();
        fs::write(dir.join("root/big/inner/a.bin"), vec![1u8; 64 * 1024]).unwrap();
        fs::write(dir.join("root/small.txt"), "x").unwrap();
        let mut config = Config::default();
        config.scan.roots = vec![dir.join("root").display().to_string()];
        let app = test_app(config, dir.join("config"), Arc::new(|_| {}));
        (dir, app)
    }

    fn entry(app: &App, path: &Path) -> Job {
        let started = app.start_jobs(vec![JobRequest {
            path: path.display().to_string(),
            action: JobAction::Entry,
        }]);
        app.wait_jobs(&[started[0].id], |_| {}).remove(0)
    }

    fn error(job: &Job) -> &str {
        job.error.as_deref().unwrap_or_default()
    }

    #[test]
    fn list_folder_measures_children() {
        let (dir, app) = fixture("measure");
        let root = dir.join("root");
        let entries = app.list_folder(root.to_str().unwrap()).unwrap();
        fs::remove_dir_all(&dir).unwrap();

        let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["big", "small.txt"]);
        assert!(entries[0].is_dir && !entries[1].is_dir);
        assert!(entries[0].size >= 64 * 1024, "{entries:?}");
        assert_eq!(entries[0].path, root.join("big").display().to_string());
    }

    #[cfg(unix)]
    #[test]
    fn list_folder_refuses_a_symlink() {
        let (dir, app) = fixture("symlink");
        std::os::unix::fs::symlink(dir.join("root/big"), dir.join("root/link")).unwrap();
        let link = app.list_folder(dir.join("root/link").to_str().unwrap());
        let missing = app.list_folder(dir.join("root/none").to_str().unwrap());
        let file = app.list_folder(dir.join("root/small.txt").to_str().unwrap());
        let listed = app.list_folder(dir.join("root").to_str().unwrap()).unwrap();
        fs::remove_dir_all(&dir).unwrap();

        assert!(link.unwrap_err().message.contains("symlink"));
        assert!(missing.unwrap_err().message.contains("does not exist"));
        assert!(file.unwrap_err().message.contains("not a folder"));
        let link = listed.iter().find(|e| e.name == "link").unwrap();
        assert!(!link.is_dir, "a symlink child is not walked: {link:?}");
    }

    #[test]
    fn entry_job_trashes_a_listed_folder() {
        let (dir, app) = fixture("trash");
        let big = dir.join("root/big");
        app.list_folder(dir.join("root").to_str().unwrap()).unwrap();
        let job = entry(&app, &big);
        let history = app.history(&HistoryFilter::default()).unwrap();
        let gone = !big.exists();
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(job.state, JobState::Done, "{job:?}");
        assert!(gone);
        assert!(job.freed_bytes >= 64 * 1024, "{job:?}");
        assert_eq!(history[0].rule_id, "explorer");
        assert_eq!(history[0].method, HistoryMethod::Trash);
        assert!(history[0].ok);
    }

    #[test]
    fn entry_job_trashes_a_child_of_the_scan_tree() {
        let (dir, app) = fixture("tree");
        let root = dir.join("root");
        app.scan(Some(root.display().to_string())).unwrap();
        let before = app.list_children(0).unwrap();
        let job = entry(&app, &root.join("small.txt"));
        let after = app.list_children(0).unwrap();
        fs::remove_dir_all(&dir).unwrap();

        assert!(before.iter().any(|e| e.name == "small.txt"));
        assert_eq!(job.state, JobState::Done, "{job:?}");
        assert!(after.iter().all(|e| e.name != "small.txt"), "{after:?}");
    }

    #[test]
    fn entry_job_refuses_guarded_paths() {
        let (dir, app) = fixture("guarded");
        let root = dir.join("root");
        app.scan(Some(root.display().to_string())).unwrap();
        app.list_folder(root.to_str().unwrap()).unwrap();
        let home = expand_home("~");
        let jobs: Vec<Job> = [
            Path::new("/"),
            home.as_path(),
            root.as_path(),
            dir.as_path(),
        ]
        .into_iter()
        .map(|p| entry(&app, p))
        .collect();
        let relative = entry(&app, Path::new("root/big"));
        let exists = root.join("big").exists();
        fs::remove_dir_all(&dir).unwrap();

        for job in &jobs {
            assert_eq!(job.state, JobState::Failed, "{job:?}");
            assert!(error(job).contains(": refused: "), "{job:?}");
        }
        assert!(
            error(&relative).contains("not an absolute path"),
            "{relative:?}"
        );
        assert!(exists);
    }

    #[cfg(unix)]
    #[test]
    fn entry_job_refuses_an_unknown_path() {
        let (dir, app) = fixture("unknown");
        let root = dir.join("root");
        let unlisted = entry(&app, &root.join("big"));
        app.list_folder(root.to_str().unwrap()).unwrap();
        // A folder that replaced the listed one, and a symlink, are refused too.
        // The new folder exists before the old one goes, so ext4 cannot give it the old inode.
        fs::create_dir(root.join("new")).unwrap();
        fs::remove_dir_all(root.join("big")).unwrap();
        fs::rename(root.join("new"), root.join("big")).unwrap();
        let changed = entry(&app, &root.join("big"));
        std::os::unix::fs::symlink(root.join("big"), root.join("link")).unwrap();
        app.list_folder(root.to_str().unwrap()).unwrap();
        let link = entry(&app, &root.join("link"));
        let kept = root.join("big").exists() && root.join("link").exists();
        fs::remove_dir_all(&dir).unwrap();

        assert!(error(&unlisted).contains("not an entry that the Explorer listed"));
        assert!(error(&changed).contains("changed since"), "{changed:?}");
        assert!(error(&link).contains("symlink"), "{link:?}");
        assert!(kept);
    }

    #[cfg(not(windows))]
    #[test]
    fn entry_trash_refuses_protected_path() {
        let dir =
            std::env::temp_dir().join(format!("dclean-browse-protected-{}", std::process::id()));
        let mut config = Config::default();
        config.scan.roots = vec!["/".to_string()];
        let app = test_app(config, dir.join("config"), Arc::new(|_| {}));
        let jobs: Vec<Job> = ["/usr/local", "/opt/homebrew"]
            .into_iter()
            .map(|p| entry(&app, Path::new(p)))
            .collect();
        let _ = fs::remove_dir_all(&dir);

        for job in &jobs {
            assert_eq!(job.state, JobState::Failed, "{job:?}");
            assert_eq!(
                error(job),
                format!(
                    "{}: refused: it is a system folder or a folder directly in one",
                    job.path
                ),
            );
        }
    }

    /// Runs an entry job on `path` with the mount table `mounts`, as a job does after it reads it.
    fn entry_with(app: &App, path: &Path, mounts: &Result<Mounts, AppError>) -> Outcome {
        app.entry_job(path.to_str().unwrap(), mounts)
    }

    /// Asserts that `outcome` is the refusal of a cleanup for `path` and the mount point `mount`.
    fn assert_mount_refusal(outcome: &Outcome, path: &Path, mount: &Path) {
        let reason = dclean_core::Error::Mounted {
            path: path.to_path_buf(),
            mount: mount.to_path_buf(),
        };
        assert_eq!(outcome.0, JobState::Failed, "{outcome:?}");
        assert_eq!(outcome.1, 0, "{outcome:?}");
        assert_eq!(outcome.2.as_deref(), Some(reason.to_string().as_str()));
    }

    #[test]
    fn entry_trash_refuses_mount_point() {
        let (dir, app) = fixture("mount");
        let root = dir.join("root");
        app.list_folder(root.to_str().unwrap()).unwrap();
        let big = root.join("big");
        let mount = canonical(&big);
        let mounts = Ok(Mounts::from(vec![PathBuf::from("/"), mount.clone()]));
        let outcome = entry_with(&app, &big, &mounts);
        let kept = big.join("inner/a.bin").is_file();
        fs::remove_dir_all(&dir).unwrap();

        assert_mount_refusal(&outcome, &big, &mount);
        assert!(kept);
    }

    /// The table holds canonical paths, so the check compares the real path of the entry, not
    /// the path as written through a symlinked parent.
    #[cfg(unix)]
    #[test]
    fn entry_trash_refuses_mount_through_symlinked_parent() {
        let (dir, app) = fixture("mount-alias");
        std::os::unix::fs::symlink(dir.join("root"), dir.join("alias")).unwrap();
        let big = dir.join("alias/big");
        app.list_folder(big.to_str().unwrap()).unwrap();
        let written = big.join("inner");
        let mount = canonical(&dir.join("root/big/inner"));
        let mounts = Ok(Mounts::from(vec![PathBuf::from("/"), mount.clone()]));
        let outcome = entry_with(&app, &written, &mounts);
        let kept = written.join("a.bin").is_file();
        fs::remove_dir_all(&dir).unwrap();

        assert_mount_refusal(&outcome, &written, &mount);
        assert!(kept);
    }

    #[test]
    fn entry_trash_refuses_entry_holding_mount() {
        let (dir, app) = fixture("holds-mount");
        let root = dir.join("root");
        app.list_folder(root.to_str().unwrap()).unwrap();
        let big = root.join("big");
        let inner = canonical(&big.join("inner"));
        let mounts = Ok(Mounts::from(vec![PathBuf::from("/"), inner.clone()]));
        let outcome = entry_with(&app, &big, &mounts);
        let kept = big.join("inner/a.bin").is_file();
        fs::remove_dir_all(&dir).unwrap();

        assert_mount_refusal(&outcome, &big, &inner);
        assert!(kept);
    }

    #[test]
    fn entry_job_mount_table_read_failure() {
        let (dir, app) = fixture("mount-read");
        let root = dir.join("root");
        app.list_folder(root.to_str().unwrap()).unwrap();
        let big = root.join("big");
        let failed = crate::job_mounts(Err(dclean_core::Error::Other(
            "cannot read the mount table: test".into(),
        )));
        let outcome = entry_with(&app, &big, &failed);
        let kept = big.join("inner/a.bin").is_file();
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(
            outcome,
            (
                JobState::Failed,
                0,
                Some("cannot read the mount table: test".into())
            )
        );
        assert!(kept);
    }

    /// The UI sends the lossy display name of a path. APFS and NTFS refuse a name that is not
    /// valid UTF-8, so the folder with the raw name exists on Linux only; the request with
    /// U+FFFD is refused on each platform.
    #[test]
    fn entry_trash_refuses_replacement_character() {
        let (dir, app) = fixture("fffd");
        let root = dir.join("root");
        #[cfg(target_os = "linux")]
        {
            use std::os::unix::ffi::OsStrExt;
            fs::create_dir(root.join(std::ffi::OsStr::from_bytes(b"bad\xff"))).unwrap();
        }
        // The sibling's name is the lossy display name of the folder above.
        let sibling = root.join("bad\u{FFFD}");
        fs::create_dir(&sibling).unwrap();
        app.list_folder(root.to_str().unwrap()).unwrap();
        let job = entry(&app, &sibling);
        let kept = sibling.exists();
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(job.state, JobState::Failed, "{job:?}");
        assert!(error(&job).contains("U+FFFD"), "{job:?}");
        assert!(kept);
    }

    /// A bundle, a path inside one, the app folder, and a folder that holds a bundle are refused,
    /// as written and through a symlink to the app folder.
    #[test]
    fn entry_trash_refuses_app_bundle() {
        let dir = std::env::temp_dir().join(format!("dclean-browse-bundle-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let root = dir.join("root");
        let apps = root.join("Applications");
        fs::create_dir_all(apps.join("Tool.app/Contents")).unwrap();
        fs::create_dir_all(apps.join("Utilities/Helper.app/Contents")).unwrap();
        let mut config = Config::default();
        config.scan.roots = vec![root.display().to_string()];
        let roots = dclean_apps::Roots {
            app_dirs: vec![apps.clone()],
            ..dclean_apps::Roots::default()
        };
        let app = App::with_roots(config, dir.join("config"), Arc::new(|_| {}), roots);
        app.lock().engine_clis = Some(dclean_core::EngineClis::default());
        for folder in [
            &root,
            &apps,
            &apps.join("Utilities"),
            &apps.join("Tool.app"),
        ] {
            app.list_folder(folder.to_str().unwrap()).unwrap();
        }
        let inside = "it is an app bundle or inside one";
        let holds = "it is an app folder or holds an app bundle";
        // Only the real path of the last request names the app folder.
        #[cfg(unix)]
        std::os::unix::fs::symlink(&apps, root.join("link")).unwrap();
        let requests: Vec<(PathBuf, &str)> = [
            (apps.join("Tool.app"), inside),
            (apps.join("Utilities/Helper.app"), inside),
            (apps.join("Tool.app/Contents"), inside),
            (apps.clone(), holds),
            (apps.join("Utilities"), holds),
        ]
        .into_iter()
        .chain(cfg!(unix).then(|| (root.join("link/Tool.app"), inside)))
        .collect();
        let jobs: Vec<(Job, &str)> = requests
            .iter()
            .map(|(p, why)| (entry(&app, p), *why))
            .collect();
        let kept = requests.iter().all(|(p, _)| p.exists());
        fs::remove_dir_all(&dir).unwrap();

        for (job, why) in &jobs {
            assert_eq!(job.state, JobState::Failed, "{job:?}");
            assert_eq!(
                error(job),
                format!(
                    "{}: refused: {why}; uninstall it in the Apps tab or `dclean apps`, which also removes its leftovers",
                    job.path
                ),
            );
        }
        assert!(kept);
    }
}
