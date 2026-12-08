//! `dclean report`: a read-only summary of one scan, as text or JSON, for people and schedules.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Write as _;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use anyhow::{Context, Result};
use clap::Args;
use dclean_app::{App, json_document, rfc3339};
use dclean_core::{Safety, expand_home, format_size};
use serde::Serialize;

use crate::err;

/// The entries and the candidates that a report lists.
const TOP: usize = 10;

#[derive(Args)]
pub struct ReportArgs {
    /// Folder to scan. Defaults to the start folder of `dclean scan`.
    root: Option<PathBuf>,
    /// Print the report as JSON.
    #[arg(long)]
    json: bool,
    /// Write the report to this file (mode 0600) instead of stdout.
    #[arg(long, value_name = "FILE")]
    output: Option<PathBuf>,
}

/// The report document. It holds no unreadable path, no command, and no file content.
#[derive(Serialize)]
pub struct Report {
    pub schedule: Option<String>,
    pub root: String,
    pub started_at: String,
    pub ended_at: String,
    pub total_bytes: u64,
    pub entries: u64,
    pub cleanable_bytes: u64,
    pub unreadable: u64,
    pub partial: bool,
    pub top: Vec<TopEntry>,
    pub candidates: Candidates,
}

#[derive(Serialize)]
pub struct TopEntry {
    pub name: String,
    pub size: u64,
    pub is_dir: bool,
}

#[derive(Serialize)]
pub struct Candidates {
    pub count: usize,
    pub bytes: u64,
    pub by_ecosystem: BTreeMap<String, u64>,
    pub top: Vec<TopCandidate>,
}

#[derive(Serialize)]
pub struct TopCandidate {
    /// Relative to the root of the report.
    pub path: String,
    pub size: u64,
    pub rule_id: String,
    pub safety: Safety,
}

pub fn run(app: &App, args: ReportArgs) -> Result<()> {
    let report = build(app, args.root.map(|p| p.display().to_string()), None)?;
    let text = render(&report, args.json)?;
    match args.output {
        Some(file) => write_private(&file, text.as_bytes()),
        None => {
            print!("{text}");
            Ok(())
        }
    }
}

/// Scans `root` and summarizes the scan.
pub fn build(app: &App, root: Option<String>, schedule: Option<&str>) -> Result<Report> {
    let started_at = rfc3339(SystemTime::now());
    let state = app.scan(root).map_err(err)?;
    let summary = state
        .summary
        .ok_or_else(|| anyhow::anyhow!("the scan has no summary"))?;
    let root = Path::new(&state.root);
    let node = app.entry_at(&state.root).map_err(err)?.node;
    // ponytail: only the first 50 unreadable paths of the summary are known, so a later one
    // can still show by name; keep every unreadable path in the summary if that matters.
    let unreadable = |name: &str| {
        let path = root.join(name);
        summary
            .unreadable_paths
            .iter()
            .any(|u| Path::new(&u.path) == path)
    };
    let top = app
        .list_children(node)
        .map_err(err)?
        .into_iter()
        .filter(|e| !unreadable(&e.name))
        .take(TOP)
        .map(|e| TopEntry {
            name: e.name,
            size: e.size,
            is_dir: e.is_dir,
        })
        .collect();
    let mut candidates = Candidates {
        count: 0,
        bytes: 0,
        by_ecosystem: BTreeMap::new(),
        top: Vec::new(),
    };
    for c in app.list_candidates().map_err(err)? {
        let Ok(rel) = Path::new(&c.path).strip_prefix(root) else {
            continue;
        };
        candidates.count += 1;
        candidates.bytes += c.size;
        *candidates.by_ecosystem.entry(c.ecosystem).or_default() += c.size;
        if candidates.top.len() < TOP {
            candidates.top.push(TopCandidate {
                path: if rel.as_os_str().is_empty() {
                    ".".into()
                } else {
                    rel.display().to_string()
                },
                size: c.size,
                rule_id: c.rule_id,
                safety: c.safety,
            });
        }
    }
    Ok(Report {
        schedule: schedule.map(str::to_owned),
        root: home_form(root),
        started_at,
        ended_at: rfc3339(SystemTime::now()),
        total_bytes: summary.total_bytes,
        entries: summary.entries,
        cleanable_bytes: summary.cleanable_bytes,
        unreadable: summary.unreadable,
        partial: summary.unreadable > 0,
        top,
        candidates,
    })
}

/// The report as pretty JSON with `schema_version`, or as text; ends with a newline.
pub fn render(report: &Report, json: bool) -> Result<String> {
    if json {
        let document = json_document(report).map_err(err)?;
        return Ok(serde_json::to_string_pretty(&document)? + "\n");
    }
    let mut out = format!("Storage report of {}\n", report.root);
    if let Some(name) = &report.schedule {
        let _ = writeln!(out, "Schedule: {name}");
    }
    let _ = writeln!(
        out,
        "Scanned from {} to {}\nTotal: {} in {} entries",
        report.started_at,
        report.ended_at,
        format_size(report.total_bytes),
        report.entries
    );
    if report.partial {
        let _ = writeln!(
            out,
            "Partial scan: {} entries could not be read, so the totals are low.",
            report.unreadable
        );
    }
    out.push_str("\nBiggest entries:\n");
    for e in &report.top {
        let slash = if e.is_dir { "/" } else { "" };
        let _ = writeln!(out, "{:>10}  {}{slash}", format_size(e.size), e.name);
    }
    let c = &report.candidates;
    let _ = writeln!(
        out,
        "\nCleanable artifacts: {} in {} directories",
        format_size(c.bytes),
        c.count
    );
    for t in &c.top {
        let _ = writeln!(
            out,
            "{:>10}  {:<9} {:<14} {}",
            format_size(t.size),
            crate::safety(t.safety),
            t.rule_id,
            t.path
        );
    }
    Ok(out)
}

/// `path` with the home folder as `~`, also when the path is the real path of a linked home.
pub fn home_form(path: &Path) -> String {
    let home = expand_home("~");
    for home in [home.canonicalize().unwrap_or_default(), home] {
        if !home.is_absolute() {
            continue;
        }
        if let Ok(rest) = path.strip_prefix(&home) {
            if rest.as_os_str().is_empty() {
                return "~".into();
            }
            return format!("~/{}", rest.display());
        }
    }
    path.display().to_string()
}

/// Writes `bytes` to `path` with mode 0600: a temporary file in the same folder, then a rename,
/// so a reader never sees half a file and a failure leaves no file.
pub fn write_private(path: &Path, bytes: &[u8]) -> Result<()> {
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let temp = dir.join(format!(".{name}.{}.tmp", std::process::id()));
    let written = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp)
        .and_then(|mut f| f.write_all(bytes).and_then(|()| f.sync_all()))
        .and_then(|()| std::fs::rename(&temp, path));
    if written.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    written.with_context(|| format!("cannot write {}", path.display()))
}
