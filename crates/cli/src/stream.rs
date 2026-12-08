//! `dclean scan --stream`: the scan events as JSON lines on stdout.

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Result, anyhow};
use dclean_app::{App, Event, ScanOutcome, json_document};
use dclean_core::Config;

/// Scans `path` and prints each `scan_progress`, `scan_found`, and the last `scan_ended` event as
/// one line `{schema_version, type, data}`. Fails unless the scan finished.
pub fn scan(config: Config, dir: PathBuf, path: Option<String>) -> Result<()> {
    let app = App::new(
        config,
        dir,
        Arc::new(|event| {
            if matches!(
                event,
                Event::ScanProgress(_) | Event::ScanFound(_) | Event::ScanEnded(_)
            ) {
                print_line(&event);
            }
        }),
    );
    let handler = app.clone();
    if let Err(e) = crate::jobs::on_ctrl_c(move || handler.cancel_scan()) {
        eprintln_clean!("Ctrl-C cannot cancel the scan: {e}");
    }
    let result = app.scan(path);
    let mut state = app.get_state();
    if let Err(e) = &result
        && state.outcome.is_none()
    {
        // The scan did not start, so the app sent no end.
        state.outcome = Some(ScanOutcome::Failed);
        state.error = Some(e.message.clone());
        print_line(&Event::ScanEnded(state));
    }
    result.map(drop).map_err(|e| anyhow!(e.message))
}

fn print_line(event: &Event) {
    if let Ok(document) = json_document(event) {
        println!("{document}");
    }
}
