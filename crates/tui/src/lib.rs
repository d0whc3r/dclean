//! `dclean tui`: the terminal UI. It links `dclean-app` in process, as the Tauri shell does, and
//! gets the app events over the same channel as the keys.

mod apps;
mod model;
mod rules;
mod ui;

use std::io::{IsTerminal, stdin, stdout};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use std::{env, thread};

use anyhow::{Result, bail};
use dclean_app::{AnalysisFilter, App, AppError, HistoryFilter, edit_in_editor};
use dclean_core::{Config, Rule, all_rules, parse_rules, rule_toml};
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyEventKind,
};
use ratatui::crossterm::execute;
use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};

use model::{Action, Effect, Load, Loaded, Model};

/// The time between two ticks, which move the spinner and check the signals.
const TICK: Duration = Duration::from_millis(100);
/// Passive idle refresh interval for the disk meter (cached-mount `statvfs`, zero disk wear).
const DISK_POLL: Duration = Duration::from_secs(20);
/// How long the input thread waits for a key before it checks whether an editor runs.
const INPUT_POLL: Duration = Duration::from_millis(50);
/// The history rows to show.
const HISTORY_ROWS: u32 = 500;

enum Msg {
    Term(Event),
    App(dclean_app::Event),
    Loaded(Loaded),
}

/// Runs the TUI until the user quits or the process gets SIGTERM, SIGHUP, or SIGINT. Scans `root`,
/// or the first configured root, at the start.
// ponytail: the TUI owns its own App in process. A `--attach` mode that drives a running app
// over HTTP or the socket needs a second client of the same operations; add it then.
pub fn run(config: Config, dir: PathBuf, root: Option<String>, mouse: bool) -> Result<()> {
    if !stdout().is_terminal() {
        bail!("dclean tui needs a terminal: stdout is not a terminal");
    }
    if !stdin().is_terminal() {
        bail!("dclean tui needs a terminal: stdin is not a terminal");
    }
    let (tx, rx) = mpsc::channel();
    let events = tx.clone();
    let app = App::new(
        config,
        dir.clone(),
        Arc::new(move |e| {
            let _ = events.send(Msg::App(e));
        }),
    );
    let stop = Arc::new(AtomicBool::new(false));
    for signal in [SIGTERM, SIGHUP, SIGINT] {
        signal_hook::flag::register(signal, Arc::clone(&stop))?;
    }
    let no_color = env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty());
    let mut model = Model::new(app.get_state().root, !unicode(), !no_color);
    model.home = env::var("HOME").ok().filter(|h| h.len() > 1);
    if let Ok(rules) = all_rules(&dir.join("rules.d")) {
        model.command_only_rules = rules
            .into_iter()
            .filter(|r| r.command_only)
            .map(|r| r.id)
            .collect();
    }

    // ratatui::init enters the alternate screen and raw mode, and installs a panic hook that
    // restores the terminal.
    let mut terminal = ratatui::init();
    if mouse {
        execute!(stdout(), EnableMouseCapture)?;
        let restore = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let _ = execute!(stdout(), DisableMouseCapture);
            restore(info);
        }));
    }
    let keys = tx.clone();
    let input = Input {
        mouse,
        paused: Arc::new(AtomicBool::new(false)),
    };
    let paused = Arc::clone(&input.paused);
    thread::Builder::new()
        .name("dclean-tui-input".into())
        .spawn(move || {
            loop {
                // An editor owns the terminal: its keys are not for the TUI.
                if paused.load(Ordering::Relaxed) {
                    thread::sleep(INPUT_POLL);
                    continue;
                }
                match event::poll(INPUT_POLL) {
                    Ok(false) => continue,
                    Ok(true) => {}
                    Err(_) => break,
                }
                let Ok(e) = event::read() else { break };
                if keys.send(Msg::Term(e)).is_err() {
                    break;
                }
            }
        })?;
    model.scanning = true;
    perform(Effect::Scan(root), &app, &tx);
    perform(Effect::Load(Load::Disk), &app, &tx);
    perform(Effect::Load(Load::Trash), &app, &tx);
    let result = event_loop(&mut terminal, &mut model, &app, &rx, &tx, &stop, &input);
    if mouse {
        let _ = execute!(stdout(), DisableMouseCapture);
    }
    ratatui::restore();
    result
}

fn event_loop(
    terminal: &mut DefaultTerminal,
    model: &mut Model,
    app: &App,
    rx: &Receiver<Msg>,
    tx: &Sender<Msg>,
    stop: &AtomicBool,
    input: &Input,
) -> Result<()> {
    let mut dirty = true;
    let mut last_disk_poll = Instant::now();
    while !model.quit && !stop.load(Ordering::Relaxed) {
        if dirty {
            terminal.draw(|f| ui::render(f, model))?;
            dirty = false;
        }
        let action = match rx.recv_timeout(TICK) {
            Ok(Msg::Term(Event::Key(k))) if k.kind == KeyEventKind::Press => model.key(k),
            Ok(Msg::Term(Event::Mouse(m))) => model.mouse(m),
            Ok(Msg::Term(Event::Resize(..))) => {
                dirty = true;
                None
            }
            Ok(Msg::Term(_)) => None,
            Ok(Msg::App(e)) => Some(Action::App(e)),
            Ok(Msg::Loaded(l)) => {
                if matches!(l, Loaded::Disk(_)) {
                    last_disk_poll = Instant::now();
                }
                Some(Action::Loaded(l))
            }
            // Spinners tick at 100 ms; when idle, gently refresh the disk meter every DISK_POLL.
            Err(RecvTimeoutError::Timeout) => {
                if model.scanning || model.active_jobs() > 0 {
                    Some(Action::Tick)
                } else if last_disk_poll.elapsed() >= DISK_POLL {
                    last_disk_poll = Instant::now();
                    Some(Action::PollDisk)
                } else {
                    None
                }
            }
            Err(RecvTimeoutError::Disconnected) => break,
        };
        if let Some(action) = action {
            for effect in model.update(action) {
                match effect {
                    Effect::EditRule { id, clone } => {
                        let loaded = edit_rule(terminal, input, app, &id, clone)?;
                        let saved = matches!(loaded, Loaded::Info(_));
                        let _ = tx.send(Msg::Loaded(loaded));
                        if saved {
                            perform(Effect::Load(Load::Rules), app, tx);
                        }
                    }
                    effect => perform(effect, app, tx),
                }
            }
            dirty = true;
        }
    }
    Ok(())
}

/// Runs `effect` on a thread, so a slow operation does not freeze the screen. The result comes
/// back as [`Msg::Loaded`], and the jobs and the scan send their own events.
fn perform(effect: Effect, app: &App, tx: &Sender<Msg>) {
    let app = app.clone();
    let tx = tx.clone();
    let spawned = thread::Builder::new()
        .name("dclean-tui-effect".into())
        .spawn(move || {
            let send = |l: Loaded| {
                let _ = tx.send(Msg::Loaded(l));
            };
            let error = |e: dclean_app::AppError| send(Loaded::Error(e.message));
            match effect {
                Effect::Scan(root) => {
                    if let Err(e) = app.start_scan(root) {
                        error(e);
                        // The scan did not start: the state stops the spinner.
                        let _ = tx.send(Msg::App(dclean_app::Event::ScanFinished(app.get_state())));
                    }
                }
                Effect::CancelScan => app.cancel_scan(),
                Effect::Jobs(items) => drop(app.start_jobs(items)),
                Effect::CancelJob(id) => app.cancel_job(id).unwrap_or_else(error),
                Effect::SetRule(id, on) => {
                    after_rule_change(&app, app.set_rule_enabled(&id, on), &send);
                }
                Effect::ApproveRule(id) => after_rule_change(&app, app.approve_rule(&id), &send),
                Effect::DeleteRule(id) => after_rule_change(&app, app.delete_rule(&id), &send),
                Effect::TestRule(id) => match app.rule(&id).and_then(|rule| app.test_rule(&rule)) {
                    Ok(test) => send(Loaded::RuleTest(id, test)),
                    Err(e) => error(e),
                },
                // The event loop runs it: the editor needs the terminal.
                Effect::EditRule { .. } => {}
                Effect::Exclude(items) => {
                    for (path, kind) in items {
                        if let Err(e) = app.exclude_path(&path, kind) {
                            error(e);
                        }
                    }
                    [Load::Candidates, Load::Caches, Load::Rules]
                        .into_iter()
                        .for_each(|l| send(load(&app, l)));
                }
                Effect::PlanApp(id) => match app.plan_uninstall(&id) {
                    Ok(plan) => send(Loaded::Plan(plan)),
                    Err(e) => error(e),
                },
                Effect::Load(l) => send(load(&app, l)),
            }
        });
    if let Err(e) = spawned {
        eprintln!("dclean: cannot start a thread: {e}");
    }
}

/// Reads the rules and the candidates again after a rule change, or shows its error.
fn after_rule_change(app: &App, result: Result<(), AppError>, send: &dyn Fn(Loaded)) {
    match result {
        Ok(()) => [Load::Rules, Load::Candidates, Load::Caches]
            .into_iter()
            .for_each(|l| send(load(app, l))),
        Err(e) => send(Loaded::Error(e.message)),
    }
}

/// How the TUI reads the terminal.
struct Input {
    mouse: bool,
    /// True while an editor runs, so the input thread leaves the keys to it.
    paused: Arc<AtomicBool>,
}

/// Opens the rule `id` as TOML in the editor of the user and saves the result. A clone starts
/// with the id `<id>-copy`. An unchanged text saves nothing.
fn edit_rule(
    terminal: &mut DefaultTerminal,
    input: &Input,
    app: &App,
    id: &str,
    clone: bool,
) -> Result<Loaded> {
    let before = app.rule(id).and_then(|rule| {
        let rule = if clone {
            Rule {
                id: format!("{id}-copy"),
                ..rule
            }
        } else {
            rule
        };
        Ok(rule_toml(&rule)?)
    });
    let before = match before {
        Ok(text) => text,
        Err(e) => return Ok(Loaded::Error(e.message)),
    };
    input.paused.store(true, Ordering::Relaxed);
    // The input thread ends its poll before the editor reads the keys.
    thread::sleep(INPUT_POLL * 2);
    if input.mouse {
        execute!(stdout(), DisableMouseCapture)?;
    }
    ratatui::restore();
    let edited = edit_in_editor(&before, id);
    *terminal = ratatui::init();
    if input.mouse {
        execute!(stdout(), EnableMouseCapture)?;
    }
    input.paused.store(false, Ordering::Relaxed);
    terminal.clear()?;
    let saved = edited.and_then(|after| {
        if after == before {
            return Ok(Loaded::Error("no change, nothing saved".into()));
        }
        let mut rules = parse_rules(&after)?;
        if rules.len() != 1 {
            return Err(AppError::new("give one [[rule]]"));
        }
        let rule = rules.remove(0);
        app.save_rule(&rule)?;
        Ok(Loaded::Info(format!("saved the rule {}", rule.id)))
    });
    Ok(saved.unwrap_or_else(|e| Loaded::Error(e.message)))
}

fn load(app: &App, load: Load) -> Loaded {
    let filter = HistoryFilter {
        limit: Some(HISTORY_ROWS),
        ..HistoryFilter::default()
    };
    let loaded = match load {
        Load::Candidates => app.list_candidates().map(Loaded::Candidates),
        Load::Caches => app.list_caches().map(Loaded::Caches),
        Load::Rules => app.list_rules().map(Loaded::Rules),
        Load::History => app.history(&filter).map(Loaded::History),
        Load::Disk => app.disk_usage(None).map(Loaded::Disk),
        Load::Trash => Ok(Loaded::Trash(app.trash_status(false))),
        Load::Analysis => app.analysis(&AnalysisFilter::default()).map(|a| {
            Loaded::Stale(
                a.stale
                    .into_iter()
                    .map(|s| (s.project, u64::from(s.days_unchanged)))
                    .collect(),
            )
        }),
        Load::Children(node) => app.list_children(node).map(|c| Loaded::Children(node, c)),
        Load::Apps => Ok(Loaded::Apps(app.list_apps())),
        Load::AppSizes => Ok(Loaded::AppSizes(app.app_sizes())),
    };
    loaded.unwrap_or_else(|e| Loaded::Error(e.message))
}

/// Whether the terminal can draw Unicode box lines: a UTF-8 locale, and not the Linux console.
fn unicode() -> bool {
    let locale = ["LC_ALL", "LC_CTYPE", "LANG"]
        .iter()
        .find_map(|k| env::var(k).ok().filter(|v| !v.is_empty()))
        .unwrap_or_default()
        .to_uppercase();
    (locale.contains("UTF-8") || locale.contains("UTF8"))
        && env::var("TERM").map_or(true, |t| t != "linux")
}
