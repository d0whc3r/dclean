//! Duplicate content: regular files under the chosen roots with the same size and the same
//! SHA-256. A file passes three stages: the size, the hash of its first 64 KiB, and the hash of
//! all of it. Hard links share one inode, so they are reported apart and free nothing.

use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::tree::{Throttle, UNREADABLE_SAMPLE};
use crate::{Config, Error, ReadOp, Unreadable};

/// The head of a file that the second stage hashes.
const PARTIAL: u64 = 64 * 1024;
/// The read buffer of the full hash.
const BUFFER: u64 = 1024 * 1024;

/// One regular file, as the scan saw it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct DuplicateFile {
    pub path: PathBuf,
    pub len: u64,
    pub dev: u64,
    pub ino: u64,
    #[serde(skip)]
    #[specta(skip)]
    pub modified: SystemTime,
    /// The modification time in seconds since the Unix epoch.
    pub modified_secs: u64,
    /// The path is under a reference folder: a removal never moves it.
    pub reference: bool,
}

impl DuplicateFile {
    fn new(path: PathBuf, meta: &fs::Metadata) -> Self {
        Self {
            path,
            len: meta.len(),
            dev: meta.dev(),
            ino: meta.ino(),
            modified: meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
            modified_secs: u64::try_from(meta.mtime()).unwrap_or(0),
            reference: false,
        }
    }

    /// The same regular file, with the same size and modification time.
    fn same_as(&self, meta: &fs::Metadata) -> bool {
        meta.is_file()
            && meta.dev() == self.dev
            && meta.ino() == self.ino
            && meta.len() == self.len
            && meta.modified().ok() == Some(self.modified)
    }
}

/// Files of at least two distinct inodes with the same content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct DuplicateGroup {
    pub len: u64,
    /// The SHA-256 of the content, in hex.
    pub hash: String,
    /// One path per inode, sorted.
    pub files: Vec<DuplicateFile>,
}

/// Paths that are hard links to one inode: they share their storage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct HardLinkSet {
    pub len: u64,
    pub paths: Vec<PathBuf>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, specta::Type)]
pub struct Duplicates {
    /// The real paths of the roots that were read.
    pub roots: Vec<String>,
    /// The real paths of the reference folders that were read. A copy under one is a reference.
    pub references: Vec<String>,
    /// The most wasted bytes first.
    pub groups: Vec<DuplicateGroup>,
    pub hard_links: Vec<HardLinkSet>,
    /// The first entries that could not be read; `errors` counts all of them.
    pub unreadable: Vec<Unreadable>,
    pub errors: u64,
    /// The files that changed while they were read; they are in no group.
    pub changed: u64,
}

/// The stage of a duplicate find.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum DuplicatePhase {
    /// The walk of the roots: `files` and `bytes` count the files of at least the minimum size.
    Listing,
    /// The files are grouped by size; `files` and `bytes` are the totals of the walk.
    Sizes,
    /// The files that share a size are read: `files` of `total` are done, and `bytes` are read.
    Hashing,
}

/// The progress of a duplicate find.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct DuplicatesProgress {
    pub phase: DuplicatePhase,
    pub files: u64,
    pub bytes: u64,
    /// The file reads of the hashing phase; 0 before it. A file above 64 KiB whose first 64 KiB
    /// match another file is read again in full, and `total` grows when those reads are known.
    pub total: u64,
    /// The groups found so far.
    pub groups: u64,
}

/// Receives the progress of a duplicate find: at most every `REPORT_EVERY_MS` during a phase,
/// and once at each phase change and at the end.
pub type DuplicatesReport<'a> = &'a (dyn Fn(DuplicatesProgress) + Sync);

struct Log<'a> {
    errors: AtomicU64,
    changed: AtomicU64,
    unreadable: Mutex<Vec<Unreadable>>,
    report: DuplicatesReport<'a>,
    throttle: Throttle,
    files: AtomicU64,
    bytes: AtomicU64,
    total: AtomicU64,
    groups: AtomicU64,
}

impl<'a> Log<'a> {
    fn new(report: DuplicatesReport<'a>) -> Self {
        Self {
            errors: AtomicU64::default(),
            changed: AtomicU64::default(),
            unreadable: Mutex::default(),
            report,
            throttle: Throttle::new(),
            files: AtomicU64::default(),
            bytes: AtomicU64::default(),
            total: AtomicU64::default(),
            groups: AtomicU64::default(),
        }
    }

    /// Counts one file of `bytes`, and reports when a report is due.
    fn count(&self, phase: DuplicatePhase, bytes: u64) {
        self.files.fetch_add(1, Ordering::Relaxed);
        self.bytes.fetch_add(bytes, Ordering::Relaxed);
        if self.throttle.due() {
            self.send(phase);
        }
    }

    fn send(&self, phase: DuplicatePhase) {
        (self.report)(DuplicatesProgress {
            phase,
            files: self.files.load(Ordering::Relaxed),
            bytes: self.bytes.load(Ordering::Relaxed),
            total: self.total.load(Ordering::Relaxed),
            groups: self.groups.load(Ordering::Relaxed),
        });
    }

    fn unreadable(&self, path: &Path, operation: ReadOp, error: &std::io::Error) {
        self.errors.fetch_add(1, Ordering::Relaxed);
        let mut sample = self.unreadable.lock().unwrap();
        if sample.len() < UNREADABLE_SAMPLE {
            sample.push(Unreadable::new(path, operation, error));
        }
    }
}

/// Finds the groups of duplicate files of at least `min_size` bytes (and never empty files)
/// under `roots` and `references`, and marks each copy under a reference folder as a reference.
/// Does not follow symlinks, stays on the device of each root, and skips the protected and
/// ignored paths of `config`. A root inside another root, or a reference folder that overlaps a
/// root, is read once. Reports its progress to `report`.
pub fn find_duplicates(
    roots: &[PathBuf],
    references: &[PathBuf],
    min_size: u64,
    config: &Config,
    report: DuplicatesReport<'_>,
) -> Result<Duplicates, Error> {
    let real = outermost(roots)?;
    let refs = outermost(references)?;
    let log = Log::new(report);
    log.send(DuplicatePhase::Listing);
    let mut files = Vec::new();
    for root in outermost(&[real.clone(), refs.clone()].concat())? {
        let dev = fs::symlink_metadata(&root)
            .map_err(|e| Error::io(&root, e))?
            .dev();
        files.extend(walk(&root, dev, min_size.max(1), config, &log));
    }
    for file in &mut files {
        file.reference = refs.iter().any(|r| file.path.starts_with(r));
    }
    let (groups, hard_links) = group(files, &log);
    let display = |paths: &[PathBuf]| paths.iter().map(|r| r.display().to_string()).collect();
    Ok(Duplicates {
        roots: display(&real),
        references: display(&refs),
        groups,
        hard_links,
        unreadable: log.unreadable.into_inner().unwrap(),
        errors: log.errors.into_inner(),
        changed: log.changed.into_inner(),
    })
}

/// The real paths of `paths`, sorted, without a path inside another one.
fn outermost(paths: &[PathBuf]) -> Result<Vec<PathBuf>, Error> {
    let mut real = paths
        .iter()
        .map(|r| r.canonicalize().map_err(|e| Error::io(r, e)))
        .collect::<Result<Vec<_>, _>>()?;
    real.sort();
    real.dedup();
    Ok(real
        .iter()
        .filter(|r| !real.iter().any(|o| o != *r && r.starts_with(o)))
        .cloned()
        .collect())
}

/// Checks that `file` is still the regular file that the find saw: the same device, inode,
/// size, and modification time. Does not follow a symlink.
// ponytail: no second hash; a write that keeps the size and the mtime (within the clock tick
// of the file system) is not detected. Hash again here if that matters.
pub fn verify_duplicate(file: &DuplicateFile) -> Result<(), Error> {
    let meta = fs::symlink_metadata(&file.path).map_err(|e| Error::io(&file.path, e))?;
    if file.same_as(&meta) {
        Ok(())
    } else {
        Err(Error::Changed(file.path.clone()))
    }
}

/// The regular files of at least `min` bytes under `dir`.
fn walk(dir: &Path, dev: u64, min: u64, config: &Config, log: &Log) -> Vec<DuplicateFile> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) => {
            log.unreadable(dir, ReadOp::ReadDir, &e);
            return Vec::new();
        }
    };
    let mut files = Vec::new();
    let mut subdirs = Vec::new();
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(e) => {
                log.unreadable(dir, ReadOp::ReadDir, &e);
                continue;
            }
        };
        let path = entry.path();
        if config.is_excluded(&path) {
            continue;
        }
        // DirEntry::metadata does not follow symlinks.
        let meta = match entry.metadata() {
            Ok(meta) => meta,
            Err(e) => {
                log.unreadable(&path, ReadOp::Metadata, &e);
                continue;
            }
        };
        if meta.is_dir() && meta.dev() == dev {
            subdirs.push(path);
        } else if meta.is_file() && meta.len() >= min {
            log.count(DuplicatePhase::Listing, meta.len());
            files.push(DuplicateFile::new(path, &meta));
        }
    }
    let nested: Vec<Vec<DuplicateFile>> = subdirs
        .par_iter()
        .map(|d| walk(d, dev, min, config, log))
        .collect();
    files.extend(nested.into_iter().flatten());
    files
}

// ponytail: every file of at least the minimum size stays in memory until the size stage; memory
// grows with their count. Walk once per size range if huge trees with a small minimum matter.
fn group(files: Vec<DuplicateFile>, log: &Log) -> (Vec<DuplicateGroup>, Vec<HardLinkSet>) {
    log.send(DuplicatePhase::Sizes);
    let mut by_len: HashMap<u64, Vec<DuplicateFile>> = HashMap::new();
    for file in files {
        by_len.entry(file.len).or_default().push(file);
    }
    let mut hard_links = Vec::new();
    let mut same_len = Vec::new();
    for (len, files) in by_len.into_iter().filter(|(_, f)| f.len() > 1) {
        let mut by_inode: HashMap<(u64, u64), Vec<DuplicateFile>> = HashMap::new();
        for file in files {
            by_inode.entry((file.dev, file.ino)).or_default().push(file);
        }
        let mut inodes = Vec::new();
        for mut links in by_inode.into_values() {
            links.sort_by(|a, b| a.path.cmp(&b.path));
            if links.len() > 1 {
                hard_links.push(HardLinkSet {
                    len,
                    paths: links.iter().map(|f| f.path.clone()).collect(),
                });
            }
            // A reference link stands for its inode, so the group shows the copy as a reference.
            let kept = links.iter().position(|f| f.reference).unwrap_or(0);
            inodes.push(links.swap_remove(kept));
        }
        if inodes.len() > 1 {
            same_len.push(inodes);
        }
    }
    log.files.store(0, Ordering::Relaxed);
    log.bytes.store(0, Ordering::Relaxed);
    log.total.store(
        same_len.iter().map(|f| f.len() as u64).sum(),
        Ordering::Relaxed,
    );
    log.send(DuplicatePhase::Hashing);
    let heads = split_by_hash(same_len, |len| len.min(PARTIAL), log);
    let (mut done, rest): (Vec<_>, Vec<_>) =
        heads.into_iter().partition(|(_, f)| f[0].len <= PARTIAL);
    let rest: Vec<Vec<_>> = rest.into_iter().map(|(_, f)| f).collect();
    log.groups.store(done.len() as u64, Ordering::Relaxed);
    log.total
        .fetch_add(rest.iter().map(|f| f.len() as u64).sum(), Ordering::Relaxed);
    log.send(DuplicatePhase::Hashing);
    done.extend(split_by_hash(rest, |len| len, log));
    log.groups.store(done.len() as u64, Ordering::Relaxed);
    log.send(DuplicatePhase::Hashing);

    let mut groups: Vec<DuplicateGroup> = done
        .into_iter()
        .map(|(hash, mut files)| {
            files.sort_by(|a, b| a.path.cmp(&b.path));
            DuplicateGroup {
                len: files[0].len,
                hash: hash.iter().map(|b| format!("{b:02x}")).collect(),
                files,
            }
        })
        .collect();
    let wasted = |g: &DuplicateGroup| g.len * (g.files.len() as u64 - 1);
    groups.sort_by(|a, b| wasted(b).cmp(&wasted(a)).then(a.hash.cmp(&b.hash)));
    hard_links.sort_by(|a, b| b.len.cmp(&a.len).then(a.paths.cmp(&b.paths)));
    (groups, hard_links)
}

/// Splits each set of files by the SHA-256 of their first `limit(len)` bytes, and keeps the
/// parts of at least two files.
fn split_by_hash(
    sets: Vec<Vec<DuplicateFile>>,
    limit: fn(u64) -> u64,
    log: &Log,
) -> Vec<([u8; 32], Vec<DuplicateFile>)> {
    let hashed: Vec<(usize, [u8; 32], DuplicateFile)> = sets
        .into_iter()
        .enumerate()
        .flat_map(|(i, set)| set.into_iter().map(move |f| (i, f)))
        .par_bridge()
        .filter_map(|(i, file)| {
            let hashed = hash(&file, limit(file.len));
            log.count(DuplicatePhase::Hashing, limit(file.len));
            match hashed {
                Ok(Some(hash)) => Some((i, hash, file)),
                Ok(None) => {
                    log.changed.fetch_add(1, Ordering::Relaxed);
                    None
                }
                Err(e) => {
                    log.unreadable(&file.path, ReadOp::Read, &e);
                    None
                }
            }
        })
        .collect();
    let mut parts: HashMap<(usize, [u8; 32]), Vec<DuplicateFile>> = HashMap::new();
    for (i, hash, file) in hashed {
        parts.entry((i, hash)).or_default().push(file);
    }
    parts
        .into_iter()
        .filter(|(_, f)| f.len() > 1)
        .map(|((_, hash), f)| (hash, f))
        .collect()
}

/// The SHA-256 of the first `limit` bytes of `file`, or `None` when the file is no longer the
/// one that the scan saw, before or after the read.
fn hash(file: &DuplicateFile, limit: u64) -> std::io::Result<Option<[u8; 32]>> {
    let mut open = fs::File::open(&file.path)?;
    // The open follows a symlink, so the file must be the same one that the scan saw.
    if !file.same_as(&open.metadata()?) {
        return Ok(None);
    }
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; limit.min(BUFFER) as usize];
    let mut head = (&mut open).take(limit);
    loop {
        let read = head.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    let after = fs::symlink_metadata(&file.path)?;
    Ok(file.same_as(&after).then(|| hasher.finalize().into()))
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::{PermissionsExt, symlink};

    use super::*;

    fn fixture(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dclean-dup-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir.canonicalize().unwrap()
    }

    fn find(dir: &Path, min_size: u64) -> Duplicates {
        find_duplicates(
            &[dir.to_path_buf()],
            &[],
            min_size,
            &Config::default(),
            &|_| {},
        )
        .unwrap()
    }

    fn paths(group: &DuplicateGroup) -> Vec<PathBuf> {
        group.files.iter().map(|f| f.path.clone()).collect()
    }

    #[test]
    fn duplicates_group_only_full_hash_matches() {
        let dir = fixture("group");
        fs::create_dir_all(dir.join("sub")).unwrap();
        fs::write(dir.join("a"), "same content").unwrap();
        fs::write(dir.join("sub/b"), "same content").unwrap();
        fs::write(dir.join("c"), "same contenT").unwrap();
        fs::write(dir.join("small"), "same").unwrap();
        fs::write(dir.join("sub/small"), "same").unwrap();

        let found = find(&dir, 5);
        // A root inside another root is read once.
        let nested = find_duplicates(
            &[dir.clone(), dir.join("sub")],
            &[],
            5,
            &Config::default(),
            &|_| {},
        );
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(found.groups.len(), 1, "{found:?}");
        let group = &found.groups[0];
        assert_eq!(paths(group), [dir.join("a"), dir.join("sub/b")]);
        assert_eq!(group.len, 12);
        assert_eq!(
            group.hash,
            "a636bd7cd42060a4d07fa1bfbcc010eb7794c2ba721e1e3e4c20335a15b66eaf"
        );
        assert_eq!(nested.unwrap().groups[0].files.len(), 2);
        assert_eq!(found.roots, [dir.display().to_string()]);
    }

    #[test]
    fn duplicates_progress_reports_each_phase_and_the_groups() {
        let dir = fixture("progress");
        fs::write(dir.join("a"), "same content").unwrap();
        fs::write(dir.join("b"), "same content").unwrap();
        fs::write(dir.join("c"), "other").unwrap();
        let reports = Mutex::new(Vec::new());

        let found = find_duplicates(
            std::slice::from_ref(&dir),
            &[],
            1,
            &Config::default(),
            &|p| {
                reports.lock().unwrap().push(p);
            },
        )
        .unwrap();
        fs::remove_dir_all(&dir).unwrap();

        let reports = reports.into_inner().unwrap();
        let mut phases: Vec<DuplicatePhase> = reports.iter().map(|p| p.phase).collect();
        phases.dedup();
        assert_eq!(
            phases,
            [
                DuplicatePhase::Listing,
                DuplicatePhase::Sizes,
                DuplicatePhase::Hashing
            ]
        );
        let sizes = reports
            .iter()
            .find(|p| p.phase == DuplicatePhase::Sizes)
            .unwrap();
        assert_eq!((sizes.files, sizes.bytes), (3, 29));
        let last = reports.last().unwrap();
        assert_eq!(found.groups.len(), 1);
        assert_eq!(
            *last,
            DuplicatesProgress {
                phase: DuplicatePhase::Hashing,
                files: 2,
                bytes: 24,
                total: 2,
                groups: 1,
            }
        );
    }

    #[test]
    fn duplicates_progress_counts_the_full_reads_of_large_files() {
        let dir = fixture("progress-large");
        let content = vec![7; 70 * 1024];
        fs::write(dir.join("a"), &content).unwrap();
        fs::write(dir.join("b"), &content).unwrap();
        let reports = Mutex::new(Vec::new());

        let found = find_duplicates(
            std::slice::from_ref(&dir),
            &[],
            1,
            &Config::default(),
            &|p| {
                reports.lock().unwrap().push(p);
            },
        )
        .unwrap();
        fs::remove_dir_all(&dir).unwrap();

        let reports = reports.into_inner().unwrap();
        assert_eq!(found.groups.len(), 1);
        assert!(
            reports
                .iter()
                .any(|p| p.phase == DuplicatePhase::Hashing && p.total == 2),
            "{reports:?}"
        );
        // Two head reads of 64 KiB, then two full reads of 70 KiB.
        assert_eq!(
            *reports.last().unwrap(),
            DuplicatesProgress {
                phase: DuplicatePhase::Hashing,
                files: 4,
                bytes: 2 * 64 * 1024 + 2 * 70 * 1024,
                total: 4,
                groups: 1,
            }
        );
    }

    #[test]
    fn duplicates_progress_stays_throttled() {
        let reports = AtomicU64::new(0);
        let report = |_| {
            reports.fetch_add(1, Ordering::Relaxed);
        };
        let log = Log::new(&report);
        for _ in 0..1000 {
            log.count(DuplicatePhase::Listing, 1);
        }
        assert!(reports.into_inner() < 5);
    }

    #[test]
    fn duplicates_skip_empty_files() {
        let dir = fixture("empty");
        fs::write(dir.join("a"), "").unwrap();
        fs::write(dir.join("b"), "").unwrap();

        let found = find(&dir, 0);
        fs::remove_dir_all(&dir).unwrap();

        assert!(found.groups.is_empty());
        assert!(found.hard_links.is_empty());
    }

    #[test]
    fn duplicates_never_follow_symlinks() {
        let dir = fixture("links");
        fs::create_dir_all(dir.join("real")).unwrap();
        fs::write(dir.join("real/a"), "content").unwrap();
        symlink(dir.join("real/a"), dir.join("file-link")).unwrap();
        symlink(dir.join("real"), dir.join("dir-link")).unwrap();

        let found = find(&dir, 1);
        fs::remove_dir_all(&dir).unwrap();

        assert!(found.groups.is_empty(), "{found:?}");
    }

    #[test]
    fn duplicates_large_files_differ_after_the_partial_hash() {
        let dir = fixture("large");
        let len = 4 * BUFFER + 1;
        let sparse = |name: &str, last: u8| {
            let file = fs::File::create(dir.join(name)).unwrap();
            file.set_len(len - 1).unwrap();
            drop(file);
            let mut file = fs::OpenOptions::new()
                .append(true)
                .open(dir.join(name))
                .unwrap();
            std::io::Write::write_all(&mut file, &[last]).unwrap();
        };
        sparse("a", 1);
        sparse("b", 2);
        sparse("c", 1);

        let found = find(&dir, 1);
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(found.groups.len(), 1, "{found:?}");
        assert_eq!(paths(&found.groups[0]), [dir.join("a"), dir.join("c")]);
        assert_eq!(found.groups[0].len, len);
    }

    #[test]
    fn hard_links_are_reported_apart() {
        let dir = fixture("hard");
        fs::write(dir.join("a"), "linked").unwrap();
        fs::hard_link(dir.join("a"), dir.join("a2")).unwrap();
        fs::write(dir.join("b"), "linked").unwrap();
        fs::write(dir.join("c"), "only links").unwrap();
        fs::hard_link(dir.join("c"), dir.join("c2")).unwrap();

        let found = find(&dir, 1);
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(found.groups.len(), 1, "{found:?}");
        assert_eq!(paths(&found.groups[0]), [dir.join("a"), dir.join("b")]);
        let sets: Vec<Vec<PathBuf>> = found.hard_links.iter().map(|s| s.paths.clone()).collect();
        assert_eq!(
            sets,
            [
                vec![dir.join("c"), dir.join("c2")],
                vec![dir.join("a"), dir.join("a2")],
            ]
        );
    }

    #[test]
    fn unreadable_files_are_listed_with_a_reason() {
        let dir = fixture("unreadable");
        fs::write(dir.join("a"), "content").unwrap();
        fs::write(dir.join("b"), "content").unwrap();
        fs::write(dir.join("closed"), "content").unwrap();
        // Root reads every file, so the denial below cannot happen.
        if fs::metadata(&dir).unwrap().uid() == 0 {
            fs::remove_dir_all(&dir).unwrap();
            return;
        }
        fs::set_permissions(dir.join("closed"), fs::Permissions::from_mode(0o000)).unwrap();

        let found = find(&dir, 1);
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(paths(&found.groups[0]), [dir.join("a"), dir.join("b")]);
        assert_eq!(
            found.unreadable,
            [Unreadable {
                path: dir.join("closed").display().to_string(),
                operation: ReadOp::Read,
                reason: crate::UnreadableReason::Denied,
            }]
        );
        assert_eq!(found.errors, 1);
    }

    #[test]
    fn changed_files_are_dropped_and_refused() {
        let dir = fixture("changed");
        for name in ["a", "b", "c"] {
            fs::write(dir.join(name), "content").unwrap();
        }
        let log = Log::new(&|_| {});
        let files = walk(
            &dir,
            fs::metadata(&dir).unwrap().dev(),
            1,
            &Config::default(),
            &log,
        );
        let changed = files
            .iter()
            .find(|f| f.path.ends_with("c"))
            .unwrap()
            .clone();
        // The same size, a new modification time.
        fs::write(dir.join("c"), "CONTENT").unwrap();
        fs::File::options()
            .write(true)
            .open(dir.join("c"))
            .unwrap()
            .set_modified(SystemTime::UNIX_EPOCH)
            .unwrap();

        let (groups, _) = group(files, &log);
        let refused = verify_duplicate(&changed);
        let kept = verify_duplicate(&groups[0].files[0]);
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(paths(&groups[0]), [dir.join("a"), dir.join("b")]);
        assert_eq!(log.changed.into_inner(), 1);
        assert!(matches!(refused, Err(Error::Changed(p)) if p == dir.join("c")));
        assert!(kept.is_ok());
    }

    fn reference_flags(group: &DuplicateGroup) -> Vec<(PathBuf, bool)> {
        group
            .files
            .iter()
            .map(|f| (f.path.clone(), f.reference))
            .collect()
    }

    #[test]
    fn duplicates_reference_marks_the_copies_under_a_reference_folder() {
        let dir = fixture("reference");
        fs::create_dir_all(dir.join("scan")).unwrap();
        fs::create_dir_all(dir.join("ref/sub")).unwrap();
        fs::write(dir.join("scan/a"), "same content").unwrap();
        fs::write(dir.join("scan/near"), "same contenT").unwrap();
        fs::write(dir.join("ref/b"), "same content").unwrap();
        fs::hard_link(dir.join("ref/b"), dir.join("ref/b2")).unwrap();
        fs::write(dir.join("ref/sub/c"), "same content").unwrap();

        let found = find_duplicates(
            &[dir.join("scan")],
            &[dir.join("ref")],
            1,
            &Config::default(),
            &|_| {},
        )
        .unwrap();
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(found.groups.len(), 1, "{found:?}");
        assert_eq!(
            reference_flags(&found.groups[0]),
            [
                (dir.join("ref/b"), true),
                (dir.join("ref/sub/c"), true),
                (dir.join("scan/a"), false),
            ]
        );
        assert_eq!(
            found.hard_links[0].paths,
            [dir.join("ref/b"), dir.join("ref/b2")]
        );
        assert_eq!(found.roots, [dir.join("scan").display().to_string()]);
        assert_eq!(found.references, [dir.join("ref").display().to_string()]);
    }

    #[test]
    fn duplicates_reference_overlapping_a_root_is_read_once() {
        let dir = fixture("reference-overlap");
        fs::create_dir_all(dir.join("ref")).unwrap();
        fs::write(dir.join("a"), "same content").unwrap();
        fs::write(dir.join("ref/b"), "same content").unwrap();

        let inside = find_duplicates(
            std::slice::from_ref(&dir),
            &[dir.join("ref")],
            1,
            &Config::default(),
            &|_| {},
        )
        .unwrap();
        let around = find_duplicates(
            &[dir.join("ref")],
            std::slice::from_ref(&dir),
            1,
            &Config::default(),
            &|_| {},
        )
        .unwrap();
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(
            reference_flags(&inside.groups[0]),
            [(dir.join("a"), false), (dir.join("ref/b"), true)]
        );
        assert_eq!(
            reference_flags(&around.groups[0]),
            [(dir.join("a"), true), (dir.join("ref/b"), true)]
        );
    }

    #[test]
    fn duplicates_reference_link_stands_for_its_inode() {
        let dir = fixture("reference-link");
        fs::create_dir_all(dir.join("ref")).unwrap();
        fs::create_dir_all(dir.join("archive")).unwrap();
        fs::write(dir.join("ref/b"), "same content").unwrap();
        fs::hard_link(dir.join("ref/b"), dir.join("archive/a")).unwrap();
        fs::write(dir.join("archive/c"), "same content").unwrap();

        let found = find_duplicates(
            &[dir.join("archive")],
            &[dir.join("ref")],
            1,
            &Config::default(),
            &|_| {},
        )
        .unwrap();
        fs::remove_dir_all(&dir).unwrap();

        // The scan link `archive/a` comes first by path, but the reference link stands.
        assert_eq!(
            reference_flags(&found.groups[0]),
            [(dir.join("archive/c"), false), (dir.join("ref/b"), true)]
        );
        assert_eq!(
            found.hard_links[0].paths,
            [dir.join("archive/a"), dir.join("ref/b")]
        );
    }
}
