//! `dclean apps`: list the installed apps, show the uninstall plan of one, and remove it.

use anyhow::{Result, bail};
use clap::{Args, Subcommand, ValueEnum};
use dclean_app::{App, JobAction, JobRequest, JobState};
use dclean_apps::{AppSize, Confidence, InstalledApp, Plan, Scope, Source};
use dclean_core::format_size;
use serde::Serialize;

use crate::cleanup::parse_size;
use crate::{confirm, err, print_json};

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ScopeArg {
    User,
    Root,
    System,
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum KindArg {
    Bundle,
    Desktop,
    Flatpak,
    Snap,
    Brew,
    Deb,
    Rpm,
    Pacman,
    #[value(name = "appimage")]
    AppImage,
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SortArg {
    /// By name.
    Name,
    /// By total size, largest first.
    Size,
}

#[derive(Args)]
pub struct ListArgs {
    /// Only the apps of this scope. `system` apps are part of the OS.
    #[arg(long)]
    scope: Option<ScopeArg>,
    /// Only the apps of this kind.
    #[arg(long)]
    kind: Option<KindArg>,
    /// Only the apps whose total size is at least this, such as 500M or 2G.
    #[arg(long, value_parser = parse_size)]
    min_size: Option<u64>,
    /// Also list the `system` apps, which are hidden by default.
    #[arg(long)]
    include_system: bool,
    #[arg(long, value_enum, default_value_t = SortArg::Name)]
    sort: SortArg,
    #[arg(long)]
    json: bool,
}

#[derive(Subcommand)]
pub enum AppsAction {
    /// List the installed apps (macOS bundles, Linux desktop entries, flatpaks, and snaps) with
    /// their size, the size of their leftovers, and their scope. The first run measures every app.
    List(ListArgs),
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

pub(crate) fn lower(value: impl std::fmt::Debug) -> String {
    format!("{value:?}").to_lowercase()
}

/// One app of `dclean apps list`, with its sizes.
#[derive(Serialize)]
struct Listed {
    #[serde(flatten)]
    app: InstalledApp,
    app_bytes: Option<u64>,
    leftover_bytes: u64,
    total_bytes: u64,
}

fn listed(apps: Vec<InstalledApp>, sizes: &[AppSize], args: &ListArgs) -> Vec<Listed> {
    let scope = args.scope.map(|s| match s {
        ScopeArg::User => Scope::User,
        ScopeArg::Root => Scope::Root,
        ScopeArg::System => Scope::System,
    });
    let kind = args.kind.map(|k| match k {
        KindArg::Bundle => Source::Bundle,
        KindArg::Desktop => Source::Desktop,
        KindArg::Flatpak => Source::Flatpak,
        KindArg::Snap => Source::Snap,
        KindArg::Brew => Source::Brew,
        KindArg::Deb => Source::Deb,
        KindArg::Rpm => Source::Rpm,
        KindArg::Pacman => Source::Pacman,
        KindArg::AppImage => Source::AppImage,
    });
    let show_system = args.include_system || scope == Some(Scope::System);
    let mut rows: Vec<Listed> = apps
        .into_iter()
        .filter(|a| show_system || a.scope != Scope::System)
        .filter(|a| scope.is_none_or(|s| a.scope == s) && kind.is_none_or(|k| a.source == k))
        .map(|app| {
            let size = sizes.iter().find(|s| s.path == app.path);
            let app_bytes = size.and_then(|s| s.app_bytes);
            let leftover_bytes = size.map_or(0, |s| s.leftover_bytes);
            Listed {
                total_bytes: app_bytes.unwrap_or(0) + leftover_bytes,
                app,
                app_bytes,
                leftover_bytes,
            }
        })
        .filter(|r| args.min_size.is_none_or(|min| r.total_bytes >= min))
        .collect();
    if args.sort == SortArg::Size {
        rows.sort_by_key(|r| std::cmp::Reverse(r.total_bytes));
    }
    rows
}

fn print_plan(plan: &Plan) {
    let app = &plan.app;
    println_clean!(
        "{} {}({}, {})",
        app.name,
        app.version
            .as_deref()
            .map_or(String::new(), |v| format!("{v} ")),
        app.id,
        lower(app.source)
    );
    for i in &plan.items {
        println_clean!(
            "{:>10}  {:<6} {:<4} {}",
            format_size(i.size),
            lower(i.confidence),
            if i.needs_root { "root" } else { "" },
            dclean_app::clean_line(&i.path.to_string_lossy())
        );
    }
    if let Some(cmd) = &plan.command {
        println_clean!("The package manager removes the app: {cmd}");
    }
    if plan.running {
        println_clean!("{} is running: quit it before the uninstall.", app.name);
    }
}

pub fn run(app: &App, action: AppsAction) -> Result<()> {
    match action {
        AppsAction::List(args) => {
            let rows = listed(app.list_apps(), &app.app_sizes(), &args);
            if args.json {
                return print_json(&serde_json::json!({ "apps": rows }));
            }
            println_clean!(
                "{:<40} {:<8} {:<6} {:>10} {:>10} {:>10}  NAME",
                "ID",
                "KIND",
                "SCOPE",
                "APP",
                "LEFTOVERS",
                "TOTAL"
            );
            for r in rows {
                println_clean!(
                    "{:<40} {:<8} {:<6} {:>10} {:>10} {:>10}  {}",
                    r.app.id,
                    lower(r.app.source),
                    lower(r.app.scope),
                    r.app_bytes.map_or("-".into(), format_size),
                    format_size(r.leftover_bytes),
                    format_size(r.total_bytes),
                    r.app.name
                );
            }
        }
        AppsAction::Show { id, json } => {
            let plan = app.plan_uninstall(&id).map_err(err)?;
            if json {
                return print_json(&plan);
            }
            print_plan(&plan);
        }
        AppsAction::Remove { id, low, yes, json } => {
            let plan = app.plan_uninstall(&id).map_err(err)?;
            if !json {
                print_plan(&plan);
            }
            if plan.app.scope == Scope::System {
                bail!(
                    "{} is a protected system app: it is part of the OS, and dclean never removes it",
                    plan.app.name
                );
            }
            let min = if low {
                Confidence::Low
            } else {
                Confidence::Medium
            };
            let selection: Vec<_> = plan.items.iter().filter(|i| i.confidence >= min).collect();
            if selection.is_empty() {
                bail!("nothing to move");
            }
            let total = selection.iter().map(|i| i.size).sum();
            let running = if plan.running {
                format!(" while {} is running", plan.app.name)
            } else {
                String::new()
            };
            let question = format!(
                "Move {} items ({}) to the Trash{running}",
                selection.len(),
                format_size(total)
            );
            if !yes && !confirm(&question)? {
                bail!("nothing moved");
            }
            let requests = selection
                .iter()
                .map(|i| JobRequest {
                    path: i.path.display().to_string(),
                    action: JobAction::Uninstall,
                })
                .collect();
            let ids: Vec<u32> = app.start_jobs(requests).iter().map(|j| j.id).collect();
            let jobs = app.wait_jobs(&ids, |j| {
                if json {
                    return;
                }
                match &j.error {
                    None => {
                        println_clean!("moved to the Trash  {}", dclean_app::clean_line(&j.path))
                    }
                    Some(e) => eprintln_clean!("{}: {e}", dclean_app::clean_line(&j.path)),
                }
            });
            if json {
                print_json(&serde_json::json!({ "plan": plan, "jobs": jobs }))?;
            }
            let failed = jobs.iter().filter(|j| j.state != JobState::Done).count();
            if failed > 0 && json {
                std::process::exit(1);
            }
            if failed > 0 {
                bail!("{failed} of {} items failed", jobs.len());
            }
        }
    }
    Ok(())
}
