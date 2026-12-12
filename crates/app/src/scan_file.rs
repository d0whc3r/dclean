//! The scan export: a completed scan as one versioned JSON document (docs/api.md, Scan export),
//! and its reader. The reader never touches the recorded paths on the local disk.

use std::fmt;
use std::io::Write;
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use dclean_core::{NO_PARENT, Node, Tree, UNREADABLE_SAMPLE, Unreadable};
use serde::de::{self, Deserializer, SeqAccess, Visitor};
use serde::ser::{SerializeSeq, Serializer};
use serde::{Deserialize, Serialize};

use crate::{AppError, JSON_SCHEMA_VERSION};

/// The `format` of a scan export, which tells it apart from the other JSON documents of dclean.
pub const SCAN_FILE_FORMAT: &str = "dclean-scan";
/// The largest scan export that dclean opens, in bytes.
// ponytail: the UI sends the whole text and the app parses it in memory; stream a file path if exports of large disks need more.
pub const MAX_EXPORT_BYTES: usize = 256 * 1024 * 1024;
/// The most entries of a scan export that dclean opens.
pub const MAX_EXPORT_NODES: usize = 8_000_000;

/// The document. `nodes` is the tree in pre-order: `[name, size, mtime]` for a file and
/// `[name, size, mtime, descendants]` for a folder, whose subtree is the next `descendants`
/// entries.
#[derive(Serialize, Deserialize)]
struct ScanFile<N> {
    schema_version: u32,
    format: String,
    root: String,
    scanned_at: String,
    unreadable: u64,
    unreadable_paths: Vec<Unreadable>,
    nodes: N,
}

/// The fields that say which document a text is, read before the rest.
#[derive(Deserialize)]
struct Head {
    schema_version: Option<u32>,
    format: Option<String>,
}

/// The nodes of a tree in pre-order, without the subtrees of `gone`, the sorted nodes that a
/// cleanup removed from disk.
struct NodesOut<'a> {
    tree: &'a Tree,
    gone: &'a [u32],
}

impl Serialize for NodesOut<'_> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let tree = self.tree;
        let end = |i: u32| i + tree.nodes[i as usize].descendants;
        // The gone nodes that no other gone node holds, and the entries that each one removes.
        let mut cut: Vec<(u32, u32)> = Vec::new();
        for &g in self.gone {
            if cut.last().is_none_or(|&(c, _)| g > end(c)) {
                cut.push((g, tree.nodes[g as usize].descendants + 1));
            }
        }
        // `removed[k]` counts the entries of the first `k` cuts.
        let mut removed = vec![0u32];
        removed.extend(cut.iter().scan(0, |sum, &(_, n)| {
            *sum += n;
            Some(*sum)
        }));
        let mut seq = s.serialize_seq(None)?;
        let mut i = 0u32;
        while (i as usize) < tree.nodes.len() {
            let at = cut.partition_point(|&(c, _)| c < i);
            if cut.get(at).is_some_and(|&(c, _)| c == i) {
                i = end(i) + 1;
                continue;
            }
            let inside = removed[cut.partition_point(|&(c, _)| c <= end(i))] - removed[at];
            let mut node = tree.nodes[i as usize].clone();
            node.descendants -= inside;
            seq.serialize_element(&NodeOut(&node, tree.name(i)))?;
            i += 1;
        }
        seq.end()
    }
}

struct NodeOut<'a>(&'a Node, &'a str);

impl Serialize for NodeOut<'_> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let (n, name) = (self.0, self.1);
        if n.is_dir {
            (name, n.size, n.mtime, n.descendants).serialize(s)
        } else {
            (name, n.size, n.mtime).serialize(s)
        }
    }
}

/// The text of the export of `tree`, which was scanned at `scanned_at` (RFC 3339), without the
/// subtrees of `gone`, its sorted nodes that a cleanup removed from disk.
pub(crate) fn write(tree: &Tree, gone: &[u32], scanned_at: &str) -> Result<String, AppError> {
    Ok(serde_json::to_string(&ScanFile {
        schema_version: JSON_SCHEMA_VERSION,
        format: SCAN_FILE_FORMAT.into(),
        root: tree.root.display().to_string(),
        scanned_at: scanned_at.into(),
        unreadable: tree.errors,
        unreadable_paths: tree.unreadable.clone(),
        nodes: NodesOut { tree, gone },
    })?)
}

/// At most `MAX` nodes, with the parents still unset, and their names as in `Tree::names`.
struct NodesIn<const MAX: usize>(Vec<Node>, String);

impl<'de, const MAX: usize> Deserialize<'de> for NodesIn<MAX> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Nodes<const MAX: usize>;
        impl<'de, const MAX: usize> Visitor<'de> for Nodes<MAX> {
            type Value = NodesIn<MAX>;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("an array of entries")
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                let mut nodes = Vec::new();
                let mut names = String::new();
                while let Some(NodeIn(mut node, name)) = seq.next_element()? {
                    if nodes.len() == MAX {
                        return Err(de::Error::custom(format!(
                            "too large: more than {MAX} entries, the most that dclean opens"
                        )));
                    }
                    node.name_at = names.len() as u64;
                    node.name_len = u16::try_from(name.len())
                        .map_err(|_| de::Error::custom("a name is longer than 65535 bytes"))?;
                    names.push_str(&name);
                    nodes.push(node);
                }
                Ok(NodesIn(nodes, names))
            }
        }
        d.deserialize_seq(Nodes::<MAX>)
    }
}

/// A node, with `name_at` and `name_len` still unset, and its name.
struct NodeIn(Node, Box<str>);

impl<'de> Deserialize<'de> for NodeIn {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Entry;
        impl<'de> Visitor<'de> for Entry {
            type Value = NodeIn;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("[name, size, mtime] or [name, size, mtime, descendants]")
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<NodeIn, A::Error> {
                let name: Box<str> = seq
                    .next_element()?
                    .ok_or_else(|| de::Error::invalid_length(0, &self))?;
                let size: u64 = seq
                    .next_element()?
                    .ok_or_else(|| de::Error::invalid_length(1, &self))?;
                let mtime: u32 = seq
                    .next_element()?
                    .ok_or_else(|| de::Error::invalid_length(2, &self))?;
                let descendants: Option<u32> = seq.next_element()?;
                Ok(NodeIn(
                    Node {
                        name_at: 0,
                        name_len: 0,
                        size,
                        parent: NO_PARENT,
                        descendants: descendants.unwrap_or(0),
                        mtime,
                        is_dir: descendants.is_some(),
                        cache_tag: false,
                    },
                    name,
                ))
            }
        }
        d.deserialize_seq(Entry)
    }
}

/// The tree and the scan time of an export text. Refuses a text over `max_bytes`, with more than
/// `MAX` entries, of another format or `schema_version`, or whose tree does not hold together.
pub(crate) fn read<const MAX: usize>(
    text: &str,
    max_bytes: usize,
) -> Result<(Tree, String), AppError> {
    if text.len() > max_bytes {
        return Err(AppError::new(format!(
            "this scan export is too large: it has {} bytes, and dclean opens at most {max_bytes}",
            text.len()
        )));
    }
    let not_export =
        |why: String| AppError::new(format!("this is not a dclean scan export: {why}"));
    let head: Head = serde_json::from_str(text).map_err(|e| not_export(e.to_string()))?;
    if head.format.as_deref() != Some(SCAN_FILE_FORMAT) {
        return Err(not_export(format!(
            "it has no \"format\": \"{SCAN_FILE_FORMAT}\""
        )));
    }
    match head.schema_version {
        Some(JSON_SCHEMA_VERSION) => {}
        Some(v) => {
            return Err(AppError::new(format!(
                "this scan export has schema_version {v}, which this dclean does not read; it reads \
                 schema_version {JSON_SCHEMA_VERSION}"
            )));
        }
        None => return Err(not_export("it has no schema_version".into())),
    }
    let file: ScanFile<NodesIn<MAX>> = serde_json::from_str(text).map_err(|e| {
        let e = e.to_string();
        let why = if e.starts_with("too large") {
            ""
        } else {
            "malformed: "
        };
        AppError::new(format!("this scan export is {why}{e}"))
    })?;
    let mut unreadable = file.unreadable_paths;
    if file.unreadable < unreadable.len() as u64 {
        return Err(AppError::new(format!(
            "this scan export is malformed: unreadable is {}, but it lists {} unreadable paths",
            file.unreadable,
            unreadable.len()
        )));
    }
    unreadable.truncate(UNREADABLE_SAMPLE);
    let NodesIn(nodes, names) = file.nodes;
    let mut tree = Tree {
        root: PathBuf::from(file.root),
        nodes,
        names,
        errors: file.unreadable,
        unreadable,
        links: Vec::new(),
    };
    link(&mut tree)
        .map_err(|why| AppError::new(format!("this scan export is malformed: {why}")))?;
    Ok((tree, file.scanned_at))
}

/// Sets the parent of each node of the pre-order list of `tree`, and checks that each subtree fits
/// in the one of its parent and that each name is one plain file name.
fn link(tree: &mut Tree) -> Result<(), String> {
    let Some(first) = tree.nodes.first() else {
        return Err("it has no entries".into());
    };
    if !tree.root.is_absolute() || tree.root.to_str() != Some(tree.name(0)) || !first.is_dir {
        return Err(
            "the first entry is not the folder of root, an absolute path, as [root, size, mtime, \
             descendants]"
                .into(),
        );
    }
    // The folders whose subtree holds the current entry, innermost last.
    let mut open: Vec<u32> = Vec::new();
    for i in 0..tree.nodes.len() {
        let nodes = &tree.nodes;
        let end = |d: u32| d as usize + nodes[d as usize].descendants as usize;
        while open.last().is_some_and(|&d| end(d) < i) {
            open.pop();
        }
        let node = &nodes[i];
        let fits = node.descendants as usize + i < nodes.len()
            && open
                .last()
                .is_none_or(|&p| i + node.descendants as usize <= end(p));
        let name = tree.name(i as u32);
        if i > 0 && (open.is_empty() || !fits || !plain_name(name)) {
            return Err(format!("entry {i} ({name:?}) does not fit in the tree"));
        }
        if !fits {
            return Err("the first entry does not hold the others".into());
        }
        tree.nodes[i].parent = open.last().copied().unwrap_or(NO_PARENT);
        if tree.nodes[i].is_dir {
            open.push(i as u32);
        }
    }
    Ok(())
}

fn plain_name(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\0'])
}

/// Writes `bytes` to `path` with mode 0600: a temporary file in the same folder, then a rename,
/// so a reader never sees half a file and a failure leaves no file. Windows has no mode: the
/// file keeps the access of its folder.
pub fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let temp = dir.join(format!(".{name}.{}.tmp", std::process::id()));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    options.mode(0o600);
    let written = options
        .open(&temp)
        .and_then(|mut f| f.write_all(bytes).and_then(|()| f.sync_all()))
        .and_then(|()| std::fs::rename(&temp, path));
    if written.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    written
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;
    use std::sync::Arc;

    use dclean_core::{Config, Method};

    use super::*;
    use crate::App;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dclean-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A project with a `node_modules` artifact, scanned by an app whose config is in `dir`.
    fn scanned_project(dir: &Path) -> (App, PathBuf) {
        let root = dir.join("root");
        std::fs::create_dir_all(root.join("web/node_modules/dep")).unwrap();
        std::fs::write(root.join("web/package.json"), "{}").unwrap();
        std::fs::write(root.join("web/node_modules/dep/a.js"), vec![1u8; 8192]).unwrap();
        let app = App::new(Config::default(), dir.join("config"), Arc::new(|_| {}));
        let root = dunce::canonicalize(&root).unwrap();
        app.scan(Some(root.display().to_string())).unwrap();
        (app, root)
    }

    fn names(app: &App, node: u32) -> Vec<(String, u64, bool)> {
        let mut entries: Vec<_> = app
            .list_children(node)
            .unwrap()
            .into_iter()
            .map(|e| (e.name, e.size, e.is_dir))
            .collect();
        entries.sort();
        entries
    }

    #[cfg(unix)]
    #[test]
    fn scan_export_writes_root_time_names_sizes_and_unreadable_to_a_private_file() {
        let dir = temp_dir("export-write");
        let (app, root) = scanned_project(&dir);
        let file = dir.join("scan.json");
        let written = app.export_scan(Some(&file.display().to_string())).unwrap();
        let mode = std::fs::metadata(&file).unwrap().permissions().mode();
        let doc: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        let text = app.export_scan(None).unwrap().unwrap();
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!(written, None);
        assert_eq!(mode & 0o777, 0o600);
        assert_eq!(doc["schema_version"], JSON_SCHEMA_VERSION);
        assert_eq!(doc["format"], SCAN_FILE_FORMAT);
        assert_eq!(doc["root"], root.display().to_string());
        assert!(doc["scanned_at"].as_str().unwrap().ends_with('Z'), "{doc}");
        assert_eq!(doc["unreadable"], 0);
        let total = app.get_state().summary.unwrap().total_bytes;
        // root, web, package.json, node_modules, dep, a.js: each name once, not a full path.
        let nodes = doc["nodes"].as_array().unwrap();
        assert_eq!(nodes.len(), 6);
        assert_eq!(nodes[0][0], root.display().to_string());
        assert_eq!(nodes[0][1], total);
        assert_eq!(nodes[0][3], 5);
        let a_js = nodes.iter().find(|n| n[0] == "a.js").unwrap();
        assert_eq!(
            a_js.as_array().unwrap().len(),
            3,
            "a file has no descendants"
        );
        assert!(
            nodes[1..]
                .iter()
                .all(|n| !n[0].as_str().unwrap().contains('/'))
        );
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&text).unwrap(),
            doc
        );
    }

    #[test]
    fn scan_export_import_keeps_the_mtime_of_each_entry() {
        let dir = temp_dir("export-mtime");
        let (app, _) = scanned_project(&dir);
        let mtimes = |app: &App| -> Vec<(String, u32)> {
            let state = app.lock();
            let tree = state.tree.as_ref().unwrap();
            (0..tree.nodes.len() as u32)
                .map(|i| (tree.name(i).to_string(), tree.nodes[i as usize].mtime))
                .collect()
        };
        let before = mtimes(&app);
        let text = app.export_scan(None).unwrap().unwrap();
        app.open_scan_export(&text).unwrap();
        let after = mtimes(&app);
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(before.iter().all(|&(_, t)| t > 0), "{before:?}");
        assert_eq!(after, before);
    }

    #[test]
    fn scan_export_needs_a_completed_scan() {
        let dir = temp_dir("export-none");
        let app = App::new(Config::default(), dir.join("config"), Arc::new(|_| {}));
        let error = app.export_scan(None).unwrap_err().message;
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(error.contains("no scan yet"), "{error}");
    }

    #[test]
    fn scan_export_import_shows_the_same_tree_read_only_with_its_time_and_root() {
        let dir = temp_dir("export-open");
        let (app, root) = scanned_project(&dir);
        let before = names(&app, 0);
        let web = app
            .entry_at(&root.join("web").display().to_string())
            .unwrap();
        let text = app.export_scan(None).unwrap().unwrap();
        let scanned_at = serde_json::from_str::<serde_json::Value>(&text).unwrap()["scanned_at"]
            .as_str()
            .unwrap()
            .to_owned();
        assert_eq!(app.list_candidates().unwrap().len(), 1);

        // The recorded paths still exist on this machine, and the export must not act on them.
        let state = app.open_scan_export(&text).unwrap();
        let artifact = root.join("web/node_modules").display().to_string();
        let reveal = app.reveal_command(&artifact).unwrap_err().message;
        let cleaned = app.clean(std::slice::from_ref(&artifact), Method::Trash);
        let command = app.run_clean_command(&artifact).unwrap_err().message;
        let rule = app.rule("node").unwrap();
        let tested = app.test_rule(&rule).unwrap();
        let after = names(&app, 0);
        let web_after = names(&app, web.node);
        let candidates = app.list_candidates().unwrap();
        let still_there = root.join("web/node_modules/dep/a.js").exists();
        let rescanned = app.scan(Some(root.display().to_string())).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();

        let imported = state.imported.unwrap();
        assert_eq!(imported.root, root.display().to_string());
        assert_eq!(imported.scanned_at, scanned_at);
        assert_eq!(after, before);
        assert_eq!(web_after.len(), 2);
        assert_eq!(state.summary.unwrap().candidates, 0);
        assert!(candidates.is_empty());
        assert!(reveal.contains("not in the last scan"), "{reveal}");
        assert!(!cleaned[0].ok, "{cleaned:?}");
        assert!(command.contains("not a candidate"), "{command}");
        assert!(!tested.scanned && tested.count == 0, "{tested:?}");
        assert!(still_there);
        // A new scan leaves the export.
        assert_eq!(rescanned.imported, None);
    }

    #[test]
    fn scan_export_import_keeps_its_sizes_when_a_local_path_inside_it_is_cleaned() {
        let dir = temp_dir("export-shrink");
        let (app, root) = scanned_project(&dir);
        let text = app.export_scan(None).unwrap().unwrap();
        let opened = app
            .open_scan_export(&text)
            .unwrap()
            .summary
            .unwrap()
            .total_bytes;
        let before = names(&app, 0);
        // A cleanup of this machine at a path that the export also recorded.
        let artifact = root.join("web/node_modules").display().to_string();
        app.add_candidate(&artifact).unwrap();
        let cleaned = app.clean(std::slice::from_ref(&artifact), Method::Delete);
        let after = names(&app, 0);
        let total = app.get_state().summary.unwrap().total_bytes;
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(cleaned[0].ok, "{cleaned:?}");
        assert_eq!(after, before);
        assert_eq!(total, opened);
    }

    #[test]
    fn scan_export_import_reads_no_recorded_path_and_keeps_an_incomplete_scan() {
        let text = serde_json::json!({
            "schema_version": 1,
            "format": "dclean-scan",
            "root": "/nonexistent/dclean-export-root",
            "scanned_at": "2026-12-07T10:00:00Z",
            "unreadable": 3,
            "unreadable_paths": [
                { "path": "/nonexistent/dclean-export-root/closed", "operation": "read_dir", "reason": "denied" }
            ],
            "nodes": [["/nonexistent/dclean-export-root", 300, 0, 3], ["a", 200, 0, 1], ["f", 200, 0], ["g", 100, 0]],
        })
        .to_string();
        let dir = temp_dir("export-absent");
        let app = App::new(Config::default(), dir.join("config"), Arc::new(|_| {}));
        let state = app.open_scan_export(&text).unwrap();
        let top = names(&app, 0);
        let crumbs = app.node_path(2).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();

        let summary = state.summary.unwrap();
        assert_eq!((summary.total_bytes, summary.entries), (300, 4));
        assert_eq!(summary.unreadable, 3);
        assert_eq!(summary.unreadable_paths.len(), 1);
        assert_eq!(top, [("a".into(), 200, true), ("g".into(), 100, false)]);
        let crumbs: Vec<_> = crumbs.into_iter().map(|c| c.name).collect();
        assert_eq!(crumbs, ["/nonexistent/dclean-export-root", "a", "f"]);
    }

    fn doc(nodes: serde_json::Value) -> String {
        serde_json::json!({
            "schema_version": 1, "format": "dclean-scan", "root": "/r",
            "scanned_at": "2026-12-07T10:00:00Z", "unreadable": 0, "unreadable_paths": [],
            "nodes": nodes,
        })
        .to_string()
    }

    fn refused(text: &str) -> String {
        read::<MAX_EXPORT_NODES>(text, MAX_EXPORT_BYTES)
            .unwrap_err()
            .message
    }

    #[test]
    fn scan_export_import_refuses_a_malformed_or_unsupported_file_and_says_why() {
        let wrong_version = doc(serde_json::json!([["/r", 0, 0, 0]]))
            .replace("\"schema_version\":1", "\"schema_version\":2");
        let cases = [
            ("{not json".to_owned(), "not a dclean scan export"),
            ("[1, 2]".to_owned(), "not a dclean scan export"),
            (
                r#"{"schema_version": 1}"#.to_owned(),
                "\"format\": \"dclean-scan\"",
            ),
            (wrong_version, "schema_version 2"),
            (doc(serde_json::json!([])), "no entries"),
            (
                doc(serde_json::json!([["/other", 0, 0, 0]])),
                "the first entry",
            ),
            (
                doc(serde_json::json!([["/r", 0, 0]])),
                "the first entry is not the folder of root, an absolute path, as [root, size, mtime, descendants]",
            ),
            (
                doc(serde_json::json!([["/r", 0, 0, 2], ["f", 0, 0]])),
                "does not hold",
            ),
            (
                doc(serde_json::json!([["/r", 0, 0, 1], ["f", 0, 0], ["g", 0, 0]])),
                "entry 2",
            ),
            (
                doc(serde_json::json!([["/r", 0, 0, 2], ["d", 0, 0, 2], ["f", 0, 0]])),
                "entry 1",
            ),
            (
                doc(serde_json::json!([["/r", 0, 0, 3], ["a", 0, 0, 1], ["b", 0, 0, 1], ["c", 0, 0]])),
                "entry 2",
            ),
            (
                doc(serde_json::json!([["/r", 0, 0, 0]])).replace(
                    "\"unreadable_paths\":[]",
                    r#""unreadable_paths":[{"path":"/r/x","operation":"read_dir","reason":"denied"}]"#,
                ),
                "unreadable is 0, but it lists 1",
            ),
            (
                doc(serde_json::json!([["/r", 0, 0, 1], ["../x", 0, 0]])),
                "entry 1",
            ),
            (
                doc(serde_json::json!([["/r", 0, 0, 1], ["a/b", 0, 0]])),
                "entry 1",
            ),
            (doc(serde_json::json!([["/r", 0, 0, 1], ["f", 0]])), "malformed"),
            (
                doc(serde_json::json!([["/r", 0, 0, 1], ["f", -1, 0]])),
                "malformed",
            ),
            (
                doc(serde_json::json!([["/r", 0, 0, 1], ["f", 0, 0, 0, 0]])),
                "malformed",
            ),
        ];
        for (text, why) in cases {
            let error = refused(&text);
            assert!(error.contains(why), "{text}: {error}");
        }
        let relative = doc(serde_json::json!([["r", 0, 0, 0]])).replace("\"/r\"", "\"r\"");
        assert!(refused(&relative).contains("absolute"));
    }

    #[test]
    fn scan_export_write_leaves_out_the_gone_subtrees() {
        // /r/a/b/f, /r/a/g, /r/c/h in pre-order: 0 /r, 1 a, 2 b, 3 f, 4 g, 5 c, 6 h.
        let text = doc(serde_json::json!([
            ["/r", 0, 0, 6],
            ["a", 0, 0, 3],
            ["b", 0, 0, 1],
            ["f", 0, 0],
            ["g", 0, 0],
            ["c", 0, 0, 1],
            ["h", 0, 0],
        ]));
        let (tree, at) = read::<MAX_EXPORT_NODES>(&text, MAX_EXPORT_BYTES).unwrap();
        let kept = |gone: &[u32]| {
            let written = write(&tree, gone, &at).unwrap();
            let (tree, _) = read::<MAX_EXPORT_NODES>(&written, MAX_EXPORT_BYTES).unwrap();
            let names: Vec<String> = (0..tree.nodes.len() as u32)
                .map(|i| tree.name(i).to_owned())
                .collect();
            (names, tree.nodes[0].descendants)
        };

        assert_eq!(kept(&[1, 2, 5]), (vec!["/r".to_owned()], 0));
        assert_eq!(
            kept(&[2]),
            (["/r", "a", "g", "c", "h"].map(String::from).to_vec(), 4)
        );
    }

    #[test]
    fn scan_export_import_bounds_a_large_tree_by_bytes_and_entries() {
        // A folder of 100 folders of 1000 files each: 100_101 entries.
        let mut nodes = vec![serde_json::json!(["/r", 0, 0, 100_100])];
        for d in 0..100 {
            nodes.push(serde_json::json!([format!("d{d}"), 0, 0, 1000]));
            nodes.extend((0..1000).map(|f| serde_json::json!([format!("f{f}"), 4096, 0])));
        }
        let text = doc(serde_json::Value::Array(nodes));

        let (tree, _) = read::<MAX_EXPORT_NODES>(&text, MAX_EXPORT_BYTES).unwrap();
        assert_eq!(tree.nodes.len(), 100_101);
        assert_eq!(tree.children(0).count(), 100);
        assert_eq!(tree.nodes[1003].parent, 1002, "a file of the second folder");
        let entries = read::<100_000>(&text, MAX_EXPORT_BYTES)
            .unwrap_err()
            .message;
        assert!(
            entries.contains("too large") && entries.contains("100000"),
            "{entries}"
        );
        let bytes = read::<MAX_EXPORT_NODES>(&text, 1000).unwrap_err().message;
        assert!(
            bytes.contains("too large") && bytes.contains("1000"),
            "{bytes}"
        );
        let dir = temp_dir("export-large");
        let app = App::new(Config::default(), dir.join("config"), Arc::new(|_| {}));
        let huge = " ".repeat(MAX_EXPORT_BYTES + 1);
        let error = app.open_scan_export(&huge).unwrap_err().message;
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(error.contains("too large"), "{error}");
    }
}
