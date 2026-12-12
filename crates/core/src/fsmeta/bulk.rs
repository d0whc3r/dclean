//! The macOS listing of a folder: `getattrlistbulk(2)` returns the name and the stat of many entries
//! in one call, where `read_dir` and one `lstat` for each entry make one call per entry (#113).
//! rustix does not wrap the call, so its one statement allows unsafe code. The parse of the
//! returned buffer is safe code with bounds checks.

use std::cell::RefCell;
use std::ffi::OsStr;
use std::io;
use std::ops::ControlFlow;
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use libc::{
    ATTR_BIT_MAP_COUNT, ATTR_CMN_DEVID, ATTR_CMN_FILEID, ATTR_CMN_FLAGS, ATTR_CMN_MODTIME,
    ATTR_CMN_NAME, ATTR_CMN_OBJTYPE, ATTR_CMN_RETURNED_ATTRS, ATTR_DIR_ALLOCSIZE,
    ATTR_DIR_MOUNTSTATUS, ATTR_FILE_ALLOCSIZE, ATTR_FILE_LINKCOUNT, DIR_MNTSTATUS_MNTPOINT,
    FSOPT_PACK_INVAL_ATTRS, attrgroup_t, attrlist,
};
use rustix::fs::{AtFlags, FileType};

use super::{BLOCK, Stat, imp::counts_links, mtime_secs};
use crate::measure::SF_DATALESS;

const COMMON: attrgroup_t = ATTR_CMN_RETURNED_ATTRS
    | ATTR_CMN_NAME
    | ATTR_CMN_DEVID
    | ATTR_CMN_OBJTYPE
    | ATTR_CMN_MODTIME
    | ATTR_CMN_FLAGS
    | ATTR_CMN_FILEID;
const DIR: attrgroup_t = ATTR_DIR_MOUNTSTATUS | ATTR_DIR_ALLOCSIZE;
const FILE: attrgroup_t = ATTR_FILE_LINKCOUNT | ATTR_FILE_ALLOCSIZE;

/// The `fsobj_type_t` values of `<sys/vnode.h>`.
const VREG: u32 = 1;
const VDIR: u32 = 2;

/// The bytes of the buffer of a listing, the size that disktree uses. It is on the heap: on the
/// stack, an inlined copy puts it in each frame of the recursive scan, and a deep tree overflows.
const BUF_LEN: usize = 64 * 1024;

thread_local! {
    /// One buffer for each thread, allocated and zeroed once: an allocation for each listing cost
    /// CPU on a tree of many small folders. `getattrlistbulk` overwrites it on each call.
    static BUF: RefCell<Vec<u8>> = RefCell::new(vec![0u8; BUF_LEN]);
}

/// Lists the folder `path` and reads the [`Stat`] of each entry, with the contract of
/// `fsmeta::read_dir_stats` on the other platforms. `nofollow` refuses to open `path` when it is a
/// symlink, as on Linux.
pub(crate) fn read_dir_stats(
    path: &Path,
    nofollow: bool,
    mut each: impl FnMut(io::Result<(&OsStr, io::Result<Stat>)>) -> ControlFlow<()>,
) -> io::Result<()> {
    use rustix::fs::{Mode, OFlags};

    // ponytail: O_NOFOLLOW protects only the last component of `path`, as on Linux.
    let mut flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC;
    if nofollow {
        flags |= OFlags::NOFOLLOW;
    }
    let dir = super::open_dir(path, || Ok(rustix::fs::open(path, flags, Mode::empty())?))?;
    let mut attrs = attrlist {
        bitmapcount: ATTR_BIT_MAP_COUNT,
        reserved: 0,
        commonattr: COMMON,
        volattr: 0,
        dirattr: DIR,
        fileattr: FILE,
        forkattr: 0,
    };
    BUF.with(|cell| {
        // The scan lists a folder and collects its subfolders before it scans them, so no listing
        // runs inside the callback and the buffer of the thread is free. A callback that lists
        // another folder before it returns gets a fresh buffer.
        let mut fresh;
        let mut held = cell.try_borrow_mut();
        let buf: &mut [u8] = match &mut held {
            Ok(buf) => buf,
            Err(_) => {
                fresh = vec![0u8; BUF_LEN];
                &mut fresh
            }
        };
        let mut first = true;
        loop {
            #[allow(unsafe_code)]
            // SAFETY: `dir` is an open folder for the whole call, `attrs` is a valid `attrlist`, and
            // the kernel writes at most `buf.len()` bytes into `buf`, which lives through the call.
            let count = unsafe {
                libc::getattrlistbulk(
                    dir.as_raw_fd(),
                    (&raw mut attrs).cast(),
                    buf.as_mut_ptr().cast(),
                    buf.len(),
                    u64::from(FSOPT_PACK_INVAL_ATTRS),
                )
            };
            let Ok(count) = usize::try_from(count) else {
                let e = io::Error::last_os_error();
                // A folder that can be read but not searched (mode 444) lists with `readdir`, but
                // `getattrlistbulk` refuses it whole.
                if first && e.kind() == io::ErrorKind::PermissionDenied {
                    return list_with_readdir(&dir, each);
                }
                // A listing ends at its first error, as std's ReadDir does.
                let _ = each(Err(e));
                return Ok(());
            };
            first = false;
            if count == 0 || each_entry(&dir, buf, count, &mut each).is_break() {
                return Ok(());
            }
        }
    })
}

/// Gives each of the `count` entries in `buf` to `each`. It breaks when `each` breaks, or after it
/// reports a malformed entry, which ends the listing.
fn each_entry(
    dir: &OwnedFd,
    buf: &[u8],
    count: usize,
    each: &mut impl FnMut(io::Result<(&OsStr, io::Result<Stat>)>) -> ControlFlow<()>,
) -> ControlFlow<()> {
    let mut rest = buf;
    for _ in 0..count {
        let parsed = split_entry(rest).and_then(|(entry, tail)| {
            rest = tail;
            parse(entry)
        });
        let Some((name, stat)) = parsed else {
            let _ = each(Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "getattrlistbulk returned a malformed entry",
            )));
            return ControlFlow::Break(());
        };
        // `parse` gives no stat for an entry that lacks an attribute, which a file system can
        // leave out and which an entry that the kernel could not read lacks, and for a mount
        // point, whose attributes are those of the folder under the mount. `fstatat` reads the
        // entry, crosses the mount, and reports the error of the entry as `DirEntry::metadata`
        // does. It is rare, so it logs nothing.
        let stat = stat.map_or_else(|| stat_at(dir, name), Ok);
        if each(Ok((name, stat))).is_break() {
            return ControlFlow::Break(());
        }
    }
    ControlFlow::Continue(())
}

/// Lists the open folder `dir` with `readdir`, and reads each entry with `fstatat`, for a folder
/// that `getattrlistbulk` refuses. It uses the open folder, so a folder swapped since the open is
/// not read.
fn list_with_readdir(
    dir: &OwnedFd,
    mut each: impl FnMut(io::Result<(&OsStr, io::Result<Stat>)>) -> ControlFlow<()>,
) -> io::Result<()> {
    // `Dir::read_from` opens "." again, which needs the search permission that this folder lacks.
    // A copy of `dir` shares its position, which is still at the start, and nothing else reads
    // from that position: `fstatat` does not use it.
    for entry in rustix::fs::Dir::new(rustix::io::dup(dir)?)? {
        let entry = match entry {
            Ok(entry) => entry,
            Err(e) => {
                let _ = each(Err(e.into()));
                break;
            }
        };
        let name = OsStr::from_bytes(entry.file_name().to_bytes());
        if matches!(name.as_bytes(), b"." | b"..") {
            continue;
        }
        if each(Ok((name, stat_at(dir, name)))).is_break() {
            break;
        }
    }
    Ok(())
}

/// The [`Stat`] of the entry `name` of the open folder `dir`, not following a symlink.
fn stat_at(dir: &OwnedFd, name: &OsStr) -> io::Result<Stat> {
    let st = rustix::fs::statat(dir, name, AtFlags::SYMLINK_NOFOLLOW)?;
    let kind = FileType::from_raw_mode(st.st_mode);
    let is_dir = kind.is_dir();
    Ok(Stat {
        is_dir,
        is_file: kind.is_file(),
        dataless: st.st_flags & SF_DATALESS != 0,
        mtime: mtime_secs(st.st_mtime),
        // As std reads `st_dev`: a sign extension of the `dev_t`.
        dev: st.st_dev as u64,
        ino: st.st_ino,
        link: counts_links(is_dir, u64::from(st.st_nlink)).then_some(st.st_ino),
        disk_bytes: u64::try_from(st.st_blocks).unwrap_or(0) * BLOCK,
    })
}

/// Splits the first entry off `buf`: its length is its first 4 bytes, and it must fit in `buf`.
fn split_entry(buf: &[u8]) -> Option<(&[u8], &[u8])> {
    let len = usize::try_from(u32::from_ne_bytes(buf.get(..4)?.try_into().ok()?)).ok()?;
    if len < 4 || len > buf.len() {
        return None;
    }
    Some(buf.split_at(len))
}

/// Reads fixed-size fields of one entry in order, each within the entry.
struct Fields<'a> {
    entry: &'a [u8],
    pos: usize,
}

impl Fields<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let bytes = self.entry.get(self.pos..self.pos.checked_add(N)?)?;
        self.pos += N;
        bytes.try_into().ok()
    }

    fn u32(&mut self) -> Option<u32> {
        self.take().map(u32::from_ne_bytes)
    }

    fn i64(&mut self) -> Option<i64> {
        self.take().map(i64::from_ne_bytes)
    }
}

/// The name and the stat of one entry. The stat is `None` when the entry lacks an attribute that it
/// needs, and for a mount point. With `FSOPT_PACK_INVAL_ATTRS`, each requested attribute of the
/// kind of the entry has its place, in the order of its bit, with a default value when the
/// returned set does not hold it.
fn parse(entry: &[u8]) -> Option<(&OsStr, Option<Stat>)> {
    let mut f = Fields { entry, pos: 4 };
    // The returned `attribute_set_t`: common, volume, folder, file, and fork attributes.
    let returned_common = f.u32()?;
    let _volume = f.u32()?;
    let returned_dir = f.u32()?;
    let returned_file = f.u32()?;
    let _fork = f.u32()?;
    // An `attrreference_t`: the offset of the name from the reference itself, and its length with
    // the trailing NUL.
    let name_at = f.pos;
    let offset = usize::try_from(i32::from_ne_bytes(f.take()?)).ok()?;
    let len = usize::try_from(f.u32()?).ok()?;
    let start = name_at.checked_add(offset)?;
    let name = entry.get(start..start.checked_add(len)?)?;
    let name = name.split(|&b| b == 0).next()?;
    let name = OsStr::from_bytes(name);

    let dev = i32::from_ne_bytes(f.take()?);
    let kind = f.u32()?;
    let mtime = f.i64()?;
    let _mtime_nsec = f.i64()?;
    let flags = f.u32()?;
    let ino = u64::from_ne_bytes(f.take()?);
    // The folder attributes follow for a folder, and the file attributes for any other entry.
    // `getattrlistbulk` does not cross a mount, so a mount point has the attributes of the folder
    // under the mount, with the device of the parent; the scan needs the device of the mount.
    let is_dir = kind == VDIR;
    let (nlink, alloc, complete) = if is_dir {
        let mount = f.u32()?;
        let alloc = f.i64()?;
        let complete = returned_dir & DIR == DIR && mount & DIR_MNTSTATUS_MNTPOINT == 0;
        (0, alloc, complete)
    } else {
        (f.u32()?, f.i64()?, returned_file & FILE == FILE)
    };
    let complete = complete && returned_common & COMMON == COMMON;
    let stat = complete.then(|| Stat {
        is_dir,
        is_file: kind == VREG,
        dataless: flags & SF_DATALESS != 0,
        mtime: mtime_secs(mtime),
        // As std reads `st_dev`: a sign extension of the `dev_t`.
        dev: dev as u64,
        ino,
        link: counts_links(is_dir, u64::from(nlink)).then_some(ino),
        // `st_blocks` is the allocated size rounded up to whole blocks.
        disk_bytes: u64::try_from(alloc).unwrap_or(0).div_ceil(BLOCK) * BLOCK,
    });
    Some((name, stat))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;
    use std::fs;
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::path::PathBuf;

    fn temp(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dclean-bulk-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn bulk_matches_symlink_metadata() {
        let dir = temp("match");
        fs::create_dir(dir.join("folder")).unwrap();
        fs::write(dir.join("empty"), b"").unwrap();
        fs::write(dir.join("file"), vec![7u8; 10_000]).unwrap();
        fs::hard_link(dir.join("file"), dir.join("hardlink")).unwrap();
        symlink(dir.join("file"), dir.join("to-file")).unwrap();
        symlink(dir.join("folder"), dir.join("to-folder")).unwrap();
        symlink(dir.join("missing"), dir.join("dangling")).unwrap();
        fs::write(dir.join("caf\u{e9} \u{65e5}\u{672c}"), b"x").unwrap();

        let mut listed = Vec::new();
        read_dir_stats(&dir, true, |entry| {
            let (name, stat) = entry.unwrap();
            listed.push((name.to_os_string(), stat.unwrap()));
            ControlFlow::Continue(())
        })
        .unwrap();
        let mut expected: Vec<(OsString, Stat)> = fs::read_dir(&dir)
            .unwrap()
            .map(|e| {
                let name = e.unwrap().file_name();
                let stat = Stat::of(&fs::symlink_metadata(dir.join(&name)).unwrap());
                (name, stat)
            })
            .collect();
        fs::remove_dir_all(&dir).unwrap();

        listed.sort_by(|a, b| a.0.cmp(&b.0));
        expected.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(listed, expected);
    }

    /// One entry named "a" with the flags of a cloud-only (dataless) entry, as the kernel packs it.
    /// `dir` and `file` are the returned sets of the folder and the file attributes, and `field` is
    /// the `u32` of the entry kind: the mount status of a folder, or the link count of a file. A
    /// test cannot make a real dataless entry without a File Provider.
    fn dataless_entry(kind: u32, dir: attrgroup_t, file: attrgroup_t, field: u32) -> Vec<u8> {
        let mut entry = Vec::new();
        entry.extend(84u32.to_ne_bytes());
        for group in [COMMON, 0, dir, file, 0] {
            entry.extend(group.to_ne_bytes());
        }
        entry.extend(56i32.to_ne_bytes()); // The name is at byte 80, 56 bytes after this field.
        entry.extend(2u32.to_ne_bytes());
        entry.extend(1i32.to_ne_bytes());
        entry.extend(kind.to_ne_bytes());
        entry.extend([0; 16]);
        entry.extend(SF_DATALESS.to_ne_bytes());
        entry.extend(7u64.to_ne_bytes());
        entry.extend(field.to_ne_bytes());
        entry.extend(0i64.to_ne_bytes());
        entry.extend(b"a\0\0\0");
        entry
    }

    #[test]
    fn bulk_reads_the_dataless_flag() {
        let entry = dataless_entry(VREG, 0, FILE, 1);

        let (name, stat) = parse(&entry).unwrap();

        assert_eq!(
            (name, stat.map(|s| (s.is_file, s.dataless))),
            (OsStr::new("a"), Some((true, true)))
        );
    }

    #[test]
    fn bulk_reads_the_dataless_flag_of_a_folder() {
        let entry = dataless_entry(VDIR, DIR, 0, 0);

        let (name, stat) = parse(&entry).unwrap();

        assert_eq!(
            (name, stat.map(|s| (s.is_dir, s.dataless))),
            (OsStr::new("a"), Some((true, true)))
        );
    }

    #[test]
    fn bulk_parses_entries_without_the_fallback() {
        let dir = temp("parsed");
        for name in ["a", "b", "c"] {
            fs::write(dir.join(name), b"x").unwrap();
        }

        // The batch holds the three entries before the callback runs. The callback removes them,
        // so an `fstatat` of a later entry, the fallback, gets NotFound.
        let mut stats = Vec::new();
        read_dir_stats(&dir, true, |entry| {
            if stats.is_empty() {
                for name in ["a", "b", "c"] {
                    fs::remove_file(dir.join(name)).unwrap();
                }
            }
            stats.push(entry.unwrap().1.map_err(|e| e.kind()).map(|s| s.is_file));
            ControlFlow::Continue(())
        })
        .unwrap();
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(stats, [Ok(true), Ok(true), Ok(true)]);
    }

    #[test]
    fn bulk_lists_a_folder_without_search_permission() {
        let dir = temp("unsearchable");
        let folder = dir.join("folder");
        fs::create_dir(&folder).unwrap();
        fs::write(folder.join("file"), b"x").unwrap();
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o444)).unwrap();

        let mut listed = Vec::new();
        let result = read_dir_stats(&folder, true, |entry| {
            let (name, stat) = entry.unwrap();
            listed.push((name.to_os_string(), stat.map_err(|e| e.kind())));
            ControlFlow::Continue(())
        });
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o755)).unwrap();
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(
            (result.map_err(|e| e.kind()), listed),
            (
                Ok(()),
                vec![(OsString::from("file"), Err(io::ErrorKind::PermissionDenied))]
            )
        );
    }

    #[test]
    fn bulk_lists_more_entries_than_one_batch() {
        let dir = temp("batches");
        for i in 0..2000 {
            fs::write(dir.join(format!("entry-{i}")), b"").unwrap();
        }

        let mut count = 0;
        read_dir_stats(&dir, true, |entry| {
            entry.unwrap().1.unwrap();
            count += 1;
            ControlFlow::Continue(())
        })
        .unwrap();
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(count, 2000);
    }

    #[test]
    fn bulk_lists_a_folder_inside_the_callback() {
        let dir = temp("nested");
        fs::create_dir(dir.join("inner")).unwrap();
        fs::write(dir.join("inner/file"), b"x").unwrap();

        let mut inner = Vec::new();
        read_dir_stats(&dir, true, |entry| {
            let (name, _) = entry.unwrap();
            read_dir_stats(&dir.join(name), true, |e| {
                inner.push(e.unwrap().0.to_os_string());
                ControlFlow::Continue(())
            })
            .unwrap();
            ControlFlow::Continue(())
        })
        .unwrap();
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(inner, ["file"]);
    }

    #[test]
    fn bulk_reports_the_dev_of_a_mount_point() {
        let mut dev = None;
        read_dir_stats(Path::new("/"), true, |entry| {
            let (name, stat) = entry.unwrap();
            if name == "dev" {
                dev = Some(stat.unwrap().dev);
            }
            ControlFlow::Continue(())
        })
        .unwrap();

        assert_eq!(
            dev,
            Some(Stat::of(&fs::symlink_metadata("/dev").unwrap()).dev)
        );
    }

    #[test]
    fn bulk_reports_an_unreadable_folder() {
        let dir = temp("unreadable");
        let locked = dir.join("locked");
        fs::create_dir(&locked).unwrap();
        fs::write(locked.join("file"), b"x").unwrap();
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
        let list = |p: &Path| read_dir_stats(p, true, |_| ControlFlow::Continue(()));

        let locked_result = list(&locked).map_err(|e| e.kind());
        let missing_result = list(&dir.join("missing")).map_err(|e| e.kind());
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(
            (locked_result, missing_result),
            (
                Err(io::ErrorKind::PermissionDenied),
                Err(io::ErrorKind::NotFound)
            )
        );
    }
}
