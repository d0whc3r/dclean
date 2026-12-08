//! `dclean mcp setup`: how to add dclean to an MCP client, from the table of `dclean-app`.

use anyhow::{Result, bail};
use clap::Subcommand;
use dclean_app::{AppError, McpClient, McpDetectState, McpDetected};

use crate::confirm;

#[derive(Subcommand)]
pub enum McpAction {
    /// Show how to add dclean to an MCP client: its CLI command, or its config file and the
    /// snippet to add. Without a client, list the clients and what dclean finds in their
    /// config files.
    Setup {
        /// The id of the client, for example `cursor`.
        client: Option<String>,
        /// Add dclean to the config file of the client: show the diff, ask, and write after a
        /// backup to `<file>.dclean-backup`. Only for a client without a CLI command.
        #[arg(long, requires = "client")]
        write: bool,
        /// Do not ask before the write.
        #[arg(long, requires = "write")]
        yes: bool,
        /// Print the MCP clients page of the docs site, with BIN as the path of the binary.
        #[arg(long, hide = true, value_name = "BIN", conflicts_with = "client")]
        markdown: Option<String>,
    },
}

pub fn run(action: McpAction) -> Result<()> {
    let McpAction::Setup {
        client,
        write,
        yes,
        markdown,
    } = action;
    if let Some(bin) = markdown {
        print_clean!("{}", dclean_app::mcp_clients_markdown(&bin));
        return Ok(());
    }
    let clients = dclean_app::mcp_clients();
    let bin = dclean_app::dclean_binary();
    if !std::path::Path::new(&bin).is_absolute() {
        eprintln_clean!(
            "note: dclean cannot find the full path of the dclean binary, so the commands use the bare name dclean; a desktop client may not have your PATH"
        );
    }
    let Some(id) = client else {
        for c in &clients {
            println_clean!("{:<16} {:<26} {}", c.id, c.name, found(&c.detected));
        }
        println_clean!("\nRun `dclean mcp setup <id>` to see how to add dclean to a client.");
        return Ok(());
    };
    let Some(c) = clients.iter().find(|c| c.id == id) else {
        let ids: Vec<&str> = clients.iter().map(|c| c.id.as_str()).collect();
        bail!("unknown MCP client {id}: use one of {}", ids.join(", "));
    };
    if write {
        return write_entry(&id, yes);
    }
    print_client(c);
    Ok(())
}

fn found(d: &McpDetected) -> String {
    let path = d.path.as_deref().unwrap_or_default();
    match d.state {
        McpDetectState::Registered => format!("registered in {path}"),
        McpDetectState::NotRegistered => format!("not registered in {path}"),
        McpDetectState::NoFile => format!("no file at {path}"),
        McpDetectState::Unreadable => format!(
            "cannot read {path}: {}",
            d.reason.as_deref().unwrap_or_default()
        ),
        McpDetectState::NotChecked => "not checked".into(),
    }
}

fn print_client(c: &McpClient) {
    println_clean!("{}\n  Docs:    {}", c.name, c.docs_url);
    println_clean!("  Found:   {}", found(&c.detected));
    if let Some(command) = &c.command {
        println_clean!("  Run:\n    {command}");
    }
    if let Some(file) = &c.file {
        let path = if cfg!(target_os = "macos") {
            &file.macos_path
        } else {
            &file.linux_path
        };
        let lead = if c.command.is_some() {
            "The command writes this to"
        } else {
            "Add this to"
        };
        let format = format!("{:?}", file.format).to_uppercase();
        let scope = format!("{:?}", file.scope).to_lowercase();
        println_clean!("  {lead} {path} ({format}, {scope} scope):");
        for line in file.snippet.lines() {
            println_clean!("    {line}");
        }
        if file.writable {
            println_clean!("  Or run `dclean mcp setup {} --write` to add it.", c.id);
        }
    }
}

fn write_entry(id: &str, yes: bool) -> Result<()> {
    let err = |e: AppError| anyhow::anyhow!(e.message);
    let plan = dclean_app::plan_mcp_client_write(id).map_err(err)?;
    println_clean!("--- {}\n+++ {}\n{}", plan.path, plan.path, plan.diff);
    if !yes && !confirm(&format!("Write this change to {}", plan.path))? {
        bail!("nothing written");
    }
    let done = dclean_app::write_mcp_client(id, &plan.diff).map_err(err)?;
    match &done.backup {
        Some(backup) => println_clean!("wrote {}; the old file is in {backup}", done.path),
        None => println_clean!("wrote {}", done.path),
    }
    Ok(())
}
