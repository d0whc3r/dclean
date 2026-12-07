use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand};
use dclean_core::{Config, cache_candidates, config_dir, format_size, project_candidates, scan};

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
        /// Number of entries to show in each list.
        #[arg(short, long, default_value_t = 15)]
        top: usize,
    },
    /// Show the size of the global tool caches that exist on this machine.
    Caches,
    /// List the enabled cleanup rules (built-in plus rules.d).
    Rules,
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
    /// Show or create the configuration.
    Config {
        #[command(subcommand)]
        action: ConfigAction,
    },
}

#[derive(Subcommand)]
enum ConfigAction {
    /// Print the config directory.
    Path,
    /// Create config.toml with comments and an empty rules.d folder, if they do not exist.
    Init,
    /// Print the effective configuration.
    Show,
}

fn safety(s: dclean_core::Safety) -> String {
    format!("{s:?}").to_lowercase()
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
    match Cli::parse().command {
        Command::Scan { path, top } => {
            let path = match path {
                Some(p) => p,
                None => {
                    dclean_core::expand_home(config.scan.roots.first().map_or("~", String::as_str))
                }
            };
            let tree = scan(&path.canonicalize()?)?;
            let rules = config.rules_in(&dir)?;
            println!(
                "{}  {}  ({} entries, {} unreadable)",
                format_size(tree.nodes[0].size),
                tree.root.display(),
                tree.nodes.len(),
                tree.errors
            );

            let mut children: Vec<u32> = tree.children(0).collect();
            children.sort_by_key(|&i| std::cmp::Reverse(tree.nodes[i as usize].size));
            println!("\nBiggest entries:");
            for i in children.into_iter().take(top) {
                let n = &tree.nodes[i as usize];
                println!(
                    "{:>10}  {}{}",
                    format_size(n.size),
                    n.name,
                    if n.is_dir { "/" } else { "" }
                );
            }

            let found = project_candidates(&tree, &rules, &config);
            let total: u64 = found.iter().map(|c| c.size).sum();
            println!(
                "\nCleanable artifacts: {} in {} directories",
                format_size(total),
                found.len()
            );
            for c in found.iter().take(top) {
                println!(
                    "{:>10}  {:<9} {:<14} {}",
                    format_size(c.size),
                    safety(c.safety),
                    c.rule_id,
                    c.path.display()
                );
            }
        }
        Command::Caches => {
            for c in cache_candidates(&config.rules_in(&dir)?, &config) {
                println!(
                    "{:>10}  {:<9} {:<22} {}",
                    format_size(c.size),
                    safety(c.safety),
                    c.rule_id,
                    c.path.display()
                );
            }
        }
        Command::Rules => {
            for r in config.rules_in(&dir)? {
                let target = if r.paths.is_empty() {
                    r.dirs.join(", ")
                } else {
                    r.paths.join(", ")
                };
                println!("{:<22} {:<9} {}", r.id, safety(r.safety), target);
            }
        }
        Command::Mcp => dclean_mcp::run(config, dir)?,
        Command::Web { port, no_open } => dclean_server::run(config, dir, port, |url| {
            println!("dclean web: {url}");
            if !no_open {
                open_browser(url);
            }
        })?,
        Command::Config { action } => match action {
            ConfigAction::Path => println!("{}", dir.display()),
            ConfigAction::Init => println!("{}", dclean_core::init_config(&dir)?.display()),
            ConfigAction::Show => print!("{}", toml::to_string_pretty(&config)?),
        },
    }
    Ok(())
}
