//! The state of the TUI and its updates, in the style of The Elm Architecture: a key or an app
//! event becomes an [`Action`], [`Model::update`] changes the state and returns the [`Effect`]s,
//! and `lib.rs` runs each effect on [`dclean_app::App`].

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use dclean_app::{
    Alert, AlertCheck, Analysis, AppsProgress, Candidate, DiskUsage, Event, ExcludeKind,
    HistoryEntry, Job, JobAction, JobRequest, RuleDetails, RuleTest, RuleView, ScanOutcome,
    ScanProgress, ScanSummary, SelectionSize, TreeEntry, Volume,
};
use dclean_apps::{AppSize, InstalledApp, Plan, Scope};
use dclean_core::{GitReport, McpConfig, RuleOrigin, Safety, TrashStatus, Worktree};
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::Rect;

use crate::mcp::{McpPage, McpSwitch};
use crate::overview::ECO_FILTER;

/// The word to type before a permanent delete.
pub const DELETE_WORD: &str = "delete";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Overview,
    Explorer,
    Cleanup,
    Caches,
    Rules,
    History,
    Apps,
    Mcp,
    Worktrees,
}

impl Tab {
    pub const ALL: [Tab; 9] = [
        Tab::Overview,
        Tab::Explorer,
        Tab::Cleanup,
        Tab::Caches,
        Tab::Rules,
        Tab::History,
        Tab::Apps,
        Tab::Mcp,
        Tab::Worktrees,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Tab::Overview => "Overview",
            Tab::Explorer => "Explorer",
            Tab::Cleanup => "Cleanup",
            Tab::Caches => "Caches",
            Tab::Rules => "Rules",
            Tab::History => "History",
            Tab::Apps => "Apps",
            Tab::Mcp => "MCP",
            Tab::Worktrees => "Worktrees",
        }
    }

    pub(crate) fn index(self) -> usize {
        Tab::ALL.iter().position(|&t| t == self).unwrap_or(0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sort {
    Size,
    Name,
}

/// How the Cleanup tab groups its candidates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GroupBy {
    #[default]
    Flat,
    Project,
    Ecosystem,
    Rule,
}

impl GroupBy {
    pub fn next(self) -> Self {
        match self {
            GroupBy::Flat => GroupBy::Project,
            GroupBy::Project => GroupBy::Ecosystem,
            GroupBy::Ecosystem => GroupBy::Rule,
            GroupBy::Rule => GroupBy::Flat,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            GroupBy::Flat => "flat",
            GroupBy::Project => "project",
            GroupBy::Ecosystem => "ecosystem",
            GroupBy::Rule => "rule",
        }
    }
}

/// One visible row of the Cleanup tab when grouping is active.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CleanupRow {
    Group {
        key: String,
        label: String,
        total_bytes: u64,
        indices: Vec<usize>,
        safe: usize,
        caution: usize,
        dangerous: usize,
        collapsed: bool,
    },
    Item(usize),
}

/// A call to the app that the update asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    Scan(Option<String>),
    CancelScan,
    Load(Load),
    Jobs(Vec<JobRequest>),
    CancelJob(u32),
    SetRule(String, bool),
    Exclude(Vec<(String, ExcludeKind)>),
    ApproveRule(String),
    DeleteRule(String),
    TestRule(String),
    /// Reads the details of the rule, with its cache paths on this machine.
    RuleDetails(String),
    /// Reads the Git state of the selected folder.
    GitState(String),
    /// Opens the rule as TOML in the editor of the user; a clone gets a new id first.
    EditRule {
        id: String,
        clone: bool,
    },
    /// Opens a draft cache rule for the folder at this path in the editor of the user.
    NewRule(String),
    /// Reads the installed apps and their sizes again; the `app_*` events bring them.
    StartApps,
    /// The uninstall plan of the app with this id.
    PlanApp(String),
    /// The sizes of the jobs of a cleanup confirmation, and the free space of each volume after.
    MeasureSelection(Vec<JobRequest>),
    /// Writes `[mcp]` in config.toml.
    SetMcp(McpConfig),
    InstallUpdate,
    /// Starts the binary that a newer release installed in place of this process.
    Restart,
    /// Builds the text of the candidates at these paths, and writes it to a file in the folder,
    /// when there is one. [`Loaded::Copied`] brings the text back.
    Copy(CopyText, Vec<String>, Option<PathBuf>),
    /// Sends the text to the clipboard of the terminal with OSC 52. The event loop runs it,
    /// because it writes to the terminal.
    Clipboard(String),
}

/// The text of a selection that `y` and `Y` copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyText {
    /// The prompt for a coding agent.
    Prompt,
    /// One path in each line.
    Paths,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateState {
    Idle,
    Automatic,
    Manual,
    Ready(String),
}

/// A read of the app; its result comes back as [`Loaded`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Load {
    Candidates,
    Caches,
    Rules,
    History,
    Disk,
    Trash,
    Analysis,
    Alerts,
    Children(u32),
    /// The sizes of the open folder and the folders above it.
    Crumbs(u32),
    Mcp,
    Worktrees,
    /// The worktrees after `check_worktree_prs`, which runs `gh`.
    WorktreePrs,
    /// The mounted volumes, for the volume list.
    Volumes,
}

/// The result of a [`Load`].
#[derive(Debug, Clone)]
pub enum Loaded {
    Update(Result<Option<String>, String>),
    Candidates(Vec<Candidate>),
    Caches(Vec<Candidate>),
    Rules(Vec<RuleView>),
    History(Vec<HistoryEntry>),
    Disk(DiskUsage),
    Trash(TrashStatus),
    Analysis(Box<Analysis>),
    Alerts(AlertCheck),
    Children(u32, Vec<TreeEntry>),
    /// `(node, size)` of each folder from the root to an open folder.
    Crumbs(Vec<(u32, u64)>),
    RuleTest(String, RuleTest),
    RuleDetails(Box<RuleDetails>),
    /// The Git state of a path; `None` when it is not in a checkout.
    GitState(String, Option<GitReport>),
    Plan(Plan),
    Mcp(Box<McpPage>),
    Worktrees(Vec<Worktree>),
    Volumes(Vec<Volume>),
    Selection(Vec<JobRequest>, SelectionSize),
    /// The copied text of a selection, and the line for the status bar.
    Copied {
        text: String,
        message: String,
    },
    /// A line for the status bar.
    Info(String),
    Error(String),
}

/// What a confirmation dialog does when the user accepts it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pending {
    Jobs(JobAction, Vec<String>),
    MixedJobs(Vec<JobRequest>),
    /// Empties the Trash of `items` entries; [`Confirm::bytes`] holds its size.
    EmptyTrash {
        items: u64,
    },
    /// Removes the file of a user rule: a custom or proposed rule goes, an override resets.
    DeleteRule {
        id: String,
        origin: RuleOrigin,
    },
    /// Writes this `[mcp]`, which lets an AI client move files to the Trash.
    AllowTrash(McpConfig),
    Quit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Confirm {
    pub pending: Pending,
    pub bytes: u64,
    /// The text typed so far; a permanent delete needs [`DELETE_WORD`].
    pub typed: String,
    /// The sizes of a cleanup and the free space of each volume after it, from
    /// `App::measure_plan`; the footer shows the free space. `None` while it measures.
    pub size: Option<SelectionSize>,
}

impl Confirm {
    pub(crate) fn new(pending: Pending, bytes: u64) -> Self {
        Self {
            pending,
            bytes,
            typed: String::new(),
            size: None,
        }
    }

    /// The jobs of a cleanup confirmation, each with its action.
    fn requests(&self) -> Option<Vec<JobRequest>> {
        match &self.pending {
            Pending::Jobs(
                action @ (JobAction::Trash | JobAction::Delete | JobAction::Command),
                paths,
            ) => Some(
                paths
                    .iter()
                    .map(|path| JobRequest {
                        path: path.clone(),
                        action: *action,
                    })
                    .collect(),
            ),
            Pending::MixedJobs(requests) => Some(requests.clone()),
            _ => None,
        }
    }

    pub fn needs_word(&self) -> bool {
        matches!(
            self.pending,
            Pending::Jobs(JobAction::Delete, _) | Pending::EmptyTrash { .. }
        )
    }
}

#[derive(Debug, Clone)]
pub enum Action {
    Quit,
    Tab(Tab),
    NextTab,
    PrevTab,
    Up,
    Down,
    Enter,
    Back,
    Mark,
    MarkAll,
    MarkSafe,
    MarkStale,
    Group,
    ToggleExpandAll,
    Trash,
    Delete,
    EmptyTrash,
    Command,
    PreferCommand,
    Ignore,
    Protect,
    Filter,
    Sort,
    Rescan,
    Jobs,
    CancelJob,
    Help,
    Update,
    Esc,
    RuleOrigin,
    ApproveRule,
    TestRule,
    EditRule,
    CloneRule,
    DeleteRule,
    NewRule,
    ToggleSystem,
    Uninstall,
    /// Copies the marked candidates, or the selected one, as text.
    Copy(CopyText),
    /// Reads the pull requests of the worktrees with `gh`.
    CheckPrs,
    /// Opens the list of the mounted volumes, to scan one.
    Volumes,
    Mcp(McpSwitch),
    /// A character typed into the filter or a confirmation.
    Input(char),
    Erase,
    Click(u16, u16),
    App(Event),
    Loaded(Loaded),
    Tick,
    PollDisk,
}

/// One folder of the Explorer path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Crumb {
    pub node: u32,
    pub name: String,
    pub size: u64,
}

/// The screen regions of the last render, for the mouse.
#[derive(Debug, Clone, Default)]
pub struct Areas {
    /// The x range of each tab title in the header row.
    pub tabs: Vec<(u16, u16, Tab)>,
    /// The rows of the main list, without its border.
    pub list: Rect,
}

#[derive(Debug)]
pub struct Model {
    pub tab: Tab,
    pub root: String,
    pub scanning: bool,
    pub progress: Option<ScanProgress>,
    /// The previews of the running scan, in the order found.
    pub previews: Vec<Candidate>,
    /// How the last scan ended.
    pub outcome: Option<ScanOutcome>,
    pub summary: Option<ScanSummary>,
    /// The `scanned_at` of the cached tree that the app shows while the scan runs.
    pub cached_at: Option<String>,
    /// The folder that the last scan copied from the scan before it.
    pub grafted: Option<dclean_app::Grafted>,
    pub scan_error: Option<String>,
    pub disk: Option<DiskUsage>,
    /// `None` until the Trash is measured.
    pub trash: Option<TrashStatus>,
    pub crumbs: Vec<Crumb>,
    pub entries: Vec<TreeEntry>,
    pub candidates: Vec<Candidate>,
    /// `None` until the caches are measured.
    pub caches: Option<Vec<Candidate>>,
    pub rules: Option<Vec<RuleView>>,
    /// The details of the rule that Enter opened last; the details pane shows them for that rule.
    pub rule_details: Option<RuleDetails>,
    /// The path of the selected folder whose Git state was read last, and the state once it is
    /// read; the details pane shows it for that path.
    pub git: Option<(String, Option<GitReport>)>,
    /// A read of the Git state runs: the next one starts when it ends, so a fast move of the
    /// selection runs one read at a time.
    pub git_reading: bool,
    /// Shows only the rules of this origin in the Rules tab.
    pub rule_origin: Option<RuleOrigin>,
    pub history: Option<Vec<HistoryEntry>>,
    /// `None` until the history of the cleanups is read, after a scan.
    pub analysis: Option<Box<Analysis>>,
    /// The growth alerts of the last scan, read with the analysis.
    pub alerts: Vec<Alert>,
    /// `None` until the apps are read; the `apps_found` event fills it.
    pub apps: Option<Vec<InstalledApp>>,
    /// The sizes measured so far, `None` until the apps are read.
    pub app_sizes: Option<Vec<AppSize>>,
    /// When the running read of the apps started, and its last progress; `None` when none runs.
    pub apps_run: Option<(Instant, Option<AppsProgress>)>,
    /// Shows the `system` apps in the Apps tab.
    pub show_system: bool,
    /// The last uninstall plan, of the app that Enter opened.
    pub plan: Option<Plan>,
    /// `None` until the MCP tab is read.
    pub mcp: Option<McpPage>,
    /// The linked worktrees of the last scan; `None` until the Worktrees tab reads them.
    pub worktrees: Option<Vec<Worktree>>,
    pub jobs: Vec<Job>,
    /// The marked candidate paths, in the Cleanup and Tool caches tabs.
    pub marked: BTreeSet<String>,
    /// The selected row of each tab, an index into its visible rows.
    pub selected: [usize; Tab::ALL.len()],
    pub job_selected: usize,
    pub jobs_focus: bool,
    pub filter: String,
    pub filtering: bool,
    pub sort: Sort,
    pub group_by: GroupBy,
    pub collapsed_groups: BTreeSet<String>,
    /// Project path -> days unchanged from analysis, for the stale mark preset.
    pub stale_projects: BTreeMap<String, u64>,
    /// Rule ids that only clean via `clean_cmd` and reject Trash/Delete by path.
    pub command_only_rules: BTreeSet<String>,
    pub confirm: Option<Confirm>,
    /// The list of the mounted volumes, open while `Some`; Enter scans the selected one.
    pub volumes: Option<Vec<Volume>>,
    pub volume_selected: usize,
    pub help: bool,
    /// The details pane below 100 columns, opened with Enter.
    pub details: bool,
    pub message: Option<String>,
    pub update_state: UpdateState,
    pub spinner: usize,
    pub ascii: bool,
    pub color: bool,
    /// The home folder, shown as `~` in paths.
    pub home: Option<String>,
    /// The config folder of dclean, where a copy of a selection also goes as a file, because
    /// some terminals ignore OSC 52.
    pub config_dir: Option<PathBuf>,
    pub quit: bool,
    pub areas: Areas,
}

impl Model {
    pub fn new(root: String, ascii: bool, color: bool) -> Self {
        Self {
            tab: Tab::Overview,
            root,
            scanning: false,
            progress: None,
            previews: Vec::new(),
            outcome: None,
            summary: None,
            cached_at: None,
            grafted: None,
            scan_error: None,
            disk: None,
            trash: None,
            crumbs: Vec::new(),
            entries: Vec::new(),
            candidates: Vec::new(),
            caches: None,
            rules: None,
            rule_details: None,
            git: None,
            git_reading: false,
            rule_origin: None,
            history: None,
            apps: None,
            app_sizes: None,
            apps_run: None,
            show_system: false,
            plan: None,
            mcp: None,
            worktrees: None,
            jobs: Vec::new(),
            marked: BTreeSet::new(),
            selected: [0; Tab::ALL.len()],
            job_selected: 0,
            jobs_focus: false,
            filter: String::new(),
            filtering: false,
            sort: Sort::Size,
            group_by: GroupBy::Flat,
            collapsed_groups: BTreeSet::new(),
            stale_projects: BTreeMap::new(),
            analysis: None,
            alerts: Vec::new(),
            command_only_rules: BTreeSet::new(),
            confirm: None,
            volumes: None,
            volume_selected: 0,
            help: false,
            details: false,
            message: None,
            update_state: UpdateState::Idle,
            spinner: 0,
            ascii,
            color,
            home: None,
            config_dir: None,
            quit: false,
            areas: Areas::default(),
        }
    }

    /// The candidates of the Cleanup or the Tool caches tab.
    pub fn list(&self) -> &[Candidate] {
        match self.tab {
            Tab::Caches => self.caches.as_deref().unwrap_or_default(),
            _ => &self.candidates,
        }
    }

    fn matches(&self, text: &str) -> bool {
        self.filter.is_empty() || text.to_lowercase().contains(&self.filter.to_lowercase())
    }

    /// The indices of the rows of the current tab that pass the filter.
    pub fn visible(&self) -> Vec<usize> {
        let keep = |texts: &[&str]| texts.iter().any(|t| self.matches(t));
        let pick = |n: usize, f: &dyn Fn(usize) -> bool| (0..n).filter(|&i| f(i)).collect();
        match self.tab {
            Tab::Overview => (0..self.overview_rows().len()).collect(),
            Tab::Explorer => pick(self.entries.len(), &|i| keep(&[&self.entries[i].name])),
            Tab::Cleanup | Tab::Caches => {
                let list = self.list();
                match self.filter.strip_prefix(ECO_FILTER) {
                    Some(eco) => pick(list.len(), &|i| list[i].ecosystem == eco),
                    None => pick(list.len(), &|i| keep(&[&list[i].path, &list[i].rule_name])),
                }
            }
            Tab::Rules => {
                let rules = self.rules.as_deref().unwrap_or_default();
                pick(rules.len(), &|i| {
                    self.rule_origin.is_none_or(|o| rules[i].origin == o)
                        && keep(&[&rules[i].id, &rules[i].name])
                })
            }
            Tab::History => {
                let history = self.history.as_deref().unwrap_or_default();
                pick(history.len(), &|i| keep(&[&history[i].path]))
            }
            Tab::Apps => {
                let apps = self.apps.as_deref().unwrap_or_default();
                pick(apps.len(), &|i| {
                    let a = &apps[i];
                    (self.show_system || a.scope != Scope::System)
                        && keep(&[&a.name, &a.id, &a.path.to_string_lossy()])
                })
            }
            Tab::Mcp => Vec::new(),
            Tab::Worktrees => {
                let rows = self.worktrees.as_deref().unwrap_or_default();
                pick(rows.len(), &|i| {
                    let w = &rows[i];
                    keep(&[
                        &w.path.to_string_lossy(),
                        w.branch.as_deref().unwrap_or_default(),
                    ])
                })
            }
        }
    }

    pub fn is_grouped_cleanup(&self) -> bool {
        self.tab == Tab::Cleanup && self.group_by != GroupBy::Flat
    }

    /// Groups the visible Cleanup candidates by `self.group_by` and flattens them with
    /// collapsed/expanded state. A project group with Git has a row for each checkout (main or
    /// linked worktree) with its totals, then the candidates of that checkout.
    pub fn cleanup_rows(&self) -> Vec<CleanupRow> {
        struct GroupAcc {
            label: String,
            indices: Vec<usize>,
            /// The checkouts in the order found, each with its candidates.
            checkouts: Vec<(String, Vec<usize>)>,
        }
        let visible = self.visible();
        if self.group_by == GroupBy::Flat {
            return visible.into_iter().map(CleanupRow::Item).collect();
        }
        let list = &self.candidates;
        let row = |key: String, label: String, indices: Vec<usize>| {
            let count = |s: Safety| indices.iter().filter(|&&i| list[i].safety == s).count();
            CleanupRow::Group {
                collapsed: self.collapsed_groups.contains(&key),
                key,
                label,
                total_bytes: indices.iter().map(|&i| list[i].size).sum(),
                safe: count(Safety::Safe),
                caution: count(Safety::Caution),
                dangerous: count(Safety::Dangerous),
                indices,
            }
        };
        let mut map: BTreeMap<String, GroupAcc> = BTreeMap::new();
        for i in visible {
            let c = &list[i];
            let (key, label) = match self.group_by {
                GroupBy::Project => {
                    let key = c.group.key.display().to_string();
                    let label = format!("{} ({key})", c.group.name);
                    (format!("project:{key}"), label)
                }
                GroupBy::Ecosystem => (format!("eco:{}", c.ecosystem), c.ecosystem.clone()),
                GroupBy::Rule => (format!("rule:{}", c.rule_id), c.rule_name.clone()),
                GroupBy::Flat => unreachable!(),
            };
            let entry = map.entry(key).or_insert_with(|| GroupAcc {
                label,
                indices: Vec::new(),
                checkouts: Vec::new(),
            });
            entry.indices.push(i);
            if self.group_by == GroupBy::Project
                && let Some(checkout) = &c.group.checkout
            {
                let path = checkout.display().to_string();
                match entry.checkouts.iter_mut().find(|(p, _)| *p == path) {
                    Some((_, items)) => items.push(i),
                    None => entry.checkouts.push((path, vec![i])),
                }
            }
        }
        let total = |ix: &[usize]| ix.iter().map(|&i| list[i].size).sum::<u64>();
        let mut groups: Vec<_> = map.into_iter().collect();
        groups.sort_by(|a, b| match self.sort {
            Sort::Size => total(&b.1.indices)
                .cmp(&total(&a.1.indices))
                .then_with(|| a.1.label.cmp(&b.1.label)),
            Sort::Name => a.1.label.cmp(&b.1.label),
        });
        let mut rows = Vec::new();
        for (key, acc) in groups {
            let collapsed = self.collapsed_groups.contains(&key);
            rows.push(row(key.clone(), acc.label, acc.indices.clone()));
            if collapsed {
                continue;
            }
            let no_checkouts = acc.checkouts.is_empty();
            for (path, items) in acc.checkouts {
                let checkout = format!("{key}\ncheckout:{path}");
                let shut = self.collapsed_groups.contains(&checkout);
                rows.push(row(checkout, format!("  checkout {path}"), items.clone()));
                if !shut {
                    rows.extend(items.into_iter().map(CleanupRow::Item));
                }
            }
            // The items outside any checkout, as the CLI lists them after the checkouts.
            rows.extend(
                acc.indices
                    .into_iter()
                    .filter(|&i| no_checkouts || list[i].group.checkout.is_none())
                    .map(CleanupRow::Item),
            );
        }
        rows
    }

    pub fn current_cleanup_row(&self) -> Option<CleanupRow> {
        self.cleanup_rows().get(self.sel()).cloned()
    }

    fn row_count(&self) -> usize {
        if self.is_grouped_cleanup() {
            self.cleanup_rows().len()
        } else if self.tab == Tab::Mcp {
            // The MCP tab has no rows: j and k scroll its lines.
            crate::mcp::mcp_text(self).lines.len()
        } else {
            self.visible().len()
        }
    }

    pub fn sel(&self) -> usize {
        self.selected[self.tab.index()]
    }

    /// The index of the selected row in the list of the current tab.
    pub fn current(&self) -> Option<usize> {
        if self.is_grouped_cleanup() {
            match self.current_cleanup_row()? {
                CleanupRow::Item(i) => Some(i),
                CleanupRow::Group { .. } => None,
            }
        } else {
            self.visible().get(self.sel()).copied()
        }
    }

    pub(crate) fn set_sel(&mut self, sel: usize) {
        let n = self.row_count();
        self.selected[self.tab.index()] = sel.min(n.saturating_sub(1));
    }

    /// The candidates that a cleanup acts on: the marked candidates of the current tab, or the
    /// selected one when none is marked, and for a group the items that a bulk selection takes.
    /// A match that its rule only reports is never a target.
    pub fn targets(&self) -> Vec<&Candidate> {
        let list = self.list();
        let mut targets: Vec<&Candidate> = list
            .iter()
            .filter(|c| self.marked.contains(&c.path))
            .collect();
        if targets.is_empty() {
            targets = if self.is_grouped_cleanup() {
                match self.current_cleanup_row() {
                    Some(CleanupRow::Group { indices, .. }) => indices
                        .into_iter()
                        .map(|i| &list[i])
                        .filter(|c| c.bulk_selectable())
                        .collect(),
                    Some(CleanupRow::Item(i)) => vec![&list[i]],
                    None => Vec::new(),
                }
            } else {
                self.current().map(|i| &list[i]).into_iter().collect()
            };
        }
        targets.retain(|c| !c.report_only);
        targets
    }

    fn is_stale(&self, candidate: &Candidate) -> bool {
        const STALE_DAYS: u64 = 30;
        if let Some(project) = &candidate.project
            && let Some(&days) = self.stale_projects.get(project)
        {
            return days >= STALE_DAYS;
        }
        let cutoff = SystemTime::now()
            .checked_sub(Duration::from_secs(STALE_DAYS * 86_400))
            .unwrap_or(SystemTime::UNIX_EPOCH);
        std::fs::symlink_metadata(&candidate.path)
            .and_then(|m| m.modified())
            .is_ok_and(|mtime| mtime <= cutoff)
    }

    pub fn marked_bytes(&self) -> (usize, u64) {
        let list = self.list();
        let marked = list.iter().filter(|c| self.marked.contains(&c.path));
        marked.fold((0, 0), |(n, b), c| (n + 1, b + c.size))
    }

    pub fn active_jobs(&self) -> usize {
        self.jobs.iter().filter(|j| j.state.is_active()).count()
    }

    /// Total reclaimable bytes across project candidates, measured tool caches, and the Trash.
    pub fn reclaimable_bytes(&self) -> u64 {
        let trash = self.trash.as_ref().map_or(0, |t| t.bytes);
        let artifacts = self.summary.as_ref().map_or(0, |s| s.cleanable_bytes);
        let caches: u64 = self
            .caches
            .as_deref()
            .unwrap_or_default()
            .iter()
            .map(Candidate::cleanable_bytes)
            .sum();
        artifacts.saturating_add(caches).saturating_add(trash)
    }

    /// Bytes currently being reclaimed by queued or running jobs.
    pub fn reclaiming_bytes(&self) -> u64 {
        self.jobs
            .iter()
            .filter(|j| j.state.is_active())
            .filter_map(|j| {
                self.candidates
                    .iter()
                    .chain(self.caches.as_deref().unwrap_or_default())
                    .find(|c| c.path == j.path)
                    .map(|c| c.size)
            })
            .sum()
    }

    /// Bytes freed immediately in this session (permanent delete or clean command).
    pub fn freed_immediately(&self) -> u64 {
        self.jobs
            .iter()
            .filter(|j| matches!(j.action, JobAction::Delete | JobAction::Command))
            .map(|j| j.freed_bytes)
            .sum()
    }

    /// Bytes moved to the Trash in this session, pending emptying.
    pub fn pending_in_trash(&self) -> u64 {
        self.jobs
            .iter()
            .filter(|j| {
                matches!(
                    j.action,
                    JobAction::Trash | JobAction::Uninstall | JobAction::Duplicate
                )
            })
            .map(|j| j.freed_bytes)
            .sum()
    }

    pub(crate) fn sort_lists(&mut self) {
        let sort = self.sort;
        let by = |a: &str, b: &str, sa: u64, sb: u64| match sort {
            Sort::Size => sb.cmp(&sa),
            Sort::Name => a.cmp(b),
        };
        self.entries
            .sort_by(|a, b| by(&a.name, &b.name, a.size, b.size));
        self.candidates
            .sort_by(|a, b| by(&a.path, &b.path, a.size, b.size));
        if let Some(caches) = &mut self.caches {
            caches.sort_by(|a, b| by(&a.path, &b.path, a.size, b.size));
        }
        if let Some(mut apps) = self.apps.take() {
            apps.sort_by(|a, b| {
                let (ta, tb) = (self.app_total(a), self.app_total(b));
                by(&a.name.to_lowercase(), &b.name.to_lowercase(), ta, tb)
            });
            self.apps = Some(apps);
        }
    }

    /// Maps a key to an action. The filter and the confirmation take the typed characters.
    pub fn key(&self, key: KeyEvent) -> Option<Action> {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            return Some(Action::Quit);
        }
        if self.confirm.is_some() || self.filtering {
            return match key.code {
                KeyCode::Enter => Some(Action::Enter),
                KeyCode::Esc => Some(Action::Esc),
                KeyCode::Backspace => Some(Action::Erase),
                KeyCode::Char(c) => Some(Action::Input(c)),
                _ => None,
            };
        }
        let rules = self.tab == Tab::Rules && !self.jobs_focus;
        let apps = self.tab == Tab::Apps && !self.jobs_focus;
        let explorer = self.tab == Tab::Explorer && !self.jobs_focus;
        let mcp = self.tab == Tab::Mcp && !self.jobs_focus;
        let worktrees = self.tab == Tab::Worktrees && !self.jobs_focus;
        Some(match key.code {
            KeyCode::Char('P') if worktrees => Action::CheckPrs,
            KeyCode::Char('e') if mcp => Action::Mcp(McpSwitch::Enabled),
            KeyCode::Char('t') if mcp => Action::Mcp(McpSwitch::AllowTrash),
            KeyCode::Char('g') if mcp => Action::Mcp(McpSwitch::GuiLink),
            KeyCode::Char('S') if apps => Action::ToggleSystem,
            KeyCode::Char('u') if apps => Action::Uninstall,
            KeyCode::Char('o') if rules => Action::RuleOrigin,
            KeyCode::Char('A') if rules => Action::ApproveRule,
            KeyCode::Char('t') if rules => Action::TestRule,
            KeyCode::Char('e') if rules => Action::EditRule,
            KeyCode::Char('C') if rules => Action::CloneRule,
            KeyCode::Char('D') if rules => Action::DeleteRule,
            KeyCode::Char('n') if explorer => Action::NewRule,
            KeyCode::Char('q') => Action::Quit,
            KeyCode::Char('U') => Action::Update,
            KeyCode::Char(c @ '1'..='9') => Action::Tab(Tab::ALL[c as usize - '1' as usize]),
            KeyCode::Tab => Action::NextTab,
            KeyCode::BackTab => Action::PrevTab,
            KeyCode::Char('k') | KeyCode::Up => Action::Up,
            KeyCode::Char('j') | KeyCode::Down => Action::Down,
            KeyCode::Enter | KeyCode::Char('l') | KeyCode::Right => Action::Enter,
            KeyCode::Char('h') | KeyCode::Left | KeyCode::Backspace => Action::Back,
            KeyCode::Char(' ') => Action::Mark,
            KeyCode::Char('a') => Action::MarkAll,
            KeyCode::Char('S') => Action::MarkSafe,
            KeyCode::Char('T') => Action::MarkStale,
            KeyCode::Char('g') => Action::Group,
            KeyCode::Char('e') => Action::ToggleExpandAll,
            KeyCode::Char('d') => Action::Trash,
            KeyCode::Char('D') => Action::Delete,
            KeyCode::Char('E') => Action::EmptyTrash,
            KeyCode::Char('x') => Action::Command,
            KeyCode::Char('X') => Action::PreferCommand,
            KeyCode::Char('i') => Action::Ignore,
            KeyCode::Char('p') => Action::Protect,
            KeyCode::Char('y') => Action::Copy(CopyText::Prompt),
            KeyCode::Char('Y') => Action::Copy(CopyText::Paths),
            KeyCode::Char('/') => Action::Filter,
            KeyCode::Char('s') => Action::Sort,
            KeyCode::Char('r') => Action::Rescan,
            KeyCode::Char('v') => Action::Volumes,
            KeyCode::Char('J') => Action::Jobs,
            KeyCode::Char('c') => Action::CancelJob,
            KeyCode::Char('?') => Action::Help,
            KeyCode::Esc => Action::Esc,
            _ => return None,
        })
    }

    /// Maps a mouse event to an action.
    pub fn mouse(&self, mouse: MouseEvent) -> Option<Action> {
        match mouse.kind {
            MouseEventKind::ScrollUp => Some(Action::Up),
            MouseEventKind::ScrollDown => Some(Action::Down),
            MouseEventKind::Down(MouseButton::Left) => Some(Action::Click(mouse.column, mouse.row)),
            _ => None,
        }
    }

    /// Changes the state for `action`, and reads the Git state of the folder that is selected
    /// after it, once for each path and one read at a time.
    pub fn update(&mut self, action: Action) -> Vec<Effect> {
        let mut effects = self.step(action);
        if !self.git_reading
            && let Some(path) = self.git_path()
            && self.git.as_ref().is_none_or(|(p, _)| *p != path)
        {
            self.git = Some((path.clone(), None));
            self.git_reading = true;
            effects.push(Effect::GitState(path));
        }
        effects
    }

    /// The path of the selected folder of the Explorer or of the selected candidate of Cleanup,
    /// whose Git state the details pane shows.
    pub fn git_path(&self) -> Option<String> {
        if self.jobs_focus {
            return None;
        }
        match (self.tab, self.current()) {
            (Tab::Explorer, Some(i)) => {
                let mut path: PathBuf = self.crumbs.iter().map(|c| c.name.as_str()).collect();
                path.push(&self.entries[i].name);
                Some(path.display().to_string())
            }
            (Tab::Cleanup, Some(i)) => Some(self.list()[i].path.clone()),
            _ => None,
        }
    }

    fn step(&mut self, action: Action) -> Vec<Effect> {
        if !matches!(
            action,
            Action::Tick | Action::PollDisk | Action::App(_) | Action::Loaded(_)
        ) {
            self.message = None;
        }
        if self.confirm.is_some()
            && !matches!(
                action,
                Action::Tick | Action::PollDisk | Action::App(_) | Action::Loaded(_)
            )
        {
            return self.update_confirm(action);
        }
        if self.filtering
            && matches!(
                action,
                Action::Input(_) | Action::Erase | Action::Enter | Action::Esc
            )
        {
            match action {
                Action::Input(c) => self.filter.push(c),
                Action::Erase => {
                    self.filter.pop();
                }
                Action::Esc => {
                    self.filter.clear();
                    self.filtering = false;
                }
                _ => self.filtering = false,
            }
            self.set_sel(0);
            return Vec::new();
        }
        if self.volumes.is_some()
            && !matches!(
                action,
                Action::Tick | Action::PollDisk | Action::App(_) | Action::Loaded(_)
            )
        {
            return self.update_volumes(action);
        }
        if self.help
            && !matches!(
                action,
                Action::Tick | Action::PollDisk | Action::App(_) | Action::Loaded(_)
            )
        {
            self.help = false;
            if matches!(action, Action::Help | Action::Esc) {
                return Vec::new();
            }
        }
        match action {
            Action::Quit if self.active_jobs() > 0 => {
                self.confirm = Some(Confirm::new(Pending::Quit, 0));
            }
            Action::Quit => self.quit = true,
            Action::Tab(tab) => return self.switch(tab),
            Action::NextTab => {
                return self.switch(Tab::ALL[(self.tab.index() + 1) % Tab::ALL.len()]);
            }
            Action::PrevTab => {
                let back = Tab::ALL.len() - 1;
                return self.switch(Tab::ALL[(self.tab.index() + back) % Tab::ALL.len()]);
            }
            Action::Up if self.jobs_focus => {
                self.job_selected = self.job_selected.saturating_sub(1)
            }
            Action::Down if self.jobs_focus => {
                self.job_selected = (self.job_selected + 1).min(self.jobs.len().saturating_sub(1));
            }
            Action::Up => self.set_sel(self.sel().saturating_sub(1)),
            Action::Down => self.set_sel(self.sel() + 1),
            Action::Enter => return self.enter(),
            Action::Back if self.tab == Tab::Explorer && self.crumbs.len() > 1 => {
                self.crumbs.pop();
                self.filter.clear();
                return self.open_top();
            }
            Action::Back if self.is_grouped_cleanup() => {
                if let Some(CleanupRow::Group { key, .. }) = self.current_cleanup_row() {
                    self.collapsed_groups.insert(key);
                    self.set_sel(self.sel());
                }
            }
            Action::Back => {}
            Action::Mark => return self.mark(),
            Action::MarkAll => {
                self.mark_visible(|_, _| true);
            }
            Action::MarkSafe => {
                self.mark_visible(|_, c| c.safety == Safety::Safe);
            }
            Action::MarkStale => {
                if self.mark_visible(Self::is_stale) {
                    self.message = Some("no stale (>30d) candidates visible".into());
                }
            }
            Action::Group if self.tab == Tab::Cleanup => {
                self.group_by = self.group_by.next();
                self.collapsed_groups.clear();
                self.set_sel(0);
            }
            Action::Group => {}
            Action::ToggleExpandAll if self.is_grouped_cleanup() => {
                let all_keys: BTreeSet<String> = self
                    .cleanup_rows()
                    .into_iter()
                    .filter_map(|row| match row {
                        CleanupRow::Group { key, .. } => Some(key),
                        CleanupRow::Item(_) => None,
                    })
                    .collect();
                if self.collapsed_groups.is_empty() {
                    self.collapsed_groups = all_keys;
                } else {
                    self.collapsed_groups.clear();
                }
                self.set_sel(0);
            }
            Action::ToggleExpandAll => {}
            Action::Trash => {
                self.ask(JobAction::Trash);
                return self.measure_confirm();
            }
            Action::Delete => {
                self.ask(JobAction::Delete);
                return self.measure_confirm();
            }
            Action::EmptyTrash => self.ask_empty_trash(),
            Action::RuleOrigin => self.next_rule_origin(),
            Action::CheckPrs => {
                self.message = Some("Reading the pull requests with gh.".into());
                return vec![Effect::Load(Load::WorktreePrs)];
            }
            Action::ApproveRule => return self.approve_rule(),
            Action::TestRule => return self.rule_effect(Effect::TestRule),
            Action::EditRule => return self.edit_rule(false),
            Action::CloneRule => return self.edit_rule(true),
            Action::DeleteRule => self.ask_delete_rule(),
            Action::NewRule => return self.new_rule(),
            Action::ToggleSystem => self.toggle_system(),
            Action::Uninstall => self.ask_uninstall(),
            Action::Mcp(switch) => return self.mcp_switch(switch),
            Action::Command => {
                self.ask(JobAction::Command);
                return self.measure_confirm();
            }
            Action::PreferCommand => {
                self.ask_prefer_command();
                return self.measure_confirm();
            }
            Action::Ignore => return self.exclude_targets(ExcludeKind::Ignore),
            Action::Copy(text) => return self.copy_targets(text),
            Action::Protect => return self.exclude_targets(ExcludeKind::Protect),
            Action::Filter if self.tab != Tab::Overview => self.filtering = true,
            Action::Filter => {}
            Action::Sort => {
                self.sort = match self.sort {
                    Sort::Size => Sort::Name,
                    Sort::Name => Sort::Size,
                };
                self.sort_lists();
            }
            Action::Rescan => return self.scan(self.root.clone()),
            Action::Volumes => return vec![Effect::Load(Load::Volumes)],
            Action::Jobs => {
                self.jobs_focus = !self.jobs_focus && !self.jobs.is_empty();
                self.job_selected = self.job_selected.min(self.jobs.len().saturating_sub(1));
            }
            Action::CancelJob => {
                if let Some(job) = self.jobs.get(self.job_selected).filter(|_| self.jobs_focus) {
                    return vec![Effect::CancelJob(job.id)];
                }
            }
            Action::Help => self.help = true,
            Action::Update => match self.update_state {
                UpdateState::Ready(_) => return vec![Effect::Restart],
                UpdateState::Idle => {
                    self.update_state = UpdateState::Manual;
                    return vec![Effect::InstallUpdate];
                }
                UpdateState::Automatic | UpdateState::Manual => {
                    self.update_state = UpdateState::Manual
                }
            },
            Action::Esc if self.details => self.details = false,
            Action::Esc if self.jobs_focus => self.jobs_focus = false,
            Action::Esc if !self.filter.is_empty() => {
                self.filter.clear();
                self.set_sel(0);
            }
            Action::Esc if self.scanning => return vec![Effect::CancelScan],
            Action::Esc | Action::Input(_) | Action::Erase => {}
            Action::Click(x, y) => return self.click(x, y),
            Action::App(event) => {
                let effects = self.event(event);
                self.set_sel(self.sel());
                return effects;
            }
            Action::Loaded(Loaded::Copied { text, message }) => {
                self.message = Some(message);
                return vec![Effect::Clipboard(text)];
            }
            Action::Loaded(loaded) => self.loaded(loaded),
            Action::Tick => self.spinner = self.spinner.wrapping_add(1),
            Action::PollDisk => return vec![Effect::Load(Load::Disk)],
        }
        Vec::new()
    }

    pub(crate) fn switch(&mut self, tab: Tab) -> Vec<Effect> {
        if tab != self.tab {
            self.filter.clear();
            self.details = false;
        }
        self.tab = tab;
        self.jobs_focus = false;
        // The tab can have changed while it was hidden.
        self.set_sel(self.sel());
        let load = match tab {
            Tab::Caches if self.caches.is_none() && self.summary.is_some() => Some(Load::Caches),
            Tab::Rules if self.rules.is_none() => Some(Load::Rules),
            Tab::History => Some(Load::History),
            Tab::Mcp => Some(Load::Mcp),
            Tab::Worktrees if self.worktrees.is_none() && self.summary.is_some() => {
                Some(Load::Worktrees)
            }
            // The sizes take a while: the list shows first, the sizes follow.
            Tab::Apps if self.apps.is_none() => return vec![Effect::StartApps],
            _ => None,
        };
        load.map(Effect::Load).into_iter().collect()
    }

    fn enter(&mut self) -> Vec<Effect> {
        if self.tab == Tab::Overview {
            return self.open_overview_row();
        }
        if self.tab == Tab::Explorer
            && let Some(e) = self.current().map(|i| &self.entries[i])
            && e.is_dir
            && e.descendants > 0
        {
            self.crumbs.push(Crumb {
                node: e.node,
                name: e.name.clone(),
                size: e.size,
            });
            self.filter.clear();
            return self.open_top();
        }
        if self.is_grouped_cleanup()
            && let Some(CleanupRow::Group { key, .. }) = self.current_cleanup_row()
        {
            if !self.collapsed_groups.remove(&key) {
                self.collapsed_groups.insert(key);
            }
            self.set_sel(self.sel());
            return Vec::new();
        }
        if self.tab == Tab::Apps {
            return self.open_plan();
        }
        self.details = !self.details;
        if self.tab == Tab::Rules {
            return self.rule_effect(Effect::RuleDetails);
        }
        Vec::new()
    }

    fn open_top(&mut self) -> Vec<Effect> {
        self.entries.clear();
        // The scan can end while another tab shows.
        self.selected[Tab::Explorer.index()] = 0;
        self.crumbs
            .last()
            .map(|c| Effect::Load(Load::Children(c.node)))
            .into_iter()
            .collect()
    }

    /// Toggles the mark of the visible candidates that a bulk selection takes and `keep` accepts,
    /// in the Cleanup and Tool caches tabs. Returns true when none matched.
    fn mark_visible(&mut self, keep: impl Fn(&Self, &Candidate) -> bool) -> bool {
        if !matches!(self.tab, Tab::Cleanup | Tab::Caches) {
            return false;
        }
        let list = self.list();
        let paths: Vec<String> = self
            .visible()
            .iter()
            .map(|&i| &list[i])
            .filter(|c| c.bulk_selectable() && keep(self, c))
            .map(|c| c.path.clone())
            .collect();
        self.toggle_mark_paths(&paths);
        paths.is_empty()
    }

    fn toggle_mark_paths(&mut self, paths: &[String]) {
        if paths.is_empty() {
            return;
        }
        if paths.iter().all(|p| self.marked.contains(p)) {
            for p in paths {
                self.marked.remove(p);
            }
        } else {
            self.marked.extend(paths.iter().cloned());
        }
    }

    fn mark(&mut self) -> Vec<Effect> {
        match self.tab {
            Tab::Cleanup if self.is_grouped_cleanup() => match self.current_cleanup_row() {
                Some(CleanupRow::Group { indices, .. }) => {
                    let paths: Vec<String> = indices
                        .into_iter()
                        .map(|i| &self.candidates[i])
                        .filter(|c| c.bulk_selectable())
                        .map(|c| c.path.clone())
                        .collect();
                    self.toggle_mark_paths(&paths);
                }
                Some(CleanupRow::Item(i)) => {
                    let path = self.candidates[i].path.clone();
                    if !self.marked.remove(&path) {
                        self.marked.insert(path);
                    }
                    self.set_sel(self.sel() + 1);
                }
                None => {}
            },
            Tab::Cleanup | Tab::Caches => {
                if let Some(i) = self.current() {
                    let path = self.list()[i].path.clone();
                    if !self.marked.remove(&path) {
                        self.marked.insert(path);
                    }
                    self.set_sel(self.sel() + 1);
                }
            }
            Tab::Rules => {
                if let Some(rule) = self.current().and_then(|i| self.rules.as_deref()?.get(i)) {
                    return vec![Effect::SetRule(rule.id.clone(), !rule.enabled)];
                }
            }
            _ => {}
        }
        Vec::new()
    }

    /// Copies the targets of the Cleanup or the Tool caches tab as `text`.
    fn copy_targets(&mut self, text: CopyText) -> Vec<Effect> {
        if !matches!(self.tab, Tab::Cleanup | Tab::Caches) {
            return Vec::new();
        }
        let paths: Vec<String> = self.targets().iter().map(|c| c.path.clone()).collect();
        if paths.is_empty() {
            self.message = Some("nothing to copy: mark a candidate first".into());
            return Vec::new();
        }
        vec![Effect::Copy(text, paths, self.config_dir.clone())]
    }

    fn exclude_targets(&mut self, kind: ExcludeKind) -> Vec<Effect> {
        if !matches!(self.tab, Tab::Cleanup | Tab::Caches) {
            return Vec::new();
        }
        let targets = self.targets();
        if targets.is_empty() {
            return Vec::new();
        }
        let mut unique = BTreeSet::new();
        let mut deselect = Vec::new();
        for c in targets {
            match kind {
                ExcludeKind::Ignore => {
                    unique.insert(c.path.clone());
                    deselect.push(c.path.clone());
                }
                ExcludeKind::Protect => {
                    if let Some(project) = &c.project {
                        unique.insert(project.clone());
                        deselect.push(c.path.clone());
                    }
                }
            }
        }
        if unique.is_empty() {
            self.message = Some("no project folder to protect for these items".into());
            return Vec::new();
        }
        for path in deselect {
            self.marked.remove(&path);
        }
        let count = unique.len();
        self.message = Some(match kind {
            ExcludeKind::Ignore => format!("ignored {count} folder(s)"),
            ExcludeKind::Protect => format!("protected {count} project(s)"),
        });
        vec![Effect::Exclude(
            unique.into_iter().map(|path| (path, kind)).collect(),
        )]
    }

    /// Measures the jobs of an open cleanup confirmation, and the free space after them.
    fn measure_confirm(&self) -> Vec<Effect> {
        self.confirm
            .as_ref()
            .and_then(Confirm::requests)
            .map(Effect::MeasureSelection)
            .into_iter()
            .collect()
    }

    /// Opens the confirmation of a cleanup, with the size to free.
    fn ask(&mut self, action: JobAction) {
        if !matches!(self.tab, Tab::Cleanup | Tab::Caches) {
            return;
        }
        let mut targets = self.targets();
        let report_only = self
            .current()
            .and_then(|i| self.list().get(i))
            .is_some_and(|c| c.report_only);
        if targets.is_empty() && report_only {
            self.message = Some("report only: dclean never cleans this folder".into());
            return;
        }
        if action == JobAction::Command {
            targets.retain(|c| c.clean_cmd.is_some());
            if targets.is_empty() {
                self.message = Some("no clean command for this rule".into());
                return;
            }
        }
        if targets.is_empty() {
            return;
        }
        if action == JobAction::Trash
            && targets
                .iter()
                .any(|c| self.command_only_rules.contains(&c.rule_id))
        {
            self.ask_mixed_trash();
            return;
        }
        let paths = targets.iter().map(|c| c.path.clone()).collect();
        let bytes = targets.iter().map(|c| c.size).sum();
        self.confirm = Some(Confirm::new(Pending::Jobs(action, paths), bytes));
    }

    fn ask_mixed_trash(&mut self) {
        let targets = self.targets();
        let mut requests = Vec::new();
        let mut bytes = 0u64;
        let mut skipped = 0usize;
        for c in targets {
            let is_cmd_only = self.command_only_rules.contains(&c.rule_id);
            if is_cmd_only && c.clean_cmd.is_none() {
                skipped += 1;
                continue;
            }
            let action = if is_cmd_only {
                JobAction::Command
            } else {
                JobAction::Trash
            };
            requests.push(JobRequest {
                path: c.path.clone(),
                action,
            });
            bytes = bytes.saturating_add(c.size);
        }
        if requests.is_empty() {
            self.message = Some("command-only items cannot be moved to Trash".into());
            return;
        }
        if skipped > 0 {
            self.message = Some(format!(
                "skipped {skipped} command-only item(s) that have no clean command"
            ));
        }
        self.confirm = Some(Confirm::new(Pending::MixedJobs(requests), bytes));
    }

    /// Cleans targets preferring each rule's official `clean_cmd`, falling back to Trash.
    fn ask_prefer_command(&mut self) {
        if !matches!(self.tab, Tab::Cleanup | Tab::Caches) {
            return;
        }
        let targets = self.targets();
        if targets.is_empty() {
            return;
        }
        let mut requests = Vec::new();
        let mut bytes = 0u64;
        for c in targets {
            if c.clean_cmd.is_some() {
                requests.push(JobRequest {
                    path: c.path.clone(),
                    action: JobAction::Command,
                });
                bytes = bytes.saturating_add(c.size);
            } else if !self.command_only_rules.contains(&c.rule_id) {
                requests.push(JobRequest {
                    path: c.path.clone(),
                    action: JobAction::Trash,
                });
                bytes = bytes.saturating_add(c.size);
            }
        }
        if requests.is_empty() {
            self.message = Some("no cleanable items in selection".into());
            return;
        }
        self.confirm = Some(Confirm::new(Pending::MixedJobs(requests), bytes));
    }

    /// Starts a scan of `root`.
    fn scan(&mut self, root: String) -> Vec<Effect> {
        self.scanning = true;
        self.previews.clear();
        vec![Effect::Scan(Some(root))]
    }

    /// Handles a key while the volume list is open: move, scan the selected volume, or close.
    fn update_volumes(&mut self, action: Action) -> Vec<Effect> {
        let count = self.volumes.as_ref().map_or(0, Vec::len);
        match action {
            Action::Up => self.volume_selected = self.volume_selected.saturating_sub(1),
            Action::Down => {
                self.volume_selected = (self.volume_selected + 1).min(count.saturating_sub(1));
            }
            Action::Enter => {
                let picked = self.volumes.take().and_then(|mut list| {
                    (self.volume_selected < list.len())
                        .then(|| list.swap_remove(self.volume_selected).mount)
                });
                if let Some(mount) = picked {
                    self.root = mount.clone();
                    return self.scan(mount);
                }
            }
            Action::Esc | Action::Volumes => self.volumes = None,
            Action::Quit => {
                self.volumes = None;
                return self.step(Action::Quit);
            }
            _ => {}
        }
        Vec::new()
    }

    fn update_confirm(&mut self, action: Action) -> Vec<Effect> {
        let Some(confirm) = &mut self.confirm else {
            return Vec::new();
        };
        let accept = match action {
            Action::Quit if matches!(confirm.pending, Pending::Quit) => true,
            Action::Esc | Action::Quit => {
                self.confirm = None;
                return Vec::new();
            }
            Action::Erase => {
                confirm.typed.pop();
                return Vec::new();
            }
            Action::Input(c) if confirm.needs_word() => {
                confirm.typed.push(c);
                return Vec::new();
            }
            Action::Input('y' | 'Y') => true,
            Action::Input(_) => {
                self.confirm = None;
                return Vec::new();
            }
            Action::Enter => !confirm.needs_word() || confirm.typed == DELETE_WORD,
            _ => return Vec::new(),
        };
        if !accept {
            self.message = Some(format!(
                "type \"{DELETE_WORD}\" to delete permanently, or Esc"
            ));
            return Vec::new();
        }
        let Some(confirm) = self.confirm.take() else {
            return Vec::new();
        };
        match confirm.pending {
            Pending::Quit => {
                self.quit = true;
                Vec::new()
            }
            Pending::Jobs(action, paths) => {
                for path in &paths {
                    self.marked.remove(path);
                }
                vec![Effect::Jobs(
                    paths
                        .into_iter()
                        .map(|path| JobRequest { path, action })
                        .collect(),
                )]
            }
            Pending::MixedJobs(requests) => {
                for req in &requests {
                    self.marked.remove(&req.path);
                }
                vec![Effect::Jobs(requests)]
            }
            Pending::EmptyTrash { .. } => vec![Effect::Jobs(vec![JobRequest {
                path: String::new(),
                action: JobAction::EmptyTrash,
            }])],
            Pending::DeleteRule { id, .. } => vec![Effect::DeleteRule(id)],
            Pending::AllowTrash(config) => vec![Effect::SetMcp(config)],
        }
    }

    /// Asks before the Trash is emptied, or says why it cannot be.
    fn ask_empty_trash(&mut self) {
        match &self.trash {
            None => self.message = Some("the Trash is not measured yet".into()),
            Some(t) if !t.accessible => {
                self.message =
                    Some("dclean cannot read the Trash: give the terminal Full Disk Access".into());
            }
            Some(t) if t.items == 0 => self.message = Some("the Trash is empty".into()),
            Some(t) => {
                self.confirm = Some(Confirm::new(
                    Pending::EmptyTrash { items: t.items },
                    t.bytes,
                ));
            }
        }
    }

    fn click(&mut self, x: u16, y: u16) -> Vec<Effect> {
        if y == 0 {
            let tab = self
                .areas
                .tabs
                .iter()
                .find(|(from, to, _)| (*from..*to).contains(&x));
            return match tab {
                Some(&(_, _, tab)) => self.switch(tab),
                None => Vec::new(),
            };
        }
        let list = self.areas.list;
        if list.contains((x, y).into()) {
            let offset = crate::ui::offset(self.sel(), list.height);
            self.set_sel(offset + usize::from(y - list.y));
        }
        Vec::new()
    }

    fn event(&mut self, event: Event) -> Vec<Effect> {
        match event {
            Event::ScanProgress(p) => {
                self.scanning = true;
                self.progress = Some(p);
                Vec::new()
            }
            Event::ScanFound(c) => {
                self.scanning = true;
                self.previews.push(*c);
                Vec::new()
            }
            Event::ScanEnded(state) => {
                self.cached_at = None;
                self.scanning = state.scanning;
                self.root = state.root;
                self.summary = state.summary;
                self.grafted = state.grafted;
                self.scan_error = state.error;
                self.outcome = state.outcome;
                self.progress = None;
                self.previews.clear();
                self.caches = None;
                self.rules = None;
                self.worktrees = None;
                self.marked.clear();
                if self.summary.is_none() {
                    // The app dropped the tree when the scan started.
                    self.candidates.clear();
                    self.crumbs.clear();
                    self.entries.clear();
                    return vec![Effect::Load(Load::Disk)];
                }
                let size = self.summary.as_ref().map_or(0, |s| s.total_bytes);
                self.crumbs = vec![Crumb {
                    node: 0,
                    name: self.root.clone(),
                    size,
                }];
                let mut effects = self.open_top();
                effects.extend([
                    Effect::Load(Load::Candidates),
                    Effect::Load(Load::Disk),
                    Effect::Load(Load::Trash),
                    Effect::Load(Load::Analysis),
                    Effect::Load(Load::Alerts),
                ]);
                effects.extend(self.switch(self.tab));
                effects
            }
            Event::StateUpdated(state) => {
                self.cached_at = state.imported.filter(|i| i.cached).map(|i| i.scanned_at);
                self.scanning = state.scanning;
                self.root = state.root;
                self.summary = state.summary;
                self.grafted = state.grafted;
                self.scan_error = state.error;
                if self.cached_at.is_some() {
                    // The cached tree of the root: the explorer opens it at the top.
                    let size = self.summary.as_ref().map_or(0, |s| s.total_bytes);
                    self.crumbs = vec![Crumb {
                        node: 0,
                        name: self.root.clone(),
                        size,
                    }];
                    return self.open_top();
                }
                if let (Some(root), Some(s)) = (self.crumbs.first_mut(), &self.summary)
                    && root.node == 0
                {
                    root.size = s.total_bytes;
                }
                Vec::new()
            }
            Event::UpdateReady(version) => {
                self.update_state = UpdateState::Ready(version);
                Vec::new()
            }
            Event::JobUpdated(job) => {
                let ended = !job.state.is_active();
                let id = job.id;
                match self.jobs.iter_mut().find(|j| j.id == job.id) {
                    Some(j) => *j = job,
                    None => self.jobs.push(job),
                }
                if !ended {
                    return Vec::new();
                }
                let job = self.jobs.iter().find(|j| j.id == id).cloned();
                // A cleanup changes the candidates, the tree, the free space, and the history.
                let mut effects = vec![
                    Effect::Load(Load::Candidates),
                    Effect::Load(Load::Disk),
                    Effect::Load(Load::Trash),
                ];
                if let Some(c) = self.crumbs.last() {
                    effects.extend([
                        Effect::Load(Load::Children(c.node)),
                        Effect::Load(Load::Crumbs(c.node)),
                    ]);
                }
                if self.caches.is_some() {
                    effects.push(Effect::Load(Load::Caches));
                }
                if self.rules.is_some() {
                    effects.push(Effect::Load(Load::Rules));
                }
                if self.history.is_some() {
                    effects.push(Effect::Load(Load::History));
                }
                if self.apps.is_some() && job.is_some_and(|j| j.action == JobAction::Uninstall) {
                    self.plan = None;
                    effects.push(Effect::StartApps);
                }
                effects
            }
            // ponytail: the TUI has no duplicates view, so it shows no find progress; read it here
            // when one comes.
            Event::GuiCommand(_) | Event::DuplicatesProgress(_) => Vec::new(),
            e @ (Event::AppsStarted(_)
            | Event::AppsFound(_)
            | Event::AppsProgress(_)
            | Event::AppsEnded(_)) => {
                self.apps_event(e);
                Vec::new()
            }
        }
    }

    fn loaded(&mut self, loaded: Loaded) {
        match loaded {
            Loaded::Update(result) => {
                let manual = self.update_state == UpdateState::Manual;
                self.update_state = UpdateState::Idle;
                match result {
                    Ok(Some(version)) => self.update_state = UpdateState::Ready(version),
                    Ok(None) if manual => self.message = Some("dclean is up to date".into()),
                    Ok(None) => {}
                    Err(reason) => self.message = Some(format!("Update failed: {reason}")),
                }
            }
            Loaded::Candidates(c) => {
                self.candidates = c;
                if let Some(summary) = &mut self.summary {
                    summary.cleanable_bytes =
                        self.candidates.iter().map(Candidate::cleanable_bytes).sum();
                    summary.candidates = self.candidates.len() as u64;
                }
            }
            Loaded::Caches(c) => self.caches = Some(c),
            Loaded::Worktrees(w) => {
                self.worktrees = Some(w);
                self.message = None;
            }
            Loaded::Rules(r) => {
                self.rules = Some(r);
                self.rule_details = None;
            }
            Loaded::RuleDetails(d) => self.rule_details = Some(*d),
            Loaded::GitState(path, state) => {
                self.git_reading = false;
                if let Some((p, slot)) = &mut self.git
                    && *p == path
                {
                    *slot = state;
                }
            }
            Loaded::History(h) => self.history = Some(h),
            Loaded::Disk(d) => self.disk = Some(d),
            Loaded::Volumes(list) if list.is_empty() => {
                self.message = Some("no volumes found".into());
            }
            Loaded::Volumes(list) => {
                self.volumes = Some(list);
                self.volume_selected = 0;
            }
            Loaded::Trash(t) => self.trash = Some(t),
            Loaded::Analysis(a) => {
                self.stale_projects = a
                    .stale
                    .iter()
                    .map(|s| (s.project.clone(), u64::from(s.days_unchanged)))
                    .collect();
                self.analysis = Some(a);
            }
            // A late answer for a folder that is no longer open is dropped.
            Loaded::Children(node, entries)
                if self.crumbs.last().is_some_and(|c| c.node == node) =>
            {
                self.entries = entries;
            }
            Loaded::Children(..) => {}
            Loaded::Crumbs(sizes) => {
                for crumb in &mut self.crumbs {
                    if let Some(&(_, size)) = sizes.iter().find(|(node, _)| *node == crumb.node) {
                        crumb.size = size;
                    }
                }
            }
            Loaded::Alerts(check) => self.alerts = check.alerts,
            Loaded::Plan(plan) => self.plan = Some(plan),
            Loaded::Mcp(page) => self.mcp = Some(*page),
            // A late answer for a confirmation that is no longer open is dropped.
            Loaded::Selection(requests, size) => {
                if let Some(c) = &mut self.confirm
                    && c.requests().as_ref() == Some(&requests)
                {
                    c.bytes = size.size;
                    c.size = Some(size);
                }
            }
            Loaded::RuleTest(id, test) => {
                self.message = Some(crate::rules::describe_test(&id, &test));
            }
            Loaded::Info(text) | Loaded::Error(text) => self.message = Some(text),
            // `update` takes it, because it starts an effect.
            Loaded::Copied { .. } => {}
        }
        self.sort_lists();
        self.set_sel(self.sel());
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use dclean_app::{AppState, GroupSource, JobState, ProjectGroup, RuleKind};
    use dclean_core::Safety;

    pub fn candidate(path: &str, rule: &str, size: u64, cmd: Option<&str>) -> Candidate {
        Candidate {
            path: path.into(),
            size,
            logical_bytes: size,
            reclaimable_bytes: size,
            estimated: false,
            size_notes: Vec::new(),
            rule_id: rule.to_lowercase(),
            rule_name: rule.into(),
            ecosystem: rule.into(),
            safety: Safety::Safe,
            marker: None,
            clean_cmd: cmd.map(Into::into),
            docs_url: None,
            manual_cmd: None,
            items: Vec::new(),
            restore: "npm install".into(),
            report_only: false,
            project: None,
            group: folder_group(path),
            guard: None,
        }
    }

    /// The group without Git of a candidate at `path`: its parent folder.
    pub fn folder_group(path: &str) -> ProjectGroup {
        let key = std::path::Path::new(path).parent().unwrap().to_path_buf();
        ProjectGroup {
            name: key.file_name().unwrap().to_string_lossy().into(),
            key,
            source: GroupSource::Folder,
            checkout: None,
            reason: None,
        }
    }

    pub fn entry(node: u32, name: &str, size: u64, descendants: u32) -> TreeEntry {
        TreeEntry {
            node,
            name: name.into(),
            size,
            is_dir: descendants > 0,
            descendants,
            cleanable_bytes: 0,
            ecosystem: None,
            files: 0,
            newest_mtime: None,
        }
    }

    pub fn job(id: u32, state: JobState) -> Job {
        Job {
            id,
            path: "/home/u/code/web/node_modules".into(),
            action: JobAction::Trash,
            state,
            freed_bytes: if state == JobState::Done {
                2_254_857_830
            } else {
                0
            },
            error: None,
            output: Vec::new(),
        }
    }

    pub fn rule(id: &str, enabled: bool) -> RuleView {
        RuleView {
            id: id.into(),
            name: id.into(),
            summary: "Matches node_modules folders next to package.json; safe.".into(),
            safety_note: "The tool creates it again by itself on the next build or install.".into(),
            description: None,
            ecosystem: "Node.js".into(),
            safety: Safety::Safe,
            kind: RuleKind::Project,
            markers: vec!["package.json".into()],
            dirs: vec!["node_modules".into()],
            paths: Vec::new(),
            clean_cmd: None,
            docs_url: None,
            manual_cmd: None,
            items: Vec::new(),
            restore: "npm install".into(),
            enabled,
            min_age_days: 0,
            min_size: 0,
            keep_newest: 0,
            command_only: false,
            origin: RuleOrigin::Builtin,
            file: None,
            report_only: false,
            disposition: None,
            found_bytes: 0,
            found_count: 0,
            state: dclean_app::RuleState::NoMatch,
            state_reason: "the last scan found no match".into(),
        }
    }

    /// A rule from a file in rules.d.
    fn user_rule(id: &str, origin: RuleOrigin) -> RuleView {
        RuleView {
            origin,
            file: Some(format!("{id}.toml")),
            ..rule(id, origin != RuleOrigin::Proposed)
        }
    }

    fn on_rules(rules: Vec<RuleView>) -> Model {
        let mut m = Model::new("/home/u".into(), true, false);
        m.update(Action::Tab(Tab::Rules));
        m.update(Action::Loaded(Loaded::Rules(rules)));
        m
    }

    pub(crate) fn installed(id: &str, scope: Scope) -> InstalledApp {
        InstalledApp {
            id: id.into(),
            name: id.into(),
            version: None,
            path: format!("/Applications/{id}.app").into(),
            source: dclean_apps::Source::Bundle,
            package: None,
            scope,
        }
    }

    fn plan_item(
        path: &str,
        confidence: dclean_apps::Confidence,
        needs_root: bool,
    ) -> dclean_apps::PlanItem {
        dclean_apps::PlanItem {
            path: path.into(),
            size: 1024,
            confidence,
            needs_root,
            dev: 1,
            ino: 1,
            partial: None,
        }
    }

    fn on_apps() -> Model {
        let mut m = Model::new("/home/u".into(), true, false);
        let effects = m.update(Action::Tab(Tab::Apps));
        assert_eq!(effects, [Effect::StartApps]);
        let apps = [
            installed("Calculator", Scope::System),
            installed("Small", Scope::User),
            installed("Big", Scope::User),
        ];
        let sizes = [
            app_size("/Applications/Big.app", Some(5000), 5000),
            app_size("/Applications/Small.app", None, 10),
        ];
        read_apps(&mut m, &apps, &sizes);
        m
    }

    pub(crate) fn app_size(path: &str, app_bytes: Option<u64>, leftover_bytes: u64) -> AppSize {
        AppSize {
            path: path.into(),
            app_bytes,
            leftover_bytes,
            partial: None,
        }
    }

    /// The events of a read of `apps` that measured `sizes`, without its end.
    pub(crate) fn start_apps(m: &mut Model, apps: &[InstalledApp], sizes: &[AppSize]) {
        m.update(Action::App(Event::AppsStarted(vec![
            "/Applications".into(),
        ])));
        m.update(Action::App(Event::AppsFound(dclean_app::AppsFound {
            apps: apps.to_vec(),
            sizes: Vec::new(),
        })));
        for (done, size) in (1..).zip(sizes) {
            m.update(Action::App(Event::AppsProgress(AppsProgress {
                done,
                total: u32::try_from(apps.len()).unwrap(),
                current: "x".into(),
                size: size.clone(),
            })));
        }
    }

    /// The events of a read of `apps` that measured `sizes`.
    pub(crate) fn read_apps(m: &mut Model, apps: &[InstalledApp], sizes: &[AppSize]) {
        start_apps(m, apps, sizes);
        m.update(Action::App(Event::AppsEnded(dclean_app::AppsEnded {
            apps: u32::try_from(apps.len()).unwrap(),
            partial: 0,
            unreadable: Vec::new(),
            duration_ms: 1,
        })));
    }

    fn names(m: &Model) -> Vec<String> {
        let apps = m.apps.as_deref().unwrap_or_default();
        m.visible().iter().map(|&i| apps[i].name.clone()).collect()
    }

    #[test]
    fn update_manual_request_joins_the_startup_check() {
        let mut m = Model::new("/home/u".into(), true, false);
        m.update_state = UpdateState::Automatic;
        assert!(press(&mut m, "U").is_empty());
        m.update(Action::Loaded(Loaded::Update(Ok(None))));
        assert_eq!(m.message.as_deref(), Some("dclean is up to date"));
        assert_eq!(press(&mut m, "U"), [Effect::InstallUpdate]);
    }

    #[test]
    fn update_restart_needs_an_installed_update() {
        let mut m = Model::new("/home/u".into(), true, false);
        assert_eq!(press(&mut m, "U"), [Effect::InstallUpdate]);
        assert!(press(&mut m, "U").is_empty());
        m.update(Action::Loaded(Loaded::Update(Err("offline".into()))));
        assert_eq!(m.message.as_deref(), Some("Update failed: offline"));
        assert_eq!(press(&mut m, "U"), [Effect::InstallUpdate]);
        m.update(Action::Loaded(Loaded::Update(Ok(Some("9.9.9".into())))));
        assert_eq!(m.update_state, UpdateState::Ready("9.9.9".into()));
        assert_eq!(press(&mut m, "U"), [Effect::Restart]);
    }

    #[test]
    fn apps_sort_by_total_and_hide_system_apps_until_s() {
        let mut m = on_apps();
        assert_eq!(names(&m), ["Big", "Small"], "largest first, system hidden");
        assert_eq!(m.app_total(&installed("Big", Scope::User)), 10_000);
        press(&mut m, "S");
        assert_eq!(names(&m), ["Big", "Small", "Calculator"]);
        press(&mut m, "s");
        assert_eq!(names(&m), ["Big", "Calculator", "Small"], "by name");
    }

    #[test]
    fn apps_uninstall_needs_a_plan_and_refuses_a_system_app() {
        let mut m = on_apps();
        assert!(press(&mut m, "u").is_empty());
        assert!(m.message.as_deref().unwrap().contains("plan first"));
        let effects = m.update(Action::Enter);
        assert_eq!(effects, [Effect::PlanApp("Big".into())]);
        m.update(Action::Loaded(Loaded::Plan(Plan {
            app: installed("Big", Scope::User),
            items: vec![
                plan_item(
                    "/Applications/Big.app",
                    dclean_apps::Confidence::High,
                    false,
                ),
                plan_item("/c/big", dclean_apps::Confidence::Medium, false),
                plan_item("/c/bigger", dclean_apps::Confidence::Low, false),
                plan_item("/r/big", dclean_apps::Confidence::High, true),
            ],
            command: None,
            running: true,
            unreadable_dirs: Vec::new(),
        })));
        press(&mut m, "u");
        let confirm = m.confirm.clone().expect("a confirmation");
        assert_eq!(
            confirm.pending,
            Pending::Jobs(
                JobAction::Uninstall,
                vec!["/Applications/Big.app".into(), "/c/big".into()]
            ),
            "high and medium items without root"
        );
        assert!(m.message.as_deref().unwrap().contains("is running"));
        m.update(Action::Esc);

        press(&mut m, "S");
        m.update(Action::Down);
        m.update(Action::Down);
        assert_eq!(m.current_app().unwrap().name, "Calculator");
        press(&mut m, "u");
        assert!(m.confirm.is_none(), "a system app was offered for removal");
        assert!(m.message.as_deref().unwrap().contains("protected"));
    }

    #[test]
    fn rules_origin_key_filters_the_rules() {
        let mut m = on_rules(vec![
            rule("node", true),
            user_rule("zig", RuleOrigin::Custom),
            user_rule("bazel", RuleOrigin::Proposed),
            user_rule("team", RuleOrigin::Package),
            user_rule("shared", RuleOrigin::External),
        ]);
        assert_eq!(m.visible().len(), 5);
        press(&mut m, "o");
        assert_eq!(m.rule_origin, Some(RuleOrigin::Builtin));
        assert_eq!(m.visible(), vec![0]);
        press(&mut m, "oo");
        assert_eq!(m.visible(), vec![1], "custom");
        press(&mut m, "o");
        assert_eq!(m.visible(), vec![2], "proposed");
        press(&mut m, "o");
        assert_eq!(m.visible(), vec![3], "package");
        press(&mut m, "o");
        assert_eq!(m.visible(), vec![4], "external");
        press(&mut m, "o");
        assert_eq!((m.rule_origin, m.visible().len()), (None, 5));
    }

    #[test]
    fn rules_keys_approve_test_edit_clone_a_rule() {
        let mut m = on_rules(vec![
            user_rule("bazel", RuleOrigin::Proposed),
            rule("node", true),
        ]);
        assert!(matches!(
            press(&mut m, "A").as_slice(),
            [Effect::ApproveRule(id)] if id == "bazel"
        ));
        assert!(press(&mut m, "e").is_empty(), "a proposal is not edited");
        assert!(m.message.as_deref().unwrap().contains("approve"));
        assert!(matches!(
            press(&mut m, "C").as_slice(),
            [Effect::EditRule { id, clone: true }] if id == "bazel"
        ));
        m.update(Action::Down);
        assert!(
            press(&mut m, "A").is_empty(),
            "a built-in rule needs no approval"
        );
        assert!(matches!(
            press(&mut m, "t").as_slice(),
            [Effect::TestRule(id)] if id == "node"
        ));
        assert!(matches!(
            press(&mut m, "e").as_slice(),
            [Effect::EditRule { id, clone: false }] if id == "node"
        ));
        m.update(Action::Loaded(Loaded::RuleTest(
            "node".into(),
            RuleTest {
                scanned: true,
                count: 2,
                bytes: 2048,
                paths: Vec::new(),
                notes: Vec::new(),
                home_paths: Vec::new(),
            },
        )));
        assert_eq!(m.message.as_deref(), Some("node finds 2 folders, 2.0 KiB"));
    }

    #[test]
    fn rules_delete_asks_with_the_rule_name_and_refuses_a_builtin_rule() {
        let mut m = on_rules(vec![
            rule("node", true),
            user_rule("cargo", RuleOrigin::Override),
        ]);
        press(&mut m, "D");
        assert!(
            m.confirm.is_none(),
            "a built-in rule was offered for removal"
        );
        assert!(m.message.as_deref().unwrap().contains("built in"));
        m.update(Action::Down);
        press(&mut m, "D");
        let pending = m.confirm.as_ref().map(|c| c.pending.clone());
        assert_eq!(
            pending,
            Some(Pending::DeleteRule {
                id: "cargo".into(),
                origin: RuleOrigin::Override
            })
        );
        assert!(matches!(
            m.update(Action::Input('y')).as_slice(),
            [Effect::DeleteRule(id)] if id == "cargo"
        ));
    }

    /// A model after a scan, with two candidates on the Cleanup tab.
    pub fn scanned() -> Model {
        let mut m = Model::new("/home/u".into(), true, false);
        m.update(Action::App(Event::ScanEnded(AppState {
            version: env!("CARGO_PKG_VERSION").into(),
            root: "/home/u".into(),
            scanning: false,
            summary: Some(ScanSummary {
                total_bytes: 20 << 30,
                entries: 120_000,
                unreadable: 3,
                unreadable_paths: Vec::new(),
                cleanable_bytes: 10 << 30,
                candidates: 2,
                duration_ms: 1500,
            }),
            error: None,
            outcome: Some(ScanOutcome::Finished),
            imported: None,
            grafted: None,
        })));
        m.update(Action::Loaded(Loaded::Candidates(vec![
            candidate("/home/u/code/web/node_modules", "Node.js", 2 << 30, None),
            candidate(
                "/home/u/code/dclean/target",
                "Cargo",
                8 << 30,
                Some("cargo clean"),
            ),
        ])));
        m.update(Action::Loaded(Loaded::Children(
            0,
            vec![
                entry(1, "code", 15 << 30, 40),
                entry(2, "notes.txt", 1 << 20, 0),
            ],
        )));
        m
    }

    pub fn press(m: &mut Model, keys: &str) -> Vec<Effect> {
        let mut effects = Vec::new();
        for c in keys.chars() {
            if let Some(a) = m.key(KeyEvent::from(KeyCode::Char(c))) {
                effects.extend(m.update(a));
            }
        }
        effects
    }

    pub fn volume(mount: &str, name: &str) -> Volume {
        Volume {
            mount: mount.into(),
            name: name.into(),
            total_bytes: 500 << 30,
            free_bytes: 100 << 30,
        }
    }

    #[test]
    fn tui_volumes_v_lists_the_volumes_and_enter_scans_the_selected_one() {
        let mut m = scanned();

        let read = press(&mut m, "v");
        m.update(Action::Loaded(Loaded::Volumes(vec![
            volume("/", "/"),
            volume("/Volumes/Backup", "Backup"),
        ])));
        let moved = press(&mut m, "jd");
        let scan = m.update(Action::Enter);

        assert_eq!(read, [Effect::Load(Load::Volumes)]);
        assert!(moved.is_empty(), "the picker takes the keys: {moved:?}");
        assert_eq!(scan, [Effect::Scan(Some("/Volumes/Backup".into()))]);
        assert!(m.volumes.is_none() && m.scanning && m.confirm.is_none());
    }

    #[test]
    fn tui_volumes_j_past_the_last_volume_stays_on_the_last() {
        let mut m = scanned();
        m.update(Action::Loaded(Loaded::Volumes(vec![
            volume("/", "/"),
            volume("/Volumes/Backup", "Backup"),
        ])));

        press(&mut m, "jjj");

        assert_eq!(m.volume_selected, 1);
    }

    #[test]
    fn tui_volumes_an_empty_list_says_no_volumes_found() {
        let mut m = scanned();

        m.update(Action::Loaded(Loaded::Volumes(Vec::new())));

        assert!(m.volumes.is_none());
        assert_eq!(m.message.as_deref(), Some("no volumes found"));
    }

    #[test]
    fn tui_volumes_esc_closes_the_list_without_a_scan() {
        let mut m = scanned();
        m.update(Action::Loaded(Loaded::Volumes(vec![volume("/", "/")])));

        let effects = m.update(Action::Esc);

        assert!(effects.is_empty() && m.volumes.is_none() && !m.scanning);
    }

    #[test]
    fn tui_job_sizes_a_job_end_reads_the_sizes_of_the_open_folders_again() {
        let mut m = scanned();
        m.update(Action::Loaded(Loaded::Caches(Vec::new())));
        m.update(Action::Tab(Tab::Explorer));
        m.update(Action::Enter);

        let effects = m.update(Action::App(Event::JobUpdated(job(1, JobState::Done))));

        for load in [
            Load::Candidates,
            Load::Caches,
            Load::Children(1),
            Load::Crumbs(1),
        ] {
            assert!(effects.contains(&Effect::Load(load)), "{load:?}");
        }
    }

    #[test]
    fn tui_job_sizes_the_read_crumbs_show_the_new_sizes() {
        let mut m = scanned();
        m.update(Action::Tab(Tab::Explorer));
        m.update(Action::Enter);

        m.update(Action::Loaded(Loaded::Crumbs(vec![
            (0, 18 << 30),
            (1, 13 << 30),
        ])));

        let sizes: Vec<u64> = m.crumbs.iter().map(|c| c.size).collect();
        assert_eq!(sizes, [18 << 30, 13 << 30]);
    }

    #[test]
    fn explorer_enter_loads_children_and_back_returns() {
        let mut m = scanned();
        m.update(Action::Tab(Tab::Explorer));
        assert_eq!(
            m.update(Action::Enter),
            vec![Effect::Load(Load::Children(1))]
        );
        assert_eq!(m.crumbs.len(), 2);
        assert_eq!(
            m.update(Action::Back),
            vec![Effect::Load(Load::Children(0))]
        );
        assert_eq!(m.crumbs.len(), 1);
    }

    #[test]
    fn explorer_new_rule_key_drafts_a_rule_for_the_selected_folder() {
        let mut m = scanned();
        m.update(Action::Tab(Tab::Explorer));
        assert_eq!(
            press(&mut m, "n"),
            vec![Effect::NewRule("/home/u/code".into())]
        );
        m.update(Action::Down);
        assert!(press(&mut m, "n").is_empty(), "a file is not a folder");
        assert!(m.message.as_deref().unwrap().contains("folder"));
    }

    #[test]
    fn explorer_sort_switches_between_size_and_name() {
        let mut m = scanned();
        m.update(Action::Tab(Tab::Explorer));
        assert_eq!(m.entries[0].name, "code");
        m.update(Action::Sort);
        assert_eq!(m.sort, Sort::Name);
        assert_eq!(m.entries[0].name, "code");
        m.update(Action::Loaded(Loaded::Children(
            0,
            vec![
                entry(1, "code", 15 << 30, 40),
                entry(2, "notes.txt", 1 << 20, 0),
                entry(3, "a", 1, 0),
            ],
        )));
        m.update(Action::Sort);
        m.update(Action::Sort);
        assert_eq!(m.entries[0].name, "a");
    }

    #[test]
    fn events_scan_progress_and_finish_update_the_model() {
        let mut m = Model::new("/home/u".into(), true, false);
        m.update(Action::App(Event::ScanProgress(ScanProgress {
            phase: dclean_app::ScanPhase::Tree,
            elapsed_ms: 0,
            entries_per_sec: 0,
            entries: 10,
            bytes: 100,
            current: "/home/u/x".into(),
            unreadable: 0,
            candidates: 0,
            cleanable_bytes: 0,
            done: 0,
            total: 0,
        })));
        assert!(m.scanning);
        let effects = scanned_effects();
        assert!(effects.contains(&Effect::Load(Load::Candidates)));
        assert!(effects.contains(&Effect::Load(Load::Children(0))));
    }

    fn scanned_effects() -> Vec<Effect> {
        let mut m = Model::new("/home/u".into(), true, false);
        m.update(Action::App(Event::ScanEnded(AppState {
            version: env!("CARGO_PKG_VERSION").into(),
            root: "/home/u".into(),
            scanning: false,
            summary: Some(ScanSummary {
                total_bytes: 1,
                entries: 1,
                unreadable: 0,
                unreadable_paths: Vec::new(),
                cleanable_bytes: 0,
                candidates: 0,
                duration_ms: 1,
            }),
            error: None,
            outcome: Some(ScanOutcome::Finished),
            imported: None,
            grafted: None,
        })))
    }

    #[test]
    fn events_job_updates_are_stored_by_id_and_reload_when_ended() {
        let mut m = scanned();
        assert!(
            m.update(Action::App(Event::JobUpdated(job(1, JobState::Running))))
                .is_empty()
        );
        let effects = m.update(Action::App(Event::JobUpdated(job(1, JobState::Done))));
        assert_eq!(m.jobs.len(), 1);
        assert_eq!(m.jobs[0].state, JobState::Done);
        assert!(effects.contains(&Effect::Load(Load::Candidates)));
    }

    #[test]
    fn confirm_prefer_command_measures_each_item_with_its_action() {
        let mut m = scanned();
        m.update(Action::Tab(Tab::Cleanup));
        press(&mut m, "a");
        let effects = press(&mut m, "X");

        let [Effect::MeasureSelection(requests)] = &effects[..] else {
            panic!("one measure of the confirmation: {effects:?}");
        };
        let mut requests = requests.clone();
        requests.sort_by(|a, b| a.path.cmp(&b.path));
        assert_eq!(
            requests,
            [
                JobRequest {
                    path: "/home/u/code/dclean/target".into(),
                    action: JobAction::Command,
                },
                JobRequest {
                    path: "/home/u/code/web/node_modules".into(),
                    action: JobAction::Trash,
                },
            ]
        );
    }

    #[test]
    fn confirm_trash_asks_once_with_the_size() {
        let mut m = scanned();
        m.update(Action::Tab(Tab::Cleanup));
        press(&mut m, " ");
        assert_eq!(
            press(&mut m, "d"),
            [Effect::MeasureSelection(vec![JobRequest {
                path: "/home/u/code/dclean/target".into(),
                action: JobAction::Trash,
            }])]
        );
        let confirm = m.confirm.clone().expect("a confirmation");
        assert_eq!(confirm.bytes, 8 << 30);
        assert_eq!(
            press(&mut m, "y"),
            vec![Effect::Jobs(vec![JobRequest {
                path: "/home/u/code/dclean/target".into(),
                action: JobAction::Trash,
            }])]
        );
        assert!(m.confirm.is_none() && m.marked.is_empty());
    }

    fn trash(items: u64, accessible: bool) -> Loaded {
        Loaded::Trash(TrashStatus {
            bytes: items << 20,
            items,
            accessible,
            dirs: vec!["/home/u/.local/share/Trash/files".into()],
        })
    }

    #[test]
    fn empty_trash_asks_with_size_and_count_and_needs_the_word() {
        let mut m = scanned();
        m.update(Action::Loaded(trash(3, true)));
        press(&mut m, "E");
        assert_eq!(
            m.confirm.as_ref().map(|c| (&c.pending, c.bytes)),
            Some((&Pending::EmptyTrash { items: 3 }, 3 << 20))
        );
        assert!(press(&mut m, "y").is_empty(), "y is not enough");
        m.update(Action::Erase);
        press(&mut m, DELETE_WORD);
        assert_eq!(
            m.update(Action::Enter),
            vec![Effect::Jobs(vec![JobRequest {
                path: String::new(),
                action: JobAction::EmptyTrash,
            }])]
        );
        assert!(m.reclaimable_bytes() >= 3 << 20);
    }

    #[test]
    fn empty_trash_refuses_an_empty_or_unreadable_trash() {
        let mut m = scanned();
        m.update(Action::Loaded(trash(0, true)));
        press(&mut m, "E");
        assert!(m.confirm.is_none());
        assert_eq!(m.message.as_deref(), Some("the Trash is empty"));
        m.update(Action::Loaded(trash(2, false)));
        press(&mut m, "E");
        assert!(m.confirm.is_none());
        assert!(
            m.message
                .as_deref()
                .unwrap_or("")
                .contains("Full Disk Access")
        );
    }

    #[test]
    fn confirm_delete_needs_the_typed_word() {
        let mut m = scanned();
        m.update(Action::Tab(Tab::Cleanup));
        press(&mut m, "D");
        assert!(press(&mut m, "y").is_empty(), "y is not enough");
        assert!(
            m.update(Action::Enter).is_empty(),
            "the partial word y is refused"
        );
        m.update(Action::Erase);
        press(&mut m, "delet");
        assert!(m.update(Action::Enter).is_empty());
        press(&mut m, "e");
        let effects = m.update(Action::Enter);
        assert!(matches!(&effects[..], [Effect::Jobs(r)] if r[0].action == JobAction::Delete));
    }

    #[test]
    fn confirm_delete_escape_starts_nothing() {
        let mut m = scanned();
        m.update(Action::Tab(Tab::Cleanup));
        press(&mut m, "D");
        press(&mut m, "delete");
        assert!(m.update(Action::Esc).is_empty());
        assert!(m.confirm.is_none());
    }

    #[test]
    fn jobs_clean_command_only_for_rules_with_one() {
        let mut m = scanned();
        m.update(Action::Tab(Tab::Cleanup));
        // Size order: target (cargo clean) first, then node_modules (no command).
        press(&mut m, "j");
        press(&mut m, "x");
        assert!(m.confirm.is_none() && m.message.is_some());
        press(&mut m, "k");
        press(&mut m, "x");
        let effects = press(&mut m, "y");
        assert!(matches!(&effects[..], [Effect::Jobs(r)] if r[0].action == JobAction::Command));
    }

    #[test]
    fn jobs_cancel_sends_the_selected_job() {
        let mut m = scanned();
        m.update(Action::App(Event::JobUpdated(job(7, JobState::Running))));
        assert!(press(&mut m, "c").is_empty(), "c needs the jobs panel");
        press(&mut m, "J");
        assert_eq!(press(&mut m, "c"), vec![Effect::CancelJob(7)]);
        assert!(press(&mut m, "q").is_empty());
        assert!(m.confirm.is_some() && !m.quit, "quit asks while a job runs");
    }

    #[test]
    fn input_filter_narrows_the_list() {
        let mut m = scanned();
        m.update(Action::Tab(Tab::Cleanup));
        press(&mut m, "/web");
        assert_eq!(m.visible().len(), 1);
        m.update(Action::Enter);
        assert!(!m.filtering);
        assert_eq!(m.filter, "web");
        m.update(Action::Esc);
        assert_eq!(m.visible().len(), 2);
    }

    #[test]
    fn input_space_toggles_a_rule() {
        let mut m = scanned();
        m.update(Action::Tab(Tab::Rules));
        m.update(Action::Loaded(Loaded::Rules(vec![rule("node", true)])));
        assert_eq!(
            press(&mut m, " "),
            vec![Effect::SetRule("node".into(), false)]
        );
    }

    #[test]
    fn input_help_opens_and_closes() {
        let mut m = scanned();
        press(&mut m, "?");
        assert!(m.help);
        press(&mut m, "?");
        assert!(!m.help);
    }

    #[test]
    fn poll_disk_loads_disk_without_clearing_overlays_or_messages() {
        let mut m = scanned();
        press(&mut m, "?");
        m.update(Action::Loaded(Loaded::Info("notice".into())));
        assert_eq!(m.update(Action::PollDisk), vec![Effect::Load(Load::Disk)]);
        assert!(m.help);
        assert_eq!(m.message.as_deref(), Some("notice"));
    }

    #[test]
    fn rules_report_only_tui_offers_no_cleanup_and_counts_no_cleanable_bytes() {
        let mut m = scanned();
        let mut vm = candidate("/home/u/VirtualBox VMs", "VirtualBox", 40 << 30, None);
        vm.report_only = true;
        m.update(Action::Loaded(Loaded::Caches(vec![vm])));
        assert_eq!(
            m.reclaimable_bytes(),
            10 << 30,
            "the VM disk is not cleanable"
        );
        m.update(Action::Tab(Tab::Caches));
        press(&mut m, " ");
        assert!(m.targets().is_empty());
        assert!(press(&mut m, "d").is_empty());
        assert!(m.confirm.is_none());
        assert_eq!(
            m.message.as_deref(),
            Some("report only: dclean never cleans this folder")
        );
    }

    #[test]
    fn state_updated_refreshes_overview_totals_without_resetting_caches_or_selection() {
        let mut m = scanned();
        m.update(Action::Loaded(Loaded::Caches(vec![candidate(
            "/home/u/.gradle/caches",
            "Gradle",
            1 << 30,
            None,
        )])));
        m.update(Action::Tab(Tab::Cleanup));
        press(&mut m, " ");
        assert!(m.marked.contains("/home/u/code/dclean/target"));
        assert_eq!(m.reclaimable_bytes(), 11 << 30);

        // Active job on node_modules (2 GiB) + done Delete (3 GiB) + done Trash (1 GiB).
        m.update(Action::App(Event::JobUpdated(Job {
            id: 1,
            path: "/home/u/code/web/node_modules".into(),
            action: JobAction::Command,
            state: JobState::Running,
            freed_bytes: 0,
            error: None,
            output: Vec::new(),
        })));
        m.update(Action::App(Event::JobUpdated(Job {
            id: 2,
            path: "/home/u/code/other/target".into(),
            action: JobAction::Delete,
            state: JobState::Done,
            freed_bytes: 3 << 30,
            error: None,
            output: Vec::new(),
        })));
        m.update(Action::App(Event::JobUpdated(Job {
            id: 3,
            path: "/home/u/code/old/node_modules".into(),
            action: JobAction::Trash,
            state: JobState::Done,
            freed_bytes: 1 << 30,
            error: None,
            output: Vec::new(),
        })));

        assert_eq!(m.reclaiming_bytes(), 2 << 30);
        assert_eq!(m.freed_immediately(), 3 << 30);
        assert_eq!(m.pending_in_trash(), 1 << 30);

        let effects = m.update(Action::App(Event::StateUpdated(AppState {
            version: env!("CARGO_PKG_VERSION").into(),
            root: "/home/u".into(),
            scanning: false,
            summary: Some(ScanSummary {
                total_bytes: 18 << 30,
                entries: 120_000,
                unreadable: 3,
                unreadable_paths: Vec::new(),
                cleanable_bytes: 8 << 30,
                candidates: 1,
                duration_ms: 1500,
            }),
            error: None,
            outcome: Some(ScanOutcome::Finished),
            imported: None,
            grafted: None,
        })));

        assert!(effects.is_empty());
        assert_eq!(m.reclaimable_bytes(), 9 << 30);
        assert_eq!(m.crumbs[0].size, 18 << 30);
        assert!(m.caches.is_some(), "caches must remain loaded");
        assert!(m.marked.contains("/home/u/code/dclean/target"));
    }

    #[test]
    fn cleanup_grouping_toggles_modes_collapses_and_marks_group() {
        let mut m = scanned();
        let mut candidates = m.candidates.clone();
        candidates.push(Candidate {
            path: "/home/u/code/dclean/.next".into(),
            size: 1 << 30,
            logical_bytes: 1 << 30,
            reclaimable_bytes: 1 << 30,
            estimated: false,
            size_notes: Vec::new(),
            rule_id: "nextjs".into(),
            rule_name: "Next.js".into(),
            ecosystem: "js".into(),
            safety: Safety::Caution,
            marker: Some("next.config.js".into()),
            clean_cmd: None,
            docs_url: None,
            manual_cmd: None,
            items: Vec::new(),
            restore: "next build".into(),
            report_only: false,
            project: Some("/home/u/code/dclean".into()),
            group: folder_group("/home/u/code/dclean/.next"),
            guard: None,
        });
        m.update(Action::Loaded(Loaded::Candidates(candidates)));
        m.update(Action::Tab(Tab::Cleanup));
        assert_eq!(m.group_by, GroupBy::Flat);

        // g cycles Flat -> Project -> Ecosystem -> Rule -> Flat
        press(&mut m, "g");
        assert_eq!(m.group_by, GroupBy::Project);
        let rows = m.cleanup_rows();
        assert_eq!(rows.len(), 5, "2 project headers + 3 items");

        // Space on the first project group header marks all items in that group.
        press(&mut m, " ");
        assert!(m.marked.contains("/home/u/code/dclean/target"));
        assert!(m.marked.contains("/home/u/code/dclean/.next"));
        assert!(!m.marked.contains("/home/u/code/web/node_modules"));

        // Pressing Space again on the same header unmarks the whole group.
        press(&mut m, " ");
        assert!(m.marked.is_empty());

        // Enter collapses the group, hiding its 2 items.
        m.update(Action::Enter);
        assert_eq!(m.cleanup_rows().len(), 3);

        // e expands all groups again.
        press(&mut m, "e");
        assert_eq!(m.cleanup_rows().len(), 5);

        press(&mut m, "g");
        assert_eq!(m.group_by, GroupBy::Ecosystem);
        press(&mut m, "g");
        assert_eq!(m.group_by, GroupBy::Rule);
        press(&mut m, "g");
        assert_eq!(m.group_by, GroupBy::Flat);
    }

    #[test]
    fn project_group_tui_rows_show_each_checkout_with_its_totals() {
        let mut m = scanned();
        let git = |path: &str, checkout: &str, size: u64| {
            let mut c = candidate(path, "Node.js", size, None);
            c.group = ProjectGroup {
                key: "/home/u/code/app".into(),
                name: "app".into(),
                source: GroupSource::Git,
                checkout: Some(checkout.into()),
                reason: None,
            };
            c
        };
        // A candidate of the same group outside any checkout.
        let mut loose = candidate("/home/u/code/app/.cache", "Node.js", 1 << 20, None);
        loose.group.key = "/home/u/code/app".into();
        loose.group.name = "app".into();
        m.update(Action::Loaded(Loaded::Candidates(vec![
            git(
                "/home/u/code/app/web/node_modules",
                "/home/u/code/app",
                4 << 30,
            ),
            git("/tmp/wt/feature/node_modules", "/tmp/wt/feature", 2 << 30),
            git(
                "/home/u/code/app/api/node_modules",
                "/home/u/code/app",
                1 << 30,
            ),
            candidate("/home/u/code/web/node_modules", "Node.js", 1 << 20, None),
            loose,
        ])));
        m.update(Action::Tab(Tab::Cleanup));
        press(&mut m, "g");
        let rows = m.cleanup_rows();
        let header = |r: &CleanupRow| match r {
            CleanupRow::Group {
                label,
                total_bytes,
                indices,
                ..
            } => Some((label.clone(), *total_bytes, indices.len())),
            CleanupRow::Item(_) => None,
        };
        let headers: Vec<_> = rows.iter().filter_map(header).collect();
        assert_eq!(
            headers,
            [
                ("app (/home/u/code/app)".into(), (7 << 30) + (1 << 20), 4),
                ("  checkout /home/u/code/app".into(), 5 << 30, 2),
                ("  checkout /tmp/wt/feature".into(), 2 << 30, 1),
                ("web (/home/u/code/web)".into(), 1 << 20, 1),
            ]
        );
        assert_eq!(rows.len(), 9, "4 headers and 5 items");
        assert!(
            matches!(rows[6], CleanupRow::Item(i) if m.candidates[i].path == "/home/u/code/app/.cache"),
            "the item outside any checkout follows the checkouts: {rows:?}"
        );

        // Space on a checkout marks only its candidates.
        m.set_sel(4);
        press(&mut m, " ");
        assert_eq!(m.marked.len(), 1);
        assert!(m.marked.contains("/tmp/wt/feature/node_modules"));
    }

    #[test]
    fn cleanup_mark_presets_safe_and_stale() {
        let mut m = scanned();
        let mut web = candidate("/home/u/code/web/node_modules", "Node.js", 2 << 30, None);
        web.project = Some("/home/u/code/web".into());
        web.safety = Safety::Caution;
        let mut target = candidate("/home/u/code/dclean/target", "Cargo", 8 << 30, None);
        target.project = Some("/home/u/code/dclean".into());
        m.update(Action::Loaded(Loaded::Candidates(vec![web, target])));
        m.update(Action::Loaded(Loaded::Analysis(Box::new(Analysis {
            stale: vec![dclean_app::StaleProject {
                project: "/home/u/code/web".into(),
                cleanable_bytes: 2 << 30,
                days_unchanged: 45,
            }],
            ..Analysis::default()
        }))));
        m.update(Action::Tab(Tab::Cleanup));

        press(&mut m, "S");
        assert_eq!(m.marked.len(), 1);
        assert!(m.marked.contains("/home/u/code/dclean/target"));

        // Toggle Safe off, then mark stale (>30d).
        press(&mut m, "S");
        assert!(m.marked.is_empty());

        press(&mut m, "T");
        assert_eq!(m.marked.len(), 1);
        assert!(m.marked.contains("/home/u/code/web/node_modules"));
    }

    #[test]
    fn cleanup_bulk_prefer_command_command_only_and_exclude() {
        let mut m = scanned();
        let mut web = candidate("/home/u/code/web/node_modules", "Node.js", 2 << 30, None);
        web.project = Some("/home/u/code/web".into());
        let mut target = candidate(
            "/home/u/code/dclean/target",
            "Cargo",
            8 << 30,
            Some("cargo clean"),
        );
        target.project = Some("/home/u/code/dclean".into());
        m.update(Action::Loaded(Loaded::Candidates(vec![web, target])));
        // An input, not a load: `run` fills it from the rule files at the start.
        m.command_only_rules.insert("cargo".into());
        m.update(Action::Tab(Tab::Cleanup));

        // Mark both target (cargo clean, command_only) and node_modules (no command).
        press(&mut m, "a");
        assert_eq!(m.marked.len(), 2);

        // Pressing d (Trash) routes command_only target to Command and node_modules to Trash.
        press(&mut m, "d");
        let effects = press(&mut m, "y");
        assert_eq!(
            effects,
            vec![Effect::Jobs(vec![
                JobRequest {
                    path: "/home/u/code/dclean/target".into(),
                    action: JobAction::Command,
                },
                JobRequest {
                    path: "/home/u/code/web/node_modules".into(),
                    action: JobAction::Trash,
                },
            ])]
        );

        // X (prefer command) does the same even without command_only_rules.
        m.command_only_rules.clear();
        press(&mut m, "a");
        press(&mut m, "X");
        let effects = press(&mut m, "y");
        assert_eq!(
            effects,
            vec![Effect::Jobs(vec![
                JobRequest {
                    path: "/home/u/code/dclean/target".into(),
                    action: JobAction::Command,
                },
                JobRequest {
                    path: "/home/u/code/web/node_modules".into(),
                    action: JobAction::Trash,
                },
            ])]
        );

        // i ignores marked paths, p protects unique project folders.
        press(&mut m, "a");
        assert_eq!(
            press(&mut m, "i"),
            vec![Effect::Exclude(vec![
                ("/home/u/code/dclean/target".into(), ExcludeKind::Ignore),
                ("/home/u/code/web/node_modules".into(), ExcludeKind::Ignore),
            ])]
        );
        press(&mut m, "a");
        assert_eq!(
            press(&mut m, "p"),
            vec![Effect::Exclude(vec![
                ("/home/u/code/dclean".into(), ExcludeKind::Protect),
                ("/home/u/code/web".into(), ExcludeKind::Protect),
            ])]
        );
    }

    fn ended(summary: Option<ScanSummary>) -> Action {
        Action::App(Event::ScanEnded(AppState {
            version: env!("CARGO_PKG_VERSION").into(),
            root: "/home/u".into(),
            scanning: false,
            summary,
            error: None,
            outcome: Some(ScanOutcome::Failed),
            imported: None,
            grafted: None,
        }))
    }

    #[test]
    fn switching_back_to_a_tab_that_shrank_keeps_the_selection_on_a_row() {
        let mut m = scanned();
        m.update(Action::Tab(Tab::Cleanup));
        m.update(Action::Down);
        assert!(m.current().is_some());
        m.update(Action::Tab(Tab::Overview));
        m.update(Action::Loaded(Loaded::Candidates(vec![candidate(
            "/home/u/code/web/node_modules",
            "Node.js",
            1,
            None,
        )])));
        m.update(Action::Tab(Tab::Cleanup));
        assert_eq!(m.sel(), 0);
        assert!(m.current().is_some(), "the selection points past the list");
    }

    #[test]
    fn a_new_scan_puts_the_explorer_selection_on_its_first_row() {
        let mut m = scanned();
        m.update(Action::Tab(Tab::Explorer));
        m.update(Action::Down);
        m.update(Action::Tab(Tab::Cleanup));
        m.update(Action::Down);
        let summary = m_summary();
        m.update(ended(Some(summary)));
        assert_eq!(m.selected[Tab::Explorer.index()], 0);
        assert_eq!(m.sel(), 1, "the Cleanup selection stays");
    }

    fn m_summary() -> ScanSummary {
        ScanSummary {
            total_bytes: 1,
            entries: 1,
            unreadable: 0,
            unreadable_paths: Vec::new(),
            cleanable_bytes: 0,
            candidates: 0,
            duration_ms: 1,
        }
    }

    #[test]
    fn a_scan_without_a_summary_drops_the_tree_of_the_explorer() {
        let mut m = scanned();
        m.update(Action::Tab(Tab::Explorer));
        assert!(!m.entries.is_empty());
        m.update(ended(None));
        assert!(m.entries.is_empty() && m.crumbs.is_empty());
        assert!(press(&mut m, "l").is_empty(), "Enter has no folder to open");
    }

    #[test]
    fn an_app_event_that_shrinks_the_apps_keeps_the_selection_on_a_row() {
        let mut m = on_apps();
        press(&mut m, "S");
        m.update(Action::Down);
        m.update(Action::Down);
        assert!(m.current_app().is_some());
        m.update(Action::App(Event::AppsFound(dclean_app::AppsFound {
            apps: vec![installed("Big", Scope::User)],
            sizes: Vec::new(),
        })));
        assert_eq!(m.current_app().map(|a| a.name.as_str()), Some("Big"));
    }

    #[test]
    fn ctrl_c_closes_a_confirmation_and_confirms_a_quit() {
        let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
        let mut m = scanned();
        m.update(Action::Tab(Tab::Cleanup));
        press(&mut m, "D");
        assert!(m.confirm.is_some());
        let action = m.key(ctrl_c).expect("an action");
        assert!(m.update(action).is_empty());
        assert!(m.confirm.is_none() && !m.quit, "Ctrl+C closes the dialog");

        m.update(Action::App(Event::JobUpdated(job(1, JobState::Running))));
        for _ in 0..2 {
            let action = m.key(ctrl_c).expect("an action");
            m.update(action);
        }
        assert!(m.quit, "a second Ctrl+C quits while a job runs");
    }

    #[test]
    fn mixed_trash_names_the_command_only_items_it_skips() {
        let mut m = scanned();
        let web = candidate("/home/u/code/web/node_modules", "Node.js", 2 << 30, None);
        let vm = candidate("/home/u/vm/disk", "Vm", 1 << 30, None);
        m.update(Action::Loaded(Loaded::Candidates(vec![web, vm])));
        m.command_only_rules.insert("vm".into());
        m.update(Action::Tab(Tab::Cleanup));
        press(&mut m, "a");
        press(&mut m, "d");
        let message = m.message.as_deref().unwrap_or_default();
        assert!(message.contains("1 command-only item(s)"), "{message}");
        assert!(!message.contains("report-only"), "{message}");
    }
}
