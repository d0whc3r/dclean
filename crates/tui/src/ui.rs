//! Draws the [`Model`]. Every name from the disk goes through [`clean_line`] first.

use dclean_app::{
    Alert, Candidate, JobAction, JobState, Recommendation, RecommendationKind, ScanOutcome,
    ScanPhase, clean_line,
};
use dclean_apps::{PartialReason, Plan, Scope};
use dclean_core::{
    AlertScope, EngineState, GitState, Guard, RuleOrigin, Safety, SizeNote, UnreadableReason,
    format_size,
};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::symbols::border;
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{Block, Cell, Clear, Paragraph, Row, Table, Wrap};

use crate::apps::{at_least, scope_word, size_text};
use crate::mcp::mcp_text;
use crate::model::{
    CleanupRow, Confirm, DELETE_WORD, GroupBy, Model, Pending, Sort, Tab, UpdateState,
};
use crate::overview::{OverviewRow, sparkline};
use crate::rules::origin_word;
use crate::worktrees::{worktree_lines, worktrees_table};

/// The width from which the details pane shows next to the list.
const WIDE: u16 = 100;

const ASCII_BORDER: border::Set = border::Set {
    top_left: "+",
    top_right: "+",
    bottom_left: "+",
    bottom_right: "+",
    vertical_left: "|",
    vertical_right: "|",
    horizontal_top: "-",
    horizontal_bottom: "-",
};

/// The first visible row of a list of `height` rows, so the selected row stays on screen.
pub fn offset(selected: usize, height: u16) -> usize {
    selected.saturating_sub(usize::from(height.saturating_sub(1)))
}

fn safety(s: Safety) -> (&'static str, Color) {
    match s {
        Safety::Safe => ("safe", Color::Green),
        Safety::Caution => ("caution", Color::Yellow),
        Safety::Dangerous => ("danger!", Color::Red),
    }
}

fn plural(n: usize, word: &str) -> String {
    if n == 1 {
        format!("1 {word}")
    } else {
        format!("{n} {word}s")
    }
}

/// "the last scan, 3 hours ago": the age of the cached tree that the app shows while the scan
/// runs.
fn cached_note(m: &Model) -> Option<String> {
    let at = m.cached_at.as_deref()?;
    let age = match dclean_app::seconds_since(at, std::time::SystemTime::now()) {
        Some(s) if s < 60 => "less than a minute ago".to_owned(),
        Some(s) if s < 3600 => format!("{} ago", plural((s / 60) as usize, "minute")),
        Some(s) if s < 86_400 => format!("{} ago", plural((s / 3600) as usize, "hour")),
        Some(s) => format!("{} ago", plural((s / 86_400) as usize, "day")),
        None => format!("at {}", clean_line(at)),
    };
    Some(format!("the last scan, {age}"))
}

fn items(n: usize) -> String {
    plural(n, "item")
}

fn percent(part: u64, whole: u64) -> u64 {
    part.saturating_mul(100).checked_div(whole).unwrap_or(0)
}

impl Model {
    fn block<'a>(&self, title: impl Into<Line<'a>>) -> Block<'a> {
        let set = if self.ascii {
            ASCII_BORDER
        } else {
            border::PLAIN
        };
        Block::bordered().border_set(set).title(title.into().bold())
    }

    pub(crate) fn path(&self, path: &str) -> String {
        let short = match &self.home {
            Some(home) if path.starts_with(home.as_str()) => format!("~{}", &path[home.len()..]),
            _ => path.to_owned(),
        };
        clean_line(&short)
    }

    fn bar(&self, part: u64, whole: u64, width: usize) -> String {
        let fill = usize::try_from(percent(part, whole))
            .unwrap_or(100)
            .min(100)
            * width
            / 100;
        let full = if self.ascii { "#" } else { "\u{2588}" };
        format!("[{}{}]", full.repeat(fill), " ".repeat(width - fill))
    }

    fn spin(&self) -> char {
        ['|', '/', '-', '\\'][self.spinner % 4]
    }
}

pub fn render(frame: &mut Frame, m: &mut Model) {
    let area = frame.area();
    let jobs = if m.jobs.is_empty() {
        0
    } else {
        let rows = if area.height < 20 { 1 } else { 4 };
        m.jobs.len().min(rows) as u16 + 2
    };
    let [header, main, jobs_area, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(jobs),
        Constraint::Length(1),
    ])
    .areas(area);
    m.areas.list = Rect::default();
    render_header(frame, m, header);
    render_main(frame, m, main);
    if jobs > 0 {
        render_jobs(frame, m, jobs_area);
    }
    render_footer(frame, m, footer);
    if m.help {
        render_help(frame, m, area);
    }
    if m.volumes.is_some() {
        render_volumes(frame, m, area);
    }
    if m.confirm.is_some() {
        render_confirm(frame, m, area);
    }
    if !m.color {
        // NO_COLOR: keep the bold and reversed text, drop every color.
        for cell in &mut frame.buffer_mut().content {
            cell.set_fg(Color::Reset).set_bg(Color::Reset);
        }
    }
}

const DISK_WARNING_PCT: u64 = 85;
const DISK_CRITICAL_PCT: u64 = 95;

fn disk_color(used_pct: u64) -> Option<Color> {
    if used_pct >= DISK_CRITICAL_PCT {
        Some(Color::Red)
    } else if used_pct >= DISK_WARNING_PCT {
        Some(Color::Yellow)
    } else {
        None
    }
}

fn volume_label(mount: &str) -> String {
    if mount == "/" || mount.is_empty() {
        return "/".into();
    }
    let last = mount.rsplit('/').find(|s| !s.is_empty()).unwrap_or(mount);
    clean_line(last)
}

const BRAND: &str = " dclean ";

fn render_header(frame: &mut Frame, m: &mut Model, area: Rect) {
    let full = |t: Tab| format!("{} {}", t.index() + 1, t.title());
    let titles: usize = Tab::ALL.iter().map(|&t| full(t).len() + 2).sum();
    let width = usize::from(area.width);
    // The name of the app goes first when it fits; every title goes next, else the last tabs
    // other than the current one show their number only, until the titles fit.
    let brand = titles + BRAND.len() <= width;
    let mut short = [false; Tab::ALL.len()];
    let mut room = titles;
    for &t in Tab::ALL.iter().rev() {
        if room <= width {
            break;
        }
        if t != m.tab {
            short[t.index()] = true;
            room -= full(t).len() - (t.index() + 1).to_string().len();
        }
    }
    let label = |t: Tab| {
        if short[t.index()] {
            (t.index() + 1).to_string()
        } else {
            full(t)
        }
    };
    let tabs = Tab::ALL;
    let mut spans = Vec::new();
    let mut x = 0;
    if brand {
        spans.push(Span::from(BRAND).bold());
        x = BRAND.len() as u16;
    }
    m.areas.tabs.clear();
    for tab in tabs {
        let text = if tab == m.tab {
            format!("[{}]", label(tab))
        } else {
            format!(" {} ", label(tab))
        };
        let width = text.len() as u16;
        m.areas.tabs.push((area.x + x, area.x + x + width, tab));
        x += width;
        spans.push(if tab == m.tab {
            Span::from(text).bold().cyan()
        } else {
            Span::from(text)
        });
    }
    frame.render_widget(Line::from(spans), area);
}

/// The disk meter of the footer: the longest form that fits in `room` columns, else the shortest.
fn disk_status_span(m: &Model, room: usize) -> Option<Span<'static>> {
    let d = m.disk.as_ref()?;
    let pct = percent(d.used_bytes, d.total_bytes);
    let free = format_size(d.free_bytes);
    let volume = volume_label(&d.mount);
    let snap = if d.local_snapshots.is_some_and(|n| n > 0) {
        ", snap"
    } else {
        ""
    };
    let forms = [
        format!(
            " {} {volume} {free} free, {pct}% used{snap} ",
            m.bar(d.used_bytes, d.total_bytes, 8)
        ),
        format!(" {volume} {free} free, {pct}% used{snap} "),
        format!(" {free} free "),
    ];
    let text = forms
        .iter()
        .find(|f| f.chars().count() <= room)
        .unwrap_or(&forms[2])
        .clone();
    let span = Span::from(text);
    Some(match disk_color(pct) {
        Some(color) => span.fg(color).bold(),
        None => span.dim(),
    })
}

/// The free space of each volume after the cleanup of the open confirmation: the longest form
/// that fits in `room` columns, else the shortest. A move to the Trash keeps its bytes on the
/// disk, so it adds nothing to the free space after.
fn free_after_span(m: &Model, room: usize) -> Option<Span<'static>> {
    let free = &m.confirm.as_ref()?.size.as_ref()?.free;
    if free.volumes.is_empty() {
        return None;
    }
    let full: Vec<String> = free
        .volumes
        .iter()
        .map(|v| {
            let trash = if v.trashed > 0 {
                format!(", {} to Trash", format_size(v.trashed_bytes))
            } else {
                String::new()
            };
            format!(
                "{} {} free, {} after{trash}",
                volume_label(&v.mount),
                format_size(v.free_bytes),
                format_size(v.free_after)
            )
        })
        .collect();
    let left_out = if free.left_out.is_empty() {
        String::new()
    } else {
        format!("; {} left out", free.left_out.len())
    };
    let short: Vec<String> = free
        .volumes
        .iter()
        .map(|v| format!("{} after", format_size(v.free_after)))
        .collect();
    let forms = [
        format!(" {}{left_out} ", full.join("; ")),
        format!(" {} ", short.join("; ")),
    ];
    let text = forms
        .iter()
        .find(|f| f.chars().count() <= room)
        .unwrap_or(&forms[1])
        .clone();
    Some(Span::from(text).bold())
}

/// The folder that the last scan copied from the scan before it, and the age of that part.
fn grafted_note(m: &Model) -> Option<String> {
    let grafted = m.grafted.as_ref()?;
    let minutes = dclean_app::seconds_since(&grafted.scanned_at, std::time::SystemTime::now())
        .map_or(0, |seconds| seconds / 60);
    Some(format!(
        " {} from the scan of {minutes} min ago ",
        clean_line(&grafted.path)
    ))
}

fn render_footer(frame: &mut Frame, m: &Model, area: Rect) {
    let left = if let Some(msg) = &m.message {
        Line::from(format!(" ! {}", clean_line(msg)))
            .bold()
            .yellow()
    } else if m.filtering {
        Line::from(format!(
            " /{}_  Enter keep  Esc clear",
            clean_line(&m.filter)
        ))
    } else if m.update_state == UpdateState::Manual {
        Line::from(" Checking for updates…")
    } else if let UpdateState::Ready(version) = &m.update_state {
        Line::from(format!(
            " dclean {} is ready: press U to restart",
            clean_line(version)
        ))
        .bold()
        .green()
    } else {
        let keys = match m.tab {
            _ if m.jobs_focus => "j/k move  c cancel job  J or Esc back",
            Tab::Overview => {
                "Enter open  r rescan  v volumes  E empty Trash  J jobs  U update  ? help  q quit"
            }
            Tab::Explorer => {
                "1-9 tab  j/k move  Enter open  h back  n new rule  s sort  / filter  ? help"
            }
            Tab::Cleanup | Tab::Caches => {
                "space mark  a all  d trash  D delete  x command  y copy  / filter  ? help"
            }
            Tab::Rules => {
                "Enter details  o origin  A approve  t test  e edit  C clone  D remove  ? help"
            }
            Tab::History => "1-9 tab  j/k move  Enter details  / filter  ? help  q quit",
            Tab::Apps => "Enter plan  u uninstall  S system apps  s sort  / filter  ? help",
            Tab::Mcp => "e server  t Trash moves  g GUI link  1-9 tab  ? help  q quit",
            Tab::Worktrees => "P check PRs (gh)  j/k move  Enter details  / filter  ? help",
        };
        let keys = Span::from(format!(" {keys}")).dim();
        match grafted_note(m) {
            Some(note) => Line::from(vec![Span::from(note).cyan(), keys]),
            None => Line::from(keys),
        }
    };
    let room = usize::from(area.width).saturating_sub(left.width());
    if let Some(disk) = free_after_span(m, room).or_else(|| disk_status_span(m, room)) {
        let disk_w = (disk.content.chars().count() as u16).min(area.width);
        let [keys_area, disk_area] =
            Layout::horizontal([Constraint::Fill(1), Constraint::Length(disk_w)]).areas(area);
        frame.render_widget(left, keys_area);
        frame.render_widget(Line::from(disk).right_aligned(), disk_area);
    } else {
        frame.render_widget(left, area);
    }
}

fn render_main(frame: &mut Frame, m: &mut Model, area: Rect) {
    if m.tab == Tab::Overview {
        let text = overview(m);
        frame.render_widget(
            Paragraph::new(text)
                .block(m.block(" Overview "))
                .wrap(Wrap { trim: false }),
            area,
        );
        return;
    }
    if m.tab == Tab::Mcp {
        frame.render_widget(
            Paragraph::new(mcp_text(m))
                .block(m.block(" MCP "))
                .wrap(Wrap { trim: false })
                .scroll((u16::try_from(m.sel()).unwrap_or(u16::MAX), 0)),
            area,
        );
        return;
    }
    let wide = area.width >= WIDE;
    if !wide && m.details {
        render_details(frame, m, area, false);
        return;
    }
    let list = if wide {
        let [list, details] =
            Layout::horizontal([Constraint::Fill(1), Constraint::Length(34)]).areas(area);
        render_details(frame, m, details, true);
        list
    } else {
        area
    };
    render_list(frame, m, list);
}

/// The space freed by day, then the ecosystems and the recommendations that `j`, `k`, and
/// Enter select and open.
fn overview_rows(m: &Model) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    if let Some(a) = m.analysis.as_ref().filter(|a| !a.by_day.is_empty()) {
        let freed: Vec<u64> = a.by_day.iter().map(|d| d.freed_bytes).collect();
        lines.push(Line::from(format!(
            "History:     {}  {} freed on {} cleanup days, the last on {}",
            sparkline(&freed, m.ascii),
            format_size(a.freed_bytes),
            a.by_day.len(),
            a.by_day.last().map_or("", |d| d.day.as_str())
        )));
    }
    let rows = m.overview_rows();
    let max = rows
        .iter()
        .map(|r| match r {
            OverviewRow::Ecosystem {
                artifacts, caches, ..
            } => artifacts + caches,
            OverviewRow::Advice(_) | OverviewRow::Alert(_) => 0,
        })
        .max()
        .unwrap_or(0);
    let mut heading = None;
    for (i, row) in rows.iter().enumerate() {
        let (title, text) = match row {
            OverviewRow::Alert(n) => (
                "Growth alerts (Enter opens what grew):",
                m.alerts
                    .get(*n)
                    .map_or_else(String::new, |a| format!("  {}", alert_line(m, a))),
            ),
            OverviewRow::Ecosystem {
                key,
                artifacts,
                caches,
            } => (
                "By ecosystem (Enter opens Cleanup):",
                format!(
                    "  {:<10} {} {:>10}",
                    clean_line(key),
                    m.bar(artifacts + caches, max, 16),
                    format_size(artifacts + caches)
                ),
            ),
            OverviewRow::Advice(n) => (
                "Recommendations (Enter opens the filtered tab):",
                m.analysis
                    .as_ref()
                    .and_then(|a| a.recommendations.get(*n))
                    .map_or_else(String::new, |r| format!("  {}", advice(m, r))),
            ),
        };
        if heading != Some(title) {
            lines.push(Line::from(""));
            lines.push(Line::from(title).bold());
            heading = Some(title);
        }
        let line = Line::from(text);
        lines.push(if i == m.sel() { line.reversed() } else { line });
    }
    lines
}

/// The rule, its scope, baseline -> current, and the thresholds of one alert.
fn alert_line(m: &Model, a: &Alert) -> String {
    let scope = match (&a.key, a.scope) {
        (Some(key), AlertScope::Project) => format!("project {}", m.path(key)),
        (Some(key), _) => format!("ecosystem {}", clean_line(key)),
        (None, AlertScope::Total) => "total".into(),
        (None, _) => "cleanable".into(),
    };
    let threshold = [
        a.growth_bytes.map(|b| format!("+{}", format_size(b))),
        a.growth_percent.map(|p| format!("+{p}%")),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" or ");
    format!(
        "{}  {scope}  {} -> {}  (threshold {threshold})",
        clean_line(&a.rule_id),
        format_size(a.baseline),
        format_size(a.current)
    )
}

fn advice(m: &Model, r: &Recommendation) -> String {
    match r.kind {
        RecommendationKind::Regrowing => format!(
            "regrowing  {} regrew {} after its last clean",
            m.path(&r.subject),
            format_size(r.bytes)
        ),
        RecommendationKind::Failing => {
            format!(
                "failing    rule {} failed {} times",
                clean_line(&r.subject),
                r.count
            )
        }
        RecommendationKind::Stale => format!(
            "stale      {} holds {}, unchanged for {} days",
            m.path(&r.subject),
            format_size(r.bytes),
            r.count
        ),
    }
}

fn phase_text(phase: ScanPhase) -> &'static str {
    match phase {
        ScanPhase::Tree => "reading the tree",
        ScanPhase::Matching => "matching the rules",
        ScanPhase::Measuring => "measuring the candidates",
        ScanPhase::Caches => "reading the global caches",
    }
}

fn overview(m: &Model) -> Text<'static> {
    let mut lines: Vec<Line> = vec![Line::from(format!("Root:        {}", m.path(&m.root)))];
    if m.scanning {
        let p = m.progress.as_ref();
        // A later phase counts its items: repositories, candidates, or cache folders.
        let items = p
            .filter(|p| p.total > 0)
            .map_or(String::new(), |p| format!(" {} of {}", p.done, p.total));
        lines.push(Line::from(format!(
            "Scanning {}   {}{items}, {:.1} s",
            m.spin(),
            phase_text(p.map_or(ScanPhase::Tree, |p| p.phase)),
            p.map_or(0, |p| p.elapsed_ms) as f64 / 1000.0
        )));
        lines.push(Line::from(format!(
            "             {} entries, {}, {} entries/s",
            p.map_or(0, |p| p.entries),
            format_size(p.map_or(0, |p| p.bytes)),
            p.map_or(0, |p| p.entries_per_sec)
        )));
        if let Some(p) = p {
            lines.push(Line::from(format!("             {}", m.path(&p.current))).dim());
        }
        lines.push(Line::from(format!(
            "Found:       {} so far, {} (partial), {} unreadable",
            plural(m.previews.len(), "candidate"),
            format_size(m.previews.iter().map(Candidate::cleanable_bytes).sum()),
            p.map_or(0, |p| p.unreadable)
        )));
        let mut largest: Vec<&Candidate> = m.previews.iter().collect();
        largest.sort_by_key(|c| std::cmp::Reverse(c.size));
        for c in largest.into_iter().take(5) {
            lines.push(
                Line::from(format!(
                    "             {:>10}  {}",
                    format_size(c.size),
                    m.path(&c.path)
                ))
                .dim(),
            );
        }
        lines.push(Line::from("             Esc cancels the scan.").dim());
    } else if m.outcome == Some(ScanOutcome::Cancelled) {
        lines.push(Line::from("Scan cancelled. Press r to scan again.").yellow());
    } else if let Some(e) = &m.scan_error {
        lines.push(
            Line::from(format!(
                "! Scan failed: {}. Press r to scan again.",
                clean_line(e)
            ))
            .red(),
        );
    } else if m.summary.is_none() {
        lines.push(Line::from("No scan yet. Press r to scan."));
    }
    if let Some(note) = cached_note(m) {
        lines.push(Line::from(format!("Showing:     {note}, until this scan ends")).yellow());
    }
    if let Some(s) = &m.summary {
        // A cached tree has no scan time.
        let took = if m.cached_at.is_some() {
            String::new()
        } else {
            format!(" ({:.1} s)", s.duration_ms as f64 / 1000.0)
        };
        lines.push(Line::from(format!(
            "Scanned:     {} in {} entries{took}, {} unreadable",
            format_size(s.total_bytes),
            s.entries,
            s.unreadable
        )));
        lines.push(Line::from(format!(
            "Reclaimable: {}",
            format_size(m.reclaimable_bytes())
        )));
        lines.push(Line::from(format!(
            "Cleanable:   {} in {} candidates",
            format_size(s.cleanable_bytes),
            s.candidates
        )));
    }
    match &m.caches {
        Some(c) => lines.push(Line::from(format!(
            "Tool caches: {} in {} caches",
            format_size(c.iter().map(Candidate::cleanable_bytes).sum()),
            c.len()
        ))),
        None => lines.push(Line::from("Tool caches: press 4 to measure them").dim()),
    }
    match &m.trash {
        Some(t) if !t.accessible => lines.push(
            Line::from("Trash:       cannot read it; give the terminal Full Disk Access").yellow(),
        ),
        Some(t) => lines.push(Line::from(format!(
            "Trash:       {} in {}{}",
            format_size(t.bytes),
            plural(t.items as usize, "item"),
            if t.items > 0 { ", E empties it" } else { "" }
        ))),
        None => {}
    }
    if let Some(d) = &m.disk {
        lines.push(Line::from(format!(
            "Disk:        {} {}% used, {} free of {}",
            m.bar(d.used_bytes, d.total_bytes, 10),
            percent(d.used_bytes, d.total_bytes),
            format_size(d.free_bytes),
            format_size(d.total_bytes)
        )));
        if let Some(note) = snapshot_note(d.local_snapshots) {
            lines.push(Line::from(format!("             {note}")).dim());
        }
    }
    let active = m.active_jobs();
    if active > 0 {
        let reclaiming = m.reclaiming_bytes();
        let text = if reclaiming > 0 {
            format!(
                "In progress: {} reclaiming {} ({})",
                m.spin(),
                format_size(reclaiming),
                plural(active, "job")
            )
        } else {
            format!("In progress: {} {}", m.spin(), plural(active, "job"))
        };
        lines.push(Line::from(text).cyan());
    }
    let freed = m.freed_immediately();
    let trashed = m.pending_in_trash();
    let session = if trashed > 0 {
        format!(
            "Freed:       {} this session; {} in Trash (pending empty)",
            format_size(freed),
            format_size(trashed)
        )
    } else {
        format!("Freed:       {} this session", format_size(freed))
    };
    lines.push(Line::from(session));
    lines.extend(overview_rows(m));
    if !m.candidates.is_empty() {
        lines.push(Line::from(""));
        lines.push(Line::from("Largest candidates:").bold());
        let mut top: Vec<&Candidate> = m.candidates.iter().collect();
        top.sort_by_key(|c| std::cmp::Reverse(c.size));
        for c in top.iter().take(5) {
            lines.push(Line::from(format!(
                "  {:>10}  {:<10} {}",
                format_size(c.size),
                clean_line(&c.rule_name),
                m.path(&c.path)
            )));
        }
    }
    Text::from(lines)
}

fn render_list(frame: &mut Frame, m: &mut Model, area: Rect) {
    let visible = m.visible();
    let sort = match m.sort {
        Sort::Size => "size",
        Sort::Name => "name",
    };
    let filter = if m.filter.is_empty() {
        String::new()
    } else {
        format!(" filter: {}", clean_line(&m.filter))
    };
    let narrow = area.width < 60;
    let (title, header, widths, rows): (String, Vec<&str>, Vec<Constraint>, Vec<Vec<Cell>>) =
        match m.tab {
            Tab::Explorer => {
                let crumbs: Vec<String> = m.crumbs.iter().map(|c| clean_line(&c.name)).collect();
                let parent = m.crumbs.last().map_or(0, |c| c.size);
                let rows = visible
                    .iter()
                    .map(|&i| {
                        let e = &m.entries[i];
                        let name = if e.is_dir {
                            format!("{}/", clean_line(&e.name))
                        } else {
                            clean_line(&e.name)
                        };
                        let clean_bytes = if e.cleanable_bytes > 0 {
                            format!("{} *", format_size(e.cleanable_bytes))
                        } else {
                            String::new()
                        };
                        let mut cells = vec![
                            Cell::from(format!("{:>10}", format_size(e.size))),
                            Cell::from(format!(
                                "{} {:>3}%",
                                m.bar(e.size, parent, 10),
                                percent(e.size, parent)
                            )),
                            Cell::from(name),
                        ];
                        if !narrow {
                            cells.push(Cell::from(clean_bytes));
                        }
                        cells
                    })
                    .collect();
                let path = m.path(&crumbs.join("/").replacen("//", "/", 1));
                let title = match cached_note(m) {
                    Some(note) => format!(" {path}: {note} "),
                    None => format!(" {path} "),
                };
                let mut widths = vec![
                    Constraint::Length(10),
                    Constraint::Length(17),
                    Constraint::Fill(1),
                ];
                let mut header = vec!["size", "share", "name"];
                if !narrow {
                    widths.push(Constraint::Length(13));
                    header.push("cleanable");
                }
                if narrow {
                    widths[1] = Constraint::Length(0);
                }
                (title, header, widths, rows)
            }
            Tab::Cleanup | Tab::Caches => {
                let list = m.list();
                let grouped = m.is_grouped_cleanup();
                let rows: Vec<Vec<Cell>> = if grouped {
                    m.cleanup_rows()
                        .into_iter()
                        .map(|row| match row {
                            CleanupRow::Group {
                                label,
                                total_bytes,
                                indices,
                                safe,
                                caution,
                                dangerous,
                                collapsed,
                                ..
                            } => {
                                let marked_count = indices
                                    .iter()
                                    .filter(|&&i| m.marked.contains(&list[i].path))
                                    .count();
                                let mark = if marked_count == 0 {
                                    "[ ]"
                                } else if marked_count == indices.len() {
                                    "[x]"
                                } else {
                                    "[-]"
                                };
                                let chevron = match (m.ascii, collapsed) {
                                    (true, true) => ">",
                                    (true, false) => "v",
                                    (false, true) => "▸",
                                    (false, false) => "▾",
                                };
                                let mut breakdown = Vec::new();
                                if safe > 0 {
                                    breakdown.push(format!("{safe}S"));
                                }
                                if caution > 0 {
                                    breakdown.push(format!("{caution}C"));
                                }
                                if dangerous > 0 {
                                    breakdown.push(format!("{dangerous}D"));
                                }
                                let mut cells = vec![
                                    Cell::from(Span::from(mark).bold()),
                                    Cell::from(
                                        Span::from(format!("{:>10}", format_size(total_bytes)))
                                            .bold(),
                                    ),
                                ];
                                if !narrow {
                                    cells.push(Cell::from(""));
                                    cells.push(Cell::from(Span::from(breakdown.join(" ")).dim()));
                                    cells.push(Cell::from(
                                        Span::from(format!(
                                            "{} {}",
                                            indices.len(),
                                            if indices.len() == 1 { "item" } else { "items" }
                                        ))
                                        .dim(),
                                    ));
                                }
                                cells.push(Cell::from(
                                    Span::from(format!("{chevron} {}", clean_line(&label))).bold(),
                                ));
                                cells
                            }
                            CleanupRow::Item(i) => {
                                let c = &list[i];
                                let mark = if m.marked.contains(&c.path) {
                                    "[x]"
                                } else {
                                    "[ ]"
                                };
                                let (word, color) = safety(c.safety);
                                let mut cells = vec![
                                    Cell::from(mark),
                                    Cell::from(format!("{:>10}", format_size(c.size))),
                                ];
                                if !narrow {
                                    cells.push(Cell::from(reclaim(c)));
                                    cells.push(Cell::from(Span::from(word).fg(color)));
                                    cells.push(Cell::from(clean_line(&c.rule_name)));
                                }
                                cells.push(Cell::from(format!(
                                    "  {}{}",
                                    m.path(&c.path),
                                    guard_tag(c)
                                )));
                                cells
                            }
                        })
                        .collect()
                } else {
                    visible
                        .iter()
                        .map(|&i| {
                            let c = &list[i];
                            let mark = if m.marked.contains(&c.path) {
                                "[x]"
                            } else {
                                "[ ]"
                            };
                            let (word, color) = safety(c.safety);
                            let mut cells = vec![
                                Cell::from(mark),
                                Cell::from(format!("{:>10}", format_size(c.size))),
                            ];
                            if !narrow {
                                cells.push(Cell::from(reclaim(c)));
                                cells.push(Cell::from(Span::from(word).fg(color)));
                                cells.push(Cell::from(clean_line(&c.rule_name)));
                            }
                            cells.push(Cell::from(format!("{}{}", m.path(&c.path), guard_tag(c))));
                            cells
                        })
                        .collect()
                };
                let name = if m.tab == Tab::Caches {
                    "Tool caches"
                } else {
                    "Cleanup candidates"
                };
                let loading = m.tab == Tab::Caches && m.caches.is_none();
                let note = if loading && m.summary.is_some() {
                    " (measuring)"
                } else {
                    ""
                };
                let group_tag = if m.tab == Tab::Cleanup && m.group_by != GroupBy::Flat {
                    format!("  group: {}", m.group_by.label())
                } else {
                    String::new()
                };
                let title = format!(" {name}{note}{group_tag}  sort: {sort}{filter} ");
                let (header, widths) = if narrow {
                    (
                        vec!["", "disk", "path"],
                        vec![
                            Constraint::Length(3),
                            Constraint::Length(10),
                            Constraint::Fill(1),
                        ],
                    )
                } else {
                    (
                        vec!["", "disk", "reclaim", "safety", "rule", "path"],
                        vec![
                            Constraint::Length(3),
                            Constraint::Length(10),
                            Constraint::Length(11),
                            Constraint::Length(7),
                            Constraint::Length(14),
                            Constraint::Fill(1),
                        ],
                    )
                };
                (title, header, widths, rows)
            }
            Tab::Rules => {
                let rules = m.rules.as_deref().unwrap_or_default();
                let rows = visible
                    .iter()
                    .map(|&i| {
                        let r = &rules[i];
                        let (word, color) = safety(r.safety);
                        let mut cells = vec![
                            Cell::from(if r.enabled { "[x]" } else { "[ ]" }),
                            Cell::from(clean_line(&r.id)),
                        ];
                        if !narrow {
                            cells.push(Cell::from(origin_word(r.origin)));
                            cells.push(Cell::from(Span::from(word).fg(color)));
                            cells.push(Cell::from(format!("{:>5}", r.found_count)));
                        }
                        cells.push(Cell::from(format!("{:>10}", format_size(r.found_bytes))));
                        cells
                    })
                    .collect();
                let (header, widths) = if narrow {
                    (
                        vec!["on", "rule", "found"],
                        vec![
                            Constraint::Length(3),
                            Constraint::Fill(1),
                            Constraint::Length(10),
                        ],
                    )
                } else {
                    (
                        vec!["on", "rule", "origin", "safety", "count", "found"],
                        vec![
                            Constraint::Length(3),
                            Constraint::Fill(1),
                            Constraint::Length(8),
                            Constraint::Length(7),
                            Constraint::Length(5),
                            Constraint::Length(10),
                        ],
                    )
                };
                let origin = m
                    .rule_origin
                    .map(|o| format!(" [{}]", origin_word(o)))
                    .unwrap_or_default();
                let proposed = rules
                    .iter()
                    .filter(|r| r.origin == RuleOrigin::Proposed)
                    .count();
                let waiting = if proposed > 0 {
                    format!(" - {proposed} proposed, A approves")
                } else {
                    String::new()
                };
                (
                    format!(" Rules{origin}{filter}{waiting} "),
                    header,
                    widths,
                    rows,
                )
            }
            Tab::History => {
                let history = m.history.as_deref().unwrap_or_default();
                let rows = visible
                    .iter()
                    .map(|&i| {
                        let h = &history[i];
                        let method = format!("{:?}", h.method).to_lowercase();
                        let ok = if h.ok {
                            Span::from("ok")
                        } else {
                            Span::from("failed").red()
                        };
                        let mut cells = Vec::new();
                        if !narrow {
                            cells.push(Cell::from(
                                h.at.replace('T', " ").trim_end_matches('Z').to_owned(),
                            ));
                            cells.push(Cell::from(method));
                        }
                        cells.extend([
                            Cell::from(format!("{:>10}", format_size(h.freed_bytes))),
                            Cell::from(ok),
                            Cell::from(m.path(&h.path)),
                        ]);
                        cells
                    })
                    .collect();
                let (header, widths) = if narrow {
                    (
                        vec!["freed", "", "path"],
                        vec![
                            Constraint::Length(10),
                            Constraint::Length(6),
                            Constraint::Fill(1),
                        ],
                    )
                } else {
                    (
                        vec!["at (UTC)", "method", "freed", "", "path"],
                        vec![
                            Constraint::Length(19),
                            Constraint::Length(7),
                            Constraint::Length(10),
                            Constraint::Length(6),
                            Constraint::Fill(1),
                        ],
                    )
                };
                (format!(" History{filter} "), header, widths, rows)
            }
            Tab::Apps => apps_table(m, &visible, narrow, &filter, sort),
            Tab::Worktrees => worktrees_table(m, &visible, &filter),
            Tab::Overview | Tab::Mcp => return,
        };
    let block = m.block(title);
    let inner = block.inner(area);
    let body = Rect {
        y: inner.y + 1,
        height: inner.height.saturating_sub(1),
        ..inner
    };
    m.areas.list = body;
    let start = offset(m.sel(), body.height);
    let empty = rows.is_empty();
    let rows = rows.into_iter().enumerate().skip(start).map(|(i, cells)| {
        let row = Row::new(cells);
        if i == m.sel() && !m.jobs_focus {
            row.add_modifier(Modifier::REVERSED)
        } else {
            row
        }
    });
    let table = Table::new(rows, widths)
        .header(Row::new(header).add_modifier(Modifier::UNDERLINED).dim())
        .column_spacing(1)
        .block(block);
    frame.render_widget(table, area);
    if empty {
        let text = match m.tab {
            _ if !m.filter.is_empty() => "Nothing matches the filter.",
            Tab::Rules | Tab::History => "Loading.",
            _ if m.summary.is_none() => "No scan yet. Press r to scan.",
            Tab::Worktrees if m.worktrees.is_none() => "Loading.",
            Tab::Worktrees => "The last scan found no linked Git worktree.",
            Tab::Caches if m.caches.is_none() => "Measuring the tool caches.",
            _ => "Nothing to clean here.",
        };
        frame.render_widget(Paragraph::new(text).dim(), body);
    }
}

fn render_details(frame: &mut Frame, m: &Model, area: Rect, wide: bool) {
    let mut lines: Vec<Line> = Vec::new();
    let mut add = |k: &str, v: String| {
        lines.push(Line::from(vec![
            Span::from(format!("{k}: ")).bold(),
            Span::from(v),
        ]))
    };
    match (m.tab, m.current()) {
        (Tab::Explorer, Some(i)) => {
            let e = &m.entries[i];
            add("name", clean_line(&e.name));
            add("size", format_size(e.size));
            add("entries", e.descendants.to_string());
            add("cleanable", format_size(e.cleanable_bytes));
            if let Some(eco) = &e.ecosystem {
                add("candidate", clean_line(eco));
            }
            git_lines(m, &mut add);
        }
        (Tab::Cleanup, None) if m.is_grouped_cleanup() => {
            if let Some(CleanupRow::Group {
                label,
                total_bytes,
                indices,
                safe,
                caution,
                dangerous,
                ..
            }) = m.current_cleanup_row()
            {
                add("group", clean_line(&label));
                add("items", indices.len().to_string());
                add("size", format_size(total_bytes));
                add(
                    "safety",
                    format!("{safe} safe, {caution} caution, {dangerous} dangerous"),
                );
            }
        }
        (Tab::Cleanup | Tab::Caches, Some(i)) => {
            let c = &m.list()[i];
            add("rule", clean_line(&c.rule_name));
            if c.size == 0 && c.size_notes.contains(&SizeNote::CloudOnly) {
                add("size", "cloud only, no local space".to_owned());
            }
            add("safety", safety(c.safety).0.to_owned());
            add("action", "move to Trash".to_owned());
            if let Some(cmd) = &c.clean_cmd {
                add("command", clean_line(cmd));
            }
            add("restore", clean_line(&c.restore));
            if let Some(why) = c.guard.as_ref().and_then(Guard::describe) {
                add("guard", clean_line(&why));
            }
            add("path", m.path(&c.path));
            if m.tab == Tab::Cleanup {
                git_lines(m, &mut add);
            }
        }
        (Tab::Rules, Some(i)) => {
            let r = &m.rules.as_deref().unwrap_or_default()[i];
            add("name", clean_line(&r.name));
            add("ecosystem", clean_line(&r.ecosystem));
            let lines = match &m.rule_details {
                Some(d) if d.rule.id == r.id => d.lines(),
                _ => r.detail_lines(),
            };
            for (label, text) in lines {
                add(label, clean_line(&text));
            }
        }
        (Tab::Apps, Some(i)) => {
            let a = &m.apps.as_deref().unwrap_or_default()[i];
            add("name", clean_line(&a.name));
            add("id", clean_line(&a.id));
            if let Some(v) = &a.version {
                add("version", clean_line(v));
            }
            add("scope", scope_word(a.scope).to_owned());
            add("path", m.path(&a.path.to_string_lossy()));
            if let Some(why) = m.app_size(a).and_then(|s| s.partial.as_ref()) {
                lines.push(
                    Line::from(format!("Size is at least this: {}", partial_text(why))).dim(),
                );
            }
            if a.scope == Scope::System {
                lines.push(Line::from("Protected: part of the OS, never removed.").red());
            }
            match m.plan.as_ref().filter(|p| p.app.path == a.path) {
                None => lines.push(Line::from("Enter shows the uninstall plan.").dim()),
                Some(plan) => plan_lines(m, plan, &mut lines),
            }
        }
        (Tab::Worktrees, Some(i)) => {
            let w = &m.worktrees.as_deref().unwrap_or_default()[i];
            worktree_lines(m, w, &mut lines);
        }
        (Tab::History, Some(i)) => {
            let h = &m.history.as_deref().unwrap_or_default()[i];
            add("at", h.at.clone());
            add("rule", clean_line(&h.rule_id));
            add("result", if h.ok { "ok".into() } else { "failed".into() });
            if let Some(e) = &h.error {
                add("error", clean_line(e));
            }
            add("path", m.path(&h.path));
        }
        _ => {}
    }
    if matches!(m.tab, Tab::Cleanup | Tab::Caches) {
        let (n, bytes) = m.marked_bytes();
        lines.push(Line::from(""));
        lines.push(Line::from(format!("Marked: {} {}", items(n), format_size(bytes))).bold());
    }
    let title = if wide {
        " Details "
    } else {
        " Details (Esc closes) "
    };
    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .block(m.block(title)),
        area,
    );
}

/// The rows of the Apps tab: name, sizes, scope, and kind.
fn apps_table<'a>(
    m: &Model,
    visible: &[usize],
    narrow: bool,
    filter: &str,
    sort: &str,
) -> (
    String,
    Vec<&'static str>,
    Vec<Constraint>,
    Vec<Vec<Cell<'a>>>,
) {
    let apps = m.apps.as_deref().unwrap_or_default();
    let rows = visible
        .iter()
        .map(|&i| {
            let a = &apps[i];
            let size = m.app_size(a);
            let measured = |bytes: Option<u64>| format!("{:>10}", size_text(bytes));
            let mut cells = vec![Cell::from(clean_line(&a.name))];
            if !narrow {
                cells.push(Cell::from(measured(size.and_then(|s| s.app_bytes))));
                cells.push(Cell::from(measured(size.map(|s| s.leftover_bytes))));
            }
            let total = size_text(size.map(|_| m.app_total(a)));
            cells.push(Cell::from(match size.and_then(|s| s.partial.as_ref()) {
                // The measured size is a floor: a folder could not be read.
                Some(_) => Line::from(vec![Span::from(at_least(m.ascii)).dim(), Span::from(total)])
                    .right_aligned(),
                None => Line::from(total).right_aligned(),
            }));
            let scope = Span::from(scope_word(a.scope));
            cells.push(Cell::from(match a.scope {
                Scope::System => scope.red(),
                Scope::Root => scope.yellow(),
                Scope::User => scope,
            }));
            if !narrow {
                cells.push(Cell::from(format!("{:?}", a.source).to_lowercase()));
            }
            cells
        })
        .collect();
    let (header, widths) = if narrow {
        (
            vec!["app", "total", "scope"],
            vec![
                Constraint::Fill(1),
                Constraint::Length(12),
                Constraint::Length(6),
            ],
        )
    } else {
        (
            vec!["app", "app size", "leftovers", "total", "scope", "kind"],
            vec![
                Constraint::Fill(1),
                Constraint::Length(10),
                Constraint::Length(10),
                Constraint::Length(12),
                Constraint::Length(6),
                Constraint::Length(7),
            ],
        )
    };
    let note = m.apps_note();
    let system = if m.show_system { "" } else { ", system hidden" };
    let total: u64 = visible.iter().map(|&i| m.app_total(&apps[i])).sum();
    let title = format!(
        " Apps{note}  {} {}{system}  sort: {sort}{filter} ",
        visible.len(),
        format_size(total)
    );
    (title, header, widths, rows)
}

/// Why a size is incomplete, with the next step on macOS when the cause is a permission.
fn partial_text(why: &PartialReason) -> String {
    let next = if cfg!(target_os = "macos") && why.reason == UnreadableReason::Denied {
        "; give the terminal Full Disk Access to count it"
    } else {
        ""
    };
    format!("{}{next}", clean_line(&why.to_string()))
}

/// The Git state of the selected folder, once it is read and when the folder is in a checkout:
/// the work that a move to the Trash would lose, or why the state is unknown, and the checkout.
fn git_lines(m: &Model, add: &mut impl FnMut(&str, String)) {
    let Some((path, Some(report))) = &m.git else {
        return;
    };
    if m.git_path().as_ref() != Some(path) {
        return;
    }
    let root = match &report.state {
        GitState::Checked { root, .. } | GitState::Unknown { root, .. } => root,
    };
    let work = report.work.as_deref().unwrap_or("no work to lose");
    add("git", clean_line(work));
    add("checkout", m.path(&root.to_string_lossy()));
}

/// The uninstall plan in the details pane: the warning, the items, and the key.
fn plan_lines(m: &Model, plan: &Plan, lines: &mut Vec<Line<'static>>) {
    lines.push(Line::from(""));
    if plan.running {
        lines.push(
            Line::from(format!(
                "! {} is running: quit it first.",
                clean_line(&plan.app.name)
            ))
            .yellow(),
        );
    }
    lines.push(Line::from("Plan:").bold());
    for i in &plan.items {
        let root = if i.needs_root { " root" } else { "" };
        lines.push(Line::from(format!(
            "{:>9} {:<6}{root} {}",
            format_size(i.size),
            format!("{:?}", i.confidence).to_lowercase(),
            m.path(&i.path.to_string_lossy())
        )));
        if let Some(why) = &i.partial {
            lines.push(Line::from(format!("          at least: {}", partial_text(why))).dim());
        }
    }
    for why in &plan.unreadable_dirs {
        lines.push(Line::from(format!("Leftovers can be missing: {}", partial_text(why))).dim());
    }
    if let Some(cmd) = &plan.command {
        lines.push(Line::from(format!("Remove with: {}", clean_line(cmd))).dim());
    }
    if plan.app.scope != Scope::System {
        lines.push(Line::from("u moves the high and medium items to the Trash.").dim());
    }
}

fn render_jobs(frame: &mut Frame, m: &Model, area: Rect) {
    let block = m.block(if m.jobs_focus {
        " Jobs (c cancel, Esc back) "
    } else {
        " Jobs (J) "
    });
    let height = block.inner(area).height;
    // Without focus the panel follows the newest jobs; with focus it follows the selection.
    let start = if m.jobs_focus {
        offset(m.job_selected, height)
    } else {
        m.jobs.len().saturating_sub(usize::from(height))
    };
    let lines: Vec<Line> = m
        .jobs
        .iter()
        .enumerate()
        .skip(start)
        .map(|(i, j)| {
            let action = match j.action {
                JobAction::Trash => "trash",
                JobAction::Delete => "delete",
                JobAction::Command => "command",
                JobAction::Uninstall => "uninstall",
                JobAction::EmptyTrash => "empty",
                JobAction::Duplicate => "duplicate",
                JobAction::Entry => "entry",
            };
            let state = match j.state {
                JobState::Queued => Span::from("queued"),
                JobState::Running => Span::from(format!("{} running", m.spin())).cyan(),
                JobState::Done => {
                    Span::from(format!("ok, {} freed", format_size(j.freed_bytes))).green()
                }
                JobState::Failed => Span::from(format!(
                    "failed: {}",
                    clean_line(j.error.as_deref().unwrap_or(""))
                ))
                .red(),
                JobState::Cancelled => Span::from("cancelled").dim(),
            };
            let line = Line::from(vec![
                Span::from(format!("{action:<8}{}  ", m.path(&j.path))),
                state,
            ]);
            if m.jobs_focus && i == m.job_selected {
                line.add_modifier(Modifier::REVERSED)
            } else {
                line
            }
        })
        .collect();
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

/// A centered box of at most `width` x `height`.
fn popup(area: Rect, width: u16, height: u16) -> Rect {
    let width = width.min(area.width);
    let height = height.min(area.height);
    Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + (area.height - height) / 2,
        width,
        height,
    }
}

fn render_confirm(frame: &mut Frame, m: &Model, area: Rect) {
    let Some(c) = &m.confirm else { return };
    let size = format_size(c.bytes);
    let (title, lines) = match &c.pending {
        Pending::Quit => (
            " Quit ",
            vec![
                Line::from(format!("{} still running.", plural(m.active_jobs(), "job"))),
                Line::from("Quit anyway? A running job stops."),
                Line::from(""),
                Line::from("[y] quit   [n] stay").bold(),
            ],
        ),
        // An uninstall moves its items to the Trash.
        Pending::Jobs(
            JobAction::Trash | JobAction::Uninstall | JobAction::Duplicate | JobAction::Entry,
            paths,
        ) => (
            " Move to Trash ",
            ask_lines(format!("Move {} to the Trash?", items(paths.len())), c),
        ),
        Pending::Jobs(JobAction::Command, paths) => (
            " Run clean command ",
            ask_lines(
                format!("Run the clean command of {}?", items(paths.len())),
                c,
            ),
        ),
        Pending::MixedJobs(requests) => {
            let cmds = requests
                .iter()
                .filter(|r| r.action == JobAction::Command)
                .count();
            let trashed = requests.len() - cmds;
            (
                " Clean selection ",
                ask_lines(
                    format!("Run {cmds} clean command(s) and move {trashed} to Trash?"),
                    c,
                ),
            )
        }
        Pending::EmptyTrash { items: count } => (
            " ! Empty Trash ",
            vec![
                Line::from(format!(
                    "Empty the Trash ({size}, {})?",
                    items(*count as usize)
                ))
                .bold(),
                Line::from("This deletes them for good. You cannot undo it."),
                Line::from(format!("Type {DELETE_WORD} and press Enter:")),
                Line::from(format!("> {}_", clean_line(&c.typed))).bold(),
                Line::from("Esc cancels.").dim(),
            ],
        ),
        Pending::AllowTrash(_) => (
            " Allow Trash moves ",
            vec![
                Line::from("Let AI clients move files to the Trash?").bold(),
                Line::from("They can move scan candidates and uninstall"),
                Line::from("plan items without asking you."),
                Line::from("Nothing is deleted for good."),
                Line::from(""),
                Line::from("[y] yes   [n] no").bold(),
            ],
        ),
        Pending::DeleteRule { id, origin } => (
            " Remove rule ",
            vec![
                Line::from(match origin {
                    RuleOrigin::Override => {
                        format!("Reset the rule {} to the built-in rule?", clean_line(id))
                    }
                    RuleOrigin::Proposed => {
                        format!("Discard the proposed rule {}?", clean_line(id))
                    }
                    _ => format!("Delete the rule {}?", clean_line(id)),
                }),
                Line::from("Its file in rules.d goes away."),
                Line::from(""),
                Line::from("[y] yes   [n] no").bold(),
            ],
        ),
        Pending::Jobs(JobAction::Delete | JobAction::EmptyTrash, paths) => (
            " ! Delete permanently ",
            vec![Line::from(format!("Delete {} permanently?", items(paths.len()))).bold()]
                .into_iter()
                .chain(size_lines(c))
                .chain([
                    Line::from("You cannot undo it."),
                    Line::from(format!("Type {DELETE_WORD} and press Enter:")),
                    Line::from(format!("> {}_", clean_line(&c.typed))).bold(),
                    Line::from("Esc cancels.").dim(),
                ])
                .collect(),
        ),
    };
    let rect = popup(area, 46, lines.len() as u16 + 2);
    frame.render_widget(Clear, rect);
    let block = m.block(title).border_style(Style::new().red());
    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .block(block),
        rect,
    );
}

/// The mark of a candidate that a bulk selection skips, empty when it has none.
fn guard_tag(c: &Candidate) -> &'static str {
    match c.guard {
        Some(Guard::Tracked { .. }) => " [tracked]",
        Some(Guard::Busy { .. }) => " [busy]",
        Some(Guard::Unknown { .. }) => " [unknown]",
        Some(Guard::DeviceSupport { version: None, .. }) => " [report]",
        Some(Guard::DeviceSupport { newest: true, .. }) => " [keep]",
        Some(Guard::DeviceSupport { .. }) => " [older]",
        Some(Guard::Archive(_)) => " [archive]",
        Some(Guard::ContainerEngine(ref e)) => match e.state {
            EngineState::Ok => "",
            EngineState::Remote => " [remote]",
            EngineState::Unavailable => " [stopped]",
            EngineState::Timeout => " [timeout]",
            EngineState::Unsupported => " [unreadable]",
        },
        Some(Guard::Clear) | None => "",
    }
}

/// The reclaimable bytes of `c`, with `~` when they are an estimate.
fn reclaim(c: &Candidate) -> String {
    let tilde = if c.estimated { "~" } else { "" };
    format!(
        "{:>11}",
        format!("{tilde}{}", format_size(c.reclaimable_bytes))
    )
}

/// The lines of a yes or no question about a cleanup: the question, the sizes, and the keys.
fn ask_lines(question: String, c: &Confirm) -> Vec<Line<'static>> {
    let mut lines = vec![Line::from(question)];
    lines.extend(size_lines(c));
    lines.extend([Line::from(""), Line::from("[y] yes   [n] no").bold()]);
    lines
}

/// The disk, logical, and reclaimable bytes of a cleanup confirmation, with the reason of each
/// estimate.
fn size_lines(c: &Confirm) -> Vec<Line<'static>> {
    let Some(s) = &c.size else {
        return vec![Line::from(format!("Disk {}; measuring...", format_size(c.bytes))).dim()];
    };
    let tilde = if s.estimated { "~" } else { "" };
    let mut lines = vec![
        Line::from(format!(
            "Disk {}, logical {}.",
            format_size(s.size),
            format_size(s.logical_bytes)
        )),
        Line::from(format!(
            "Reclaimable: {tilde}{}.",
            format_size(s.reclaimable_bytes)
        )),
    ];
    lines.extend(s.size_notes.iter().filter_map(|&n| {
        let label = match n {
            _ if n.is_estimate() => "estimate",
            SizeNote::CloudOnly => "note",
            _ => return None,
        };
        Some(Line::from(format!("{label}: {}", n.reason())).dim())
    }));
    lines
}

/// The snapshot note of the Overview disk line: `None` when the volume has no local snapshots.
fn snapshot_note(local_snapshots: Option<u32>) -> Option<String> {
    match local_snapshots {
        Some(0) => None,
        Some(n) => Some(format!(
            "{}: free space may not grow after a cleanup",
            plural(n as usize, "local snapshot")
        )),
        None => Some("snapshot analysis unavailable on this filesystem".into()),
    }
}

const HELP: [(&str, &str); 23] = [
    ("1-9, Tab", "switch tab"),
    ("j/k, arrows", "move, or scroll the MCP tab"),
    ("Enter, l", "open folder, details, plan, or an Overview row"),
    ("h, Backspace", "back to the parent folder"),
    ("space", "mark, or switch a rule"),
    ("a", "mark all, or none"),
    ("d", "move to the Trash"),
    ("D", "delete, or remove a rule"),
    ("x, E", "clean command, empty Trash"),
    ("y, Y", "copy as agent prompt, as paths"),
    ("/", "filter; eco:js keeps one ecosystem"),
    ("s", "sort by size or name"),
    ("r, v", "scan again, pick a volume to scan"),
    ("J, c", "focus the jobs, cancel a job"),
    ("S, u", "apps: system apps, uninstall"),
    ("o, t", "rules: origin filter, test"),
    ("A, e, C", "rules: approve, edit, clone"),
    ("n", "explorer: rule from folder"),
    ("e, t, g", "mcp: server, Trash, GUI link"),
    ("Esc", "close, or stop the scan"),
    ("?, U", "help, update or restart"),
    ("q, Ctrl+C", "quit"),
    ("mouse", "click a tab or row, scroll"),
];

/// The list of the mounted volumes: Enter scans the selected one.
fn render_volumes(frame: &mut Frame, m: &Model, area: Rect) {
    let Some(volumes) = &m.volumes else { return };
    let rect = popup(area, 72, volumes.len() as u16 + 2);
    let rows = usize::from(rect.height.saturating_sub(2));
    let lines: Vec<Line> = volumes
        .iter()
        .enumerate()
        .skip(offset(m.volume_selected, rect.height.saturating_sub(2)))
        .take(rows)
        .map(|(i, v)| {
            let line = Line::from(format!(
                " {:<20} {:>10} free of {:<10} {}",
                clean_line(&v.name),
                format_size(v.free_bytes),
                format_size(v.total_bytes),
                clean_line(&v.mount),
            ));
            if i == m.volume_selected {
                line.reversed()
            } else {
                line
            }
        })
        .collect();
    frame.render_widget(Clear, rect);
    frame.render_widget(
        Paragraph::new(lines).block(m.block(" Volumes (Enter scans, Esc closes) ")),
        rect,
    );
}

fn render_help(frame: &mut Frame, m: &Model, area: Rect) {
    let lines: Vec<Line> = HELP
        .iter()
        .map(|(k, v)| Line::from(format!("{k:<13} {v}")))
        .collect();
    let rect = popup(area, 50, lines.len() as u16 + 2);
    frame.render_widget(Clear, rect);
    frame.render_widget(
        Paragraph::new(lines).block(
            m.block(" Keys (any key closes) ")
                .title_bottom(format!(" Docs: {} ", dclean_app::DOCS_URL)),
        ),
        rect,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::tests::{candidate, job, press, rule, scanned};
    use crate::model::{Action, Effect, Load, Loaded};
    use dclean_app::{DiskUsage, HistoryEntry, HistoryMethod, JobRequest, JobState};
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    fn draw(m: &mut Model, width: u16, height: u16) -> String {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).expect("test terminal");
        terminal.draw(|f| render(f, m)).expect("draw");
        terminal.backend().to_string()
    }

    /// A model with data in every tab.
    fn full() -> Model {
        let mut m = scanned();
        m.update(Action::Loaded(Loaded::Disk(DiskUsage {
            total_bytes: 500 << 30,
            used_bytes: 88 << 30,
            free_bytes: 412 << 30,
            mount: "/".into(),
            local_snapshots: Some(0),
        })));
        m.update(Action::Loaded(Loaded::Trash(dclean_core::TrashStatus {
            bytes: 2 << 30,
            items: 7,
            accessible: true,
            dirs: vec!["/home/u/.local/share/Trash/files".into()],
        })));
        m.update(Action::Loaded(Loaded::Caches(vec![
            crate::model::tests::candidate("/home/u/.gradle/caches", "Gradle", 1 << 30, None),
        ])));
        m.update(Action::Loaded(Loaded::Rules(vec![
            rule("node-modules", true),
            rule("gradle", false),
        ])));
        let app = |name: &str, scope| dclean_apps::InstalledApp {
            id: format!("org.example.{name}"),
            name: name.into(),
            version: None,
            path: format!("/Applications/{name}.app").into(),
            source: dclean_apps::Source::Bundle,
            package: None,
            scope,
        };
        crate::model::tests::read_apps(
            &mut m,
            &[app("Editor", Scope::User), app("Office", Scope::Root)],
            &[crate::model::tests::app_size(
                "/Applications/Editor.app",
                Some(700 << 20),
                3 << 30,
            )],
        );
        m.update(Action::Loaded(Loaded::History(vec![HistoryEntry {
            at: "2026-12-07T10:00:00Z".into(),
            path: "/home/u/old/node_modules".into(),
            method: HistoryMethod::Trash,
            freed_bytes: 300 << 20,
            ok: true,
            error: None,
            rule_id: "node-modules".into(),
            ecosystem: "Node.js".into(),
            project: None,
            safety: Safety::Safe,
            command: None,
        }])));
        m.update(Action::App(dclean_app::Event::JobUpdated(job(
            1,
            JobState::Done,
        ))));
        m.update(Action::App(dclean_app::Event::JobUpdated(job(
            2,
            JobState::Queued,
        ))));
        // Marks the largest candidate, the first row of Cleanup.
        m.update(Action::Tab(Tab::Cleanup));
        m.update(Action::Mark);
        // Mark moves down; the selection goes back to the first row.
        m.update(Action::Up);
        m.update(Action::Tab(Tab::Overview));
        m
    }

    fn on_tab(tab: Tab, width: u16, height: u16) -> String {
        let mut m = full();
        m.update(Action::Tab(tab));
        draw(&mut m, width, height)
    }

    #[test]
    fn snapshot_tabs() {
        for (tab, width, height) in [
            (Tab::Overview, 80, 24),
            (Tab::Cleanup, 80, 24),
            // From 100 columns the details pane shows next to the list.
            (Tab::Cleanup, 110, 24),
            (Tab::Cleanup, 40, 12),
        ] {
            let name = format!("{}_{width}x{height}", tab.title().to_lowercase());
            insta::assert_snapshot!(name, on_tab(tab, width, height));
        }
    }

    #[test]
    fn worktrees_tab_shows_the_state_and_the_evidence() {
        let row =
            |name: &str, state: dclean_core::WorktreeState, evidence: &str| dclean_core::Worktree {
                path: format!("/w/{name}").into(),
                branch: Some(name.into()),
                head: "a".repeat(40),
                repo: "/w/main".into(),
                git_dir: "/w/main/.git".into(),
                size: 1 << 20,
                state,
                label: state.label().into(),
                cleanable: state.cleanable(),
                evidence: evidence.into(),
                dev: 1,
                ino: 2,
            };
        let mut m = full();
        let effects = m.update(Action::Tab(Tab::Worktrees));
        assert!(effects.contains(&Effect::Load(Load::Worktrees)));
        m.update(Action::Loaded(Loaded::Worktrees(vec![
            row(
                "done",
                dclean_core::WorktreeState::Integrated,
                "HEAD is in origin/HEAD",
            ),
            row(
                "wip",
                dclean_core::WorktreeState::NotPushed,
                "commits that no remote has: 2",
            ),
        ])));
        let text = draw(&mut m, 120, 24);
        assert!(text.contains("Integrated"), "{text}");
        assert!(text.contains("Not pushed"), "{text}");
        assert!(text.contains("evidence: HEAD is in origin/HEAD"), "{text}");
        assert_eq!(press(&mut m, "P"), vec![Effect::Load(Load::WorktreePrs)]);
    }

    #[test]
    fn overview_shows_the_reclaimable_total_at_40x12() {
        assert!(on_tab(Tab::Overview, 40, 12).contains("Reclaimable: 13.0 GiB"));
    }

    #[test]
    fn apps_show_the_sizes_and_hide_system_apps() {
        for (width, height) in [(80, 24), (40, 12)] {
            let text = on_tab(Tab::Apps, width, height);
            assert!(text.contains("system hidden"), "{text}");
            let editor = text.lines().find(|l| l.contains("Editor")).unwrap_or("");
            assert!(editor.contains("3.7 GiB"), "{text}");
            let office = text.lines().find(|l| l.contains("Office")).unwrap_or("");
            assert!(office.contains(" - "), "an unmeasured app shows -: {text}");
            let footer = text.lines().last().unwrap_or("");
            assert!(footer.contains("u uninstall"), "{text}");
        }
    }

    #[test]
    fn caches_show_the_cache_and_the_safety_column_only_when_wide() {
        for (width, height, safety) in [(80, 24, true), (40, 12, false)] {
            let text = on_tab(Tab::Caches, width, height);
            let row = text
                .lines()
                .find(|l| l.contains("/home/u/.gradle/caches"))
                .unwrap_or("");
            assert!(row.contains("1.0 GiB"), "{text}");
            assert_eq!(text.contains("safety"), safety, "{text}");
        }
    }

    #[test]
    fn explorer_shows_the_share_column_only_when_wide() {
        assert!(on_tab(Tab::Explorer, 80, 24).contains("75% code/"));
        let narrow = on_tab(Tab::Explorer, 40, 12);
        assert!(
            narrow.contains("code/") && !narrow.contains('%'),
            "{narrow}"
        );
    }

    #[test]
    fn history_shows_the_time_and_the_freed_bytes() {
        let text = on_tab(Tab::History, 80, 24);
        assert!(text.contains("2026-12-07 10:00:00"), "{text}");
        assert!(text.contains("300.0 MiB ok"), "{text}");
        assert!(on_tab(Tab::History, 40, 12).contains("300.0 MiB ok"));
    }

    #[test]
    fn rules_show_the_state_and_the_origin() {
        let text = on_tab(Tab::Rules, 80, 24);
        for want in ["[x] node-modules", "[ ] gradle", "builtin"] {
            assert!(text.contains(want), "{want} in {text}");
        }
        let narrow = on_tab(Tab::Rules, 40, 12);
        assert!(narrow.contains("[x] node-modules") && narrow.contains("[ ] gradle"));
    }

    #[test]
    fn snapshot_delete_confirm() {
        let mut m = full();
        m.update(Action::Tab(Tab::Cleanup));
        m.update(Action::Delete);
        m.update(Action::Input('d'));
        insta::assert_snapshot!(draw(&mut m, 80, 24));
    }

    /// `make screenshots` sets `DCLEAN_DOCS_TUI` to the file of the text capture of the docs site.
    #[test]
    fn docs_capture() {
        let Some(file) = std::env::var_os("DCLEAN_DOCS_TUI") else {
            return;
        };
        let mut m = full();
        // The backend text quotes each row.
        let text: String = draw(&mut m, 110, 30)
            .lines()
            .map(|row| format!("{}\n", row.trim_matches('"').trim_end()))
            .collect();
        std::fs::write(file, text).expect("write the TUI capture");
    }

    #[test]
    fn help_names_the_docs() {
        let mut m = full();
        m.update(Action::Help);
        assert!(draw(&mut m, 80, 24).contains(dclean_app::DOCS_URL));
    }

    #[test]
    fn volumes_list_shows_each_volume_and_marks_the_selected_one() {
        let mut m = full();
        m.update(Action::Loaded(Loaded::Volumes(vec![
            crate::model::tests::volume("/", "/"),
            crate::model::tests::volume("/Volumes/Backup", "Backup"),
        ])));
        m.update(Action::Down);

        let screen = draw(&mut m, 80, 24);

        assert!(
            screen.contains("Volumes (Enter scans, Esc closes)"),
            "{screen}"
        );
        assert!(screen.contains("Backup"), "{screen}");
        assert!(screen.contains("100.0 GiB free of 500.0 GiB"), "{screen}");
        assert_eq!(m.volume_selected, 1);
    }

    #[test]
    fn volumes_list_draws_only_the_selected_row_reversed() {
        let mut m = full();
        m.update(Action::Loaded(Loaded::Volumes(vec![
            crate::model::tests::volume("/", "/"),
            crate::model::tests::volume("/Volumes/Backup", "Backup"),
        ])));
        m.update(Action::Down);
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).expect("test terminal");
        terminal.draw(|f| render(f, &mut m)).expect("draw");
        let buffer = terminal.backend().buffer();
        let (w, h) = (buffer.area.width, buffer.area.height);
        // The cell where `/Volumes/Backup` starts, the mount point of the selected row.
        let at = (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .find(|&(x, y)| {
                "/Volumes/Backup"
                    .chars()
                    .zip(x..w)
                    .all(|(c, cx)| buffer[(cx, y)].symbol() == c.to_string())
            })
            .expect("the Backup row");
        let reversed = |(x, y): (u16, u16)| buffer[(x, y)].modifier.contains(Modifier::REVERSED);

        assert!(reversed(at), "the selected row");
        assert!(!reversed((at.0, at.1 - 1)), "the row of / above it");
    }

    #[test]
    fn snapshot_help() {
        let mut m = full();
        m.update(Action::Help);
        insta::assert_snapshot!(draw(&mut m, 80, 24));
    }

    #[test]
    fn a_click_on_a_tab_title_opens_the_tab() {
        let mut m = full();
        let header = draw(&mut m, 80, 24);
        let first = header.lines().next().unwrap_or("");
        // The backend text starts each row with a quote.
        let x = first.find("4 Caches").expect("the Caches tab title") - 1;
        let click = ratatui::crossterm::event::MouseEvent {
            kind: ratatui::crossterm::event::MouseEventKind::Down(
                ratatui::crossterm::event::MouseButton::Left,
            ),
            column: u16::try_from(x).expect("a column"),
            row: 0,
            modifiers: ratatui::crossterm::event::KeyModifiers::NONE,
        };
        let action = m.mouse(click).expect("an action");
        m.update(action);
        assert!(draw(&mut m, 80, 24).contains("Tool caches"));
    }

    #[test]
    fn mixed_jobs_confirm_counts_the_commands_and_the_trash_moves() {
        let mut m = full();
        press(&mut m, "3j ");
        press(&mut m, "X");
        let text = draw(&mut m, 80, 24);
        assert!(text.contains("Clean selection"), "{text}");
        assert!(
            text.contains("Run 1 clean command(s) and move 1 to Trash?"),
            "{text}"
        );
        assert!(text.contains("Disk 10.0 GiB; measuring..."), "{text}");
    }

    #[test]
    fn snapshot_note_on_overview_disk_line() {
        let disk = |local_snapshots| {
            let mut m = full();
            m.update(Action::Loaded(Loaded::Disk(DiskUsage {
                total_bytes: 500 << 30,
                used_bytes: 88 << 30,
                free_bytes: 412 << 30,
                mount: "/".into(),
                local_snapshots,
            })));
            draw(&mut m, 120, 30)
        };
        let some = disk(Some(3));
        assert!(
            some.contains("3 local snapshots: free space may not grow after a cleanup"),
            "{some}"
        );
        assert!(
            some.contains("used, snap "),
            "the footer marks snapshots: {some}"
        );
        let unavailable = disk(None);
        assert!(
            unavailable.contains("snapshot analysis unavailable on this filesystem"),
            "{unavailable}"
        );
        let none = disk(Some(0));
        assert!(!none.contains("snapshot"), "{none}");
        assert!(!none.contains("snap "), "{none}");
    }

    #[test]
    fn snapshot_and_cloud_reasons_in_confirmation() {
        let mut m = full();
        m.update(Action::Tab(Tab::Cleanup));
        m.update(Action::Trash);
        let requests = vec![JobRequest {
            path: "/home/u/code/dclean/target".into(),
            action: JobAction::Trash,
        }];
        let size = dclean_app::SelectionSize {
            count: 1,
            size: 8 << 30,
            logical_bytes: 9 << 30,
            reclaimable_bytes: 8 << 30,
            estimated: true,
            size_notes: vec![SizeNote::Snapshots, SizeNote::CloudOnly],
            free: dclean_app::FreeAfter {
                volumes: Vec::new(),
                left_out: Vec::new(),
            },
        };
        m.update(Action::Loaded(Loaded::Selection(requests, size)));
        let text = draw(&mut m, 120, 30);
        // The dialog wraps the long reason.
        assert!(
            text.contains("estimate: local snapshots keep the blocks of")
                && text.contains("deleted files until they expire"),
            "{text}"
        );
        assert!(
            text.contains("note: cloud-only files take no local space"),
            "{text}"
        );
    }

    #[test]
    fn snapshot_free_cloud_only_candidate_state() {
        let mut m = full();
        let mut cloud = crate::model::tests::candidate("/home/u/Drive/build", "Cargo", 0, None);
        cloud.logical_bytes = 4 << 30;
        cloud.reclaimable_bytes = 0;
        cloud.size_notes = vec![SizeNote::CloudOnly];
        m.update(Action::Loaded(Loaded::Candidates(vec![cloud])));
        m.update(Action::Tab(Tab::Cleanup));
        let text = draw(&mut m, 120, 30);
        assert!(text.contains("size: cloud only, no local space"), "{text}");
    }

    #[test]
    fn tui_shows_git_state() {
        use crate::model::Effect;
        use dclean_core::GitReport;

        let mut m = full();
        let first = "/home/u/Drive/build".to_string();
        let second = "/home/u/Drive/web/node_modules".to_string();
        m.update(Action::Loaded(Loaded::Candidates(vec![
            crate::model::tests::candidate(&first, "Cargo", 2 << 20, None),
            crate::model::tests::candidate(&second, "Node.js", 1 << 20, None),
        ])));
        // The read of the Explorer selection still runs, so the move to Cleanup waits for it.
        let (explorer, _) = m.git.clone().unwrap();
        assert!(m.git_reading);
        let effects = m.update(Action::Tab(Tab::Cleanup));
        assert!(
            !effects.iter().any(|e| matches!(e, Effect::GitState(_))),
            "{effects:?}"
        );
        // That read ends: the read of the selected candidate starts in the same update.
        let next = m.update(Action::Loaded(Loaded::GitState(explorer, None)));
        assert_eq!(next, [Effect::GitState(first.clone())]);
        // Once for each path, and one read at a time.
        assert!(m.update(Action::Tick).is_empty());
        let moved = m.update(Action::Down);
        assert!(
            !moved.iter().any(|e| matches!(e, Effect::GitState(_))),
            "{moved:?}"
        );
        let next = m.update(Action::Loaded(Loaded::GitState(first.clone(), None)));
        assert_eq!(next, [Effect::GitState(second.clone())]);

        let checked = GitState::Checked {
            root: "/home/u/Drive".into(),
            changed: 2,
            untracked: 0,
            stashes: 1,
            unpushed: 0,
        };
        let work = Some("2 changed files, 1 stash".to_owned());
        m.update(Action::Loaded(Loaded::GitState(
            second.clone(),
            Some(GitReport {
                state: checked,
                work,
            }),
        )));
        let text = draw(&mut m, 120, 30);
        assert!(text.contains("git: 2 changed files, 1 stash"), "{text}");
        assert!(text.contains("checkout: /home/u/Drive"), "{text}");
        let unknown = GitState::Unknown {
            root: "/home/u/Drive".into(),
            reason: "git status failed".into(),
        };
        let work = Some("the Git state is unknown: git status failed".to_owned());
        m.update(Action::Loaded(Loaded::GitState(
            second,
            Some(GitReport {
                state: unknown,
                work,
            }),
        )));
        let text = draw(&mut m, 120, 30);
        assert!(text.contains("git: the Git state is unknown"), "{text}");
    }

    #[test]
    fn confirm_shows_reclaimable_and_the_estimate_reason() {
        let mut m = full();
        m.update(Action::Tab(Tab::Cleanup));
        let effects = m.update(Action::Trash);
        let requests = vec![JobRequest {
            path: "/home/u/code/dclean/target".into(),
            action: JobAction::Trash,
        }];
        assert_eq!(
            effects,
            [crate::model::Effect::MeasureSelection(requests.clone())]
        );
        let size = dclean_app::SelectionSize {
            count: 1,
            size: 8 << 30,
            logical_bytes: 9 << 30,
            reclaimable_bytes: 6 << 30,
            estimated: true,
            size_notes: vec![
                dclean_core::SizeNote::HardLinks,
                dclean_core::SizeNote::Clones,
            ],
            free: dclean_app::FreeAfter {
                volumes: Vec::new(),
                left_out: Vec::new(),
            },
        };
        // An answer for another selection is dropped.
        m.update(Action::Loaded(Loaded::Selection(
            vec![JobRequest {
                path: "/x".into(),
                action: JobAction::Trash,
            }],
            size.clone(),
        )));
        assert!(m.confirm.as_ref().is_some_and(|c| c.size.is_none()));
        m.update(Action::Loaded(Loaded::Selection(requests, size)));
        let text = draw(&mut m, 80, 24);
        assert!(text.contains("Disk 8.0 GiB, logical 9.0 GiB."), "{text}");
        assert!(text.contains("Reclaimable: ~6.0 GiB."), "{text}");
        assert!(
            text.contains("estimate: the filesystem can share blocks"),
            "{text}"
        );
        insta::assert_snapshot!(text);
    }

    #[test]
    fn footer_free_after_selection() {
        let mut m = full();
        m.update(Action::Tab(Tab::Cleanup));
        m.update(Action::Delete);
        let requests = vec![JobRequest {
            path: "/home/u/code/dclean/target".into(),
            action: JobAction::Delete,
        }];
        let free = dclean_app::FreeAfter {
            volumes: vec![dclean_app::VolumeFree {
                mount: "/".into(),
                free_bytes: 412 << 30,
                free_after: 420 << 30,
                removed: 1,
                trashed: 0,
                trashed_bytes: 0,
            }],
            left_out: vec!["/home/u/gone/target".into()],
        };
        let size = dclean_app::SelectionSize {
            count: 2,
            size: 8 << 30,
            logical_bytes: 8 << 30,
            reclaimable_bytes: 8 << 30,
            estimated: false,
            size_notes: Vec::new(),
            free,
        };
        m.update(Action::Loaded(Loaded::Selection(requests, size)));

        let text = draw(&mut m, 140, 24);
        let footer = text.lines().last().unwrap_or("");
        assert!(
            footer.contains("/ 412.0 GiB free, 420.0 GiB after; 1 left out"),
            "{footer}"
        );
    }

    #[test]
    fn apps_plan_shows_the_items_and_the_uninstall_key() {
        let mut m = full();
        press(&mut m, "7");
        let effects = m.update(Action::Enter);
        assert!(
            matches!(&effects[..], [crate::model::Effect::PlanApp(id)] if id == "org.example.Editor")
        );
        let item = |path: &str, confidence| dclean_apps::PlanItem {
            path: path.into(),
            size: 700 << 20,
            confidence,
            needs_root: false,
            dev: 1,
            ino: 1,
            partial: None,
        };
        m.update(Action::Loaded(Loaded::Plan(dclean_apps::Plan {
            app: m.current_app().cloned().expect("the Editor app"),
            items: vec![
                item("/Applications/Editor.app", dclean_apps::Confidence::High),
                item("/home/u/.cache/editor", dclean_apps::Confidence::Low),
            ],
            command: None,
            running: true,
            unreadable_dirs: Vec::new(),
        })));
        let text = draw(&mut m, 110, 24);
        for want in [
            "! Editor is running: quit it",
            "Plan:",
            "high",
            "/Applications/Editor.app",
            "u moves the high and medium",
        ] {
            assert!(text.contains(want), "{want} in {text}");
        }
    }

    #[test]
    fn disk_meter_is_visible_on_every_tab_at_80x24() {
        for (tab, hint) in [
            (Tab::Overview, "r rescan"),
            (Tab::Explorer, "Enter open"),
            (Tab::Cleanup, "d trash"),
            (Tab::Caches, "D delete"),
            (Tab::Rules, "o origin"),
            (Tab::History, "Enter details"),
            (Tab::Apps, "u uninstall"),
        ] {
            let rendered = on_tab(tab, 80, 24);
            let footer = rendered.lines().last().unwrap_or("");
            assert!(
                footer.contains("412.0 GiB free") && footer.contains(hint),
                "expected the disk meter and {hint:?} in the status bar for {tab:?}, got: {footer}"
            );
        }
    }

    #[test]
    fn the_jobs_panel_shows_the_newest_jobs_until_it_has_the_focus() {
        let mut m = full();
        for id in 3..=8 {
            let mut j = job(id, JobState::Done);
            j.path = format!("/home/u/code/p{id}/node_modules");
            m.update(Action::App(dclean_app::Event::JobUpdated(j)));
        }
        let text = draw(&mut m, 100, 30);
        assert!(text.contains("/p8/node_modules"), "{text}");
        assert!(!text.contains("/p3/node_modules"), "{text}");
        m.update(Action::Jobs);
        let text = draw(&mut m, 100, 30);
        assert!(text.contains("/p3/node_modules"), "{text}");
    }

    #[test]
    fn disk_color_uses_calm_semantic_thresholds() {
        assert_eq!(disk_color(0), None);
        assert_eq!(disk_color(84), None);
        assert_eq!(disk_color(85), Some(Color::Yellow));
        assert_eq!(disk_color(94), Some(Color::Yellow));
        assert_eq!(disk_color(95), Some(Color::Red));
        assert_eq!(disk_color(100), Some(Color::Red));
    }

    #[test]
    fn apps_progress_shows_the_count_and_fills_the_list() {
        use crate::model::tests::{app_size, start_apps};
        let mut m = Model::new("/home/u".into(), true, false);
        assert_eq!(
            m.update(Action::Tab(Tab::Apps)),
            [crate::model::Effect::StartApps]
        );
        m.update(Action::App(dclean_app::Event::AppsStarted(vec![
            "/Applications".into(),
        ])));
        assert!(draw(&mut m, 100, 20).contains("Apps (reading the app folders, 0s)"));

        let app = |name: &str| dclean_apps::InstalledApp {
            id: format!("org.example.{name}"),
            name: name.into(),
            version: None,
            path: format!("/Applications/{name}.app").into(),
            source: dclean_apps::Source::Bundle,
            package: None,
            scope: Scope::User,
        };
        let sizes = [app_size("/Applications/Editor.app", Some(1 << 20), 0)];
        start_apps(&mut m, &[app("Editor"), app("Mail")], &sizes);
        let screen = draw(&mut m, 100, 20);

        assert!(screen.contains("(measuring 1 of 2: x, 0s)"), "{screen}");
        assert!(
            screen.contains("Editor") && screen.contains("Mail"),
            "{screen}"
        );
        assert!(screen.contains("1.0 MiB"), "{screen}");

        // A new read keeps the rows until its list comes, and a size replaces the old one.
        start_apps(&mut m, &[app("Editor"), app("Mail")], &sizes);
        let screen = draw(&mut m, 100, 20);
        assert!(screen.contains("Mail"), "{screen}");
        assert_eq!(m.app_sizes.as_ref().map(Vec::len), Some(1));
    }

    #[test]
    fn tui_app_partial_end_counts_the_sizes_and_names_a_shared_folder_once() {
        let mut m = Model::new("/home/u".into(), true, false);
        m.update(Action::Tab(Tab::Apps));
        m.update(Action::App(dclean_app::Event::AppsStarted(Vec::new())));
        m.update(Action::App(dclean_app::Event::AppsEnded(
            dclean_app::AppsEnded {
                apps: 3,
                partial: 2,
                unreadable: vec![dclean_app::AppsUnreadable {
                    path: "/c".into(),
                    reason: UnreadableReason::Denied,
                    apps: 2,
                }],
                duration_ms: 5,
            },
        )));
        let screen = draw(&mut m, 120, 20);

        assert!(!screen.contains("measuring"), "{screen}");
        assert!(
            screen.contains("2 of 3 app sizes are incomplete (>=); /c cannot be read for 2 apps"),
            "{screen}"
        );
    }

    #[test]
    fn tui_rule_details_show_the_expanded_cache_paths_and_print_the_docs_link() {
        let mut m = Model::new("/home/u".into(), true, false);
        m.update(Action::Tab(Tab::Rules));
        let mut npm = rule("npm", false);
        npm.kind = dclean_app::RuleKind::Cache;
        npm.summary = "Matches the cache ~/.npm/_cacache; safe.".into();
        npm.paths = vec!["~/.npm/_cacache".into()];
        npm.docs_url = Some("https://docs.npmjs.com/cli/cache".into());
        npm.min_age_days = 30;
        npm.state = dclean_app::RuleState::Off;
        npm.state_reason = "you switched it off".into();
        m.update(Action::Loaded(Loaded::Rules(vec![npm.clone()])));
        // Below 100 columns, Enter opens the details over the whole width and reads them.
        let effects = m.update(Action::Enter);
        assert!(
            matches!(effects.as_slice(), [crate::model::Effect::RuleDetails(id)] if id == "npm"),
            "{effects:?}"
        );
        m.update(Action::Loaded(Loaded::RuleDetails(Box::new(
            dclean_app::RuleDetails {
                cleaning: npm.cleaning(),
                limits: npm.limits(),
                source: npm.source(),
                paths: vec![dclean_app::RulePath {
                    path: "~/.npm/_cacache".into(),
                    expanded: Some("/home/u/.npm/_cacache".into()),
                    exists: true,
                }],
                largest: vec![],
                rule: npm,
            },
        ))));
        let screen = draw(&mut m, 99, 40);
        for text in [
            "summary: Matches the cache ~/.npm/_cacache; safe.",
            "safety: safe: The tool creates it again",
            "path: /home/u/.npm/_cacache (exists)",
            "cleaning: Moves each match to the Trash",
            "restore: npm install",
            "limits: Only matches older than 30 days.",
            "docs: https://docs.npmjs.com/cli/cache",
            "source: Built into dclean.",
            "state: off: you switched it off",
        ] {
            assert!(screen.contains(text), "{text} missing in\n{screen}");
        }
    }

    #[test]
    fn tui_app_partial_marks_the_size_and_shows_the_reason_in_the_details() {
        let reason = PartialReason {
            path: "/home/u/Library/Caches/com.example.big".into(),
            reason: UnreadableReason::Denied,
            more: 0,
        };
        let mut m = Model::new("/home/u".into(), true, false);
        m.update(Action::Tab(Tab::Apps));
        let mut size = crate::model::tests::app_size("/Applications/Big.app", Some(1 << 20), 0);
        size.partial = Some(reason.clone());
        let complete = crate::model::tests::app_size("/Applications/Small.app", Some(10 << 10), 0);
        crate::model::tests::read_apps(
            &mut m,
            &[
                crate::model::tests::installed("Big", Scope::User),
                crate::model::tests::installed("Small", Scope::User),
            ],
            &[size, complete],
        );
        m.update(Action::Enter);
        let item = |path: &str| dclean_apps::PlanItem {
            path: path.into(),
            size: 1 << 20,
            confidence: dclean_apps::Confidence::High,
            needs_root: false,
            dev: 1,
            ino: 1,
            partial: None,
        };
        let mut leftover = item("/home/u/Library/Caches/com.example.big");
        leftover.partial = Some(reason);
        m.update(Action::Loaded(Loaded::Plan(dclean_apps::Plan {
            app: m.current_app().cloned().expect("the Big app"),
            items: vec![item("/Applications/Big.app"), leftover],
            command: None,
            running: false,
            unreadable_dirs: Vec::new(),
        })));
        let screen = draw(&mut m, 160, 24);

        assert!(screen.contains(">=1.0 MiB user"), "{screen}");
        let end = |text: &str| {
            let line = screen.lines().find(|l| l.contains(text)).expect(text);
            line.rfind(text).unwrap() + text.len()
        };
        assert_eq!(
            end(">=1.0 MiB"),
            end("10.0 KiB"),
            "the totals end at the same column: {screen}"
        );
        for want in [
            "Size is at least this: cannot",
            "(permission denied)",
            "at least: cannot read",
        ] {
            assert!(screen.contains(want), "{want}: {screen}");
        }
    }

    #[test]
    fn scan_stream_overview_shows_partial_previews() {
        let mut m = Model::new("/home/u".into(), true, false);
        m.update(Action::Rescan);
        m.update(Action::App(dclean_app::Event::ScanProgress(
            dclean_app::ScanProgress {
                phase: ScanPhase::Tree,
                elapsed_ms: 0,
                entries_per_sec: 0,
                entries: 10,
                bytes: 100,
                current: "/home/u/code".into(),
                unreadable: 2,
                candidates: 6,
                cleanable_bytes: 21 << 20,
                done: 0,
                total: 0,
            },
        )));
        for i in 1..=6u64 {
            let path = format!("/home/u/p{i}/node_modules");
            m.update(Action::App(dclean_app::Event::ScanFound(Box::new(
                candidate(&path, "Node.js", i << 20, None),
            ))));
        }
        let screen = draw(&mut m, 80, 24);

        assert!(
            screen.contains("6 candidates so far, 21.0 MiB (partial), 2 unreadable"),
            "{screen}"
        );
        assert!(screen.contains("/home/u/p6/node_modules"), "{screen}");
        assert!(screen.contains("/home/u/p2/node_modules"), "{screen}");
        assert!(
            !screen.contains("/home/u/p1/node_modules"),
            "only the 5 largest"
        );
    }

    #[test]
    fn scan_phase_overview_shows_the_phase_the_speed_and_the_elapsed_time() {
        let mut m = Model::new("/home/u".into(), true, false);
        m.update(Action::Rescan);
        m.update(Action::App(dclean_app::Event::ScanProgress(
            dclean_app::ScanProgress {
                phase: ScanPhase::Measuring,
                elapsed_ms: 4200,
                entries_per_sec: 1500,
                entries: 6300,
                bytes: 3 << 30,
                current: "/home/u/code".into(),
                unreadable: 4,
                candidates: 0,
                cleanable_bytes: 0,
                done: 0,
                total: 0,
            },
        )));
        let screen = draw(&mut m, 80, 24);

        assert!(
            screen.contains("measuring the candidates, 4.2 s"),
            "{screen}"
        );
        assert!(
            screen.contains("6300 entries, 3.0 GiB, 1500 entries/s"),
            "{screen}"
        );
        assert!(screen.contains("/home/u/code"), "{screen}");
        assert!(screen.contains("4 unreadable"), "{screen}");
    }

    #[test]
    fn tui_scan_progress_shows_the_items_done_of_a_later_phase() {
        let mut m = Model::new("/home/u".into(), true, false);
        m.update(Action::Rescan);
        m.update(Action::App(dclean_app::Event::ScanProgress(
            dclean_app::ScanProgress {
                phase: ScanPhase::Caches,
                elapsed_ms: 4200,
                entries_per_sec: 1500,
                entries: 6300,
                bytes: 3 << 30,
                current: "/home/u/.cache/pip".into(),
                unreadable: 0,
                candidates: 0,
                cleanable_bytes: 0,
                done: 3,
                total: 8,
            },
        )));
        let screen = draw(&mut m, 80, 24);

        assert!(
            screen.contains("reading the global caches 3 of 8, 4.2 s"),
            "{screen}"
        );
    }

    #[test]
    fn a_cached_scan_shows_its_age_until_the_scan_ends() {
        let mut m = scanned();
        m.update(Action::Rescan);
        let three_hours = std::time::Duration::from_secs(3 * 3600 + 10);
        let at = dclean_app::rfc3339(std::time::SystemTime::now() - three_hours);
        let state = |scanning, imported| dclean_app::AppState {
            version: env!("CARGO_PKG_VERSION").into(),
            root: "/home/u".into(),
            scanning,
            summary: m.summary.clone(),
            error: None,
            outcome: None,
            imported,
            grafted: None,
        };
        let cached = state(
            true,
            Some(dclean_app::ImportedScan {
                root: "/home/u".into(),
                scanned_at: at,
                cached: true,
            }),
        );
        let finished = state(false, None);
        let opened = m.update(Action::App(dclean_app::Event::StateUpdated(cached)));
        let overview = draw(&mut m, 80, 24);
        m.update(Action::Tab(Tab::Explorer));
        let explorer = draw(&mut m, 80, 24);
        m.update(Action::App(dclean_app::Event::ScanEnded(finished)));
        m.update(Action::Tab(Tab::Overview));
        let after = draw(&mut m, 80, 24);

        assert!(
            opened.contains(&Effect::Load(Load::Children(0))),
            "{opened:?}"
        );
        assert!(
            overview.contains("Showing:     the last scan, 3 hours ago, until this scan ends"),
            "{overview}"
        );
        assert!(
            explorer.contains("/home/u: the last scan, 3 hours ago"),
            "{explorer}"
        );
        assert!(
            overview.contains("120000 entries, 3 unreadable"),
            "{overview}"
        );
        assert!(after.contains("120000 entries (1.5 s)"), "{after}");
        assert!(!after.contains("the last scan"), "{after}");
    }

    #[test]
    fn footer_shows_the_age_of_the_grafted_folder() {
        let mut m = scanned();
        let three_min_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(180);
        m.grafted = Some(dclean_app::Grafted {
            path: "/home/u/code/web".into(),
            scanned_at: dclean_app::rfc3339(three_min_ago),
        });

        let screen = draw(&mut m, 120, 24);

        assert!(
            screen.contains("/home/u/code/web from the scan of 3 min ago"),
            "{screen}"
        );
    }

    #[test]
    fn scan_stream_ended_cancelled_shows_cancelled() {
        let mut m = Model::new("/home/u".into(), true, false);
        m.update(Action::Rescan);
        m.update(Action::App(dclean_app::Event::ScanFound(Box::new(
            candidate("/home/u/p/node_modules", "Node.js", 1 << 20, None),
        ))));
        m.update(Action::App(dclean_app::Event::ScanEnded(
            dclean_app::AppState {
                version: env!("CARGO_PKG_VERSION").into(),
                root: "/home/u".into(),
                scanning: false,
                summary: None,
                error: None,
                outcome: Some(ScanOutcome::Cancelled),
                imported: None,
                grafted: None,
            },
        )));
        let cancelled = draw(&mut m, 80, 24);
        m.update(Action::App(dclean_app::Event::ScanEnded(
            dclean_app::AppState {
                version: env!("CARGO_PKG_VERSION").into(),
                root: "/home/u".into(),
                scanning: false,
                summary: None,
                error: Some("/home/u: gone".into()),
                outcome: Some(ScanOutcome::Failed),
                imported: None,
                grafted: None,
            },
        )));
        let failed = draw(&mut m, 80, 24);

        assert!(m.previews.is_empty());
        assert!(
            cancelled.contains("Scan cancelled. Press r to scan again."),
            "{cancelled}"
        );
        assert!(!cancelled.contains("node_modules"));
        assert!(failed.contains("Scan failed: /home/u: gone"), "{failed}");
    }

    #[test]
    fn artifact_guard_tui_marks_explains_and_bulk_skips() {
        let mut m = scanned();
        let mut tracked = candidate("/home/u/code/web/node_modules", "Node.js", 4 << 30, None);
        tracked.guard = Some(Guard::Tracked {
            count: 2,
            examples: vec![
                "web/node_modules/a.js".into(),
                "web/node_modules/b.js".into(),
            ],
        });
        let mut busy = candidate("/home/u/code/dclean/target", "Cargo", 3 << 30, None);
        busy.guard = Some(Guard::Busy {
            tool: "cargo".into(),
            scope: "/home/u/code/dclean/target/debug/.cargo-lock".into(),
        });
        let mut unknown = candidate("/home/u/tmp/app/node_modules", "Node.js", 2 << 30, None);
        unknown.guard = Some(Guard::Unknown {
            reason: "not in a Git repository".into(),
        });
        let mut clear = candidate("/home/u/code/api/node_modules", "Node.js", 1 << 30, None);
        clear.guard = Some(Guard::Clear);
        let ds = "/home/u/Library/Developer/Xcode/iOS DeviceSupport";
        let device = |name: &str, version: Option<&str>, newest| {
            let mut c = candidate(
                &format!("{ds}/{name}"),
                "Xcode DeviceSupport",
                1 << 20,
                None,
            );
            c.guard = Some(Guard::DeviceSupport {
                family: "iOS".into(),
                version: version.map(str::to_owned),
                newest,
            });
            c
        };
        let mut archive = candidate(
            "/home/u/Xcode/Archives/d/Shop.xcarchive",
            "Xcode Archives",
            1 << 20,
            None,
        );
        archive.guard = Some(Guard::Archive(Box::new(dclean_core::XcodeArchive {
            name: Some("Shop".into()),
            version: Some("2.1".into()),
            build: Some("45".into()),
            date: Some("2026-03-01".into()),
        })));
        let mut candidates = vec![
            tracked,
            busy,
            unknown,
            clear,
            device("17.4 (21E213)", Some("17.4"), true),
            device("16.4 (20E247)", Some("16.4"), false),
            device("Latest", None, false),
            archive,
        ];
        for c in &mut candidates {
            c.project = std::path::Path::new(&c.path)
                .parent()
                .map(|p| p.display().to_string());
        }
        let stale = candidates
            .iter()
            .map(|c| dclean_app::StaleProject {
                project: c.project.clone().unwrap_or_default(),
                cleanable_bytes: c.size,
                days_unchanged: 90,
            })
            .collect();
        m.update(Action::Loaded(Loaded::Candidates(candidates)));
        m.update(Action::Loaded(Loaded::Analysis(Box::new(
            dclean_app::Analysis {
                stale,
                ..dclean_app::Analysis::default()
            },
        ))));
        m.update(Action::Tab(Tab::Cleanup));

        let text = draw(&mut m, 160, 30);
        press(&mut m, "a");
        let all = m.marked.clone();
        press(&mut m, "a");
        press(&mut m, "S");
        let safe = m.marked.clone();
        press(&mut m, "S");
        press(&mut m, "T");
        let stale = m.marked.clone();
        press(&mut m, "T");
        // Group by rule: the Node.js group holds the tracked, unknown, and clear candidates.
        press(&mut m, "ggg");
        let group_targets: Vec<String> = m.targets().iter().map(|c| c.path.clone()).collect();
        press(&mut m, " ");
        let group_mark = m.marked.clone();

        for mark in [
            "[tracked]",
            "[busy]",
            "[unknown]",
            "[keep]",
            "[older]",
            "[report]",
            "[archive]",
        ] {
            assert!(text.contains(mark), "{mark}: {text}");
        }
        // The details pane wraps the evidence.
        assert!(text.contains("guard: Git tracks 2 file(s) in"), "{text}");
        let only_clear =
            std::collections::BTreeSet::from(["/home/u/code/api/node_modules".to_owned()]);
        assert_eq!(all, only_clear);
        assert_eq!(safe, only_clear);
        assert_eq!(stale, only_clear);
        assert_eq!(group_targets, ["/home/u/code/api/node_modules"]);
        assert_eq!(group_mark, only_clear);
    }
}
