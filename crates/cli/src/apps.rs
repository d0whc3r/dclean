//! `dclean apps`: list the installed apps, show the uninstall plan of one, and remove it.

use std::path::PathBuf;

use anyhow::{Result, anyhow, bail};
use clap::Subcommand;
use dclean_apps::{Confidence, InstalledApp, Plan, Roots, find_app, list_apps, plan_uninstall};
use dclean_core::format_size;

use crate::{confirm, print_json};

#[derive(Subcommand)]
pub enum AppsAction {
    /// List the installed apps: macOS bundles, Linux desktop entries, flatpaks, and snaps.
    List {
        #[arg(long)]
        json: bool,
    },
    /// Show the uninstall plan of an app: the app and its leftovers, with sizes and confidence.
    Show {
        /// The id of the app, as `dclean apps list` prints it.
        id: String,
        #[arg(long)]
        json: bool,
    },
    /// Move an app and its high and medium confidence leftovers to the Trash. Prints the plan
    /// first and asks before it moves anything. A Trash move frees no space until the Trash is
    /// emptied.
    Remove {
        /// The id of the app, as `dclean apps list` prints it.
        id: String,
        /// Also move the low confidence leftovers.
        #[arg(long)]
        low: bool,
        /// Do not ask before the move.
        #[arg(long)]
        yes: bool,
        /// Print the plan and the results as JSON.
        #[arg(long)]
        json: bool,
    },
}

fn lower(value: impl std::fmt::Debug) -> String {
    format!("{value:?}").to_lowercase()
}

fn app(roots: &Roots, id: &str) -> Result<InstalledApp> {
    find_app(roots, id).ok_or_else(|| anyhow!("no app with the id {id}; see dclean apps list"))
}

fn print_plan(plan: &Plan) {
    let app = &plan.app;
    println!(
        "{} {}({}, {})",
        app.name,
        app.version
            .as_deref()
            .map_or(String::new(), |v| format!("{v} ")),
        app.id,
        lower(app.source)
    );
    for i in &plan.items {
        println!(
            "{:>10}  {:<6} {:<4} {}",
            format_size(i.size),
            lower(i.confidence),
            if i.needs_root { "root" } else { "" },
            i.path.display()
        );
    }
    if let Some(cmd) = &plan.command {
        println!("The package manager removes the app: {cmd}");
    }
}

pub fn run(action: AppsAction) -> Result<()> {
    let roots = Roots::system();
    match action {
        AppsAction::List { json } => {
            let apps = list_apps(&roots);
            if json {
                return print_json(&apps);
            }
            for a in apps {
                println!(
                    "{:<40} {:<8} {:<12} {}",
                    a.id,
                    lower(a.source),
                    a.version.as_deref().unwrap_or("-"),
                    a.name
                );
            }
        }
        AppsAction::Show { id, json } => {
            let plan = plan_uninstall(&app(&roots, &id)?, &roots);
            if json {
                return print_json(&plan);
            }
            print_plan(&plan);
        }
        AppsAction::Remove { id, low, yes, json } => {
            let plan = plan_uninstall(&app(&roots, &id)?, &roots);
            if !json {
                print_plan(&plan);
            }
            let min = if low {
                Confidence::Low
            } else {
                Confidence::Medium
            };
            let selection: Vec<PathBuf> = plan
                .items
                .iter()
                .filter(|i| i.confidence >= min)
                .map(|i| i.path.clone())
                .collect();
            if selection.is_empty() {
                bail!("nothing to move");
            }
            let total = plan
                .items
                .iter()
                .filter(|i| selection.contains(&i.path))
                .map(|i| i.size)
                .sum();
            let question = format!(
                "Move {} items ({}) to the Trash",
                selection.len(),
                format_size(total)
            );
            if !yes && !confirm(&question)? {
                bail!("nothing moved");
            }
            let outcomes = dclean_apps::uninstall(&plan, &selection);
            let failed = outcomes.iter().filter(|o| o.error.is_some()).count();
            if json {
                print_json(&serde_json::json!({ "plan": plan, "outcomes": outcomes }))?;
            } else {
                for o in &outcomes {
                    match &o.error {
                        None => println!("moved to the Trash  {}", o.path.display()),
                        Some(e) => eprintln!("{}: {e}", o.path.display()),
                    }
                }
            }
            if failed > 0 {
                bail!("{failed} of {} items failed", outcomes.len());
            }
        }
    }
    Ok(())
}
