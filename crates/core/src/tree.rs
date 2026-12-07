//! Disk usage tree: a flat arena of nodes in pre-order, built by a parallel scan.

use std::collections::HashSet;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use rayon::prelude::*;

pub const NO_PARENT: u32 = u32::MAX;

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
}

#[derive(Debug, Default)]
pub struct Tree {
    pub root: PathBuf,
    pub nodes: Vec<Node>,
    /// Number of entries that could not be read (permission denied, races).
    pub errors: u64,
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

struct Ctx {
    dev: u64,
    seen_hardlinks: Mutex<HashSet<(u64, u64)>>,
    errors: AtomicU64,
}

/// Scans `root` in parallel. Does not follow symlinks and does not cross mount points.
pub fn scan(root: &Path) -> std::io::Result<Tree> {
    let meta = fs::symlink_metadata(root)?;
    let ctx = Ctx {
        dev: meta.dev(),
        seen_hardlinks: Mutex::default(),
        errors: AtomicU64::new(0),
    };
    let nodes = scan_dir(root, root.display().to_string().into(), &meta, &ctx);
    Ok(Tree {
        root: root.to_path_buf(),
        nodes,
        errors: ctx.errors.into_inner(),
    })
}

fn disk_size(meta: &fs::Metadata, ctx: &Ctx) -> u64 {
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
fn scan_dir(path: &Path, name: Box<str>, meta: &fs::Metadata, ctx: &Ctx) -> Vec<Node> {
    let mut nodes = vec![Node {
        name,
        size: disk_size(meta, ctx),
        parent: NO_PARENT,
        descendants: 0,
        is_dir: true,
    }];
    let mut subdirs = Vec::new();

    let entries = match fs::read_dir(path) {
        Ok(entries) => entries,
        Err(_) => {
            ctx.errors.fetch_add(1, Ordering::Relaxed);
            return nodes;
        }
    };
    for entry in entries {
        // DirEntry::metadata does not follow symlinks.
        let Ok((entry, meta)) = entry.and_then(|e| e.metadata().map(|m| (e, m))) else {
            ctx.errors.fetch_add(1, Ordering::Relaxed);
            continue;
        };
        let name: Box<str> = entry.file_name().to_string_lossy().into();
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
        });
    }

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
}
