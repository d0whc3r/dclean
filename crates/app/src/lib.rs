//! The operations of docs/api.md over `dclean-core`, shared by the Tauri app and `dclean web`.
//! The transports are thin wrappers: they call [`App`] and forward its [`Event`]s.

mod apps;
mod browse;
mod duplicates;
mod editor;
mod exclusions;
mod experiments;
mod folders;
mod free_space;
use free_space::Batch;
mod git_state;
/// The same helper as `write_script` in dclean-core, whose test code this crate cannot use.
/// Writes the executable script `path` through a child `sh`. When a test writes the file
/// itself, a fork of another test thread can inherit the open file, and the exec of the
/// script then fails with ETXTBSY on Linux.
#[cfg(test)]
pub(crate) fn write_script(path: &std::path::Path, text: &str) {
    use std::io::Write;
    let mut child = std::process::Command::new("/bin/sh")
        .args(["-c", "cat > \"$0\" && chmod 755 \"$0\""])
        .arg(path)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(text.as_bytes())
        .unwrap();
    assert!(child.wait().unwrap().success(), "cannot write {path:?}");
}

#[cfg(test)]
mod group_tests;
mod gui_link;
mod history;
pub mod ipc;
#[cfg(test)]
mod job_sizes_tests;
mod jobs;
mod mcp;
mod mcp_clients;
mod rule_details;
#[cfg(test)]
mod rule_state_tests;
mod rules;
mod scan_cache;
mod scan_file;
mod scan_roots;
#[cfg(test)]
mod scan_tests;
mod selection_export;
mod text;
mod trash;
mod types;
pub mod update;
mod worktrees;

use std::collections::{BTreeMap, HashMap};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use dclean_apps::{AppSize, Roots};
use dclean_core::{
    Candidate as Found, Config, EngineClis, Graft, Measure, Method, Mounts, Rule, RuleOrigin,
    SourcedRule, Steps, Throttle, Tree, Worktree, artifact_guard, cache_candidates, candidate_at,
    clean, clean_cmd_command, config_dir, engine_candidates, expand_home, find_worktrees,
    match_candidates, measure_candidates, measure_in, scan_with_graft, sourced_rules,
    worktree_hints,
};

pub use dclean_apps::{
    Confidence, InstalledApp, OrphanLeftover, OrphanReport, Plan, PlanItem, Source,
};
pub use dclean_core::{
    ContainerEngine, DuplicateFile, DuplicateGroup, DuplicatePhase, Duplicates, DuplicatesProgress,
    EngineState, GroupSource, Guard, HardLinkSet, ProjectGroup, StorageCategory, StorageKind,
};
pub use editor::edit_in_editor;
pub use exclusions::{Exclusion, ExclusionEntry, ExclusionList, PathState};
pub use folders::{Folder, FolderList, Volume, list_folders, list_volumes};
pub use free_space::{FreeAfter, VolumeFree};
pub use gui_link::GuiLink;
use ipc::GuiState;
pub use mcp_clients::{
    McpClient, McpClientFile, McpConfigFormat, McpDetectState, McpDetected, McpScope, McpWritePlan,
    dclean_binary, mcp_clients, mcp_clients_markdown, plan_mcp_client_write, write_mcp_client,
};
pub use scan_cache::scan_cache_dir;
pub use scan_file::{MAX_EXPORT_BYTES, MAX_EXPORT_NODES, SCAN_FILE_FORMAT, write_private};
pub use scan_roots::ScanRoot;
pub use selection_export::SelectionExport;
pub use text::{clean_line, clean_text};
pub use types::*;

/// The docs site, which the CLI help, the TUI help, and the UI link to.
pub const DOCS_URL: &str = "https://d0whc3r.github.io/dclean/";

/// Receives the events of the app. Called from the scan thread.
pub type Emit = Arc<dyn Fn(Event) + Send + Sync>;

/// The app state. Cloning gives another handle to the same state.
#[derive(Clone)]
pub struct App(Arc<Inner>);

struct Inner {
    dir: PathBuf,
    emit: Emit,
    // ponytail: one lock for all state; scans and cleanups run outside it, so it is held only briefly.
    state: Mutex<State>,
    /// Serializes the read-modify-write of config.toml, so the file write runs outside `state`.
    config_write: Mutex<()>,
    /// Wakes the GUI link when the UI reports its state.
    ui_reported: Condvar,
    /// Serializes the duplicate jobs from the read of their group to the update of the last
    /// result, so a job sees the copy that another job moved.
    duplicate_removal: Mutex<()>,
    /// The stop flag of the running duplicate search. Its lock also orders the save and the
    /// removal of the paused search file.
    duplicate_run: Mutex<Option<Arc<AtomicBool>>>,
    /// The cleanup jobs; apart from `state`, so a job update does not wait for a scan result.
    jobs: Mutex<jobs::Jobs>,
    /// Wakes [`App::wait_jobs`] when a job changes.
    jobs_changed: Condvar,
    /// The folders of the installed apps and of their leftovers.
    roots: Roots,
    /// `history.db`; its own lock keeps the database IO out of `state`.
    history: Mutex<history::Store>,
    /// Resolved canonical path and mount point per requested path, so repeated `disk_usage`
    /// polls only issue a single `statvfs` syscall without walking ancestors or calling `canonicalize`.
    mounts: Mutex<HashMap<PathBuf, ResolvedMount>>,
    /// The Trash folders and their last measure.
    trash: Mutex<trash::TrashCache>,
    /// Held by the work of a scan, so a scan that replaces another one waits until the cancel
    /// stops the other one.
    scan_work: Mutex<()>,
    /// The release that replaced the binary of this process and waits for a restart.
    update: Mutex<Option<update::Installed>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ResolvedMount {
    canonical: PathBuf,
    mount: String,
}

/// What a scan needs, read from the state under one lock.
struct ScanJob {
    root: PathBuf,
    config: Config,
    rules: Vec<Rule>,
    cancel: Arc<AtomicBool>,
    generation: u64,
    /// The `cache_epoch` of the rules and config above.
    cache_epoch: u64,
    engine_clis: Option<EngineClis>,
    git: PathBuf,
    measure: Arc<AppMeasure>,
    /// The tree of the last scan, when the new root holds its root.
    widen: Option<Widen>,
}

/// The tree of the last scan, which the scan of a parent folder copies instead of reading its
/// root again.
struct Widen {
    tree: Tree,
    part: Graftable,
}

/// What a scan of a parent folder needs to know of the tree of the last scan.
#[derive(Clone)]
struct Graftable {
    /// When the walk of the oldest part of the tree started: a graft keeps the time of the tree
    /// that it copied, so a chain of widened scans never makes a part look newer than it is.
    started: Instant,
    /// The same time, RFC 3339 in UTC.
    started_at: String,
    /// The identity of the root of the tree when its walk started.
    id: (u64, u64),
}

/// The oldest walk whose tree a scan of a parent folder copies.
const GRAFT_MAX_AGE: Duration = Duration::from_secs(10 * 60);

/// Measures a path with the mount table of its operation until the flag is set.
pub(crate) type AppMeasure = dyn Fn(&Path, &Mounts, &AtomicBool) -> Measure + Send + Sync;

struct State {
    config: Config,
    root: PathBuf,
    scanning: bool,
    error: Option<String>,
    outcome: Option<ScanOutcome>,
    /// Counts the scans, so a superseded scan does not overwrite a newer one.
    generation: u64,
    cancel: Arc<AtomicBool>,
    tree: Option<Tree>,
    /// When the scan of `tree` ended, RFC 3339.
    scanned_at: String,
    /// Set when `tree` comes from a scan export or the scan cache: then no operation acts on a
    /// path of `tree`.
    imported: Option<ImportedScan>,
    /// The folder of the scan cache; `None` keeps no scan, as in the unit tests.
    scan_cache: Option<PathBuf>,
    /// Set when the local `tree` changed since the scan cache was written.
    tree_changed: bool,
    /// Set while no cleanup changed the `tree` of a scan of this machine: a scan of a parent
    /// folder can then copy it.
    graftable: Option<Graftable>,
    /// The folder that the last scan copied from the scan before it.
    grafted: Option<Grafted>,
    summary: Option<ScanSummary>,
    /// Project candidates of the last scan, largest first.
    found: Vec<Found>,
    /// The ids of the project rules that the last finished scan of this machine matched, without
    /// a rule that changed since: the Rules page shows the others as not evaluated.
    evaluated: Vec<String>,
    /// The previews of the running scan, in the order found. Never cleaned: `cleanable` refuses
    /// every path while a scan runs.
    pending: Vec<Found>,
    /// `(node, index in found)` for each project candidate, sorted by node.
    marked: Vec<(u32, u32)>,
    /// The nodes of `tree` that a cleanup removed from disk, sorted: `list_children` leaves them
    /// out.
    gone: Vec<u32>,
    /// Global caches of the last `list_caches`.
    caches: Vec<Found>,
    /// Goes up when a scan, a rule change, or a config change makes `caches` stale.
    cache_epoch: u64,
    /// The `cache_epoch` at which `caches` was measured.
    caches_measured: Option<u64>,
    /// The container CLIs that the cache list reads; `None` finds them at each read. Unit tests
    /// set fake ones, or none.
    engine_clis: Option<EngineClis>,
    /// The `git` program of the artifact guard of a scan; unit tests set a slow fake.
    git: PathBuf,
    /// The measure of the candidates and caches of a scan; unit tests set a slow fake.
    measure: Arc<AppMeasure>,
    /// Goes up at each change of `protected` or `ignored`, so an undo of an older change is refused.
    exclusions_epoch: u64,
    /// `protected` and `ignored` before the change of `exclusions_epoch`, for `undo_exclusions`;
    /// `None` before the first change.
    exclusions_before: Option<(Vec<String>, Vec<String>)>,
    /// What the UI showed in its last report; `None` until a UI reports.
    ui: Option<GuiState>,
    /// Counts the reports of the UI.
    ui_reports: u64,
    /// Every rule, also the ones switched off; `None` until read, and again after a change.
    rules: Option<Vec<SourcedRule>>,
    /// The last uninstall plan of each app: an uninstall job accepts only their items.
    plans: Vec<Plan>,
    /// The items of the last `orphan_leftovers` report: `reveal_path` accepts them.
    orphans: Vec<dclean_apps::OrphanLeftover>,
    /// The measured size of each app, by its path, until an uninstall job of that app.
    app_sizes: HashMap<PathBuf, AppSize>,
    /// Counts the runs of `start_apps`, so a replaced run sends no event.
    apps_generation: u64,
    /// Goes up when an uninstall job removes a kept size, so a size measured before is not kept.
    app_sizes_epoch: u64,
    /// The last `find_duplicates` result: a duplicate job accepts only its members.
    duplicates: Option<dclean_core::Duplicates>,
    /// The linked worktrees of the last scan, largest first, with the PR states of the last
    /// `check_worktree_prs`.
    worktrees: Vec<Worktree>,
    /// The stale experiments of the last scan, by folder: the bytes and the newest mtime.
    experiments: history::Experiments,
    /// The entries of the last folders that the Explorer listed: an entry job accepts only them.
    listed: Vec<browse::Listed>,
}

impl State {
    fn app_state(&self) -> AppState {
        AppState {
            version: env!("CARGO_PKG_VERSION").to_owned(),
            root: self.root.display().to_string(),
            scanning: self.scanning,
            summary: self.summary.clone(),
            error: self.error.clone(),
            outcome: self.outcome,
            imported: self.imported.clone(),
            grafted: self.grafted.clone(),
        }
    }

    /// The tree of a scan of this machine; `None` for a scan export, whose paths are not local.
    fn local_tree(&self) -> Option<&Tree> {
        self.tree.as_ref().filter(|_| self.imported.is_none())
    }

    fn local_tree_mut(&mut self) -> Option<&mut Tree> {
        self.tree.as_mut().filter(|_| self.imported.is_none())
    }

    /// The candidate at `path` that a cleanup may act on. Refuses every path while a scan runs,
    /// because the scan replaces the candidates when it ends.
    fn cleanable(&self, path: &Path) -> Result<Found, AppError> {
        if self.scanning {
            return Err(AppError::new("a scan is running: wait for it to end"));
        }
        self.find(path)
            .ok_or_else(|| AppError::new("not a candidate of the last scan or cache list"))
    }

    /// The candidate of the last scan or cache list at `path`, for an operation on a selection.
    fn selected(&self, path: &str) -> Result<Found, AppError> {
        self.find(&expand_home(path)).ok_or_else(|| {
            AppError::new(format!(
                "{path}: not a candidate of the last scan or cache list"
            ))
        })
    }

    fn find(&self, path: &Path) -> Option<Found> {
        self.found
            .iter()
            .chain(&self.caches)
            .find(|c| c.path == path)
            .cloned()
    }

    fn forget(&mut self, path: &Path) {
        self.found.retain(|c| c.path != path);
        self.caches.retain(|c| c.path != path);
        self.update_summary();
    }

    fn resize(&mut self, path: &Path, left: &dclean_core::Measure) {
        for c in self.found.iter_mut().chain(&mut self.caches) {
            if c.path == path {
                c.set_measure(left.clone());
            }
        }
        self.update_summary();
    }

    /// The node of `path` in the tree of a local scan.
    fn path_node(&self, path: &Path) -> Option<u32> {
        self.local_tree().and_then(|tree| find_node(tree, path))
    }

    /// The node of `candidate` in the tree of a local scan.
    fn node_of(&self, candidate: &Found) -> Option<u32> {
        self.local_tree()
            .and_then(|tree| candidate_node(tree, candidate))
    }

    /// Subtracts `freed_bytes` from `node` and every ancestor up to the root so Explorer and the
    /// scan summary stay consistent without a full rescan.
    fn shrink_tree(&mut self, node: Option<u32>, freed_bytes: u64) {
        self.graftable = None;
        if freed_bytes == 0 {
            return;
        }
        let Some(tree) = self.local_tree_mut() else {
            return;
        };
        let Some(mut i) = node.filter(|&n| (n as usize) < tree.nodes.len()) else {
            return;
        };
        loop {
            let n = &mut tree.nodes[i as usize];
            n.size = n.size.saturating_sub(freed_bytes);
            if i == 0 {
                break;
            }
            i = n.parent;
        }
        self.tree_changed = true;
    }

    /// Leaves `node` out of `list_children`, once a cleanup removed it from disk.
    fn drop_node(&mut self, node: Option<u32>) {
        let Some(node) = node else {
            return;
        };
        // Sorted, so `list_children` finds a node with a binary search.
        if let Err(at) = self.gone.binary_search(&node) {
            self.gone.insert(at, node);
            self.tree_changed = true;
        }
    }

    /// Call after every change of `found` or `tree`: updates `marked` and the summary.
    fn update_summary(&mut self) {
        self.marked.clear();
        self.marked.extend(
            self.found
                .iter()
                .enumerate()
                .filter_map(|(i, c)| Some((c.node?, i as u32))),
        );
        self.marked.sort_unstable_by_key(|m| m.0);
        if let Some(summary) = &mut self.summary {
            if let Some(tree) = &self.tree
                && let Some(root) = tree.nodes.first()
            {
                summary.total_bytes = root.size;
            }
            summary.cleanable_bytes = self.found.iter().map(Found::cleanable_bytes).sum();
            summary.candidates = self.found.len() as u64;
        }
    }

    /// The cached rules; reads `rules.d` in `dir` when the cache is empty.
    fn rule_book(&mut self, dir: &Path) -> Result<&[SourcedRule], AppError> {
        if self.rules.is_none() {
            self.rules = Some(sourced_rules(&dir.join("rules.d"), &self.config.rules)?);
        }
        Ok(self.rules.as_deref().unwrap_or_default())
    }

    /// Whether the rule of `candidate` keeps it at `size`; true when the rule is gone or the
    /// rules cannot be read, which is logged.
    fn rule_keeps(&mut self, dir: &Path, candidate: &Found, size: u64) -> bool {
        match self.rule_book(dir) {
            Ok(rules) => rules
                .iter()
                .find(|s| s.rule.id == candidate.rule_id)
                .is_none_or(|s| s.rule.keeps(size)),
            Err(e) => {
                eprintln!(
                    "dclean: cannot read the rules, so {:?} keeps its place: {}",
                    candidate.path, e.message
                );
                true
            }
        }
    }

    fn enabled_rules(&mut self, dir: &Path) -> Result<Vec<Rule>, AppError> {
        let disabled = self.config.rules.disabled.clone();
        Ok(self
            .rule_book(dir)?
            .iter()
            .map(|s| &s.rule)
            .filter(|r| r.is_on(&disabled))
            .cloned()
            .collect())
    }

    /// The entry of node `i` of `tree`, which is `self.tree`.
    fn entry(&self, tree: &Tree, rules: &[Rule], i: u32) -> TreeEntry {
        let n = &tree.nodes[i as usize];
        let marked = &self.marked;
        let found = |m: &(u32, u32)| &self.found[m.1 as usize];
        let from = marked.partition_point(|m| m.0 < i);
        let to = marked.partition_point(|m| m.0 <= i + n.descendants);
        let (files, newest_mtime) = experiments::subtree_age(tree, i);
        let ecosystem = marked
            .get(from)
            .filter(|m| m.0 == i)
            .and_then(|m| rules.iter().find(|r| r.id == found(m).rule_id))
            .map(|r| r.ecosystem.clone());
        TreeEntry {
            node: i,
            name: tree.name(i).to_string(),
            size: n.size,
            is_dir: n.is_dir,
            descendants: n.descendants,
            cleanable_bytes: marked[from..to]
                .iter()
                .map(|m| found(m).cleanable_bytes())
                .sum(),
            ecosystem,
            files,
            newest_mtime,
        }
    }

    fn tree(&self) -> Result<&Tree, AppError> {
        self.tree
            .as_ref()
            .ok_or_else(|| AppError::new("no scan yet: start a scan first"))
    }
}

/// Finds the node of `path` in `tree` by walking its components from the root.
/// The node of `candidate` in `tree`: its recorded node, or the node of its path.
fn candidate_node(tree: &Tree, candidate: &Found) -> Option<u32> {
    candidate
        .node
        .filter(|&n| (n as usize) < tree.nodes.len())
        .or_else(|| find_node(tree, &candidate.path))
}

fn find_node(tree: &Tree, path: &Path) -> Option<u32> {
    let rest = path.strip_prefix(&tree.root).ok()?;
    rest.components().try_fold(0, |i, part| {
        tree.children(i)
            .find(|&c| tree.name(c) == part.as_os_str().to_string_lossy())
    })
}

fn exclusion_list(config: &mut Config, kind: ExcludeKind) -> &mut Vec<String> {
    match kind {
        ExcludeKind::Protect => &mut config.protected,
        ExcludeKind::Ignore => &mut config.ignored,
    }
}

fn node_exists(tree: &Tree, node: u32) -> Result<(), AppError> {
    if (node as usize) < tree.nodes.len() {
        Ok(())
    } else {
        Err(AppError::new(format!("no node {node} in the last scan")))
    }
}

impl App {
    /// Loads the config from the config folder, and keeps the scans in [`scan_cache_dir`].
    pub fn load(emit: Emit) -> Result<Self, AppError> {
        let dir = config_dir();
        let config = Config::load_from(&dir)?;
        let app = Self::new(config, dir, emit);
        app.cache_scans_in(scan_cache_dir());
        Ok(app)
    }

    pub fn new(config: Config, dir: PathBuf, emit: Emit) -> Self {
        Self::with_roots(config, dir, emit, Roots::system())
    }

    /// Like [`App::new`], with other app and leftover folders than the ones of this system.
    pub(crate) fn with_roots(config: Config, dir: PathBuf, emit: Emit, roots: Roots) -> Self {
        let root = config.scan.default_root();
        Self(Arc::new(Inner {
            history: Mutex::new(history::Store::open(&dir)),
            dir,
            emit,
            state: Mutex::new(State {
                config,
                root,
                scanning: false,
                error: None,
                outcome: None,
                generation: 0,
                cancel: Arc::default(),
                tree: None,
                scanned_at: String::new(),
                imported: None,
                scan_cache: None,
                tree_changed: false,
                graftable: None,
                grafted: None,
                summary: None,
                found: Vec::new(),
                evaluated: Vec::new(),
                pending: Vec::new(),
                marked: Vec::new(),
                gone: Vec::new(),
                caches: Vec::new(),
                cache_epoch: 0,
                caches_measured: None,
                engine_clis: None,
                git: PathBuf::from("git"),
                measure: Arc::new(measure_in),
                exclusions_epoch: 0,
                exclusions_before: None,
                ui: None,
                ui_reports: 0,
                rules: None,
                plans: Vec::new(),
                orphans: Vec::new(),
                app_sizes: HashMap::new(),
                apps_generation: 0,
                app_sizes_epoch: 0,
                duplicates: None,
                worktrees: Vec::new(),
                experiments: history::Experiments::new(),
                listed: Vec::new(),
            }),
            config_write: Mutex::new(()),
            ui_reported: Condvar::new(),
            duplicate_removal: Mutex::default(),
            duplicate_run: Mutex::default(),
            jobs: Mutex::default(),
            jobs_changed: Condvar::new(),
            roots,
            mounts: Mutex::default(),
            trash: Mutex::default(),
            scan_work: Mutex::default(),
            update: Mutex::default(),
        }))
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.0.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn history_store(&self) -> MutexGuard<'_, history::Store> {
        self.0
            .history
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Records a cleanup of `candidate` in the history, and returns the id of its event.
    fn record(
        &self,
        candidate: &Found,
        method: HistoryMethod,
        freed_bytes: u64,
        error: Option<&str>,
        command: Option<&str>,
    ) -> Option<i64> {
        self.record_at(
            candidate,
            &candidate.path,
            method,
            freed_bytes,
            error,
            command,
        )
    }

    /// [`App::record`] for `path`, a part of `candidate` such as one of its subfolders.
    fn record_at(
        &self,
        candidate: &Found,
        path: &Path,
        method: HistoryMethod,
        freed_bytes: u64,
        error: Option<&str>,
        command: Option<&str>,
    ) -> Option<i64> {
        let rules = self.rule_book().unwrap_or_else(|e| {
            eprintln!(
                "dclean: the history of {path:?} has no rule name: {}",
                e.message
            );
            Default::default()
        });
        let shown = view(candidate, &rules);
        self.history_store().record(&history::Cleanup {
            path,
            method,
            freed_bytes,
            error,
            rule_id: &shown.rule_id,
            ecosystem: &shown.ecosystem,
            project: shown.project.as_deref(),
            safety: shown.safety,
            command,
        })
    }

    /// Hold it from the read of the config to the update of `state`.
    fn lock_config_write(&self) -> MutexGuard<'_, ()> {
        self.0
            .config_write
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Every rule, also the ones switched off, to describe the candidates.
    fn rule_book(&self) -> Result<Vec<Rule>, AppError> {
        let mut st = self.lock();
        Ok(st
            .rule_book(&self.0.dir)?
            .iter()
            .map(|s| s.rule.clone())
            .collect())
    }

    pub fn get_state(&self) -> AppState {
        self.lock().app_state()
    }

    /// Keeps the tree of each finished scan in `dir`, one file for each root, and shows it while
    /// the next scan of that root runs. A cleanup writes the file again.
    pub fn cache_scans_in(&self, dir: PathBuf) {
        self.lock().scan_cache = Some(dir);
    }

    /// Starts a scan of `root` (the first configured root when `None`) on a thread.
    /// A running scan is cancelled. Previews come as [`Event::ScanFound`] and the end as
    /// [`Event::ScanEnded`].
    pub fn start_scan(&self, root: Option<String>) -> Result<(), AppError> {
        let job = self.prepare_scan(root)?;
        let app = self.clone();
        std::thread::Builder::new()
            .name("dclean-scan".into())
            .spawn(move || app.run_scan(job))?;
        Ok(())
    }

    /// Like [`App::start_scan`], but scans on the calling thread and returns the final state.
    /// For the CLI and the MCP server.
    pub fn scan(&self, root: Option<String>) -> Result<AppState, AppError> {
        let job = self.prepare_scan(root)?;
        let state = self.run_scan(job);
        match (&state.error, state.outcome) {
            (Some(e), _) => Err(AppError::new(e.clone())),
            (None, Some(ScanOutcome::Cancelled)) => Err(AppError::new("scan cancelled")),
            (None, _) => Ok(state),
        }
    }

    fn prepare_scan(&self, root: Option<String>) -> Result<ScanJob, AppError> {
        let root = match root {
            Some(r) => expand_home(&r),
            None => self.lock().config.scan.default_root(),
        };
        let root = dunce::canonicalize(&root)
            .map_err(|e| AppError::new(format!("{}: {e}", root.display())))?;
        // A scan reads rules.d again, so a rule file edited by hand takes effect.
        let config = self.lock().config.rules.clone();
        let book = sourced_rules(&self.0.dir.join("rules.d"), &config)?;
        let mut st = self.lock();
        st.rules = Some(book);
        let rules = st.enabled_rules(&self.0.dir)?;
        st.cancel.store(true, Ordering::Relaxed);
        st.cancel = Arc::default();
        st.generation += 1;
        st.root.clone_from(&root);
        st.scanning = true;
        st.error = None;
        st.outcome = None;
        st.pending.clear();
        // The old tree goes first, unless the new scan copies it: only the tree of the last local
        // scan, never a cached one, which `graftable` does not name. The scan loads the cached tree
        // of the root only without a graft, so two trees sit in memory together only up to the
        // node cap of the scan cache, or during the walk of a widened scan.
        let old = st.tree.take();
        let widen = st
            .graftable
            .take()
            .filter(|part| part.started.elapsed() < GRAFT_MAX_AGE)
            .zip(old.filter(|_| st.imported.is_none()))
            .filter(|(_, tree)| tree.root != root && tree.root.starts_with(&root))
            .map(|(part, tree)| Widen { tree, part });
        st.grafted = None;
        st.gone.clear();
        st.imported = None;
        st.summary = None;
        st.found.clear();
        st.evaluated.clear();
        st.marked.clear();
        st.worktrees.clear();
        st.experiments.clear();
        st.cache_epoch += 1;
        Ok(ScanJob {
            root,
            config: st.config.clone(),
            rules,
            cancel: Arc::clone(&st.cancel),
            generation: st.generation,
            cache_epoch: st.cache_epoch,
            engine_clis: st.engine_clis.clone(),
            git: st.git.clone(),
            measure: Arc::clone(&st.measure),
            widen,
        })
    }

    /// Returns the state after the scan, or the current state when a newer scan replaced it.
    fn run_scan(&self, job: ScanJob) -> AppState {
        let ScanJob {
            root,
            config,
            rules,
            cancel,
            generation,
            cache_epoch,
            engine_clis,
            git,
            measure,
            widen,
        } = job;
        let work = self
            .0
            .scan_work
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        // A widened scan holds the old tree already; it shows no cached tree.
        if widen.is_none() {
            self.show_cached_scan(&root, generation);
        }
        let started = Instant::now();
        let emit = &self.0.emit;
        // The events go out under the state lock, so a scan that a newer one replaced sends
        // nothing after the replacement.
        // `reading` is the time spent reading the tree, for the speed. `(done, total)` counts the
        // items of a phase after the tree.
        let send = |phase,
                    entries: u64,
                    bytes,
                    unreadable,
                    current: &Path,
                    reading: Duration,
                    (done, total): (u64, u64)| {
            let st = self.lock();
            if st.generation == generation {
                emit(Event::ScanProgress(ScanProgress {
                    phase,
                    elapsed_ms: millis(started.elapsed()),
                    entries_per_sec: entries.saturating_mul(1000) / millis(reading).max(1),
                    entries,
                    bytes,
                    current: current.display().to_string(),
                    unreadable,
                    candidates: st.pending.len() as u64,
                    cleanable_bytes: st.pending.iter().map(Found::cleanable_bytes).sum(),
                    done,
                    total,
                }));
            }
        };
        let progress = |entries, bytes, unreadable, current: &Path| {
            send(
                ScanPhase::Tree,
                entries,
                bytes,
                unreadable,
                current,
                started.elapsed(),
                (0, 0),
            );
        };
        let on_found = |path: &Path, size, rule: &Rule, marker: &str| {
            if config.is_excluded(path) {
                return;
            }
            // A cache tag is inside its folder; a marker of a project rule is next to it.
            let marker_path = if rule.id == dclean_core::CACHEDIR_TAG_RULE {
                Some(path.join(marker))
            } else {
                path.parent().map(|p| p.join(marker))
            };
            let Some(mut c) = Found::new(path.to_path_buf(), size, rule, marker_path.as_deref())
            else {
                return;
            };
            c.marker = Some(marker.into());
            let shown = view(&c, &rules);
            let mut st = self.lock();
            if st.generation == generation {
                st.pending.push(c);
                emit(Event::ScanFound(Box::new(shown)));
            }
        };
        let cancelled = || {
            if cancel.load(Ordering::Relaxed) {
                Err(std::io::Error::new(
                    ErrorKind::Interrupted,
                    "scan cancelled",
                ))
            } else {
                Ok(())
            }
        };
        // The identity of the root before the walk, so a folder replaced during it is not copied
        // by the next scan, and the start of the walk, from which the age of its tree counts.
        let walk_started = (Instant::now(), SystemTime::now());
        let id = std::fs::symlink_metadata(&root)
            .and_then(|meta| dclean_core::fsmeta::identity(&root, &meta))
            .ok();
        let scan = || {
            let graft = widen.as_ref().map(|w| Graft {
                tree: &w.tree,
                id: w.part.id,
            });
            let walk = scan_with_graft(&root, &cancel, &progress, &rules, &on_found, graft);
            // The old tree goes as soon as the walk ends.
            let walk = walk.map(|(tree, copied)| {
                let grafted = widen.filter(|_| copied).map(|w| {
                    let shown = Grafted {
                        path: w.tree.root.display().to_string(),
                        scanned_at: w.part.started_at.clone(),
                    };
                    (shown, w.part)
                });
                (tree, grafted)
            });
            walk.and_then(|(tree, grafted)| {
                let reading = started.elapsed();
                let throttle = Throttle::new();
                let (entries, bytes) = (tree.nodes.len() as u64, tree.nodes[0].size);
                let report = |phase, done, total, current: &Path| {
                    if done == total || throttle.due() {
                        send(
                            phase,
                            entries,
                            bytes,
                            tree.errors,
                            current,
                            reading,
                            (done, total),
                        );
                    }
                };
                let matching = |d, t, p: &Path| report(ScanPhase::Matching, d, t, p);
                let measuring = |d, t, p: &Path| report(ScanPhase::Measuring, d, t, p);
                let caches = |d, t, p: &Path| report(ScanPhase::Caches, d, t, p);
                let git = || std::process::Command::new(&git);
                // One mount table for the measures of the candidates and the caches.
                let mounts = Mounts::read().map_err(std::io::Error::other)?;
                let with_table = Arc::clone(&measure);
                let measure = move |p: &Path, c: &AtomicBool| with_table(p, &mounts, c);
                let steps = |progress| Steps {
                    cancel: &cancel,
                    progress,
                    git: &git,
                    measure: &measure,
                };
                report(ScanPhase::Matching, 0, 0, &root);
                let mut found = match_candidates(&tree, &rules, &config, &steps(&matching));
                cancelled()?;
                let worktrees =
                    find_worktrees(&tree, &config, &worktree_hints(), &steps(&matching));
                cancelled()?;
                // The linked worktrees and the orphan worktree folders: their own rows show them.
                let known: Vec<PathBuf> = worktrees
                    .iter()
                    .map(|w| w.path.clone())
                    .chain(
                        found
                            .iter()
                            .filter(|c| c.rule_id == dclean_core::ORPHAN_RULE)
                            .map(|c| c.path.clone()),
                    )
                    .collect();
                let now = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |d| d.as_secs());
                let experiments =
                    experiments::stale_experiments(&tree, &config, &known, now, &steps(&matching));
                cancelled()?;
                report(ScanPhase::Measuring, 0, 0, &root);
                measure_candidates(&mut found, &steps(&measuring));
                cancelled()?;
                let projects = project_times(&found);
                report(ScanPhase::Caches, 0, 0, &root);
                let caches = caches_of(&rules, &config, engine_clis, &steps(&caches));
                cancelled()?;
                Ok((
                    tree,
                    found,
                    (projects, experiments),
                    caches,
                    worktrees,
                    grafted,
                ))
            })
        };
        // Its own pool: a job of another feature on the global pool, such as a duplicate search,
        // cannot hold the scan or its cancel, and a scan cannot hold that job.
        let result = match rayon::ThreadPoolBuilder::new()
            .thread_name(|i| format!("dclean-scan-{i}"))
            .build()
        {
            Ok(pool) => pool.install(scan),
            Err(e) => {
                eprintln!("dclean: no scan thread pool ({e}); the scan uses the shared pool");
                scan()
            }
        };
        let mut snapshot = None;
        let finished = {
            let mut st = self.lock();
            if st.generation != generation {
                return st.app_state(); // A newer scan replaced this one.
            }
            st.scanning = false;
            st.pending.clear();
            match result {
                Ok((tree, found, (projects, experiments), caches, worktrees, grafted)) => {
                    // A rule or config change during the scan makes the caches stale.
                    if st.cache_epoch == cache_epoch {
                        st.caches = caches;
                        st.caches_measured = Some(cache_epoch);
                    }
                    st.summary = Some(tree_summary(&tree, millis(started.elapsed())));
                    st.tree = Some(tree);
                    st.imported = None;
                    st.tree_changed = true;
                    // The tree is as old as its oldest part.
                    st.graftable = id.map(|id| match &grafted {
                        Some((_, part)) => Graftable { id, ..part.clone() },
                        None => Graftable {
                            started: walk_started.0,
                            started_at: rfc3339(walk_started.1),
                            id,
                        },
                    });
                    st.grafted = grafted.map(|(shown, _)| shown);
                    st.scanned_at = rfc3339(SystemTime::now());
                    st.found = found;
                    st.worktrees = worktrees;
                    st.experiments = experiments;
                    st.evaluated = rules.iter().map(|r| r.id.clone()).collect();
                    st.outcome = Some(ScanOutcome::Finished);
                    st.update_summary();
                    snapshot = Some(snapshot_of(&st, &rules, &config, &root, projects));
                }
                Err(e) => {
                    if e.kind() == ErrorKind::Interrupted {
                        st.outcome = Some(ScanOutcome::Cancelled);
                    } else {
                        st.outcome = Some(ScanOutcome::Failed);
                        st.error = Some(format!("{}: {e}", root.display()));
                    }
                    // The cached tree shows only while the scan runs.
                    st.tree = None;
                    st.summary = None;
                    st.imported = None;
                }
            }
            let finished = st.app_state();
            emit(Event::ScanEnded(finished.clone()));
            finished
        };
        drop(work);
        self.save_scan_cache();
        // After the end: another dclean process can hold history.db for seconds.
        if let Some(snapshot) = snapshot {
            self.history_store().snapshot(&snapshot);
        }
        finished
    }

    /// Shows the tree in the scan cache of `root`, read-only, while scan `generation` runs: no
    /// candidate and no cleanup comes from it. A missing file shows nothing; a file that cannot be
    /// read or is malformed is logged, and the scan runs as without it.
    fn show_cached_scan(&self, root: &Path, generation: u64) {
        let Some(dir) = self.lock().scan_cache.clone() else {
            return;
        };
        let file = scan_cache::file(&dir, root);
        let (tree, scanned_at) = match scan_cache::load(&file, root) {
            Ok(Some(cached)) => cached,
            Ok(None) => return,
            Err(why) => {
                eprintln!("dclean: {why}; the scan runs without it");
                return;
            }
        };
        let mut st = self.lock();
        if st.generation != generation {
            return;
        }
        st.summary = Some(tree_summary(&tree, 0));
        st.imported = Some(ImportedScan {
            root: tree.root.display().to_string(),
            scanned_at: scanned_at.clone(),
            cached: true,
        });
        st.scanned_at = scanned_at;
        st.tree = Some(tree);
        st.update_summary();
        // Under the lock, so a newer scan never gets the cached tree of this one.
        (self.0.emit)(Event::StateUpdated(st.app_state()));
    }

    /// Writes the tree of the last local scan to the scan cache when it changed since the last
    /// write, without the folders that a cleanup removed. Logs a failure.
    pub(crate) fn save_scan_cache(&self) {
        let mut st = self.lock();
        if !std::mem::take(&mut st.tree_changed) {
            return;
        }
        let st = &*st;
        let (Some(dir), Some(tree)) = (&st.scan_cache, st.local_tree()) else {
            return;
        };
        let file = scan_cache::file(dir, &tree.root);
        // ponytail: writes under the state lock, as export_scan serializes, so two writers never
        // share the temporary file; write a copy outside the lock if a large tree blocks the UI.
        let text = (!scan_cache::over_cap(tree.nodes.len()))
            .then(|| scan_file::write(tree, &st.gone, &st.scanned_at))
            .transpose();
        let stored = text
            .map_err(|e| e.message)
            .and_then(|text| scan_cache::store(&file, text.as_deref()));
        if let Err(why) = stored {
            eprintln!("dclean: {why}");
        }
    }

    pub fn cancel_scan(&self) {
        self.lock().cancel.store(true, Ordering::Relaxed);
    }

    /// The last scan as a scan export (docs/api.md, Scan export). With `path` (`~/` expands), it
    /// writes the export to that file with mode 0600 and returns `None`.
    pub fn export_scan(&self, path: Option<&str>) -> Result<Option<String>, AppError> {
        let text = {
            let st = self.lock();
            // ponytail: serializes under the state lock, like test_rule; move the tree into an Arc if a large export blocks other calls.
            scan_file::write(st.tree()?, &[], &st.scanned_at)?
        };
        let Some(path) = path else {
            return Ok(Some(text));
        };
        let file = expand_home(path);
        write_private(&file, text.as_bytes())
            .map_err(|e| AppError::new(format!("{}: {e}", file.display())))?;
        Ok(None)
    }

    /// Replaces the last scan with the scan export `text`, read-only: no candidate, and no
    /// operation reads or reveals its paths on this machine. A running scan is cancelled. Sends
    /// [`Event::ScanEnded`], so the views read the results again.
    pub fn open_scan_export(&self, text: &str) -> Result<AppState, AppError> {
        // Parsed before the old tree goes, so a refused file keeps the last scan.
        let (tree, scanned_at) = scan_file::read::<MAX_EXPORT_NODES>(text, MAX_EXPORT_BYTES)?;
        let state = {
            let mut st = self.lock();
            st.cancel.store(true, Ordering::Relaxed);
            st.cancel = Arc::default();
            st.generation += 1;
            st.scanning = false;
            st.error = None;
            st.outcome = Some(ScanOutcome::Finished);
            st.pending.clear();
            st.found.clear();
            st.experiments.clear();
            st.evaluated.clear();
            st.summary = Some(tree_summary(&tree, 0));
            st.imported = Some(ImportedScan {
                root: tree.root.display().to_string(),
                scanned_at: scanned_at.clone(),
                cached: false,
            });
            st.scanned_at = scanned_at;
            st.tree = Some(tree);
            st.graftable = None;
            st.grafted = None;
            st.gone.clear();
            st.update_summary();
            st.app_state()
        };
        (self.0.emit)(Event::ScanEnded(state.clone()));
        Ok(state)
    }

    /// The children of `node`, largest first.
    pub fn list_children(&self, node: u32) -> Result<Vec<TreeEntry>, AppError> {
        let rules = self.rule_book()?;
        let st = self.lock();
        let tree = st.tree()?;
        node_exists(tree, node)?;
        let mut entries: Vec<TreeEntry> = tree
            .children(node)
            .filter(|i| st.gone.binary_search(i).is_err())
            .map(|i| st.entry(tree, &rules, i))
            .collect();
        entries.sort_by_key(|e| std::cmp::Reverse(e.size));
        if st.local_tree().is_some() {
            let folder = tree.path(node);
            let listed = browse::listed_children(&folder, entries.iter().map(|e| e.name.as_str()));
            drop(st);
            self.lock().remember_listing(&folder, listed);
        }
        Ok(entries)
    }

    /// The entry of `path` in the last scan. For the CLI and the MCP server.
    pub fn entry_at(&self, path: &str) -> Result<TreeEntry, AppError> {
        let path = expand_home(path);
        let rules = self.rule_book()?;
        let st = self.lock();
        let tree = st.tree()?;
        let node = find_node(tree, &path)
            .ok_or_else(|| AppError::new(format!("{} is not in the last scan", path.display())))?;
        Ok(st.entry(tree, &rules, node))
    }

    /// The file manager command that shows `path` in its folder. Only a path of the last scan,
    /// an exact global cache path, or an item of the last `orphan_leftovers` report qualifies,
    /// and it must still exist and not be a symlink:
    /// the file manager would follow a link out of what the user reviewed.
    pub fn reveal_command(&self, path: &str) -> Result<std::process::Command, AppError> {
        let path = expand_home(path);
        let known = {
            let st = self.lock();
            st.local_tree()
                .is_some_and(|t| find_node(t, &path).is_some())
                || st.caches.iter().any(|c| c.path == path)
                || st.orphans.iter().any(|o| o.path == path)
        };
        if !known {
            return Err(AppError::new(format!(
                "{} is not in the last scan",
                path.display()
            )));
        }
        let meta = std::fs::symlink_metadata(&path)
            .map_err(|_| AppError::new(format!("{} no longer exists", path.display())))?;
        if meta.file_type().is_symlink() {
            return Err(AppError::new(format!(
                "{} is a symlink; dclean does not follow it",
                path.display()
            )));
        }
        let command = if cfg!(target_os = "macos") {
            let mut c = std::process::Command::new("open");
            c.arg("-R").arg(&path);
            c
        } else if cfg!(windows) {
            let mut c = std::process::Command::new("explorer");
            c.arg("/select,").arg(&path);
            c
        } else {
            // ponytail: xdg-open opens the parent folder without a selection; use the D-Bus FileManager1 ShowItems call if users ask for it.
            let mut c = std::process::Command::new("xdg-open");
            c.arg(path.parent().unwrap_or(&path));
            c
        };
        Ok(command)
    }

    /// Shows `path` in the file manager. It runs no file and changes no state of the app.
    pub fn reveal_path(&self, path: &str) -> Result<(), AppError> {
        run_opener(self.reveal_command(path)?)
    }

    /// Opens the `docs_url` of the rule `id` in the default browser: `open` on macOS,
    /// `xdg-open` on Linux, and `explorer` on Windows. Only the URL of a loaded rule qualifies.
    pub fn open_rule_docs(&self, id: &str) -> Result<(), AppError> {
        let rule = self
            .rule_book()?
            .into_iter()
            .find(|r| r.id == id)
            .ok_or_else(|| AppError::new(format!("no rule with the id {id}")))?;
        let url = rule
            .docs_url
            .ok_or_else(|| AppError::new(format!("the rule {id} has no docs_url")))?;
        let mut command = std::process::Command::new(if cfg!(target_os = "macos") {
            "open"
        } else if cfg!(windows) {
            "explorer"
        } else {
            "xdg-open"
        });
        command.arg(url);
        run_opener(command)
    }

    /// The candidate of the last scan or cache list that holds `path`, if any.
    /// For the MCP server.
    pub fn candidate_holding(&self, path: &str) -> Result<Option<Candidate>, AppError> {
        let path = expand_home(path);
        let rules = self.rule_book()?;
        let st = self.lock();
        Ok(st
            .found
            .iter()
            .chain(&st.caches)
            .find(|c| path.starts_with(&c.path))
            .map(|c| view(c, &rules)))
    }

    /// The crumbs from the root to `node`.
    pub fn node_path(&self, node: u32) -> Result<Vec<PathCrumb>, AppError> {
        let st = self.lock();
        let tree = st.tree()?;
        node_exists(tree, node)?;
        let mut crumbs = Vec::new();
        let mut i = node;
        loop {
            crumbs.push(PathCrumb {
                node: i,
                name: tree.name(i).to_string(),
            });
            if i == 0 {
                break;
            }
            i = tree.nodes[i as usize].parent;
        }
        crumbs.reverse();
        Ok(crumbs)
    }

    /// The candidates of the last scan, largest first. While a scan runs, its previews.
    pub fn list_candidates(&self) -> Result<Vec<Candidate>, AppError> {
        let rules = self.rule_book()?;
        let st = self.lock();
        if !st.scanning {
            return Ok(st.found.iter().map(|c| view(c, &rules)).collect());
        }
        let mut pending: Vec<Candidate> = st.pending.iter().map(|c| view(c, &rules)).collect();
        pending.sort_by_key(|c| std::cmp::Reverse(c.size));
        Ok(pending)
    }

    /// The global caches that exist and the local container engines, largest first. Measured once
    /// per scan, and again after a rule or config change.
    pub fn list_caches(&self) -> Result<Vec<Candidate>, AppError> {
        let rules = self.rule_book()?;
        loop {
            let (config, enabled, epoch, clis) = {
                let mut st = self.lock();
                if st.caches_measured == Some(st.cache_epoch) {
                    return Ok(st.caches.iter().map(|c| view(c, &rules)).collect());
                }
                let enabled = st.enabled_rules(&self.0.dir)?;
                let clis = st.engine_clis.clone();
                (st.config.clone(), enabled, st.cache_epoch, clis)
            };
            let caches = caches_of(&enabled, &config, clis, &Steps::plain());
            let mut st = self.lock();
            // A change during the measure makes it stale, so the loop measures again.
            if st.cache_epoch == epoch {
                st.caches = caches;
                st.caches_measured = Some(epoch);
            }
        }
    }

    /// Measures the global caches and the container engines again, as [`App::list_caches`] does
    /// after a rule change: for a cache that changed outside dclean.
    pub fn refresh_caches(&self) -> Result<Vec<Candidate>, AppError> {
        self.lock().cache_epoch += 1;
        self.list_caches()
    }

    /// Makes `path` a candidate without a scan, so [`App::clean`] and [`App::run_clean_command`]
    /// accept it. An enabled rule must match it. For the CLI.
    pub fn add_candidate(&self, path: &str) -> Result<Candidate, AppError> {
        let (rules, config) = {
            let mut st = self.lock();
            (st.enabled_rules(&self.0.dir)?, st.config.clone())
        };
        let found = candidate_at(&expand_home(path), &rules, &config)?;
        let shown = view(&found, &self.rule_book()?);
        let mut st = self.lock();
        if st.find(&found.path).is_none() {
            st.found.push(found);
            st.update_summary();
        }
        Ok(shown)
    }

    /// Cleans candidates of the last scan or of the last `list_caches`. Other paths are refused.
    /// The call is one batch: it records the free space of each volume before and after it.
    pub fn clean(&self, paths: &[String], method: Method) -> Vec<CleanResult> {
        let mounts = job_mounts(Mounts::read());
        let selected: Vec<&str> = paths.iter().map(String::as_str).collect();
        let batch = self.start_batch(&selected, 1);
        let results = paths
            .iter()
            .map(|p| self.clean_one(p, method, &mounts, Some(&batch)))
            .collect();
        self.end_batch_item(&batch);
        results
    }

    /// The candidate at `path` that a cleanup may act on now: [`State::cleanable`], and the guard
    /// of a project artifact read again, which refuses Git-tracked files and a running build.
    /// Also returns the scan generation of the candidate, for [`App::settle`].
    fn guarded(&self, path: &Path) -> Result<(Found, u64), AppError> {
        let (candidate, generation) = {
            let st = self.lock();
            (st.cleanable(path)?, st.generation)
        };
        if candidate.guard.is_some()
            && let Some(why) = artifact_guard(&candidate).refusal()
        {
            return Err(AppError::new(format!("{}: {why}", path.display())));
        }
        Ok((candidate, generation))
    }

    /// Cleans the candidate at `path` with the mount table of its job. A job whose table could
    /// not be read cleans nothing.
    fn clean_one(
        &self,
        path: &str,
        method: Method,
        mounts: &Result<Mounts, AppError>,
        batch: Option<&Batch>,
    ) -> CleanResult {
        let path_buf = expand_home(path);
        let target = mounts
            .as_ref()
            .map_err(AppError::clone)
            .and_then(|m| Ok((m, self.guarded(&path_buf)?)));
        let (mounts, (candidate, generation)) = match target {
            Ok(target) => target,
            Err(e) => {
                return CleanResult {
                    path: path.into(),
                    ok: false,
                    freed_bytes: 0,
                    error: Some(e.message),
                };
            }
        };
        let result = clean(&candidate, method, mounts);
        if result.is_ok() && method == Method::Trash {
            self.forget_trash();
        }
        // Only the removal itself gives `Io`, so a delete that fails midway removed part of the
        // folder; any other failure changed nothing.
        let touched = match &result {
            Ok(()) => true,
            Err(e) => method == Method::Delete && matches!(e, dclean_core::Error::Io { .. }),
        };
        let freed_bytes = if touched {
            self.settle(&candidate, generation)
        } else {
            0
        };
        let history_method = match method {
            Method::Trash => HistoryMethod::Trash,
            Method::Delete => HistoryMethod::Delete,
        };
        let error = result.err().map(|e| e.to_string());
        let run = self.record(
            &candidate,
            history_method,
            freed_bytes,
            error.as_deref(),
            None,
        );
        if let Some(batch) = batch {
            batch.note(run);
        }
        CleanResult {
            path: path.into(),
            ok: error.is_none(),
            freed_bytes,
            error,
        }
    }

    /// Runs the official clean command of the rule of the candidate at `path`.
    pub fn run_clean_command(&self, path: &str) -> Result<CommandOutput, AppError> {
        let mounts = job_mounts(Mounts::read())?;
        let (candidate, rule, generation) = self.command_target(&expand_home(path))?;
        let (mut cmd, command) = clean_cmd_command(&candidate, &rule, &mounts)?;
        let batch = self.start_batch(&[path], 1);
        // A command that does not start records nothing, so its batch writes no row.
        let output = cmd.output()?;
        let error =
            (!output.status.success()).then(|| format!("{command} failed: {}", output.status));
        self.finish_command(
            &candidate,
            generation,
            error.as_deref(),
            &command,
            Some(&batch),
        );
        self.end_batch_item(&batch);
        Ok(CommandOutput {
            command,
            status: output.status.code(),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        })
    }

    /// The rows of each `[[rule.items]]` table of the cache at `path`, listed now. A table whose
    /// list fails has its error and no rows; a subfolder row has its size.
    pub fn list_items(&self, path: &str) -> Result<Vec<ItemList>, AppError> {
        let (candidate, rule, _) = self.command_target(&expand_home(path))?;
        let measure = Arc::clone(&self.lock().measure);
        let mounts = Mounts::read()?;
        let lists = rule.items.iter().map(|table| {
            let (rows, error) = match dclean_core::list_rows(&candidate, table) {
                Ok(rows) => (rows, None),
                Err(e) => (Vec::new(), Some(e.to_string())),
            };
            let subfolders = table.format == dclean_core::ItemFormat::Subfolders;
            let rows = rows
                .into_iter()
                .map(|row| ItemEntry {
                    size: subfolders.then(|| {
                        let entry = candidate.path.join(&row.values[0]);
                        measure(&entry, &mounts, &AtomicBool::new(false)).disk_bytes
                    }),
                    values: row.values,
                    label: row.label,
                })
                .collect();
            ItemList {
                name: table.name.clone(),
                format: table.format,
                fields: table.placeholder_names(),
                remove: table.remove.clone(),
                rows,
                error,
            }
        });
        Ok(lists.collect())
    }

    /// The candidate at `path`, its rule, and its scan generation, for a clean command.
    fn command_target(&self, path: &Path) -> Result<(Found, Rule, u64), AppError> {
        let (candidate, generation) = self.guarded(path)?;
        let rule = self
            .rule_book()?
            .into_iter()
            .find(|r| r.id == candidate.rule_id)
            .ok_or_else(|| AppError::new(format!("no rule {}", candidate.rule_id)))?;
        Ok((candidate, rule, generation))
    }

    /// After a clean command or the removal of an item, with the text of the command that ran:
    /// [`App::settle`] and the history, whose event id goes to `batch`. Returns the freed bytes.
    fn finish_command(
        &self,
        candidate: &Found,
        generation: u64,
        error: Option<&str>,
        command: &str,
        batch: Option<&Batch>,
    ) -> u64 {
        // An engine prune frees space in the VM disk of the engine, so its batch has no volume.
        if matches!(candidate.guard, Some(Guard::ContainerEngine(_))) {
            return self.finish_engine_prune(candidate, error, command);
        }
        let freed_bytes = self.settle(candidate, generation);
        let run = self.record(
            candidate,
            HistoryMethod::Command,
            freed_bytes,
            error,
            Some(command),
        );
        if let Some(batch) = batch {
            batch.note(run);
        }
        freed_bytes
    }

    /// After a job changed `candidate` on disk: measures what is left, keeps the candidate with
    /// that size or forgets it when it is gone or its rule does not keep it, shrinks the tree by
    /// the freed bytes, and emits a state update. When a scan replaced the candidates and the tree
    /// since `generation`, it changes neither. Returns the size before minus the size after.
    fn settle(&self, candidate: &Found, generation: u64) -> u64 {
        let path = &candidate.path;
        let exists = path.exists();
        let left = if exists {
            let measure = Arc::clone(&self.lock().measure);
            let cancel = AtomicBool::new(false);
            match Mounts::read() {
                Ok(mounts) => measure(path, &mounts, &cancel),
                Err(e) => dclean_core::measure_or_note(path, Err(e), &cancel),
            }
        } else {
            dclean_core::Measure::default()
        };
        let freed_bytes = candidate.size.saturating_sub(left.disk_bytes);
        let state = {
            let mut st = self.lock();
            if st.generation != generation {
                return freed_bytes;
            }
            // An empty folder keeps its own blocks on disk (4 KiB on ext4), but it holds nothing
            // to clean, so it leaves the candidates.
            let kept = exists
                && left.logical_bytes > 0
                && st.rule_keeps(&self.0.dir, candidate, left.disk_bytes);
            let node = st.node_of(candidate);
            st.shrink_tree(node, freed_bytes);
            if !exists {
                st.drop_node(node);
            }
            if kept {
                st.resize(path, &left);
            } else {
                st.forget(path);
            }
            st.app_state()
        };
        (self.0.emit)(Event::StateUpdated(state));
        freed_bytes
    }

    /// After the prune of a container engine, whose row is no file: a prune that worked makes the
    /// next cache list read the engines again; a failed or cancelled one frees nothing.
    fn finish_engine_prune(&self, candidate: &Found, error: Option<&str>, command: &str) -> u64 {
        // ponytail: a prune frees the engine estimate; read its system df again if this must be exact.
        let freed_bytes = if error.is_none() {
            candidate.reclaimable_bytes
        } else {
            0
        };
        let state = {
            let mut st = self.lock();
            if error.is_none() {
                st.cache_epoch += 1;
            }
            st.app_state()
        };
        (self.0.emit)(Event::StateUpdated(state));
        self.record(
            candidate,
            HistoryMethod::Command,
            freed_bytes,
            error,
            Some(command),
        );
        freed_bytes
    }

    /// Adds `path` to `protected` or `ignored` in config.toml, as [`App::exclude_paths`].
    pub fn exclude_path(&self, path: &str, kind: ExcludeKind) -> Result<ExclusionChange, AppError> {
        self.exclude_paths(&[path.to_owned()], kind)
    }

    /// Adds `paths` to `protected` or `ignored` in config.toml in one write, drops the candidates
    /// they exclude, and returns the paths that were not listed yet. Each new path passes the
    /// checks of [`App::edit_exclusion`]; a refused path fails the call with nothing changed.
    pub fn exclude_paths(
        &self,
        paths: &[String],
        kind: ExcludeKind,
    ) -> Result<ExclusionChange, AppError> {
        let _write = self.lock_config_write();
        let mut config = self.lock().config.clone();
        let mut added = Vec::new();
        for path in paths {
            let list = exclusion_list(&mut config, kind);
            if list.contains(path) || list.contains(&exclusions::saved_form(path)) {
                continue;
            }
            let entry = Exclusion {
                path: path.clone(),
                kind,
            };
            let saved = exclusions::check_exclusion(&config, &entry)?;
            exclusion_list(&mut config, kind).push(saved.clone());
            added.push(saved);
        }
        // A re-addition of a listed path counts as a change too, so it makes an older undo stale.
        let epoch = self.commit_exclusions(config)?;
        Ok(ExclusionChange { kind, added, epoch })
    }

    /// Puts back `protected` and `ignored` as they were before `change`, when no exclusion changed
    /// after it. The candidates of a path it removes come back at the next scan; the caches at the
    /// next `list_caches`.
    pub fn undo_exclusions(&self, change: &ExclusionChange) -> Result<(), AppError> {
        let _write = self.lock_config_write();
        let config = {
            let st = self.lock();
            if st.exclusions_epoch != change.epoch {
                return Err(AppError::new(
                    "the ignored and protected paths changed after this action, so it cannot be undone; nothing changed",
                ));
            }
            let Some((protected, ignored)) = st.exclusions_before.clone() else {
                return Err(AppError::new(
                    "the protected and ignored paths did not change yet, so there is nothing to undo",
                ));
            };
            Config {
                protected,
                ignored,
                ..st.config.clone()
            }
        };
        self.commit_exclusions(config)?;
        Ok(())
    }

    /// Switches a rule on or off through `[rules] disabled` in config.toml, or, for a package or
    /// an external rule, through `[rules] approved`. Switching a rule off drops its candidates; a rule
    /// switched on finds candidates at the next scan.
    pub fn set_rule_enabled(&self, id: &str, enabled: bool) -> Result<(), AppError> {
        let sourced = self
            .lock()
            .rule_book(&self.0.dir)?
            .iter()
            .find(|s| s.rule.id == id)
            .cloned()
            .ok_or_else(|| AppError::new(format!("no rule with the id {id}")))?;
        // A package or an external rule is on only when `approved` lists it.
        let package = matches!(sourced.origin, RuleOrigin::Package | RuleOrigin::External);
        // ponytail: a rule file with `enabled = false` (an MCP proposal) stays a manual edit, so a
        // person reads the rule before it runs. Rewrite the file here if the UI must enable it.
        if enabled && !package && !sourced.rule.enabled {
            return Err(AppError::new(format!(
                "the rule {id} is off in its file in rules.d: set enabled = true there"
            )));
        }
        let _write = self.lock_config_write();
        let mut config = self.lock().config.clone();
        let list = if package {
            &mut config.rules.approved
        } else {
            &mut config.rules.disabled
        };
        list.retain(|d| d != id);
        // `approved` lists the rules that are on; `disabled` lists the rules that are off.
        let listed = if package { enabled } else { !enabled };
        if listed {
            list.push(id.into());
        }
        let rules = sourced_rules(&self.0.dir.join("rules.d"), &config.rules)?;
        config.save_to(&self.0.dir)?;
        let state = {
            let mut st = self.lock();
            if !enabled {
                st.found.retain(|c| c.rule_id != id);
                st.caches.retain(|c| c.rule_id != id);
            }
            st.evaluated.retain(|e| e != id);
            st.config = config;
            st.rules = Some(rules);
            st.cache_epoch += 1;
            st.update_summary();
            st.app_state()
        };
        (self.0.emit)(Event::StateUpdated(state));
        Ok(())
    }

    pub fn get_config(&self) -> ConfigView {
        ConfigView {
            dir: self.0.dir.display().to_string(),
            config: self.lock().config.clone(),
        }
    }

    /// Total, used, and free bytes of the volume of `path`, or of the root when `None`.
    /// Caches the resolved mount point per path so repeated polls only run `statvfs`.
    pub fn disk_usage(&self, path: Option<&str>) -> Result<DiskUsage, AppError> {
        let key = match path {
            Some(p) => expand_home(p),
            None => self.lock().root.clone(),
        };
        let cached = self
            .0
            .mounts
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key)
            .cloned();
        if let Some(resolved) = cached {
            if let Ok(usage) = statvfs_mount(&resolved, &key) {
                return Ok(usage);
            }
            // The cached target disappeared or unmounted; evict and re-resolve once.
            self.0
                .mounts
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .remove(&key);
        }
        let resolved = resolve_mount(&key)?;
        let usage = statvfs_mount(&resolved, &key)?;
        self.0
            .mounts
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key, resolved);
        Ok(usage)
    }

    /// Cleanable artifact bytes from the newest scan snapshot of `path` (or the root),
    /// read from `history.db` without scanning the filesystem.
    pub fn last_scan_cleanable(&self, path: Option<&str>) -> Option<u64> {
        let key = match path {
            Some(p) => expand_home(p),
            None => self.lock().root.clone(),
        };
        let canonical = self
            .0
            .mounts
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key)
            .map(|m| m.canonical.clone())
            .or_else(|| dunce::canonicalize(&key).ok())?;
        self.history_store().latest_cleanable(&canonical)
    }

    /// The metrics of the Analysis section for `filter`, from `history.db`.
    pub fn analysis(&self, filter: &AnalysisFilter) -> Result<Analysis, AppError> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        Ok(self.history_store().analysis(filter, now)?)
    }

    /// The newest scan of `root` (or of the current root) against the scan before it, from
    /// `history.db`.
    pub fn scan_diff(&self, root: Option<&str>) -> Result<ScanDiff, AppError> {
        // A snapshot holds the canonical root, as `prepare_scan` resolves it.
        let path = match root {
            Some(r) => expand_home(r),
            None => self.lock().root.clone(),
        };
        let root = dunce::canonicalize(&path)
            .map_err(|e| AppError::new(format!("{}: {e}", path.display())))?;
        Ok(self.history_store().scan_diff(&root)?)
    }

    /// The alert rules of `config.toml` against the newest scan of `root` (or of the current
    /// root), from `history.db`. It reads the config again, so an edit applies at once.
    pub fn check_alerts(&self, root: Option<&str>) -> Result<AlertCheck, AppError> {
        let path = match root {
            Some(r) => expand_home(r),
            None => self.lock().root.clone(),
        };
        let root = dunce::canonicalize(&path)
            .map_err(|e| AppError::new(format!("{}: {e}", path.display())))?;
        let rules = Config::load_from(&self.0.dir)?.alerts;
        Ok(self.history_store().check_alerts(&root, &rules)?)
    }

    /// The cleanups that match `filter`, newest first, from `history.db`.
    pub fn history(&self, filter: &HistoryFilter) -> Result<Vec<HistoryEntry>, AppError> {
        Ok(self.history_store().list(filter)?)
    }
}

fn resolve_mount(path: &Path) -> Result<ResolvedMount, AppError> {
    let fail = |e: &dyn std::fmt::Display| AppError::new(format!("{}: {e}", path.display()));
    let canonical = dunce::canonicalize(path).map_err(|e| fail(&e))?;
    Ok(ResolvedMount {
        mount: dclean_core::mount_point(&canonical).display().to_string(),
        canonical,
    })
}

fn statvfs_mount(resolved: &ResolvedMount, original: &Path) -> Result<DiskUsage, AppError> {
    let vfs = fs4::statvfs(&resolved.canonical)
        .map_err(|e| AppError::new(format!("{}: {e}", original.display())))?;
    Ok(DiskUsage {
        total_bytes: vfs.total_space(),
        used_bytes: vfs.total_space().saturating_sub(vfs.free_space()),
        free_bytes: vfs.available_space(),
        mount: resolved.mount.clone(),
        local_snapshots: dclean_core::local_snapshots(&resolved.canonical),
    })
}

/// The mount point of the volume of `path` and its free bytes, without the local snapshots of
/// [`disk_usage_of`], for a measure before and after a clean.
pub(crate) fn free_bytes_of(path: &Path) -> Result<(String, u64), AppError> {
    let resolved = resolve_mount(path)?;
    let (_, free) = space_of(&resolved.canonical)
        .map_err(|e| AppError::new(format!("{}: {e}", path.display())))?;
    Ok((resolved.mount, free))
}

/// The total bytes of the volume of `path`, and its free bytes: the space that the user can
/// write, from statvfs or GetDiskFreeSpaceEx.
pub(crate) fn space_of(path: &Path) -> std::io::Result<(u64, u64)> {
    let vfs = fs4::statvfs(path)?;
    Ok((vfs.total_space(), vfs.available_space()))
}

/// Total, used, and free bytes of the volume of `path`, from statvfs or GetDiskFreeSpaceEx, and
/// its mount point.
pub fn disk_usage_of(path: &Path) -> Result<DiskUsage, AppError> {
    let resolved = resolve_mount(path)?;
    statvfs_mount(&resolved, path)
}

/// The totals of the last scan of `root`, for `scan_snapshots`.
fn snapshot_of<'a>(
    st: &State,
    rules: &[Rule],
    config: &Config,
    root: &'a Path,
    projects: history::Projects,
) -> history::Snapshot<'a> {
    let mut ecosystems = BTreeMap::new();
    let mut groups = BTreeMap::new();
    for c in &st.found {
        let ecosystem = rules
            .iter()
            .find(|r| r.id == c.rule_id)
            .map_or("", |r| r.ecosystem.as_str());
        *ecosystems.entry(ecosystem.to_owned()).or_default() += c.size;
        *groups
            .entry(c.project_group().key.display().to_string())
            .or_default() += c.size;
    }
    let summary = st.summary.as_ref();
    history::Snapshot {
        root,
        total_bytes: summary.map_or(0, |s| s.total_bytes),
        cleanable_bytes: summary.map_or(0, |s| s.cleanable_bytes),
        candidates: summary.map_or(0, |s| s.candidates),
        ecosystems,
        projects,
        groups,
        experiments: st.experiments.clone(),
        rules_hash: rules_hash(rules, config),
    }
}

/// A fingerprint of what decides the candidates of a scan: the enabled rules and the protected
/// and ignored folders. Two scans with the same fingerprint compare as equals.
fn rules_hash(rules: &[Rule], config: &Config) -> String {
    use sha2::{Digest, Sha256};
    let input = serde_json::to_vec(&(rules, &config.protected, &config.ignored))
        .expect("rules and folder lists serialize to JSON");
    Sha256::digest(input)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The summary of `tree`, with no candidate yet.
fn tree_summary(tree: &Tree, duration_ms: u64) -> ScanSummary {
    ScanSummary {
        total_bytes: tree.nodes[0].size,
        entries: tree.nodes.len() as u64,
        unreadable: tree.errors,
        unreadable_paths: tree.unreadable.clone(),
        cleanable_bytes: 0,
        candidates: 0,
        duration_ms,
    }
}

fn millis(d: Duration) -> u64 {
    u64::try_from(d.as_millis()).unwrap_or(u64::MAX)
}

/// By project folder: the cleanable bytes of its candidates, and the newest mtime of the
/// folder and of their markers, in Unix seconds (0 when unknown). For stale projects.
fn project_times(found: &[Found]) -> history::Projects {
    let mtime = |p: &Path| {
        std::fs::symlink_metadata(p)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs())
    };
    let mut projects: history::Projects = BTreeMap::new();
    for c in found {
        let (Some(marker), Some(project)) = (&c.marker, c.path.parent()) else {
            continue;
        };
        let entry = projects
            .entry(project.display().to_string())
            .or_insert((0, mtime(project)));
        entry.0 += c.size;
        entry.1 = entry.1.max(mtime(&project.join(marker)));
    }
    projects
}

/// Runs `command` of the file manager or the browser without input or output, and fails when it
/// cannot start or exits with an error.
fn run_opener(mut command: std::process::Command) -> Result<(), AppError> {
    let program = command.get_program().to_string_lossy().into_owned();
    let status = command
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map_err(|e| AppError::new(format!("cannot start {program}: {e}")))?;
    // explorer exits with 1 after it opens a window, so its status says nothing.
    if !status.success() && !cfg!(windows) {
        return Err(AppError::new(format!("{program} failed ({status})")));
    }
    Ok(())
}

fn view(c: &Found, rules: &[Rule]) -> Candidate {
    let rule = rules.iter().find(|r| r.id == c.rule_id);
    Candidate {
        path: c.path.display().to_string(),
        size: c.size,
        logical_bytes: c.logical_bytes,
        reclaimable_bytes: c.reclaimable_bytes,
        estimated: c.size_notes.iter().any(|n| n.is_estimate()),
        size_notes: c.size_notes.clone(),
        rule_id: c.rule_id.clone(),
        rule_name: rule.map(|r| r.name.clone()).unwrap_or_default(),
        ecosystem: rule.map(|r| r.ecosystem.clone()).unwrap_or_default(),
        safety: c.safety,
        marker: c.marker.clone(),
        clean_cmd: c.clean_cmd(rule),
        docs_url: rule.and_then(|r| r.docs_url.clone()),
        manual_cmd: rule.and_then(|r| r.manual_cmd.clone()),
        items: rule.map(|r| r.items.clone()).unwrap_or_default(),
        restore: rule.map(|r| r.restore.clone()).unwrap_or_default(),
        report_only: c.report_only,
        project: c
            .marker
            .as_ref()
            .and(c.path.parent())
            .map(|p| p.display().to_string()),
        group: c.project_group(),
        guard: c.guard.clone(),
    }
}

/// An app for a unit test, which reads no container engine.
#[cfg(test)]
pub(crate) fn test_app(config: Config, dir: PathBuf, emit: Emit) -> App {
    let app = App::new(config, dir, emit);
    app.lock().engine_clis = Some(EngineClis::default());
    app
}

/// The cache folders and the container engines, read at the same time, largest first. `clis`
/// `None` finds the container CLIs. The progress of `steps` counts the cache folders.
fn caches_of(
    rules: &[Rule],
    config: &Config,
    clis: Option<EngineClis>,
    steps: &Steps<'_>,
) -> Vec<Found> {
    let cancel = steps.cancel;
    let (mut caches, engines) = std::thread::scope(|s| {
        let engines = s.spawn(|| {
            engine_candidates(
                rules,
                config,
                &clis.unwrap_or_else(EngineClis::find),
                cancel,
            )
        });
        (
            cache_candidates(rules, config, steps),
            engines.join().unwrap(),
        )
    });
    caches.extend(engines);
    caches.sort_by_key(|c| std::cmp::Reverse(c.size));
    caches
}

/// Formats a time as RFC 3339 in UTC, for example "2026-12-07T10:00:00Z".
pub fn rfc3339(time: SystemTime) -> String {
    let secs = time.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (days, rest) = (secs / 86_400, secs % 86_400);
    // Days to a civil date: http://howardhinnant.github.io/date_algorithms.html#civil_from_days
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + u64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

/// The seconds from `time`, an RFC 3339 time in UTC as [`rfc3339`] writes it, to `now`; `None`
/// for another text or a time after `now`.
pub fn seconds_since(time: &str, now: SystemTime) -> Option<u64> {
    let (date, clock) = time.strip_suffix('Z')?.split_once('T')?;
    let numbers = |text: &str, sep| -> Option<[u64; 3]> {
        let parts: Vec<u64> = text
            .split(sep)
            .map(str::parse)
            .collect::<Result<_, _>>()
            .ok()?;
        parts.try_into().ok()
    };
    let [year, month, day] = numbers(date, '-')?;
    let [hour, minute, second] = numbers(clock, ':')?;
    if !(1970..=9999).contains(&year)
        || !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || second > 59
    {
        return None;
    }
    // A civil date to days: http://howardhinnant.github.io/date_algorithms.html#days_from_civil
    let year = year - u64::from(month <= 2);
    let (era, yoe) = (year / 400, year % 400);
    let doy = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let at = days * 86_400 + hour * 3600 + minute * 60 + second;
    now.duration_since(UNIX_EPOCH)
        .ok()?
        .as_secs()
        .checked_sub(at)
}

/// The mount table of a clean job from `read`, the read of [`Mounts::read`] when the job starts.
/// A failed read stops the job and is logged with its reason; it never gives an empty table.
pub(crate) fn job_mounts(read: Result<Mounts, dclean_core::Error>) -> Result<Mounts, AppError> {
    read.inspect_err(|e| eprintln!("dclean: no cleanup without the mount table: {e}"))
        .map_err(AppError::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use dclean_core::measure;
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn event_json_is_tagged() {
        let event = Event::ScanProgress(ScanProgress {
            phase: ScanPhase::Tree,
            elapsed_ms: 0,
            entries_per_sec: 0,
            entries: 1,
            bytes: 2,
            current: "/a".into(),
            unreadable: 0,
            candidates: 0,
            cleanable_bytes: 0,
            done: 0,
            total: 0,
        });
        let json = serde_json::to_value(&event).unwrap();
        assert_eq!(json["type"], "scan_progress");
        assert_eq!(json["data"]["entries"], 1);
    }

    #[cfg(unix)]
    #[test]
    fn reveal_accepts_only_an_existing_result_that_is_not_a_symlink() {
        let dir = std::env::temp_dir().join(format!("dclean-reveal-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("root")).unwrap();
        std::fs::write(dir.join("root/f"), "x").unwrap();
        std::fs::write(dir.join("root/gone"), "x").unwrap();
        std::fs::write(dir.join("outside"), "x").unwrap();
        std::os::unix::fs::symlink(dir.join("outside"), dir.join("root/link")).unwrap();
        let app = crate::test_app(Config::default(), dir.join("config"), Arc::new(|_| {}));
        let root = dunce::canonicalize(dir.join("root")).unwrap();
        app.scan(Some(root.display().to_string())).unwrap();
        std::fs::remove_file(root.join("gone")).unwrap();
        let at = |name: &str| app.reveal_command(&root.join(name).display().to_string());

        let file = at("f").unwrap();
        let args: Vec<_> = file
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        let error = |r: Result<std::process::Command, AppError>| r.unwrap_err().message;
        let missing = error(at("gone"));
        let link = error(at("link"));
        let outside = error(app.reveal_command(&dir.join("outside").display().to_string()));
        std::fs::remove_dir_all(&dir).unwrap();

        if cfg!(target_os = "macos") {
            assert_eq!(file.get_program(), "open");
            assert_eq!(
                args,
                ["-R".to_owned(), root.join("f").display().to_string()]
            );
        } else {
            assert_eq!(file.get_program(), "xdg-open");
            assert_eq!(args, [root.display().to_string()]);
        }
        assert!(missing.ends_with("no longer exists"), "{missing}");
        assert!(
            link.ends_with("is a symlink; dclean does not follow it"),
            "{link}"
        );
        assert!(outside.ends_with("is not in the last scan"), "{outside}");
    }

    #[test]
    fn rules_are_cached_until_reload() {
        let dir = std::env::temp_dir().join(format!("dclean-rules-cache-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("rules.d")).unwrap();
        let app = crate::test_app(Config::default(), dir.clone(), Arc::new(|_| {}));
        let has_extra = |app: &App| app.list_rules().unwrap().iter().any(|r| r.id == "extra");

        let before = has_extra(&app);
        std::fs::write(
            dir.join("rules.d/extra.toml"),
            "[[rule]]\nid = \"extra\"\nname = \"Extra\"\nsafety = \"safe\"\nmarkers = [\"x\"]\ndirs = [\"y\"]\n",
        )
        .unwrap();
        let cached = has_extra(&app);
        app.set_rule_enabled("node", false).unwrap();
        let reloaded = has_extra(&app);
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(
            !before && !cached,
            "the cache must hide a new rule file until a reload"
        );
        assert!(reloaded, "a reload must read the new rule file");
    }

    #[test]
    fn concurrent_config_changes_are_all_saved() {
        let dir = std::env::temp_dir().join(format!("dclean-config-race-{}", std::process::id()));
        let app = crate::test_app(Config::default(), dir.clone(), Arc::new(|_| {}));
        let ids: Vec<String> = app
            .list_rules()
            .unwrap()
            .into_iter()
            .map(|r| r.id)
            .collect();
        let paths: Vec<String> = (0..ids.len()).map(|i| format!("/excluded/{i}")).collect();

        std::thread::scope(|s| {
            s.spawn(|| {
                for p in &paths {
                    app.exclude_path(p, ExcludeKind::Ignore).unwrap();
                }
            });
            s.spawn(|| {
                for id in &ids {
                    app.set_rule_enabled(id, false).unwrap();
                }
            });
        });
        let saved = Config::load_from(&dir).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(paths.iter().all(|p| saved.ignored.contains(p)));
        assert!(ids.iter().all(|id| saved.rules.disabled.contains(id)));
    }

    #[test]
    fn caches_are_measured_once_per_scan() {
        let dir = dunce::canonicalize(std::env::temp_dir())
            .unwrap()
            .join(format!("dclean-caches-{}", std::process::id()));
        let cache = dir.join("cache");
        std::fs::create_dir_all(&cache).unwrap();
        std::fs::create_dir_all(dir.join("config/rules.d")).unwrap();
        std::fs::write(cache.join("a"), vec![1u8; 4096]).unwrap();
        std::fs::write(
            dir.join("config/rules.d/tmp.toml"),
            format!(
                "[[rule]]\nid = \"tmp-cache\"\nname = \"Tmp\"\nsafety = \"safe\"\npaths = [\"{}\"]\n",
                cache.display()
            ),
        )
        .unwrap();
        // Keeps the real caches in the home folder out of the test.
        let config = Config {
            protected: vec!["~".into()],
            ..Config::default()
        };
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        let emit: Emit = Arc::new(move |e: Event| {
            if let Event::ScanEnded(_) = e {
                tx.lock().unwrap().send(()).unwrap();
            }
        });
        let app = crate::test_app(config, dir.join("config"), emit);
        let size = |app: &App| {
            app.list_caches()
                .unwrap()
                .iter()
                .find(|c| c.rule_id == "tmp-cache")
                .unwrap()
                .size
        };

        let first = size(&app);
        std::fs::write(cache.join("b"), vec![1u8; 4 * 4096]).unwrap();
        let cached = size(&app);
        app.start_scan(Some(cache.display().to_string())).unwrap();
        rx.recv_timeout(Duration::from_secs(10)).unwrap();
        let after_scan = size(&app);
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!(first, cached, "a second call must not measure again");
        assert!(
            after_scan > first,
            "a scan must make the next call measure again"
        );
    }

    #[test]
    fn measure_selection_counts_overlap_once_and_reclaims_split_hard_links() {
        let dir = dunce::canonicalize(std::env::temp_dir())
            .unwrap()
            .join(format!("dclean-selection-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (cache, sub, other) = (dir.join("cache"), dir.join("cache/sub"), dir.join("other"));
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::create_dir_all(&other).unwrap();
        std::fs::create_dir_all(dir.join("config/rules.d")).unwrap();
        std::fs::write(sub.join("f"), vec![1u8; 64 * 1024]).unwrap();
        std::fs::write(cache.join("x"), vec![1u8; 64 * 1024]).unwrap();
        std::fs::hard_link(cache.join("x"), other.join("y")).unwrap();
        std::fs::write(
            dir.join("config/rules.d/tmp.toml"),
            format!(
                "[[rule]]\nid = \"tmp-cache\"\nname = \"Tmp\"\nsafety = \"safe\"\npaths = [\"{}\", \"{}\"]\n\n[[rule]]\nid = \"tmp-sub\"\nname = \"Sub\"\nsafety = \"safe\"\npaths = [\"{}\"]\n",
                cache.display(),
                other.display(),
                sub.display()
            ),
        )
        .unwrap();
        let config = Config {
            protected: vec!["~".into()],
            ..Config::default()
        };
        let app = crate::test_app(config, dir.join("config"), Arc::new(|_| {}));
        // The built-in system rules also find caches of the host, such as /var/cache/apt on Linux.
        let mine = app.list_caches().unwrap();
        assert_eq!(
            mine.iter()
                .filter(|c| c.rule_id.starts_with("tmp-"))
                .count(),
            3
        );
        let select = |paths: &[&Path]| {
            app.measure_selection(
                &paths
                    .iter()
                    .map(|p| p.display().to_string())
                    .collect::<Vec<_>>(),
            )
        };

        let nested = select(&[&cache, &sub, &cache]).unwrap();
        let alone = measure(&cache);
        let split = select(&[&cache, &other]).unwrap();
        let refused = select(&[&cache, &dir.join("config")]);
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!(nested.count, 2);
        assert_eq!(nested.size, alone.disk_bytes, "the nested path counts once");
        assert_eq!(nested.logical_bytes, 2 * 64 * 1024);
        assert!(nested.reclaimable_bytes < nested.size, "{nested:?}");
        assert!(
            nested
                .size_notes
                .contains(&dclean_core::SizeNote::HardLinks)
        );
        assert_eq!(split.logical_bytes, 2 * 64 * 1024, "the link counts once");
        assert_eq!(split.reclaimable_bytes, split.size, "{split:?}");
        assert!(!split.size_notes.contains(&dclean_core::SizeNote::HardLinks));
        assert_eq!(
            split.estimated,
            split.size_notes.iter().any(|n| n.is_estimate())
        );
        assert!(refused.unwrap_err().message.contains("not a candidate"));
    }

    #[test]
    fn a_candidate_added_by_path_is_cleaned_with_history() {
        let dir = std::env::temp_dir().join(format!("dclean-add-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("web/node_modules/dep")).unwrap();
        std::fs::write(dir.join("web/package.json"), "{}").unwrap();
        let app = crate::test_app(Config::default(), dir.join("config"), Arc::new(|_| {}));

        let refused = app.add_candidate(&dir.join("web").display().to_string());
        let added = app
            .add_candidate(&dir.join("web/node_modules").display().to_string())
            .unwrap();
        let listed = app.list_candidates().unwrap();
        let results = app.clean(std::slice::from_ref(&added.path), Method::Delete);
        let history = app.history(&HistoryFilter::default()).unwrap();
        let gone = !dir.join("web/node_modules").exists();
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(refused.is_err(), "a project folder is not an artifact");
        assert!(added.project.as_deref().unwrap().ends_with("web"));
        assert_eq!(listed.len(), 1);
        assert!(results[0].ok && gone);
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].method, HistoryMethod::Delete);
    }

    #[test]
    fn rfc3339_formats_utc() {
        assert_eq!(rfc3339(UNIX_EPOCH), "1970-01-01T00:00:00Z");
        let t = UNIX_EPOCH + Duration::from_secs(1_709_210_096); // a leap day
        assert_eq!(rfc3339(t), "2024-02-29T12:34:56Z");
    }

    #[test]
    fn seconds_since_reads_the_time_that_rfc3339_writes() {
        let now = UNIX_EPOCH + Duration::from_secs(1_796_637_600);
        let earlier = now - Duration::from_secs(3 * 3600 + 7);

        assert_eq!(seconds_since(&rfc3339(earlier), now), Some(3 * 3600 + 7));
        assert_eq!(
            seconds_since(&rfc3339(now + Duration::from_secs(60)), now),
            None
        );
        assert_eq!(seconds_since("2026-12-07 10:00:00", now), None);
        assert_eq!(seconds_since("2026-12-07T10:00:60Z", now), None);
        assert_eq!(
            seconds_since("2026-12-07T18446744073709551615:00:00Z", now),
            None
        );
        assert_eq!(seconds_since("2026-12-07T10:60:00Z", now), None);
        assert_eq!(seconds_since("2026-12-07T24:00:00Z", now), None);
    }

    #[test]
    fn disk_usage_of_reads_the_volume_of_a_path() {
        let usage = disk_usage_of(&std::env::temp_dir()).unwrap();
        let missing = disk_usage_of(Path::new("/no/such/dclean/path"));

        assert!(usage.total_bytes > 0);
        assert!(usage.used_bytes + usage.free_bytes <= usage.total_bytes);
        assert!(Path::new(&usage.mount).is_absolute());
        assert!(missing.is_err());
    }

    #[test]
    fn disk_usage_reports_snapshot_state() {
        let dir = dunce::canonicalize(std::env::temp_dir()).unwrap();
        let usage = disk_usage_of(&dir).unwrap();
        assert_eq!(usage.local_snapshots, dclean_core::local_snapshots(&dir));
        let json = serde_json::to_value(&usage).unwrap();
        assert!(json.get("local_snapshots").is_some(), "{json}");
    }

    #[test]
    fn disk_usage_fails_after_the_folder_is_deleted_and_works_again_when_it_returns() {
        let dir = std::env::temp_dir().join(format!("dclean-mount-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let target = dir.join("vol");
        std::fs::create_dir_all(&target).unwrap();
        let app = crate::test_app(Config::default(), dir.join("config"), Arc::new(|_| {}));
        let path_str = target.display().to_string();

        let first = app.disk_usage(Some(&path_str)).unwrap();
        let second = app.disk_usage(Some(&path_str)).unwrap();
        std::fs::remove_dir_all(&target).unwrap();
        let gone = app.disk_usage(Some(&path_str));
        std::fs::create_dir_all(&target).unwrap();
        let back = app.disk_usage(Some(&path_str));
        let missing = app.disk_usage(Some("/no/such/dclean/mount/path"));
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(first.total_bytes > 0);
        assert_eq!(second.mount, first.mount);
        assert_eq!(second.total_bytes, first.total_bytes);
        assert!(gone.is_err());
        assert_eq!(back.unwrap().mount, first.mount);
        assert!(missing.is_err());
    }

    #[test]
    fn scan_lists_candidates_children_and_refuses_other_paths() {
        let dir = std::env::temp_dir().join(format!("dclean-app-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("web/node_modules/dep")).unwrap();
        std::fs::write(dir.join("web/package.json"), "{}").unwrap();
        std::fs::write(dir.join("web/node_modules/dep/a.js"), vec![1u8; 8192]).unwrap();

        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        let emit: Emit = Arc::new(move |e: Event| {
            if let Event::ScanEnded(state) = e {
                tx.lock().unwrap().send(state).unwrap();
            }
        });
        let app = crate::test_app(no_home(), dir.join("config"), emit);
        app.start_scan(Some(dir.display().to_string())).unwrap();
        let state = rx.recv_timeout(Duration::from_secs(10)).unwrap();

        let candidates = app.list_candidates().unwrap();
        let children = app.list_children(0).unwrap();
        let web = children.iter().find(|e| e.name == "web").unwrap();
        let crumbs = app.node_path(web.node).unwrap();
        let refused = app.clean(&[dir.join("web").display().to_string()], Method::Delete);
        app.exclude_path(&candidates[0].path, ExcludeKind::Ignore)
            .unwrap();
        let after_exclude = app.list_candidates().unwrap();
        app.set_rule_enabled("node", false).unwrap();
        let node_off = app.list_rules().unwrap();
        let unknown = app.set_rule_enabled("no-such-rule", false);
        app.set_rule_enabled("node", true).unwrap();
        let node_on = app.list_rules().unwrap();
        let kept = dir.join("web/node_modules").exists();
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(!state.scanning && state.error.is_none());
        assert_eq!(state.summary.unwrap().candidates, 1);
        assert_eq!(candidates[0].rule_id, "node");
        assert_eq!(candidates[0].marker.as_deref(), Some("package.json"));
        assert!(candidates[0].project.as_deref().unwrap().ends_with("web"));
        assert_eq!(web.cleanable_bytes, candidates[0].size);
        assert_eq!(crumbs.len(), 2);
        assert!(!refused[0].ok && kept);
        assert!(after_exclude.is_empty());
        let node_enabled = |rules: &[RuleView]| rules.iter().any(|r| r.id == "node" && r.enabled);
        assert!(!node_enabled(&node_off) && node_enabled(&node_on));
        assert!(unknown.is_err());
    }

    #[test]
    fn finish_command_updates_remaining_size_shrinks_tree_and_forgets_when_empty() {
        let dir = std::env::temp_dir().join(format!("dclean-finish-cmd-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("config/rules.d")).unwrap();
        std::fs::create_dir_all(dir.join("proj/art")).unwrap();
        std::fs::write(dir.join("proj/mark"), "").unwrap();
        std::fs::write(dir.join("proj/art/big"), vec![1u8; 64 * 1024]).unwrap();
        std::fs::write(dir.join("proj/art/small"), vec![2u8; 4 * 1024]).unwrap();
        // First command deletes only `big`, leaving `art` and `small` on disk.
        std::fs::write(
            dir.join("config/rules.d/partial.toml"),
            "[[rule]]\nid = \"partial\"\nname = \"Partial\"\nsafety = \"safe\"\n\
             markers = [\"mark\"]\ndirs = [\"art\"]\nclean_cmd = \"rm -f art/big\"\n",
        )
        .unwrap();

        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        let emit: Emit = Arc::new(move |e: Event| {
            if let Event::StateUpdated(state) = e {
                let _ = tx.lock().unwrap().send(state);
            }
        });
        let app = crate::test_app(Config::default(), dir.join("config"), emit);
        let initial = app
            .scan(Some(dir.join("proj").display().to_string()))
            .unwrap();
        let initial_summary = initial.summary.unwrap();
        let art_path = dunce::canonicalize(dir.join("proj/art")).unwrap();
        let initial_art = app.list_candidates().unwrap()[0].size;
        let initial_proj_size = app
            .entry_at(
                &dunce::canonicalize(dir.join("proj"))
                    .unwrap()
                    .display()
                    .to_string(),
            )
            .unwrap()
            .size;

        app.run_clean_command(&art_path.display().to_string())
            .unwrap();

        let after_partial_event = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        let after_partial_candidates = app.list_candidates().unwrap();
        let expected_left = measure(&art_path).disk_bytes;
        let expected_freed = initial_art - expected_left;
        let after_partial_proj_size = app
            .entry_at(
                &dunce::canonicalize(dir.join("proj"))
                    .unwrap()
                    .display()
                    .to_string(),
            )
            .unwrap()
            .size;

        assert!(expected_left > 0 && expected_freed > 0);
        assert_eq!(after_partial_candidates.len(), 1);
        assert_eq!(after_partial_candidates[0].size, expected_left);
        assert_eq!(
            after_partial_event
                .summary
                .as_ref()
                .unwrap()
                .cleanable_bytes,
            expected_left
        );
        assert_eq!(
            after_partial_proj_size,
            initial_proj_size - expected_freed,
            "parent node size must shrink by freed bytes"
        );
        assert_eq!(
            after_partial_event.summary.as_ref().unwrap().total_bytes,
            initial_summary.total_bytes - expected_freed
        );

        // Now remove `art` completely via a clean command and verify it is forgotten.
        std::fs::write(
            dir.join("config/rules.d/partial.toml"),
            "[[rule]]\nid = \"partial\"\nname = \"Partial\"\nsafety = \"safe\"\n\
             markers = [\"mark\"]\ndirs = [\"art\"]\nclean_cmd = \"rm -rf art\"\n",
        )
        .unwrap();
        // Reload rule book by toggling an unrelated rule off/on isn't needed if we re-scan or
        // directly clear `rules` via set_rule_enabled; use a fresh rule file with scan.
        let app2 = crate::test_app(Config::default(), dir.join("config"), Arc::new(|_| {}));
        app2.scan(Some(dir.join("proj").display().to_string()))
            .unwrap();
        app2.run_clean_command(&art_path.display().to_string())
            .unwrap();
        let after_empty_candidates = app2.list_candidates().unwrap();
        let after_empty_summary = app2.get_state().summary.unwrap();
        let db = rusqlite::Connection::open(dir.join("config/history.db")).unwrap();
        let spaces: Vec<(String, String)> = db
            .prepare(
                "SELECT e.path, e.method FROM clean_space s JOIN events e ON e.id = s.run_id
                 ORDER BY s.run_id",
            )
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        drop(db);

        std::fs::remove_dir_all(&dir).unwrap();

        let art = art_path.display().to_string();
        assert_eq!(
            spaces,
            [(art.clone(), "command".into()), (art, "command".into())],
            "each clean command records the free space of its volume"
        );

        assert!(after_empty_candidates.is_empty());
        assert_eq!(after_empty_summary.cleanable_bytes, 0);
        assert_eq!(after_empty_summary.candidates, 0);
    }

    /// A scanned folder `web` with a `node_modules` candidate, and the app on it.
    fn gone_fixture(name: &str) -> (PathBuf, App) {
        let dir = std::env::temp_dir().join(format!("dclean-gone-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("web/node_modules/dep")).unwrap();
        std::fs::write(dir.join("web/package.json"), "{}").unwrap();
        std::fs::write(dir.join("web/node_modules/dep/a.js"), vec![1u8; 32 * 1024]).unwrap();
        let app = App::new(Config::default(), dir.join("config"), Arc::new(|_| {}));
        app.scan(Some(dir.display().to_string())).unwrap();
        (dir, app)
    }

    #[test]
    fn children_carry_files_and_newest_mtime() {
        let dir = std::env::temp_dir().join(format!("dclean-age-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("a/b")).unwrap();
        let at = |path: &str, secs: u64| {
            std::fs::write(dir.join(path), b"x").unwrap();
            let file = std::fs::File::open(dir.join(path)).unwrap();
            file.set_modified(UNIX_EPOCH + Duration::from_secs(secs))
                .unwrap();
        };
        at("a/x", 1_000_000);
        at("a/b/y", 2_000_000);
        at("f", 3_000_000);
        // An mtime of 0 is unknown, so it gives no newest write.
        at("z", 0);
        for folder in ["a/b", "a"] {
            std::fs::File::open(dir.join(folder))
                .unwrap()
                .set_modified(UNIX_EPOCH + Duration::from_secs(500))
                .unwrap();
        }
        let app = App::new(Config::default(), dir.join("config"), Arc::new(|_| {}));
        app.scan(Some(dir.display().to_string())).unwrap();
        let children = app.list_children(0).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();

        let child = |name: &str| children.iter().find(|e| e.name == name).unwrap();
        assert_eq!(
            (child("a").files, child("a").newest_mtime),
            (2, Some(2_000_000))
        );
        assert_eq!(
            (child("f").files, child("f").newest_mtime),
            (1, Some(3_000_000))
        );
        assert_eq!((child("z").files, child("z").newest_mtime), (1, None));
    }

    /// The names of the children of the folder `web` in the last scan.
    fn web_children(app: &App) -> Vec<String> {
        let web = app
            .list_children(0)
            .unwrap()
            .into_iter()
            .find(|e| e.name == "web")
            .unwrap();
        app.list_children(web.node)
            .unwrap()
            .into_iter()
            .map(|e| e.name)
            .collect()
    }

    #[test]
    fn list_children_gone_keeps_a_folder_that_a_clean_command_leaves_and_hides_a_removed_one() {
        let dir = std::env::temp_dir().join(format!("dclean-gone-cmd-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("config/rules.d")).unwrap();
        std::fs::create_dir_all(dir.join("proj/art")).unwrap();
        std::fs::create_dir_all(dir.join("proj/out")).unwrap();
        std::fs::write(dir.join("proj/mark"), "").unwrap();
        std::fs::write(dir.join("proj/art/big"), vec![1u8; 64 * 1024]).unwrap();
        std::fs::write(dir.join("proj/art/small"), vec![2u8; 4 * 1024]).unwrap();
        std::fs::write(dir.join("proj/out/big"), vec![3u8; 64 * 1024]).unwrap();
        std::fs::write(
            dir.join("config/rules.d/cmd.toml"),
            "[[rule]]\nid = \"partial\"\nname = \"Partial\"\nsafety = \"safe\"\n\
             markers = [\"mark\"]\ndirs = [\"art\"]\nclean_cmd = \"rm -f art/big\"\n\
             [[rule]]\nid = \"full\"\nname = \"Full\"\nsafety = \"safe\"\n\
             markers = [\"mark\"]\ndirs = [\"out\"]\nclean_cmd = \"rm -rf out\"\n",
        )
        .unwrap();
        let app = App::new(Config::default(), dir.join("config"), Arc::new(|_| {}));
        app.scan(Some(dir.join("proj").display().to_string()))
            .unwrap();
        let proj = dunce::canonicalize(dir.join("proj")).unwrap();
        let children = || -> Vec<String> {
            app.list_children(0)
                .unwrap()
                .into_iter()
                .map(|e| e.name)
                .collect()
        };

        app.run_clean_command(&proj.join("art").display().to_string())
            .unwrap();
        let after_partial = children();
        app.run_clean_command(&proj.join("out").display().to_string())
            .unwrap();
        let after_full = children();
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(
            after_partial.contains(&"art".to_string()),
            "{after_partial:?}"
        );
        assert!(
            after_partial.contains(&"out".to_string()),
            "{after_partial:?}"
        );
        assert!(after_full.contains(&"art".to_string()), "{after_full:?}");
        assert!(!after_full.contains(&"out".to_string()), "{after_full:?}");
    }

    #[test]
    fn list_children_gone_keeps_a_folder_after_a_failed_clean() {
        let (dir, app) = gone_fixture("failed");
        let cand = app.list_candidates().unwrap().pop().unwrap();
        // A new folder at the same path has another inode, so the clean refuses it.
        std::fs::rename(dir.join("web/node_modules"), dir.join("moved")).unwrap();
        std::fs::create_dir_all(dir.join("web/node_modules")).unwrap();

        let results = app.clean(std::slice::from_ref(&cand.path), Method::Delete);
        let children = web_children(&app);
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(!results[0].ok);
        assert!(
            children.contains(&"node_modules".to_string()),
            "{children:?}"
        );
    }

    #[test]
    fn mount_table_read_failure_refuses_every_path_and_cleans_nothing() {
        let (dir, app) = gone_fixture("mounts");
        let cand = app.list_candidates().unwrap().pop().unwrap();
        let failed = job_mounts(Err(dclean_core::Error::Other(
            "cannot read the mount table: test".into(),
        )));

        let results = [Method::Trash, Method::Delete]
            .map(|method| app.clean_one(&cand.path, method, &failed, None));
        let kept = dir.join("web/node_modules/dep/a.js").exists();
        std::fs::remove_dir_all(&dir).unwrap();

        for r in &results {
            assert!(!r.ok && r.freed_bytes == 0, "{r:?}");
            assert_eq!(
                r.error.as_deref(),
                Some("cannot read the mount table: test")
            );
        }
        assert!(kept);
    }

    #[test]
    fn list_children_gone_shows_the_folder_again_after_a_rescan() {
        let (dir, app) = gone_fixture("rescan");
        let cand = app.list_candidates().unwrap().pop().unwrap();
        assert!(app.clean(std::slice::from_ref(&cand.path), Method::Delete)[0].ok);
        let after_clean = web_children(&app);
        std::fs::create_dir_all(dir.join("web/node_modules/dep")).unwrap();
        std::fs::write(dir.join("web/node_modules/dep/a.js"), vec![1u8; 32 * 1024]).unwrap();

        app.scan(Some(dir.display().to_string())).unwrap();
        let after_rescan = web_children(&app);
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(
            !after_clean.contains(&"node_modules".to_string()),
            "{after_clean:?}"
        );
        assert!(
            after_rescan.contains(&"node_modules".to_string()),
            "{after_rescan:?}"
        );
    }

    #[test]
    fn list_children_gone_shows_the_folder_of_an_export_opened_after_a_clean() {
        let (dir, app) = gone_fixture("export");
        let export = app.export_scan(None).unwrap().unwrap();
        let cand = app.list_candidates().unwrap().pop().unwrap();
        assert!(app.clean(std::slice::from_ref(&cand.path), Method::Delete)[0].ok);

        app.open_scan_export(&export).unwrap();
        let children = web_children(&app);
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(
            children.contains(&"node_modules".to_string()),
            "{children:?}"
        );
    }

    #[test]
    fn clean_refuses_a_path_with_the_replacement_character() {
        let dir = std::env::temp_dir().join(format!("dclean-fffd-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let web = dir.join("web\u{FFFD}");
        std::fs::create_dir_all(web.join("node_modules/dep")).unwrap();
        std::fs::write(web.join("package.json"), "{}").unwrap();
        std::fs::write(web.join("node_modules/dep/a.js"), vec![1u8; 32 * 1024]).unwrap();
        let app = crate::test_app(Config::default(), dir.join("config"), Arc::new(|_| {}));
        app.scan(Some(dir.display().to_string())).unwrap();
        let cand = app.list_candidates().unwrap().pop().unwrap();

        let results = app.clean(std::slice::from_ref(&cand.path), Method::Delete);
        let kept = web.join("node_modules/dep/a.js").exists();
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(!results[0].ok);
        let error = results[0].error.as_deref().unwrap();
        assert!(error.contains("U+FFFD"), "{error}");
        assert!(kept);
    }

    #[test]
    fn clean_one_shrinks_parent_tree_nodes_and_emits_state_update() {
        let dir = std::env::temp_dir().join(format!("dclean-tree-shrink-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("web/node_modules/dep")).unwrap();
        std::fs::write(dir.join("web/package.json"), "{}").unwrap();
        std::fs::write(dir.join("web/node_modules/dep/a.js"), vec![1u8; 32 * 1024]).unwrap();

        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        let emit: Emit = Arc::new(move |e: Event| {
            if let Event::StateUpdated(state) = e {
                let _ = tx.lock().unwrap().send(state);
            }
        });
        let app = crate::test_app(Config::default(), dir.join("config"), emit);
        let scanned = app.scan(Some(dir.display().to_string())).unwrap();
        let root_before = scanned.summary.as_ref().unwrap().total_bytes;
        let web_before = app
            .list_children(0)
            .unwrap()
            .into_iter()
            .find(|e| e.name == "web")
            .unwrap();
        let cand = app.list_candidates().unwrap().pop().unwrap();

        let results = app.clean(std::slice::from_ref(&cand.path), Method::Delete);
        let updated = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        let web_after = app
            .list_children(0)
            .unwrap()
            .into_iter()
            .find(|e| e.name == "web")
            .unwrap();
        let web_children = app.list_children(web_after.node).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(
            web_children.iter().all(|e| e.name != "node_modules"),
            "a removed folder leaves the tree"
        );

        assert!(results[0].ok);
        assert_eq!(results[0].freed_bytes, cand.size);
        assert_eq!(web_after.size, web_before.size - cand.size);
        assert_eq!(web_after.cleanable_bytes, 0);
        let summary = updated.summary.unwrap();
        assert_eq!(summary.total_bytes, root_before - cand.size);
        assert_eq!(summary.cleanable_bytes, 0);
        assert_eq!(summary.candidates, 0);
    }

    #[test]
    fn exclude_path_and_toggle_rule_update_summary_and_emit_state_update() {
        let dir = std::env::temp_dir().join(format!("dclean-exclude-state-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("a/node_modules/dep")).unwrap();
        std::fs::write(dir.join("a/package.json"), "{}").unwrap();
        std::fs::write(dir.join("a/node_modules/dep/a.js"), vec![1u8; 16 * 1024]).unwrap();
        std::fs::create_dir_all(dir.join("b/node_modules/dep")).unwrap();
        std::fs::write(dir.join("b/package.json"), "{}").unwrap();
        std::fs::write(dir.join("b/node_modules/dep/b.js"), vec![2u8; 32 * 1024]).unwrap();

        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        let emit: Emit = Arc::new(move |e: Event| {
            if let Event::StateUpdated(state) = e {
                let _ = tx.lock().unwrap().send(state);
            }
        });
        let app = crate::test_app(Config::default(), dir.join("config"), emit);
        let initial = app.scan(Some(dir.display().to_string())).unwrap();
        let initial_summary = initial.summary.unwrap();
        assert_eq!(initial_summary.candidates, 2);

        let candidates = app.list_candidates().unwrap();
        let first = &candidates[0];
        let second = &candidates[1];

        app.exclude_path(&first.path, ExcludeKind::Ignore).unwrap();
        let after_exclude = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(after_exclude.summary.as_ref().unwrap().candidates, 1);
        assert_eq!(
            after_exclude.summary.as_ref().unwrap().cleanable_bytes,
            second.size
        );

        app.set_rule_enabled("node", false).unwrap();
        let after_rule = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!(after_rule.summary.as_ref().unwrap().candidates, 0);
        assert_eq!(after_rule.summary.as_ref().unwrap().cleanable_bytes, 0);
    }

    /// A temp folder with the project `projects/web` and its `node_modules`, and an app that
    /// sends every event to the returned receiver.
    fn stream_setup(name: &str) -> (PathBuf, App, mpsc::Receiver<Event>) {
        let dir = dunce::canonicalize(std::env::temp_dir())
            .unwrap()
            .join(format!("dclean-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("projects/web/node_modules/dep")).unwrap();
        std::fs::create_dir_all(dir.join("config")).unwrap();
        std::fs::write(dir.join("projects/web/package.json"), "{}").unwrap();
        std::fs::write(
            dir.join("projects/web/node_modules/dep/a.js"),
            vec![1u8; 8192],
        )
        .unwrap();
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        let emit: Emit = Arc::new(move |e: Event| {
            let _ = tx.lock().unwrap().send(e);
        });
        let app = crate::test_app(no_home(), dir.join("config"), emit);
        (dir, app, rx)
    }

    /// Keeps the real caches in the home folder out of the caches phase of a scan.
    fn no_home() -> Config {
        Config {
            protected: vec!["~".into()],
            ..Config::default()
        }
    }

    /// The events until the first `ScanEnded`, which is the last one.
    fn events_until_ended(rx: &mpsc::Receiver<Event>) -> Vec<Event> {
        let mut events = Vec::new();
        while !matches!(events.last(), Some(Event::ScanEnded(_))) {
            events.push(rx.recv_timeout(Duration::from_secs(10)).unwrap());
        }
        events
    }

    fn ended(events: &[Event]) -> &AppState {
        match events.last() {
            Some(Event::ScanEnded(state)) => state,
            other => panic!("not an end: {other:?}"),
        }
    }

    fn previews(events: &[Event]) -> Vec<&Candidate> {
        events
            .iter()
            .filter_map(|e| match e {
                Event::ScanFound(c) => Some(&**c),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn scan_stream_emits_found_before_ended_finished() {
        let (dir, app, rx) = stream_setup("stream-finished");
        app.start_scan(Some(dir.join("projects").display().to_string()))
            .unwrap();
        let events = events_until_ended(&rx);
        let candidates = app.list_candidates().unwrap();
        std::fs::remove_dir_all(&dir).unwrap();

        let found = previews(&events);
        assert_eq!(found.len(), 1);
        assert!(found[0].path.ends_with("web/node_modules"));
        assert_eq!(found[0].marker.as_deref(), Some("package.json"));
        let state = ended(&events);
        assert_eq!(state.outcome, Some(ScanOutcome::Finished));
        assert!(!state.scanning && state.error.is_none());
        assert_eq!(state.summary.as_ref().unwrap().candidates, 1);
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].path, found[0].path);
        let ends = events
            .iter()
            .filter(|e| matches!(e, Event::ScanEnded(_)))
            .count();
        assert_eq!(ends, 1);
    }

    #[test]
    fn scan_stream_cancel_ends_with_cancelled_and_no_candidates() {
        let (dir, _, _) = stream_setup("stream-cancel");
        std::fs::create_dir_all(dir.join("projects/api/node_modules")).unwrap();
        std::fs::write(dir.join("projects/api/package.json"), "{}").unwrap();
        // The first preview cancels the scan, from inside the scan.
        let cancel: Arc<std::sync::OnceLock<Arc<AtomicBool>>> = Arc::default();
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        let on_event = Arc::clone(&cancel);
        let emit: Emit = Arc::new(move |e: Event| {
            if let (Event::ScanFound(_), Some(c)) = (&e, on_event.get()) {
                c.store(true, Ordering::Relaxed);
            }
            let _ = tx.lock().unwrap().send(e);
        });
        let app = crate::test_app(Config::default(), dir.join("config"), emit);
        let job = app
            .prepare_scan(Some(dir.join("projects").display().to_string()))
            .unwrap();
        cancel.set(Arc::clone(&job.cancel)).unwrap();
        let returned = app.run_scan(job);
        let events = events_until_ended(&rx);
        let after = app.list_candidates().unwrap();
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(!previews(&events).is_empty());
        let state = ended(&events);
        assert_eq!(state.outcome, Some(ScanOutcome::Cancelled));
        assert!(state.summary.is_none() && state.error.is_none() && !state.scanning);
        assert!(after.is_empty(), "{after:?}");
        assert_eq!(&returned, state);
    }

    #[test]
    fn scan_stream_failed_root_ends_with_failed() {
        let (dir, app, rx) = stream_setup("stream-failed");
        let job = app
            .prepare_scan(Some(dir.join("projects").display().to_string()))
            .unwrap();
        std::fs::remove_dir_all(dir.join("projects")).unwrap();
        app.run_scan(job);
        let events = events_until_ended(&rx);
        std::fs::remove_dir_all(&dir).unwrap();

        let state = ended(&events);
        assert_eq!(state.outcome, Some(ScanOutcome::Failed));
        assert!(state.error.is_some() && !state.scanning);
        assert!(previews(&events).is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn scan_stream_unreadable_folder_is_reported_with_partial_findings() {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let (dir, app, rx) = stream_setup("stream-unreadable");
        let closed = dir.join("projects/closed");
        std::fs::create_dir_all(&closed).unwrap();
        // Root reads every folder, so the denial below cannot happen.
        if std::fs::metadata(&dir).unwrap().uid() == 0 {
            std::fs::remove_dir_all(&dir).unwrap();
            return;
        }
        let mode = |bits| std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(bits));
        mode(0o000).unwrap();
        app.start_scan(Some(dir.join("projects").display().to_string()))
            .unwrap();
        let events = events_until_ended(&rx);
        mode(0o755).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();

        let last_progress = events
            .iter()
            .rev()
            .find_map(|e| match e {
                Event::ScanProgress(p) => Some(p),
                _ => None,
            })
            .unwrap();
        assert_eq!(last_progress.unreadable, 1);
        assert_eq!(last_progress.candidates, 1);
        assert!(last_progress.cleanable_bytes >= 8192);
        let state = ended(&events);
        assert_eq!(state.outcome, Some(ScanOutcome::Finished));
        let summary = state.summary.as_ref().unwrap();
        assert_eq!((summary.unreadable, summary.candidates), (1, 1));
    }

    #[test]
    fn scan_phase_progress_names_each_later_phase_in_order() {
        let (dir, _, rx) = stream_setup("phases");
        let (tx, slow_rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        // Each event takes 2 ms, so the elapsed time must grow between two events.
        let emit: Emit = Arc::new(move |e: Event| {
            std::thread::sleep(Duration::from_millis(2));
            let _ = tx.lock().unwrap().send(e);
        });
        drop(rx);
        let (app, rx) = (
            crate::test_app(no_home(), dir.join("config"), emit),
            slow_rx,
        );
        app.start_scan(Some(dir.join("projects").display().to_string()))
            .unwrap();
        let events = events_until_ended(&rx);
        std::fs::remove_dir_all(&dir).unwrap();

        let progress: Vec<&ScanProgress> = events
            .iter()
            .filter_map(|e| match e {
                Event::ScanProgress(p) => Some(p),
                _ => None,
            })
            .collect();
        let mut phases: Vec<ScanPhase> = progress.iter().map(|p| p.phase).collect();
        // A later phase also reports the items done inside it.
        phases.dedup();
        let later = &phases[phases.len() - 3..];
        assert_eq!(
            later,
            [ScanPhase::Matching, ScanPhase::Measuring, ScanPhase::Caches]
        );
        assert!(
            phases[..phases.len() - 3]
                .iter()
                .all(|p| *p == ScanPhase::Tree)
        );
        let last = progress.last().unwrap();
        assert!(last.entries >= 5, "{last:?}");
        assert!(last.entries_per_sec > 0, "{last:?}");
        assert!(
            progress
                .windows(2)
                .all(|w| w[0].elapsed_ms <= w[1].elapsed_ms)
        );
        let tree = progress
            .iter()
            .rfind(|p| p.phase == ScanPhase::Tree)
            .unwrap();
        assert!(last.elapsed_ms >= tree.elapsed_ms + 2, "{progress:?}");
        assert!(progress[0].elapsed_ms < last.elapsed_ms, "{progress:?}");
        let json = serde_json::to_value(Event::ScanProgress((*last).clone())).unwrap();
        assert_eq!(json["data"]["phase"], "caches");
    }

    #[test]
    fn scan_phase_cancel_after_the_tree_ends_cancelled() {
        let (dir, _, rx) = stream_setup("phase-cancel");
        drop(rx);
        let cancel: Arc<std::sync::OnceLock<Arc<AtomicBool>>> = Arc::default();
        let on_matching = Arc::clone(&cancel);
        // The emit runs under the state lock, so it sets the flag and does not call cancel_scan.
        let emit: Emit = Arc::new(move |e: Event| {
            if let Event::ScanProgress(p) = e
                && p.phase == ScanPhase::Matching
            {
                on_matching.get().unwrap().store(true, Ordering::Relaxed);
            }
        });
        let app = crate::test_app(no_home(), dir.join("config"), emit);
        let job = app
            .prepare_scan(Some(dir.join("projects").display().to_string()))
            .unwrap();
        cancel.set(Arc::clone(&job.cancel)).unwrap();
        let state = app.run_scan(job);
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!(state.outcome, Some(ScanOutcome::Cancelled));
        assert!(state.summary.is_none() && state.error.is_none());
    }

    /// An app whose only global cache rule `tmp-cache` names the folder `cache` of a new
    /// temporary folder, with a file of 4 KiB.
    fn cache_setup(name: &str) -> (PathBuf, PathBuf, App) {
        let dir = dunce::canonicalize(std::env::temp_dir())
            .unwrap()
            .join(format!("dclean-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cache = dir.join("cache");
        std::fs::create_dir_all(&cache).unwrap();
        std::fs::create_dir_all(dir.join("config/rules.d")).unwrap();
        std::fs::write(cache.join("a"), vec![1u8; 4096]).unwrap();
        std::fs::write(
            dir.join("config/rules.d/tmp.toml"),
            format!(
                "[[rule]]\nid = \"tmp-cache\"\nname = \"Tmp\"\nsafety = \"safe\"\npaths = [\"{}\"]\n",
                cache.display()
            ),
        )
        .unwrap();
        let app = crate::test_app(no_home(), dir.join("config"), Arc::new(|_| {}));
        (dir, cache, app)
    }

    fn has_tmp_cache(app: &App) -> bool {
        app.list_caches()
            .unwrap()
            .iter()
            .any(|c| c.rule_id == "tmp-cache")
    }

    #[test]
    fn scan_phase_caches_are_stored_for_list_caches() {
        let (dir, cache, app) = cache_setup("phase-caches-stored");
        app.scan(Some(dir.display().to_string())).unwrap();
        std::fs::remove_dir_all(&cache).unwrap();
        let listed = has_tmp_cache(&app);
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(listed, "list_caches must return the measure of the scan");
    }

    #[test]
    fn scan_phase_caches_measured_before_an_exclusion_are_not_stored() {
        let (dir, cache, app) = cache_setup("phase-caches-excluded");
        let job = app.prepare_scan(Some(dir.display().to_string())).unwrap();
        // The exclusion comes after the job took the config, as during a scan.
        app.exclude_path(&cache.display().to_string(), ExcludeKind::Protect)
            .unwrap();
        app.run_scan(job);
        let listed = has_tmp_cache(&app);
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(
            !listed,
            "a protected cache must not come back from the scan"
        );
    }

    #[test]
    fn scan_stream_superseded_scan_leaks_no_preview() {
        let (dir, app, rx) = stream_setup("stream-superseded");
        let root = Some(dir.join("projects").display().to_string());
        let old = app.prepare_scan(root.clone()).unwrap();
        let new = app.prepare_scan(root).unwrap();
        // The old scan runs to its end, as if it missed the cancel.
        old.cancel.store(false, Ordering::Relaxed);
        let old_state = app.run_scan(old);
        let leaked = app.list_candidates().unwrap();
        let old_events: Vec<Event> = rx.try_iter().collect();
        app.run_scan(new);
        let events = events_until_ended(&rx);
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(
            old_state.scanning,
            "the old scan returns the state of the new one"
        );
        assert!(leaked.is_empty(), "{leaked:?}");
        assert!(old_events.is_empty(), "{old_events:?}");
        assert_eq!(previews(&events).len(), 1);
        assert_eq!(ended(&events).outcome, Some(ScanOutcome::Finished));
    }

    /// A temp folder with a project and a global cache with a clean command, after
    /// `list_caches`. Returns the paths of the artifact and of the cache.
    fn guard_setup(name: &str) -> (PathBuf, App, String, String) {
        let (dir, app, _rx) = stream_setup(name);
        let cache = dir.join("cache");
        std::fs::create_dir_all(&cache).unwrap();
        std::fs::write(cache.join("a"), vec![1u8; 4096]).unwrap();
        std::fs::create_dir_all(dir.join("config/rules.d")).unwrap();
        std::fs::write(
            dir.join("config/rules.d/tmp.toml"),
            format!(
                "[[rule]]\nid = \"tmp-cache\"\nname = \"Tmp\"\nsafety = \"safe\"\npaths = [\"{}\"]\nclean_cmd = \"true\"\n",
                cache.display()
            ),
        )
        .unwrap();
        // Keeps the real caches in the home folder out of the test.
        app.lock().config.protected = vec!["~".into()];
        let cache = app
            .list_caches()
            .unwrap()
            .into_iter()
            .find(|c| c.rule_id == "tmp-cache")
            .unwrap()
            .path;
        let artifact = dir.join("projects/web/node_modules").display().to_string();
        (dir, app, artifact, cache)
    }

    /// Puts the preview of `artifact` in the running scan, as the scan hook does.
    fn add_preview(app: &App, artifact: &str) {
        let mut st = app.lock();
        let rules = st.enabled_rules(&app.0.dir).unwrap();
        let preview = candidate_at(Path::new(artifact), &rules, &Config::default()).unwrap();
        st.pending.push(preview);
    }

    fn job_error(app: &App, path: &str, action: JobAction) -> Option<String> {
        let job = app
            .start_jobs(vec![JobRequest {
                path: path.into(),
                action,
            }])
            .remove(0);
        job.error
    }

    #[test]
    fn scan_guard_refuses_jobs_and_clean_while_scanning() {
        let (dir, app, artifact, cache) = guard_setup("guard-refuse");
        let job = app
            .prepare_scan(Some(dir.join("projects").display().to_string()))
            .unwrap();
        add_preview(&app, &artifact);
        let listed = app.list_candidates().unwrap();
        let refusal = "a scan is running: wait for it to end";
        for path in [&artifact, &cache] {
            for action in [JobAction::Trash, JobAction::Delete, JobAction::Command] {
                assert_eq!(
                    job_error(&app, path, action).as_deref(),
                    Some(refusal),
                    "{path} {action:?}"
                );
            }
            let cleaned = app.clean(std::slice::from_ref(path), Method::Delete);
            assert_eq!(cleaned[0].error.as_deref(), Some(refusal));
            let command = app.run_clean_command(path).unwrap_err();
            assert_eq!(command.message, refusal);
        }
        let kept = Path::new(&artifact).exists() && Path::new(&cache).exists();
        app.run_scan(job);
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!(listed.len(), 1, "the preview is listed");
        assert!(kept, "nothing was removed");
    }

    #[test]
    fn scan_guard_accepts_the_revalidated_candidate_after_the_scan() {
        let (dir, app, artifact, cache) = guard_setup("guard-accept");
        let job = app
            .prepare_scan(Some(dir.join("projects").display().to_string()))
            .unwrap();
        add_preview(&app, &artifact);
        let refused = app.clean(std::slice::from_ref(&artifact), Method::Delete);
        let state = app.run_scan(job);
        let cleaned = app.clean(std::slice::from_ref(&artifact), Method::Delete);
        let command = app.run_clean_command(&cache);
        let gone = !Path::new(&artifact).exists();
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(!refused[0].ok);
        assert_eq!(state.outcome, Some(ScanOutcome::Finished));
        assert!(cleaned[0].ok, "{:?}", cleaned[0].error);
        assert!(gone);
        assert_eq!(command.unwrap().status, Some(0));
    }

    /// An app whose config lists `/pre` in `protected` and `/other` in `ignored`.
    fn exclusion_setup(name: &str) -> (PathBuf, App) {
        let dir = std::env::temp_dir().join(format!("dclean-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let config = Config {
            protected: vec!["/pre".into()],
            ignored: vec!["/other".into()],
            ..Config::default()
        };
        (dir.clone(), crate::test_app(config, dir, Arc::new(|_| {})))
    }

    /// The `protected` list in memory and in config.toml, which must agree.
    fn protected(app: &App, dir: &Path) -> Vec<String> {
        let saved = Config::load_from(dir).unwrap().protected;
        let live = app.get_config().config.protected;
        assert_eq!(saved, live);
        live
    }

    #[test]
    fn undo_exclusion_removes_only_what_the_action_added() {
        let (dir, app) = exclusion_setup("undo-single");
        let change = app.exclude_path("/a", ExcludeKind::Protect).unwrap();
        assert_eq!(change.added, ["/a"]);
        let already = app.exclude_path("/pre", ExcludeKind::Protect).unwrap();
        assert!(already.added.is_empty());

        let change = app.exclude_path("/b", ExcludeKind::Protect).unwrap();
        app.undo_exclusions(&change).unwrap();
        let after = protected(&app, &dir);
        let ignored = app.get_config().config.ignored;
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!(after, ["/pre", "/a"]);
        assert_eq!(ignored, ["/other"]);
    }

    #[test]
    fn undo_exclusion_stale_after_a_later_change_changes_nothing() {
        let (dir, app) = exclusion_setup("undo-stale");
        let change = app.exclude_path("/a", ExcludeKind::Protect).unwrap();
        app.exclude_path("/b", ExcludeKind::Ignore).unwrap();
        let edited = app.undo_exclusions(&change).unwrap_err().message;
        let after_edit = protected(&app, &dir);

        let change = app.exclude_path("/c", ExcludeKind::Protect).unwrap();
        app.exclude_path("/c", ExcludeKind::Protect).unwrap();
        let readded = app.undo_exclusions(&change).unwrap_err().message;
        let after_readd = protected(&app, &dir);
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(edited.contains("changed after this action"), "{edited}");
        assert_eq!(after_edit, ["/pre", "/a"]);
        assert!(readded.contains("changed after this action"), "{readded}");
        assert_eq!(after_readd, ["/pre", "/a", "/c"]);
    }

    #[test]
    fn undo_exclusion_stale_when_repeated() {
        let (dir, app) = exclusion_setup("undo-repeat");
        let change = app.exclude_path("/a", ExcludeKind::Protect).unwrap();
        app.undo_exclusions(&change).unwrap();
        let again = app.undo_exclusions(&change).unwrap_err().message;
        // The same path added again by hand stays: the old undo must not remove it.
        app.exclude_path("/a", ExcludeKind::Protect).unwrap();
        let repeated = app.undo_exclusions(&change).unwrap_err().message;
        let after = protected(&app, &dir);
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(again.contains("changed after this action"), "{again}");
        assert!(repeated.contains("changed after this action"), "{repeated}");
        assert_eq!(after, ["/pre", "/a"]);
    }

    #[test]
    fn undo_exclusion_lists_the_cache_again() {
        let (dir, cache, app) = cache_setup("undo-cache");
        let change = app
            .exclude_path(&cache.display().to_string(), ExcludeKind::Protect)
            .unwrap();
        let hidden = !has_tmp_cache(&app);
        app.undo_exclusions(&change).unwrap();
        let listed = has_tmp_cache(&app);
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(hidden);
        assert!(listed);
    }

    #[test]
    fn undo_exclusion_failed_write_changes_nothing() {
        let (dir, app) = exclusion_setup("undo-write");
        let change = app.exclude_path("/a", ExcludeKind::Protect).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        std::fs::write(&dir, "").unwrap();
        let failed = app.undo_exclusions(&change);
        let live = app.get_config().config.protected;
        std::fs::remove_file(&dir).unwrap();
        let retried = app.undo_exclusions(&change);
        let after = protected(&app, &dir);
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(failed.is_err());
        assert_eq!(live, ["/pre", "/a"]);
        assert!(retried.is_ok(), "{retried:?}");
        assert_eq!(after, ["/pre"]);
    }

    #[test]
    fn undo_exclusion_stale_check_lets_a_partial_batch_undo_only_its_entries() {
        let (dir, app) = exclusion_setup("undo-batch");
        let paths = ["/pre", "/a", "/b", "/a"].map(String::from);
        let change = app.exclude_paths(&paths, ExcludeKind::Protect).unwrap();
        assert_eq!(change.added, ["/a", "/b"]);
        assert_eq!(protected(&app, &dir), ["/pre", "/a", "/b"]);

        app.undo_exclusions(&change).unwrap();
        let after = protected(&app, &dir);
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!(after, ["/pre"]);
    }

    #[test]
    fn device_support_guard_app_keeps_the_newest_of_a_user_rule_and_refuses_the_parent() {
        let dir = dunce::canonicalize(std::env::temp_dir())
            .unwrap()
            .join(format!("dclean-app-devsupport-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let ios = dir.join("iOS DeviceSupport");
        for name in ["17.10 (21X10)", "17.9 (21H9)", "16.4 (20E247)"] {
            std::fs::create_dir_all(ios.join(name)).unwrap();
            std::fs::write(ios.join(name).join("Symbols"), vec![1u8; 4096]).unwrap();
        }
        std::fs::create_dir_all(dir.join("config/rules.d")).unwrap();
        std::fs::write(
            dir.join("config/rules.d/xcode.toml"),
            format!(
                "[[rule]]\nid = \"my-ds\"\nname = \"My DS\"\nsafety = \"caution\"\npaths = [\"{}\"]\n",
                ios.display()
            ),
        )
        .unwrap();
        let config = Config {
            protected: vec!["~".into()],
            ..Config::default()
        };
        let app = crate::test_app(config, dir.join("config"), Arc::new(|_| {}));
        let at = |name: &str| ios.join(name).display().to_string();
        let mut listed = app.list_caches().unwrap();
        listed.retain(|c| c.rule_id == "my-ds");
        let parent = app.add_candidate(&ios.display().to_string());
        let newest = app.clean(&[at("17.10 (21X10)")], Method::Delete);
        let older = app.clean(&[at("16.4 (20E247)")], Method::Delete);
        // 17.9 becomes the newest after the review: the cleanup refuses it.
        std::fs::remove_dir_all(ios.join("17.10 (21X10)")).unwrap();
        let became_newest = app.clean(&[at("17.9 (21H9)")], Method::Delete);
        let kept = ios.join("17.9 (21H9)").exists();
        let older_gone = !ios.join("16.4 (20E247)").exists();
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!(listed.len(), 3, "{listed:?}");
        assert!(listed.iter().all(|c| !c.bulk_selectable()));
        assert!(
            parent.is_err(),
            "the DeviceSupport folder is not a candidate"
        );
        assert!(newest[0].error.as_deref().unwrap().contains("newest"));
        assert!(older[0].ok && older_gone, "{:?}", older[0].error);
        assert!(!became_newest[0].ok && kept, "{:?}", became_newest[0].error);
    }

    /// An app of `cache_setup` whose fake `docker` lists the contexts `colima` and `stopped`.
    /// `colima` answers `system df` with the fixture and `system prune` with `prune`; `stopped`
    /// fails. Returns the folder, the app, the fake, and the endpoint of `colima`.
    fn engine_setup(name: &str, prune: &str) -> (PathBuf, App, PathBuf, String) {
        let (dir, _, app) = cache_setup(name);
        let df = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../core/fixtures/docker/df.jsonl"
        );
        let endpoint =
            |name: &str| format!("unix://{}", dir.join(format!("{name}.sock")).display());
        let contexts = ["colima", "stopped"]
            .map(|name| {
                std::fs::write(dir.join(format!("{name}.sock")), "").unwrap();
                format!(
                    r#"{{"DockerEndpoint":"{}","Name":"{name}"}}"#,
                    endpoint(name)
                )
            })
            .join("\n");
        let docker = dir.join("docker");
        crate::write_script(
            &docker,
            &format!(
                "#!/bin/sh\necho \"$*\" >> '{calls}'\n\
                 if [ \"$1\" = context ]; then echo '{contexts}'; exit 0; fi\n\
                 case \"$2 $3 $4\" in\n*colima.sock\\ system\\ df) cat '{df}';;\n\
                 *colima.sock\\ system\\ prune) {prune};;\n*) exit 1;;\nesac\n",
                calls = dir.join("calls").display()
            ),
        );

        app.lock().engine_clis = Some(EngineClis {
            docker: Some(docker.clone()),
            podman: None,
        });
        let colima = endpoint("colima");
        (dir, app, docker, colima)
    }

    #[test]
    fn container_engine_caches_lists_each_engine_once_with_its_rule_and_runs_its_prune() {
        let (dir, app, docker, endpoint) = engine_setup("engine-caches", "echo pruned");

        let caches = app.list_caches().unwrap();
        let ran = app.run_clean_command("docker:colima");
        let refused = app.run_clean_command("docker:stopped");
        let calls = std::fs::read_to_string(dir.join("calls")).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(caches.iter().any(|c| c.rule_id == "tmp-cache"));
        // One row for each engine: the engine rules have no paths, and no rule reports a VM disk.
        let engines: Vec<_> = caches
            .iter()
            .filter(|c| c.rule_id == "docker-system-prune")
            .map(|c| c.path.as_str())
            .collect();
        assert_eq!(engines, ["docker:colima", "docker:stopped"]);
        let rules = dclean_core::all_rules(Path::new("/nonexistent"), &Default::default()).unwrap();
        for id in ["docker-system-prune", "podman"] {
            assert!(
                rules.iter().any(|r| r.id == id && r.paths.is_empty()),
                "{id}"
            );
        }
        // The engine rows cover what these rules named: a VM disk, or build cache, with a prune
        // of the current context.
        for id in [
            "colima",
            "docker-buildx-prune",
            "docker-desktop",
            "orbstack",
        ] {
            assert!(!rules.iter().any(|r| r.id == id), "{id}");
        }
        let colima = caches.iter().find(|c| c.path == "docker:colima").unwrap();
        let command = format!("{} -H {endpoint} system prune --force", docker.display());
        assert_eq!(colima.clean_cmd.as_deref(), Some(command.as_str()));
        // What the engine reports, and nothing of the VM disk.
        assert_eq!(
            colima.size,
            3_341_000_000 + 24_580 + 503_300_000 + 1_070_000_000
        );
        assert_eq!(
            colima.reclaimable_bytes,
            1_214_000_000 + 12_290 + 1_070_000_000
        );
        let stopped = caches.iter().find(|c| c.path == "docker:stopped").unwrap();
        assert!(
            matches!(&stopped.guard, Some(Guard::ContainerEngine(e)) if e.state == EngineState::Unavailable)
        );
        assert_eq!((stopped.size, stopped.clean_cmd.as_deref()), (0, None));

        let ran = ran.unwrap();
        assert_eq!(
            (ran.command.as_str(), ran.status),
            (command.as_str(), Some(0))
        );
        assert!(
            calls.contains(&format!("-H {endpoint} system prune --force")),
            "{calls}"
        );
        assert!(refused.unwrap_err().message.contains("stopped"));
        assert!(!calls.contains("stopped.sock system prune"), "{calls}");
    }

    #[test]
    fn container_engine_failed_prune_frees_nothing_and_keeps_the_row() {
        let (dir, app, _, _) = engine_setup("engine-failed", "exit 3");

        app.list_caches().unwrap();
        let ran = app.run_clean_command("docker:colima").unwrap();
        let colima = app.lock().find(Path::new("docker:colima"));
        let cancelled = app.finish_command(
            colima.as_ref().unwrap(),
            0,
            Some("cancelled"),
            &ran.command,
            None,
        );
        let listed = app.list_caches().unwrap();
        let history = app.history(&HistoryFilter::default()).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!(ran.status, Some(3));
        assert_eq!(cancelled, 0);
        assert!(listed.iter().any(|c| c.path == "docker:colima"));
        let freed: Vec<_> = history
            .iter()
            .map(|h| (h.path.as_str(), h.freed_bytes, h.ok))
            .collect();
        assert_eq!(
            freed,
            [("docker:colima", 0, false), ("docker:colima", 0, false)]
        );
    }
}
