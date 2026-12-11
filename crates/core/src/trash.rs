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
use crate::{Error, Mounts, Tree, scan};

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
    measure(dirs, scan)
}

/// [`trash_status`] with the scan `scan_of`, such as one with the mount table of a job. A folder
/// whose scan fails adds no bytes, and the reason goes to stderr.
fn measure(dirs: &[TrashDir], scan_of: impl Fn(&Path) -> std::io::Result<Tree>) -> TrashStatus {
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
        match scan_of(&dir.items) {
            Ok(tree) => {
                status.bytes += tree
                    .children(0)
                    .map(|i| tree.nodes[i as usize].size)
                    .sum::<u64>();
            }
            Err(e) => eprintln!(
                "dclean: {}: cannot measure the Trash: {e}",
                dir.items.display()
            ),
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
/// its target. A first pass refuses the whole job when an entry is a mount point of `mounts` or
/// holds one, so a refusal removes nothing: a bind mount keeps the device of its source, so the
/// device check of the delete does not see it. Returns the freed bytes, measured before the
/// removal.
pub fn empty_trash(dirs: &[TrashDir], mounts: &Mounts) -> Result<u64, Error> {
    let mut paths = Vec::new();
    for dir in dirs {
        for folder in std::iter::once(&dir.items).chain(dir.info.as_ref()) {
            let entries = match fs::read_dir(folder) {
                Ok(entries) => entries,
                Err(e) if e.kind() == ErrorKind::NotFound => continue,
                Err(e) => return Err(Error::io(folder, e)),
            };
            let real = dunce::canonicalize(folder).map_err(|e| Error::io(folder, e))?;
            for entry in entries {
                let entry = entry.map_err(|e| Error::io(folder, e))?;
                let path = entry.path();
                mounts.refuse(&path, &real.join(entry.file_name()))?;
                paths.push(path);
            }
        }
    }
    let freed = measure(dirs, |p| crate::tree::scan_at(p, mounts)).bytes;
    #[cfg(windows)]
    if dirs.is_empty() {
        let items = ::trash::os_limited::list()
            .map_err(|e| Error::io(Path::new(RECYCLE_BIN), trash_io(e)))?;
        ::trash::os_limited::purge_all(items)
            .map_err(|e| Error::io(Path::new(RECYCLE_BIN), trash_io(e)))?;
    }
    for path in paths {
        // An entry that is gone, for example because the Finder empties the Trash at the same
        // time, is skipped.
        let meta = match fs::symlink_metadata(&path) {
            Ok(meta) => meta,
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            Err(e) => return Err(Error::io(&path, e)),
        };
        let id = crate::fsmeta::identity(&path, &meta).map_err(|e| Error::io(&path, e))?;
        match remove(&path, id) {
            Err(Error::Changed(_)) => continue,
            Err(Error::Io { source, .. }) if source.kind() == ErrorKind::NotFound => continue,
            other => other?,
        }
    }
    Ok(freed)
}

#[cfg(windows)]
fn trash_io(e: ::trash::Error) -> std::io::Error {
    std::io::Error::other(e.to_string())
}

/// Removes the folder or file at `path` if its identity is still `id`, else gives
/// [`Error::Changed`]. Never follows a symlink: a symlink is removed as a link.
///
/// On Unix the delete opens the parent folder once and walks the entry through folder handles,
/// so no later step takes `path` again. It stays on the device of the entry: a child on another
/// device, such as a mount point, stays with the folders that hold it, and the delete fails with
/// an error that names that child.
#[cfg(unix)]
pub(crate) fn remove(path: &Path, id: (u64, u64)) -> Result<(), Error> {
    use rustix::fs::{AtFlags, CWD, Mode, OFlags, openat, statat};
    use rustix::io::Errno;

    let changed = || Error::Changed(path.to_path_buf());
    // A missing entry is a change since the scan; any other error, such as no permission, is not.
    let fail = |e: Errno| match e {
        Errno::NOENT | Errno::NOTDIR => changed(),
        e => Error::io(path, e.into()),
    };
    let name = path.file_name().ok_or_else(changed)?;
    let parent_path = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    // A parent that the user can search but not read still gives a handle with `O_PATH`.
    #[cfg(target_os = "linux")]
    let access = OFlags::PATH;
    // ponytail: rustix has no O_SEARCH on macOS, so a parent without read permission fails with
    // "Permission denied". Use O_SEARCH when rustix has it there.
    #[cfg(not(target_os = "linux"))]
    let access = OFlags::RDONLY;
    let parent = openat(
        CWD,
        parent_path,
        access | OFlags::DIRECTORY | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(fail)?;
    let st = statat(&parent, name, AtFlags::SYMLINK_NOFOLLOW).map_err(fail)?;
    if stat_id(&st) != id {
        return Err(changed());
    }
    remove_at(&parent, name, path, &st)
}

/// The `(device, inode)` of `st`, cast the same way as std's `MetadataExt`.
#[cfg(unix)]
#[allow(
    clippy::unnecessary_cast,
    reason = "the stat fields are i32 or u64 by platform"
)]
fn stat_id(st: &rustix::fs::Stat) -> (u64, u64) {
    (st.st_dev as u64, st.st_ino as u64)
}

/// Removes the entry `name` of the folder `parent`, whose `lstat` is `st` and whose path is
/// `path`. A folder is opened without following a symlink, and must have the identity of `st`.
#[cfg(unix)]
fn remove_at(
    parent: &rustix::fd::OwnedFd,
    name: &std::ffi::OsStr,
    path: &Path,
    st: &rustix::fs::Stat,
) -> Result<(), Error> {
    use rustix::fs::{AtFlags, FileType, Mode, OFlags, fstat, openat, unlinkat};

    let io = |e: rustix::io::Errno| Error::io(path, e.into());
    if FileType::from_raw_mode(st.st_mode) != FileType::Directory {
        return unlinkat(parent, name, AtFlags::empty()).map_err(io);
    }
    let dir = openat(
        parent,
        name,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(io)?;
    let (dev, ino) = stat_id(st);
    if stat_id(&fstat(&dir).map_err(io)?) != (dev, ino) {
        return Err(Error::io(
            path,
            std::io::Error::other("changed during the delete"),
        ));
    }
    clear(&dir, path, dev)?;
    unlinkat(parent, name, AtFlags::REMOVEDIR).map_err(io)
}

/// Removes the content of the open folder `dir`, whose path is `path`. A child whose device is
/// not `dev` stays. Goes on after a failed child, and gives the first error.
#[cfg(unix)]
fn clear(dir: &rustix::fd::OwnedFd, path: &Path, dev: u64) -> Result<(), Error> {
    use std::os::unix::ffi::OsStrExt;

    use rustix::fs::{AtFlags, Dir, statat};

    let io = |e: rustix::io::Errno| Error::io(path, e.into());
    // Read all names before the first unlink: a folder that changes during a read can skip
    // entries on macOS.
    let mut names = Vec::new();
    for entry in Dir::read_from(dir).map_err(io)? {
        let entry = entry.map_err(io)?;
        let name = entry.file_name().to_bytes();
        if name != b"." && name != b".." {
            names.push(std::ffi::OsStr::from_bytes(name).to_os_string());
        }
    }
    let mut first = Ok(());
    for name in names {
        let child = path.join(&name);
        let result = match statat(dir, &name, AtFlags::SYMLINK_NOFOLLOW) {
            Ok(st) if stat_id(&st).0 != dev => Err(Error::io(
                &child,
                std::io::Error::other("on another filesystem, so it stays"),
            )),
            Ok(st) => remove_at(dir, &name, &child, &st),
            Err(e) => Err(Error::io(&child, e.into())),
        };
        if first.is_ok() {
            first = result;
        }
    }
    first
}

/// Removes the folder or file at `path` if its identity is still `id`, else gives
/// [`Error::Changed`]. Never follows a symlink.
#[cfg(windows)]
pub(crate) fn remove(path: &Path, id: (u64, u64)) -> Result<(), Error> {
    let meta = fs::symlink_metadata(path).map_err(|_| Error::Changed(path.to_path_buf()))?;
    if crate::fsmeta::identity(path, &meta).ok() != Some(id) {
        return Err(Error::Changed(path.to_path_buf()));
    }
    // ponytail: the delete takes `path` again after the identity check, so a folder swapped in
    // that window is removed. `remove_dir_all` does not enter a junction or a mounted volume
    // (CVE-2022-21658). Walk with handles relative to the checked handle (NtCreateFile and
    // FILE_DISPOSITION_INFO) if that window matters on Windows.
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
    use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};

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

        let freed = empty_trash(std::slice::from_ref(&dir), &Mounts::none()).unwrap();

        assert!(freed >= 64 << 10);
        assert_eq!(fs::read_dir(&dir.items).unwrap().count(), 0);
        assert_eq!(fs::read_dir(dir.info.as_ref().unwrap()).unwrap().count(), 0);
        assert_eq!(fs::read(outside.join("keep")).unwrap(), b"keep");
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn empty_trash_refuses_an_entry_that_holds_a_mount_point() {
        let root = temp("empty-mount");
        // The first Trash is read first, so its entry comes before the mounted one.
        let first = trash(&root.join("First"));
        let second = trash(&root.join("Second"));
        fs::write(first.items.join("sibling"), b"x").unwrap();
        fs::create_dir_all(second.items.join("folder/bind")).unwrap();
        fs::write(second.items.join("folder/bind/on-mount.bin"), b"x").unwrap();
        let mount = dunce::canonicalize(second.items.join("folder/bind")).unwrap();
        let mounts = Mounts::from(vec![mount.clone()]);

        let result = empty_trash(&[first.clone(), second.clone()], &mounts);
        let sibling_kept = first.items.join("sibling").is_file();
        let mounted_kept = second.items.join("folder/bind/on-mount.bin").is_file();
        fs::remove_dir_all(root).unwrap();

        assert!(
            matches!(&result, Err(Error::Mounted { mount: m, .. }) if *m == mount),
            "{result:?}"
        );
        assert!(sibling_kept);
        assert!(mounted_kept);
    }

    #[cfg(unix)]
    fn id(path: &Path) -> (u64, u64) {
        let meta = fs::symlink_metadata(path).unwrap();
        (meta.dev(), meta.ino())
    }

    #[cfg(unix)]
    #[test]
    fn delete_refuses_a_replaced_folder_and_keeps_its_files() {
        let root = temp("replaced");
        let target = root.join("target");
        fs::create_dir(&target).unwrap();
        let planned = id(&target);
        // The old folder stays, so the new one cannot get its inode.
        fs::rename(&target, root.join("old")).unwrap();
        fs::create_dir(&target).unwrap();
        fs::write(target.join("keep"), b"keep").unwrap();

        let result = remove(&target, planned);
        let kept = fs::read(target.join("keep")).ok();
        fs::remove_dir_all(root).unwrap();

        assert!(matches!(result, Err(Error::Changed(_))), "{result:?}");
        assert_eq!(kept.as_deref(), Some(&b"keep"[..]));
    }

    #[cfg(unix)]
    #[test]
    fn delete_keeps_a_symlink_target_and_removes_the_link() {
        let root = temp("link-target");
        let target = root.join("target");
        let outside = root.join("outside");
        fs::create_dir_all(target.join("deep")).unwrap();
        fs::create_dir(&outside).unwrap();
        fs::write(outside.join("keep"), b"keep").unwrap();
        fs::write(target.join("deep/data"), b"data").unwrap();
        symlink(&outside, target.join("deep/to-outside")).unwrap();
        symlink(outside.join("keep"), target.join("to-keep")).unwrap();

        let result = remove(&target, id(&target));
        let gone = !target.exists();
        let kept = fs::read(outside.join("keep")).ok();
        fs::remove_dir_all(root).unwrap();

        assert!(result.is_ok(), "{result:?}");
        assert!(gone);
        assert_eq!(kept.as_deref(), Some(&b"keep"[..]));
    }

    #[cfg(unix)]
    #[test]
    fn delete_stops_at_another_device_and_names_the_child() {
        use rustix::fs::{Mode, OFlags, open};
        let root = temp("device");
        let target = root.join("target");
        fs::create_dir_all(target.join("mount")).unwrap();
        fs::write(target.join("mount/data"), b"data").unwrap();
        let dir = open(
            &target,
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .unwrap();

        // A device that no child has: every child looks like a mount point.
        let result = clear(&dir, &target, id(&target).0 + 1);
        let kept = fs::read(target.join("mount/data")).ok();
        fs::remove_dir_all(root).unwrap();

        let error = result.unwrap_err().to_string();
        assert!(
            error.contains(&target.join("mount").display().to_string())
                && error.contains("another filesystem"),
            "{error}"
        );
        assert_eq!(kept.as_deref(), Some(&b"data"[..]));
    }

    #[cfg(unix)]
    #[test]
    fn delete_goes_on_after_a_failed_child_and_gives_its_error() {
        let root = temp("failed-child");
        let target = root.join("target");
        fs::create_dir_all(target.join("locked")).unwrap();
        fs::write(target.join("locked/data"), b"data").unwrap();
        fs::write(target.join("plain"), b"plain").unwrap();
        fs::set_permissions(target.join("locked"), fs::Permissions::from_mode(0o555)).unwrap();
        // The superuser removes the file whatever the mode of its folder.
        let probe = target.join("locked/probe");
        let superuser = fs::write(&probe, b"").is_ok();

        let result = remove(&target, id(&target));
        let plain_gone = !target.join("plain").exists();
        let locked_kept = target.join("locked/data").exists();
        if target.join("locked").exists() {
            fs::set_permissions(target.join("locked"), fs::Permissions::from_mode(0o755)).unwrap();
        }
        fs::remove_dir_all(root).unwrap();

        assert!(plain_gone);
        if !superuser {
            let error = result.unwrap_err().to_string();
            assert!(
                error.contains(&target.join("locked/data").display().to_string()),
                "{error}"
            );
            assert!(locked_kept);
        }
    }

    #[cfg(unix)]
    #[test]
    fn delete_of_a_folder_in_a_parent_without_read_permission() {
        let root = temp("search-only");
        let parent = root.join("parent");
        let target = parent.join("target");
        fs::create_dir_all(target.join("deep")).unwrap();
        fs::write(target.join("deep/data"), b"data").unwrap();
        let planned = id(&target);
        fs::set_permissions(&parent, fs::Permissions::from_mode(0o311)).unwrap();
        // The superuser reads the folder whatever its mode.
        let readable = fs::read_dir(&parent).is_ok();

        let result = remove(&target, planned);
        fs::set_permissions(&parent, fs::Permissions::from_mode(0o755)).unwrap();
        let gone = !target.exists();
        fs::remove_dir_all(root).unwrap();

        if cfg!(target_os = "linux") || readable {
            assert!(result.is_ok() && gone, "{result:?}");
        } else {
            assert!(
                matches!(&result, Err(Error::Io { source, .. })
                    if source.kind() == ErrorKind::PermissionDenied),
                "{result:?}"
            );
            assert!(
                result
                    .unwrap_err()
                    .to_string()
                    .contains("Permission denied")
            );
        }
    }
}
