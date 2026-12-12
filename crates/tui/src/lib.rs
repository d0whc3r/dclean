//! `dclean tui`: the terminal UI. It links `dclean-app` in process, as the Tauri shell does, and
//! gets the app events over the same channel as the keys.

mod apps;
mod mcp;
mod model;
mod overview;
mod rules;
mod ui;
mod worktrees;

use std::io::{IsTerminal, Write, stdin, stdout};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use std::{env, thread};

use anyhow::{Result, bail};
use dclean_app::{AnalysisFilter, App, AppError, HistoryFilter, edit_in_editor};
use dclean_core::{Config, Rule, all_rules, parse_rules, rule_toml};
use ratatui::crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyEvent, KeyEventKind,
};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{EnterAlternateScreen, enable_raw_mode};
use ratatui::{DefaultTerminal, Frame};
use signal_hook::consts::{SIGINT, SIGTERM};

/// The signals that stop the TUI. Windows has no SIGHUP.
#[cfg(unix)]
const STOP_SIGNALS: [i32; 3] = [SIGTERM, signal_hook::consts::SIGHUP, SIGINT];
#[cfg(windows)]
const STOP_SIGNALS: [i32; 2] = [SIGTERM, SIGINT];

use model::{Action, CopyText, Effect, Load, Loaded, Model};

/// The time between two ticks, which move the spinner and check the signals.
const TICK: Duration = Duration::from_millis(100);
/// Passive idle refresh interval for the disk meter (cached-mount `statvfs`, zero disk wear).
const DISK_POLL: Duration = Duration::from_secs(20);
/// How long the input thread waits for a key before it checks whether an editor runs.
const INPUT_POLL: Duration = Duration::from_millis(50);
/// The history rows to show.
const HISTORY_ROWS: u32 = 500;
/// The recent calls of the MCP tab.
const MCP_ROWS: u32 = 50;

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
    let no_color = env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty());
    let mut session = Session::start(config, dir, root, !unicode(), !no_color);
    let stop = Arc::new(AtomicBool::new(false));
    for signal in STOP_SIGNALS {
        signal_hook::flag::register(signal, Arc::clone(&stop))?;
    }
    // ratatui::init enters the alternate screen and raw mode, and installs a panic hook that
    // restores the terminal.
    let mut terminal = ratatui::init();
    // Every failure after init goes through the restore below: a `?` here would leave the
    // terminal in raw mode on the alternate screen.
    let result = (|| {
        if mouse {
            execute!(stdout(), EnableMouseCapture)?;
            let restore = std::panic::take_hook();
            std::panic::set_hook(Box::new(move |info| {
                let _ = execute!(stdout(), DisableMouseCapture);
                restore(info);
            }));
        }
        let keys = session.tx.clone();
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
        event_loop(&mut terminal, &mut session, &stop, &input)
    })();
    if mouse {
        let _ = execute!(stdout(), DisableMouseCapture);
    }
    ratatui::restore();
    match result? {
        Some(exe) => Err(anyhow::anyhow!(
            dclean_app::update::restart(&exe, &[]).message
        )),
        None => Ok(()),
    }
}

/// The model of the TUI, the app that it drives, and the channel of their events. [`run`] feeds
/// it the terminal events; a test can feed it keys and draw it on a `TestBackend`.
pub struct Session {
    model: Model,
    app: App,
    rx: Receiver<Msg>,
    tx: Sender<Msg>,
}

impl Session {
    /// Starts the app on `config` and the config folder `dir`, and the scan of `root`, or of the
    /// first configured root. `ascii` draws plain lines; `color` allows colors.
    pub fn start(
        config: Config,
        dir: PathBuf,
        root: Option<String>,
        ascii: bool,
        color: bool,
    ) -> Self {
        let (tx, rx) = mpsc::channel();
        let events = tx.clone();
        let auto_update = config.update.auto;
        let rules_config = config.rules.clone();
        let app = App::new(
            config,
            dir.clone(),
            Arc::new(move |e| {
                let _ = events.send(Msg::App(e));
            }),
        );
        app.cache_scans_in(dclean_app::scan_cache_dir());
        let mut model = Model::new(app.get_state().root, ascii, color);
        model.home =
            Some(dclean_core::expand_home("~").display().to_string()).filter(|h| h.len() > 1);
        if let Ok(rules) = all_rules(&dir.join("rules.d"), &rules_config) {
            model.command_only_rules = rules
                .into_iter()
                .filter(|r| r.command_only)
                .map(|r| r.id)
                .collect();
        }
        model.config_dir = Some(dir);
        model.scanning = true;
        perform(Effect::Scan(root), &app, &tx);
        perform(Effect::Load(Load::Disk), &app, &tx);
        perform(Effect::Load(Load::Trash), &app, &tx);
        if auto_update {
            model.update_state = model::UpdateState::Automatic;
            perform(Effect::InstallUpdate, &app, &tx);
        }
        Self { model, app, rx, tx }
    }

    /// Applies a key press and starts its effects. Editing a rule needs the terminal of [`run`],
    /// so here it does nothing.
    pub fn key(&mut self, key: KeyEvent) {
        if let Some(action) = self.model.key(key) {
            for effect in self.model.update(action) {
                perform(effect, &self.app, &self.tx);
            }
        }
    }

    /// Waits up to `timeout` for one app event or load result and applies it. Returns false when
    /// none came.
    pub fn step(&mut self, timeout: Duration) -> bool {
        let action = match self.rx.recv_timeout(timeout) {
            Ok(Msg::App(e)) => Action::App(e),
            Ok(Msg::Loaded(l)) => Action::Loaded(l),
            Ok(Msg::Term(_)) => return true,
            Err(_) => return false,
        };
        for effect in self.model.update(action) {
            perform(effect, &self.app, &self.tx);
        }
        true
    }

    /// True while a scan or a cleanup job runs.
    pub fn busy(&self) -> bool {
        self.model.scanning || self.model.active_jobs() > 0
    }

    /// Draws the screen into `frame`.
    pub fn draw(&mut self, frame: &mut Frame) {
        ui::render(frame, &mut self.model);
    }
}

/// Returns the binary to restart into when the user pressed U after an update.
fn event_loop(
    terminal: &mut DefaultTerminal,
    session: &mut Session,
    stop: &AtomicBool,
    input: &Input,
) -> Result<Option<PathBuf>> {
    let Session { model, app, rx, tx } = session;
    let (app, rx, tx) = (&*app, &*rx, &*tx);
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
                let draft = match effect {
                    Effect::Restart => match app.ready_to_restart() {
                        Ok(exe) => return Ok(Some(exe)),
                        Err(e) => {
                            model.message = Some(format!("Cannot restart: {}", e.message));
                            continue;
                        }
                    },
                    Effect::Clipboard(text) => {
                        // ponytail: tmux and screen pass OSC 52 on only when set up for it; the
                        // file of the selection is the fallback.
                        let mut out = stdout();
                        let _ = out.write_all(osc52(&text).as_bytes());
                        let _ = out.flush();
                        continue;
                    }
                    Effect::NewRule(path) => app.rule_draft_from(&path),
                    Effect::EditRule { id, clone: true } => app.rule(&id).map(|rule| Rule {
                        id: format!("{id}-copy"),
                        ..rule
                    }),
                    Effect::EditRule { id, .. } => app.rule(&id),
                    effect => {
                        perform(effect, app, tx);
                        continue;
                    }
                };
                let loaded = edit_rule(terminal, input, app, draft)?;
                let saved = matches!(loaded, Loaded::Info(_));
                let _ = tx.send(Msg::Loaded(loaded));
                if saved {
                    perform(Effect::Load(Load::Rules), app, tx);
                }
            }
            dirty = true;
        }
    }
    Ok(None)
}

/// Runs `effect` on a thread, so a slow operation does not freeze the screen. The result comes
/// back as [`Msg::Loaded`], and the jobs and the scan send their own events.
fn perform(effect: Effect, app: &App, tx: &Sender<Msg>) {
    let app = app.clone();
    let update = effect == Effect::InstallUpdate;
    let result_tx = tx;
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
                        let _ = tx.send(Msg::App(dclean_app::Event::StateUpdated(app.get_state())));
                    }
                }
                Effect::CancelScan => app.cancel_scan(),
                Effect::StartApps => app.start_apps().unwrap_or_else(error),
                Effect::Jobs(items) => drop(app.start_jobs(items)),
                Effect::CancelJob(id) => app.cancel_job(id).unwrap_or_else(error),
                Effect::SetRule(id, on) => {
                    after_rule_change(&app, app.set_rule_enabled(&id, on), &send);
                }
                Effect::ApproveRule(id) => after_rule_change(&app, app.approve_rule(&id), &send),
                Effect::DeleteRule(id) => after_rule_change(&app, app.delete_rule(&id), &send),
                Effect::RuleDetails(id) => match app.rule_details(&id) {
                    Ok(details) => send(Loaded::RuleDetails(Box::new(details))),
                    Err(e) => error(e),
                },
                Effect::GitState(path) => match app.git_state(&path) {
                    Ok(state) => send(Loaded::GitState(path, state)),
                    Err(e) => {
                        // The read ended: the next one can start.
                        send(Loaded::GitState(path, None));
                        error(e);
                    }
                },
                Effect::TestRule(id) => match app.rule(&id).and_then(|rule| app.test_rule(&rule)) {
                    Ok(test) => send(Loaded::RuleTest(id, test)),
                    Err(e) => error(e),
                },
                // The event loop runs them: the editor and the clipboard need the terminal.
                Effect::EditRule { .. }
                | Effect::NewRule(_)
                | Effect::Restart
                | Effect::Clipboard(_) => {}
                Effect::Copy(text, paths, dir) => {
                    send(copy_selection(&app, text, &paths, dir.as_deref()));
                }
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
                Effect::SetMcp(config) => match app.set_mcp_config(config) {
                    Ok(()) => send(load(&app, Load::Mcp)),
                    Err(e) => error(e),
                },
                Effect::MeasureSelection(requests) => match app.measure_plan(&requests) {
                    Ok(size) => send(Loaded::Selection(requests, size)),
                    Err(e) => error(e),
                },
                Effect::InstallUpdate => {
                    send(Loaded::Update(app.install_update().map_err(|e| e.message)))
                }
                Effect::Load(l) => send(load(&app, l)),
            }
        });
    if let Err(e) = spawned {
        if update {
            let _ = result_tx.send(Msg::Loaded(Loaded::Update(Err(e.to_string()))));
        }
        eprintln!("dclean: cannot start a thread: {e}");
    }
}

// ponytail: the largest text for OSC 52 is the cap of tmux and hterm (100,000 base64 characters).
// Terminals differ: some take more, some take less. Make it a setting if a user needs another cap.
/// The largest text, in bytes, that the TUI sends with OSC 52.
const MAX_OSC52_BYTES: usize = 74_994;

/// The `text` of the candidates at `paths`, and the status line that says where it went. With
/// `dir`, the text also goes to a file there, because some terminals ignore OSC 52.
fn copy_selection(app: &App, text: CopyText, paths: &[String], dir: Option<&Path>) -> Loaded {
    let export = match app.export_selection(paths) {
        Ok(export) => export,
        Err(e) => return Loaded::Error(e.message),
    };
    let (text, what, name) = match text {
        CopyText::Prompt => (
            export.prompt,
            "the prompt for an agent",
            "selection-prompt.txt",
        ),
        CopyText::Paths => (export.paths, "the list of paths", "selection-paths.txt"),
    };
    let too_large = text.len() > MAX_OSC52_BYTES;
    // The path of the file comes first, so a narrow status line still shows it.
    let mut message = match (dir, too_large) {
        (Some(dir), _) => {
            let file = dir.join(name);
            let written = std::fs::create_dir_all(dir)
                .and_then(|()| dclean_app::write_private(&file, text.as_bytes()));
            match (written, too_large) {
                (Ok(()), false) => {
                    format!("wrote {what} to {} and copied it (OSC 52)", file.display())
                }
                (Ok(()), true) => {
                    format!("too large for OSC 52; wrote {what} to {}", file.display())
                }
                (Err(e), false) => format!(
                    "copied {what} (OSC 52); cannot write {}: {e}",
                    file.display()
                ),
                (Err(e), true) => {
                    format!("too large for OSC 52; cannot write {}: {e}", file.display())
                }
            }
        }
        (None, false) => format!("copied {what} (OSC 52)"),
        (None, true) => format!("{what} is too large for OSC 52"),
    };
    if export.left_out > 0 {
        message.push_str(&format!(
            "; left out {}: the name is not valid UTF-8 or holds a control character",
            export.left_out
        ));
    }
    if too_large {
        return Loaded::Info(message);
    }
    Loaded::Copied { text, message }
}

/// The OSC 52 sequence that puts `text` on the clipboard of the terminal.
fn osc52(text: &str) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::from("\u{1b}]52;c;");
    for chunk in text.as_bytes().chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = u32::from(b[0]) << 16 | u32::from(b[1]) << 8 | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(ALPHABET[(n >> (18 - 6 * i) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out.push('\u{7}');
    out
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

/// Opens `draft` as TOML in the editor of the user and saves the result: an existing rule, its
/// clone, or a new rule from a folder. An unchanged or empty text saves nothing.
fn edit_rule(
    terminal: &mut DefaultTerminal,
    input: &Input,
    app: &App,
    draft: Result<Rule, AppError>,
) -> Result<Loaded> {
    let (before, id) = match draft.and_then(|rule| Ok((rule_toml(&rule)?, rule.id))) {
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
    let edited = edit_in_editor(&before, &id);
    // Not `ratatui::init`: it adds a panic hook on each call, and `run` already added one.
    enable_raw_mode()?;
    execute!(stdout(), EnterAlternateScreen)?;
    if input.mouse {
        execute!(stdout(), EnableMouseCapture)?;
    }
    input.paused.store(false, Ordering::Relaxed);
    terminal.clear()?;
    let saved = edited.and_then(|after| {
        if after == before || after.trim().is_empty() {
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

/// `(node, size)` of `node` and of each folder above it, read from the tree of the last scan.
fn crumb_sizes(app: &App, node: u32) -> Result<Vec<(u32, u64)>, AppError> {
    let mut path = PathBuf::new();
    app.node_path(node)?
        .into_iter()
        .map(|crumb| {
            path.push(&crumb.name);
            let entry = app.entry_at(&path.display().to_string())?;
            Ok((crumb.node, entry.size))
        })
        .collect()
}

fn load(app: &App, load: Load) -> Loaded {
    let filter = HistoryFilter {
        limit: Some(HISTORY_ROWS),
        ..HistoryFilter::default()
    };
    let loaded = match load {
        Load::Candidates => app.list_candidates().map(Loaded::Candidates),
        Load::Caches => app.list_caches().map(Loaded::Caches),
        Load::Worktrees => Ok(Loaded::Worktrees(app.list_worktrees())),
        Load::WorktreePrs => app.check_worktree_prs().map(Loaded::Worktrees),
        Load::Volumes => dclean_app::list_volumes().map(Loaded::Volumes),
        Load::Rules => app.list_rules().map(Loaded::Rules),
        Load::History => app.history(&filter).map(Loaded::History),
        Load::Disk => app.disk_usage(None).map(Loaded::Disk),
        Load::Trash => Ok(Loaded::Trash(app.trash_status(false))),
        Load::Analysis => app
            .analysis(&AnalysisFilter::default())
            .map(|a| Loaded::Analysis(Box::new(a))),
        Load::Alerts => app.check_alerts(None).map(Loaded::Alerts),
        Load::Children(node) => app.list_children(node).map(|c| Loaded::Children(node, c)),
        Load::Crumbs(node) => crumb_sizes(app, node).map(Loaded::Crumbs),
        Load::Mcp => app.mcp_stats().and_then(|stats| {
            Ok(Loaded::Mcp(Box::new(mcp::McpPage {
                status: app.mcp_status(),
                stats,
                calls: app.mcp_calls(MCP_ROWS)?,
            })))
        }),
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

#[cfg(test)]
mod tests {
    use super::*;
    use dclean_core::Method;

    #[test]
    fn tui_copies_selection_to_a_file_only_when_it_is_too_large_for_osc52() {
        let dir = env::temp_dir().join(format!("dclean-tui-osc52-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("big/target")).unwrap();
        std::fs::write(dir.join("big/huge.mark"), "").unwrap();
        std::fs::create_dir_all(dir.join("small/target")).unwrap();
        std::fs::write(dir.join("small/tiny.mark"), "").unwrap();
        std::fs::create_dir_all(dir.join("config/rules.d")).unwrap();
        let long = "x".repeat(MAX_OSC52_BYTES);
        std::fs::write(
            dir.join("config/rules.d/sizes.toml"),
            format!(
                "[[rule]]\nid = \"huge\"\nname = \"Huge\"\nsafety = \"safe\"\n\
                 markers = [\"huge.mark\"]\ndirs = [\"target\"]\nclean_cmd = \"{long}\"\n\n\
                 [[rule]]\nid = \"tiny\"\nname = \"Tiny\"\nsafety = \"safe\"\n\
                 markers = [\"tiny.mark\"]\ndirs = [\"target\"]\n"
            ),
        )
        .unwrap();
        let app = App::new(Config::default(), dir.join("config"), Arc::new(|_| {}));
        let add = |p: &str| {
            app.add_candidate(&dir.join(p).display().to_string())
                .unwrap()
                .path
        };
        let (big, small) = (add("big/target"), add("small/target"));
        let out = dir.join("out");
        let large = copy_selection(&app, CopyText::Prompt, &[big], Some(&out));
        let file_len = std::fs::metadata(out.join("selection-prompt.txt")).map(|m| m.len());
        let fits = copy_selection(
            &app,
            CopyText::Paths,
            std::slice::from_ref(&small),
            Some(&out),
        );
        std::fs::remove_dir_all(&dir).unwrap();

        let file = out.join("selection-prompt.txt").display().to_string();
        match large {
            Loaded::Info(message) => assert_eq!(
                message,
                format!("too large for OSC 52; wrote the prompt for an agent to {file}")
            ),
            other => panic!("expected no OSC 52 for a large text: {other:?}"),
        }
        assert!(file_len.unwrap() > MAX_OSC52_BYTES as u64);
        match fits {
            Loaded::Copied { text, .. } => assert_eq!(text, format!("{small}\n")),
            other => panic!("expected OSC 52 for a small text: {other:?}"),
        }
    }

    #[test]
    fn tui_copies_selection_as_osc52_in_base64() {
        assert_eq!(osc52(""), "\u{1b}]52;c;\u{7}");
        assert_eq!(osc52("f"), "\u{1b}]52;c;Zg==\u{7}");
        assert_eq!(osc52("fo"), "\u{1b}]52;c;Zm8=\u{7}");
        assert_eq!(osc52("foobar"), "\u{1b}]52;c;Zm9vYmFy\u{7}");
        assert_eq!(osc52("/a b/é\n"), "\u{1b}]52;c;L2EgYi/DqQo=\u{7}");
    }

    #[test]
    fn tui_job_sizes_crumb_sizes_follow_a_delete() {
        let dir = env::temp_dir().join(format!("dclean-tui-crumbs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("web/node_modules/dep")).unwrap();
        std::fs::write(dir.join("web/package.json"), "{}").unwrap();
        std::fs::write(dir.join("web/node_modules/dep/a.js"), vec![1u8; 32 * 1024]).unwrap();
        let app = App::new(Config::default(), dir.join("config"), Arc::new(|_| {}));
        app.scan(Some(dir.display().to_string())).unwrap();
        let web = app.list_children(0).unwrap();
        let web = web.iter().find(|e| e.name == "web").unwrap();
        let before = crumb_sizes(&app, web.node).unwrap();
        let candidate = app.list_candidates().unwrap().remove(0);

        app.clean(std::slice::from_ref(&candidate.path), Method::Delete);
        let after = crumb_sizes(&app, web.node).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!(before[1], (web.node, web.size));
        let lower: Vec<(u32, u64)> = before
            .iter()
            .map(|&(node, size)| (node, size - candidate.size))
            .collect();
        assert_eq!(after, lower);
    }
}
