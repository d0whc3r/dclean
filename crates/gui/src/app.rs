//! The app state, the scan and cleanup work, the live link requests, and the window shell
//! (top bar and tab row). Each tab renders from its own module.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use dclean_core::ipc::{Filter, GuiRequest, GuiResponse, GuiState, Tab};
use dclean_core::{
    Candidate, Config, Method, Rule, Safety, Tree, cache_candidates, clean, expand_home,
    find_artifacts, format_size, load_rules, project_candidates, run_clean_cmd, scan,
};
use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::{
    ActiveTheme, Disableable, IndexPath, Sizable, WindowExt,
    button::{Button, ButtonVariants},
    h_flex,
    input::{InputEvent, InputState},
    notification::NotificationType,
    select::{SelectEvent, SelectState},
    spinner::Spinner,
    tab::{Tab as TabItem, TabBar},
    v_flex,
};
use gpui_kit::*;

use crate::ipc;
use crate::theme::{self, palette};
use crate::treemap::Tile;

pub const TABS: [(Tab, &str); 6] = [
    (Tab::Overview, "Overview"),
    (Tab::Explorer, "Explorer"),
    (Tab::Cleanup, "Cleanup"),
    (Tab::Caches, "Tool caches"),
    (Tab::Rules, "Rules"),
    (Tab::History, "History"),
];

pub const MIN_SIZES: [(u64, &str); 4] = [
    (0, "Any size"),
    (100 << 20, "100 MiB or more"),
    (500 << 20, "500 MiB or more"),
    (1 << 30, "1 GiB or more"),
];

/// A folder that a rule proposes: a project artifact or a tool cache.
pub struct Item {
    pub cand: Candidate,
    /// Index into `DcleanApp::rules`.
    pub rule: usize,
    /// The node of a project artifact in the scan tree.
    pub node: Option<u32>,
    pub path: SharedString,
    pub size: SharedString,
}

impl Item {
    fn new(cand: Candidate, rules: &[Rule], node: Option<u32>) -> Option<Self> {
        let rule = rules.iter().position(|r| r.id == cand.rule_id)?;
        Some(Self {
            path: tilde(&cand.path).into(),
            size: format_size(cand.size).into(),
            cand,
            rule,
            node,
        })
    }

    /// The folder name, for example "target".
    pub fn dir(&self) -> &str {
        self.cand
            .path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
    }

    /// The project folder name: the parent of the artifact.
    pub fn project(&self) -> &str {
        self.cand
            .path
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .unwrap_or("")
    }
}

pub struct Disk {
    pub mount: String,
    pub total: u64,
    pub used: u64,
    pub free: u64,
}

pub enum ScanState {
    Scanning,
    Done,
    Failed(String),
}

pub struct Console {
    pub cmd: String,
    pub output: String,
    pub status: Option<bool>,
}

pub struct HistoryEntry {
    pub text: SharedString,
    pub freed: u64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum EcoScope {
    All,
    Projects,
    Caches,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RuleKind {
    All,
    Project,
    Global,
}

/// The Cleanup filters. `safety` is indexed by `Safety as usize`.
pub struct CleanupFilter {
    pub query: String,
    pub safety: [bool; 3],
    pub eco: Option<String>,
    pub min_bytes: u64,
}

impl Default for CleanupFilter {
    fn default() -> Self {
        Self {
            query: String::new(),
            safety: [true, true, false],
            eco: None,
            min_bytes: 0,
        }
    }
}

pub struct ExplorerRow {
    pub node: u32,
    pub name: SharedString,
    pub size: u64,
    pub clean: u64,
    pub eco: Option<usize>,
    pub is_dir: bool,
}

pub struct Explorer {
    pub focus: u32,
    pub rows: Vec<ExplorerRow>,
    /// Rows shown, after the "only folders with artifacts" filter.
    pub shown: Vec<usize>,
    pub tiles: Vec<Tile>,
    /// Index into `rows`.
    pub current: Option<usize>,
    pub artifacts_only: bool,
    pub color_by_eco: bool,
    pub focus_handle: FocusHandle,
    pub scroll: UniformListScrollHandle,
}

pub struct DcleanApp {
    pub config_dir: PathBuf,
    pub config: Arc<Config>,
    /// The enabled rules, used by the scan.
    pub rules: Arc<Vec<Rule>>,
    /// Every rule with its enabled state, for the Rules tab.
    pub all_rules: Vec<(Rule, bool)>,
    pub root: PathBuf,
    pub tab: Tab,
    pub scan_state: ScanState,
    pub tree: Option<Tree>,
    /// (node, size, rule) of the project items, sorted by node.
    pub art_nodes: Vec<(u32, u64, usize)>,
    pub disk: Option<Disk>,
    pub items: Vec<Item>,
    /// `None` while the tool caches are measured.
    pub caches: Option<Vec<Item>>,

    pub query: Entity<InputState>,
    pub eco_select: Entity<SelectState<Vec<SharedString>>>,
    pub min_select: Entity<SelectState<Vec<SharedString>>>,
    /// Ecosystem ids in the order of the select, after "All ecosystems".
    pub eco_ids: Vec<String>,
    pub filter: CleanupFilter,
    /// Indices into `items` that the filters show.
    pub shown: Vec<usize>,
    /// Parallel to `items`.
    pub selected: Vec<bool>,
    /// Index into `items` shown in the inspector.
    pub current: Option<usize>,
    pub cleanup_scroll: UniformListScrollHandle,
    pub busy: bool,
    pub console: Option<Console>,
    pub history: Vec<HistoryEntry>,

    pub eco_scope: EcoScope,
    pub rule_kind: RuleKind,
    pub explorer: Explorer,

    scan_gen: u64,
    _scan_task: Task<()>,
    _cache_task: Task<()>,
    _work: Vec<Task<()>>,
    _link: Option<(ipc::Link, Task<()>)>,
    _subscriptions: Vec<Subscription>,
}

impl DcleanApp {
    pub fn new(
        root: PathBuf,
        config_dir: PathBuf,
        config: Config,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let all_rules: Vec<(Rule, bool)> = load_rules(&config_dir.join("rules.d"), &[])
            .unwrap_or_default()
            .into_iter()
            .map(|r| {
                let on = !config.rules.disabled.contains(&r.id);
                (r, on)
            })
            .collect();
        let rules: Vec<Rule> = all_rules
            .iter()
            .filter(|(_, on)| *on)
            .map(|(r, _)| r.clone())
            .collect();

        let mut eco_ids: Vec<String> = theme::ECOSYSTEMS
            .iter()
            .map(|(id, _, _)| id.to_string())
            .filter(|id| rules.iter().any(|r| &r.ecosystem == id))
            .collect();
        for r in &rules {
            if !eco_ids.contains(&r.ecosystem) {
                eco_ids.push(r.ecosystem.clone());
            }
        }
        let eco_names: Vec<SharedString> = std::iter::once("All ecosystems".into())
            .chain(
                eco_ids
                    .iter()
                    .map(|e| theme::eco_name(e).to_string().into()),
            )
            .collect();
        let min_names: Vec<SharedString> = MIN_SIZES.iter().map(|(_, n)| (*n).into()).collect();

        let query =
            cx.new(|cx| InputState::new(window, cx).placeholder("Filter by path or project"));
        let eco_select =
            cx.new(|cx| SelectState::new(eco_names, Some(IndexPath::new(0)), window, cx));
        let min_select =
            cx.new(|cx| SelectState::new(min_names, Some(IndexPath::new(0)), window, cx));

        let subscriptions = vec![
            cx.subscribe_in(&query, window, |this, state, event, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.filter.query = state.read(cx).value().trim().to_lowercase();
                    this.refilter();
                    cx.notify();
                }
            }),
            cx.subscribe_in(
                &eco_select,
                window,
                |this, _, event: &SelectEvent<Vec<SharedString>>, _, cx| {
                    let SelectEvent::Confirm(value) = event;
                    let name = value.as_ref().map(|v| v.as_ref()).unwrap_or("");
                    this.filter.eco = this
                        .eco_ids
                        .iter()
                        .find(|id| theme::eco_name(id) == name)
                        .cloned();
                    this.refilter();
                    cx.notify();
                },
            ),
            cx.subscribe_in(
                &min_select,
                window,
                |this, _, event: &SelectEvent<Vec<SharedString>>, _, cx| {
                    let SelectEvent::Confirm(value) = event;
                    let name = value.as_ref().map(|v| v.as_ref()).unwrap_or("");
                    this.filter.min_bytes = MIN_SIZES
                        .iter()
                        .find(|(_, n)| *n == name)
                        .map(|(b, _)| *b)
                        .unwrap_or(0);
                    this.refilter();
                    cx.notify();
                },
            ),
        ];

        let link = if config.mcp.enabled && config.mcp.gui_link {
            match ipc::start(&config_dir) {
                Ok((link, rx)) => {
                    let task = cx.spawn_in(window, async move |this, cx| {
                        while let Ok((req, reply)) = rx.recv().await {
                            let response = this
                                .update_in(cx, |app, window, cx| {
                                    app.handle_request(req, window, cx)
                                })
                                .unwrap_or_else(|e| GuiResponse::Error {
                                    message: e.to_string(),
                                });
                            let _ = reply.send(response);
                        }
                    });
                    Some((link, task))
                }
                Err(e) => {
                    eprintln!("dclean: live link for the AI is off: {e}");
                    None
                }
            }
        } else {
            None
        };

        let mut app = Self {
            config_dir,
            config: Arc::new(config),
            rules: Arc::new(rules),
            all_rules,
            root: root.clone(),
            tab: Tab::Overview,
            scan_state: ScanState::Scanning,
            tree: None,
            art_nodes: Vec::new(),
            disk: None,
            items: Vec::new(),
            caches: None,
            query,
            eco_select,
            min_select,
            eco_ids,
            filter: CleanupFilter::default(),
            shown: Vec::new(),
            selected: Vec::new(),
            current: None,
            cleanup_scroll: UniformListScrollHandle::new(),
            busy: false,
            console: None,
            history: Vec::new(),
            eco_scope: EcoScope::All,
            rule_kind: RuleKind::All,
            explorer: Explorer {
                focus: 0,
                rows: Vec::new(),
                shown: Vec::new(),
                tiles: Vec::new(),
                current: None,
                artifacts_only: false,
                color_by_eco: false,
                focus_handle: cx.focus_handle().tab_stop(true),
                scroll: UniformListScrollHandle::new(),
            },
            scan_gen: 0,
            _scan_task: Task::ready(()),
            _cache_task: Task::ready(()),
            _work: Vec::new(),
            _link: link,
            _subscriptions: subscriptions,
        };
        app.rescan(Some(root), cx);
        app
    }

    // MARK: scan

    /// Scans `root` (or the current root) again, and measures the tool caches again.
    pub fn rescan(&mut self, root: Option<PathBuf>, cx: &mut Context<Self>) {
        if let Some(root) = root {
            self.root = root;
        }
        self.scan_gen += 1;
        let generation = self.scan_gen;
        self.scan_state = ScanState::Scanning;
        let (root, rules, config) = (self.root.clone(), self.rules.clone(), self.config.clone());
        let result = cx.background_spawn(async move { scan_projects(&root, &rules, &config) });
        self._scan_task = cx.spawn(async move |this, cx| {
            let result = result.await;
            this.update(cx, |app, cx| {
                if app.scan_gen == generation {
                    app.finish_scan(result);
                    cx.notify();
                }
            })
            .ok();
        });

        self.caches = None;
        let (rules, config) = (self.rules.clone(), self.config.clone());
        let caches = cx.background_spawn(async move { cache_candidates(&rules, &config) });
        self._cache_task = cx.spawn(async move |this, cx| {
            let found = caches.await;
            this.update(cx, |app, cx| {
                if app.scan_gen == generation {
                    let rules = app.rules.clone();
                    app.caches = Some(
                        found
                            .into_iter()
                            .filter_map(|c| Item::new(c, &rules, None))
                            .collect(),
                    );
                    cx.notify();
                }
            })
            .ok();
        });
        cx.notify();
    }

    fn finish_scan(&mut self, result: Result<ScanOutput, String>) {
        let output = match result {
            Ok(output) => output,
            Err(e) => {
                self.scan_state = ScanState::Failed(e);
                return;
            }
        };
        let selected: HashSet<PathBuf> = self.selected_paths().into_iter().collect();
        let rules = self.rules.clone();
        self.items = output
            .candidates
            .into_iter()
            .filter_map(|(c, node)| Item::new(c, &rules, Some(node)))
            .collect();
        self.selected = self
            .items
            .iter()
            .map(|i| selected.contains(&i.cand.path))
            .collect();
        self.tree = Some(output.tree);
        self.disk = output.disk;
        self.scan_state = ScanState::Done;
        self.current = None;
        self.items_changed();
        self.explorer_open(0);
    }

    /// Rebuilds what depends on `items`: the artifact index, the filter, and the inspector.
    fn items_changed(&mut self) {
        self.art_nodes = self
            .items
            .iter()
            .filter_map(|i| i.node.map(|n| (n, i.cand.size, i.rule)))
            .collect();
        self.art_nodes.sort_unstable_by_key(|(n, _, _)| *n);
        self.refilter();
    }

    pub fn refilter(&mut self) {
        let f = &self.filter;
        let rules = &self.rules;
        self.shown = self
            .items
            .iter()
            .enumerate()
            .filter(|(_, i)| {
                let rule = &rules[i.rule];
                f.safety[i.cand.safety as usize]
                    && f.eco.as_ref().is_none_or(|e| *e == rule.ecosystem)
                    && i.cand.size >= f.min_bytes
                    && (f.query.is_empty() || i.path.to_lowercase().contains(&f.query))
            })
            .map(|(ix, _)| ix)
            .collect();
        if self.current.is_none_or(|c| c >= self.items.len()) {
            self.current = self.shown.first().copied();
        }
    }

    pub fn clear_filters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.filter = CleanupFilter::default();
        self.query
            .update(cx, |input, cx| input.set_value("", window, cx));
        for select in [&self.eco_select, &self.min_select] {
            select.update(cx, |s, cx| {
                s.set_selected_index(Some(IndexPath::new(0)), window, cx)
            });
        }
        self.refilter();
        cx.notify();
    }

    pub fn selected_paths(&self) -> Vec<PathBuf> {
        self.items
            .iter()
            .zip(&self.selected)
            .filter(|(_, s)| **s)
            .map(|(i, _)| i.cand.path.clone())
            .collect()
    }

    pub fn selection(&self) -> (usize, u64) {
        self.items
            .iter()
            .zip(&self.selected)
            .filter(|(_, s)| **s)
            .fold((0, 0), |(n, b), (i, _)| (n + 1, b + i.cand.size))
    }

    /// Total size of the project items, and of the tool caches.
    pub fn totals(&self) -> (u64, u64) {
        let art = self.items.iter().map(|i| i.cand.size).sum();
        let cache = self.caches.iter().flatten().map(|i| i.cand.size).sum();
        (art, cache)
    }

    // MARK: cleanup actions

    /// Moves or deletes the given folders off the UI thread, then drops them from the lists.
    pub fn start_clean(
        &mut self,
        cands: Vec<Candidate>,
        method: Method,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if cands.is_empty() || self.busy {
            return;
        }
        self.busy = true;
        let work = cx.background_spawn(async move {
            cands
                .into_iter()
                .map(|c| {
                    let result = clean(&c, method).map_err(|e| e.to_string());
                    (c, result)
                })
                .collect::<Vec<_>>()
        });
        let task = cx.spawn_in(window, async move |this, cx| {
            let results = work.await;
            this.update_in(cx, |app, window, cx| {
                app.busy = false;
                app.finish_clean(results, method, window, cx);
                cx.notify();
            })
            .ok();
        });
        self._work.push(task);
        cx.notify();
    }

    fn finish_clean(
        &mut self,
        results: Vec<(Candidate, Result<(), String>)>,
        method: Method,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let done: Vec<&Candidate> = results
            .iter()
            .filter(|(_, r)| r.is_ok())
            .map(|(c, _)| c)
            .collect();
        let freed: u64 = done.iter().map(|c| c.size).sum();
        if !done.is_empty() {
            let text = match (method, done.as_slice()) {
                (Method::Trash, [one]) => format!(
                    "Moved {} to the Trash, {} freed.",
                    tilde(&one.path),
                    format_size(freed)
                ),
                (Method::Trash, many) => format!(
                    "Moved {} folders to the Trash, {} freed.",
                    many.len(),
                    format_size(freed)
                ),
                (Method::Delete, [one]) => format!("Deleted {} permanently.", tilde(&one.path)),
                (Method::Delete, many) => format!("Deleted {} folders permanently.", many.len()),
            };
            window.push_notification((NotificationType::Success, text.clone()), cx);
            self.history.push(HistoryEntry {
                text: text.into(),
                freed,
            });
            let gone: HashSet<PathBuf> = done.iter().map(|c| c.path.clone()).collect();
            self.remove_items(|i| gone.contains(&i.cand.path));
        }
        let failed: Vec<&String> = results
            .iter()
            .filter_map(|(_, r)| r.as_ref().err())
            .collect();
        if let Some(first) = failed.first() {
            let text = match failed.len() {
                1 => format!("Could not clean the folder: {first}"),
                n => format!("Could not clean {n} folders. The first error: {first}"),
            };
            window.push_notification((NotificationType::Error, text), cx);
        }
    }

    /// Drops matching items from the project list and the cache list.
    fn remove_items(&mut self, mut gone: impl FnMut(&Item) -> bool) {
        let current = self.current.map(|c| self.items[c].cand.path.clone());
        let keep: Vec<bool> = self.items.iter().map(|i| !gone(i)).collect();
        let mut k = keep.iter();
        self.items.retain(|_| *k.next().unwrap_or(&true));
        let mut k = keep.iter();
        self.selected.retain(|_| *k.next().unwrap_or(&true));
        if let Some(caches) = &mut self.caches {
            caches.retain(|i| !gone(i));
        }
        self.current = current.and_then(|p| self.items.iter().position(|i| i.cand.path == p));
        self.items_changed();
        let focus = self.explorer.focus;
        self.explorer_open(focus);
    }

    /// Runs the rule's own clean command off the UI thread, shows its output, and
    /// measures the folder again.
    pub fn run_command(&mut self, cand: Candidate, window: &mut Window, cx: &mut Context<Self>) {
        let Some(rule) = self.rules.iter().find(|r| r.id == cand.rule_id).cloned() else {
            return;
        };
        if self.busy {
            return;
        }
        let cmd = rule.clean_cmd.clone().unwrap_or_default();
        self.busy = true;
        self.console = Some(Console {
            cmd: cmd.clone(),
            output: String::new(),
            status: None,
        });
        let work = cx.background_spawn(async move {
            let result = run_clean_cmd(&cand, &rule);
            let size = if cand.path.exists() {
                scan(&cand.path).map(|t| t.nodes[0].size).unwrap_or(0)
            } else {
                0
            };
            (cand, result, size)
        });
        let task = cx.spawn_in(window, async move |this, cx| {
            let (cand, result, size) = work.await;
            this.update_in(cx, |app, window, cx| {
                app.busy = false;
                app.finish_command(cand, result, size, window, cx);
                cx.notify();
            })
            .ok();
        });
        self._work.push(task);
        cx.notify();
    }

    fn finish_command(
        &mut self,
        cand: Candidate,
        result: Result<std::process::Output, dclean_core::Error>,
        size: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(console) = &mut self.console else {
            return;
        };
        match result {
            Ok(out) => {
                let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
                text.push_str(&String::from_utf8_lossy(&out.stderr));
                // ponytail: keeps the last 4,000 characters only; a scrolling log view if tools print more.
                let start = text.len().saturating_sub(4000);
                let start = (start..text.len())
                    .find(|i| text.is_char_boundary(*i))
                    .unwrap_or(0);
                console.output = text[start..].trim_end().to_string();
                console.status = Some(out.status.success());
                let freed = cand.size.saturating_sub(size);
                let text = format!(
                    "Ran {} for {}, {} freed.",
                    console.cmd,
                    tilde(&cand.path),
                    format_size(freed)
                );
                if out.status.success() {
                    self.history.push(HistoryEntry {
                        text: text.into(),
                        freed,
                    });
                }
                let path = cand.path.clone();
                if size == 0 {
                    self.remove_items(|i| i.cand.path == path);
                } else {
                    for item in self
                        .items
                        .iter_mut()
                        .chain(self.caches.iter_mut().flatten())
                    {
                        if item.cand.path == path {
                            item.cand.size = size;
                            item.size = format_size(size).into();
                        }
                    }
                    self.items_changed();
                }
            }
            Err(e) => {
                console.output = e.to_string();
                console.status = Some(false);
                window.push_notification((NotificationType::Error, e.to_string()), cx);
            }
        }
    }

    /// Writes `path` to the ignored (or protected) list in config.toml and drops what it covers.
    pub fn exclude(
        &mut self,
        path: &Path,
        protect: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut config =
            Config::load_from(&self.config_dir).unwrap_or_else(|_| (*self.config).clone());
        let list = if protect {
            &mut config.protected
        } else {
            &mut config.ignored
        };
        let entry = tilde(path);
        if !list.contains(&entry) {
            list.push(entry);
        }
        if let Err(e) = config.save_to(&self.config_dir) {
            window.push_notification((NotificationType::Error, e.to_string()), cx);
            return;
        }
        let verb = if protect { "Protected" } else { "Ignored" };
        window.push_notification(format!("{verb} {}.", tilde(path)), cx);
        self.config = Arc::new(config);
        let config = self.config.clone();
        self.remove_items(|i| config.is_excluded(&i.cand.path));
        cx.notify();
    }

    // MARK: live link

    fn handle_request(
        &mut self,
        req: GuiRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> GuiResponse {
        match req {
            GuiRequest::State => {}
            GuiRequest::Navigate { tab } => self.tab = tab,
            GuiRequest::SetFilter { filter } => self.apply_filter(filter, window, cx),
            GuiRequest::Select { paths } => {
                let paths: HashSet<PathBuf> = paths
                    .iter()
                    .map(|p| expand_home(&p.to_string_lossy()))
                    .collect();
                for (sel, item) in self.selected.iter_mut().zip(&self.items) {
                    *sel = paths.contains(&item.cand.path);
                }
                if let Some(first) = self.selected.iter().position(|s| *s) {
                    self.current = Some(first);
                }
            }
            GuiRequest::Rescan { root } => {
                let root = root.map(|r| expand_home(&r.to_string_lossy()));
                if let Some(r) = &root
                    && !r.is_dir()
                {
                    return GuiResponse::Error {
                        message: format!("{} is not a folder", r.display()),
                    };
                }
                self.rescan(root, cx);
            }
        }
        cx.notify();
        GuiResponse::Ok {
            state: self.gui_state(),
        }
    }

    fn apply_filter(&mut self, filter: Filter, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(query) = filter.query {
            self.query
                .update(cx, |input, cx| input.set_value(query.clone(), window, cx));
            self.filter.query = query.trim().to_lowercase();
        }
        if let Some(levels) = filter.safety {
            self.filter.safety =
                [Safety::Safe, Safety::Caution, Safety::Dangerous].map(|s| levels.contains(&s));
        }
        if let Some(eco) = filter.ecosystem {
            let ix = self.eco_ids.iter().position(|e| *e == eco);
            self.filter.eco = ix.map(|i| self.eco_ids[i].clone());
            let row = ix.map_or(0, |i| i + 1);
            self.eco_select.update(cx, |s, cx| {
                s.set_selected_index(Some(IndexPath::new(row)), window, cx)
            });
        }
        if let Some(min) = filter.min_bytes {
            self.filter.min_bytes = min;
            let row = MIN_SIZES.iter().position(|(b, _)| *b == min);
            self.min_select.update(cx, |s, cx| {
                s.set_selected_index(row.map(IndexPath::new), window, cx)
            });
        }
        self.refilter();
    }

    fn gui_state(&self) -> GuiState {
        let (_, selected_bytes) = self.selection();
        GuiState {
            tab: self.tab,
            root: self.root.clone(),
            scanning: matches!(self.scan_state, ScanState::Scanning),
            filter: Filter {
                query: Some(self.filter.query.clone()),
                safety: Some(
                    [Safety::Safe, Safety::Caution, Safety::Dangerous]
                        .into_iter()
                        .filter(|s| self.filter.safety[*s as usize])
                        .collect(),
                ),
                ecosystem: Some(self.filter.eco.clone().unwrap_or_default()),
                min_bytes: Some(self.filter.min_bytes),
            },
            shown: self.shown.len(),
            selected: self.selected_paths(),
            selected_bytes,
        }
    }

    // MARK: shell

    fn choose_root(&mut self, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Scan".into()),
        });
        let task = cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(mut paths))) = paths.await
                && let Some(root) = paths.pop()
            {
                this.update(cx, |app, cx| app.rescan(Some(root), cx)).ok();
            }
        });
        self._work.push(task);
    }

    fn render_topbar(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette();
        let scanning = matches!(self.scan_state, ScanState::Scanning);
        let status = match (&self.scan_state, &self.tree) {
            (ScanState::Scanning, _) => h_flex()
                .gap_2()
                .child(Spinner::new().small().color(p.cool))
                .child(format!("Scanning {}", tilde(&self.root)))
                .into_any_element(),
            (ScanState::Failed(e), _) => div()
                .text_color(p.bad)
                .child(format!("The scan stopped: {e}"))
                .into_any_element(),
            (ScanState::Done, Some(tree)) => h_flex()
                .gap_1()
                .child(measured(group_digits(tree.nodes.len() as u64)))
                .child("entries scanned,")
                .child(measured(group_digits(tree.errors)))
                .child("unreadable")
                .into_any_element(),
            _ => div().into_any_element(),
        };
        h_flex()
            .flex_none()
            .h(rems(3.5))
            .px_6()
            .gap_4()
            .bg(p.paper_3)
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .text_lg()
                    .font_weight(FontWeight::MEDIUM)
                    .child("dclean"),
            )
            .child(
                Button::new("scope")
                    .icon(Lucide::Folder)
                    .label(tilde(&self.root))
                    .tooltip("Change the folder to scan")
                    .on_click(cx.listener(|this, _, _, cx| this.choose_root(cx))),
            )
            .child(div().min_w_0().text_color(p.muted).child(status))
            .child(div().flex_1())
            .child(
                Button::new("rescan")
                    .small()
                    .icon(Lucide::RefreshCw)
                    .label("Rescan")
                    .disabled(scanning)
                    .on_click(cx.listener(|this, _, _, cx| this.rescan(None, cx))),
            )
    }

    fn render_tabs(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette();
        let count = |n: usize| {
            div()
                .px_1()
                .rounded_sm()
                .text_xs()
                .bg(p.paper_2)
                .border_1()
                .border_color(p.rule)
                .text_color(p.ink_2)
                .child(measured(n.to_string()))
        };
        let selected = TABS.iter().position(|(t, _)| *t == self.tab).unwrap_or(0);
        let tabs = TABS.iter().map(|(tab, label)| {
            let item = TabItem::new().label(*label);
            match tab {
                Tab::Cleanup => item.suffix(count(self.items.len())),
                Tab::Caches => match &self.caches {
                    Some(c) => item.suffix(count(c.len())),
                    None => item,
                },
                Tab::Rules => item.suffix(count(self.all_rules.len())),
                _ => item,
            }
        });
        div()
            .flex_none()
            .px_6()
            .bg(p.paper_3)
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                TabBar::new("sections")
                    .underline()
                    .selected_index(selected)
                    .children(tabs)
                    .on_click(cx.listener(|this, ix: &usize, _, cx| {
                        this.tab = TABS[*ix].0;
                        cx.notify();
                    })),
            )
    }
}

impl Render for DcleanApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match self.tab {
            Tab::Overview => self.render_overview(cx).into_any_element(),
            Tab::Explorer => self.render_explorer(window, cx).into_any_element(),
            Tab::Cleanup => self.render_cleanup(window, cx).into_any_element(),
            Tab::Caches => self.render_caches(cx).into_any_element(),
            Tab::Rules => self.render_rules(cx).into_any_element(),
            Tab::History => self.render_history(cx).into_any_element(),
        };
        v_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .text_sm()
            .child(self.render_topbar(cx))
            .child(self.render_tabs(cx))
            .child(div().flex_1().min_h_0().child(body))
    }
}

// MARK: background work

struct ScanOutput {
    tree: Tree,
    candidates: Vec<(Candidate, u32)>,
    disk: Option<Disk>,
}

fn scan_projects(root: &Path, rules: &[Rule], config: &Config) -> Result<ScanOutput, String> {
    let tree = scan(root).map_err(|e| format!("{}: {e}", root.display()))?;
    let nodes: HashMap<PathBuf, u32> = find_artifacts(&tree, rules)
        .into_iter()
        .map(|m| (tree.path(m.node), m.node))
        .collect();
    let candidates = project_candidates(&tree, rules, config)
        .into_iter()
        .filter_map(|c| nodes.get(&c.path).map(|&n| (c, n)))
        .collect();
    Ok(ScanOutput {
        tree,
        candidates,
        disk: disk_usage(root),
    })
}

/// Size and use of the volume that holds `path`, from `df -kP` (POSIX output on macOS and Linux).
fn disk_usage(path: &Path) -> Option<Disk> {
    let out = std::process::Command::new("df")
        .arg("-kP")
        .arg(path)
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().nth(1)?;
    let fields: Vec<&str> = line.split_whitespace().collect();
    let kib = |i: usize| fields.get(i)?.parse::<u64>().ok().map(|k| k * 1024);
    Some(Disk {
        total: kib(1)?,
        used: kib(2)?,
        free: kib(3)?,
        mount: fields.get(5..)?.join(" "),
    })
}

// MARK: shared presentation helpers

/// Replaces the home folder with "~".
pub fn tilde(path: &Path) -> String {
    let home = expand_home("~");
    match path.strip_prefix(&home) {
        Ok(rest) if !home.as_os_str().is_empty() => {
            if rest.as_os_str().is_empty() {
                "~".into()
            } else {
                format!("~/{}", rest.display())
            }
        }
        _ => path.display().to_string(),
    }
}

/// 1759057 -> "1,759,057".
pub fn group_digits(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Numbers, sizes, and paths: the monospace face of the mockup (`.measured`).
pub fn measured(text: impl Into<SharedString>) -> Div {
    div().font_family(mono()).child(text.into())
}

static MONO: std::sync::OnceLock<SharedString> = std::sync::OnceLock::new();

/// The monospace face of the theme. `main` sets it once after the theme is installed.
pub fn set_mono(family: SharedString) {
    MONO.get_or_init(|| family);
}

pub fn mono() -> SharedString {
    MONO.get().cloned().unwrap_or_default()
}

/// A small coloured square beside a label.
pub fn swatch(color: Hsla) -> Div {
    div().flex_none().size_2p5().rounded_xs().bg(color)
}

/// The static safety chip of the mockup.
pub fn safety_chip(safety: Safety) -> Div {
    let p = palette();
    let label = match safety {
        Safety::Safe => "Safe",
        Safety::Caution => "Caution",
        Safety::Dangerous => "Dangerous",
    };
    h_flex()
        .flex_none()
        .gap_1p5()
        .px_2()
        .py_0p5()
        .rounded_sm()
        .text_xs()
        .bg(theme::safety_soft(safety))
        .border_1()
        .border_color(p.rule_2)
        .text_color(p.ink)
        .child(div().size_2().rounded_xs().bg(theme::safety_color(safety)))
        .child(label)
}

/// A path with the last component in the ink colour: "~/work/app/" + "node_modules".
pub fn path_label(path: &str) -> Div {
    let p = palette();
    let cut = path.rfind('/').map_or(0, |i| i + 1);
    h_flex()
        .min_w_0()
        .font_family(mono())
        .text_xs()
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_color(p.ink_2)
                .child(path[..cut].to_string()),
        )
        .child(
            div()
                .flex_none()
                .text_color(p.ink)
                .font_weight(FontWeight::MEDIUM)
                .child(path[cut..].to_string()),
        )
}

/// A card: the `.panel` of the mockup.
pub fn panel() -> Div {
    let p = palette();
    v_flex()
        .min_w_0()
        .p_4()
        .rounded_lg()
        .bg(p.paper_2)
        .border_1()
        .border_color(p.rule)
}

pub fn panel_head(title: impl Into<SharedString>, trailing: impl IntoElement) -> Div {
    h_flex()
        .justify_between()
        .gap_4()
        .mb_4()
        .child(
            div()
                .text_base()
                .font_weight(FontWeight::MEDIUM)
                .child(title.into()),
        )
        .child(trailing)
}

/// A segmented choice: ghost buttons, the chosen one selected.
pub fn segmented<T: Copy + PartialEq + 'static>(
    id: &'static str,
    options: &[(T, &'static str)],
    current: T,
    cx: &mut Context<DcleanApp>,
    on_pick: fn(&mut DcleanApp, T),
) -> Div {
    let p = palette();
    h_flex()
        .p_0p5()
        .gap_0p5()
        .rounded_md()
        .bg(p.paper_3)
        .border_1()
        .border_color(p.rule)
        .children(options.iter().enumerate().map(|(ix, &(value, label))| {
            use gpui_kit::component::Selectable as _;
            Button::new((id, ix))
                .ghost()
                .small()
                .label(label)
                .selected(value == current)
                .on_click(cx.listener(move |this, _, _, cx| {
                    on_pick(this, value);
                    cx.notify();
                }))
        }))
}

/// The proportional width of `part` in `whole`, for bar fills.
pub fn share(part: u64, whole: u64) -> f32 {
    if whole == 0 {
        0.0
    } else {
        (part as f64 / whole as f64) as f32
    }
}

pub fn percent(part: u64, whole: u64) -> String {
    format!("{}%", (share(part, whole) * 100.0).round())
}
