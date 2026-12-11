//! `dclean update`, which replaces this binary with the CLI of the latest GitHub release, and the
//! notice of a newer release after the other commands.

use std::fs;
use std::io::IsTerminal;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::Result;
use clap::Args;
use dclean_app::AppError;
use dclean_app::update::{current_version, install, latest_tag, newer_tag, tag_version};
use dclean_core::Config;

/// The least time between two checks of the notice.
const NOTICE_EVERY: Duration = Duration::from_secs(24 * 60 * 60);
/// The file in the config folder that holds the time of the last check of the notice, in seconds
/// since the Unix epoch.
const NOTICE_STAMP: &str = "update-check";

#[derive(Args)]
pub struct UpdateArgs {
    /// Only print the current and the latest version. Install nothing.
    #[arg(long)]
    check: bool,
}

pub fn run(args: UpdateArgs) -> Result<()> {
    let current = current_version();
    let tag = latest_tag().map_err(crate::err)?;
    let latest = tag_version(&tag).map_err(crate::err)?;
    if latest <= current {
        println_clean!("dclean {current} is the latest version.");
        return Ok(());
    }
    if args.check {
        println_clean!(
            "dclean {latest} is available. You have {current}. Run `dclean update` to install it."
        );
        return Ok(());
    }
    println_clean!("Downloading dclean {latest}");
    install(&tag).map_err(crate::err)?;
    println_clean!("Updated dclean from {current} to {latest}.");
    Ok(())
}

/// Prints one line on stderr when a newer release exists. It checks GitHub at most once in
/// [`NOTICE_EVERY`], only when `[update] auto` is on and stderr is a terminal, and never installs.
pub fn notice(config: &Config, dir: &Path) {
    if !config.update.auto || !std::io::stderr().is_terminal() {
        return;
    }
    if let Some(line) = notice_line(&dir.join(NOTICE_STAMP), SystemTime::now(), newer_tag) {
        eprintln_clean!("{line}");
    }
}

/// The notice, or `None` when the last check is recent, when no newer release exists, or when
/// the check fails: a failed check must not get in the way of the command.
fn notice_line(
    stamp: &Path,
    now: SystemTime,
    check: impl FnOnce() -> Result<Option<String>, AppError>,
) -> Option<String> {
    let now = now.duration_since(UNIX_EPOCH).ok()?.as_secs();
    let last = fs::read_to_string(stamp)
        .ok()
        .and_then(|text| text.trim().parse::<u64>().ok());
    if last.is_some_and(|last| now.saturating_sub(last) < NOTICE_EVERY.as_secs()) {
        return None;
    }
    // Written before the check, so a failed check also waits a day.
    if let Err(e) = fs::write(stamp, now.to_string()) {
        eprintln_clean!("dclean: cannot write {}: {e}", stamp.display());
        return None;
    }
    let tag = check().ok()??;
    let version = tag_version(&tag).ok()?;
    Some(format!("dclean {version} is available. Run dclean update."))
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    fn stamp(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "dclean-update-notice-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir.join(NOTICE_STAMP)
    }

    #[test]
    fn update_notice_checks_at_most_once_a_day() {
        let file = stamp("daily");
        let start = UNIX_EPOCH + Duration::from_secs(1_000_000);
        let checks = Cell::new(0);
        let check = || {
            checks.set(checks.get() + 1);
            Ok(Some("v99.0.0".to_owned()))
        };
        assert_eq!(
            notice_line(&file, start, check).as_deref(),
            Some("dclean 99.0.0 is available. Run dclean update.")
        );
        let hour_later = start + Duration::from_secs(3600);
        assert_eq!(notice_line(&file, hour_later, check), None);
        assert_eq!(checks.get(), 1);
        let day_later = start + NOTICE_EVERY;
        assert!(notice_line(&file, day_later, check).is_some());
        assert_eq!(checks.get(), 2);
        fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }

    #[test]
    fn update_notice_prints_nothing_for_a_failed_check_or_no_release() {
        let file = stamp("failed");
        let start = UNIX_EPOCH + Duration::from_secs(1_000_000);
        let failed = || Err(AppError::new("offline"));
        assert_eq!(notice_line(&file, start, failed), None);
        let later = start + NOTICE_EVERY;
        assert_eq!(notice_line(&file, later, || Ok(None)), None);
        fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }
}
