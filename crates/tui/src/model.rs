//! The state of the TUI and its updates, in the style of The Elm Architecture: a key or an app
//! event becomes an [`Action`], [`Model::update`] changes the state and returns the [`Effect`]s,
//! and `lib.rs` runs each effect on [`dclean_app::App`].

use std::collections::BTreeSet;

use dclean_app::{
    Candidate, DiskUsage, Event, HistoryEntry, Job, JobAction, JobRequest, RuleView, ScanProgress,
    ScanSummary, TreeEntry,
};
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::Rect;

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
}

impl Tab {
    pub const ALL: [Tab; 6] = [
        Tab::Overview,
        Tab::Explorer,
        Tab::Cleanup,
        Tab::Caches,
        Tab::Rules,
        Tab::History,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Tab::Overview => "Overview",
            Tab::Explorer => "Explorer",
            Tab::Cleanup => "Cleanup",
            Tab::Caches => "Tool caches",
            Tab::Rules => "Rules",
            Tab::History => "History",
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

/// A call to the app that the update asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    Scan(Option<String>),
    CancelScan,
    Load(Load),
    Jobs(Vec<JobRequest>),
    CancelJob(u32),
    SetRule(String, bool),
}

/// A read of the app; its result comes back as [`Loaded`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Load {
    Candidates,
    Caches,
    Rules,
    History,
    Disk,
    Children(u32),
}

/// The result of a [`Load`].
#[derive(Debug, Clone)]
pub enum Loaded {
    Candidates(Vec<Candidate>),
    Caches(Vec<Candidate>),
    Rules(Vec<RuleView>),
    History(Vec<HistoryEntry>),
    Disk(DiskUsage),
    Children(u32, Vec<TreeEntry>),
    Error(String),
}

/// What a confirmation dialog does when the user accepts it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pending {
    Jobs(JobAction, Vec<String>),
    Quit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Confirm {
    pub pending: Pending,
    pub bytes: u64,
    /// The text typed so far; a permanent delete needs [`DELETE_WORD`].
    pub typed: String,
}

impl Confirm {
    pub fn needs_word(&self) -> bool {
        matches!(self.pending, Pending::Jobs(JobAction::Delete, _))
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
    Trash,
    Delete,
    Command,
    Filter,
    Sort,
    Rescan,
    Jobs,
    CancelJob,
    Help,
    Esc,
    /// A character typed into the filter or a confirmation.
    Input(char),
    Erase,
    Click(u16, u16),
    App(Event),
    Loaded(Loaded),
    Tick,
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
    pub summary: Option<ScanSummary>,
    pub scan_error: Option<String>,
    pub disk: Option<DiskUsage>,
    pub crumbs: Vec<Crumb>,
    pub entries: Vec<TreeEntry>,
    pub candidates: Vec<Candidate>,
    /// `None` until the caches are measured.
    pub caches: Option<Vec<Candidate>>,
    pub rules: Option<Vec<RuleView>>,
    pub history: Option<Vec<HistoryEntry>>,
    pub jobs: Vec<Job>,
    /// The marked candidate paths, in the Cleanup and Tool caches tabs.
    pub marked: BTreeSet<String>,
    /// The selected row of each tab, an index into its visible rows.
    pub selected: [usize; 6],
    pub job_selected: usize,
    pub jobs_focus: bool,
    pub filter: String,
    pub filtering: bool,
    pub sort: Sort,
    pub confirm: Option<Confirm>,
    pub help: bool,
    /// The details pane below 100 columns, opened with Enter.
    pub details: bool,
    pub message: Option<String>,
    pub spinner: usize,
    pub ascii: bool,
    pub color: bool,
    /// The home folder, shown as `~` in paths.
    pub home: Option<String>,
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
            summary: None,
            scan_error: None,
            disk: None,
            crumbs: Vec::new(),
            entries: Vec::new(),
            candidates: Vec::new(),
            caches: None,
            rules: None,
            history: None,
            jobs: Vec::new(),
            marked: BTreeSet::new(),
            selected: [0; 6],
            job_selected: 0,
            jobs_focus: false,
            filter: String::new(),
            filtering: false,
            sort: Sort::Size,
            confirm: None,
            help: false,
            details: false,
            message: None,
            spinner: 0,
            ascii,
            color,
            home: None,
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
            Tab::Overview => Vec::new(),
            Tab::Explorer => pick(self.entries.len(), &|i| keep(&[&self.entries[i].name])),
            Tab::Cleanup | Tab::Caches => {
                let list = self.list();
                pick(list.len(), &|i| keep(&[&list[i].path, &list[i].rule_name]))
            }
            Tab::Rules => {
                let rules = self.rules.as_deref().unwrap_or_default();
                pick(rules.len(), &|i| keep(&[&rules[i].id, &rules[i].name]))
            }
            Tab::History => {
                let history = self.history.as_deref().unwrap_or_default();
                pick(history.len(), &|i| keep(&[&history[i].path]))
            }
        }
    }

    pub fn sel(&self) -> usize {
        self.selected[self.tab.index()]
    }

    /// The index of the selected row in the list of the current tab.
    pub fn current(&self) -> Option<usize> {
        self.visible().get(self.sel()).copied()
    }

    fn set_sel(&mut self, sel: usize) {
        let n = self.visible().len();
        self.selected[self.tab.index()] = sel.min(n.saturating_sub(1));
    }

    /// The marked candidates of the current tab, or the selected one when none is marked.
    pub fn targets(&self) -> Vec<&Candidate> {
        let list = self.list();
        let marked: Vec<&Candidate> = list
            .iter()
            .filter(|c| self.marked.contains(&c.path))
            .collect();
        if !marked.is_empty() {
            return marked;
        }
        self.current().map(|i| &list[i]).into_iter().collect()
    }

    pub fn marked_bytes(&self) -> (usize, u64) {
        let list = self.list();
        let marked = list.iter().filter(|c| self.marked.contains(&c.path));
        marked.fold((0, 0), |(n, b), c| (n + 1, b + c.size))
    }

    pub fn active_jobs(&self) -> usize {
        self.jobs.iter().filter(|j| j.state.is_active()).count()
    }

    /// The bytes freed by the jobs of this session.
    pub fn freed(&self) -> u64 {
        self.jobs.iter().map(|j| j.freed_bytes).sum()
    }

    fn sort_lists(&mut self) {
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
        Some(match key.code {
            KeyCode::Char('q') => Action::Quit,
            KeyCode::Char(c @ '1'..='6') => Action::Tab(Tab::ALL[c as usize - '1' as usize]),
            KeyCode::Tab => Action::NextTab,
            KeyCode::BackTab => Action::PrevTab,
            KeyCode::Char('k') | KeyCode::Up => Action::Up,
            KeyCode::Char('j') | KeyCode::Down => Action::Down,
            KeyCode::Enter | KeyCode::Char('l') | KeyCode::Right => Action::Enter,
            KeyCode::Char('h') | KeyCode::Left | KeyCode::Backspace => Action::Back,
            KeyCode::Char(' ') => Action::Mark,
            KeyCode::Char('a') => Action::MarkAll,
            KeyCode::Char('d') => Action::Trash,
            KeyCode::Char('D') => Action::Delete,
            KeyCode::Char('x') => Action::Command,
            KeyCode::Char('/') => Action::Filter,
            KeyCode::Char('s') => Action::Sort,
            KeyCode::Char('r') => Action::Rescan,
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

    pub fn update(&mut self, action: Action) -> Vec<Effect> {
        if !matches!(action, Action::Tick | Action::App(_) | Action::Loaded(_)) {
            self.message = None;
        }
        if self.confirm.is_some()
            && !matches!(action, Action::Tick | Action::App(_) | Action::Loaded(_))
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
        if self.help && !matches!(action, Action::Tick | Action::App(_) | Action::Loaded(_)) {
            self.help = false;
            if matches!(action, Action::Help | Action::Esc) {
                return Vec::new();
            }
        }
        match action {
            Action::Quit if self.active_jobs() > 0 => {
                self.confirm = Some(Confirm {
                    pending: Pending::Quit,
                    bytes: 0,
                    typed: String::new(),
                });
            }
            Action::Quit => self.quit = true,
            Action::Tab(tab) => return self.switch(tab),
            Action::NextTab => return self.switch(Tab::ALL[(self.tab.index() + 1) % 6]),
            Action::PrevTab => return self.switch(Tab::ALL[(self.tab.index() + 5) % 6]),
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
            Action::Back => {}
            Action::Mark => return self.mark(),
            Action::MarkAll => {
                let paths: Vec<String> = self
                    .visible()
                    .iter()
                    .map(|&i| self.list()[i].path.clone())
                    .collect();
                if matches!(self.tab, Tab::Cleanup | Tab::Caches) {
                    if paths.iter().all(|p| self.marked.contains(p)) {
                        paths.iter().for_each(|p| {
                            self.marked.remove(p);
                        });
                    } else {
                        self.marked.extend(paths);
                    }
                }
            }
            Action::Trash => self.ask(JobAction::Trash),
            Action::Delete => self.ask(JobAction::Delete),
            Action::Command => self.ask(JobAction::Command),
            Action::Filter if self.tab != Tab::Overview => self.filtering = true,
            Action::Filter => {}
            Action::Sort => {
                self.sort = match self.sort {
                    Sort::Size => Sort::Name,
                    Sort::Name => Sort::Size,
                };
                self.sort_lists();
            }
            Action::Rescan => {
                self.scanning = true;
                return vec![Effect::Scan(Some(self.root.clone()))];
            }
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
            Action::Esc if self.details => self.details = false,
            Action::Esc if self.jobs_focus => self.jobs_focus = false,
            Action::Esc if !self.filter.is_empty() => {
                self.filter.clear();
                self.set_sel(0);
            }
            Action::Esc if self.scanning => return vec![Effect::CancelScan],
            Action::Esc | Action::Input(_) | Action::Erase => {}
            Action::Click(x, y) => return self.click(x, y),
            Action::App(event) => return self.event(event),
            Action::Loaded(loaded) => self.loaded(loaded),
            Action::Tick => self.spinner = self.spinner.wrapping_add(1),
        }
        Vec::new()
    }

    fn switch(&mut self, tab: Tab) -> Vec<Effect> {
        if tab != self.tab {
            self.filter.clear();
            self.details = false;
        }
        self.tab = tab;
        self.jobs_focus = false;
        let load = match tab {
            Tab::Caches if self.caches.is_none() && self.summary.is_some() => Some(Load::Caches),
            Tab::Rules if self.rules.is_none() => Some(Load::Rules),
            Tab::History => Some(Load::History),
            _ => None,
        };
        load.map(Effect::Load).into_iter().collect()
    }

    fn enter(&mut self) -> Vec<Effect> {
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
        self.details = !self.details;
        Vec::new()
    }

    fn open_top(&mut self) -> Vec<Effect> {
        self.entries.clear();
        self.set_sel(0);
        self.crumbs
            .last()
            .map(|c| Effect::Load(Load::Children(c.node)))
            .into_iter()
            .collect()
    }

    fn mark(&mut self) -> Vec<Effect> {
        match self.tab {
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

    /// Opens the confirmation of a cleanup, with the size to free.
    fn ask(&mut self, action: JobAction) {
        if !matches!(self.tab, Tab::Cleanup | Tab::Caches) {
            return;
        }
        let mut targets = self.targets();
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
        self.confirm = Some(Confirm {
            bytes: targets.iter().map(|c| c.size).sum(),
            pending: Pending::Jobs(action, targets.iter().map(|c| c.path.clone()).collect()),
            typed: String::new(),
        });
    }

    fn update_confirm(&mut self, action: Action) -> Vec<Effect> {
        let Some(confirm) = &mut self.confirm else {
            return Vec::new();
        };
        let accept = match action {
            Action::Esc => {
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
            Event::ScanFinished(state) => {
                self.scanning = state.scanning;
                self.root = state.root;
                self.summary = state.summary;
                self.scan_error = state.error;
                self.progress = None;
                self.caches = None;
                self.rules = None;
                self.marked.clear();
                if self.summary.is_none() {
                    return vec![Effect::Load(Load::Disk)];
                }
                let size = self.summary.as_ref().map_or(0, |s| s.total_bytes);
                self.crumbs = vec![Crumb {
                    node: 0,
                    name: self.root.clone(),
                    size,
                }];
                let mut effects = self.open_top();
                effects.extend([Effect::Load(Load::Candidates), Effect::Load(Load::Disk)]);
                effects.extend(self.switch(self.tab));
                effects
            }
            Event::JobUpdated(job) => {
                let ended = !job.state.is_active();
                match self.jobs.iter_mut().find(|j| j.id == job.id) {
                    Some(j) => *j = job,
                    None => self.jobs.push(job),
                }
                if !ended {
                    return Vec::new();
                }
                // A cleanup changes the candidates, the tree, the free space, and the history.
                let mut effects = vec![Effect::Load(Load::Candidates), Effect::Load(Load::Disk)];
                effects.extend(
                    self.crumbs
                        .last()
                        .map(|c| Effect::Load(Load::Children(c.node))),
                );
                if self.caches.is_some() {
                    effects.push(Effect::Load(Load::Caches));
                }
                if self.history.is_some() {
                    effects.push(Effect::Load(Load::History));
                }
                effects
            }
            Event::GuiCommand(_) => Vec::new(),
        }
    }

    fn loaded(&mut self, loaded: Loaded) {
        match loaded {
            Loaded::Candidates(c) => self.candidates = c,
            Loaded::Caches(c) => self.caches = Some(c),
            Loaded::Rules(r) => self.rules = Some(r),
            Loaded::History(h) => self.history = Some(h),
            Loaded::Disk(d) => self.disk = Some(d),
            // A late answer for a folder that is no longer open is dropped.
            Loaded::Children(node, entries)
                if self.crumbs.last().is_some_and(|c| c.node == node) =>
            {
                self.entries = entries;
            }
            Loaded::Children(..) => {}
            Loaded::Error(e) => self.message = Some(e),
        }
        self.sort_lists();
        self.set_sel(self.sel());
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use dclean_app::{AppState, JobState, RuleKind};
    use dclean_core::Safety;

    pub fn candidate(path: &str, rule: &str, size: u64, cmd: Option<&str>) -> Candidate {
        Candidate {
            path: path.into(),
            size,
            rule_id: rule.to_lowercase(),
            rule_name: rule.into(),
            ecosystem: rule.into(),
            safety: Safety::Safe,
            marker: None,
            clean_cmd: cmd.map(Into::into),
            restore: "npm install".into(),
            project: None,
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
            ecosystem: "Node.js".into(),
            safety: Safety::Safe,
            kind: RuleKind::Project,
            markers: vec!["package.json".into()],
            dirs: vec!["node_modules".into()],
            paths: Vec::new(),
            clean_cmd: None,
            restore: "npm install".into(),
            enabled,
            found_bytes: 0,
            found_count: 0,
        }
    }

    /// A model after a scan, with two candidates on the Cleanup tab.
    pub fn scanned() -> Model {
        let mut m = Model::new("/home/u".into(), true, false);
        m.update(Action::App(Event::ScanFinished(AppState {
            root: "/home/u".into(),
            scanning: false,
            summary: Some(ScanSummary {
                total_bytes: 20 << 30,
                entries: 120_000,
                unreadable: 3,
                cleanable_bytes: 10 << 30,
                candidates: 2,
                duration_ms: 1500,
            }),
            error: None,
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

    fn press(m: &mut Model, keys: &str) -> Vec<Effect> {
        let mut effects = Vec::new();
        for c in keys.chars() {
            if let Some(a) = m.key(KeyEvent::from(KeyCode::Char(c))) {
                effects.extend(m.update(a));
            }
        }
        effects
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
    fn explorer_sort_switches_between_size_and_name() {
        let mut m = scanned();
        m.update(Action::Tab(Tab::Explorer));
        assert_eq!(m.entries[0].name, "code");
        m.update(Action::Sort);
        assert_eq!(m.sort, Sort::Name);
        assert_eq!(m.entries[0].name, "code");
        m.entries.push(entry(3, "a", 1, 0));
        m.update(Action::Sort);
        m.update(Action::Sort);
        assert_eq!(m.entries[0].name, "a");
    }

    #[test]
    fn events_scan_progress_and_finish_update_the_model() {
        let mut m = Model::new("/home/u".into(), true, false);
        m.update(Action::App(Event::ScanProgress(ScanProgress {
            entries: 10,
            bytes: 100,
            current: "/home/u/x".into(),
        })));
        assert!(m.scanning);
        let effects = scanned_effects();
        assert!(effects.contains(&Effect::Load(Load::Candidates)));
        assert!(effects.contains(&Effect::Load(Load::Children(0))));
    }

    fn scanned_effects() -> Vec<Effect> {
        let mut m = Model::new("/home/u".into(), true, false);
        m.update(Action::App(Event::ScanFinished(AppState {
            root: "/home/u".into(),
            scanning: false,
            summary: Some(ScanSummary {
                total_bytes: 1,
                entries: 1,
                unreadable: 0,
                cleanable_bytes: 0,
                candidates: 0,
                duration_ms: 1,
            }),
            error: None,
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
    fn confirm_trash_asks_once_with_the_size() {
        let mut m = scanned();
        m.update(Action::Tab(Tab::Cleanup));
        press(&mut m, " ");
        assert!(press(&mut m, "d").is_empty());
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
}
