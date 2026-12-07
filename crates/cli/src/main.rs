mod apps;
mod cleanup;
mod jobs;
mod trash;

use std::collections::BTreeSet;
use std::io::{BufRead, IsTerminal, Write};
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Result, bail};
use clap::{CommandFactory, Parser, Subcommand, ValueEnum};
use cleanup::{FilterArgs, GroupBy, apply_filters, group_candidates, parse_age, print_groups};
use dclean_app::{
    App, AppError, ExcludeKind, HistoryFilter, HistoryMethod, Job, JobAction, JobRequest, JobState,
};
use dclean_core::{Config, Method, config_dir, expand_home, format_size};
use serde::Serialize;

/// Find and clean developer caches and build artifacts.
#[derive(Parser)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Scan a directory: show the biggest entries and the artifacts that can be cleaned.
    Scan {
        /// Folder to scan. Defaults to the first of `scan.roots` in the config.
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
        action: Option<RulesAction>,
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
    /// Show the total, used, free, used %, and reclaimable space of the volume of a folder.
    Df {
        /// Defaults to the first of `scan.roots` in the config.
        path: Option<PathBuf>,
        /// Print JSON.
        #[arg(long)]
        json: bool,
    },
    /// Run the MCP server on stdin and stdout. Needs `[mcp] enabled = true` in the config.
    Mcp,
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
        /// Folder to scan. Defaults to the first of `scan.roots` in the config.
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
    /// Show the size of the Trash, and empty it.
    Trash {
        #[command(subcommand)]
        action: trash::TrashAction,
    },
    /// Print the shell completion script, for example: `dclean completions zsh`.
    #[command(hide = true)]
    Completions { shell: clap_complete::Shell },
    /// Write the man pages (`dclean.1` and one page per subcommand) into a folder.
    #[command(hide = true)]
    Man { dir: PathBuf },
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
enum RulesAction {
    /// Switch a rule on: remove it from `[rules] disabled` in config.toml.
    Enable { id: String },
    /// Switch a rule off: add it to `[rules] disabled` in config.toml.
    Disable { id: String },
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

#[derive(Serialize)]
struct CleanItemReport {
    path: String,
    method: &'static str,
    ok: bool,
    freed_bytes: u64,
    trashed_bytes: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

#[derive(Serialize)]
struct CleanReport {
    results: Vec<CleanItemReport>,
    freed_bytes: u64,
    trashed_bytes: u64,
    remaining_reclaimable_bytes: u64,
    failed: usize,
}

fn print_clean_item(path: &str, is_trash: bool, bytes: u64, error: Option<&str>) {
    match error {
        None if is_trash => println!(
            "moved {} to Trash (pending empty)  {}",
            format_size(bytes),
            path
        ),
        None => println!("freed {}  {}", format_size(bytes), path),
        Some(e) => eprintln!("{path}: {e}"),
    }
}

fn job_method_name(action: JobAction) -> &'static str {
    match action {
        JobAction::Trash | JobAction::Uninstall => "trash",
        JobAction::Delete | JobAction::EmptyTrash => "delete",
        JobAction::Command => "command",
    }
}

fn print_json(value: &impl Serialize) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
}

/// The path as an absolute string with `~/` expanded; the real path when it exists.
fn absolute(path: &std::path::Path) -> Result<String> {
    let path = expand_home(&path.to_string_lossy());
    let path = path
        .canonicalize()
        .or_else(|_| std::path::absolute(&path))?;
    Ok(path.display().to_string())
}

/// Asks on the terminal; refuses without one.
fn confirm(question: &str) -> Result<bool> {
    if !std::io::stdin().is_terminal() {
        bail!("{question}: no terminal to ask, add --yes to confirm");
    }
    eprint!("{question} [y/N] ");
    std::io::stderr().flush()?;
    let mut answer = String::new();
    std::io::stdin().lock().read_line(&mut answer)?;
    Ok(matches!(answer.trim(), "y" | "Y" | "yes"))
}

/// Opens `url` in the default browser. A failure only prints a note: the URL is on screen.
fn open_browser(url: &str) {
    let opener = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    if let Err(e) = std::process::Command::new(opener).arg(url).spawn() {
        eprintln!("cannot open the browser with {opener}: {e}");
    }
}

/// Resolves explicit artifact paths or workspace directories into deduplicated candidates.
fn collect_clean_candidates(app: &App, paths: &[PathBuf]) -> Result<Vec<dclean_app::Candidate>> {
    let mut candidates = Vec::new();
    let mut seen = BTreeSet::new();
    for p in paths {
        let abs = absolute(p)?;
        match app.add_candidate(&abs) {
            Ok(c) => {
                if seen.insert(c.path.clone()) {
                    candidates.push(c);
                }
            }
            Err(add_err) if PathBuf::from(&abs).is_dir() => {
                app.scan(Some(abs)).map_err(err)?;
                let scanned = app.list_candidates().map_err(err)?;
                if scanned.is_empty() {
                    return Err(err(add_err));
                }
                for c in scanned {
                    if seen.insert(c.path.clone()) {
                        candidates.push(c);
                    }
                }
            }
            Err(add_err) => return Err(err(add_err)),
        }
    }
    Ok(candidates)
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
                method: if is_trash { "trash" } else { "delete" },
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
        print!("{}", out.stdout);
        eprint!("{}", out.stderr);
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
        method: "command",
        ok,
        freed_bytes,
        trashed_bytes: 0,
        error,
    })
}

/// The report of an ended job: a trash job moves bytes to the Trash, the others free them.
fn job_report(job: Job) -> CleanItemReport {
    let is_trash = matches!(job.action, JobAction::Trash | JobAction::Uninstall);
    let ok = job.state == JobState::Done;
    let error = job
        .error
        .or_else(|| (job.state == JobState::Cancelled).then(|| "cancelled".into()));
    CleanItemReport {
        path: job.path,
        method: job_method_name(job.action),
        ok,
        freed_bytes: if is_trash { 0 } else { job.freed_bytes },
        trashed_bytes: if is_trash { job.freed_bytes } else { 0 },
        error,
    }
}

fn main() -> Result<()> {
    let dir = config_dir();
    let config = Config::load_from(&dir)?;
    let app = App::new(config.clone(), dir.clone(), Arc::new(|_| {}));
    match Cli::parse().command {
        Command::Scan {
            path,
            at,
            top,
            group_by,
            filters,
            json,
        } => {
            let state = app
                .scan(path.map(|p| p.display().to_string()))
                .map_err(err)?;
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
            if json {
                let mut body = serde_json::json!({
                    "state": state,
                    "entry": shown,
                    "entries": entries,
                    "candidates": candidates,
                });
                if let Some(groups) = groups {
                    body["groups"] = serde_json::to_value(groups)?;
                }
                return print_json(&body);
            }
            println!(
                "{}  {}  ({} entries, {} unreadable)",
                format_size(summary.total_bytes),
                state.root,
                summary.entries,
                summary.unreadable
            );
            match &at {
                Some(at) => println!(
                    "\nBiggest entries in {} ({}):",
                    at.display(),
                    format_size(shown.size)
                ),
                None => println!("\nBiggest entries:"),
            }
            for e in entries {
                println!(
                    "{:>10}  {}{}",
                    format_size(e.size),
                    e.name,
                    if e.is_dir { "/" } else { "" }
                );
            }

            println!(
                "\nCleanable artifacts: {} in {} directories",
                format_size(summary.cleanable_bytes),
                summary.candidates
            );
            if let Some(groups) = groups {
                print_groups(&groups);
            } else {
                for c in candidates {
                    println!(
                        "{:>10}  {:<9} {:<14} {}",
                        format_size(c.size),
                        safety(c.safety),
                        c.rule_id,
                        c.path
                    );
                }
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
            group_by,
            filters,
            json,
            yes,
            jobs,
        } => {
            let candidates = apply_filters(collect_clean_candidates(&app, &paths)?, &filters);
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
            let action_name = |c: &dclean_app::Candidate| {
                if ignore {
                    "ignore"
                } else if command || (prefer_command && c.clean_cmd.is_some()) {
                    "command"
                } else if matches!(resolved_method, Method::Delete) {
                    "delete"
                } else {
                    "trash"
                }
            };

            if dry_run {
                if json {
                    let planned: Vec<serde_json::Value> = candidates
                        .iter()
                        .map(|c| {
                            serde_json::json!({
                                "path": c.path,
                                "size": c.size,
                                "rule_id": c.rule_id,
                                "safety": safety(c.safety),
                                "action": action_name(c),
                                "clean_cmd": c.clean_cmd,
                            })
                        })
                        .collect();
                    let mut body = serde_json::json!({
                        "dry_run": true,
                        "total_bytes": candidates.iter().map(|c| c.size).sum::<u64>(),
                        "plan": planned,
                    });
                    if let Some(groups) = groups {
                        body["groups"] = serde_json::to_value(groups)?;
                    }
                    return print_json(&body);
                }
                if let Some(groups) = groups {
                    print_groups(&groups);
                } else {
                    for c in &candidates {
                        println!(
                            "{:>10}  {:<9} {:<8} {:<14} {}",
                            format_size(c.size),
                            safety(c.safety),
                            action_name(c),
                            c.rule_id,
                            c.path
                        );
                    }
                }
                println!(
                    "dry-run: {} {} ({})",
                    candidates.len(),
                    if candidates.len() == 1 {
                        "folder"
                    } else {
                        "folders"
                    },
                    format_size(candidates.iter().map(|c| c.size).sum())
                );
                return Ok(());
            }

            if !json {
                if let Some(groups) = &groups {
                    print_groups(groups);
                } else {
                    for c in &candidates {
                        println!(
                            "{:>10}  {:<9} {:<14} {}",
                            format_size(c.size),
                            safety(c.safety),
                            c.rule_id,
                            c.path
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
                        println!("ignored  {}", c.path);
                    }
                }
                if json {
                    let mut body = serde_json::json!({ "ignored": ignored });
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
                .map(|c| c.size)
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
                if let Some(groups) = groups {
                    body["groups"] = serde_json::to_value(groups)?;
                }
                print_json(&body)?;
            } else {
                println!(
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
            let reclaimable_bytes: u64 = caches.iter().map(|c| c.size).sum();
            if json {
                return print_json(&serde_json::json!({
                    "caches": caches,
                    "reclaimable_bytes": reclaimable_bytes,
                }));
            }
            for c in &caches {
                println!(
                    "{:>10}  {:<9} {:<22} {}",
                    format_size(c.size),
                    safety(c.safety),
                    c.rule_id,
                    c.path
                );
            }
            println!(
                "Reclaimable in caches: {} ({} caches)",
                format_size(reclaimable_bytes),
                caches.len()
            );
        }
        Command::Rules {
            action: Some(action),
            ..
        } => match action {
            RulesAction::Enable { id } => app.set_rule_enabled(&id, true).map_err(err)?,
            RulesAction::Disable { id } => app.set_rule_enabled(&id, false).map_err(err)?,
        },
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
                return print_json(&rules);
            }
            for r in rules {
                let target = if r.paths.is_empty() {
                    r.dirs.join(", ")
                } else {
                    r.paths.join(", ")
                };
                println!(
                    "{:<22} {:<3} {:<9} {:>4} {:>10}  {}",
                    r.id,
                    if r.enabled { "on" } else { "off" },
                    safety(r.safety),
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
                return print_json(&history);
            }
            for h in history {
                println!(
                    "{}  {:<7} {:>10}  {}  {}",
                    h.at,
                    format!("{:?}", h.method).to_lowercase(),
                    format_size(h.freed_bytes),
                    if h.ok { "ok" } else { "failed" },
                    h.path
                );
            }
        }
        Command::Df { path, json } => {
            let arg = path.map(|p| p.to_string_lossy().into_owned());
            let report = build_df_report(&app, arg.as_deref())?;
            if json {
                return print_json(&report);
            }
            println!("{}", format_df_report(&report));
        }
        Command::Mcp => dclean_mcp::run(config, dir)?,
        Command::Web { port, no_open } => dclean_server::run(config, dir, port, |url| {
            println!("dclean web: {url}");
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
            ConfigAction::Path => println!("{}", dir.display()),
            ConfigAction::Init => println!("{}", dclean_core::init_config(&dir)?.display()),
            ConfigAction::Show => print!("{}", toml::to_string_pretty(&config)?),
            ConfigAction::Protect { path } => app
                .exclude_path(&absolute(&path)?, ExcludeKind::Protect)
                .map_err(err)?,
            ConfigAction::Ignore { path } => app
                .exclude_path(&absolute(&path)?, ExcludeKind::Ignore)
                .map_err(err)?,
        },
        Command::Apps { action } => apps::run(&app, action)?,
        Command::Trash { action } => trash::run(&app, action)?,
        Command::Completions { shell } => {
            clap_complete::generate(shell, &mut Cli::command(), "dclean", &mut std::io::stdout());
        }
        Command::Man { dir } => {
            std::fs::create_dir_all(&dir)?;
            clap_mangen::generate_to(Cli::command(), &dir)?;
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
}

fn used_percent(used_bytes: u64, total_bytes: u64) -> f64 {
    if total_bytes == 0 {
        return 0.0;
    }
    ((used_bytes as f64 / total_bytes as f64) * 1000.0).round() / 10.0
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
    out
}

#[cfg(test)]
mod tests {
    use super::*;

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

        let json = serde_json::to_value(&after).unwrap();
        assert_eq!(json["mount"], after.mount);
        assert_eq!(json["total_bytes"], after.total_bytes);
        assert_eq!(json["used_bytes"], after.used_bytes);
        assert_eq!(json["free_bytes"], after.free_bytes);
        assert!(json["used_percent"].is_number());
        assert_eq!(
            json["reclaimable_artifacts_bytes"],
            after.reclaimable_artifacts_bytes.unwrap()
        );

        let missing = build_df_report(&app, Some("/no/such/dclean/cli/path"));
        assert!(missing.is_err());
        assert_eq!(used_percent(0, 0), 0.0);

        std::fs::remove_dir_all(&dir).unwrap();
    }
}
