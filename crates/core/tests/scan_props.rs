//! Property tests of the scan arena (issue #112). Each case builds a random tree on disk, with
//! nested and empty folders, unicode names, files of random sizes, and on Unix hard links and
//! symlinks to files. It scans the tree with [`scan`] and compares the arena with a plain
//! recursive walk of the same folder, which does not follow symlinks either.
//!
//! The scan counts the allocated size (`st_blocks * 512` on Unix), and so does the walk. The
//! parallel scan sees the links of one file in any order, so the test checks that one
//! link of each `(dev, ino)` carries the bytes and the other links carry 0.

use std::collections::{HashMap, HashSet};
use std::fs::{self, Metadata};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use dclean_core::{NO_PARENT, Tree, scan};
use proptest::collection::vec;
use proptest::prelude::*;
use proptest::sample::{Index, select};

/// One entry of the random tree.
#[derive(Debug, Clone)]
enum Spec {
    /// A file with `len` written bytes.
    File {
        len: usize,
    },
    Dir(Vec<(String, Spec)>),
}

/// The characters of the names: ASCII, accents, CJK, an emoji, a space, and a dot.
const CHARS: &[char] = &[
    'a', 'Z', '0', '_', '-', '~', 'é', 'ß', 'Ω', '日', '本', '🦀', ' ', '.',
];

fn name() -> impl Strategy<Value = String> {
    vec(select(CHARS), 1..6).prop_map(String::from_iter)
}

fn entries() -> impl Strategy<Value = Vec<(String, Spec)>> {
    let leaf = prop_oneof![
        (0usize..8192).prop_map(|len| Spec::File { len }),
        Just(Spec::Dir(Vec::new())),
    ];
    let spec = leaf.prop_recursive(4, 48, 6, |inner| {
        vec((name(), inner), 0..6).prop_map(Spec::Dir)
    });
    vec((name(), spec), 0..6)
}

/// A new empty folder in the temp folder, removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("dclean-scan-props-{}-{n}", std::process::id()));
        // A killed run can leave a folder with the same pid and counter.
        let _ = fs::remove_dir_all(&path);
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Writes `entries` in `dir` and collects the paths of the files and of the folders. The index
/// at the end of each name keeps the names of a folder distinct on a case-insensitive filesystem,
/// and no name is "." or "..".
fn build(
    dir: &Path,
    entries: &[(String, Spec)],
    files: &mut Vec<PathBuf>,
    dirs: &mut Vec<PathBuf>,
) {
    dirs.push(dir.to_path_buf());
    for (i, (name, spec)) in entries.iter().enumerate() {
        let path = dir.join(format!("{name}{i}"));
        match spec {
            Spec::File { len } => {
                fs::write(&path, vec![1u8; *len]).unwrap();
                files.push(path);
            }
            Spec::Dir(children) => {
                fs::create_dir(&path).unwrap();
                build(&path, children, files, dirs);
            }
        }
    }
}

/// The bytes that `meta` takes on disk, and its `(dev, ino)` when it is a file with more than one
/// link.
#[cfg(unix)]
fn on_disk(meta: &Metadata) -> (u64, Option<(u64, u64)>) {
    use std::os::unix::fs::MetadataExt;
    let link = (meta.is_file() && meta.nlink() > 1).then(|| (meta.dev(), meta.ino()));
    (meta.blocks() * 512, link)
}

/// Windows counts the logical size of a file and each of its links.
#[cfg(windows)]
fn on_disk(meta: &Metadata) -> (u64, Option<(u64, u64)>) {
    (if meta.is_dir() { 0 } else { meta.len() }, None)
}

/// What the reference walk found at one path.
struct Seen {
    is_dir: bool,
    /// The bytes of the entry itself, without its children.
    bytes: u64,
    link: Option<(u64, u64)>,
}

/// A plain recursive walk that does not follow symlinks, keyed by path.
fn walk(path: &Path, out: &mut HashMap<PathBuf, Seen>) {
    let meta = fs::symlink_metadata(path).unwrap();
    let (bytes, link) = on_disk(&meta);
    out.insert(
        path.to_path_buf(),
        Seen {
            is_dir: meta.is_dir(),
            bytes,
            link,
        },
    );
    if meta.is_dir() {
        for entry in fs::read_dir(path).unwrap() {
            walk(&entry.unwrap().path(), out);
        }
    }
}

/// The total of the walk, with the bytes of each `(dev, ino)` counted once.
fn reference_total(seen: &HashMap<PathBuf, Seen>) -> u64 {
    let mut links = HashSet::new();
    seen.values()
        .filter(|s| s.link.is_none_or(|key| links.insert(key)))
        .map(|s| s.bytes)
        .sum()
}

/// Checks the arena rules: the range `i..=i + descendants` of each node holds exactly its
/// children and their subtrees, each parent is a folder whose range holds the child, and each
/// folder size is its own bytes plus the sizes of its children.
fn check_arena(tree: &Tree, seen: &HashMap<PathBuf, Seen>) {
    let nodes = &tree.nodes;
    assert_eq!(nodes[0].parent, NO_PARENT);
    for (i, node) in nodes.iter().enumerate() {
        let i = i as u32;
        let end = i as usize + node.descendants as usize;
        assert!(end < nodes.len(), "node {i}: range ends at {end}");
        if !node.is_dir {
            assert_eq!(node.descendants, 0, "file {i} has descendants");
            continue;
        }
        let children: Vec<u32> = tree.children(i).collect();
        let spanned: u32 = children
            .iter()
            .map(|&c| nodes[c as usize].descendants + 1)
            .sum();
        assert_eq!(
            spanned, node.descendants,
            "folder {i}: children span its range"
        );
        for &c in &children {
            assert_eq!(nodes[c as usize].parent, i, "child {c} of folder {i}");
        }
        let own = seen[&tree.path(i)].bytes;
        let sum: u64 = children.iter().map(|&c| nodes[c as usize].size).sum();
        assert_eq!(node.size, own + sum, "folder {i}: size");
    }
    for (i, node) in nodes.iter().enumerate().skip(1) {
        let p = node.parent as usize;
        assert!(p < i && nodes[p].is_dir, "node {i}: parent {p}");
        assert!(
            i <= p + nodes[p].descendants as usize,
            "node {i}: out of the range of {p}"
        );
    }
}

/// Checks the nodes against the walk: the same paths and kinds, and the file sizes, where one link
/// of each `(dev, ino)` carries the bytes and the others carry 0.
fn check_against_walk(tree: &Tree, seen: &HashMap<PathBuf, Seen>) {
    assert_eq!(tree.errors, 0, "{:?}", tree.unreadable);
    assert_eq!(tree.nodes.len(), seen.len(), "node count");
    let paths: HashSet<PathBuf> = (0..tree.nodes.len() as u32).map(|i| tree.path(i)).collect();
    assert_eq!(paths.len(), seen.len(), "distinct paths");
    let mut by_link: HashMap<(u64, u64), Vec<u64>> = HashMap::new();
    for (i, node) in tree.nodes.iter().enumerate() {
        let path = tree.path(i as u32);
        let s = seen
            .get(&path)
            .unwrap_or_else(|| panic!("{} not walked", path.display()));
        assert_eq!(node.is_dir, s.is_dir, "{}", path.display());
        match (node.is_dir, s.link) {
            (false, Some(key)) => by_link.entry(key).or_default().push(node.size),
            (false, None) => assert_eq!(node.size, s.bytes, "{}", path.display()),
            (true, _) => {}
        }
    }
    for (key, sizes) in by_link {
        let bytes = seen.values().find(|s| s.link == Some(key)).unwrap().bytes;
        let carriers = sizes.iter().filter(|&&size| size != 0).count();
        assert_eq!(
            sizes.iter().sum::<u64>(),
            bytes,
            "links of {key:?}: {sizes:?}"
        );
        assert!(
            carriers <= 1,
            "links of {key:?} counted more than once: {sizes:?}"
        );
    }
    let files = tree.nodes.iter().filter(|n| !n.is_dir).count();
    assert_eq!(
        files,
        seen.values().filter(|s| !s.is_dir).count(),
        "file count"
    );
    assert_eq!(tree.nodes[0].size, reference_total(seen), "total size");
}

proptest! {
    // A fixed config: the case count does not come from the environment, and a failure is not
    // written to the source tree.
    #![proptest_config(ProptestConfig {
        cases: 256,
        max_shrink_iters: 256,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn scan_matches_a_reference_walk(
        entries in entries(),
        links in vec((any::<Index>(), any::<Index>()), 0..4),
        symlinks in vec((any::<Index>(), any::<Index>()), 0..3),
    ) {
        let root = TempDir::new();
        let (mut files, mut dirs) = (Vec::new(), Vec::new());
        build(&root.0, &entries, &mut files, &mut dirs);
        // Windows counts each link of a file, so the test makes links on Unix only.
        if cfg!(unix) && !files.is_empty() {
            for (k, (file, dir)) in links.iter().enumerate() {
                let target = file.get(&files);
                fs::hard_link(target, dir.get(&dirs).join(format!("link{k}"))).unwrap();
            }
        }
        // A symlink is an entry with its own blocks; a scan that follows it counts its target.
        #[cfg(unix)]
        if !files.is_empty() {
            for (k, (file, dir)) in symlinks.iter().enumerate() {
                let link = dir.get(&dirs).join(format!("sym{k}"));
                std::os::unix::fs::symlink(file.get(&files), link).unwrap();
            }
        }
        #[cfg(not(unix))]
        let _ = symlinks;

        let tree = scan(&root.0).unwrap();
        let mut seen = HashMap::new();
        walk(&root.0, &mut seen);

        check_arena(&tree, &seen);
        check_against_walk(&tree, &seen);
    }
}
