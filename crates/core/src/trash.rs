//! The Trash of the user: where it is, how big it is, and how to empty it.
//!
//! macOS keeps the Trash of the home volume in `~/.Trash` and the Trash of another volume in
//! `<volume>/.Trashes/<uid>`. Linux follows the Freedesktop Trash specification: the home Trash
//! is `$XDG_DATA_HOME/Trash` (by default `~/.local/share/Trash`), and the Trash of another
//! mount is `<mount>/.Trash-<uid>`. A Freedesktop Trash keeps the items in `files/` and their
//! origin in `info/`. Windows keeps the Recycle Bin in a folder per volume and user, which only
//! the shell reads, so dclean reads and empties it through the `trash` crate.

use std::fs;
use std::io::ErrorKind;
#[cfg(unix)]
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[cfg(unix)]
use crate::expand_home;
use crate::{Error, scan};

/// One Trash folder: `items` holds the trashed entries, `info` their Freedesktop origin files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrashDir {
    pub items: PathBuf,
    pub info: Option<PathBuf>,
}

/// The measure of the Trash folders.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct TrashStatus {
    /// Allocated size on disk of the trashed entries, in bytes.
    pub bytes: u64,
    /// The count of trashed entries at the top of each Trash folder.
    pub items: u64,
    /// False when a Trash folder exists but cannot be read, for example without Full Disk
    /// Access on macOS.
    pub accessible: bool,
    /// The Trash folders that were measured.
    pub dirs: Vec<String>,
}

/// The Trash folders of the user: the home Trash, and the Trash of each mount of `mounts` that
/// is not on the volume of the home folder.
#[cfg(unix)]
pub fn trash_dirs(mounts: &[PathBuf]) -> Vec<TrashDir> {
    let home = expand_home("~");
    let home_meta = fs::metadata(&home).ok();
    let uid = home_meta.as_ref().map_or(0, MetadataExt::uid);
    let home_dev = home_meta.as_ref().map(MetadataExt::dev);
    let mut dirs = vec![home_trash(&home)];
    for mount in mounts {
        let same_volume = fs::metadata(mount).ok().map(|m| m.dev()) == home_dev;
        if same_volume || mount == Path::new("/") {
            continue;
        }
        let dir = volume_trash(mount, uid);
        if dir.items.exists() && !dirs.contains(&dir) {
            dirs.push(dir);
        }
    }
    dirs
}

/// No folder on Windows: an empty list means the Recycle Bin, which [`trash_status`] and
/// [`empty_trash`] read through the shell.
#[cfg(windows)]
pub fn trash_dirs(_: &[PathBuf]) -> Vec<TrashDir> {
    Vec::new()
}

/// The name of the Recycle Bin in [`TrashStatus::dirs`].
#[cfg(windows)]
const RECYCLE_BIN: &str = "Recycle Bin";

#[cfg(target_os = "macos")]
fn home_trash(home: &Path) -> TrashDir {
    TrashDir {
        items: home.join(".Trash"),
        info: None,
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn home_trash(home: &Path) -> TrashDir {
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home.join(".local/share"));
    freedesktop(data.join("Trash"))
}

#[cfg(target_os = "macos")]
fn volume_trash(mount: &Path, uid: u32) -> TrashDir {
    TrashDir {
        items: mount.join(".Trashes").join(uid.to_string()),
        info: None,
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn volume_trash(mount: &Path, uid: u32) -> TrashDir {
    freedesktop(mount.join(format!(".Trash-{uid}")))
}

#[cfg(all(unix, not(target_os = "macos")))]
fn freedesktop(root: PathBuf) -> TrashDir {
    TrashDir {
        items: root.join("files"),
        info: Some(root.join("info")),
    }
}

/// Measures `dirs`. A missing folder counts as empty; a folder that cannot be read makes the
/// status not accessible.
pub fn trash_status(dirs: &[TrashDir]) -> TrashStatus {
    let mut status = TrashStatus {
        accessible: true,
        ..TrashStatus::default()
    };
    for dir in dirs {
        status.dirs.push(dir.items.display().to_string());
        match fs::read_dir(&dir.items) {
            Ok(entries) => status.items += entries.count() as u64,
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            Err(_) => {
                status.accessible = false;
                continue;
            }
        }
        // The size of the entries, without the blocks of the Trash folder itself.
        if let Ok(tree) = scan(&dir.items) {
            status.bytes += tree
                .children(0)
                .map(|i| tree.nodes[i as usize].size)
                .sum::<u64>();
        }
    }
    #[cfg(windows)]
    if dirs.is_empty() {
        recycle_bin_status(&mut status);
    }
    status
}

/// Adds the items of the Recycle Bin to `status`. Each item is the `$R` file or folder that holds
/// the trashed entry, so a scan of it gives its size.
#[cfg(windows)]
fn recycle_bin_status(status: &mut TrashStatus) {
    status.dirs.push(RECYCLE_BIN.into());
    let Ok(items) = ::trash::os_limited::list() else {
        status.accessible = false;
        return;
    };
    status.items += items.len() as u64;
    for item in &items {
        if let Ok(tree) = scan(Path::new(&item.id)) {
            status.bytes += tree.nodes.first().map_or(0, |root| root.size);
        }
    }
}

/// Removes every entry of `dirs`, and the Freedesktop origin files. A symlink is removed, never
/// its target. Returns the freed bytes, measured before the removal.
pub fn empty_trash(dirs: &[TrashDir]) -> Result<u64, Error> {
    let freed = trash_status(dirs).bytes;
    #[cfg(windows)]
    if dirs.is_empty() {
        let items = ::trash::os_limited::list()
            .map_err(|e| Error::io(Path::new(RECYCLE_BIN), trash_io(e)))?;
        ::trash::os_limited::purge_all(items)
            .map_err(|e| Error::io(Path::new(RECYCLE_BIN), trash_io(e)))?;
    }
    for dir in dirs {
        for folder in std::iter::once(&dir.items).chain(dir.info.as_ref()) {
            let entries = match fs::read_dir(folder) {
                Ok(entries) => entries,
                Err(e) if e.kind() == ErrorKind::NotFound => continue,
                Err(e) => return Err(Error::io(folder, e)),
            };
            for entry in entries {
                let path = entry.map_err(|e| Error::io(folder, e))?.path();
                remove(&path)?;
            }
        }
    }
    Ok(freed)
}

#[cfg(windows)]
fn trash_io(e: ::trash::Error) -> std::io::Error {
    std::io::Error::other(e.to_string())
}

/// Removes `path` without following a symlink: `remove_dir_all` removes a symlink, not its target.
pub(crate) fn remove(path: &Path) -> Result<(), Error> {
    let meta = fs::symlink_metadata(path).map_err(|e| Error::io(path, e))?;
    let result = if meta.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    };
    result.map_err(|e| Error::io(path, e))
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use std::os::unix::fs::{PermissionsExt, symlink};

    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dclean-trash-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[cfg(unix)]
    fn trash(root: &Path) -> TrashDir {
        let dir = TrashDir {
            items: root.join("files"),
            info: Some(root.join("info")),
        };
        fs::create_dir_all(&dir.items).unwrap();
        fs::create_dir_all(dir.info.as_ref().unwrap()).unwrap();
        dir
    }

    #[cfg(unix)]
    #[test]
    fn trash_status_counts_items_and_a_hardlink_once_without_the_symlink_target() {
        let root = temp("status");
        let dir = trash(&root.join("Trash"));
        let outside = root.join("outside");
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("big"), vec![1u8; 1 << 20]).unwrap();
        fs::create_dir(dir.items.join("folder")).unwrap();
        fs::write(dir.items.join("folder/data"), vec![1u8; 64 << 10]).unwrap();
        fs::hard_link(dir.items.join("folder/data"), dir.items.join("link")).unwrap();
        symlink(&outside, dir.items.join("to-outside")).unwrap();

        let status = trash_status(std::slice::from_ref(&dir));

        assert_eq!(status.items, 3);
        assert!(status.accessible);
        assert!(status.bytes >= 64 << 10, "{status:?}");
        assert!(
            status.bytes < 128 << 10,
            "the symlink target or the hardlink counted: {status:?}"
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn trash_status_of_a_missing_trash_is_empty_and_accessible() {
        let root = temp("missing");
        let dir = TrashDir {
            items: root.join("nope/files"),
            info: None,
        };
        let status = trash_status(&[dir]);
        assert_eq!(
            (status.items, status.bytes, status.accessible),
            (0, 0, true)
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn trash_status_of_an_unreadable_trash_is_not_accessible() {
        let root = temp("denied");
        let dir = trash(&root.join("Trash"));
        fs::set_permissions(&dir.items, fs::Permissions::from_mode(0o000)).unwrap();
        // The superuser reads the folder whatever its mode.
        let readable_anyway = fs::read_dir(&dir.items).is_ok();
        let status = trash_status(std::slice::from_ref(&dir));
        fs::set_permissions(&dir.items, fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(status.accessible, readable_anyway);
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn empty_trash_removes_entries_and_info_but_not_the_symlink_target() {
        let root = temp("empty");
        let dir = trash(&root.join("Trash"));
        let outside = root.join("outside");
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("keep"), b"keep").unwrap();
        fs::create_dir(dir.items.join("folder")).unwrap();
        fs::write(dir.items.join("folder/data"), vec![1u8; 64 << 10]).unwrap();
        symlink(&outside, dir.items.join("to-outside")).unwrap();
        fs::write(
            dir.info.as_ref().unwrap().join("folder.trashinfo"),
            b"[Trash Info]",
        )
        .unwrap();

        let freed = empty_trash(std::slice::from_ref(&dir)).unwrap();

        assert!(freed >= 64 << 10);
        assert_eq!(fs::read_dir(&dir.items).unwrap().count(), 0);
        assert_eq!(fs::read_dir(dir.info.as_ref().unwrap()).unwrap().count(), 0);
        assert_eq!(fs::read(outside.join("keep")).unwrap(), b"keep");
        fs::remove_dir_all(root).unwrap();
    }
}
