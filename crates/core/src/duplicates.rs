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
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::tree::UNREADABLE_SAMPLE;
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
}

impl DuplicateFile {
    fn new(path: PathBuf, meta: &fs::Metadata) -> Self {
        Self {
            path,
            len: meta.len(),
            dev: meta.dev(),
            ino: meta.ino(),
            modified: meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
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
    /// The most wasted bytes first.
    pub groups: Vec<DuplicateGroup>,
    pub hard_links: Vec<HardLinkSet>,
    /// The first entries that could not be read; `errors` counts all of them.
    pub unreadable: Vec<Unreadable>,
    pub errors: u64,
    /// The files that changed while they were read; they are in no group.
    pub changed: u64,
}

#[derive(Default)]
struct Log {
    errors: AtomicU64,
    changed: AtomicU64,
    unreadable: Mutex<Vec<Unreadable>>,
}

impl Log {
    fn unreadable(&self, path: &Path, operation: ReadOp, error: &std::io::Error) {
        self.errors.fetch_add(1, Ordering::Relaxed);
        let mut sample = self.unreadable.lock().unwrap();
        if sample.len() < UNREADABLE_SAMPLE {
            sample.push(Unreadable::new(path, operation, error));
        }
    }
}

/// Finds the groups of duplicate files of at least `min_size` bytes (and never empty files)
/// under `roots`. Does not follow symlinks, stays on the device of each root, and skips the
/// protected and ignored paths of `config`. A root inside another root is read once.
pub fn find_duplicates(
    roots: &[PathBuf],
    min_size: u64,
    config: &Config,
) -> Result<Duplicates, Error> {
    let mut real = roots
        .iter()
        .map(|r| r.canonicalize().map_err(|e| Error::io(r, e)))
        .collect::<Result<Vec<_>, _>>()?;
    real.sort();
    real.dedup();
    let real: Vec<PathBuf> = real
        .iter()
        .filter(|r| !real.iter().any(|o| o != *r && r.starts_with(o)))
        .cloned()
        .collect();
    let log = Log::default();
    let mut files = Vec::new();
    for root in &real {
        let dev = fs::symlink_metadata(root)
            .map_err(|e| Error::io(root, e))?
            .dev();
        files.extend(walk(root, dev, min_size.max(1), config, &log));
    }
    let (groups, hard_links) = group(files, &log);
    Ok(Duplicates {
        roots: real.iter().map(|r| r.display().to_string()).collect(),
        groups,
        hard_links,
        unreadable: log.unreadable.into_inner().unwrap(),
        errors: log.errors.into_inner(),
        changed: log.changed.into_inner(),
    })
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
            inodes.push(links.swap_remove(0));
        }
        if inodes.len() > 1 {
            same_len.push(inodes);
        }
    }
    let heads = split_by_hash(same_len, |len| len.min(PARTIAL), log);
    let (mut done, rest): (Vec<_>, Vec<_>) =
        heads.into_iter().partition(|(_, f)| f[0].len <= PARTIAL);
    let rest = rest.into_iter().map(|(_, f)| f).collect();
    done.extend(split_by_hash(rest, |len| len, log));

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
        .filter_map(|(i, file)| match hash(&file, limit(file.len)) {
            Ok(Some(hash)) => Some((i, hash, file)),
            Ok(None) => {
                log.changed.fetch_add(1, Ordering::Relaxed);
                None
            }
            Err(e) => {
                log.unreadable(&file.path, ReadOp::Read, &e);
                None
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
        find_duplicates(&[dir.to_path_buf()], min_size, &Config::default()).unwrap()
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
        let nested = find_duplicates(&[dir.clone(), dir.join("sub")], 5, &Config::default());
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
        let log = Log::default();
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
}
