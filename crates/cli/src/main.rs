// The print macros of the CLI: each sends the whole text through `clean_text`, so a rule, a
// package, or a file name cannot drive the terminal. JSON output keeps `println!`: serde
// escapes control characters already.
macro_rules! println_clean {
    ($($arg:tt)*) => { println!("{}", dclean_app::clean_text(&format!($($arg)*))) };
}
macro_rules! print_clean {
    ($($arg:tt)*) => { print!("{}", dclean_app::clean_text(&format!($($arg)*))) };
}
macro_rules! eprintln_clean {
    ($($arg:tt)*) => { eprintln!("{}", dclean_app::clean_text(&format!($($arg)*))) };
}
macro_rules! eprint_clean {
    ($($arg:tt)*) => { eprint!("{}", dclean_app::clean_text(&format!($($arg)*))) };
}

mod alerts;
mod analysis;
mod apps;
mod cleanup;
mod duplicates;
mod jobs;
mod mcp;
mod report;
mod rules;
mod schedule;
mod stream;
mod trash;
mod update;
mod worktrees;

use std::collections::BTreeSet;
use std::io::{BufRead, IsTerminal, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Result, bail};
use clap::{CommandFactory, Parser, Subcommand, ValueEnum};
use cleanup::{
    FilterArgs, GroupBy, apply_filters, approx_size, group_candidates, parse_age, print_free_after,
    print_groups, print_size_notes, size_columns, size_header,
};
use dclean_app::{
    App, AppError, CleanItemReport, CleanPlan, CleanPlanItem, CleanReport, ExcludeKind,
    HistoryFilter, HistoryMethod, Job, JobAction, JobRequest, JobState, PlanAction, json_document,
};
use dclean_core::{Config, EngineState, Guard, Method, config_dir, expand_home, format_size};
use serde::Serialize;

/// Find and clean developer caches and build artifacts.
#[derive(Parser)]
#[command(version, after_help = format!("Docs: {}", dclean_app::DOCS_URL))]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Scan a directory: show the biggest entries and the artifacts that can be cleaned.
    Scan {
        /// Folder to scan. Defaults to the first of `scan.roots` in the config, else the current
        /// folder (unless it is `/` or home), else the first likely project folder, such as ~/projects.
        path: Option<PathBuf>,
        /// Show the entries of this folder inside the scan instead of the root. A relative path
        /// starts at the scanned folder.
        #[arg(long)]
        at: Option<PathBuf>,
        /// Number of entries to show in each list.
        #[arg(short, long, default_value_t = 15)]
        top: usize,
        /// Group cleanable artifacts by project, ecosystem, or rule.
        #[arg(long, value_enum)]
        group_by: Option<GroupBy>,
        #[command(flatten)]
        filters: FilterArgs,
        /// Print JSON: the state, the entries, and the candidates (plus groups when `--group-by` is set).
        #[arg(long)]
        json: bool,
        /// Print the scan events as they happen, one JSON object per line: `scan_progress`,
        /// `scan_found` (a candidate preview), and a last `scan_ended`. Ctrl-C cancels the scan.
        #[arg(long, conflicts_with = "json")]
        stream: bool,
        /// Also write the scan to FILE as a scan export (JSON, mode 0600): the root, the time,
        /// the unreadable count and paths, and every folder and file name with its size and
        /// modification time. The UI opens it read-only.
        #[arg(long, value_name = "FILE", conflicts_with = "stream")]
        export: Option<PathBuf>,
    },
    /// Clean artifact folders, workspace roots, or global caches. The Trash is the default.
    Clean {
        #[arg(required = true)]
        paths: Vec<PathBuf>,
        #[arg(long, value_enum, default_value_t = CleanMethod::Trash)]
        method: CleanMethod,
        /// Move matched folders to the Trash (shorthand for `--method trash`).
        #[arg(long, conflicts_with_all = ["delete", "command", "ignore", "method"])]
        trash: bool,
        /// Delete matched folders permanently (shorthand for `--method delete`).
        #[arg(long, conflicts_with_all = ["trash", "command", "ignore", "method"])]
        delete: bool,
        /// Run the official clean command of the rule instead, for example `cargo clean`.
        #[arg(long, conflicts_with_all = ["method", "trash", "delete", "prefer_command", "ignore"])]
        command: bool,
        /// Prefer the rule's official clean command when available, falling back to Trash or Delete.
        #[arg(long, conflicts_with_all = ["command", "ignore"])]
        prefer_command: bool,
        /// Add matched folders to `ignored` in config.toml instead of cleaning them.
        #[arg(long, conflicts_with_all = ["method", "trash", "delete", "command", "prefer_command", "jobs"])]
        ignore: bool,
        /// Show what would be cleaned or ignored without making any changes.
        #[arg(long)]
        dry_run: bool,
        /// With --dry-run, print the matched folders as text for another tool instead of the plan.
        #[arg(long, value_enum, requires = "dry_run", conflicts_with_all = ["json", "group_by", "ignore"])]
        format: Option<DryRunFormat>,
        /// Group matched candidates by project, ecosystem, or rule.
        #[arg(long, value_enum)]
        group_by: Option<GroupBy>,
        #[command(flatten)]
        filters: FilterArgs,
        /// Do not ask before a permanent delete.
        #[arg(long)]
        yes: bool,
        /// Run the cleanups as jobs, at most N at once (1 to 4), and print each job as it ends.
        /// Ctrl-C cancels the queued jobs; a second Ctrl-C also stops the running clean commands.
        #[arg(long, value_name = "N", value_parser = clap::value_parser!(u8).range(1..=4))]
        jobs: Option<u8>,
        /// Print JSON: per-path results, freed vs Trash totals, and remaining reclaimable bytes.
        #[arg(long)]
        json: bool,
    },
    /// Show the size of the global tool caches that exist on this machine.
    Caches {
        #[arg(long)]
        json: bool,
    },
    /// List the cleanup rules (built-in plus rules.d), also the disabled ones, or switch one.
    Rules {
        #[command(subcommand)]
        action: Option<rules::RulesAction>,
        /// Scan this folder and measure the global caches first, so the found counts are filled.
        #[arg(long)]
        scan: Option<PathBuf>,
        #[arg(long)]
        json: bool,
    },
    /// Show the cleanups of the app, the CLI, and the MCP server, newest first.
    History {
        /// Only the cleanups of this last period: a number and a unit, `s`, `m`, `h`, or `d`,
        /// for example `30d`.
        #[arg(long, value_parser = parse_age)]
        since: Option<u64>,
        #[arg(long, value_enum)]
        method: Option<Via>,
        /// Only the cleanups that worked (`true`) or failed (`false`).
        #[arg(long)]
        ok: Option<bool>,
        /// Show at most this many cleanups.
        #[arg(long)]
        limit: Option<u32>,
        #[arg(long)]
        json: bool,
    },
    /// Show the space freed by day, ecosystem, and project, the regrowth, the stale projects,
    /// the failing rules, and the recommendations, from the history of the cleanups.
    Analysis(analysis::AnalysisArgs),
    /// Show the total, used, free, used %, and reclaimable space of the volume of a folder.
    Df {
        /// Defaults to the start folder of `dclean scan`.
        path: Option<PathBuf>,
        /// Print JSON.
        #[arg(long)]
        json: bool,
    },
    /// Compare the newest scan of a folder with the scan before it: the total, the cleanable
    /// bytes, and the cleanable bytes of each ecosystem and project.
    Diff {
        /// Defaults to the start folder of `dclean scan`.
        path: Option<PathBuf>,
        /// Print JSON.
        #[arg(long)]
        json: bool,
    },
    /// List the growth alert rules of config.toml, or check them against the scan history.
    /// An alert only reports growth: it never cleans.
    Alerts {
        #[command(subcommand)]
        action: alerts::AlertsAction,
    },
    /// Scan a folder and print a read-only storage report: the totals, the biggest entries, and
    /// the cleanable artifacts. It never cleans.
    Report(report::ReportArgs),
    /// Run `dclean report` on a daily or weekly schedule with launchd (macOS) or a systemd user
    /// timer (Linux), as the current user. A schedule never cleans.
    Schedule {
        #[command(subcommand)]
        action: schedule::ScheduleAction,
    },
    /// Run the MCP server on stdin and stdout. Needs `[mcp] enabled = true` in the config.
    Mcp {
        #[command(subcommand)]
        action: Option<mcp::McpAction>,
    },
    /// Serve the dclean UI on 127.0.0.1 and open it in the browser.
    Web {
        /// Port to listen on. 0 lets the system pick a free port.
        #[arg(long, default_value_t = 0)]
        port: u16,
        /// Print the URL but do not open the browser.
        #[arg(long)]
        no_open: bool,
    },
    /// Open the terminal UI: the tabs of the desktop app and a jobs panel. Scans the folder first.
    Tui {
        /// Folder to scan. Defaults to the start folder of `dclean scan`.
        path: Option<PathBuf>,
        /// Do not capture the mouse, so the terminal can select text.
        #[arg(long)]
        no_mouse: bool,
    },
    /// Show or change the configuration.
    Config {
        #[command(subcommand)]
        action: ConfigAction,
    },
    /// Find installed apps and their leftovers, and move an app with its leftovers to the Trash.
    Apps {
        #[command(subcommand)]
        action: apps::AppsAction,
    },
    /// Find groups of files with the same content under the folders, and move the copies that
    /// you name to the Trash. Hard links are listed apart: they share one copy on disk.
    Duplicates(duplicates::DuplicatesArgs),
    /// Scan a folder and list its linked Git worktrees with their states and evidence, and
    /// remove the finished ones with `git worktree remove`.
    Worktrees(worktrees::WorktreesArgs),
    /// Show the size of the Trash, and empty it.
    Trash {
        #[command(subcommand)]
        action: trash::TrashAction,
    },
    /// Replace this binary with the CLI of the latest GitHub release, after a check of its SHA-256 sum.
    Update(update::UpdateArgs),
    /// Print the shell completion script, for example: `dclean completions zsh`.
    #[command(hide = true)]
    Completions { shell: clap_complete::Shell },
    /// Write the man pages (`dclean.1` and one page per subcommand) into a folder.
    #[command(hide = true)]
    Man { dir: PathBuf },
}

#[derive(Clone, Copy, ValueEnum)]
enum DryRunFormat {
    /// A prompt for a coding agent: it asks the agent to check each folder for Git work and to
    /// prefer the official clean command of the tool.
    Prompt,
    /// One path in each line.
    Paths,
}

#[derive(Clone, Copy, ValueEnum)]
enum CleanMethod {
    /// Move to the Trash.
    Trash,
    /// Delete permanently.
    Delete,
}

/// How a cleanup was done, for `dclean history --method`.
#[derive(Clone, Copy, ValueEnum)]
enum Via {
    Trash,
    Delete,
    Command,
}

#[derive(Subcommand)]
enum ConfigAction {
    /// Print the config directory.
    Path,
    /// Create config.toml with comments and an empty rules.d folder, if they do not exist.
    Init,
    /// Print the effective configuration.
    Show,
    /// Add a folder to `protected`: dclean never proposes it or anything inside it.
    Protect { path: PathBuf },
    /// Add a folder to `ignored`: dclean never proposes this exact folder.
    Ignore { path: PathBuf },
}

fn safety(s: dclean_core::Safety) -> String {
    format!("{s:?}").to_lowercase()
}

/// An [`AppError`] as an `anyhow` error, for `?`.
fn err(e: AppError) -> anyhow::Error {
    anyhow::anyhow!(e.message)
}

fn print_clean_item(path: &str, is_trash: bool, bytes: u64, error: Option<&str>) {
    match error {
        None if is_trash => println_clean!(
            "moved {} to Trash (pending empty)  {}",
            format_size(bytes),
            dclean_app::clean_line(path)
        ),
        None => println_clean!(
            "freed {}  {}",
            format_size(bytes),
            dclean_app::clean_line(path)
        ),
        Some(e) => eprintln_clean!("{}: {e}", dclean_app::clean_line(path)),
    }
}

fn job_method(action: JobAction) -> HistoryMethod {
    match action {
        JobAction::Trash | JobAction::Uninstall | JobAction::Duplicate | JobAction::Entry => {
            HistoryMethod::Trash
        }
        JobAction::Delete | JobAction::EmptyTrash => HistoryMethod::Delete,
        JobAction::Command => HistoryMethod::Command,
    }
}

/// Set once a command printed its JSON document, so a later failure does not print a second one.
static JSON_PRINTED: AtomicBool = AtomicBool::new(false);

/// Prints `value` as a JSON document with `schema_version`. An array needs a key around it.
fn print_json(value: &impl Serialize) -> Result<()> {
    let document = json_document(value).map_err(err)?;
    JSON_PRINTED.store(true, Ordering::Relaxed);
    println!("{}", serde_json::to_string_pretty(&document)?);
    Ok(())
}

/// The path as an absolute string with `~/` expanded; the real path when it exists.
fn absolute(path: &std::path::Path) -> Result<String> {
    let path = expand_home(&path.to_string_lossy());
    let path = dunce::canonicalize(&path).or_else(|_| std::path::absolute(&path))?;
    Ok(path.display().to_string())
}

/// Asks on the terminal; refuses without one.
fn confirm(question: &str) -> Result<bool> {
    if !std::io::stdin().is_terminal() {
        bail!("{question}: no terminal to ask, add --yes to confirm");
    }
    eprint_clean!("{question} [y/N] ");
    std::io::stderr().flush()?;
    let mut answer = String::new();
    std::io::stdin().lock().read_line(&mut answer)?;
    Ok(matches!(answer.trim(), "y" | "Y" | "yes"))
}

/// Opens `url` in the default browser. A failure only prints a note: the URL is on screen.
fn open_browser(url: &str) {
    let opener = if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(windows) {
        "explorer"
    } else {
        "xdg-open"
    };
    if let Err(e) = std::process::Command::new(opener).arg(url).spawn() {
        eprintln_clean!("cannot open the browser with {opener}: {e}");
    }
}

/// A candidate of a scanned folder that `dclean clean` leaves out, and why.
#[derive(serde::Serialize)]
struct Skipped {
    path: String,
    reason: String,
}

/// The text that marks a match that its rule only reports.
const REPORT_ONLY: &str = "report only: dclean never cleans it";

/// Why a cleanup skips `c`: its rule only reports it, or, for a candidate of a scanned folder
/// (`scanned`), it is not bulk-selectable. An explicit artifact path is a direct cleanup.
fn skip_reason(c: &dclean_app::Candidate, scanned: bool) -> Option<String> {
    if c.report_only {
        Some(REPORT_ONLY.to_owned())
    } else if scanned && !c.bulk_selectable() {
        Some(
            c.guard
                .as_ref()
                .and_then(|g| g.describe())
                .unwrap_or_default(),
        )
    } else {
        None
    }
}

/// Resolves explicit artifact paths or workspace directories into deduplicated candidates. A
/// candidate that [`skip_reason`] skips goes into the skipped list instead.
fn collect_clean_candidates(
    app: &App,
    paths: &[PathBuf],
) -> Result<(Vec<dclean_app::Candidate>, Vec<Skipped>)> {
    let mut candidates = Vec::new();
    let mut skipped = Vec::new();
    let mut seen = BTreeSet::new();
    for p in paths {
        let abs = absolute(p)?;
        match app.add_candidate(&abs) {
            Ok(c) => {
                if !seen.insert(c.path.clone()) {
                    continue;
                }
                match skip_reason(&c, false) {
                    Some(reason) => skipped.push(Skipped {
                        path: c.path,
                        reason,
                    }),
                    None => candidates.push(c),
                }
            }
            Err(add_err) if PathBuf::from(&abs).is_dir() => {
                app.scan(Some(abs)).map_err(err)?;
                let scanned = app.list_candidates().map_err(err)?;
                if scanned.is_empty() {
                    return Err(err(add_err));
                }
                for c in scanned {
                    if !seen.insert(c.path.clone()) {
                        continue;
                    }
                    match skip_reason(&c, true) {
                        Some(reason) => skipped.push(Skipped {
                            path: c.path,
                            reason,
                        }),
                        None => candidates.push(c),
                    }
                }
            }
            Err(add_err) => return Err(err(add_err)),
        }
    }
    Ok((candidates, skipped))
}

/// Cleans `paths` synchronously with `method`, prints each result unless `json`, and reports them.
fn clean_paths_sync(
    app: &App,
    paths: &[String],
    method: Method,
    json: bool,
) -> Vec<CleanItemReport> {
    let is_trash = matches!(method, Method::Trash);
    app.clean(paths, method)
        .into_iter()
        .map(|r| {
            if !json {
                print_clean_item(&r.path, is_trash, r.freed_bytes, r.error.as_deref());
            }
            CleanItemReport {
                path: r.path,
                method: if is_trash {
                    HistoryMethod::Trash
                } else {
                    HistoryMethod::Delete
                },
                ok: r.error.is_none(),
                freed_bytes: if is_trash { 0 } else { r.freed_bytes },
                trashed_bytes: if is_trash { r.freed_bytes } else { 0 },
                error: r.error,
            }
        })
        .collect()
}

/// Runs the clean command of `c`, prints its output unless `json`, and reports it.
fn run_command_sync(app: &App, c: &dclean_app::Candidate, json: bool) -> Result<CleanItemReport> {
    let out = app.run_clean_command(&c.path).map_err(err)?;
    if !json {
        print_clean!("{}", out.stdout);
        eprint_clean!("{}", out.stderr);
    }
    let remaining = app
        .list_candidates()
        .map_err(err)?
        .into_iter()
        .find(|cand| cand.path == c.path)
        .map_or(0, |cand| cand.size);
    let freed_bytes = c.size.saturating_sub(remaining);
    let ok = out.status == Some(0);
    let error = (!ok).then(|| format!("`{}` failed", out.command));
    if !json {
        print_clean_item(&c.path, false, freed_bytes, error.as_deref());
    }
    Ok(CleanItemReport {
        path: c.path.clone(),
        method: HistoryMethod::Command,
        ok,
        freed_bytes,
        trashed_bytes: 0,
        error,
    })
}

/// The report of an ended job: a trash job moves bytes to the Trash, the others free them.
fn job_report(job: Job) -> CleanItemReport {
    let is_trash = matches!(
        job.action,
        JobAction::Trash | JobAction::Uninstall | JobAction::Duplicate
    );
    let ok = job.state == JobState::Done;
    let error = job
        .error
        .or_else(|| (job.state == JobState::Cancelled).then(|| "cancelled".into()));
    CleanItemReport {
        path: job.path,
        method: job_method(job.action),
        ok,
        freed_bytes: if is_trash { 0 } else { job.freed_bytes },
        trashed_bytes: if is_trash { job.freed_bytes } else { 0 },
        error,
    }
}

fn main() -> ExitCode {
    // ponytail: a path named `--json` (given after `--`) also makes the error JSON; read the
    // parsed flag of each command if that matters.
    let json = std::env::args().any(|a| a == "--json");
    let cli = Cli::parse();
    let notice = !json && wants_update_notice(&cli.command);
    let result = run(cli);
    if notice {
        // A config that does not load already failed the command with its reason.
        let dir = config_dir();
        if let Ok(config) = Config::load_from(&dir) {
            update::notice(&config, &dir);
        }
    }
    let Err(e) = result else {
        return ExitCode::SUCCESS;
    };
    // docs/api.md: a run prints at most one JSON document and nothing on stderr.
    if json {
        if !JSON_PRINTED.load(Ordering::Relaxed) {
            let _ = print_json(&serde_json::json!({ "error": { "message": format!("{e:#}") } }));
        }
    } else {
        eprintln_clean!("Error: {e:?}");
    }
    ExitCode::FAILURE
}

/// A short command that may end with the notice of a newer release. The long-running ones
/// update themselves or speak a protocol on stdout and stderr.
fn wants_update_notice(command: &Command) -> bool {
    !matches!(
        command,
        Command::Update(_)
            | Command::Web { .. }
            | Command::Tui { .. }
            | Command::Mcp { .. }
            | Command::Completions { .. }
            | Command::Man { .. }
            | Command::Scan { stream: true, .. }
    )
}

fn run(cli: Cli) -> Result<()> {
    // These two only print the CLI, so they load no config and open no history.db: a package
    // build runs them with no home folder to write to.
    match &cli.command {
        Command::Completions { shell } => {
            clap_complete::generate(
                *shell,
                &mut Cli::command(),
                "dclean",
                &mut std::io::stdout(),
            );
            return Ok(());
        }
        Command::Man { dir } => {
            std::fs::create_dir_all(dir)?;
            clap_mangen::generate_to(Cli::command(), dir)?;
            return Ok(());
        }
        _ => {}
    }
    let dir = config_dir();
    let config = Config::load_from(&dir)?;
    if let Command::Scan {
        stream: true, path, ..
    } = cli.command
    {
        return stream::scan(config, dir, path.map(|p| p.display().to_string()));
    }
    let app = App::new(
        config.clone(),
        dir.clone(),
        Arc::new(duplicates::show_progress),
    );
    match cli.command {
        Command::Scan {
            path,
            at,
            top,
            group_by,
            filters,
            json,
            stream: _,
            export,
        } => {
            let state = app
                .scan(path.map(|p| p.display().to_string()))
                .map_err(err)?;
            if let Some(file) = &export {
                app.export_scan(Some(&file.display().to_string()))
                    .map_err(err)?;
            }
            let summary = state
                .summary
                .clone()
                .ok_or_else(|| anyhow::anyhow!("the scan has no summary"))?;
            let shown = match &at {
                Some(at) => {
                    let at = PathBuf::from(&state.root).join(expand_home(&at.to_string_lossy()));
                    app.entry_at(&at.display().to_string()).map_err(err)?
                }
                None => app.entry_at(&state.root).map_err(err)?,
            };
            let mut entries = app.list_children(shown.node).map_err(err)?;
            entries.truncate(top);
            let all_candidates = apply_filters(app.list_candidates().map_err(err)?, &filters);
            let groups = group_by.map(|mode| {
                let mut g = group_candidates(&all_candidates, mode);
                g.truncate(top);
                g
            });
            let mut candidates = all_candidates;
            candidates.truncate(top);
            let alerts = app.check_alerts(Some(&state.root)).map_err(err)?.alerts;
            if json {
                let mut body = serde_json::json!({
                    "state": state,
                    "entry": shown,
                    "entries": entries,
                    "candidates": candidates,
                    "alerts": alerts,
                });
                if let Some(groups) = groups {
                    body["groups"] = serde_json::to_value(groups)?;
                }
                return print_json(&body);
            }
            println_clean!(
                "{}  {}  ({} entries, {} unreadable)",
                format_size(summary.total_bytes),
                state.root,
                summary.entries,
                summary.unreadable
            );
            print_clean!("{}", format_unreadable(&summary));
            match &at {
                Some(at) => println_clean!(
                    "\nBiggest entries in {} ({}):",
                    at.display(),
                    format_size(shown.size)
                ),
                None => println_clean!("\nBiggest entries:"),
            }
            for e in entries {
                println_clean!(
                    "{:>10}  {}{}",
                    format_size(e.size),
                    dclean_app::clean_line(&e.name),
                    if e.is_dir { "/" } else { "" }
                );
            }

            println_clean!(
                "\nCleanable artifacts: {} in {} directories",
                format_size(summary.cleanable_bytes),
                summary.candidates
            );
            if let Some(groups) = groups {
                print_groups(&groups);
            } else {
                if !candidates.is_empty() {
                    println_clean!("{}  {:<9} {:<14} path", size_header(), "safety", "rule");
                }
                for c in candidates {
                    println_clean!(
                        "{}  {:<9} {:<14} {}{}",
                        size_columns(&c),
                        safety(c.safety),
                        c.rule_id,
                        dclean_app::clean_line(&c.path),
                        if c.report_only {
                            format!("  ({REPORT_ONLY})")
                        } else {
                            String::new()
                        }
                    );
                }
            }
            if !alerts.is_empty() {
                print_clean!("\nAlerts:\n{}", alerts::format_alerts(&alerts));
            }
        }
        Command::Clean {
            paths,
            method,
            trash,
            delete,
            command,
            prefer_command,
            ignore,
            dry_run,
            format,
            group_by,
            filters,
            json,
            yes,
            jobs,
        } => {
            let (candidates, skipped) = collect_clean_candidates(&app, &paths)?;
            let candidates = apply_filters(candidates, &filters);
            if let Some(format) = format {
                // The text goes alone to stdout, so another tool can read it.
                for s in &skipped {
                    eprintln_clean!("skipped  {}: {}", dclean_app::clean_line(&s.path), s.reason);
                }
                let paths: Vec<String> = candidates.iter().map(|c| c.path.clone()).collect();
                let export = app.export_selection(&paths).map_err(err)?;
                print!(
                    "{}",
                    match format {
                        DryRunFormat::Prompt => export.prompt,
                        DryRunFormat::Paths => export.paths,
                    }
                );
                if export.left_out > 0 {
                    eprintln!(
                        "left out {}: the name is not valid UTF-8 or holds a control character",
                        export.left_out
                    );
                }
                return Ok(());
            }
            if !json {
                for s in &skipped {
                    println_clean!("skipped  {}: {}", dclean_app::clean_line(&s.path), s.reason);
                }
            }
            let groups = group_by.map(|mode| group_candidates(&candidates, mode));
            let resolved_method = if delete {
                Method::Delete
            } else if trash {
                Method::Trash
            } else {
                match method {
                    CleanMethod::Trash => Method::Trash,
                    CleanMethod::Delete => Method::Delete,
                }
            };
            let plan_action = |c: &dclean_app::Candidate| {
                if ignore {
                    PlanAction::Ignore
                } else if command || (prefer_command && c.clean_cmd.is_some()) {
                    PlanAction::Command
                } else if matches!(resolved_method, Method::Delete) {
                    PlanAction::Delete
                } else {
                    PlanAction::Trash
                }
            };

            if dry_run {
                let requests: Vec<JobRequest> = candidates
                    .iter()
                    .map(|c| JobRequest {
                        path: c.path.clone(),
                        action: match plan_action(c) {
                            PlanAction::Command => JobAction::Command,
                            PlanAction::Delete => JobAction::Delete,
                            PlanAction::Trash | PlanAction::Ignore => JobAction::Trash,
                        },
                    })
                    .collect();
                // One walk gives the sizes and the free space after; `--ignore` frees nothing.
                let selection = app.measure_plan(&requests).map_err(err)?;
                let free = (!ignore).then(|| selection.free.clone());
                if json {
                    let plan = CleanPlan::new(
                        candidates
                            .iter()
                            .map(|c| CleanPlanItem {
                                path: c.path.clone(),
                                size: c.size,
                                logical_bytes: c.logical_bytes,
                                reclaimable_bytes: c.reclaimable_bytes,
                                rule_id: c.rule_id.clone(),
                                safety: c.safety,
                                action: plan_action(c),
                                clean_cmd: c.clean_cmd.clone(),
                            })
                            .collect(),
                        selection,
                    );
                    let mut body = serde_json::to_value(plan)?;
                    body["skipped"] = serde_json::to_value(&skipped)?;
                    if let Some(free) = &free {
                        body["free_space"] = serde_json::to_value(free)?;
                    }
                    if let Some(groups) = groups {
                        body["groups"] = serde_json::to_value(groups)?;
                    }
                    return print_json(&body);
                }
                if let Some(groups) = groups {
                    print_groups(&groups);
                } else {
                    println_clean!(
                        "{}  {:<9} {:<8} {:<14} path",
                        size_header(),
                        "safety",
                        "action",
                        "rule"
                    );
                    for c in &candidates {
                        println_clean!(
                            "{}  {:<9} {:<8} {:<14} {}",
                            size_columns(c),
                            safety(c.safety),
                            apps::lower(plan_action(c)),
                            c.rule_id,
                            dclean_app::clean_line(&c.path)
                        );
                    }
                }
                println_clean!(
                    "dry-run: {} {}, disk {}, logical {}, reclaimable {}",
                    selection.count,
                    if selection.count == 1 {
                        "folder"
                    } else {
                        "folders"
                    },
                    format_size(selection.size),
                    format_size(selection.logical_bytes),
                    approx_size(selection.reclaimable_bytes, selection.estimated)
                );
                print_size_notes(&selection.size_notes);
                if let Some(free) = &free {
                    print_free_after(free);
                }
                return Ok(());
            }

            if !json {
                if let Some(groups) = &groups {
                    print_groups(groups);
                } else {
                    for c in &candidates {
                        println_clean!(
                            "{:>10}  {:<9} {:<14} {}",
                            format_size(c.size),
                            safety(c.safety),
                            c.rule_id,
                            dclean_app::clean_line(&c.path)
                        );
                    }
                }
            }

            if ignore {
                let mut ignored = Vec::new();
                for c in &candidates {
                    app.exclude_path(&c.path, ExcludeKind::Ignore)
                        .map_err(err)?;
                    ignored.push(c.path.clone());
                    if !json {
                        println_clean!("ignored  {}", dclean_app::clean_line(&c.path));
                    }
                }
                if json {
                    let mut body = serde_json::json!({ "ignored": ignored, "skipped": skipped });
                    if let Some(groups) = groups {
                        body["groups"] = serde_json::to_value(groups)?;
                    }
                    return print_json(&body);
                }
                return Ok(());
            }

            let fallback_action = match resolved_method {
                Method::Trash => JobAction::Trash,
                Method::Delete => JobAction::Delete,
            };
            let action_of = |c: &dclean_app::Candidate| {
                if command || (prefer_command && c.clean_cmd.is_some()) {
                    JobAction::Command
                } else {
                    fallback_action
                }
            };
            if matches!(resolved_method, Method::Delete) && !yes {
                let deleted: Vec<_> = candidates
                    .iter()
                    .filter(|c| action_of(c) == JobAction::Delete)
                    .collect();
                if !deleted.is_empty() {
                    let question = format!(
                        "Delete {} folders ({}) permanently",
                        deleted.len(),
                        format_size(deleted.iter().map(|c| c.size).sum())
                    );
                    if !confirm(&question)? {
                        bail!("nothing deleted");
                    }
                }
            }

            let total_targets = candidates.len();
            let mut results = Vec::new();
            if let Some(n) = jobs {
                let requests = candidates
                    .iter()
                    .map(|c| JobRequest {
                        path: c.path.clone(),
                        action: action_of(c),
                    })
                    .collect();
                results.extend(
                    jobs::run_requests(&app, requests, n.into(), !json)
                        .into_iter()
                        .map(job_report),
                );
            } else {
                let mut removed = Vec::new();
                for c in &candidates {
                    if action_of(c) == JobAction::Command {
                        results.push(run_command_sync(&app, c, json)?);
                    } else {
                        removed.push(c.path.clone());
                    }
                }
                results.extend(clean_paths_sync(&app, &removed, resolved_method, json));
            }

            let remaining_reclaimable_bytes: u64 = app
                .list_candidates()
                .map_err(err)?
                .iter()
                .map(dclean_app::Candidate::cleanable_bytes)
                .sum();
            let freed_bytes: u64 = results.iter().map(|r| r.freed_bytes).sum();
            let trashed_bytes: u64 = results.iter().map(|r| r.trashed_bytes).sum();
            let failed = results.iter().filter(|r| !r.ok).count();
            if json {
                let mut body = serde_json::to_value(CleanReport {
                    results,
                    freed_bytes,
                    trashed_bytes,
                    remaining_reclaimable_bytes,
                    failed,
                })?;
                body["skipped"] = serde_json::to_value(&skipped)?;
                if let Some(groups) = groups {
                    body["groups"] = serde_json::to_value(groups)?;
                }
                print_json(&body)?;
            } else {
                println_clean!(
                    "Freed immediately: {}  Moved to Trash (pending empty): {}  Remaining reclaimable: {}",
                    format_size(freed_bytes),
                    format_size(trashed_bytes),
                    format_size(remaining_reclaimable_bytes)
                );
            }
            if failed > 0 {
                bail!("{failed} of {total_targets} paths failed");
            }
        }
        Command::Caches { json } => {
            let caches = app.list_caches().map_err(err)?;
            let reclaimable_bytes: u64 = caches.iter().map(|c| c.reclaimable_bytes).sum();
            if json {
                return print_json(&serde_json::json!({
                    "caches": caches,
                    "reclaimable_bytes": reclaimable_bytes,
                }));
            }
            for c in &caches {
                let size = match &c.guard {
                    Some(Guard::ContainerEngine(e)) if e.state != EngineState::Ok => {
                        e.state.label().to_owned()
                    }
                    _ => format_size(c.size),
                };
                println_clean!(
                    "{:>10}  {:<9} {:<22} {}",
                    size,
                    safety(c.safety),
                    c.rule_id,
                    dclean_app::clean_line(&c.path)
                );
            }
            println_clean!(
                "Reclaimable in caches: {} ({} caches)",
                format_size(reclaimable_bytes),
                caches.len()
            );
        }
        Command::Rules {
            action: Some(action),
            ..
        } => rules::run(&app, action)?,
        Command::Rules {
            action: None,
            scan,
            json,
        } => {
            if let Some(path) = scan {
                app.scan(Some(path.display().to_string())).map_err(err)?;
                app.list_caches().map_err(err)?;
            }
            let rules = app.list_rules().map_err(err)?;
            if json {
                return print_json(&serde_json::json!({ "rules": rules }));
            }
            for r in rules {
                let target = if r.paths.is_empty() {
                    r.dirs.join(", ")
                } else {
                    r.paths.join(", ")
                };
                println_clean!(
                    "{:<22} {:<3} {:<9} {:<8} {:>4} {:>10}  {}",
                    r.id,
                    if r.enabled { "on" } else { "off" },
                    safety(r.safety),
                    format!("{:?}", r.origin).to_lowercase(),
                    r.found_count,
                    format_size(r.found_bytes),
                    target
                );
            }
        }
        Command::History {
            since,
            method,
            ok,
            limit,
            json,
        } => {
            let method = method.map(|m| match m {
                Via::Trash => HistoryMethod::Trash,
                Via::Delete => HistoryMethod::Delete,
                Via::Command => HistoryMethod::Command,
            });
            let filter = HistoryFilter {
                since,
                method,
                ok,
                limit,
            };
            let history = app.history(&filter).map_err(err)?;
            if json {
                return print_json(&serde_json::json!({ "history": history }));
            }
            for h in history {
                println_clean!(
                    "{}  {:<7} {:>10}  {:<6}  {:<9}  {}{}",
                    h.at,
                    format!("{:?}", h.method).to_lowercase(),
                    format_size(h.freed_bytes),
                    if h.ok { "ok" } else { "failed" },
                    format!("{:?}", h.safety).to_lowercase(),
                    dclean_app::clean_line(&h.path),
                    h.command.map(|c| format!("  $ {c}")).unwrap_or_default()
                );
            }
        }
        Command::Analysis(args) => analysis::run(&app, args)?,
        Command::Df { path, json } => {
            let arg = path.map(|p| p.to_string_lossy().into_owned());
            let report = build_df_report(&app, arg.as_deref())?;
            if json {
                return print_json(&report);
            }
            println_clean!("{}", format_df_report(&report));
        }
        Command::Diff { path, json } => {
            let arg = path.map(|p| p.to_string_lossy().into_owned());
            let diff = app.scan_diff(arg.as_deref()).map_err(err)?;
            if json {
                return print_json(&diff);
            }
            print_clean!("{}", format_scan_diff(&diff));
        }
        Command::Alerts { action } => alerts::run(&app, &config, &dir, action)?,
        Command::Report(args) => report::run(&app, args)?,
        Command::Schedule { action } => schedule::run(&app, &config, &dir, action)?,
        Command::Mcp { action: None } => dclean_mcp::run(config, dir)?,
        Command::Mcp {
            action: Some(action),
        } => mcp::run(action)?,
        Command::Web { port, no_open } => dclean_server::run(config, dir, port, |url| {
            println_clean!("dclean web: {url}");
            if !no_open {
                open_browser(url);
            }
        })?,
        Command::Tui { path, no_mouse } => {
            dclean_tui::run(
                config,
                dir,
                path.map(|p| p.display().to_string()),
                !no_mouse,
            )?;
        }
        Command::Config { action } => match action {
            ConfigAction::Path => println_clean!("{}", dir.display()),
            ConfigAction::Init => println_clean!("{}", dclean_core::init_config(&dir)?.display()),
            ConfigAction::Show => print_clean!("{}", toml::to_string_pretty(&config)?),
            ConfigAction::Protect { path } => {
                app.exclude_path(&absolute(&path)?, ExcludeKind::Protect)
                    .map_err(err)?;
            }
            ConfigAction::Ignore { path } => {
                app.exclude_path(&absolute(&path)?, ExcludeKind::Ignore)
                    .map_err(err)?;
            }
        },
        Command::Apps { action } => apps::run(&app, action)?,
        Command::Duplicates(args) => duplicates::run(&app, args)?,
        Command::Trash { action } => trash::run(&app, action)?,
        Command::Worktrees(args) => worktrees::run(&app, args)?,
        Command::Update(args) => update::run(args)?,
        Command::Completions { .. } | Command::Man { .. } => {
            unreachable!("run returns for them first")
        }
    }
    Ok(())
}

#[derive(Debug, Serialize, PartialEq)]
struct DfReport {
    mount: String,
    total_bytes: u64,
    used_bytes: u64,
    free_bytes: u64,
    used_percent: f64,
    reclaimable_artifacts_bytes: Option<u64>,
    reclaimable_caches_bytes: Option<u64>,
    local_snapshots: Option<u32>,
}

fn used_percent(used_bytes: u64, total_bytes: u64) -> f64 {
    if total_bytes == 0 {
        return 0.0;
    }
    ((used_bytes as f64 / total_bytes as f64) * 1000.0).round() / 10.0
}

/// The paths that `dclean scan` prints before it counts the rest.
const UNREADABLE_SHOWN: usize = 10;

/// The note of an incomplete scan: the unreadable paths and how the user can give access.
fn format_unreadable(summary: &dclean_app::ScanSummary) -> String {
    use std::fmt::Write as _;
    if summary.unreadable == 0 {
        return String::new();
    }
    let mut out = format!(
        "\nIncomplete scan: {} entries could not be read, so the totals are low.\n",
        summary.unreadable
    );
    for u in summary.unreadable_paths.iter().take(UNREADABLE_SHOWN) {
        let _ = writeln!(out, "  {:<20} {}", u.reason.text(), u.path);
    }
    let rest = summary.unreadable.saturating_sub(UNREADABLE_SHOWN as u64);
    if rest > 0 {
        let _ = writeln!(out, "  and {rest} more");
    }
    out.push_str(UNREADABLE_HINT);
    out.push('\n');
    out
}

/// What the user can do about denied paths. dclean itself never raises its privileges.
const UNREADABLE_HINT: &str = "To include them, give your terminal Full Disk Access on macOS (System Settings > Privacy & Security), or read permission on Linux. dclean never asks for root.";

/// A signed size, and its percent when the previous value is not 0.
fn format_change(d: &dclean_app::Delta) -> String {
    let sign = match d.change.signum() {
        1 => "+",
        -1 => "-",
        _ => "",
    };
    let bytes = format!("{sign}{}", format_size(d.change.unsigned_abs()));
    match d.percent {
        Some(p) => format!("{bytes} ({sign}{:.0}%)", p.abs()),
        None => bytes,
    }
}

fn format_scan_diff(diff: &dclean_app::ScanDiff) -> String {
    use std::fmt::Write as _;
    let (Some(total), Some(cleanable), None) = (&diff.total, &diff.cleanable, &diff.reason) else {
        return format!("{}\n", diff.reason.as_deref().unwrap_or_default());
    };
    let mut out = format!(
        "{}: scanned {} and {}\n",
        diff.root,
        diff.previous_at.as_deref().unwrap_or_default(),
        diff.current_at.as_deref().unwrap_or_default()
    );
    for (name, d) in [("Cleanable", cleanable), ("Scanned size", total)] {
        let _ = writeln!(
            out,
            "{name:<13} {:>10}  {}",
            format_size(d.current),
            format_change(d)
        );
    }
    if let Some(caution) = &diff.caution {
        let _ = writeln!(out, "Caution: {caution}");
    }
    for (title, groups) in [
        ("Ecosystem", &diff.by_ecosystem),
        ("Project", &diff.by_project),
    ] {
        let changed: Vec<_> = groups
            .iter()
            .filter(|g| g.status != dclean_app::DeltaStatus::Unchanged)
            .collect();
        if changed.is_empty() {
            continue;
        }
        let _ = writeln!(out, "\n{title}:");
        for g in changed {
            let _ = writeln!(
                out,
                "{:>10}  {:<22} {:<10} {}",
                format_size(g.delta.current),
                format_change(&g.delta),
                match g.status {
                    // Not found by this scan: cleaned, moved, renamed, or no rule matches now.
                    dclean_app::DeltaStatus::Gone => "not found".into(),
                    status => apps::lower(status),
                },
                g.key
            );
        }
    }
    out
}

fn build_df_report(app: &App, path: Option<&str>) -> Result<DfReport> {
    let usage = app.disk_usage(path).map_err(err)?;
    let reclaimable_artifacts_bytes = app.last_scan_cleanable(path);
    Ok(DfReport {
        mount: usage.mount,
        total_bytes: usage.total_bytes,
        used_bytes: usage.used_bytes,
        free_bytes: usage.free_bytes,
        used_percent: used_percent(usage.used_bytes, usage.total_bytes),
        reclaimable_artifacts_bytes,
        reclaimable_caches_bytes: None,
        local_snapshots: usage.local_snapshots,
    })
}

fn format_df_report(report: &DfReport) -> String {
    let mut out = format!(
        "{}: {} used of {} ({:.1}%), {} free",
        report.mount,
        format_size(report.used_bytes),
        format_size(report.total_bytes),
        report.used_percent,
        format_size(report.free_bytes),
    );
    let mut parts = Vec::new();
    if let Some(artifacts) = report.reclaimable_artifacts_bytes {
        parts.push(format!("{} artifacts", format_size(artifacts)));
    }
    if let Some(caches) = report.reclaimable_caches_bytes {
        parts.push(format!("{} caches", format_size(caches)));
    }
    if !parts.is_empty() {
        out.push_str(&format!("\nreclaimable: {}", parts.join(", ")));
    }
    match report.local_snapshots {
        Some(0) => {}
        Some(n) => out.push_str(&format!(
            "\nnote: {n} local snapshots on {}: free space may not grow after a cleanup until they expire",
            report.mount
        )),
        None => out.push_str("\nnote: snapshot analysis unavailable on this filesystem"),
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn help_names_the_docs() {
        let help = Cli::command().render_help().to_string();
        assert!(
            help.trim_end()
                .ends_with(&format!("Docs: {}", dclean_app::DOCS_URL)),
            "{help}"
        );
    }

    #[test]
    fn rules_report_only_cli_skips_a_report_only_match_with_the_reason() {
        let json = serde_json::json!({
            "path": "/home/u/VirtualBox VMs", "size": 4096, "logical_bytes": 4096,
            "reclaimable_bytes": 4096, "estimated": false, "size_notes": [],
            "rule_id": "virtualbox-vms", "rule_name": "VirtualBox", "ecosystem": "containers",
            "safety": "dangerous", "marker": null, "clean_cmd": null, "docs_url": null, "items": [],
            "restore": "", "report_only": true, "project": null,
            "group": { "key": "/home/u", "name": "u", "source": "folder", "checkout": null, "reason": null },
            "guard": null,
        });
        let mut c: dclean_app::Candidate = serde_json::from_value(json).unwrap();
        for scanned in [false, true] {
            assert_eq!(skip_reason(&c, scanned).as_deref(), Some(REPORT_ONLY));
        }
        assert_eq!(c.cleanable_bytes(), 0);
        c.report_only = false;
        assert_eq!(skip_reason(&c, false), None);
        assert_eq!(c.cleanable_bytes(), 4096);
    }

    #[test]
    fn parse_age_reads_units_and_refuses_bad_text() {
        let now = parse_age("0s").unwrap();
        let day = parse_age("1d").unwrap();
        assert!((86_400..=86_401).contains(&(now - day)));
        assert!(parse_age("30").is_err());
        assert!(parse_age("d").is_err());
        assert!(parse_age("3w").is_err());
    }

    #[test]
    fn df_report_includes_breakdown_reclaimable_after_scan_and_rejects_invalid_paths() {
        let dir = std::env::temp_dir().join(format!("dclean-cli-df-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("web/node_modules")).unwrap();
        std::fs::write(dir.join("web/package.json"), "{}").unwrap();
        std::fs::write(dir.join("web/node_modules/a.js"), vec![1u8; 4096]).unwrap();

        let app = App::new(Config::default(), dir.join("config"), Arc::new(|_| {}));
        let path_str = dir.display().to_string();

        let before = build_df_report(&app, Some(&path_str)).unwrap();
        assert!(before.total_bytes > 0);
        assert!((0.0..=100.0).contains(&before.used_percent));
        assert_eq!(before.reclaimable_artifacts_bytes, None);
        assert_eq!(before.reclaimable_caches_bytes, None);
        assert!(format_df_report(&before).contains("%), "));
        assert!(!format_df_report(&before).contains("reclaimable:"));

        app.scan(Some(path_str.clone())).unwrap();
        let after = build_df_report(&app, Some(&path_str)).unwrap();
        assert!(after.reclaimable_artifacts_bytes.unwrap_or(0) > 0);
        let text = format_df_report(&after);
        assert!(text.contains("reclaimable:"));
        assert!(text.contains("artifacts"));

        let missing = build_df_report(&app, Some("/no/such/dclean/cli/path"));
        assert!(missing.is_err());
        assert_eq!(used_percent(0, 0), 0.0);

        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn df_reports_snapshot_state_in_json_and_text() {
        let report = |local_snapshots| DfReport {
            mount: "/Volumes/Data".into(),
            total_bytes: 100,
            used_bytes: 50,
            free_bytes: 50,
            used_percent: 50.0,
            reclaimable_artifacts_bytes: None,
            reclaimable_caches_bytes: None,
            local_snapshots,
        };
        let json = serde_json::to_value(report(Some(3))).unwrap();
        assert_eq!(json["local_snapshots"], 3);
        let json = serde_json::to_value(report(None)).unwrap();
        assert!(json["local_snapshots"].is_null());

        let some = format_df_report(&report(Some(3)));
        assert!(
            some.ends_with("\nnote: 3 local snapshots on /Volumes/Data: free space may not grow after a cleanup until they expire"),
            "{some}"
        );
        let unavailable = format_df_report(&report(None));
        assert!(unavailable.ends_with("\nnote: snapshot analysis unavailable on this filesystem"));
        assert!(!format_df_report(&report(Some(0))).contains("note:"));
    }
}
