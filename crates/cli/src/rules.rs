//! `dclean rules <action>`: show, switch, import, draft, clone, edit, test, remove, approve, and export rules.

use std::io::Read;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use clap::Subcommand;
use dclean_app::{App, RuleImportStatus, edit_in_editor};
use dclean_core::{Rule, format_size, parse_rules, read_rules, rule_toml};
use serde::Serialize;

use crate::{err, print_json};

#[derive(Subcommand)]
pub enum RulesAction {
    /// Show what a rule matches, what cleaning does, how to restore, its limits, its sources, and what the last scan found.
    Show {
        id: String,
        /// Scan this folder and measure the tool caches first, so the details count the matches.
        #[arg(long)]
        scan: Option<PathBuf>,
        #[arg(long)]
        json: bool,
    },
    /// Switch a rule on: remove it from `[rules] disabled` in config.toml, or add a package rule to `[rules] approved`.
    Enable { id: String },
    /// Switch a rule off: add it to `[rules] disabled` in config.toml, or remove a package rule from `[rules] approved`.
    Disable { id: String },
    /// Check each [[rule]] of TOML files (or stdin), print what the import does, and save the rules to rules.d/<id>.toml. With an invalid rule it saves nothing and exits 1.
    Import {
        /// The TOML files; `-` or nothing reads stdin.
        files: Vec<PathBuf>,
        /// Print the check and save nothing.
        #[arg(long)]
        dry_run: bool,
        /// Save the valid rules when other rules are invalid.
        #[arg(long)]
        only_valid: bool,
        #[arg(long)]
        json: bool,
    },
    /// Draft a cache rule for a folder, edit it in $VISUAL or $EDITOR, and save it when it is valid.
    New {
        /// The folder that the rule cleans.
        #[arg(long)]
        from: PathBuf,
        /// Print the draft as TOML and write nothing, as in `dclean rules new --from ~/.cache/tool --print`.
        #[arg(long)]
        print: bool,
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
    /// Print rules as the TOML of one rule file, or write it to a file.
    Export {
        #[arg(required = true)]
        ids: Vec<String>,
        /// Write the TOML to this file.
        #[arg(long)]
        output: Option<PathBuf>,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Serialize)]
struct Exported {
    ids: Vec<String>,
    toml: String,
}

pub fn run(app: &App, action: RulesAction) -> Result<()> {
    match action {
        RulesAction::Show { id, scan, json } => return show(app, &id, scan.as_deref(), json),
        RulesAction::Enable { id } => app.set_rule_enabled(&id, true).map_err(err)?,
        RulesAction::Disable { id } => app.set_rule_enabled(&id, false).map_err(err)?,
        RulesAction::Import {
            files,
            dry_run,
            only_valid,
            json,
        } => return import(app, &files, dry_run, only_valid, json),
        RulesAction::New { from, print } => {
            let from = std::path::absolute(&from)?;
            let draft = app
                .rule_draft_from(&from.display().to_string())
                .map_err(err)?;
            let before = rule_toml(&draft)?;
            if print {
                print_clean!("{before}");
                return Ok(());
            }
            let after = edit_in_editor(&before, &draft.id).map_err(err)?;
            if after == before || after.trim().is_empty() {
                println_clean!("The draft is unchanged or empty: nothing saved.");
                return Ok(());
            }
            let rule = one_rule(&after)?;
            app.save_rule(&rule).map_err(err)?;
            println_clean!("Saved the rule {}.", rule.id);
        }
        RulesAction::Clone { id, new_id } => {
            let rule = Rule {
                id: new_id,
                ..app.rule(&id).map_err(err)?
            };
            app.save_rule(&rule).map_err(err)?;
            println_clean!("Saved the rule {} as a copy of {id}.", rule.id);
        }
        RulesAction::Edit { id } => {
            let before = app
                .export_rules(std::slice::from_ref(&id), None)
                .map_err(err)?;
            let after = edit_in_editor(&before, &id).map_err(err)?;
            if after == before {
                println_clean!("No change.");
                return Ok(());
            }
            let rule = one_rule(&after)?;
            app.save_rule(&rule).map_err(err)?;
            println_clean!("Saved the rule {}.", rule.id);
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
            println_clean!(
                "The rule {} finds {} folders, {}.",
                rule.id,
                test.count,
                format_size(test.bytes)
            );
            for m in test.paths {
                println_clean!("{:>10}  {}", format_size(m.bytes), m.path);
            }
            for note in test.notes {
                println_clean!("Note: {note}");
            }
            for h in test.home_paths {
                println_clean!("Portable: {} can be {}", h.path, h.portable);
            }
        }
        RulesAction::Remove { id } => {
            app.delete_rule(&id).map_err(err)?;
            println_clean!("Removed the rule file of {id}.");
        }
        RulesAction::Approve { id } => {
            app.approve_rule(&id).map_err(err)?;
            println_clean!("The rule {id} is on.");
        }
        RulesAction::Export { ids, output, json } => {
            let file = output.map(|p| p.display().to_string());
            let toml = app.export_rules(&ids, file.as_deref()).map_err(err)?;
            for id in &ids {
                if app.rule(id).map_err(err)?.clean_cmd.is_some() {
                    eprintln_clean!(
                        "warning: the rule {id} has a clean_cmd: it loads only from rules.d, not from [rules] files"
                    );
                }
            }
            if json {
                return print_json(&Exported { ids, toml });
            }
            match file {
                Some(file) => println_clean!("Wrote {} rules to {file}.", ids.len()),
                None => print_clean!("{toml}"),
            }
        }
    }
    Ok(())
}

/// `dclean rules show`: the details of the rule `id`, after a scan of `scan` when given.
fn show(app: &App, id: &str, scan: Option<&Path>, json: bool) -> Result<()> {
    if let Some(path) = scan {
        app.scan(Some(path.display().to_string())).map_err(err)?;
        app.list_caches().map_err(err)?;
    }
    let details = app.rule_details(id).map_err(err)?;
    if json {
        return print_json(&details);
    }
    println_clean!("{} ({})", details.rule.name, details.rule.id);
    for (label, text) in details.lines() {
        println_clean!("{:<10} {text}", format!("{label}:"));
    }
    Ok(())
}

/// `dclean rules import`: the check of each rule, then the save unless `dry_run` or an invalid
/// rule without `only_valid` stops it.
fn import(app: &App, files: &[PathBuf], dry_run: bool, only_valid: bool, json: bool) -> Result<()> {
    let stdin = [PathBuf::from("-")];
    let mut rules = Vec::new();
    for file in if files.is_empty() { &stdin[..] } else { files } {
        let text = read_input(Some(file))?;
        rules.extend(read_rules(&text).with_context(|| file.display().to_string())?);
    }
    let checks = app.preview_rules(&rules);
    let invalid = checks
        .iter()
        .filter(|c| c.status == RuleImportStatus::Invalid)
        .count();
    let stop = invalid > 0 && !only_valid;
    let ids = if dry_run || stop {
        Vec::new()
    } else {
        app.import_rule_list(rules, only_valid).map_err(err)?
    };
    if json {
        print_json(&serde_json::json!({ "checks": checks, "ids": ids }))?;
    } else {
        for c in &checks {
            match (c.status, c.replaces, &c.reason) {
                (RuleImportStatus::Invalid, _, Some(why)) => {
                    println_clean!("invalid   {}: {why}", c.id)
                }
                (RuleImportStatus::Replaces, Some(origin), _) => {
                    let origin = format!("{origin:?}").to_lowercase();
                    println_clean!("replaces  {} (the {origin} rule)", c.id);
                }
                _ => println_clean!("new       {}", c.id),
            }
        }
        for id in &ids {
            println_clean!("Saved the rule {id}.");
        }
    }
    if stop {
        bail!(
            "{invalid} of {} rules are invalid: nothing saved. --only-valid saves the valid rules",
            checks.len()
        );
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
