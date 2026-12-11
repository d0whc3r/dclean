//! Shared grouping, filtering, and size/age parsing for `dclean scan` and `dclean clean`.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::UNIX_EPOCH;

use clap::{Args, ValueEnum};
use dclean_app::Candidate;
use dclean_core::{Safety, SizeNote, format_size};
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum GroupBy {
    /// Group candidates by project: the Git repository with its checkouts, else the folder of the
    /// marker, else the parent folder.
    Project,
    /// Group candidates by ecosystem (rust, js, python, ...).
    Ecosystem,
    /// Group candidates by rule / artifact kind.
    Rule,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum SafetyArg {
    Safe,
    Caution,
    Dangerous,
}

impl From<SafetyArg> for Safety {
    fn from(value: SafetyArg) -> Self {
        match value {
            SafetyArg::Safe => Safety::Safe,
            SafetyArg::Caution => Safety::Caution,
            SafetyArg::Dangerous => Safety::Dangerous,
        }
    }
}

#[derive(Clone, Debug, Default, Args)]
pub struct FilterArgs {
    /// Only include candidates with these safety levels (repeatable or comma-separated).
    #[arg(long, value_enum, value_delimiter = ',')]
    pub safety: Vec<SafetyArg>,
    /// Only include candidates from these ecosystems (repeatable or comma-separated).
    #[arg(long, value_delimiter = ',')]
    pub ecosystem: Vec<String>,
    /// Only include candidates at least this large (e.g. `100M`, `1G`, `500MiB`, or bytes).
    #[arg(long, value_parser = parse_size)]
    pub min_size: Option<u64>,
    /// Only include candidates untouched for at least this duration (e.g. `30d`, `24h`).
    #[arg(long, value_parser = parse_age)]
    pub older_than: Option<u64>,
}

/// Parses an age such as `30d` into the Unix time that long ago, in seconds.
pub fn parse_age(text: &str) -> Result<u64, String> {
    let split = text
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(text.len());
    let (number, unit) = text.split_at(split);
    let number: u64 = number
        .parse()
        .map_err(|_| format!("{text}: start with a number, for example 30d"))?;
    let seconds = match unit {
        "s" => 1,
        "m" => 60,
        "h" => 3600,
        "d" => 86_400,
        _ => return Err(format!("{text}: end with s, m, h, or d")),
    };
    let now = std::time::SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    Ok(now.saturating_sub(number.saturating_mul(seconds)))
}

/// Parses a human-readable byte size such as `100M`, `1GiB`, `512K`, or plain bytes `1024`.
pub fn parse_size(text: &str) -> Result<u64, String> {
    let trimmed = text.trim();
    let split = trimmed
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(trimmed.len());
    let (number, unit) = trimmed.split_at(split);
    let number: u64 = number
        .parse()
        .map_err(|_| format!("{text}: start with a number, for example 100M"))?;
    let mult: u64 = match unit.trim().to_ascii_lowercase().as_str() {
        "" | "b" => 1,
        "k" | "kb" | "kib" => 1024,
        "m" | "mb" | "mib" => 1024 * 1024,
        "g" | "gb" | "gib" => 1024 * 1024 * 1024,
        "t" | "tb" | "tib" => 1024 * 1024 * 1024 * 1024,
        _ => return Err(format!("{text}: unknown size unit (use B, K, M, G, or T)")),
    };
    number
        .checked_mul(mult)
        .ok_or_else(|| format!("{text}: size is too large"))
}

fn newest_mtime_secs(candidate: &Candidate) -> Option<u64> {
    let mtime = |p: &Path| {
        std::fs::symlink_metadata(p)
            .ok()?
            .modified()
            .ok()?
            .duration_since(UNIX_EPOCH)
            .ok()
            .map(|d| d.as_secs())
    };
    let mut newest = mtime(Path::new(&candidate.path));
    if let (Some(project), Some(marker)) = (&candidate.project, &candidate.marker) {
        let marker_time = mtime(&Path::new(project).join(marker));
        newest = newest.max(marker_time);
    }
    newest
}

/// Filters `candidates` in place according to `filters`.
pub fn apply_filters(candidates: Vec<Candidate>, filters: &FilterArgs) -> Vec<Candidate> {
    let safeties: Vec<Safety> = filters.safety.iter().copied().map(Safety::from).collect();
    let ecosystems: Vec<String> = filters
        .ecosystem
        .iter()
        .map(|e| e.to_ascii_lowercase())
        .collect();
    candidates
        .into_iter()
        .filter(|c| {
            if !safeties.is_empty() && !safeties.contains(&c.safety) {
                return false;
            }
            if !ecosystems.is_empty() && !ecosystems.contains(&c.ecosystem.to_ascii_lowercase()) {
                return false;
            }
            if let Some(min) = filters.min_size
                && c.size < min
            {
                return false;
            }
            if let Some(cutoff) = filters.older_than {
                let Some(mtime) = newest_mtime_secs(c) else {
                    return false;
                };
                if mtime > cutoff {
                    return false;
                }
            }
            true
        })
        .collect()
}

#[derive(Debug, Clone, Serialize)]
pub struct SafetyCounts {
    pub safe: usize,
    pub caution: usize,
    pub dangerous: usize,
}

/// The candidates of one checkout (main or linked worktree) in a project group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CheckoutTotal {
    pub path: String,
    pub total_bytes: u64,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct CandidateGroup {
    pub key: String,
    pub label: String,
    pub total_bytes: u64,
    pub count: usize,
    pub safety: SafetyCounts,
    /// By project with Git: each checkout with its totals, in the order found.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub checkouts: Vec<CheckoutTotal>,
    pub candidates: Vec<Candidate>,
}

/// Groups `candidates` by `mode`, sorted by aggregate size descending.
pub fn group_candidates(candidates: &[Candidate], mode: GroupBy) -> Vec<CandidateGroup> {
    let mut map: BTreeMap<String, CandidateGroup> = BTreeMap::new();
    for c in candidates {
        let (key, label) = match mode {
            GroupBy::Project => {
                let key = c.group.key.display().to_string();
                let label = format!("{} ({key})", c.group.name);
                (key, label)
            }
            GroupBy::Ecosystem => (c.ecosystem.clone(), c.ecosystem.clone()),
            GroupBy::Rule => (c.rule_id.clone(), c.rule_name.clone()),
        };
        let entry = map.entry(key.clone()).or_insert_with(|| CandidateGroup {
            key,
            label,
            total_bytes: 0,
            count: 0,
            safety: SafetyCounts {
                safe: 0,
                caution: 0,
                dangerous: 0,
            },
            checkouts: Vec::new(),
            candidates: Vec::new(),
        });
        if mode == GroupBy::Project
            && let Some(checkout) = &c.group.checkout
        {
            let path = checkout.display().to_string();
            let at = match entry.checkouts.iter().position(|k| k.path == path) {
                Some(at) => at,
                None => {
                    entry.checkouts.push(CheckoutTotal {
                        path,
                        total_bytes: 0,
                        count: 0,
                    });
                    entry.checkouts.len() - 1
                }
            };
            entry.checkouts[at].total_bytes += c.size;
            entry.checkouts[at].count += 1;
        }
        entry.total_bytes = entry.total_bytes.saturating_add(c.size);
        entry.count += 1;
        match c.safety {
            Safety::Safe => entry.safety.safe += 1,
            Safety::Caution => entry.safety.caution += 1,
            Safety::Dangerous => entry.safety.dangerous += 1,
        }
        entry.candidates.push(c.clone());
    }
    let mut groups: Vec<CandidateGroup> = map.into_values().collect();
    groups.sort_by(|a, b| {
        b.total_bytes
            .cmp(&a.total_bytes)
            .then_with(|| a.label.cmp(&b.label))
    });
    groups
}

/// `bytes` with a `~` before it when it is an estimate.
pub fn approx_size(bytes: u64, estimated: bool) -> String {
    format!("{}{}", if estimated { "~" } else { "" }, format_size(bytes))
}

/// The header of [`size_columns`].
pub fn size_header() -> String {
    format!("{:>10} {:>10} {:>11}", "disk", "logical", "reclaim")
}

/// The disk usage, logical size, and reclaimable bytes of `c`.
pub fn size_columns(c: &Candidate) -> String {
    format!(
        "{:>10} {:>10} {:>11}",
        format_size(c.size),
        format_size(c.logical_bytes),
        approx_size(c.reclaimable_bytes, c.estimated)
    )
}

/// Prints one line per note: `~ estimate: <reason>` for a note that makes the sizes an estimate.
pub fn print_size_notes(notes: &[SizeNote]) {
    for &note in notes {
        let label = if note.is_estimate() {
            "~ estimate"
        } else {
            "note"
        };
        println_clean!("{label}: {}", note.reason());
    }
}

/// Prints the free space of each volume now and after the cleanup of the dry run, and the
/// items whose volume is unknown. A move to the Trash keeps its bytes on the disk.
pub fn print_free_after(free: &dclean_app::FreeAfter) {
    for v in &free.volumes {
        let mut line = format!(
            "free on {}: {} now, {} after",
            dclean_app::clean_line(&v.mount),
            format_size(v.free_bytes),
            format_size(v.free_after)
        );
        if v.trashed > 0 {
            line.push_str(&format!(
                "; {} moved to the Trash ({}): frees space when the Trash is emptied",
                v.trashed,
                format_size(v.trashed_bytes)
            ));
        }
        println_clean!("{line}");
    }
    for path in &free.left_out {
        println_clean!(
            "left out {}: the volume is unknown",
            dclean_app::clean_line(path)
        );
    }
}

/// Prints grouped candidates in human-readable text format.
pub fn print_groups(groups: &[CandidateGroup]) {
    for group in groups {
        let mut parts = Vec::new();
        if group.safety.safe > 0 {
            parts.push(format!("{} safe", group.safety.safe));
        }
        if group.safety.caution > 0 {
            parts.push(format!("{} caution", group.safety.caution));
        }
        if group.safety.dangerous > 0 {
            parts.push(format!("{} dangerous", group.safety.dangerous));
        }
        println_clean!(
            "{:>10}  {} ({} {}, {})",
            format_size(group.total_bytes),
            group.label,
            group.count,
            if group.count == 1 { "item" } else { "items" },
            parts.join(", ")
        );
        let line = |c: &Candidate, indent: &str| {
            println_clean!(
                "{indent}{:>10}  {:<9} {:<14} {}",
                format_size(c.size),
                format!("{:?}", c.safety).to_lowercase(),
                c.rule_id,
                dclean_app::clean_line(&c.path)
            );
        };
        for k in &group.checkouts {
            println_clean!(
                "  {:>10}  checkout {} ({} {})",
                format_size(k.total_bytes),
                dclean_app::clean_line(&k.path),
                k.count,
                if k.count == 1 { "item" } else { "items" },
            );
            let in_checkout = |c: &&Candidate| {
                c.group.checkout.as_ref().map(|p| p.display().to_string()) == Some(k.path.clone())
            };
            group
                .candidates
                .iter()
                .filter(in_checkout)
                .for_each(|c| line(c, "    "));
        }
        let loose = |c: &&Candidate| c.group.checkout.is_none() || group.checkouts.is_empty();
        group
            .candidates
            .iter()
            .filter(loose)
            .for_each(|c| line(c, "  "));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dclean_app::{GroupSource, ProjectGroup};

    fn sample(path: &str, rule_id: &str, ecosystem: &str, safety: Safety, size: u64) -> Candidate {
        Candidate {
            path: path.into(),
            size,
            logical_bytes: size,
            reclaimable_bytes: size,
            estimated: false,
            size_notes: Vec::new(),
            rule_id: rule_id.into(),
            rule_name: rule_id.into(),
            ecosystem: ecosystem.into(),
            safety,
            marker: None,
            clean_cmd: None,
            docs_url: None,
            manual_cmd: None,
            items: Vec::new(),
            restore: "rebuild".into(),
            report_only: false,
            project: Path::new(path)
                .parent()
                .and_then(|p| p.to_str())
                .map(ToOwned::to_owned),
            group: ProjectGroup {
                key: Path::new(path).parent().unwrap().into(),
                name: String::new(),
                source: GroupSource::Marker,
                checkout: None,
                reason: None,
            },
            guard: None,
        }
    }

    /// `sample` in the checkout `checkout` of the Git repository `repo`.
    fn in_repo(path: &str, repo: &str, checkout: &str, size: u64) -> Candidate {
        let mut c = sample(path, "node", "js", Safety::Safe, size);
        c.group = ProjectGroup {
            key: repo.into(),
            name: "app".into(),
            source: GroupSource::Git,
            checkout: Some(checkout.into()),
            reason: None,
        };
        c
    }

    #[test]
    fn project_group_cli_totals_the_repository_and_each_checkout() {
        let items = vec![
            in_repo("/w/app/web/node_modules", "/w/app", "/w/app", 500),
            in_repo("/t/feature/node_modules", "/w/app", "/t/feature", 300),
            in_repo("/w/app/api/node_modules", "/w/app", "/w/app", 100),
            sample("/w/other/node_modules", "node", "js", Safety::Safe, 50),
        ];

        let groups = group_candidates(&items, GroupBy::Project);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].key, "/w/app");
        assert_eq!(groups[0].label, "app (/w/app)");
        assert_eq!((groups[0].total_bytes, groups[0].count), (900, 3));
        assert_eq!(
            groups[0].checkouts,
            [
                CheckoutTotal {
                    path: "/w/app".into(),
                    total_bytes: 600,
                    count: 2
                },
                CheckoutTotal {
                    path: "/t/feature".into(),
                    total_bytes: 300,
                    count: 1
                },
            ]
        );
        assert!(groups[1].checkouts.is_empty(), "no checkout without Git");
        assert!(
            group_candidates(&items, GroupBy::Rule)[0]
                .checkouts
                .is_empty()
        );
    }

    #[test]
    fn parse_size_handles_units_and_rejects_invalid() {
        assert_eq!(parse_size("512").unwrap(), 512);
        assert_eq!(parse_size("10K").unwrap(), 10 * 1024);
        assert_eq!(parse_size("100M").unwrap(), 100 * 1024 * 1024);
        assert_eq!(parse_size("2GiB").unwrap(), 2 * 1024 * 1024 * 1024);
        assert!(parse_size("abc").is_err());
        assert!(parse_size("10X").is_err());
    }

    #[test]
    fn group_candidates_aggregates_by_project_ecosystem_and_rule() {
        let items = vec![
            sample("/w/app/node_modules", "node", "js", Safety::Safe, 500),
            sample("/w/app/.next", "nextjs", "js", Safety::Caution, 300),
            sample("/w/api/target", "cargo", "rust", Safety::Safe, 900),
        ];

        let by_project = group_candidates(&items, GroupBy::Project);
        assert_eq!(by_project.len(), 2);
        assert_eq!(by_project[0].key, "/w/api");
        assert_eq!(by_project[0].total_bytes, 900);
        assert_eq!(by_project[1].key, "/w/app");
        assert_eq!(by_project[1].total_bytes, 800);
        assert_eq!(by_project[1].safety.safe, 1);
        assert_eq!(by_project[1].safety.caution, 1);

        let by_eco = group_candidates(&items, GroupBy::Ecosystem);
        assert_eq!(by_eco.len(), 2);
        assert_eq!(by_eco[0].key, "rust");
        assert_eq!(by_eco[1].key, "js");

        let by_rule = group_candidates(&items, GroupBy::Rule);
        assert_eq!(by_rule.len(), 3);
    }

    #[test]
    fn apply_filters_matches_safety_ecosystem_and_min_size() {
        let items = vec![
            sample("/w/app/node_modules", "node", "js", Safety::Safe, 500),
            sample("/w/app/.next", "nextjs", "js", Safety::Caution, 300),
            sample("/w/api/target", "cargo", "rust", Safety::Safe, 900),
        ];

        let filtered = apply_filters(
            items,
            &FilterArgs {
                safety: vec![SafetyArg::Safe],
                ecosystem: vec!["rust".into()],
                min_size: Some(600),
                older_than: None,
            },
        );
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].path, "/w/api/target");
    }
}
