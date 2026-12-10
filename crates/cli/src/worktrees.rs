//! `dclean worktrees`: list the linked Git worktrees of a scan with their states, and remove the
//! finished ones.

use std::path::PathBuf;

use anyhow::{Result, bail};
use clap::Args;
use dclean_app::App;
use dclean_core::{Worktree, format_size};
use serde::Serialize;

use crate::{absolute, confirm, err, print_json};

#[derive(Args)]
pub struct WorktreesArgs {
    /// Folder to scan. Defaults to the start folder of `dclean scan`.
    path: Option<PathBuf>,
    /// Read the GitHub pull request of each pushed worktree with `gh` (network). A scan never
    /// does.
    #[arg(long)]
    check_prs: bool,
    /// Remove this worktree with `git worktree remove`. It must be Integrated or PR merged.
    /// Repeat it for more worktrees.
    #[arg(long, value_name = "PATH")]
    remove: Vec<PathBuf>,
    /// With `--remove`, also delete the local branch with `git branch -d`, which keeps a branch
    /// that is not merged.
    #[arg(long, requires = "remove")]
    delete_branch: bool,
    /// Do not ask before the removal.
    #[arg(long)]
    yes: bool,
    #[arg(long)]
    json: bool,
}

#[derive(Serialize)]
struct Report<'a> {
    worktrees: &'a [Worktree],
    results: Vec<dclean_app::CleanResult>,
}

pub fn run(app: &App, args: WorktreesArgs) -> Result<()> {
    app.scan(args.path.map(|p| p.display().to_string()))
        .map_err(err)?;
    let worktrees = if args.check_prs {
        app.check_worktree_prs().map_err(err)?
    } else {
        app.list_worktrees()
    };
    let paths = args
        .remove
        .iter()
        .map(|p| absolute(p))
        .collect::<Result<Vec<_>>>()?;
    let chosen: Vec<&Worktree> = worktrees
        .iter()
        .filter(|w| paths.contains(&w.path.display().to_string()))
        .collect();
    if !args.json {
        for w in &worktrees {
            print_row(w);
        }
    }
    if !paths.is_empty() && !args.yes {
        if !args.json {
            println_clean!("\nTo remove:");
            chosen.iter().for_each(|w| print_row(w));
        }
        if !confirm("Remove these worktrees with git worktree remove?")? {
            bail!("nothing removed");
        }
    }
    let results = app.clean_worktrees(&paths, args.delete_branch);
    let failed = results.iter().filter(|r| !r.ok).count();
    let total = results.len();
    if args.json {
        print_json(&Report {
            worktrees: &worktrees,
            results,
        })?;
    } else {
        for r in &results {
            match (&r.error, r.ok) {
                (None, _) => println_clean!(
                    "removed {}  {}",
                    format_size(r.freed_bytes),
                    dclean_app::clean_line(&r.path)
                ),
                (Some(e), true) => println_clean!(
                    "removed {}  {}; {e}",
                    format_size(r.freed_bytes),
                    dclean_app::clean_line(&r.path)
                ),
                (Some(e), false) => eprintln_clean!("{e}"),
            }
        }
    }
    if failed > 0 {
        bail!("{failed} of {total} worktrees were not removed");
    }
    Ok(())
}

fn print_row(w: &Worktree) {
    println_clean!(
        "{:>10}  {:<10} {:<24} {}\n            {}",
        format_size(w.size),
        w.state.label(),
        w.branch.as_deref().unwrap_or("(detached)"),
        dclean_app::clean_line(&w.path.display().to_string()),
        w.evidence
    );
}
