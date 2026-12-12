//! The facts of a file that the scan, the measure, and the cleanup read besides std: the device,
//! the identity, the hard links, the bytes on disk, and the change time. Unix reads them from
//! `stat`. Windows reads the identity from an open handle, because std has no stable volume serial
//! number or file index there.

#[cfg(not(target_os = "macos"))]
use std::ffi::OsStr;
use std::fs::{File, Metadata};
use std::io;
#[cfg(not(target_os = "macos"))]
use std::ops::ControlFlow;
use std::path::Path;

/// The device of `meta`, to keep a walk on one filesystem.
///
/// Windows gives 0 for every entry. A walk there still stays on one volume: a junction and a
/// mounted folder are the only ways onto another volume, and `symlink_metadata` reports both as
/// symlinks, which a walk never follows.
pub fn dev(meta: &Metadata) -> u64 {
    imp::dev(meta)
}

/// The bytes that the entry of `meta` takes on disk.
pub fn disk_bytes(meta: &Metadata) -> u64 {
    imp::disk_bytes(meta)
}

/// The key `(device, inode)` and the link count of a file with more than one hard link, so a
/// walk counts its bytes once. `None` for a folder and for a file with one link.
pub fn hard_link(meta: &Metadata) -> Option<((u64, u64), u64)> {
    imp::hard_link(meta)
}

/// The identity of the entry at `path`, whose `symlink_metadata` is `meta`: `(device, inode)` on
/// Unix, `(volume serial number, file index)` on Windows. It does not follow a symlink.
pub fn identity(path: &Path, meta: &Metadata) -> io::Result<(u64, u64)> {
    imp::identity(path, meta)
}

/// The identity of an open file, the same pair as [`identity`].
pub fn file_identity(file: &File) -> io::Result<(u64, u64)> {
    imp::file_identity(file)
}

/// The last change of the entry, as seconds and nanoseconds: the inode change time on Unix, the
/// last write time on Windows.
pub fn changed(meta: &Metadata) -> (i64, i64) {
    imp::changed(meta)
}

/// The depth in path components from which `read_dir` opens one folder at a time.
#[cfg(target_os = "macos")]
const SERIAL_OPEN_DEPTH: usize = 32;

/// Opens the folder `path` for listing. macOS builds the path of each opened entry under one kernel
/// lock, in a time that grows with the depth, and a thread that waits for that lock spins. On 100
/// chains of 250 folders, the open took 94% of the CPU of a scan, and 14 threads used 25 times the
/// CPU of one thread with no faster wall time (#134). One open of a deep folder at a time lets the
/// other threads wait asleep, and the listing and the `stat` of the entries stay parallel. A
/// shallow folder holds the kernel lock for a short time, so its opens stay parallel and fast.
// ponytail: a fixed depth; measure the open time instead if trees near the limit get slow.
pub(crate) fn read_dir(path: &Path) -> io::Result<std::fs::ReadDir> {
    #[cfg(target_os = "macos")]
    return open_dir(path, || std::fs::read_dir(path));
    #[cfg(not(target_os = "macos"))]
    std::fs::read_dir(path)
}

/// Opens the folder `path` with `open`, one deep folder at a time, as [`read_dir`] does.
#[cfg(target_os = "macos")]
fn open_dir<T>(path: &Path, open: impl FnOnce() -> io::Result<T>) -> io::Result<T> {
    if path.components().count() > SERIAL_OPEN_DEPTH {
        static OPEN: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _one = OPEN.lock().unwrap();
        return open();
    }
    open()
}

/// What the scan reads of one entry, not following a symlink.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Stat {
    pub is_dir: bool,
    pub is_file: bool,
    /// The content is in the cloud only (a File Provider dataless entry), so a read downloads it.
    pub dataless: bool,
    /// The modification time in Unix seconds: 0 when it is unknown or before 1970, and `u32::MAX`
    /// after 2106.
    pub mtime: u32,
    /// See [`dev`].
    pub dev: u64,
    /// The inode on Unix, 0 on Windows.
    pub ino: u64,
    /// The inode of a file with more than one hard link, as in [`hard_link`].
    pub link: Option<u64>,
    /// See [`disk_bytes`].
    pub disk_bytes: u64,
}

impl Stat {
    pub(crate) fn of(meta: &Metadata) -> Self {
        Stat {
            is_dir: meta.is_dir(),
            is_file: meta.is_file(),
            dataless: crate::measure::is_dataless(meta),
            mtime: meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |d| {
                    mtime_secs(i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
                }),
            dev: dev(meta),
            ino: imp::ino(meta),
            link: hard_link(meta).map(|((_, ino), _)| ino),
            disk_bytes: disk_bytes(meta),
        }
    }

    /// The identity of the entry at `path` that `self` describes, the same pair as [`identity`].
    pub(crate) fn identity(&self, path: &Path) -> io::Result<(u64, u64)> {
        imp::stat_identity(path, self)
    }
}

/// The [`Stat::mtime`] of a time in Unix seconds.
fn mtime_secs(secs: i64) -> u32 {
    u32::try_from(secs.max(0)).unwrap_or(u32::MAX)
}

#[cfg(target_os = "macos")]
pub(crate) mod bulk;

/// The bytes of one unit of `st_blocks` and `stx_blocks`.
#[cfg(unix)]
const BLOCK: u64 = 512;

/// Lists the folder `path` and reads the [`Stat`] of each entry. `each` gets the name and the
/// stat of each entry, or the error that ends the listing, and returns `Break` to stop. With
/// `nofollow`, Linux and macOS refuse to open `path` when it is a symlink: the caller passes it
/// for a folder that it read as a real folder, so a folder swapped for a symlink since then is not
/// followed. The scan root can be a symlink, and its open follows it. Windows lists with
/// [`read_dir`] and reads each entry with `DirEntry::metadata`, and ignores `nofollow`. macOS
/// reads the entries in batches with `getattrlistbulk`, in `bulk::read_dir_stats`.
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub(crate) fn read_dir_stats(
    path: &Path,
    _nofollow: bool,
    mut each: impl FnMut(io::Result<(&OsStr, io::Result<Stat>)>) -> ControlFlow<()>,
) -> io::Result<()> {
    for entry in read_dir(path)? {
        let flow = match entry {
            // DirEntry::metadata does not follow symlinks.
            Ok(e) => each(Ok((&e.file_name(), e.metadata().map(|m| Stat::of(&m))))),
            Err(e) => each(Err(e)),
        };
        if flow.is_break() {
            break;
        }
    }
    Ok(())
}

/// Lists the folder `path` and reads the [`Stat`] of each entry, as on the other platforms. Linux
/// lists with `getdents64` into a 32 KiB buffer on the heap, and reads each entry with
/// `statx(dirfd, name, AT_SYMLINK_NOFOLLOW | AT_STATX_DONT_SYNC)`. std on glibc also calls
/// `statx` on the folder handle, but it allocates the name of each entry twice and asks for the
/// birth time; std on musl, the target of the release CLI, calls `lstat` with the full path, so
/// the kernel resolves the path of the folder again for each entry. `AT_STATX_DONT_SYNC` lets a
/// network filesystem answer from its cache.
#[cfg(target_os = "linux")]
pub(crate) fn read_dir_stats(
    path: &Path,
    nofollow: bool,
    mut each: impl FnMut(io::Result<(&OsStr, io::Result<Stat>)>) -> ControlFlow<()>,
) -> io::Result<()> {
    use rustix::fs::{AtFlags, CWD, FileType, Mode, OFlags, RawDir, StatxFlags};
    use std::os::unix::ffi::OsStrExt;

    // ponytail: O_NOFOLLOW protects only the last component of `path`; a parent folder swapped
    // for a symlink is still followed. The full fix is openat(parent_fd, name) down the walk.
    let mut flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC;
    if nofollow {
        flags |= OFlags::NOFOLLOW;
    }
    let dir = rustix::fs::openat(CWD, path, flags, Mode::empty())?;
    // The size of the buffer of glibc's readdir. It is on the heap: on the stack, an inlined copy
    // of this function puts it in each frame of the recursive scan, and a deep tree overflows.
    let mut buf = Vec::<u8>::with_capacity(32 * 1024);
    let mut entries = RawDir::new(&dir, buf.spare_capacity_mut());
    while let Some(entry) = entries.next() {
        let entry = match entry {
            Ok(entry) => entry,
            // A listing ends at its first error, as std's ReadDir does.
            Err(e) => {
                let _ = each(Err(e.into()));
                break;
            }
        };
        let name = entry.file_name();
        if matches!(name.to_bytes(), b"." | b"..") {
            continue;
        }
        let stat = match rustix::fs::statx(
            &dir,
            name,
            AtFlags::SYMLINK_NOFOLLOW | AtFlags::STATX_DONT_SYNC,
            StatxFlags::TYPE
                | StatxFlags::NLINK
                | StatxFlags::INO
                | StatxFlags::BLOCKS
                | StatxFlags::MTIME,
        ) {
            Ok(st) => {
                let kind = FileType::from_raw_mode(st.stx_mode.into());
                let is_dir = kind.is_dir();
                Ok(Stat {
                    is_dir,
                    is_file: kind.is_file(),
                    dataless: false,
                    mtime: mtime_secs(st.stx_mtime.tv_sec),
                    dev: rustix::fs::makedev(st.stx_dev_major, st.stx_dev_minor),
                    ino: st.stx_ino,
                    link: imp::counts_links(is_dir, u64::from(st.stx_nlink)).then_some(st.stx_ino),
                    disk_bytes: st.stx_blocks * BLOCK,
                })
            }
            // Linux before 4.11, or a seccomp filter that refuses statx.
            Err(rustix::io::Errno::NOSYS) => {
                std::fs::symlink_metadata(path.join(OsStr::from_bytes(name.to_bytes())))
                    .map(|m| Stat::of(&m))
            }
            Err(e) => Err(e.into()),
        };
        if each(Ok((OsStr::from_bytes(name.to_bytes()), stat))).is_break() {
            break;
        }
    }
    Ok(())
}

#[cfg(unix)]
mod imp {
    use std::fs::{File, Metadata};
    use std::io;
    use std::os::unix::fs::MetadataExt;
    use std::path::Path;

    pub fn dev(meta: &Metadata) -> u64 {
        meta.dev()
    }

    pub fn disk_bytes(meta: &Metadata) -> u64 {
        meta.blocks() * super::BLOCK
    }

    pub fn hard_link(meta: &Metadata) -> Option<((u64, u64), u64)> {
        counts_links(meta.is_dir(), meta.nlink()).then(|| ((meta.dev(), meta.ino()), meta.nlink()))
    }

    /// True for a file with more than one hard link, which a walk counts once.
    pub fn counts_links(is_dir: bool, nlink: u64) -> bool {
        !is_dir && nlink > 1
    }

    pub fn ino(meta: &Metadata) -> u64 {
        meta.ino()
    }

    pub fn stat_identity(_: &Path, stat: &super::Stat) -> io::Result<(u64, u64)> {
        Ok((stat.dev, stat.ino))
    }

    pub fn identity(_: &Path, meta: &Metadata) -> io::Result<(u64, u64)> {
        Ok((meta.dev(), meta.ino()))
    }

    pub fn file_identity(file: &File) -> io::Result<(u64, u64)> {
        file.metadata().map(|m| (m.dev(), m.ino()))
    }

    pub fn changed(meta: &Metadata) -> (i64, i64) {
        (meta.ctime(), meta.ctime_nsec())
    }
}

#[cfg(windows)]
mod imp {
    use std::fs::{File, Metadata, OpenOptions};
    use std::io;
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    use std::path::Path;

    use windows_sys::Win32::Storage::FileSystem::{
        FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES,
        FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
    };

    /// The ticks of 100 ns between 1601-01-01, the epoch of Windows file times, and 1970-01-01.
    const UNIX_EPOCH_TICKS: i64 = 116_444_736_000_000_000;
    const TICKS_PER_SEC: i64 = 10_000_000;

    pub fn dev(_: &Metadata) -> u64 {
        0
    }

    // ponytail: the logical size; read the allocation size with GetFileInformationByHandleEx if
    // compressed or sparse files make Windows sizes wrong.
    pub fn disk_bytes(meta: &Metadata) -> u64 {
        if meta.is_dir() { 0 } else { meta.len() }
    }

    // ponytail: Windows counts each hard link of a file; the link count needs one handle per file,
    // too slow for a scan of millions of entries. Read it with a handle if hard links matter.
    pub fn hard_link(_: &Metadata) -> Option<((u64, u64), u64)> {
        None
    }

    pub fn ino(_: &Metadata) -> u64 {
        0
    }

    pub fn stat_identity(path: &Path, _: &super::Stat) -> io::Result<(u64, u64)> {
        open_identity(path)
    }

    pub fn identity(path: &Path, _: &Metadata) -> io::Result<(u64, u64)> {
        open_identity(path)
    }

    fn open_identity(path: &Path) -> io::Result<(u64, u64)> {
        // Backup semantics opens a folder; the reparse-point flag opens a link, not its target.
        let file = OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(path)?;
        file_identity(&file)
    }

    pub fn file_identity(file: &File) -> io::Result<(u64, u64)> {
        let info = winapi_util::file::information(file)?;
        Ok((info.volume_serial_number(), info.file_index()))
    }

    pub fn changed(meta: &Metadata) -> (i64, i64) {
        let ticks = i64::try_from(meta.last_write_time()).unwrap_or(i64::MAX) - UNIX_EPOCH_TICKS;
        (
            ticks.div_euclid(TICKS_PER_SEC),
            ticks.rem_euclid(TICKS_PER_SEC) * 100,
        )
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    #[cfg(target_os = "macos")]
    use bulk::read_dir_stats;
    use std::ffi::OsString;
    use std::fs;
    use std::ops::ControlFlow;

    #[test]
    fn read_dir_stats_matches_symlink_metadata() {
        let dir = std::env::temp_dir().join(format!("dclean-stats-{}", std::process::id()));
        fs::create_dir_all(dir.join("folder")).unwrap();
        fs::write(dir.join("empty"), b"").unwrap();
        fs::write(dir.join("file"), vec![7u8; 10_000]).unwrap();
        fs::hard_link(dir.join("file"), dir.join("hardlink")).unwrap();
        std::os::unix::fs::symlink(dir.join("file"), dir.join("to-file")).unwrap();
        std::os::unix::fs::symlink(dir.join("folder"), dir.join("to-folder")).unwrap();
        std::os::unix::fs::symlink(dir.join("missing"), dir.join("dangling")).unwrap();
        fs::write(dir.join("caf\u{e9}"), b"x").unwrap();

        let mut listed = Vec::new();
        read_dir_stats(&dir, true, |entry| {
            let (name, stat) = entry.unwrap();
            listed.push((name.to_os_string(), stat.unwrap()));
            ControlFlow::Continue(())
        })
        .unwrap();
        let expected: Vec<(OsString, Stat)> = fs::read_dir(&dir)
            .unwrap()
            .map(|e| {
                let name = e.unwrap().file_name();
                let stat = Stat::of(&fs::symlink_metadata(dir.join(&name)).unwrap());
                (name, stat)
            })
            .collect();
        fs::remove_dir_all(&dir).unwrap();

        listed.sort_by(|a, b| a.0.cmp(&b.0));
        let mut expected = expected;
        expected.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(listed, expected);
    }

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    #[test]
    fn read_dir_stats_does_not_follow_a_folder_swapped_for_a_symlink() {
        let dir = std::env::temp_dir().join(format!("dclean-swap-{}", std::process::id()));
        fs::create_dir_all(dir.join("real")).unwrap();
        fs::write(dir.join("real/file"), b"x").unwrap();
        // `link` stands for a folder that the scan read as a real folder and that became a symlink.
        std::os::unix::fs::symlink(dir.join("real"), dir.join("link")).unwrap();
        let list =
            |nofollow| read_dir_stats(&dir.join("link"), nofollow, |_| ControlFlow::Continue(()));

        let below_root = list(true);
        let root = list(false);
        fs::remove_dir_all(&dir).unwrap();

        // With O_DIRECTORY, Linux refuses the symlink with ENOTDIR rather than ELOOP.
        assert!(
            below_root.is_err(),
            "a folder swapped for a symlink is not followed"
        );
        assert!(root.is_ok(), "a symlinked scan root still lists its target");
    }
}
