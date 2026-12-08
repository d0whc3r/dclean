//! Disk usage tree: a flat arena of nodes in pre-order, built by a parallel scan.

use std::collections::HashSet;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Instant;

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

pub const NO_PARENT: u32 = u32::MAX;

/// The most unreadable entries that a scan keeps by path; `Tree::errors` counts all of them.
pub const UNREADABLE_SAMPLE: usize = 50;

/// What the scan could not do with an entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum ReadOp {
    /// List a folder.
    ReadDir,
    /// Read the size and type of an entry.
    Metadata,
    /// Read the content of a file.
    Read,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum UnreadableReason {
    /// The user has no permission. dclean never asks for more.
    Denied,
    /// The entry went away during the scan.
    Missing,
    Error,
}

/// An entry that the scan could not read. Its size is not in the totals.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct Unreadable {
    pub path: String,
    pub operation: ReadOp,
    pub reason: UnreadableReason,
}

impl Unreadable {
    pub(crate) fn new(path: &Path, operation: ReadOp, error: &std::io::Error) -> Self {
        Self {
            path: path.display().to_string(),
            operation,
            reason: match error.kind() {
                std::io::ErrorKind::PermissionDenied => UnreadableReason::Denied,
                std::io::ErrorKind::NotFound => UnreadableReason::Missing,
                _ => UnreadableReason::Error,
            },
        }
    }
}

/// One file or directory. Nodes are stored in pre-order, so the subtree of
/// node `i` is the range `i..=i + descendants`.
#[derive(Debug, Clone)]
pub struct Node {
    // ponytail: one heap string per node; move names to a shared byte arena if memory per node matters.
    pub name: Box<str>,
    /// Allocated size on disk (st_blocks * 512), including all descendants.
    pub size: u64,
    pub parent: u32,
    pub descendants: u32,
    pub is_dir: bool,
    /// A directory that holds a valid `CACHEDIR.TAG`. This flag fits in the padding of the
    /// node, so it adds no byte per node.
    pub cache_tag: bool,
}

/// The first bytes of a valid `CACHEDIR.TAG` file (https://bford.info/cachedir/).
pub const CACHEDIR_SIGNATURE: &[u8; 43] = b"Signature: 8a477f597d28d172789f06886806bc55";

/// True when the regular file `path`, which `meta` (not following symlinks) describes,
/// starts with the `CACHEDIR.TAG` signature. A symlinked tag or a file that was replaced
/// after `meta` was read is refused.
fn has_cachedir_signature(path: &Path, meta: &fs::Metadata) -> bool {
    use std::io::Read;
    if !meta.is_file() {
        return false;
    }
    let Ok(mut file) = fs::File::open(path) else {
        return false;
    };
    // The open follows a symlink, so the file must be the same one that the scan saw.
    let same = file
        .metadata()
        .is_ok_and(|m| m.dev() == meta.dev() && m.ino() == meta.ino());
    let mut head = [0u8; 43];
    same && file.read_exact(&mut head).is_ok() && &head == CACHEDIR_SIGNATURE
}

#[derive(Debug, Default)]
pub struct Tree {
    pub root: PathBuf,
    pub nodes: Vec<Node>,
    /// Number of entries that could not be read (permission denied, races).
    pub errors: u64,
    /// The first `UNREADABLE_SAMPLE` of them.
    pub unreadable: Vec<Unreadable>,
}

impl Tree {
    pub fn children(&self, i: u32) -> impl Iterator<Item = u32> + '_ {
        let end = i + self.nodes[i as usize].descendants;
        let mut next = i + 1;
        std::iter::from_fn(move || {
            (next <= end).then(|| {
                let child = next;
                next += self.nodes[child as usize].descendants + 1;
                child
            })
        })
    }

    pub fn path(&self, mut i: u32) -> PathBuf {
        let mut parts = Vec::new();
        while i != 0 {
            parts.push(&*self.nodes[i as usize].name);
            i = self.nodes[i as usize].parent;
        }
        let mut path = self.root.clone();
        path.extend(parts.into_iter().rev());
        path
    }
}

/// Receives `(entries, bytes, current folder)` during a scan, at most every `REPORT_EVERY_MS`.
pub type Progress<'a> = &'a (dyn Fn(u64, u64, &Path) + Sync);

pub const REPORT_EVERY_MS: u64 = 100;

struct Ctx<'a> {
    dev: u64,
    seen_hardlinks: Mutex<HashSet<(u64, u64)>>,
    errors: AtomicU64,
    unreadable: Mutex<Vec<Unreadable>>,
    cancel: &'a AtomicBool,
    progress: Progress<'a>,
    started: Instant,
    entries: AtomicU64,
    bytes: AtomicU64,
    /// Milliseconds since `started` at which the next progress report is due.
    next_report: AtomicU64,
}

impl Ctx<'_> {
    fn unreadable(&self, path: &Path, operation: ReadOp, error: &std::io::Error) {
        self.errors.fetch_add(1, Ordering::Relaxed);
        let mut sample = self.unreadable.lock().unwrap();
        if sample.len() < UNREADABLE_SAMPLE {
            sample.push(Unreadable::new(path, operation, error));
        }
    }

    fn report(&self, current: &Path) {
        let now = u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX);
        let due = self.next_report.load(Ordering::Relaxed);
        // Only the thread that moves the deadline reports, so reports stay throttled.
        if now >= due
            && self
                .next_report
                .compare_exchange(
                    due,
                    now + REPORT_EVERY_MS,
                    Ordering::Relaxed,
                    Ordering::Relaxed,
                )
                .is_ok()
        {
            (self.progress)(
                self.entries.load(Ordering::Relaxed),
                self.bytes.load(Ordering::Relaxed),
                current,
            );
        }
    }
}

/// Scans `root` in parallel. Does not follow symlinks and does not cross mount points.
pub fn scan(root: &Path) -> std::io::Result<Tree> {
    scan_with(root, &AtomicBool::new(false), &|_, _, _| {})
}

/// Like [`scan`], and reports progress through `progress`. Setting `cancel` stops the scan
/// soon after, with an `Interrupted` error.
pub fn scan_with(
    root: &Path,
    cancel: &AtomicBool,
    progress: Progress<'_>,
) -> std::io::Result<Tree> {
    let meta = fs::symlink_metadata(root)?;
    let ctx = Ctx {
        dev: meta.dev(),
        seen_hardlinks: Mutex::default(),
        errors: AtomicU64::new(0),
        unreadable: Mutex::default(),
        cancel,
        progress,
        started: Instant::now(),
        entries: AtomicU64::new(0),
        bytes: AtomicU64::new(0),
        next_report: AtomicU64::new(0),
    };
    let nodes = scan_dir(root, root.display().to_string().into(), &meta, &ctx);
    if cancel.load(Ordering::Relaxed) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::Interrupted,
            "scan cancelled",
        ));
    }
    Ok(Tree {
        root: root.to_path_buf(),
        nodes,
        errors: ctx.errors.into_inner(),
        unreadable: ctx.unreadable.into_inner().unwrap(),
    })
}

fn disk_size(meta: &fs::Metadata, ctx: &Ctx<'_>) -> u64 {
    if !meta.is_dir() && meta.nlink() > 1 {
        let first_seen = ctx
            .seen_hardlinks
            .lock()
            .unwrap()
            .insert((meta.dev(), meta.ino()));
        if !first_seen {
            return 0;
        }
    }
    meta.blocks() * 512
}

/// Returns the pre-order subtree of one directory. Parent indices are local to it.
// ponytail: subtrees are copied once per level when merged (O(n * depth)); build in place if scans of 10M+ entries get slow.
// ponytail: std::fs stats each entry; use getattrlistbulk (macOS) / statx on a dir fd if the scan is IO-call bound.
fn scan_dir(path: &Path, name: Box<str>, meta: &fs::Metadata, ctx: &Ctx<'_>) -> Vec<Node> {
    let mut nodes = vec![Node {
        name,
        size: disk_size(meta, ctx),
        parent: NO_PARENT,
        descendants: 0,
        is_dir: true,
        cache_tag: false,
    }];
    // Reading a dataless (cloud-only) folder downloads it.
    if ctx.cancel.load(Ordering::Relaxed) || crate::measure::is_dataless(meta) {
        return nodes;
    }
    let mut subdirs = Vec::new();

    let entries = match fs::read_dir(path) {
        Ok(entries) => entries,
        Err(e) => {
            ctx.unreadable(path, ReadOp::ReadDir, &e);
            return nodes;
        }
    };
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(e) => {
                ctx.unreadable(path, ReadOp::ReadDir, &e);
                continue;
            }
        };
        // DirEntry::metadata does not follow symlinks.
        let meta = match entry.metadata() {
            Ok(meta) => meta,
            Err(e) => {
                ctx.unreadable(&entry.path(), ReadOp::Metadata, &e);
                continue;
            }
        };
        let name: Box<str> = entry.file_name().to_string_lossy().into();
        // Only a folder with an entry named CACHEDIR.TAG pays for the 43-byte read.
        if &*name == "CACHEDIR.TAG" && has_cachedir_signature(&entry.path(), &meta) {
            nodes[0].cache_tag = true;
        }
        if meta.is_dir() {
            if meta.dev() == ctx.dev {
                subdirs.push((entry.path(), name, meta));
            }
            continue;
        }
        nodes.push(Node {
            name,
            size: disk_size(&meta, ctx),
            parent: 0,
            descendants: 0,
            is_dir: false,
            cache_tag: false,
        });
    }

    // Each subfolder counts itself when it is scanned.
    ctx.entries.fetch_add(nodes.len() as u64, Ordering::Relaxed);
    ctx.bytes
        .fetch_add(nodes.iter().map(|n| n.size).sum(), Ordering::Relaxed);
    ctx.report(path);

    let subtrees: Vec<Vec<Node>> = subdirs
        .into_par_iter()
        .map(|(p, n, m)| scan_dir(&p, n, &m, ctx))
        .collect();
    for subtree in subtrees {
        let offset = nodes.len() as u32;
        nodes.extend(subtree.into_iter().map(|mut node| {
            node.parent = match node.parent {
                NO_PARENT => 0,
                p => p + offset,
            };
            node
        }));
    }

    nodes[0].descendants = nodes.len() as u32 - 1;
    nodes[0].size += nodes[1..]
        .iter()
        .filter(|n| n.parent == 0)
        .map(|n| n.size)
        .sum::<u64>();
    nodes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scan_builds_preorder_tree_with_sizes() {
        let dir = std::env::temp_dir().join(format!("dclean-test-{}", std::process::id()));
        fs::create_dir_all(dir.join("a/b")).unwrap();
        fs::write(dir.join("a/b/big"), vec![1u8; 64 * 1024]).unwrap();
        fs::write(dir.join("top"), b"x").unwrap();
        fs::hard_link(dir.join("a/b/big"), dir.join("a/link")).unwrap();

        let tree = scan(&dir).unwrap();
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(tree.nodes.len(), 6); // root, top, a, link, b, big
        assert_eq!(tree.nodes[0].descendants, 5);
        assert_eq!(tree.children(0).count(), 2);

        let big = tree.nodes.iter().position(|n| &*n.name == "big").unwrap() as u32;
        assert!(tree.path(big).ends_with("a/b/big"));

        // The hardlink pair is counted once.
        let files: u64 = tree
            .nodes
            .iter()
            .filter(|n| !n.is_dir)
            .map(|n| n.size)
            .sum();
        assert!((64 * 1024..2 * 64 * 1024).contains(&files));

        // A directory size includes its children.
        let a = tree
            .children(0)
            .find(|&i| &*tree.nodes[i as usize].name == "a")
            .unwrap();
        let sum: u64 = tree.children(a).map(|i| tree.nodes[i as usize].size).sum();
        assert!(tree.nodes[a as usize].size >= sum);
    }

    #[test]
    fn cachedir_tag_marks_only_a_regular_signed_tag() {
        let dir = std::env::temp_dir().join(format!("dclean-tag-{}", std::process::id()));
        for d in ["good", "bad", "link", "plain"] {
            fs::create_dir_all(dir.join(d)).unwrap();
        }
        let mut tag = CACHEDIR_SIGNATURE.to_vec();
        tag.extend_from_slice(b"\n# a cache\n");
        fs::write(dir.join("good/CACHEDIR.TAG"), &tag).unwrap();
        fs::write(dir.join("bad/CACHEDIR.TAG"), b"Signature: wrong").unwrap();
        std::os::unix::fs::symlink(dir.join("good/CACHEDIR.TAG"), dir.join("link/CACHEDIR.TAG"))
            .unwrap();

        let tree = scan(&dir).unwrap();
        fs::remove_dir_all(&dir).unwrap();

        let tagged = |name: &str| {
            tree.nodes
                .iter()
                .find(|n| &*n.name == name)
                .unwrap()
                .cache_tag
        };
        assert!(tagged("good"));
        assert!(!tagged("bad"), "a wrong signature is not a tag");
        assert!(!tagged("link"), "a symlinked tag is not followed");
        assert!(!tagged("plain"));
        // The flag fits in the padding: a node stays 40 bytes on 64-bit targets.
        assert_eq!(std::mem::size_of::<Node>(), 40);
    }

    #[test]
    fn scan_with_reports_progress_and_stops_on_cancel() {
        let dir = std::env::temp_dir().join(format!("dclean-progress-{}", std::process::id()));
        fs::create_dir_all(dir.join("a")).unwrap();
        fs::write(dir.join("a/f"), b"x").unwrap();

        let reports = Mutex::new(Vec::new());
        let tree = scan_with(&dir, &AtomicBool::new(false), &|entries, bytes, _| {
            reports.lock().unwrap().push((entries, bytes));
        })
        .unwrap();
        let cancelled = scan_with(&dir, &AtomicBool::new(true), &|_, _, _| {});
        fs::remove_dir_all(&dir).unwrap();

        // The first folder reports at once; later ones wait for the throttle.
        let reports = reports.into_inner().unwrap();
        assert!(!reports.is_empty() && reports[0].0 >= 1);
        assert_eq!(tree.nodes.len(), 3);
        assert_eq!(
            cancelled.unwrap_err().kind(),
            std::io::ErrorKind::Interrupted
        );
    }

    #[test]
    fn scan_keeps_the_unreadable_entries_by_path_and_reason() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("dclean-unreadable-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("closed")).unwrap();
        fs::create_dir_all(dir.join("listable")).unwrap();
        fs::write(dir.join("listable/f"), b"x").unwrap();
        // Root reads every folder, so the denials below cannot happen.
        if fs::metadata(&dir).unwrap().uid() == 0 {
            fs::remove_dir_all(&dir).unwrap();
            return;
        }
        let mode = |name: &str, bits: u32| {
            fs::set_permissions(dir.join(name), fs::Permissions::from_mode(bits)).unwrap();
        };
        // 000: the folder cannot be listed. 444: it lists, but its entries cannot be read.
        mode("closed", 0o000);
        mode("listable", 0o444);
        let tree = scan(&dir);
        mode("closed", 0o755);
        mode("listable", 0o755);
        fs::remove_dir_all(&dir).unwrap();

        let tree = tree.unwrap();
        let mut found: Vec<_> = tree
            .unreadable
            .iter()
            .map(|u| (u.path.clone(), u.operation, u.reason))
            .collect();
        found.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(
            found,
            [
                (
                    dir.join("closed").display().to_string(),
                    ReadOp::ReadDir,
                    UnreadableReason::Denied
                ),
                (
                    dir.join("listable/f").display().to_string(),
                    ReadOp::Metadata,
                    UnreadableReason::Denied
                ),
            ]
        );
        assert_eq!(tree.errors, 2);
    }
}
