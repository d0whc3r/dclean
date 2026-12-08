//! `dclean trash`: show the size of the Trash, and empty it.

use anyhow::{Result, bail};
use clap::Subcommand;
use dclean_app::{App, JobAction, JobRequest, JobState};
use dclean_core::{TrashStatus, format_size};
use serde::Serialize;

use crate::{confirm, jobs, print_json};

#[derive(Subcommand)]
pub enum TrashAction {
    /// Show the size and the item count of the Trash, and whether dclean can read it.
    Status {
        #[arg(long)]
        json: bool,
    },
    /// Empty the Trash: delete its items for good. Asks before it deletes.
    Empty {
        /// Do not ask before the delete.
        #[arg(long)]
        yes: bool,
        /// Show what would be deleted, and delete nothing.
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Serialize)]
struct EmptyReport {
    dry_run: bool,
    freed_bytes: u64,
    items: u64,
}

pub fn run(app: &App, action: TrashAction) -> Result<()> {
    match action {
        TrashAction::Status { json } => {
            let status = app.trash_status(true);
            if json {
                return print_json(&status);
            }
            println_clean!("{}", describe(&status));
            for dir in &status.dirs {
                println_clean!("  {dir}");
            }
        }
        TrashAction::Empty { yes, dry_run, json } => {
            let status = app.trash_status(true);
            if !status.accessible {
                bail!("{}", describe(&status));
            }
            let report = |freed_bytes| EmptyReport {
                dry_run,
                freed_bytes,
                items: status.items,
            };
            if dry_run || status.items == 0 {
                if json {
                    return print_json(&report(0));
                }
                println_clean!("{}", describe(&status));
                return Ok(());
            }
            let question = format!(
                "Empty the Trash ({}, {} items) for good",
                format_size(status.bytes),
                status.items
            );
            if !yes && !confirm(&question)? {
                bail!("nothing deleted");
            }
            let request = JobRequest {
                path: String::new(),
                action: JobAction::EmptyTrash,
            };
            let job = jobs::run_requests(app, vec![request], 1, false)
                .pop()
                .ok_or_else(|| anyhow::anyhow!("the empty-trash job did not start"))?;
            if job.state != JobState::Done {
                bail!("{}", job.error.unwrap_or_else(|| "failed".into()));
            }
            if json {
                return print_json(&report(job.freed_bytes));
            }
            println_clean!("Emptied the Trash: freed {}", format_size(job.freed_bytes));
        }
    }
    Ok(())
}

fn describe(status: &TrashStatus) -> String {
    if !status.accessible {
        return "dclean cannot read the Trash. On macOS, give the terminal Full Disk Access in \
                System Settings > Privacy & Security."
            .into();
    }
    format!(
        "Trash: {} in {} items",
        format_size(status.bytes),
        status.items
    )
}
