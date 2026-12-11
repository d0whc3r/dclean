//! `dclean analysis`: the Analysis section of the UI as tables or JSON.

use anyhow::Result;
use clap::Args;
use dclean_app::{Analysis, AnalysisFilter, App, GroupTotal, Recommendation, RecommendationKind};
use dclean_core::format_size;

use crate::cleanup::parse_age;
use crate::{err, print_json};

#[derive(Args)]
pub struct AnalysisArgs {
    /// Only the cleanups of this last period: a number and a unit, `s`, `m`, `h`, or `d`, for
    /// example `30d`.
    #[arg(long, value_parser = parse_age)]
    since: Option<u64>,
    /// Only the cleanups of this ecosystem, for example `js`.
    #[arg(long)]
    ecosystem: Option<String>,
    /// Only the cleanups of this rule id.
    #[arg(long)]
    rule: Option<String>,
    /// Only the projects whose folder contains this text.
    #[arg(long)]
    project: Option<String>,
    #[arg(long)]
    json: bool,
}

pub fn run(app: &App, args: AnalysisArgs) -> Result<()> {
    let filter = AnalysisFilter {
        since: args.since,
        ecosystem: args.ecosystem,
        rule_id: args.rule,
        project: args.project,
        ..AnalysisFilter::default()
    };
    let a = app.analysis(&filter).map_err(err)?;
    if args.json {
        return print_json(&a);
    }
    print_clean!("{}", render(&a));
    Ok(())
}

/// One titled table; nothing when it has no rows.
fn table(out: &mut String, title: &str, rows: Vec<String>) {
    if rows.is_empty() {
        return;
    }
    out.push_str(&format!("\n{title}\n"));
    for row in rows {
        out.push_str(&format!("  {row}\n"));
    }
}

fn group(g: &GroupTotal) -> String {
    format!(
        "{:>10}  {:>4}  {:>4}  {}",
        format_size(g.freed_bytes),
        g.cleanups,
        g.failures,
        g.key
    )
}

/// The text of `a`: a line of totals, then one table for each list that is not empty.
fn render(a: &Analysis) -> String {
    let mut out = format!(
        "{} freed by {} cleanups, {} failed. A move to the Trash frees space only when the Trash is emptied.\n",
        format_size(a.freed_bytes),
        a.cleanups,
        a.failures
    );
    let days = a.by_day.iter().map(|d| {
        format!(
            "{}  {:>10}  {:>10}  {:>4}  {:>4}",
            d.day,
            format_size(d.freed_bytes),
            format_size(d.trashed_bytes),
            d.cleanups,
            d.failures
        )
    });
    table(
        &mut out,
        "Freed by day (UTC): freed, in the Trash, cleanups, failures",
        days.collect(),
    );
    table(
        &mut out,
        "By ecosystem: freed, cleanups, failures, ecosystem",
        a.by_ecosystem.iter().map(group).collect(),
    );
    table(
        &mut out,
        "By project: freed, cleanups, failures, project",
        a.by_project.iter().map(group).collect(),
    );
    let regrowth = a.regrowth.iter().map(|r| {
        format!(
            "{:>10}  {:>10}  {}  {}",
            format_size(r.freed_bytes),
            format_size(r.cleanable_bytes),
            r.scanned_at.get(..10).unwrap_or(&r.scanned_at),
            r.project
        )
    });
    table(
        &mut out,
        "Regrowth after a clean: freed, cleanable now, scanned, project",
        regrowth.collect(),
    );
    let stale = a.stale.iter().map(|s| {
        format!(
            "{:>10}  {:>4}  {}",
            format_size(s.cleanable_bytes),
            s.days_unchanged,
            s.project
        )
    });
    table(
        &mut out,
        "Stale projects: cleanable, days unchanged, project",
        stale.collect(),
    );
    let experiments = a.stale_experiments.iter().map(|e| {
        format!(
            "{:>10}  {:>4}  {}",
            format_size(e.size),
            e.days_unwritten,
            e.path
        )
    });
    table(
        &mut out,
        "Stale experiments, a report only with no clean action because the match is by name: size, days unwritten, folder",
        experiments.collect(),
    );
    let failing = a.failing_rules.iter().map(|f| {
        format!(
            "{:>4}  {:>4}  {}  {}: {}",
            f.failures,
            f.cleanups,
            f.rule_id,
            f.last_error.as_deref().unwrap_or("no message"),
            f.last_path
        )
    });
    table(
        &mut out,
        "Failing rules: failures, cleanups, rule, last error",
        failing.collect(),
    );
    table(
        &mut out,
        "Recommendations",
        a.recommendations.iter().map(advice).collect(),
    );
    out
}

fn advice(r: &Recommendation) -> String {
    match r.kind {
        RecommendationKind::Regrowing => format!(
            "regrowing  {}: regrew {} after its last clean. Clean it on a schedule, or protect it.",
            r.subject,
            format_size(r.bytes)
        ),
        RecommendationKind::Failing => format!(
            "failing    rule {}: failed {} times. Check its errors above, and fix it with `dclean rules edit {}`.",
            r.subject, r.count, r.subject
        ),
        RecommendationKind::Stale => format!(
            "stale      {}: holds {} and did not change for {} days. Clean it.",
            r.subject,
            format_size(r.bytes),
            r.count
        ),
    }
}
