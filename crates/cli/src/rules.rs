//! `dclean rules <action>`: switch, add, clone, edit, test, remove, approve, and export rules.

use std::io::Read;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use clap::Subcommand;
use dclean_app::{App, edit_in_editor};
use dclean_core::{Rule, format_size, parse_rules};
use serde::Serialize;

use crate::{err, print_json};

#[derive(Subcommand)]
pub enum RulesAction {
    /// Switch a rule on: remove it from `[rules] disabled` in config.toml, or add a package rule to `[rules] approved`.
    Enable { id: String },
    /// Switch a rule off: add it to `[rules] disabled` in config.toml, or remove a package rule from `[rules] approved`.
    Disable { id: String },
    /// Save each [[rule]] of a TOML file (or stdin) to rules.d/<id>.toml.
    Add {
        /// The TOML file; `-` or nothing reads stdin.
        file: Option<PathBuf>,
        #[arg(long)]
        json: bool,
    },
    /// Copy a rule under a new id. The same id makes an override of a built-in rule.
    Clone { id: String, new_id: String },
    /// Edit a rule as TOML in $VISUAL or $EDITOR, and save it when it is valid.
    Edit { id: String },
    /// Show what a draft rule from a TOML file (or stdin) finds now, and write nothing.
    Test {
        /// The TOML file with one [[rule]]; `-` or nothing reads stdin.
        file: Option<PathBuf>,
        /// Scan this folder first: a project rule matches only a scanned tree.
        #[arg(long)]
        scan: Option<PathBuf>,
        #[arg(long)]
        json: bool,
    },
    /// Remove a custom or proposed rule, or reset an override to the built-in rule.
    Remove { id: String },
    /// Switch on a rule that the MCP server proposed, and move it to rules.d/<id>.toml.
    Approve { id: String },
    /// Print a rule as the TOML of a file in rules.d.
    Export {
        id: String,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Serialize)]
struct Exported {
    id: String,
    toml: String,
}

pub fn run(app: &App, action: RulesAction) -> Result<()> {
    match action {
        RulesAction::Enable { id } => app.set_rule_enabled(&id, true).map_err(err)?,
        RulesAction::Disable { id } => app.set_rule_enabled(&id, false).map_err(err)?,
        RulesAction::Add { file, json } => {
            let ids = app
                .import_rules(&read_input(file.as_deref())?)
                .map_err(err)?;
            if json {
                return print_json(&serde_json::json!({ "ids": ids }));
            }
            for id in ids {
                println!("Saved the rule {id}.");
            }
        }
        RulesAction::Clone { id, new_id } => {
            let rule = Rule {
                id: new_id,
                ..app.rule(&id).map_err(err)?
            };
            app.save_rule(&rule).map_err(err)?;
            println!("Saved the rule {} as a copy of {id}.", rule.id);
        }
        RulesAction::Edit { id } => {
            let before = app.export_rule(&id).map_err(err)?;
            let after = edit_in_editor(&before, &id).map_err(err)?;
            if after == before {
                println!("No change.");
                return Ok(());
            }
            let rule = one_rule(&after)?;
            app.save_rule(&rule).map_err(err)?;
            println!("Saved the rule {}.", rule.id);
        }
        RulesAction::Test { file, scan, json } => {
            let rule = one_rule(&read_input(file.as_deref())?)?;
            if let Some(path) = scan {
                app.scan(Some(path.display().to_string())).map_err(err)?;
            }
            let test = app.test_rule(&rule).map_err(err)?;
            if json {
                return print_json(&test);
            }
            if !test.scanned {
                bail!("a project rule needs a scanned tree: add --scan <folder>");
            }
            println!(
                "The rule {} finds {} folders, {}.",
                rule.id,
                test.count,
                format_size(test.bytes)
            );
            for m in test.paths {
                println!("{:>10}  {}", format_size(m.bytes), m.path);
            }
        }
        RulesAction::Remove { id } => {
            app.delete_rule(&id).map_err(err)?;
            println!("Removed the rule file of {id}.");
        }
        RulesAction::Approve { id } => {
            app.approve_rule(&id).map_err(err)?;
            println!("The rule {id} is on.");
        }
        RulesAction::Export { id, json } => {
            let toml = app.export_rule(&id).map_err(err)?;
            if json {
                return print_json(&Exported { id, toml });
            }
            print!("{toml}");
        }
    }
    Ok(())
}

/// The text of `file`, or of stdin for `None` or `-`.
fn read_input(file: Option<&Path>) -> Result<String> {
    match file {
        Some(path) if path != Path::new("-") => {
            std::fs::read_to_string(path).with_context(|| path.display().to_string())
        }
        _ => {
            let mut text = String::new();
            std::io::stdin().read_to_string(&mut text)?;
            Ok(text)
        }
    }
}

/// The one valid rule of a TOML text.
fn one_rule(text: &str) -> Result<Rule> {
    let mut rules = parse_rules(text)?;
    if rules.len() != 1 {
        bail!("give one [[rule]], not {}", rules.len());
    }
    Ok(rules.remove(0))
}
