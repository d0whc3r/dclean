//! `dclean duplicates`: list the groups of duplicate files, and move the chosen copies to the Trash.

use std::io::IsTerminal;
use std::path::PathBuf;

use anyhow::{Result, bail};
use clap::Args;
use dclean_app::{
    App, DuplicatePhase, Duplicates, DuplicatesProgress, Event, JobAction, JobRequest, JobState,
};
use dclean_core::format_size;

use crate::cleanup::parse_size;
use crate::{absolute, confirm, err, print_json};

#[derive(Args)]
pub struct DuplicatesArgs {
    /// Folders to read. Defaults to the start folder of `dclean scan`.
    paths: Vec<PathBuf>,
    /// A folder to read whose copies are references: `--trash` never moves one. Repeat it for
    /// more folders.
    #[arg(long, value_name = "PATH")]
    reference: Vec<PathBuf>,
    /// Only the files of at least this size, such as 100K or 1G.
    #[arg(long, value_parser = parse_size, default_value = "1M")]
    min_size: u64,
    /// Move this member of a group to the Trash. Repeat it for more files. Each group keeps at
    /// least one copy.
    #[arg(long, value_name = "PATH")]
    trash: Vec<PathBuf>,
    /// Do not ask before the move.
    #[arg(long)]
    yes: bool,
    #[arg(long)]
    json: bool,
}

pub fn run(app: &App, args: DuplicatesArgs) -> Result<()> {
    let roots = args.paths.iter().map(|p| p.display().to_string()).collect();
    let references = args
        .reference
        .iter()
        .map(|p| p.display().to_string())
        .collect();
    let found = app.find_duplicates(roots, references, Some(args.min_size));
    if std::io::stderr().is_terminal() {
        eprint!("{CLEAR_LINE}");
    }
    let found = found.map_err(err)?;
    if args.trash.is_empty() {
        if args.json {
            return print_json(&found);
        }
        print_found(&found);
        return Ok(());
    }
    let paths = args
        .trash
        .iter()
        .map(|p| absolute(p))
        .collect::<Result<Vec<_>>>()?;
    let bytes: u64 = paths
        .iter()
        .filter_map(|p| {
            found
                .groups
                .iter()
                .find(|g| g.files.iter().any(|f| f.path.display().to_string() == *p))
        })
        .map(|g| g.len)
        .sum();
    if !args.json {
        for path in &paths {
            println_clean!("will move  {}", dclean_app::clean_line(path));
        }
    }
    let question = format!(
        "Move {} files ({}) to the Trash",
        paths.len(),
        format_size(bytes)
    );
    if !args.yes && !confirm(&question)? {
        bail!("nothing moved");
    }
    let requests = paths
        .into_iter()
        .map(|path| JobRequest {
            path,
            action: JobAction::Duplicate,
        })
        .collect();
    let ids: Vec<u32> = app.start_jobs(requests).iter().map(|j| j.id).collect();
    let jobs = app.wait_jobs(&ids, |j| {
        if args.json {
            return;
        }
        match &j.error {
            None => println_clean!("moved to the Trash  {}", dclean_app::clean_line(&j.path)),
            Some(e) => eprintln_clean!("{}: {e}", dclean_app::clean_line(&j.path)),
        }
    });
    if args.json {
        print_json(&serde_json::json!({ "duplicates": found, "jobs": jobs }))?;
    }
    let failed = jobs.iter().filter(|j| j.state != JobState::Done).count();
    if failed > 0 {
        bail!("{failed} of {} files failed", jobs.len());
    }
    Ok(())
}

/// Moves to the start of the line and erases it.
const CLEAR_LINE: &str = "\r\x1b[2K";

/// The emitter of the CLI: shows the progress of a duplicate find on one line of stderr when
/// stderr is a terminal, and ignores the other events.
pub fn show_progress(event: Event) {
    if let Event::DuplicatesProgress(p) = event
        && std::io::stderr().is_terminal()
    {
        eprint!("{CLEAR_LINE}{}", progress_line(&p));
    }
}

fn progress_line(p: &DuplicatesProgress) -> String {
    match p.phase {
        DuplicatePhase::Listing => {
            format!("Listing files: {} files, {}", p.files, format_size(p.bytes))
        }
        DuplicatePhase::Sizes => format!("Comparing the sizes of {} files", p.files),
        DuplicatePhase::Hashing => format!(
            "Hashing: {} of {} files, {} read, {} groups so far",
            p.files,
            p.total,
            format_size(p.bytes),
            p.groups
        ),
    }
}

fn print_found(found: &Duplicates) {
    let wasted: u64 = found
        .groups
        .iter()
        .map(|g| g.len * (g.files.len() as u64 - 1))
        .sum();
    println_clean!(
        "{} groups of duplicate files, {} to reclaim",
        found.groups.len(),
        format_size(wasted)
    );
    for group in &found.groups {
        println_clean!(
            "\n{} x {}  sha256 {}",
            format_size(group.len),
            group.files.len(),
            &group.hash[..12]
        );
        for file in &group.files {
            let role = if file.reference { "  (reference)" } else { "" };
            println_clean!(
                "  {}{role}",
                dclean_app::clean_line(&file.path.to_string_lossy())
            );
        }
    }
    if !found.hard_links.is_empty() {
        println_clean!("\nHard links (one copy on disk, no space to reclaim)");
        for set in &found.hard_links {
            println_clean!("\n{} x {}", format_size(set.len), set.paths.len());
            for path in &set.paths {
                println_clean!("  {}", dclean_app::clean_line(&path.to_string_lossy()));
            }
        }
    }
    if found.errors > 0 {
        eprintln_clean!("{} entries could not be read", found.errors);
    }
    if found.changed > 0 {
        eprintln_clean!("{} files changed while they were read", found.changed);
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser;
    use dclean_app::{DuplicatePhase, DuplicatesProgress};

    use super::progress_line;
    use crate::{Cli, Command};

    #[test]
    fn duplicates_progress_line_names_the_phase_and_counts() {
        let line = progress_line(&DuplicatesProgress {
            phase: DuplicatePhase::Hashing,
            files: 3,
            bytes: 2048,
            total: 10,
            groups: 1,
        });
        assert!(line.starts_with("Hashing: 3 of 10 files"), "{line}");
        assert!(line.ends_with("1 groups so far"), "{line}");
    }

    #[test]
    fn duplicates_args_parse() {
        let cli = Cli::try_parse_from([
            "dclean",
            "duplicates",
            "/a",
            "/b",
            "--reference",
            "/r",
            "--min-size",
            "10K",
            "--trash",
            "/a/x",
            "--trash",
            "/b/x",
            "--yes",
            "--json",
        ])
        .unwrap();
        let Command::Duplicates(args) = cli.command else {
            panic!("not the duplicates command");
        };
        assert_eq!(args.paths.len(), 2);
        assert_eq!(args.reference, [std::path::PathBuf::from("/r")]);
        assert_eq!(args.min_size, 10 * 1024);
        assert_eq!(args.trash.len(), 2);
        assert!(args.yes && args.json);

        let Command::Duplicates(args) = Cli::try_parse_from(["dclean", "duplicates"])
            .unwrap()
            .command
        else {
            panic!("not the duplicates command");
        };
        assert!(args.paths.is_empty() && args.trash.is_empty());
        assert_eq!(args.min_size, 1024 * 1024);
    }
}
