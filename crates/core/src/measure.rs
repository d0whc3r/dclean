//! Logical size, disk usage, and reclaimable space of candidates, measured without a tree.

use std::collections::HashMap;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

/// Why a measure can differ from what a cleanup frees.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, specta::Type,
)]
#[serde(rename_all = "snake_case")]
pub enum SizeNote {
    /// A file has a hard link outside the measured paths: its blocks stay after the cleanup.
    HardLinks,
    /// A file has holes: its logical size is above its disk usage.
    Sparse,
    /// The filesystem compresses a file: its logical size is above its disk usage.
    Compressed,
    /// The filesystem can share blocks between files (clones, reflinks, snapshots).
    Clones,
    /// An entry could not be read: its bytes are not in the totals.
    Unreadable,
}

impl SizeNote {
    /// True when the note makes the reclaimable bytes an estimate.
    pub fn is_estimate(self) -> bool {
        matches!(self, Self::Clones | Self::Unreadable)
    }

    /// A short reason for the CLI and the TUI.
    pub fn reason(self) -> &'static str {
        match self {
            Self::HardLinks => "hard links outside keep blocks",
            Self::Sparse => "sparse files hold holes",
            Self::Compressed => "the filesystem compresses files",
            Self::Clones => "the filesystem can share blocks",
            Self::Unreadable => "some entries could not be read",
        }
    }
}

const ALL_NOTES: [SizeNote; 5] = [
    SizeNote::HardLinks,
    SizeNote::Sparse,
    SizeNote::Compressed,
    SizeNote::Clones,
    SizeNote::Unreadable,
];

/// The three sizes of one or more paths, in bytes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Measure {
    /// The sum of the file sizes (st_size).
    pub logical_bytes: u64,
    /// The allocated size on disk (st_blocks * 512), each hard-linked file once.
    pub disk_bytes: u64,
    /// The disk usage that a removal of all the paths frees.
    pub reclaimable_bytes: u64,
    /// Sorted, each note once.
    pub notes: Vec<SizeNote>,
}

impl Measure {
    pub fn estimated(&self) -> bool {
        self.notes.iter().any(|n| n.is_estimate())
    }
}

/// Measures `path`. Does not follow symlinks and does not cross mount points.
pub fn measure(path: &Path) -> Measure {
    measure_paths(std::slice::from_ref(&path.to_path_buf()))
}

/// Measures the union of `paths` in one walk: a repeated path and a path inside another one
/// count once, and a hard-linked file is reclaimable only when all its links are inside.
// ponytail: a second walk after the scan costs time, not memory per node; keep the three sizes in the tree only if this walk is too slow.
pub fn measure_paths(paths: &[PathBuf]) -> Measure {
    let mut roots: Vec<&PathBuf> = paths.iter().collect();
    roots.sort();
    let mut kept: Vec<&PathBuf> = Vec::new();
    for root in roots {
        // Sorted by component, the paths inside a root come right after it.
        if !kept.last().is_some_and(|k| root.starts_with(k)) {
            kept.push(root);
        }
    }
    let walk = Walk::default();
    kept.par_iter().for_each(|root| walk.root(root));
    walk.finish()
}

/// `(dev, ino)` of a file with more than one link: `(nlink, links seen, disk bytes)`.
type Links = HashMap<(u64, u64), (u64, u64, u64)>;

#[derive(Default)]
struct Walk {
    links: Mutex<Links>,
    logical: AtomicU64,
    disk: AtomicU64,
    /// The disk bytes of the entries without other links.
    reclaimable: AtomicU64,
    notes: AtomicU8,
}

impl Walk {
    fn note(&self, note: SizeNote) {
        self.notes.fetch_or(1 << note as u8, Ordering::Relaxed);
    }

    fn root(&self, path: &Path) {
        if clones_possible(fs_type(path).as_deref()) {
            self.note(SizeNote::Clones);
        }
        match fs::symlink_metadata(path) {
            Ok(meta) => self.entry(path, &meta, meta.dev()),
            Err(_) => self.note(SizeNote::Unreadable),
        }
    }

    fn entry(&self, path: &Path, meta: &fs::Metadata, dev: u64) {
        let disk = meta.blocks() * 512;
        if meta.is_dir() {
            self.disk.fetch_add(disk, Ordering::Relaxed);
            self.reclaimable.fetch_add(disk, Ordering::Relaxed);
            self.dir(path, dev);
            return;
        }
        if compressed(meta) {
            self.note(SizeNote::Compressed);
        } else if meta.len() > disk {
            self.note(SizeNote::Sparse);
        }
        if meta.nlink() > 1 {
            let mut links = self.links.lock().unwrap();
            let link = links
                .entry((meta.dev(), meta.ino()))
                .or_insert((meta.nlink(), 0, disk));
            link.1 += 1;
            if link.1 > 1 {
                return;
            }
        } else {
            self.reclaimable.fetch_add(disk, Ordering::Relaxed);
        }
        self.logical.fetch_add(meta.len(), Ordering::Relaxed);
        self.disk.fetch_add(disk, Ordering::Relaxed);
    }

    fn dir(&self, path: &Path, dev: u64) {
        let Ok(entries) = fs::read_dir(path) else {
            self.note(SizeNote::Unreadable);
            return;
        };
        let mut subdirs = Vec::new();
        for entry in entries {
            // DirEntry::metadata does not follow symlinks.
            let Some((path, meta)) = entry.and_then(|e| Ok((e.path(), e.metadata()?))).ok() else {
                self.note(SizeNote::Unreadable);
                continue;
            };
            if !meta.is_dir() {
                self.entry(&path, &meta, dev);
            } else if meta.dev() == dev {
                subdirs.push((path, meta));
            }
        }
        subdirs
            .into_par_iter()
            .for_each(|(p, m)| self.entry(&p, &m, dev));
    }

    fn finish(self) -> Measure {
        let mut reclaimable = self.reclaimable.into_inner();
        let mut bits = self.notes.into_inner();
        for (nlink, seen, disk) in self.links.into_inner().unwrap().into_values() {
            if seen >= nlink {
                reclaimable += disk;
            } else {
                bits |= 1 << SizeNote::HardLinks as u8;
            }
        }
        Measure {
            logical_bytes: self.logical.into_inner(),
            disk_bytes: self.disk.into_inner(),
            reclaimable_bytes: reclaimable,
            notes: ALL_NOTES
                .into_iter()
                .filter(|&n| bits & (1 << n as u8) != 0)
                .collect(),
        }
    }
}

/// True when a filesystem of type `fs_type` can share blocks between files, or when the type is
/// unknown (`None`).
// ponytail: the type of the filesystem, not the file, decides; ask each file (getattrlist EF_MAY_SHARE_BLOCKS on macOS, FIEMAP on Linux) when unsafe code or a new crate is fine.
fn clones_possible(fs_type: Option<&str>) -> bool {
    fs_type.is_none_or(|t| matches!(t, "apfs" | "btrfs" | "xfs" | "zfs" | "bcachefs"))
}

/// The type of the filesystem of `path`, for example "apfs"; `None` when statfs fails.
#[cfg(target_os = "macos")]
fn fs_type(path: &Path) -> Option<String> {
    let st = rustix::fs::statfs(path).ok()?;
    let name: Vec<u8> = st
        .f_fstypename
        .iter()
        .take_while(|&&c| c != 0)
        .map(|&c| c as u8)
        .collect();
    Some(String::from_utf8_lossy(&name).into_owned())
}

#[cfg(not(target_os = "macos"))]
fn fs_type(path: &Path) -> Option<String> {
    let st = rustix::fs::statfs(path).ok()?;
    // The magic numbers of linux/magic.h.
    let name = match st.f_type as u32 {
        0x9123_683E => "btrfs",
        0x5846_5342 => "xfs",
        0x2FC1_2FC1 => "zfs",
        0xCA45_1A4E => "bcachefs",
        _ => "other",
    };
    Some(name.into())
}

#[cfg(target_os = "macos")]
fn compressed(meta: &fs::Metadata) -> bool {
    use std::os::macos::fs::MetadataExt;
    const UF_COMPRESSED: u32 = 0x20;
    meta.st_flags() & UF_COMPRESSED != 0
}

#[cfg(not(target_os = "macos"))]
fn compressed(_: &fs::Metadata) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("dclean-measure-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn disk_of(path: &Path) -> u64 {
        fs::metadata(path).unwrap().blocks() * 512
    }

    #[test]
    fn measure_hard_links_count_once_and_outside_links_are_not_reclaimable() {
        let dir = temp("links");
        fs::create_dir_all(dir.join("inside")).unwrap();
        fs::create_dir_all(dir.join("shared")).unwrap();
        fs::write(dir.join("inside/a"), vec![1u8; 64 * 1024]).unwrap();
        fs::hard_link(dir.join("inside/a"), dir.join("inside/b")).unwrap();
        let file = disk_of(&dir.join("inside/a"));

        let inside = measure(&dir.join("inside"));
        assert_eq!(inside.logical_bytes, 64 * 1024, "the pair counts once");
        assert!((file..2 * file).contains(&inside.disk_bytes), "{inside:?}");
        assert_eq!(inside.reclaimable_bytes, inside.disk_bytes);
        assert!(!inside.notes.contains(&SizeNote::HardLinks));

        fs::write(dir.join("shared/c"), vec![1u8; 64 * 1024]).unwrap();
        fs::hard_link(dir.join("shared/c"), dir.join("outside")).unwrap();
        let shared = measure(&dir.join("shared"));
        assert!(shared.disk_bytes >= file, "{shared:?}");
        assert!(shared.reclaimable_bytes < file, "{shared:?}");
        assert!(shared.notes.contains(&SizeNote::HardLinks));

        // Both links measured together are reclaimable; a nested path counts once.
        let both = measure_paths(&[
            dir.join("shared"),
            dir.join("outside"),
            dir.join("shared/c"),
        ]);
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(both.logical_bytes, 64 * 1024);
        assert_eq!(both.reclaimable_bytes, both.disk_bytes);
        assert!(!both.notes.contains(&SizeNote::HardLinks));
        assert_eq!(std::mem::size_of::<crate::tree::Node>(), 40);
    }

    #[test]
    fn measure_notes_sparse_file_has_logical_above_disk() {
        let dir = temp("sparse");
        fs::File::create(dir.join("holes"))
            .unwrap()
            .set_len(64 << 20)
            .unwrap();
        let m = measure(&dir);
        fs::remove_dir_all(&dir).unwrap();
        assert!(m.logical_bytes > m.disk_bytes, "{m:?}");
        assert!(m.notes.contains(&SizeNote::Sparse), "{m:?}");
    }

    #[test]
    fn measure_notes_unreadable_entry_is_an_estimate() {
        use std::os::unix::fs::PermissionsExt;
        let dir = temp("unreadable");
        fs::create_dir_all(dir.join("closed")).unwrap();
        fs::write(dir.join("closed/f"), vec![1u8; 8192]).unwrap();
        fs::write(dir.join("open"), vec![1u8; 8192]).unwrap();
        // Root reads every folder, so the denial cannot happen.
        if fs::metadata(&dir).unwrap().uid() == 0 {
            fs::remove_dir_all(&dir).unwrap();
            return;
        }
        fs::set_permissions(dir.join("closed"), fs::Permissions::from_mode(0o000)).unwrap();
        let m = measure(&dir);
        fs::set_permissions(dir.join("closed"), fs::Permissions::from_mode(0o755)).unwrap();
        fs::remove_dir_all(&dir).unwrap();
        assert!(m.notes.contains(&SizeNote::Unreadable), "{m:?}");
        assert!(m.estimated());
        assert!(m.logical_bytes >= 8192, "the readable bytes stay: {m:?}");
        assert!(measure(&dir).notes.contains(&SizeNote::Unreadable));
    }

    #[test]
    fn measure_notes_clone_capable_filesystem_is_an_estimate() {
        for fs_type in ["apfs", "btrfs", "xfs", "zfs", "bcachefs"] {
            assert!(clones_possible(Some(fs_type)), "{fs_type}");
        }
        assert!(clones_possible(None), "a failed statfs is an estimate");
        assert!(!clones_possible(Some("ext4")));

        let dir = temp("clones");
        let m = measure(&dir);
        let here = fs_type(&dir);
        fs::remove_dir_all(&dir).unwrap();
        let possible = clones_possible(here.as_deref());
        assert_eq!(m.notes.contains(&SizeNote::Clones), possible);
        assert_eq!(m.estimated(), possible);
        assert!(SizeNote::Clones.is_estimate() && !SizeNote::Sparse.is_estimate());
    }
}
