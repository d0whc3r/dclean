//! Duplicate content: regular files under the chosen roots with the same size and the same
//! SHA-256. A file passes three stages: the size, the hash of its first 64 KiB, and the hash of
//! all of it. Hard links share one inode, so they are reported apart and free nothing.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::tree::{Throttle, UNREADABLE_SAMPLE};
use crate::{Config, Error, Mounts, ReadOp, Unreadable};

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
    /// The status change time: a write in place that restores the modification time still
    /// moves it.
    #[serde(skip)]
    #[specta(skip)]
    pub changed: (i64, i64),
    /// The path is under a reference folder: a removal never moves it.
    pub reference: bool,
}

impl DuplicateFile {
    /// `None` when the identity of the file cannot be read.
    fn new(path: PathBuf, meta: &fs::Metadata) -> Option<Self> {
        let (dev, ino) = crate::fsmeta::identity(&path, meta).ok()?;
        let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        Some(Self {
            path,
            len: meta.len(),
            dev,
            ino,
            modified,
            modified_secs: modified
                .duration_since(SystemTime::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs()),
            changed: crate::fsmeta::changed(meta),
            reference: false,
        })
    }

    /// The same regular file, with the same size and modification time.
    /// `id` is the identity of the file of `meta`, from [`crate::fsmeta`].
    fn same_as(&self, meta: &fs::Metadata, id: std::io::Result<(u64, u64)>) -> bool {
        meta.is_file()
            && id.is_ok_and(|id| id == (self.dev, self.ino))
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

/// The hashes that duplicate finds read, by path. A find that gets the cache of an earlier one
/// reads a file again when its device, inode, size, modification time, or status change time
/// changed.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct HashCache(HashMap<PathBuf, Hashed>);

#[derive(Debug, Serialize, Deserialize)]
struct Hashed {
    len: u64,
    dev: u64,
    ino: u64,
    modified: SystemTime,
    changed: (i64, i64),
    /// The SHA-256 of the first 64 KiB, which is all of a file of at most 64 KiB.
    head: Sha,
    full: Option<Sha>,
}

/// A SHA-256, saved as hex.
#[derive(Debug, Clone, Copy)]
struct Sha([u8; 32]);

impl Serialize for Sha {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(
            &self
                .0
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>(),
        )
    }
}

impl<'de> Deserialize<'de> for Sha {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let hex = String::deserialize(d)?;
        let mut sha = [0; 32];
        if hex.len() != 64 || !hex.is_ascii() {
            return Err(serde::de::Error::custom("a SHA-256 is 64 hex digits"));
        }
        for (i, byte) in sha.iter_mut().enumerate() {
            *byte =
                u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).map_err(serde::de::Error::custom)?;
        }
        Ok(Self(sha))
    }
}

impl HashCache {
    fn get(&self, file: &DuplicateFile, full: bool) -> Option<[u8; 32]> {
        let known = self.0.get(&file.path).filter(|h| {
            h.len == file.len
                && h.dev == file.dev
                && h.ino == file.ino
                && h.modified == file.modified
                && h.changed == file.changed
        })?;
        if full {
            known.full.map(|sha| sha.0)
        } else {
            Some(known.head.0)
        }
    }

    fn insert(&mut self, file: &DuplicateFile, full: bool, hash: [u8; 32]) {
        // The saved cache is JSON, which holds neither a path that is not UTF-8 nor a time
        // before 1970: such a file is read again.
        if file.path.to_str().is_none() || file.modified < UNIX_EPOCH {
            return;
        }
        if !full {
            let head = Hashed {
                len: file.len,
                dev: file.dev,
                ino: file.ino,
                modified: file.modified,
                changed: file.changed,
                head: Sha(hash),
                full: None,
            };
            self.0.insert(file.path.clone(), head);
        } else if let Some(known) = self.0.get_mut(&file.path) {
            known.full = Some(Sha(hash));
        }
    }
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
    stop: &'a AtomicBool,
}

impl<'a> Log<'a> {
    fn new(report: DuplicatesReport<'a>, stop: &'a AtomicBool) -> Self {
        Self {
            stop,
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

    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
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

/// Finds the groups of duplicate files of at least `min_size` bytes (and never empty files) under
/// `roots` and `references`, and marks each copy under a reference folder as a reference. Does not
/// follow symlinks, stays on the device of each root, does not enter a mount point of the mount
/// table, and skips the protected and ignored paths of `config`. Reads the mount table once; a
/// failed read fails the find with its reason. A root inside another root, or a reference folder
/// that overlaps a root, is read once. Reports its progress to `report`. With a `cache`, takes its
/// hashes instead of reading the files again, and adds the hashes that it reads. Returns `None`
/// when `stop` is set before the end; `cache` then holds the hashes read so far.
pub fn find_duplicates(
    roots: &[PathBuf],
    references: &[PathBuf],
    min_size: u64,
    config: &Config,
    report: DuplicatesReport<'_>,
    cache: Option<&mut HashCache>,
    stop: &AtomicBool,
) -> Result<Option<Duplicates>, Error> {
    let real = outermost(roots)?;
    let refs = outermost(references)?;
    let all = outermost(&[real.clone(), refs.clone()].concat())?;
    let mounts = Mounts::read()?;
    let log = Log::new(report, stop);
    let mut files = list(&all, &mounts, min_size, config, &log)?;
    if log.stopped() {
        return Ok(None);
    }
    for file in &mut files {
        file.reference = refs.iter().any(|r| file.path.starts_with(r));
    }
    let Some((groups, hard_links)) = group(files, &log, cache) else {
        return Ok(None);
    };
    let display = |paths: &[PathBuf]| paths.iter().map(|r| r.display().to_string()).collect();
    Ok(Some(Duplicates {
        roots: display(&real),
        references: display(&refs),
        groups,
        hard_links,
        unreadable: log.unreadable.into_inner().unwrap(),
        errors: log.errors.into_inner(),
        changed: log.changed.into_inner(),
    }))
}

/// The regular files of at least `min_size` bytes (and never empty) under `roots`, which are
/// real paths, each on the device of its root and outside the mount points of `mounts`.
fn list(
    roots: &[PathBuf],
    mounts: &Mounts,
    min_size: u64,
    config: &Config,
    log: &Log,
) -> Result<Vec<DuplicateFile>, Error> {
    log.send(DuplicatePhase::Listing);
    let mut files = Vec::new();
    for root in roots {
        let dev = crate::fsmeta::dev(&fs::symlink_metadata(root).map_err(|e| Error::io(root, e))?);
        let skip = Skip {
            dev,
            mounts: mounts.below(root).map_err(|e| Error::io(root, e))?,
        };
        files.extend(walk(root, &skip, min_size.max(1), config, log));
    }
    Ok(files)
}

/// The folders that the listing of one root does not enter: those on another device than
/// `dev`, and the mount points of `mounts`.
struct Skip {
    dev: u64,
    mounts: HashSet<PathBuf>,
}

/// The real paths of `paths`, sorted, without a path inside another one.
fn outermost(paths: &[PathBuf]) -> Result<Vec<PathBuf>, Error> {
    let mut real = paths
        .iter()
        .map(|r| dunce::canonicalize(r).map_err(|e| Error::io(r, e)))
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
    if file.same_as(&meta, crate::fsmeta::identity(&file.path, &meta)) {
        Ok(())
    } else {
        Err(Error::Changed(file.path.clone()))
    }
}

/// The regular files of at least `min` bytes under `dir`.
fn walk(dir: &Path, skip: &Skip, min: u64, config: &Config, log: &Log) -> Vec<DuplicateFile> {
    if log.stopped() {
        return Vec::new();
    }
    let entries = match crate::fsmeta::read_dir(dir) {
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
        if meta.is_dir() && crate::fsmeta::dev(&meta) == skip.dev && !skip.mounts.contains(&path) {
            subdirs.push(path);
        } else if meta.is_file() && meta.len() >= min {
            log.count(DuplicatePhase::Listing, meta.len());
            match DuplicateFile::new(path.clone(), &meta) {
                Some(file) => files.push(file),
                None => log.unreadable(
                    &path,
                    ReadOp::Metadata,
                    &std::io::Error::other("no file identity"),
                ),
            }
        }
    }
    let nested: Vec<Vec<DuplicateFile>> = subdirs
        .par_iter()
        .map(|d| walk(d, skip, min, config, log))
        .collect();
    files.extend(nested.into_iter().flatten());
    files
}

// ponytail: every file of at least the minimum size stays in memory until the size stage; memory
// grows with their count. Walk once per size range if huge trees with a small minimum matter.
fn group(
    files: Vec<DuplicateFile>,
    log: &Log,
    mut cache: Option<&mut HashCache>,
) -> Option<(Vec<DuplicateGroup>, Vec<HardLinkSet>)> {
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
    let heads = split_by_hash(same_len, false, log, cache.as_deref_mut());
    if log.stopped() {
        return None;
    }
    let (mut done, rest): (Vec<_>, Vec<_>) =
        heads.into_iter().partition(|(_, f)| f[0].len <= PARTIAL);
    let rest: Vec<Vec<_>> = rest.into_iter().map(|(_, f)| f).collect();
    log.groups.store(done.len() as u64, Ordering::Relaxed);
    log.total
        .fetch_add(rest.iter().map(|f| f.len() as u64).sum(), Ordering::Relaxed);
    log.send(DuplicatePhase::Hashing);
    done.extend(split_by_hash(rest, true, log, cache));
    if log.stopped() {
        return None;
    }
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
    Some((groups, hard_links))
}

/// Splits each set of files by the SHA-256 of all of each file when `full`, else of its first
/// 64 KiB, and keeps the parts of at least two files. Takes a hash from `cache` and counts no
/// bytes for it, and adds the hashes that it reads to it. Reads no more files once `log` is stopped.
fn split_by_hash(
    sets: Vec<Vec<DuplicateFile>>,
    full: bool,
    log: &Log,
    mut cache: Option<&mut HashCache>,
) -> Vec<([u8; 32], Vec<DuplicateFile>)> {
    let known = cache.as_deref();
    let hashed: Vec<(usize, [u8; 32], DuplicateFile, bool)> = sets
        .into_iter()
        .enumerate()
        .flat_map(|(i, set)| set.into_iter().map(move |f| (i, f)))
        .par_bridge()
        .filter_map(|(i, file)| {
            if let Some(hash) = known.and_then(|k| k.get(&file, full)) {
                log.count(DuplicatePhase::Hashing, 0);
                return Some((i, hash, file, false));
            }
            if log.stopped() {
                return None;
            }
            let limit = if full {
                file.len
            } else {
                file.len.min(PARTIAL)
            };
            let hashed = hash(&file, limit);
            log.count(DuplicatePhase::Hashing, limit);
            match hashed {
                Ok(Some(hash)) => Some((i, hash, file, true)),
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
    for (i, hash, file, read) in hashed {
        if read && let Some(cache) = cache.as_deref_mut() {
            cache.insert(&file, full, hash);
        }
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
    if !file.same_as(&open.metadata()?, crate::fsmeta::file_identity(&open)) {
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
    let after_id = crate::fsmeta::identity(&file.path, &after);
    Ok(file
        .same_as(&after, after_id)
        .then(|| hasher.finalize().into()))
}

#[cfg(test)]
mod tests;
