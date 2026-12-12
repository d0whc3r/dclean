//! Logical size, disk usage, and reclaimable space of candidates, measured without a tree.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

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
    /// The filesystem can share blocks between files (clones, reflinks).
    Clones,
    /// An entry could not be read: its bytes are not in the totals.
    Unreadable,
    /// The volume has local snapshots: they keep the blocks of deleted files until they expire.
    Snapshots,
    /// A file or folder is in the cloud only (dataless): it takes no local space.
    CloudOnly,
}

impl SizeNote {
    /// True when the note makes the reclaimable bytes an estimate.
    pub fn is_estimate(self) -> bool {
        matches!(self, Self::Clones | Self::Unreadable | Self::Snapshots)
    }

    /// A short reason for the CLI and the TUI.
    pub fn reason(self) -> &'static str {
        match self {
            Self::HardLinks => "hard links outside keep blocks",
            Self::Sparse => "sparse files hold holes",
            Self::Compressed => "the filesystem compresses files",
            Self::Clones => "the filesystem can share blocks",
            Self::Unreadable => "some entries could not be read",
            Self::Snapshots => "local snapshots keep the blocks of deleted files until they expire",
            Self::CloudOnly => "cloud-only files take no local space",
        }
    }
}

const ALL_NOTES: [SizeNote; 7] = [
    SizeNote::HardLinks,
    SizeNote::Sparse,
    SizeNote::Compressed,
    SizeNote::Clones,
    SizeNote::Unreadable,
    SizeNote::Snapshots,
    SizeNote::CloudOnly,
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

/// Measures a path until the flag is set.
pub type MeasureFn = dyn Fn(&Path, &AtomicBool) -> Measure + Send + Sync;

/// A cancel flag that is never set, for the callers that cannot stop.
pub(crate) static NEVER: AtomicBool = AtomicBool::new(false);

/// Measures `path`. Does not follow symlinks and does not cross mount points: a folder on
/// another device, or a mount point in the mount table, such as a bind mount.
pub fn measure(path: &Path) -> Measure {
    measure_with(path, &NEVER)
}

/// Like [`measure`], and stops the walk soon after `cancel` is set, with partial sizes. Reads the
/// mount table once: see [`measure_or_note`].
pub fn measure_with(path: &Path, cancel: &AtomicBool) -> Measure {
    measure_or_note(path, crate::Mounts::read(), cancel)
}

/// Measures `path` with the mount table of `read`. When the table could not be read, the measure
/// logs the reason, has the [`SizeNote::Unreadable`] note, and skips only the folders on another
/// device, so its size can hold the bytes of a bind mount below the path.
pub fn measure_or_note(
    path: &Path,
    read: Result<crate::Mounts, crate::Error>,
    cancel: &AtomicBool,
) -> Measure {
    match read {
        Ok(mounts) => measure_in(path, &mounts, cancel),
        Err(e) => {
            eprintln!("dclean: {}: {e}", path.display());
            let mut m = walk(std::slice::from_ref(&path.to_path_buf()), None, cancel);
            m.notes.push(SizeNote::Unreadable);
            m.notes.sort();
            m.notes.dedup();
            m
        }
    }
}

/// Like [`measure_with`], with the mount table `mounts`, which the caller has read already.
pub fn measure_in(path: &Path, mounts: &crate::Mounts, cancel: &AtomicBool) -> Measure {
    walk(
        std::slice::from_ref(&path.to_path_buf()),
        Some(mounts),
        cancel,
    )
}

/// Measures the union of `paths` in one walk, with the mount table `mounts`: a repeated path and
/// a path inside another one count once, and a hard-linked file is reclaimable only when all its
/// links are inside.
// ponytail: a second walk after the scan costs time, not memory per node; keep the three sizes in the tree only if this walk is too slow.
pub fn measure_paths(paths: &[PathBuf], mounts: &crate::Mounts) -> Measure {
    walk(paths, Some(mounts), &NEVER)
}

/// Walks `paths`. A folder that is a mount point of `mounts` is not entered; with no table, only
/// a folder on another device is not entered.
fn walk(paths: &[PathBuf], mounts: Option<&crate::Mounts>, cancel: &AtomicBool) -> Measure {
    let mut roots: Vec<&PathBuf> = paths.iter().collect();
    roots.sort();
    let mut kept: Vec<&PathBuf> = Vec::new();
    for root in roots {
        // Sorted by component, the paths inside a root come right after it.
        if !kept.last().is_some_and(|k| root.starts_with(k)) {
            kept.push(root);
        }
    }
    // A root that cannot be read has no mount points below it: its walk notes it as unreadable.
    let mounts = mounts.map_or_else(HashSet::new, |m| {
        kept.iter()
            .flat_map(|root| m.below(root).unwrap_or_default())
            .collect()
    });
    let walk = Walk {
        cancel,
        mounts,
        links: Mutex::default(),
        logical: AtomicU64::default(),
        disk: AtomicU64::default(),
        reclaimable: AtomicU64::default(),
        notes: AtomicU8::default(),
    };
    kept.par_iter().for_each(|root| walk.root(root));
    walk.finish()
}

/// `(dev, ino)` of a file with more than one link: `(nlink, links seen, disk bytes)`.
type Links = HashMap<(u64, u64), (u64, u64, u64)>;

struct Walk<'a> {
    cancel: &'a AtomicBool,
    /// The mount points below the roots, as the walk builds their paths.
    mounts: HashSet<PathBuf>,
    links: Mutex<Links>,
    logical: AtomicU64,
    disk: AtomicU64,
    /// The disk bytes of the entries without other links.
    reclaimable: AtomicU64,
    notes: AtomicU8,
}

impl Walk<'_> {
    fn note(&self, note: SizeNote) {
        self.notes.fetch_or(1 << note as u8, Ordering::Relaxed);
    }

    fn root(&self, path: &Path) {
        if clones_possible(fs_type(path).as_deref()) {
            self.note(SizeNote::Clones);
        }
        if local_snapshots_until(path, Path::new(TMUTIL), snapshot_cache(), self.cancel)
            .is_some_and(|n| n > 0)
        {
            self.note(SizeNote::Snapshots);
        }
        match fs::symlink_metadata(path) {
            Ok(meta) => self.entry(path, &meta, crate::fsmeta::dev(&meta)),
            Err(_) => self.note(SizeNote::Unreadable),
        }
    }

    fn entry(&self, path: &Path, meta: &fs::Metadata, dev: u64) {
        let disk = crate::fsmeta::disk_bytes(meta);
        if is_dataless(meta) {
            // Reading a dataless entry downloads it; its logical size is all it has here.
            self.note(SizeNote::CloudOnly);
            if !meta.is_dir() {
                self.logical.fetch_add(meta.len(), Ordering::Relaxed);
            }
            return;
        }
        if meta.is_dir() {
            self.disk.fetch_add(disk, Ordering::Relaxed);
            self.reclaimable.fetch_add(disk, Ordering::Relaxed);
            self.dir(path, dev);
            return;
        }
        if let Some(note) = file_note(st_flags(meta), meta.len(), disk) {
            self.note(note);
        }
        if let Some((key, nlink)) = crate::fsmeta::hard_link(meta) {
            let mut links = self.links.lock().unwrap();
            let link = links.entry(key).or_insert((nlink, 0, disk));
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
        if self.cancel.load(Ordering::Relaxed) {
            return;
        }
        let Ok(entries) = crate::fsmeta::read_dir(path) else {
            self.note(SizeNote::Unreadable);
            return;
        };
        let mut subdirs = Vec::new();
        for entry in entries {
            // A folder can hold millions of files.
            if self.cancel.load(Ordering::Relaxed) {
                return;
            }
            // DirEntry::metadata does not follow symlinks.
            let Some((path, meta)) = entry.and_then(|e| Ok((e.path(), e.metadata()?))).ok() else {
                self.note(SizeNote::Unreadable);
                continue;
            };
            if !meta.is_dir() {
                self.entry(&path, &meta, dev);
            } else if crate::fsmeta::dev(&meta) == dev && !self.mounts.contains(&path) {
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

/// Windows reports no filesystem type: NTFS has no clones that would make sizes count twice.
#[cfg(windows)]
fn fs_type(_: &Path) -> Option<String> {
    None
}

#[cfg(target_os = "linux")]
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

const UF_COMPRESSED: u32 = 0x20;
const SF_DATALESS: u32 = 0x4000_0000;

/// The note of a file from its `st_flags`, size, and bytes on disk: dataless wins over
/// compressed, and compressed over sparse.
fn file_note(flags: u32, len: u64, disk: u64) -> Option<SizeNote> {
    if flags & SF_DATALESS != 0 {
        Some(SizeNote::CloudOnly)
    } else if flags & UF_COMPRESSED != 0 {
        Some(SizeNote::Compressed)
    } else if len > disk {
        Some(SizeNote::Sparse)
    } else {
        None
    }
}

/// True when the content of the entry is in the cloud only (a File Provider dataless entry).
pub(crate) fn is_dataless(meta: &fs::Metadata) -> bool {
    st_flags(meta) & SF_DATALESS != 0
}

#[cfg(target_os = "macos")]
fn st_flags(meta: &fs::Metadata) -> u32 {
    std::os::macos::fs::MetadataExt::st_flags(meta)
}

#[cfg(not(target_os = "macos"))]
fn st_flags(_: &fs::Metadata) -> u32 {
    0
}

/// The highest folder above `canonical` on the same device: its mount point on Linux.
pub fn mount_point(canonical: &Path) -> &Path {
    let dev = |p: &Path| fs::metadata(p).map(|m| crate::fsmeta::dev(&m)).ok();
    let here = dev(canonical);
    canonical
        .ancestors()
        .take_while(|p| dev(p) == here)
        .last()
        .unwrap_or(canonical)
}

/// The mount point of the filesystem of `path`, as the kernel names it.
#[cfg(target_os = "macos")]
fn snapshot_mount(path: &Path) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStrExt;
    let st = rustix::fs::statfs(path).ok()?;
    let name: Vec<u8> = st
        .f_mntonname
        .iter()
        .take_while(|&&c| c != 0)
        .map(|&c| c as u8)
        .collect();
    Some(PathBuf::from(std::ffi::OsStr::from_bytes(&name)))
}

#[cfg(not(target_os = "macos"))]
fn snapshot_mount(path: &Path) -> Option<PathBuf> {
    Some(mount_point(&dunce::canonicalize(path).ok()?).to_path_buf())
}

/// When a snapshot count was taken, and the count.
type SnapshotEntry = (Instant, Option<u32>);

/// The number of local snapshots of the volume of `path`: `Some(0)` for none, `None` when the
/// filesystem has no snapshot analysis or the count fails.
pub fn local_snapshots(path: &Path) -> Option<u32> {
    local_snapshots_until(path, Path::new(TMUTIL), snapshot_cache(), &NEVER)
}

const TMUTIL: &str = "/usr/bin/tmutil";

/// The snapshot counts per device of [`local_snapshots`].
fn snapshot_cache() -> &'static Mutex<HashMap<u64, SnapshotEntry>> {
    // ponytail: a count is cached per device for 60 s, so a new or expired snapshot shows up to 60 s late; drop the cache if tmutil gets fast.
    static CACHE: OnceLock<Mutex<HashMap<u64, SnapshotEntry>>> = OnceLock::new();
    CACHE.get_or_init(Mutex::default)
}

/// Like [`local_snapshots`] with the program `tmutil` and the counts of `cache`, and kills
/// `tmutil` soon after `cancel` is set. A cancelled count is not cached.
fn local_snapshots_until(
    path: &Path,
    tmutil: &Path,
    cache: &Mutex<HashMap<u64, SnapshotEntry>>,
    cancel: &AtomicBool,
) -> Option<u32> {
    const TTL: Duration = Duration::from_secs(60);
    let dev = crate::fsmeta::dev(&fs::metadata(path).ok()?);
    if let Some(&(at, count)) = cache.lock().unwrap().get(&dev)
        && at.elapsed() < TTL
    {
        return count;
    }
    let count = snapshot_mount(path).and_then(|mount| {
        snapshot_count(fs_type(path).as_deref(), &mount, &|m| {
            list_snapshots(Command::new(tmutil), m, cancel)
        })
    });
    if !cancel.load(Ordering::Relaxed) {
        cache.lock().unwrap().insert(dev, (Instant::now(), count));
    }
    count
}

/// The output of `<tmutil> listlocalsnapshots <mount>`, until the time limit or the cancel.
fn list_snapshots(mut tmutil: Command, mount: &Path, cancel: &AtomicBool) -> Option<String> {
    tmutil.arg("listlocalsnapshots").arg(mount);
    run_until(tmutil, Duration::from_secs(2), cancel).ok()
}

/// Counts the snapshots of the filesystem of type `fs_type` mounted at `mount`. `tmutil` runs
/// `tmutil listlocalsnapshots` on an APFS mount and returns its output.
fn snapshot_count(
    fs_type: Option<&str>,
    mount: &Path,
    tmutil: &dyn Fn(&Path) -> Option<String>,
) -> Option<u32> {
    let entries = |dir: PathBuf| crate::fsmeta::read_dir(&dir).ok().map(|d| d.count() as u32);
    match fs_type? {
        "apfs" => Some(
            tmutil(mount)?
                .lines()
                .filter(|l| l.starts_with("com.apple.TimeMachine."))
                .count() as u32,
        ),
        "zfs" => entries(mount.join(".zfs/snapshot")),
        "btrfs" => entries(mount.join(".snapshots")),
        _ => None,
    }
}

/// Why [`run_with_timeout`] has no output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunError {
    /// The command did not start, exited with a failure, or printed text that is not UTF-8.
    Failed,
    /// The command ran past the limit and was killed.
    Timeout,
    /// The cancel flag was set while the command ran, and the command was killed.
    Cancelled,
}

/// The stdout of `cmd` when it exits with success within `limit`; kills it on a timeout.
pub fn run_with_timeout(cmd: Command, limit: Duration) -> Result<String, RunError> {
    run_until(cmd, limit, &NEVER)
}

/// Like [`run_with_timeout`], and kills the command soon after `cancel` is set.
pub(crate) fn run_until(
    mut cmd: Command,
    limit: Duration,
    cancel: &AtomicBool,
) -> Result<String, RunError> {
    let failed = |_| RunError::Failed;
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(failed)?;
    // A thread reads stdout while the command runs, so a full pipe never blocks the command.
    let mut stdout = child.stdout.take().ok_or(RunError::Failed)?;
    let (send, read) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut out = String::new();
        let _ = send.send(stdout.read_to_string(&mut out).map(|_| out));
    });
    let start = Instant::now();
    // The poll starts short, so a fast command such as `/sbin/mount` at the start of each scan
    // costs a few milliseconds, and grows to 20 ms for a long command.
    let mut poll = Duration::from_millis(1);
    loop {
        match child.try_wait().map_err(failed)? {
            Some(status) if status.success() => break,
            Some(_) => return Err(RunError::Failed),
            None if start.elapsed() >= limit || cancel.load(Ordering::Relaxed) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(if cancel.load(Ordering::Relaxed) {
                    RunError::Cancelled
                } else {
                    RunError::Timeout
                });
            }
            None => {
                std::thread::sleep(poll);
                poll = (poll * 2).min(Duration::from_millis(20));
            }
        }
    }
    // A process that the command started can keep stdout open after the exit: wait for the end
    // of the output only until the limit.
    read.recv_timeout(limit.saturating_sub(start.elapsed()))
        .map_err(|_| RunError::Timeout)?
        .map_err(failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = dunce::canonicalize(std::env::temp_dir())
            .unwrap()
            .join(format!("dclean-measure-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn disk_of(path: &Path) -> u64 {
        crate::fsmeta::disk_bytes(&fs::metadata(path).unwrap())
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
        let both = measure_paths(
            &[
                dir.join("shared"),
                dir.join("outside"),
                dir.join("shared/c"),
            ],
            &crate::Mounts::none(),
        );
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(both.logical_bytes, 64 * 1024);
        assert_eq!(both.reclaimable_bytes, both.disk_bytes);
        assert!(!both.notes.contains(&SizeNote::HardLinks));
        assert_eq!(std::mem::size_of::<crate::tree::Node>(), 40);
    }

    #[test]
    fn walk_skips_a_mount_point_folder() {
        let dir = temp("mount-point");
        fs::create_dir_all(dir.join("bind")).unwrap();
        fs::write(dir.join("own.bin"), b"x").unwrap();
        fs::write(dir.join("bind/on-mount.bin"), vec![1u8; 64 * 1024]).unwrap();
        let mounts = crate::Mounts(vec![PathBuf::from("/"), dir.join("bind")]);

        let m = measure_in(&dir, &mounts, &NEVER);
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(m.logical_bytes, 1, "{m:?}");
    }

    #[test]
    fn measure_or_note_without_a_mount_table_is_an_estimate() {
        let dir = temp("no-table");
        fs::write(dir.join("own.bin"), b"x").unwrap();
        let read = Err(crate::Error::Other("cannot read the mount table".into()));

        let m = measure_or_note(&dir, read, &NEVER);
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(m.logical_bytes, 1, "{m:?}");
        assert!(m.notes.contains(&SizeNote::Unreadable), "{m:?}");
        assert!(m.estimated());
    }

    /// A chain deeper than the serial open depth of `fsmeta::read_dir` (#139).
    #[test]
    fn measure_of_a_deep_chain_matches_the_scan() {
        let dir = temp("deep-chain");
        let mut folder = dir.clone();
        for d in 0..40 {
            folder.push(format!("d{d}"));
            fs::create_dir(&folder).unwrap();
            fs::write(folder.join("f"), [1u8; 64]).unwrap();
        }

        let m = measure(&dir);
        let tree = crate::tree::scan(&dir).unwrap();
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(tree.nodes.len(), 81, "the root, 40 folders, and 40 files");
        assert_eq!(m.logical_bytes, 40 * 64, "{m:?}");
        assert_eq!(m.disk_bytes, tree.nodes[0].size, "{m:?}");
        assert!(!m.notes.contains(&SizeNote::Unreadable), "{m:?}");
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

    #[cfg(unix)]
    #[test]
    fn measure_notes_unreadable_entry_is_an_estimate() {
        use std::os::unix::fs::MetadataExt;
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

    #[test]
    fn cloud_only_dataless_flag_wins_over_sparse_and_compressed() {
        let dataless = SF_DATALESS | UF_COMPRESSED;
        assert_eq!(file_note(dataless, 4096, 0), Some(SizeNote::CloudOnly));
        assert_eq!(file_note(SF_DATALESS, 4096, 0), Some(SizeNote::CloudOnly));
        assert_eq!(
            file_note(UF_COMPRESSED, 4096, 0),
            Some(SizeNote::Compressed)
        );
        assert_eq!(file_note(0, 4096, 0), Some(SizeNote::Sparse));
        assert_eq!(file_note(0, 4096, 4096), None);
    }

    #[test]
    fn cloud_only_note_is_not_an_estimate() {
        assert!(!SizeNote::CloudOnly.is_estimate());
        let m = Measure {
            logical_bytes: 4096,
            notes: vec![SizeNote::CloudOnly],
            ..Measure::default()
        };
        assert!(!m.estimated());
    }

    #[test]
    fn cloud_local_files_have_no_cloud_or_snapshot_note() {
        let dir = temp("local");
        fs::write(dir.join("f"), vec![1u8; 8192]).unwrap();
        let meta = fs::metadata(dir.join("f")).unwrap();
        let m = measure(&dir);
        let snapshots = local_snapshots(&dir);
        fs::remove_dir_all(&dir).unwrap();
        assert!(!is_dataless(&meta));
        assert!(!m.notes.contains(&SizeNote::CloudOnly), "{m:?}");
        // Snapshots belong to the volume: the note comes only from a positive count.
        assert_eq!(
            m.notes.contains(&SizeNote::Snapshots),
            snapshots.is_some_and(|n| n > 0)
        );
    }

    #[test]
    fn snapshot_count_parses_tmutil_output() {
        let out = "Snapshots for disk /:\ncom.apple.TimeMachine.2026-12-01-101010.local\n\
                   com.apple.TimeMachine.2026-12-01-111010.local\ncom.apple.os.update-1\n";
        let tmutil = |m: &Path| (m == Path::new("/")).then(|| out.to_string());
        assert_eq!(
            snapshot_count(Some("apfs"), Path::new("/"), &tmutil),
            Some(2)
        );
        let empty = |_: &Path| Some("Snapshots for disk /:\n".to_string());
        assert_eq!(
            snapshot_count(Some("apfs"), Path::new("/"), &empty),
            Some(0)
        );
        assert_eq!(
            snapshot_count(Some("apfs"), Path::new("/"), &|_| None),
            None
        );
    }

    #[test]
    fn snapshot_count_reads_zfs_and_snapper_folders() {
        let dir = temp("snapdirs");
        let no_tmutil = |_: &Path| -> Option<String> { panic!("tmutil runs on APFS only") };
        assert_eq!(snapshot_count(Some("btrfs"), &dir, &no_tmutil), None);
        assert_eq!(snapshot_count(Some("zfs"), &dir, &no_tmutil), None);
        fs::create_dir_all(dir.join(".zfs/snapshot/daily-1")).unwrap();
        fs::create_dir_all(dir.join(".zfs/snapshot/daily-2")).unwrap();
        fs::create_dir_all(dir.join(".snapshots/1")).unwrap();
        let zfs = snapshot_count(Some("zfs"), &dir, &no_tmutil);
        let btrfs = snapshot_count(Some("btrfs"), &dir, &no_tmutil);
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(zfs, Some(2));
        assert_eq!(btrfs, Some(1));
    }

    #[test]
    fn snapshot_unsupported_filesystem_is_unavailable() {
        let tmutil = |_: &Path| Some("com.apple.TimeMachine.x\n".to_string());
        for fs_type in [Some("ext4"), Some("other"), Some("xfs"), None] {
            assert_eq!(snapshot_count(fs_type, Path::new("/"), &tmutil), None);
        }
    }

    #[test]
    fn snapshot_command_timeout_kills_a_slow_command() {
        let mut slow = Command::new("sleep");
        slow.arg("5");
        let start = Instant::now();
        assert_eq!(
            run_with_timeout(slow, Duration::from_millis(100)),
            Err(RunError::Timeout)
        );
        assert!(
            start.elapsed() < Duration::from_secs(2),
            "{:?}",
            start.elapsed()
        );
        let mut fast = Command::new("echo");
        fast.arg("ok");
        assert_eq!(
            run_with_timeout(fast, Duration::from_secs(2)).as_deref(),
            Ok("ok\n")
        );
        assert_eq!(
            run_with_timeout(Command::new("false"), Duration::from_secs(2)),
            Err(RunError::Failed)
        );
    }

    #[test]
    fn run_with_timeout_reads_more_than_a_pipe_and_stops_at_the_limit() {
        let sh = |script: &str| {
            let mut cmd = Command::new("sh");
            cmd.args(["-c", script]);
            cmd
        };
        let big = run_with_timeout(
            sh(r#"head -c 200000 /dev/zero | tr "\0" a"#),
            Duration::from_secs(2),
        );
        assert_eq!(big.map(|out| out.len()), Ok(200_000));

        // A process that the command started keeps stdout open after the exit.
        let start = Instant::now();
        let kept = run_with_timeout(sh("sleep 5 & echo ok"), Duration::from_millis(300));
        assert_eq!(kept, Err(RunError::Timeout));
        assert!(
            start.elapsed() < Duration::from_secs(2),
            "{:?}",
            start.elapsed()
        );
    }

    #[test]
    fn scan_cancel_phase_measure_and_command_stop_at_the_cancel() {
        let dir = temp("cancel");
        fs::write(dir.join("a"), vec![1u8; 8192]).unwrap();
        let stopped = measure_with(&dir, &AtomicBool::new(true));
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(stopped.logical_bytes, 0);

        let cancel = AtomicBool::new(false);
        let start = Instant::now();
        let result = std::thread::scope(|s| {
            s.spawn(|| {
                std::thread::sleep(Duration::from_millis(100));
                cancel.store(true, Ordering::Relaxed);
            });
            let mut slow = Command::new("sleep");
            slow.arg("5");
            run_until(slow, Duration::from_secs(10), &cancel)
        });
        assert_eq!(result, Err(RunError::Cancelled));
        assert!(
            start.elapsed() < Duration::from_secs(1),
            "{:?}",
            start.elapsed()
        );
    }

    #[test]
    fn scan_cancel_commands_snapshot_count_kills_tmutil_at_the_cancel() {
        let dir = temp("slow-tmutil");
        let tmutil = dir.join("tmutil");
        crate::write_script(&tmutil, "#!/bin/sh\nexec sleep 5\n");
        let cancel = AtomicBool::new(false);
        let start = Instant::now();

        let count = std::thread::scope(|s| {
            s.spawn(|| {
                std::thread::sleep(Duration::from_millis(100));
                cancel.store(true, Ordering::Relaxed);
            });
            snapshot_count(Some("apfs"), &dir, &|m| {
                list_snapshots(Command::new(&tmutil), m, &cancel)
            })
        });
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(count, None);
        assert!(
            start.elapsed() < Duration::from_secs(1),
            "{:?}",
            start.elapsed()
        );
    }

    #[test]
    fn scan_cancel_commands_a_cancelled_snapshot_count_is_not_cached() {
        let dir = temp("cancelled-tmutil");
        let tmutil = dir.join("tmutil");
        crate::write_script(&tmutil, "#!/bin/sh\nexec sleep 5\n");
        let cache = Mutex::default();

        let cancelled = local_snapshots_until(&dir, &tmutil, &cache, &AtomicBool::new(true));
        let after_cancel = cache.lock().unwrap().len();
        crate::write_script(&tmutil, "#!/bin/sh\n");
        local_snapshots_until(&dir, &tmutil, &cache, &NEVER);
        let after_count = cache.lock().unwrap().len();
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(cancelled, None);
        assert_eq!(after_cancel, 0);
        assert_eq!(after_count, 1);
    }

    #[test]
    fn snapshot_note_marks_reclaimable_as_estimate() {
        assert!(SizeNote::Snapshots.is_estimate());
        let m = Measure {
            notes: vec![SizeNote::Snapshots],
            ..Measure::default()
        };
        assert!(m.estimated());
    }
}
