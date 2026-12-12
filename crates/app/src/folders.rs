//! `list_folders` and `list_volumes`: the sub-folders of a path and the mounted volumes, for the
//! folder browser of the UI and the volume list of the TUI.

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use dclean_core::expand_home;
use serde::{Deserialize, Serialize};
use specta::Type;

use crate::AppError;

/// A sub-folder in a [`FolderList`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct Folder {
    pub name: String,
    pub path: String,
    /// False when dclean cannot list this folder.
    pub readable: bool,
}

/// The sub-folders of `path`, sorted by name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct FolderList {
    pub path: String,
    /// `None` at `/`.
    pub parent: Option<String>,
    pub folders: Vec<Folder>,
}

/// The sub-folders of `path` (the home folder when `None`). It lists folders only and never
/// follows a symlink: a symlink to a folder is not listed, and a symlink as `path` is refused.
pub fn list_folders(path: Option<&str>) -> Result<FolderList, AppError> {
    let dir = expand_home(path.unwrap_or("~"));
    if !dir.is_absolute() {
        return Err(AppError::new(format!(
            "{} is not an absolute path",
            dir.display()
        )));
    }
    if !std::fs::symlink_metadata(&dir)?.is_dir() {
        return Err(AppError::new(format!("{} is not a folder", dir.display())));
    }
    let mut folders: Vec<Folder> = std::fs::read_dir(&dir)?
        .filter_map(Result::ok)
        // `DirEntry::file_type` does not follow symlinks.
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| {
            let path = e.path();
            Folder {
                name: e.file_name().to_string_lossy().into_owned(),
                readable: std::fs::read_dir(&path).is_ok(),
                path: path.display().to_string(),
            }
        })
        .collect();
    folders.sort_by_key(|f| f.name.to_lowercase());
    Ok(FolderList {
        path: dir.display().to_string(),
        parent: dir.parent().map(|p| p.display().to_string()),
        folders,
    })
}

/// A mounted volume in [`list_volumes`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct Volume {
    /// The mount point, such as `/`, `/Volumes/Backup`, or `C:\`.
    pub mount: String,
    /// The last name of the mount point, `/` for the root, or the drive, such as `C:`.
    pub name: String,
    pub total_bytes: u64,
    /// The bytes that the user can write, as in `disk_usage`.
    pub free_bytes: u64,
}

/// How long [`list_volumes`] waits for the size of the volumes, such as a network mount whose
/// server does not answer.
const VOLUME_ANSWER: Duration = Duration::from_secs(2);

/// The size and the free bytes of a volume, as [`crate::space_of`] reads them.
type SpaceOf = fn(&Path) -> std::io::Result<(u64, u64)>;

/// The mounted volumes that a person can pick to scan, sorted by mount point, with their size
/// and free space. [`dclean_core::volumes`] leaves out the pseudo filesystems and the system
/// volumes. A mount point that is not a folder, a volume whose size cannot be read or is zero,
/// and a volume that does not answer in [`VOLUME_ANSWER`] are left out too.
pub fn list_volumes() -> Result<Vec<Volume>, AppError> {
    Ok(volumes_of(
        dclean_core::volumes()?,
        crate::space_of,
        VOLUME_ANSWER,
    ))
}

/// The [`Volume`] of each of `mounts` whose `space` answers within `wait` of the start. Each
/// mount is read on its own thread, so a hung volume delays the list by `wait` at most.
fn volumes_of(mounts: Vec<PathBuf>, space: SpaceOf, wait: Duration) -> Vec<Volume> {
    let deadline = Instant::now() + wait;
    let reads: Vec<_> = mounts
        .into_iter()
        .map(|mount| {
            let (tx, rx) = mpsc::channel();
            let path = mount.clone();
            // ponytail: a hung read keeps its thread until the volume answers; read the mounts
            // in a child process if many dead mounts pile up threads.
            thread::spawn(move || {
                let read = path.is_dir().then(|| space(&path).ok()).flatten();
                let _ = tx.send(read);
            });
            (mount, rx)
        })
        .collect();
    reads
        .into_iter()
        .filter_map(|(mount, rx)| {
            let left = deadline.saturating_duration_since(Instant::now());
            let (total_bytes, free_bytes) = match rx.recv_timeout(left) {
                Ok(read) => read?,
                Err(_) => {
                    eprintln!(
                        "dclean: {}: no answer from the volume in {} s",
                        mount.display(),
                        wait.as_secs()
                    );
                    return None;
                }
            };
            (total_bytes > 0).then(|| Volume {
                name: volume_name(&mount),
                mount: mount.display().to_string(),
                total_bytes,
                free_bytes,
            })
        })
        .collect()
}

/// The last name of `mount`, or the mount point without its trailing separator (`C:`), or `/`.
fn volume_name(mount: &Path) -> String {
    match mount.file_name() {
        Some(name) => name.to_string_lossy().into_owned(),
        None => {
            let text = mount.display().to_string();
            match text.trim_end_matches(['/', '\\']) {
                "" => "/".to_owned(),
                drive => drive.to_owned(),
            }
        }
    }
}

#[cfg(test)]
mod volume_tests {
    use super::*;

    #[test]
    fn list_volumes_holds_the_root_volume_with_its_size() {
        let root = if cfg!(windows) { "C:\\" } else { "/" };

        let volumes = list_volumes().unwrap();

        let volume = volumes.iter().find(|v| v.mount == root);
        let volume = volume.unwrap_or_else(|| panic!("no {root} in {volumes:?}"));
        assert!(volume.total_bytes >= volume.free_bytes && volume.total_bytes > 0);
    }

    #[test]
    fn list_volumes_leaves_out_a_slow_volume_and_a_mount_that_is_not_a_folder() {
        let dir = std::env::temp_dir().join(format!("dclean-volumes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for name in ["fast", "slow", "empty"] {
            std::fs::create_dir_all(dir.join(name)).unwrap();
        }
        std::fs::write(dir.join("file"), "x").unwrap();
        let space: SpaceOf = |path| match path.file_name().and_then(|n| n.to_str()) {
            Some("slow") => {
                thread::sleep(Duration::from_secs(1));
                Ok((10, 5))
            }
            Some("empty") => Ok((0, 0)),
            _ => Ok((10, 5)),
        };
        let mounts = ["fast", "slow", "empty", "file", "missing"].map(|n| dir.join(n));

        let volumes = volumes_of(mounts.to_vec(), space, Duration::from_millis(200));
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!(
            volumes,
            [Volume {
                mount: dir.join("fast").display().to_string(),
                name: "fast".into(),
                total_bytes: 10,
                free_bytes: 5,
            }]
        );
    }

    #[test]
    fn list_volumes_names_a_volume_by_its_last_name() {
        assert_eq!(volume_name(Path::new("/")), "/");
        assert_eq!(volume_name(Path::new("/Volumes/My Disk")), "My Disk");
    }
}

// The fixture makes a Unix symlink.
#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn lists_folders_only_and_skips_symlinks() {
        let dir = std::env::temp_dir().join(format!("dclean-folders-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("b")).unwrap();
        std::fs::create_dir_all(dir.join("A")).unwrap();
        std::fs::write(dir.join("file.txt"), "x").unwrap();
        std::os::unix::fs::symlink(dir.join("b"), dir.join("link")).unwrap();

        let list = list_folders(Some(dir.to_str().unwrap())).unwrap();
        let names: Vec<&str> = list.folders.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["A", "b"]);
        assert!(list.folders.iter().all(|f| f.readable));
        assert_eq!(list.parent.as_deref(), dir.parent().and_then(Path::to_str));
        assert!(list_folders(Some(dir.join("link").to_str().unwrap())).is_err());
        assert!(list_folders(Some(dir.join("file.txt").to_str().unwrap())).is_err());
        assert!(list_folders(Some("relative")).is_err());

        std::fs::remove_dir_all(&dir).unwrap();
    }
}
