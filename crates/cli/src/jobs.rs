//! `dclean clean --jobs N`: the cleanups as jobs of the job registry of [`App`].

use std::thread;

use dclean_app::{App, Job, JobAction, JobRequest, JobState};
use dclean_core::format_size;

/// Runs the job requests, for example `--prefer-command` mixing `Command` and `Trash`, at most
/// `limit` at once, and prints each job as it ends when `verbose` is true. Returns the ended jobs.
pub fn run_requests(app: &App, requests: Vec<JobRequest>, limit: usize, verbose: bool) -> Vec<Job> {
    app.set_job_limit(limit);
    if let Err(e) = cancel_on_ctrl_c(app.clone()) {
        eprintln_clean!("Ctrl-C cannot cancel the jobs: {e}");
    }
    let ids: Vec<u32> = app.start_jobs(requests).iter().map(|j| j.id).collect();
    app.wait_jobs(&ids, |job| {
        if verbose {
            print(job);
        }
    })
}

fn print(job: &Job) {
    for line in &job.output {
        println_clean!("{line}");
    }
    match (job.state, &job.error) {
        (JobState::Done, _) => {
            if matches!(
                job.action,
                JobAction::Trash | JobAction::Uninstall | JobAction::Duplicate
            ) {
                println_clean!(
                    "moved {} to Trash (pending empty)  {}",
                    format_size(job.freed_bytes),
                    dclean_app::clean_line(&job.path)
                );
            } else {
                println_clean!(
                    "freed {}  {}",
                    format_size(job.freed_bytes),
                    dclean_app::clean_line(&job.path)
                );
            }
        }
        (JobState::Cancelled, _) => {
            eprintln_clean!("{}: cancelled", dclean_app::clean_line(&job.path))
        }
        (_, error) => eprintln_clean!(
            "{}: {}",
            dclean_app::clean_line(&job.path),
            error.as_deref().unwrap_or("failed")
        ),
    }
}

/// On Ctrl-C, cancels the queued jobs; from the second Ctrl-C on, also the running clean
/// commands. A running trash or delete ends by itself. The handler is in place on return.
fn cancel_on_ctrl_c(app: App) -> std::io::Result<()> {
    let mut first = true;
    on_ctrl_c(move || {
        for job in app.list_jobs() {
            let stop = job.state == JobState::Queued
                || (!first && job.state == JobState::Running && job.action == JobAction::Command);
            if stop {
                let _ = app.cancel_job(job.id);
            }
        }
        eprintln_clean!(
            "{}",
            if first {
                "cancelled the queued jobs; the running jobs end by themselves. Press Ctrl-C again to stop the running clean commands."
            } else {
                "stopping the running clean commands"
            }
        );
        first = false;
    })
}

/// Calls `each` on a thread at each Ctrl-C. The handler is in place on return.
pub fn on_ctrl_c(mut each: impl FnMut() + Send + 'static) -> std::io::Result<()> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let mut interrupts = {
        let _context = runtime.enter();
        #[cfg(unix)]
        let interrupts = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::interrupt())?;
        #[cfg(windows)]
        let interrupts = tokio::signal::windows::ctrl_c()?;
        interrupts
    };
    thread::Builder::new()
        .name("dclean-ctrl-c".into())
        .spawn(move || {
            while runtime.block_on(interrupts.recv()).is_some() {
                each();
            }
        })?;
    Ok(())
}
