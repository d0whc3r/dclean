//! The facts of a file that the scan, the measure, and the cleanup read besides std: the device,
//! the identity, the hard links, the bytes on disk, and the change time. Unix reads them from
//! `stat`. Windows reads the identity from an open handle, because std has no stable volume serial
//! number or file index there.

use std::fs::{File, Metadata};
use std::io;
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
    if path.components().count() > SERIAL_OPEN_DEPTH {
        static OPEN: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _one = OPEN.lock().unwrap();
        return std::fs::read_dir(path);
    }
    std::fs::read_dir(path)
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
        meta.blocks() * 512
    }

    pub fn hard_link(meta: &Metadata) -> Option<((u64, u64), u64)> {
        (!meta.is_dir() && meta.nlink() > 1).then(|| ((meta.dev(), meta.ino()), meta.nlink()))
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

    pub fn identity(path: &Path, _: &Metadata) -> io::Result<(u64, u64)> {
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
