//! Disk usage tree: a flat arena of nodes in pre-order, built by a parallel scan.

use std::collections::HashSet;
use std::fs;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Instant;

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::Mounts;
use crate::fsmeta::Stat;
#[cfg(target_os = "macos")]
use crate::fsmeta::bulk::read_dir_stats;
#[cfg(not(target_os = "macos"))]
use crate::fsmeta::read_dir_stats;
use crate::rules::{CACHEDIR_TAG_RULE, Rule};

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

impl UnreadableReason {
    pub fn of(error: &std::io::Error) -> Self {
        match error.kind() {
            std::io::ErrorKind::PermissionDenied => Self::Denied,
            std::io::ErrorKind::NotFound => Self::Missing,
            _ => Self::Error,
        }
    }

    /// The reason in words, in lower case.
    pub fn text(self) -> &'static str {
        match self {
            Self::Denied => "permission denied",
            Self::Missing => "gone during the scan",
            Self::Error => "read error",
        }
    }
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
            reason: UnreadableReason::of(error),
        }
    }
}

/// One file or directory. Nodes are stored in pre-order, so the subtree of
/// node `i` is the range `i..=i + descendants`.
#[derive(Debug, Clone)]
pub struct Node {
    /// Where the name starts in `Tree::names`. A u64 lets the names of one scan pass 4 GiB, and
    /// the node still has 32 bytes.
    pub name_at: u64,
    /// Allocated size on disk (st_blocks * 512), including all descendants.
    pub size: u64,
    pub parent: u32,
    pub descendants: u32,
    /// The modification time of the entry itself, in Unix seconds: 0 when it is unknown or before
    /// 1970, and `u32::MAX` after 2106. It fits in the padding of the node, so it adds no byte.
    pub mtime: u32,
    /// The length of the name in bytes. It fits in the padding of the node, so it adds no byte.
    pub name_len: u16,
    pub is_dir: bool,
    /// A directory that holds a valid `CACHEDIR.TAG`. This flag fits in the padding of the
    /// node, so it adds no byte per node.
    pub cache_tag: bool,
}

// 32 bytes for each node, which a scan holds by the million.
#[cfg(target_pointer_width = "64")]
const _: () = assert!(std::mem::size_of::<Node>() == 32);

/// The `Node::name_len` of a file name. A file name has at most 1023 bytes (ZFS with long names;
/// most file systems allow 255 bytes or 255 UTF-16 units), so it has at most 3069 bytes after the
/// lossy conversion to UTF-8, where each byte can become 3, and always fits.
fn file_name_len(name: &str) -> u16 {
    name.len() as u16
}

/// The first bytes of a valid `CACHEDIR.TAG` file (https://bford.info/cachedir/).
pub const CACHEDIR_SIGNATURE: &[u8; 43] = b"Signature: 8a477f597d28d172789f06886806bc55";

/// True when the regular file `path`, which `meta` (not following symlinks) describes,
/// starts with the `CACHEDIR.TAG` signature. A symlinked tag or a file that was replaced
/// after `meta` was read is refused.
fn has_cachedir_signature(path: &Path, meta: &Stat) -> bool {
    use std::io::Read;
    if !meta.is_file {
        return false;
    }
    let Ok(mut file) = fs::File::open(path) else {
        return false;
    };
    // The open follows a symlink, so the file must be the same one that the scan saw.
    let same = crate::fsmeta::file_identity(&file)
        .is_ok_and(|id| meta.identity(path).is_ok_and(|seen| seen == id));
    let mut head = [0u8; 43];
    same && file.read_exact(&mut head).is_ok() && &head == CACHEDIR_SIGNATURE
}

#[derive(Debug, Default)]
pub struct Tree {
    pub root: PathBuf,
    pub nodes: Vec<Node>,
    /// The names of all nodes, in the order of `nodes`, one after the other. One buffer for all
    /// names costs less memory than one heap string for each node. Read a name with [`Tree::name`].
    pub names: String,
    /// Number of entries that could not be read (permission denied, races).
    pub errors: u64,
    /// The first `UNREADABLE_SAMPLE` of them.
    pub unreadable: Vec<Unreadable>,
    /// Each file with more than one link, as `(inode, node)`, sorted: a [`Graft`] of this tree
    /// counts them again.
    // ponytail: 16 B per hardlinked file kept for a graft; move links into State.graftable and drop them when the graft expires if pnpm-heavy trees show the cost.
    pub links: Vec<(u64, u32)>,
}

/// The tree of an earlier scan, which a scan of a parent folder copies instead of reading the
/// folder `tree.root` again. The scan copies it only when that folder still has the identity
/// `id`, as [`crate::fsmeta::identity`] gives it. The caller decides if the tree is recent enough.
#[derive(Clone, Copy)]
pub struct Graft<'t> {
    pub tree: &'t Tree,
    pub id: (u64, u64),
}

/// The slot of a [`FolderId`] that names the root of the [`Graft`] of a scan.
const GRAFT: u32 = u32::MAX;

/// The name of `node`, whose name is in `names`.
fn name_of<'n>(node: &Node, names: &'n str) -> &'n str {
    let at = node.name_at as usize;
    &names[at..at + usize::from(node.name_len)]
}

impl Tree {
    /// The name of node `i`: the folder of `root` for node 0, else one file name.
    pub fn name(&self, i: u32) -> &str {
        name_of(&self.nodes[i as usize], &self.names)
    }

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
            parts.push(self.name(i));
            i = self.nodes[i as usize].parent;
        }
        let mut path = self.root.clone();
        path.extend(parts.into_iter().rev());
        path
    }
}

/// Receives `(entries, bytes, unreadable, current folder)` during a scan, at most every
/// `REPORT_EVERY_MS`, and once more with the totals when the walk ends. The bytes during the walk
/// count each hardlinked file in full; the last report counts it once.
pub type Progress<'a> = &'a (dyn Fn(u64, u64, u64, &Path) + Sync);

/// Receives `(path, disk size, rule, marker name)` of each project artifact as soon as its
/// folder is scanned. It finds what `find_artifacts` finds in the tree. The size counts each
/// hardlinked file in full; the tree counts it once after the walk.
pub type FoundHook<'a> = &'a (dyn Fn(&Path, u64, &Rule, &str) + Sync);

pub const REPORT_EVERY_MS: u64 = 100;

/// Lets a progress report through at most every `REPORT_EVERY_MS`, across threads.
pub struct Throttle {
    started: Instant,
    /// Milliseconds since `started` at which the next report is due.
    next: AtomicU64,
}

impl Default for Throttle {
    fn default() -> Self {
        Self::new()
    }
}

impl Throttle {
    pub fn new() -> Self {
        Self {
            started: Instant::now(),
            next: AtomicU64::new(0),
        }
    }

    /// True when a report is due. Only the thread that moves the deadline gets true, so reports
    /// stay throttled.
    pub fn due(&self) -> bool {
        let now = u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX);
        let due = self.next.load(Ordering::Relaxed);
        now >= due
            && self
                .next
                .compare_exchange(
                    due,
                    now + REPORT_EVERY_MS,
                    Ordering::Relaxed,
                    Ordering::Relaxed,
                )
                .is_ok()
    }
}

/// Where a folder sits relative to the project artifacts of a scan.
enum Place<'r> {
    Root,
    /// Not an artifact by name; a valid `CACHEDIR.TAG` can still make it one.
    Plain,
    /// An artifact by name: its rule and the sibling that matched a marker.
    Named(&'r Rule, Box<str>),
    /// Below an artifact, where nothing more is detected.
    Inside,
}

struct Ctx<'a> {
    rules: &'a [Rule],
    tag_rule: Option<&'a Rule>,
    found: FoundHook<'a>,
    dev: u64,
    /// The mount points strictly below the root, as paths below the root that the scan builds.
    /// A bind mount keeps the `dev` of its source, so only the mount table shows it.
    mounts: HashSet<PathBuf>,
    errors: AtomicU64,
    unreadable: Mutex<Vec<Unreadable>>,
    cancel: &'a AtomicBool,
    progress: Progress<'a>,
    entries: AtomicU64,
    bytes: AtomicU64,
    throttle: Throttle,
    /// One chunk for each rayon thread, and a last one for a caller outside the pool.
    chunks: Vec<Mutex<Chunk>>,
    graft: Option<Graft<'a>>,
    /// Set when the walk copied `graft`.
    grafted: AtomicBool,
}

impl<'a> Ctx<'a> {
    fn unreadable(&self, path: &Path, operation: ReadOp, error: &std::io::Error) {
        self.errors.fetch_add(1, Ordering::Relaxed);
        let mut sample = self.unreadable.lock().unwrap();
        if sample.len() < UNREADABLE_SAMPLE {
            sample.push(Unreadable::new(path, operation, error));
        }
    }

    fn report(&self, current: &Path) {
        if self.throttle.due() {
            (self.progress)(
                self.entries.load(Ordering::Relaxed),
                self.bytes.load(Ordering::Relaxed),
                self.errors.load(Ordering::Relaxed),
                current,
            );
        }
    }

    /// The subtree of the folder `path`, which `meta` describes, when the graft is that folder.
    /// The unreadable entries of the graft count again, as the walk counts its own.
    fn graft_at(&self, path: &Path, meta: &Stat) -> Option<Scanned> {
        let Graft { tree, id } = self.graft?;
        let root = tree.nodes.first()?;
        if path != tree.root || meta.identity(path).ok()? != id {
            return None;
        }
        self.grafted.store(true, Ordering::Relaxed);
        self.entries
            .fetch_add(tree.nodes.len() as u64, Ordering::Relaxed);
        self.bytes.fetch_add(root.size, Ordering::Relaxed);
        self.errors.fetch_add(tree.errors, Ordering::Relaxed);
        let mut sample = self.unreadable.lock().unwrap();
        let room = UNREADABLE_SAMPLE.saturating_sub(sample.len());
        sample.extend(tree.unreadable.iter().take(room).cloned());
        Some(Scanned {
            id: (GRAFT, 0),
            size: root.size,
            cache_tag: root.cache_tag,
        })
    }

    /// The rule and marker of a folder at `place` when it is an artifact. A tag is only a hint,
    /// so a named rule wins over it, as in `find_artifacts`.
    fn artifact<'p>(&self, place: &'p Place<'a>, cache_tag: bool) -> Option<(&'a Rule, &'p str)> {
        match place {
            Place::Named(rule, marker) => Some((rule, marker)),
            Place::Plain if cache_tag => self.tag_rule.map(|r| (r, "CACHEDIR.TAG")),
            _ => None,
        }
    }

    /// The place of a subfolder `name` of a folder whose entries are `siblings`.
    fn place_of(&self, name: &str, siblings: &[&str], parent_is_artifact: bool) -> Place<'a> {
        if parent_is_artifact {
            return Place::Inside;
        }
        self.rules
            .iter()
            .find_map(|r| {
                if !r.dirs.iter().any(|d| d == name) {
                    return None;
                }
                let marker = siblings.iter().find(|s| r.matches_marker(s))?;
                Some(Place::Named(r, (*marker).into()))
            })
            .unwrap_or(Place::Plain)
    }
}

/// Scans `root` in parallel. Does not follow symlinks and does not cross mount points: a folder
/// on another device, or a mount point in the mount table, such as a bind mount.
pub fn scan(root: &Path) -> std::io::Result<Tree> {
    scan_with_graft(
        root,
        &AtomicBool::new(false),
        &|_, _, _, _| {},
        &[],
        &|_, _, _, _| {},
        None,
    )
    .map(|(tree, _)| tree)
}

/// Like [`scan`], and reports progress through `progress` and each project artifact of `rules`
/// through `found`. Setting `cancel` stops the scan soon after, with an `Interrupted` error.
/// Reads the mount table once; a failed read fails the scan with its reason. It copies the subtree
/// of `graft` when the walk reaches its folder; the flag is true when the walk copied it.
pub fn scan_with_graft(
    root: &Path,
    cancel: &AtomicBool,
    progress: Progress<'_>,
    rules: &[Rule],
    found: FoundHook<'_>,
    graft: Option<Graft<'_>>,
) -> std::io::Result<(Tree, bool)> {
    let mounts = mount_table(Mounts::read())?;
    scan_in(root, &mounts, cancel, progress, rules, found, graft)
}

/// The mount table of a scan from `read`: a failed read fails the scan with its reason, and
/// never gives an empty table.
fn mount_table(read: Result<Mounts, crate::Error>) -> std::io::Result<Mounts> {
    read.map_err(std::io::Error::other)
}

/// Like [`scan`], with the mount table `mounts`, which a caller has read already.
pub(crate) fn scan_at(root: &Path, mounts: &Mounts) -> std::io::Result<Tree> {
    scan_in(
        root,
        mounts,
        &AtomicBool::new(false),
        &|_, _, _, _| {},
        &[],
        &|_, _, _, _| {},
        None,
    )
    .map(|(tree, _)| tree)
}

/// Like [`scan_with_graft`], with the mount table `mounts`.
pub(crate) fn scan_in<'a>(
    root: &Path,
    mounts: &Mounts,
    cancel: &'a AtomicBool,
    progress: Progress<'a>,
    rules: &'a [Rule],
    found: FoundHook<'a>,
    graft: Option<Graft<'a>>,
) -> std::io::Result<(Tree, bool)> {
    let meta = Stat::of(&fs::symlink_metadata(root)?);
    let mut ctx = Ctx {
        rules,
        tag_rule: rules.iter().find(|r| r.id == CACHEDIR_TAG_RULE),
        found,
        dev: meta.dev,
        mounts: mounts.below(root)?,
        errors: AtomicU64::new(0),
        unreadable: Mutex::default(),
        cancel,
        progress,
        entries: AtomicU64::new(0),
        bytes: AtomicU64::new(0),
        throttle: Throttle::new(),
        chunks: (0..=rayon::current_num_threads())
            .map(|_| Mutex::default())
            .collect(),
        graft,
        grafted: AtomicBool::new(false),
    };
    let root_name = root.display().to_string();
    let root_folder = scan_dir(
        root,
        &root_name,
        u16::try_from(root_name.len()).map_err(|_| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "the path of the folder is longer than 65535 bytes",
            )
        })?,
        &meta,
        &ctx,
        &Place::Root,
    )
    .id;
    if cancel.load(Ordering::Relaxed) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::Interrupted,
            "scan cancelled",
        ));
    }
    let chunks = std::mem::take(&mut ctx.chunks)
        .into_iter()
        .map(|c| {
            let mut c: Chunk = c.into_inner().unwrap();
            // The arena comes next, so the chunks give back what they reserved beyond their entries.
            c.nodes.shrink_to_fit();
            c.names.shrink_to_fit();
            c.links.shrink_to_fit();
            c.children.shrink_to_fit();
            c
        })
        .collect();
    let copied = ctx.grafted.load(Ordering::Relaxed);
    let graft = graft.filter(|_| copied).map(|g| g.tree);
    let (mut nodes, names, links) = lay_out(chunks, root_folder, graft);
    let links = count_links_once(&mut nodes, links);
    // The last report holds the totals of the whole walk, with each hardlinked file counted once.
    progress(
        ctx.entries.load(Ordering::Relaxed),
        nodes[0].size,
        ctx.errors.load(Ordering::Relaxed),
        root,
    );
    let tree = Tree {
        root: root.to_path_buf(),
        nodes,
        names,
        errors: ctx.errors.into_inner(),
        unreadable: ctx.unreadable.into_inner().unwrap(),
        links,
    };
    Ok((tree, copied))
}

/// A file with more than one link: its inode and its index in an arena. The scan stays on one
/// device, so the inode alone names the file.
type Link = (u64, u32);

// 16 bytes for each link of a hardlinked file, which a scan of a package store holds by the million.
#[cfg(target_pointer_width = "64")]
const _: () = assert!(std::mem::size_of::<Link>() == 16);

/// Keeps the size of each hardlinked file at its first path in pre-order, sets the size of its
/// other links to 0, and takes that size off their folders. The sort puts the links of one file
/// together, the first path in pre-order first, so the result is the same on every scan. Returns
/// the sorted links.
fn count_links_once(nodes: &mut [Node], mut links: Vec<Link>) -> Vec<Link> {
    links.sort_unstable();
    for pair in links.windows(2) {
        let ((first, _), (key, i)) = (pair[0], pair[1]);
        if key != first {
            continue;
        }
        let size = std::mem::take(&mut nodes[i as usize].size);
        let mut parent = nodes[i as usize].parent;
        while parent != NO_PARENT {
            nodes[parent as usize].size -= size;
            parent = nodes[parent as usize].parent;
        }
    }
    links
}

/// The nodes that one thread of the walk writes, one folder after the other: the node of a folder,
/// then the nodes of its files. Name and link indices are local to the chunk. In the chunk, the
/// node of a folder holds its subfolders: `parent` is where they start in `children`, and
/// `descendants` is how many there are. [`lay_out`] sets both fields.
#[derive(Default)]
struct Chunk {
    nodes: Vec<Node>,
    names: String,
    /// In the order of `nodes`.
    links: Vec<Link>,
    /// The subfolders of each folder, in the order of the arena.
    children: Vec<FolderId>,
}

/// The chunk of a folder and the index of its node in that chunk.
type FolderId = (u32, u32);

/// What a parent needs of a scanned subfolder.
struct Scanned {
    id: FolderId,
    /// The size of the whole subtree.
    size: u64,
    cache_tag: bool,
}

impl Scanned {
    /// The folder at `at` in `chunk`, the chunk of `slot`, with the size of its own node and files.
    fn of(chunk: &Chunk, slot: usize, at: usize) -> Self {
        Self {
            id: (slot as u32, at as u32),
            size: chunk.nodes[at..].iter().map(|n| n.size).sum(),
            cache_tag: chunk.nodes[at].cache_tag,
        }
    }
}

/// Scans one directory into the chunk of the current thread, and its subfolders in parallel. A
/// file with more than one link counts its full size here; [`count_links_once`] counts it once
/// after the walk.
fn scan_dir<'a>(
    path: &Path,
    name: &str,
    name_len: u16,
    meta: &Stat,
    ctx: &Ctx<'a>,
    place: &Place<'a>,
) -> Scanned {
    // A rayon task never moves to another thread, so its slot stays the same.
    let slot = rayon::current_thread_index().unwrap_or(ctx.chunks.len() - 1);
    let mut guard = ctx.chunks[slot].lock().unwrap();
    let chunk = &mut *guard;
    let at = chunk.nodes.len();
    let name_at = chunk.names.len() as u64;
    chunk.names.push_str(name);
    chunk.nodes.push(Node {
        name_at,
        name_len,
        size: meta.disk_bytes,
        // No subfolders until the walk of this folder ends.
        parent: 0,
        descendants: 0,
        mtime: meta.mtime,
        is_dir: true,
        cache_tag: false,
    });
    // Reading a dataless (cloud-only) folder downloads it.
    if ctx.cancel.load(Ordering::Relaxed) || meta.dataless {
        return Scanned::of(chunk, slot, at);
    }
    let mut subdirs = Vec::new();

    // `meta` of a symlinked scan root is not a folder, so only that open follows a symlink.
    let listed = read_dir_stats(path, meta.is_dir, |entry| {
        // A folder can hold millions of entries.
        if ctx.cancel.load(Ordering::Relaxed) {
            return ControlFlow::Break(());
        }
        let (file_name, meta) = match entry {
            Ok(entry) => entry,
            Err(e) => {
                ctx.unreadable(path, ReadOp::ReadDir, &e);
                return ControlFlow::Continue(());
            }
        };
        let meta = match meta {
            Ok(meta) => meta,
            Err(e) => {
                ctx.unreadable(&path.join(file_name), ReadOp::Metadata, &e);
                return ControlFlow::Continue(());
            }
        };
        let name = file_name.to_string_lossy();
        // Only a folder with an entry named CACHEDIR.TAG pays for the 43-byte read.
        if name == "CACHEDIR.TAG" && has_cachedir_signature(&path.join(file_name), &meta) {
            chunk.nodes[at].cache_tag = true;
        }
        if meta.is_dir {
            let path = path.join(file_name);
            if meta.dev == ctx.dev && !ctx.mounts.contains(&path) {
                subdirs.push((path, Box::<str>::from(name), meta));
            }
            return ControlFlow::Continue(());
        }
        // A file on another device is a mount point of one file, a rare case. Its inode can equal
        // an inode of the scan device, so it stays out of the list and counts in full.
        if let Some(ino) = meta.link
            && meta.dev == ctx.dev
        {
            chunk.links.push((ino, chunk.nodes.len() as u32));
        }
        chunk.nodes.push(Node {
            name_at: chunk.names.len() as u64,
            name_len: file_name_len(&name),
            size: meta.disk_bytes,
            parent: 0,
            descendants: 0,
            mtime: meta.mtime,
            is_dir: false,
            cache_tag: false,
        });
        chunk.names.push_str(&name);
        ControlFlow::Continue(())
    });
    if let Err(e) = listed {
        ctx.unreadable(path, ReadOp::ReadDir, &e);
        return Scanned::of(chunk, slot, at);
    }
    if ctx.cancel.load(Ordering::Relaxed) {
        return Scanned::of(chunk, slot, at);
    }
    let mut scanned = Scanned::of(chunk, slot, at);
    let own = &chunk.nodes[at..];

    // Each subfolder counts itself when it is scanned.
    ctx.entries.fetch_add(own.len() as u64, Ordering::Relaxed);
    ctx.bytes.fetch_add(scanned.size, Ordering::Relaxed);

    // Decided before the recursion, so an artifact is reported as soon as its folder ends.
    let is_artifact =
        matches!(place, Place::Inside) || ctx.artifact(place, scanned.cache_tag).is_some();
    let places: Vec<Place<'a>> = {
        let siblings: Vec<&str> = own[1..]
            .iter()
            .map(|n| name_of(n, &chunk.names))
            .chain(subdirs.iter().map(|(_, n, _)| &**n))
            .collect();
        subdirs
            .iter()
            .map(|(_, n, _)| ctx.place_of(n, &siblings, is_artifact))
            .collect()
    };
    // The subfolders can run on this thread while it waits, and they lock this chunk.
    drop(guard);
    ctx.report(path);
    let subtrees: Vec<Scanned> = subdirs
        .into_par_iter()
        .zip(places)
        .map(|((p, n, m), place)| {
            let subtree = ctx
                .graft_at(&p, &m)
                .unwrap_or_else(|| scan_dir(&p, &n, file_name_len(&n), &m, ctx, &place));
            if let Some((rule, marker)) = ctx.artifact(&place, subtree.cache_tag)
                && !ctx.cancel.load(Ordering::Relaxed)
            {
                (ctx.found)(&p, subtree.size, rule, marker);
            }
            subtree
        })
        .collect();
    scanned.size += subtrees.iter().map(|s| s.size).sum::<u64>();
    let mut guard = ctx.chunks[slot].lock().unwrap();
    let children_at = guard.children.len() as u32;
    guard.children.extend(subtrees.iter().map(|s| s.id));
    let node = &mut guard.nodes[at];
    node.parent = children_at;
    node.descendants = subtrees.len() as u32;
    scanned
}

/// Lays out the folders of `chunks` in pre-order from the folder `root`, and returns the nodes,
/// names, and links of [`Tree`]. Each node and name is copied once, also the nodes of `graft`.
// ponytail: the chunks and the arena coexist in lay_out (about 2x node and name bytes at peak); free each chunk once it is laid out, or write the arena in place, if peak memory on 10M+ entries matters.
fn lay_out(
    chunks: Vec<Chunk>,
    root: FolderId,
    graft: Option<&Tree>,
) -> (Vec<Node>, String, Vec<Link>) {
    // Exact allocations: a doubling Vec would hold up to twice the bytes it needs.
    let (g_nodes, g_names, g_links) = graft.map_or((0, 0, 0), |t| {
        (
            t.nodes.len(),
            t.names.len() + t.root.as_os_str().len(),
            t.links.len(),
        )
    });
    let mut nodes =
        Vec::with_capacity(chunks.iter().map(|c| c.nodes.len()).sum::<usize>() + g_nodes);
    let mut names =
        String::with_capacity(chunks.iter().map(|c| c.names.len()).sum::<usize>() + g_names);
    let mut links =
        Vec::with_capacity(chunks.iter().map(|c| c.links.len()).sum::<usize>() + g_links);
    let mut stack = vec![(root, NO_PARENT)];
    while let Some(((slot, at), parent)) = stack.pop() {
        if slot == GRAFT {
            if let Some(tree) = graft {
                copy_graft(tree, parent, &mut nodes, &mut names, &mut links);
            }
            continue;
        }
        let chunk = &chunks[slot as usize];
        // The files of a folder follow its node, up to the node of the next folder.
        let files = chunk.nodes[at as usize + 1..]
            .iter()
            .take_while(|n| !n.is_dir)
            .count();
        let own = &chunk.nodes[at as usize..=at as usize + files];
        let to = nodes.len() as u32;
        // The names of a folder and its files follow each other in the chunk.
        let first = own[0].name_at;
        let base = names.len() as u64;
        let end = own[files].name_at + u64::from(own[files].name_len);
        names.push_str(&chunk.names[first as usize..end as usize]);
        nodes.extend(own.iter().enumerate().map(|(k, node)| Node {
            name_at: node.name_at - first + base,
            parent: if k == 0 { parent } else { to },
            descendants: 0,
            ..node.clone()
        }));
        let from = chunk.links.partition_point(|&(_, i)| i < at);
        let own_links = chunk.links[from..]
            .iter()
            .take_while(|&&(_, i)| i <= at + files as u32);
        links.extend(own_links.map(|&(ino, i)| (ino, i - at + to)));
        // Reversed, so that the first subfolder comes off the stack first.
        let (children_at, count) = (own[0].parent as usize, own[0].descendants as usize);
        let children = &chunk.children[children_at..children_at + count];
        stack.extend(children.iter().rev().map(|&id| (id, to)));
    }
    // A node comes after its parent, so one pass from the end adds each subtree to its parent.
    for i in (1..nodes.len()).rev() {
        let (size, descendants, parent) = (nodes[i].size, nodes[i].descendants, nodes[i].parent);
        let parent = &mut nodes[parent as usize];
        parent.size += size;
        parent.descendants += descendants + 1;
    }
    (nodes, names, links)
}

/// Appends the nodes of `tree` as a subfolder of `parent`, as the walk writes them: each folder
/// with the size of its own entry, so that [`lay_out`] adds the subtrees again, and each
/// hardlinked file in its links, so that [`count_links_once`] counts it once in the new tree.
fn copy_graft(
    tree: &Tree,
    parent: u32,
    nodes: &mut Vec<Node>,
    names: &mut String,
    links: &mut Vec<Link>,
) {
    let to = nodes.len() as u32;
    let root = &tree.nodes[0];
    // The root of the tree has its full path as its name; here it is one folder of the walk.
    let name = tree
        .root
        .file_name()
        .map(|n| n.to_string_lossy())
        .unwrap_or_default();
    let base = names.len() as u64;
    names.push_str(&name);
    let skip = root.name_at + u64::from(root.name_len);
    names.push_str(&tree.names[skip as usize..]);
    let shift = base + name.len() as u64;
    nodes.extend(tree.nodes.iter().enumerate().map(|(k, node)| {
        let mut node = node.clone();
        if k == 0 {
            (node.name_at, node.name_len, node.parent) = (base, file_name_len(&name), parent);
        } else {
            (node.name_at, node.parent) = (node.name_at - skip + shift, node.parent + to);
        }
        node.descendants = 0;
        node
    }));
    for node in &tree.nodes[1..] {
        let folder = &mut nodes[(node.parent + to) as usize];
        folder.size = folder.size.saturating_sub(node.size);
    }
    // The tree gave the size of each hardlinked file to its first link in pre-order, which stays
    // first among its links in the graft, so count_links_once only adds the links outside it.
    links.extend(tree.links.iter().map(|&(ino, i)| (ino, i + to)));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The first node of `tree` named `name`.
    fn node_named(tree: &Tree, name: &str) -> u32 {
        (0..tree.nodes.len() as u32)
            .find(|&i| tree.name(i) == name)
            .unwrap_or_else(|| panic!("no node named {name}"))
    }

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

        let big = node_named(&tree, "big");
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
        let a = tree.children(0).find(|&i| tree.name(i) == "a").unwrap();
        let sum: u64 = tree.children(a).map(|i| tree.nodes[i as usize].size).sum();
        assert!(tree.nodes[a as usize].size >= sum);
    }

    #[test]
    fn names_read_back_from_the_arena() {
        let dir = std::env::temp_dir().join(format!("dclean-names-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        // Names of one byte and of multi-byte characters, also inside a subfolder, whose names
        // the join moves to another place in the buffer.
        fs::create_dir_all(dir.join("日本/sub")).unwrap();
        fs::write(dir.join("x"), b"x").unwrap();
        fs::write(dir.join("café"), b"x").unwrap();
        fs::write(dir.join("日本/🦀.txt"), b"x").unwrap();
        fs::write(dir.join("日本/sub/y"), b"x").unwrap();
        let mut expected = vec!["x", "café", "日本", "🦀.txt", "sub", "y"];
        // A name that is not UTF-8 reads back as its lossy form, as the scan stores it.
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStrExt;
            let name = std::ffi::OsStr::from_bytes(b"bad\xff");
            // Some filesystems, such as APFS, refuse a name that is not UTF-8.
            if fs::write(dir.join("日本/sub").join(name), b"x").is_ok() {
                expected.push("bad\u{fffd}");
            }
        }

        let tree = scan_at(&dir, &Mounts(Vec::new())).unwrap();
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(tree.name(0), dir.display().to_string());
        let mut names: Vec<&str> = (1..tree.nodes.len() as u32).map(|i| tree.name(i)).collect();
        names.sort_unstable();
        expected.sort_unstable();
        assert_eq!(names, expected);
        let crab = node_named(&tree, "🦀.txt");
        assert_eq!(tree.path(crab), dir.join("日本/🦀.txt"));
        // Each name has its own length: the names fill the buffer once, with no gap and no overlap.
        let mut spans: Vec<(u64, u64)> = tree
            .nodes
            .iter()
            .map(|n| (n.name_at, n.name_at + u64::from(n.name_len)))
            .collect();
        spans.sort_unstable();
        assert_eq!(spans[0].0, 0);
        assert!(spans.windows(2).all(|w| w[0].1 == w[1].0), "{spans:?}");
        assert_eq!(spans.last().unwrap().1, tree.names.len() as u64);
    }

    #[test]
    fn scan_of_a_deep_chain_reaches_the_serial_open() {
        // 40 levels below the temp folder pass the depth from which macOS opens one folder at a time.
        let dir = std::env::temp_dir().join(format!("dclean-deep-chain-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut folder = dir.clone();
        for _ in 0..40 {
            folder.push("d");
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("f"), b"x").unwrap();
        }
        let depth = folder.components().count();

        let tree = scan_at(&dir, &Mounts(Vec::new()));
        fs::remove_dir_all(&dir).unwrap();

        assert!(
            depth > 32,
            "the chain must reach the serial open, depth {depth}"
        );
        // The root, 40 folders, and 40 files.
        assert_eq!(tree.unwrap().nodes.len(), 81);
    }

    #[test]
    fn cachedir_tag_replaced_after_the_scan_read_it_is_refused() {
        let dir = std::env::temp_dir().join(format!("dclean-tag-swap-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let seen = dir.join("seen");
        let tag = dir.join("CACHEDIR.TAG");
        fs::write(&seen, b"not a tag").unwrap();
        fs::write(&tag, CACHEDIR_SIGNATURE).unwrap();
        // `meta` describes the file that the scan saw; `tag` stands for the file that replaced it.
        let meta = Stat::of(&fs::symlink_metadata(&seen).unwrap());

        let signed = has_cachedir_signature(&tag, &meta);
        fs::remove_dir_all(&dir).unwrap();

        assert!(!signed);
    }

    #[cfg(unix)]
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

        let tagged = |name: &str| tree.nodes[node_named(&tree, name) as usize].cache_tag;
        assert!(tagged("good"));
        assert!(!tagged("bad"), "a wrong signature is not a tag");
        assert!(!tagged("link"), "a symlinked tag is not followed");
        assert!(!tagged("plain"));
    }

    #[test]
    fn scan_with_reports_progress_and_stops_on_cancel() {
        let dir = std::env::temp_dir().join(format!("dclean-progress-{}", std::process::id()));
        fs::create_dir_all(dir.join("a")).unwrap();
        fs::write(dir.join("a/f"), b"x").unwrap();

        let reports = Mutex::new(Vec::new());
        let tree = scan_with_graft(
            &dir,
            &AtomicBool::new(false),
            &|entries, bytes, _, _| {
                reports.lock().unwrap().push((entries, bytes));
            },
            &[],
            &|_, _, _, _| {},
            None,
        )
        .map(|(tree, _)| tree)
        .unwrap();
        let cancelled = scan_with_graft(
            &dir,
            &AtomicBool::new(true),
            &|_, _, _, _| {},
            &[],
            &|_, _, _, _| {},
            None,
        )
        .map(|(tree, _)| tree);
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

    #[cfg(unix)]
    #[test]
    fn scan_keeps_the_unreadable_entries_by_path_and_reason() {
        use std::os::unix::fs::MetadataExt;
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

    /// A temp folder with two projects, a nested artifact, and a tagged cache.
    fn stream_fixture(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dclean-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut tag = CACHEDIR_SIGNATURE.to_vec();
        tag.push(b'\n');
        fs::create_dir_all(dir.join("web/node_modules/dep/node_modules/x")).unwrap();
        fs::write(dir.join("web/package.json"), "{}").unwrap();
        fs::write(dir.join("web/node_modules/dep/package.json"), "{}").unwrap();
        fs::write(
            dir.join("web/node_modules/dep/node_modules/x/a.js"),
            vec![1u8; 8192],
        )
        .unwrap();
        fs::create_dir_all(dir.join("crate/target/debug")).unwrap();
        // A sibling folder of the marker that no rule names stays a plain folder.
        fs::create_dir_all(dir.join("crate/src")).unwrap();
        fs::write(dir.join("crate/Cargo.toml"), "").unwrap();
        fs::write(dir.join("crate/target/CACHEDIR.TAG"), &tag).unwrap();
        fs::create_dir_all(dir.join("tool/cache/inner")).unwrap();
        fs::write(dir.join("tool/cache/CACHEDIR.TAG"), &tag).unwrap();
        fs::write(dir.join("tool/cache/inner/CACHEDIR.TAG"), &tag).unwrap();
        dir
    }

    type Hit = (PathBuf, u64, String, String);

    #[test]
    fn scan_stream_matches_find_artifacts_without_nested_artifacts() {
        let dir = stream_fixture("stream-match");
        let rules = crate::rules::builtin_rules();
        let hits: Mutex<Vec<Hit>> = Mutex::default();
        let tree = scan_with_graft(
            &dir,
            &AtomicBool::new(false),
            &|_, _, _, _| {},
            &rules,
            &|path, size, rule, marker| {
                hits.lock().unwrap().push((
                    path.to_path_buf(),
                    size,
                    rule.id.clone(),
                    marker.into(),
                ));
            },
            None,
        )
        .map(|(tree, _)| tree)
        .unwrap();
        fs::remove_dir_all(&dir).unwrap();

        let mut hits = hits.into_inner().unwrap();
        hits.sort();
        let mut expected: Vec<Hit> = crate::rules::find_artifacts(&tree, &rules)
            .iter()
            .map(|m| {
                (
                    tree.path(m.node),
                    tree.nodes[m.node as usize].size,
                    m.rule.id.clone(),
                    tree.name(m.marker).to_string(),
                )
            })
            .collect();
        expected.sort();
        assert_eq!(hits, expected);
        let ends: Vec<_> = hits
            .iter()
            .map(|h| h.0.strip_prefix(&dir).unwrap())
            .collect();
        assert_eq!(
            ends,
            [
                Path::new("crate/target"),
                Path::new("tool/cache"),
                Path::new("web/node_modules")
            ]
        );
    }

    #[test]
    fn scan_stream_reports_a_candidate_before_a_slow_folder_ends() {
        let dir = stream_fixture("stream-early");
        let rules = crate::rules::builtin_rules();
        let (hit_tx, hit_rx) = std::sync::mpsc::channel();
        let (go_tx, go_rx) = std::sync::mpsc::channel::<()>();
        let (hit_tx, go_rx) = (Mutex::new(hit_tx), Mutex::new(go_rx));
        let scan_dir = dir.clone();
        let scan = std::thread::spawn(move || {
            scan_with_graft(
                &scan_dir,
                &AtomicBool::new(false),
                &|_, _, _, _| {},
                &rules,
                &|path, _, _, _| {
                    hit_tx.lock().unwrap().send(path.to_path_buf()).unwrap();
                    // The hook blocks the scan until the test has seen the hit.
                    go_rx.lock().unwrap().recv().unwrap();
                },
                None,
            )
            .map(|(tree, _)| tree)
        });
        let first = hit_rx
            .recv_timeout(std::time::Duration::from_secs(10))
            .unwrap();
        let running = !scan.is_finished();
        for _ in 0..3 {
            let _ = go_tx.send(());
        }
        let tree = scan.join().unwrap();
        fs::remove_dir_all(&dir).unwrap();

        assert!(running, "the candidate came after the scan ended");
        assert!(first.starts_with(&dir));
        assert!(tree.is_ok());
    }

    #[test]
    fn scan_stream_cancel_after_first_found_is_interrupted() {
        let dir = stream_fixture("stream-cancel");
        let rules = crate::rules::builtin_rules();
        let cancel = AtomicBool::new(false);
        let hits = AtomicU64::new(0);
        let result = scan_with_graft(
            &dir,
            &cancel,
            &|_, _, _, _| {},
            &rules,
            &|_, _, _, _| {
                hits.fetch_add(1, Ordering::Relaxed);
                cancel.store(true, Ordering::Relaxed);
            },
            None,
        )
        .map(|(tree, _)| tree);
        fs::remove_dir_all(&dir).unwrap();

        assert!(hits.load(Ordering::Relaxed) >= 1);
        assert_eq!(result.unwrap_err().kind(), std::io::ErrorKind::Interrupted);
    }

    fn tmp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dclean-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn node_keeps_mtime() {
        let dir = tmp("mtime");
        fs::create_dir_all(dir.join("old")).unwrap();
        fs::write(dir.join("old/f"), b"x").unwrap();
        fs::write(dir.join("late"), b"x").unwrap();
        fs::write(dir.join("early"), b"x").unwrap();
        let set = |name: &str, t: std::time::SystemTime| {
            fs::File::open(dir.join(name))
                .unwrap()
                .set_modified(t)
                .unwrap();
        };
        let epoch = std::time::UNIX_EPOCH;
        let secs = std::time::Duration::from_secs;
        set("old/f", epoch + secs(1_000_000_000));
        set("old", epoch + secs(1_500_000_000));
        set("late", epoch + secs(u64::from(u32::MAX) + 10));
        set("early", epoch - secs(10));

        let tree = scan(&dir).unwrap();
        fs::remove_dir_all(&dir).unwrap();

        let mtime = |name: &str| tree.nodes[node_named(&tree, name) as usize].mtime;
        assert_eq!(mtime("f"), 1_000_000_000);
        assert_eq!(mtime("old"), 1_500_000_000, "a folder keeps its own mtime");
        assert!(
            tree.nodes[0].mtime > 1_500_000_000,
            "the root was written now"
        );
        assert_eq!(mtime("late"), u32::MAX, "after 2106 saturates");
        assert_eq!(mtime("early"), 0, "before 1970 is unknown");
    }

    #[test]
    fn unreadable_reasons_follow_the_error_kind() {
        use std::io::{Error, ErrorKind};
        let reason = |kind| UnreadableReason::of(&Error::from(kind));
        assert_eq!(
            reason(ErrorKind::PermissionDenied),
            UnreadableReason::Denied
        );
        assert_eq!(reason(ErrorKind::NotFound), UnreadableReason::Missing);
        assert_eq!(reason(ErrorKind::TimedOut), UnreadableReason::Error);
        let texts = [
            UnreadableReason::Denied.text(),
            UnreadableReason::Missing.text(),
            UnreadableReason::Error.text(),
        ];
        assert_eq!(
            texts,
            ["permission denied", "gone during the scan", "read error"]
        );
    }

    #[test]
    fn throttle_lets_one_report_through_per_period() {
        let throttle = Throttle::new();
        assert!(throttle.due(), "the first report is due at once");
        assert!(!throttle.due(), "the next one waits for the period");
        std::thread::sleep(std::time::Duration::from_millis(REPORT_EVERY_MS + 20));
        assert!(throttle.due());
    }

    #[cfg(unix)]
    #[test]
    fn scan_keeps_the_arena_consistent_and_counts_a_hardlink_once() {
        use std::os::unix::fs::MetadataExt;
        let dir = tmp("arena");
        fs::create_dir_all(dir.join("a/b")).unwrap();
        fs::create_dir_all(dir.join("c")).unwrap();
        fs::write(dir.join("a/b/big"), vec![1u8; 64 * 1024]).unwrap();
        fs::hard_link(dir.join("a/b/big"), dir.join("c/link")).unwrap();
        fs::write(dir.join("a/f"), b"x").unwrap();
        let tree = scan(&dir).unwrap();
        let disk = |p: &str| fs::symlink_metadata(dir.join(p)).unwrap().blocks() * 512;
        let (big, f) = (disk("a/b/big"), disk("a/f"));
        let dirs = |names: &[&str]| -> u64 { names.iter().map(|p| disk(p)).sum() };
        let all = tree.nodes[0].size;
        let tree_dirs = dirs(&["", "a", "a/b", "c"]);
        fs::remove_dir_all(&dir).unwrap();

        // The pair of links costs its blocks once, whichever link the scan reaches first.
        assert_eq!(all, tree_dirs + big + f);
        assert_eq!(tree.nodes[0].descendants as usize, tree.nodes.len() - 1);
        for (i, node) in tree.nodes.iter().enumerate().skip(1) {
            let parent = &tree.nodes[node.parent as usize];
            assert!(parent.is_dir && (node.parent as usize) < i);
            assert!(i <= (node.parent + parent.descendants) as usize);
            // A folder holds its children (its own blocks are 0 on APFS).
            if node.is_dir {
                let kids: u64 = tree
                    .children(i as u32)
                    .map(|c| tree.nodes[c as usize].size)
                    .sum();
                assert!(node.size >= kids);
            }
        }
        let path_of = |p: &str| tree.path(node_named(&tree, p));
        assert_eq!(path_of("b"), dir.join("a/b"));
        assert_eq!(tree.path(0), dir);
    }

    #[cfg(unix)]
    #[test]
    fn scan_does_not_follow_a_symlink_to_a_folder() {
        use std::os::unix::fs::MetadataExt;
        let outside = tmp("sym-outside");
        fs::write(outside.join("huge"), vec![1u8; 256 * 1024]).unwrap();
        let dir = tmp("sym-root");
        std::os::unix::fs::symlink(&outside, dir.join("link")).unwrap();
        let tree = scan(&dir).unwrap();
        let link_size = fs::symlink_metadata(dir.join("link")).unwrap().blocks() * 512;
        fs::remove_dir_all(&dir).unwrap();
        fs::remove_dir_all(&outside).unwrap();

        let link = &tree.nodes[node_named(&tree, "link") as usize];
        assert!(!link.is_dir);
        assert_eq!(link.size, link_size);
        assert_eq!(tree.nodes.len(), 2, "nothing below the link is read");
    }

    #[cfg(unix)]
    #[test]
    fn scan_keeps_only_a_sample_of_the_unreadable_entries() {
        use std::os::unix::fs::MetadataExt;
        use std::os::unix::fs::PermissionsExt;
        let dir = tmp("unreadable-cap");
        let many = dir.join("many");
        fs::create_dir_all(&many).unwrap();
        for i in 0..UNREADABLE_SAMPLE + 10 {
            fs::write(many.join(format!("f{i}")), b"x").unwrap();
        }
        if fs::metadata(&dir).unwrap().uid() == 0 {
            fs::remove_dir_all(&dir).unwrap();
            return;
        }
        fs::set_permissions(&many, fs::Permissions::from_mode(0o444)).unwrap();
        let tree = scan(&dir);
        fs::set_permissions(&many, fs::Permissions::from_mode(0o755)).unwrap();
        fs::remove_dir_all(&dir).unwrap();

        let tree = tree.unwrap();
        assert_eq!(tree.errors, (UNREADABLE_SAMPLE + 10) as u64);
        assert_eq!(tree.unreadable.len(), UNREADABLE_SAMPLE);
    }

    #[test]
    fn the_last_progress_report_holds_the_totals_of_the_walk() {
        let dir = tmp("totals");
        fs::create_dir_all(dir.join("a")).unwrap();
        fs::write(dir.join("a/f"), vec![1u8; 8192]).unwrap();
        fs::write(dir.join("g"), b"x").unwrap();
        let last = Mutex::new((0, 0, 0));
        let tree = scan_with_graft(
            &dir,
            &AtomicBool::new(false),
            &|entries, bytes, errors, _| *last.lock().unwrap() = (entries, bytes, errors),
            &[],
            &|_, _, _, _| {},
            None,
        )
        .map(|(tree, _)| tree)
        .unwrap();
        fs::remove_dir_all(&dir).unwrap();

        let (entries, bytes, errors) = last.into_inner().unwrap();
        assert_eq!(entries, tree.nodes.len() as u64);
        assert_eq!(bytes, tree.nodes[0].size);
        assert_eq!(errors, 0);
    }

    #[test]
    fn progress_reports_during_the_walk_and_not_only_at_the_end() {
        let dir = tmp("progress-walk");
        fs::create_dir_all(dir.join("a")).unwrap();
        fs::write(dir.join("a/f"), b"x").unwrap();
        let reports = AtomicU64::new(0);
        scan_with_graft(
            &dir,
            &AtomicBool::new(false),
            &|_, _, _, _| {
                reports.fetch_add(1, Ordering::Relaxed);
            },
            &[],
            &|_, _, _, _| {},
            None,
        )
        .map(|(tree, _)| tree)
        .unwrap();
        fs::remove_dir_all(&dir).unwrap();

        // The throttle lets the first report through at once; the last one holds the totals.
        assert!(reports.into_inner() >= 2);
    }

    #[test]
    fn scan_skips_a_mount_point_folder() {
        // The temp folder can be below a symlink, such as /var on macOS, and the table holds
        // canonical paths.
        let dir = std::env::temp_dir().join(format!("dclean-mount-point-{}", std::process::id()));
        fs::create_dir_all(dir.join("bind")).unwrap();
        fs::write(dir.join("own.bin"), b"x").unwrap();
        fs::write(dir.join("bind/on-mount.bin"), b"x").unwrap();
        let real = dunce::canonicalize(&dir).unwrap();
        let mounts = Mounts(vec![PathBuf::from("/"), real.join("bind")]);

        let tree = scan_at(&dir, &mounts);
        fs::remove_dir_all(&dir).unwrap();

        let tree = tree.unwrap();
        let names: Vec<&str> = (0..tree.nodes.len() as u32).map(|i| tree.name(i)).collect();
        assert_eq!(names[1..], ["own.bin"]);
    }

    #[test]
    fn scan_fails_when_the_mount_table_cannot_be_read() {
        let read = Err(crate::Error::Other(
            "cannot read the mount table: /sbin/mount: Timeout".into(),
        ));

        let result = mount_table(read);

        let message = result.unwrap_err().to_string();
        assert!(message.contains("cannot read the mount table"), "{message}");
    }

    #[test]
    fn children_lists_the_direct_entries_only() {
        let dir = tmp("children");
        fs::create_dir_all(dir.join("a/deep")).unwrap();
        fs::write(dir.join("a/deep/f"), b"x").unwrap();
        fs::write(dir.join("a/g"), b"x").unwrap();
        fs::write(dir.join("z"), b"x").unwrap();
        let tree = scan(&dir).unwrap();
        fs::remove_dir_all(&dir).unwrap();

        let names = |i: u32| {
            let mut v: Vec<_> = tree.children(i).map(|c| tree.name(c).to_string()).collect();
            v.sort();
            v
        };
        assert_eq!(names(0), ["a", "z"]);
        let a = tree.children(0).find(|&c| tree.name(c) == "a").unwrap();
        assert_eq!(names(a), ["deep", "g"]);
        let z = tree.children(0).find(|&c| tree.name(c) == "z").unwrap();
        assert_eq!(names(z), Vec::<String>::new());
    }

    /// A temp folder where the links of each file sit in other folders, some deep and some
    /// shallow, so that a parallel walk reaches them in an order that changes between scans.
    fn hardlink_farm(name: &str) -> PathBuf {
        let dir = tmp(name);
        let deep = |top: &str| {
            let mut d = dir.join(top);
            for level in 0..12 {
                d.push(format!("level{level}"));
            }
            fs::create_dir_all(&d).unwrap();
            d
        };
        let tops = ["a", "b", "c", "d"].map(|top| (top, deep(top)));
        for (top, deep) in &tops {
            for k in 0..20 {
                let file = deep.join(format!("f{k}"));
                fs::write(&file, vec![1u8; 4096 * (k + 1)]).unwrap();
                for (other, _) in tops.iter().filter(|(o, _)| o != top) {
                    fs::hard_link(&file, dir.join(other).join(format!("{top}{k}"))).unwrap();
                }
            }
        }
        dir
    }

    /// The size of each folder of `tree`, by path.
    fn folder_sizes(tree: &Tree) -> Vec<(PathBuf, u64)> {
        let mut sizes: Vec<_> = (0..tree.nodes.len() as u32)
            .filter(|&i| tree.nodes[i as usize].is_dir)
            .map(|i| (tree.path(i), tree.nodes[i as usize].size))
            .collect();
        sizes.sort();
        sizes
    }

    #[test]
    fn hardlinks_give_the_same_sizes_on_every_scan() {
        let dir = hardlink_farm("hardlink-sizes");

        let first = scan(&dir).unwrap();
        let again: Vec<_> = (0..8).map(|_| folder_sizes(&scan(&dir).unwrap())).collect();
        fs::remove_dir_all(&dir).unwrap();

        for sizes in again {
            assert_eq!(sizes, folder_sizes(&first));
        }
    }

    #[cfg(unix)]
    #[test]
    fn hardlink_counts_once_at_the_first_path() {
        let dir = hardlink_farm("hardlink-first");

        let tree = scan(&dir).unwrap();
        let (links, wrong) = first_path_sizes(&tree);
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(links, 4 * 20);
        assert_eq!(wrong, []);
    }

    /// The number of distinct files in `tree`, and each node whose size is not its own size on
    /// disk plus its children, with each hardlinked file counted at its first path only.
    #[cfg(unix)]
    fn first_path_sizes(tree: &Tree) -> (usize, Vec<(PathBuf, u64, u64)>) {
        use std::os::unix::fs::MetadataExt;
        // The arena is in pre-order, so the first node of each (dev, ino) is its first path.
        let mut seen = HashSet::new();
        let mut wrong = Vec::new();
        for (i, node) in tree.nodes.iter().enumerate() {
            let meta = fs::symlink_metadata(tree.path(i as u32)).unwrap();
            let own = crate::fsmeta::disk_bytes(&meta);
            let expected = if node.is_dir {
                own + tree
                    .children(i as u32)
                    .map(|c| tree.nodes[c as usize].size)
                    .sum::<u64>()
            } else if seen.insert((meta.dev(), meta.ino())) {
                own
            } else {
                0
            };
            if node.size != expected {
                wrong.push((tree.path(i as u32), node.size, expected));
            }
        }
        (seen.len(), wrong)
    }

    #[cfg(unix)]
    #[test]
    fn scan_in_a_custom_pool_lays_out_every_node() {
        let dir = hardlink_farm("custom-pool");
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(4)
            .build()
            .unwrap();

        let tree = pool.install(|| scan(&dir)).unwrap();
        let (links, wrong) = first_path_sizes(&tree);
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(links, 4 * 20);
        assert_eq!(wrong, []);
    }

    #[test]
    fn cancelled_scan_with_hardlinks_does_not_panic() {
        // The first artifact sets cancel while the other projects are still in their listing.
        let dir = tmp("hardlink-cancel");
        let file = dir.join("f");
        fs::write(&file, vec![1u8; 4096]).unwrap();
        for p in 0..32 {
            let project = dir.join(format!("p{p}"));
            fs::create_dir_all(project.join("node_modules/x")).unwrap();
            fs::write(project.join("package.json"), "{}").unwrap();
            for k in 0..300 {
                fs::hard_link(&file, project.join(format!("l{k}"))).unwrap();
            }
        }
        let rules = crate::rules::builtin_rules();
        let cancel = AtomicBool::new(false);

        let result = scan_with_graft(
            &dir,
            &cancel,
            &|_, _, _, _| {},
            &rules,
            &|_, _, _, _| {
                cancel.store(true, Ordering::Relaxed);
            },
            None,
        )
        .map(|(tree, _)| tree);
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(result.unwrap_err().kind(), std::io::ErrorKind::Interrupted);
    }

    /// The graft of `tree`, with the identity that its folder has now.
    fn graft_of(tree: &Tree) -> Graft<'_> {
        let meta = fs::symlink_metadata(&tree.root).unwrap();
        let id = crate::fsmeta::identity(&tree.root, &meta).unwrap();
        Graft { tree, id }
    }

    /// Each node of `tree` with its path, and each link with the path of its node.
    #[expect(clippy::type_complexity, reason = "a plain list to compare in a test")]
    fn shape(
        tree: &Tree,
    ) -> (
        Vec<(PathBuf, u64, bool, u32, u32, bool)>,
        Vec<(u64, PathBuf)>,
    ) {
        let nodes = (0..tree.nodes.len() as u32)
            .map(|i| {
                let n = &tree.nodes[i as usize];
                (
                    tree.path(i),
                    n.size,
                    n.is_dir,
                    n.descendants,
                    n.mtime,
                    n.cache_tag,
                )
            })
            .collect();
        let links = tree
            .links
            .iter()
            .map(|&(ino, i)| (ino, tree.path(i)))
            .collect();
        (nodes, links)
    }

    /// `a` with files, and its subfolder `b` with hardlinks inside `b` and from outside it.
    fn graft_fixture(name: &str) -> PathBuf {
        let dir = tmp(name);
        let (a, b) = (dir.join("a"), dir.join("a/b"));
        fs::create_dir_all(b.join("deep")).unwrap();
        fs::create_dir_all(a.join("z")).unwrap();
        fs::write(a.join("top"), vec![1u8; 4096]).unwrap();
        fs::write(b.join("f"), vec![1u8; 8192]).unwrap();
        fs::write(b.join("deep/g"), vec![1u8; 4096]).unwrap();
        fs::write(b.join("in"), vec![1u8; 12288]).unwrap();
        fs::hard_link(b.join("in"), b.join("deep/in")).unwrap();
        fs::write(b.join("x"), vec![1u8; 16384]).unwrap();
        fs::hard_link(b.join("x"), a.join("out")).unwrap();
        fs::write(b.join("deep/y"), vec![1u8; 20480]).unwrap();
        fs::hard_link(b.join("deep/y"), a.join("z/later")).unwrap();
        fs::write(b.join("CACHEDIR.TAG"), CACHEDIR_SIGNATURE).unwrap();
        dir
    }

    /// Scans `root` and copies `graft` when the walk reaches its folder.
    fn scan_grafted(root: &Path, graft: Graft<'_>) -> (Tree, bool) {
        scan_in(
            root,
            &Mounts(Vec::new()),
            &AtomicBool::new(false),
            &|_, _, _, _| {},
            &[],
            &|_, _, _, _| {},
            Some(graft),
        )
        .unwrap()
    }

    #[test]
    fn scan_grafts_a_known_subtree() {
        let dir = graft_fixture("graft");
        let a = dir.join("a");
        let old = scan_at(&a.join("b"), &Mounts(Vec::new())).unwrap();

        let (grafted, copied) = scan_grafted(&a, graft_of(&old));
        let full = scan_at(&a, &Mounts(Vec::new())).unwrap();
        fs::remove_dir_all(&dir).unwrap();

        assert!(copied);
        assert_eq!(shape(&grafted), shape(&full));
        assert_eq!(grafted.errors, full.errors);
    }

    #[test]
    fn scan_reads_the_graft_folder_again_when_its_identity_changed() {
        let dir = graft_fixture("graft-id");
        let a = dir.join("a");
        let old = scan_at(&a.join("b"), &Mounts(Vec::new())).unwrap();
        // A file that only a new read of `b` finds.
        fs::write(a.join("b/new"), b"x").unwrap();
        let graft = graft_of(&old);
        let other = Graft {
            id: (graft.id.0, graft.id.1 ^ 1),
            ..graft
        };

        let (copied, used) = scan_grafted(&a, graft);
        let (read, read_used) = scan_grafted(&a, other);
        fs::remove_dir_all(&dir).unwrap();

        let has_new = |t: &Tree| (0..t.nodes.len() as u32).any(|i| t.name(i) == "new");
        assert_eq!((used, has_new(&copied)), (true, false));
        assert_eq!((read_used, has_new(&read)), (false, true));
    }
}
