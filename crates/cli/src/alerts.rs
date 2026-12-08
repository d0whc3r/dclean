//! `dclean alerts`: the growth alerts of config.toml. They only report: nothing here cleans.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use anyhow::Result;
use clap::Subcommand;
use dclean_app::{Alert, AlertCheck, App, Delta};
use dclean_core::{AlertRule, Config, format_size};
use serde::Serialize;

use crate::{apps::lower, err, format_change, print_json};

#[derive(Subcommand)]
pub enum AlertsAction {
    /// List the alert rules of config.toml.
    List {
        #[arg(long)]
        json: bool,
    },
    /// Compare the newest scan of a folder with the newest earlier scan under the same rules,
    /// and show each rule whose growth reached its threshold. Exits 0 also when one fires.
    Check {
        /// Defaults to the start folder of `dclean scan`.
        path: Option<PathBuf>,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Serialize)]
struct RuleList<'a> {
    config: String,
    rules: &'a [AlertRule],
}

pub fn run(app: &App, config: &Config, dir: &Path, action: AlertsAction) -> Result<()> {
    match action {
        AlertsAction::List { json } => {
            let file = dir.join("config.toml").display().to_string();
            if json {
                return print_json(&RuleList {
                    config: file,
                    rules: &config.alerts,
                });
            }
            print_clean!("{}", format_rules(&config.alerts, &file));
        }
        AlertsAction::Check { path, json } => {
            let arg = path.map(|p| p.to_string_lossy().into_owned());
            let check = app.check_alerts(arg.as_deref()).map_err(err)?;
            if json {
                return print_json(&check);
            }
            print_clean!("{}", format_check(&check));
        }
    }
    Ok(())
}

fn format_rules(rules: &[AlertRule], file: &str) -> String {
    if rules.is_empty() {
        return format!(
            "No alert rules in {file}.\nAdd one as an [[alerts]] table with an id, a scope, and growth_bytes or growth_percent; `dclean config init` writes an example.\n"
        );
    }
    let mut out = format!("Alert rules in {file}:\n");
    for r in rules {
        let _ = writeln!(
            out,
            "{:<20} {:<9} {:<10} {:<24} {}{}",
            r.id,
            lower(r.scope),
            if r.enabled { "on" } else { "off" },
            r.key.as_deref().unwrap_or("-"),
            threshold(r.growth_bytes, r.growth_percent),
            r.root
                .as_deref()
                .map(|root| format!("  in {root}"))
                .unwrap_or_default(),
        );
    }
    out
}

/// The thresholds of a rule, for example `+1.0 GiB or +25%`.
fn threshold(bytes: Option<u64>, percent: Option<f64>) -> String {
    let bytes = bytes.map(|b| format!("+{}", format_size(b)));
    let percent = percent.map(|p| format!("+{p}%"));
    [bytes, percent]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" or ")
}

fn format_check(check: &AlertCheck) -> String {
    if let Some(reason) = &check.reason {
        return format!("{reason}\n");
    }
    if check.alerts.is_empty() {
        return "No alert.\n".into();
    }
    format_alerts(&check.alerts)
}

/// One block per alert: the rule, its scope, baseline -> current, the change, the threshold,
/// and the command that shows what grew.
pub fn format_alerts(alerts: &[Alert]) -> String {
    let mut out = String::new();
    for a in alerts {
        let delta = Delta {
            current: a.current,
            previous: a.baseline,
            change: a.change,
            percent: a.percent,
        };
        let scope = match &a.key {
            Some(key) => format!("{} {key}", lower(a.scope)),
            None => lower(a.scope),
        };
        let _ = writeln!(
            out,
            "{}: {scope} {} -> {}, {}, threshold {}\n  Review: {}",
            a.rule_id,
            format_size(a.baseline),
            format_size(a.current),
            format_change(&delta),
            threshold(a.growth_bytes, a.growth_percent),
            a.command
        );
    }
    out
}
