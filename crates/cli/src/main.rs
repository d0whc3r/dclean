mod apps;
mod jobs;

use std::io::{BufRead, IsTerminal, Write};
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Result, bail};
use clap::{CommandFactory, Parser, Subcommand, ValueEnum};
use dclean_app::{
    App, AppError, ExcludeKind, HistoryFilter, HistoryMethod, JobAction, disk_usage_of,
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
        /// Print JSON: the state, the entries, and the candidates.
        #[arg(long)]
        json: bool,
    },
    /// Clean artifact folders or global caches, without a full scan. An enabled rule must match
    /// each path. The Trash is the default.
    Clean {
        #[arg(required = true)]
        paths: Vec<PathBuf>,
        #[arg(long, value_enum, default_value_t = CleanMethod::Trash)]
        method: CleanMethod,
        /// Run the official clean command of the rule instead, for example `cargo clean`.
        #[arg(long, conflicts_with = "method")]
        command: bool,
        /// Do not ask before a permanent delete.
        #[arg(long)]
        yes: bool,
        /// Run the cleanups as jobs, at most N at once (1 to 4), and print each job as it ends.
        /// Ctrl-C cancels the queued jobs; a second Ctrl-C also stops the running clean commands.
        #[arg(long, value_name = "N", value_parser = clap::value_parser!(u8).range(1..=4))]
        jobs: Option<u8>,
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
    /// Show the total, used, and free space of the volume of a folder.
    Df {
        /// Defaults to the first of `scan.roots` in the config.
        path: Option<PathBuf>,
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

/// Parses an age such as `30d` into the Unix time that long ago, in seconds.
fn parse_age(text: &str) -> Result<u64, String> {
    let split = text
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(text.len());
    let (number, unit) = text.split_at(split);
    let number: u64 = number
        .parse()
        .map_err(|_| format!("{text}: start with a number, for example 30d"))?;
    let seconds = match unit {
        "s" => 1,
        "m" => 60,
        "h" => 3600,
        "d" => 86_400,
        _ => return Err(format!("{text}: end with s, m, h, or d")),
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    Ok(now.saturating_sub(number.saturating_mul(seconds)))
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

fn main() -> Result<()> {
    let dir = config_dir();
    let config = Config::load_from(&dir)?;
    let app = App::new(config.clone(), dir.clone(), Arc::new(|_| {}));
    let root = || expand_home(config.scan.roots.first().map_or("~", String::as_str));
    match Cli::parse().command {
        Command::Scan {
            path,
            at,
            top,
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
            let mut candidates = app.list_candidates().map_err(err)?;
            candidates.truncate(top);
            if json {
                return print_json(&serde_json::json!({
                    "state": state,
                    "entry": shown,
                    "entries": entries,
                    "candidates": candidates,
                }));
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
        Command::Clean {
            paths,
            method,
            command,
            yes,
            jobs,
        } => {
            let mut candidates = Vec::new();
            for p in &paths {
                candidates.push(app.add_candidate(&absolute(p)?).map_err(err)?);
            }
            for c in &candidates {
                println!(
                    "{:>10}  {:<9} {:<14} {}",
                    format_size(c.size),
                    safety(c.safety),
                    c.rule_id,
                    c.path
                );
            }
            let mut failed = 0;
            if let (true, Some(n)) = (command, jobs) {
                let paths: Vec<String> = candidates.into_iter().map(|c| c.path).collect();
                failed = jobs::run(&app, &paths, JobAction::Command, n.into());
            } else if command {
                for c in &candidates {
                    let out = app.run_clean_command(&c.path).map_err(err)?;
                    print!("{}", out.stdout);
                    eprint!("{}", out.stderr);
                    if out.status != Some(0) {
                        failed += 1;
                        eprintln!("{}: `{}` failed", c.path, out.command);
                    }
                }
            } else {
                let method = match method {
                    CleanMethod::Trash => Method::Trash,
                    CleanMethod::Delete => Method::Delete,
                };
                if matches!(method, Method::Delete) && !yes {
                    let total = candidates.iter().map(|c| c.size).sum();
                    let question = format!(
                        "Delete {} folders ({}) permanently",
                        candidates.len(),
                        format_size(total)
                    );
                    if !confirm(&question)? {
                        bail!("nothing deleted");
                    }
                }
                let paths: Vec<String> = candidates.into_iter().map(|c| c.path).collect();
                if let Some(n) = jobs {
                    let action = match method {
                        Method::Trash => JobAction::Trash,
                        Method::Delete => JobAction::Delete,
                    };
                    failed = jobs::run(&app, &paths, action, n.into());
                } else {
                    for r in app.clean(&paths, method) {
                        match r.error {
                            None => println!("freed {}  {}", format_size(r.freed_bytes), r.path),
                            Some(e) => {
                                failed += 1;
                                eprintln!("{}: {e}", r.path);
                            }
                        }
                    }
                }
            }
            if failed > 0 {
                bail!("{failed} of {} paths failed", paths.len());
            }
        }
        Command::Caches { json } => {
            let caches = app.list_caches().map_err(err)?;
            if json {
                return print_json(&caches);
            }
            for c in caches {
                println!(
                    "{:>10}  {:<9} {:<22} {}",
                    format_size(c.size),
                    safety(c.safety),
                    c.rule_id,
                    c.path
                );
            }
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
        Command::Df { path } => {
            let path = path.map_or_else(root, |p| expand_home(&p.to_string_lossy()));
            let usage = disk_usage_of(&path).map_err(err)?;
            println!(
                "{}: {} used of {}, {} free",
                usage.mount,
                format_size(usage.used_bytes),
                format_size(usage.total_bytes),
                format_size(usage.free_bytes)
            );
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
}
