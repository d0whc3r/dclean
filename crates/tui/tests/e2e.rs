//! End-to-end tests of the TUI: a real `dclean_app::App` scans a project fixture, the test
//! presses the keys, and it reads the screen from a `TestBackend` and the files from the disk.
//!
//! Each test runs again in a child process of this binary, with `HOME` and the XDG folders in
//! a new temporary folder, so it never reads or changes the files of the user.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use std::{env, fs, process};

use dclean_core::Config;
use dclean_tui::Session;
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent};

/// Set in the child process: the temporary home folder.
const CHILD: &str = "DCLEAN_TUI_E2E_HOME";
/// The most app messages a test waits for before it fails.
const MAX_STEPS: usize = 300;
const STEP: Duration = Duration::from_millis(100);

/// Runs `test` with a temporary home folder, in a child process that has it as `HOME`.
fn isolated(name: &str, test: fn(&Path)) {
    if let Some(home) = env::var_os(CHILD) {
        test(Path::new(&home));
        return;
    }
    let home = env::temp_dir().join(format!("dclean-tui-e2e-{}-{name}", process::id()));
    fs::create_dir_all(&home).expect("the temporary home");
    let home = dunce::canonicalize(&home).expect("the temporary home");
    let out = Command::new(env::current_exe().expect("the test binary"))
        .args([name, "--exact", "--nocapture", "--test-threads=1"])
        .env(CHILD, &home)
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("XDG_DATA_HOME", home.join(".local/share"))
        .env("XDG_CACHE_HOME", home.join(".cache"))
        .output()
        .expect("the child test");
    let _ = fs::remove_dir_all(&home);
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    // The filter of the child runs this test: check that it did not match zero tests.
    assert!(String::from_utf8_lossy(&out.stdout).contains("1 passed"));
}

/// A project folder with a file in `artifact`, next to the `marker` file of its rule.
fn project(root: &Path, name: &str, marker: &str, artifact: &str) -> PathBuf {
    let dir = root.join(name);
    fs::create_dir_all(dir.join(artifact)).expect("the artifact folder");
    fs::write(dir.join(marker), "{}").expect("the marker");
    fs::write(dir.join(artifact).join("blob"), vec![7u8; 64 << 10]).expect("the artifact file");
    dir.join(artifact)
}

/// Starts the TUI on a config whose only root is `root`, as `dclean tui` with no argument.
fn start(home: &Path, root: &Path) -> Session {
    let mut config = Config::default();
    config.scan.roots = vec![root.display().to_string()];
    Session::start(config, home.join(".config/dclean"), None, true, false)
}

fn screen(s: &mut Session, width: u16, height: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).expect("test terminal");
    terminal.draw(|f| s.draw(f)).expect("draw");
    terminal.backend().to_string()
}

/// Applies the app messages until the screen passes `done`, and returns that screen.
fn wait_for(s: &mut Session, what: &str, done: impl Fn(&str) -> bool) -> String {
    let mut text = String::new();
    for _ in 0..MAX_STEPS {
        text = screen(s, 160, 30);
        if done(&text) {
            return text;
        }
        s.step(STEP);
    }
    panic!("timed out: {what}\n{text}");
}

fn press(s: &mut Session, keys: &str) {
    for c in keys.chars() {
        s.key(KeyEvent::from(KeyCode::Char(c)));
    }
}

fn press_code(s: &mut Session, code: KeyCode) {
    s.key(KeyEvent::from(code));
}

/// The rows of the Cleanup list: the lines with a mark box.
fn cleanup_rows(text: &str) -> Vec<&str> {
    text.lines()
        .filter(|l| l.contains("[ ]") || l.contains("[x]"))
        .collect()
}

#[test]
fn tui_copies_selection_as_a_prompt_and_as_paths() {
    isolated("tui_copies_selection_as_a_prompt_and_as_paths", |home| {
        let root = home.join("code");
        let node_modules = project(&root, "my web", "package.json", "node_modules");
        let target = project(&root, "api", "Cargo.toml", "target");
        let mut s = start(home, &root);
        wait_for(&mut s, "the scan totals", |t| t.contains("in 2 candidates"));
        press(&mut s, "3");
        wait_for(&mut s, "the rows", |t| cleanup_rows(t).len() == 2);
        press(&mut s, " j ");

        press(&mut s, "y");
        wait_for(&mut s, "the prompt", |t| {
            t.contains("wrote the prompt for an agent to")
        });
        let dir = home.join(".config/dclean");
        let prompt = fs::read_to_string(dir.join("selection-prompt.txt")).expect("the prompt");
        assert!(prompt.contains("git status"), "{prompt}");
        assert!(
            prompt.contains("Official clean command: `cargo clean`"),
            "{prompt}"
        );
        assert!(
            prompt.contains(&node_modules.display().to_string()),
            "{prompt}"
        );

        press(&mut s, "Y");
        wait_for(&mut s, "the paths", |t| {
            t.contains("wrote the list of paths to")
        });
        let paths = fs::read_to_string(dir.join("selection-paths.txt")).expect("the paths");
        let mut lines: Vec<&str> = paths.lines().collect();
        lines.sort_unstable();
        let mut expected = [
            target.display().to_string(),
            node_modules.display().to_string(),
        ];
        expected.sort_unstable();
        assert_eq!(lines, expected, "{paths}");
        assert!(paths.ends_with('\n'));
    });
}

#[test]
fn journey_scan_filter_delete() {
    isolated("journey_scan_filter_delete", |home| {
        let root = home.join("code");
        let node_modules = project(&root, "web", "package.json", "node_modules");
        let target = project(&root, "api", "Cargo.toml", "target");
        let mut s = start(home, &root);

        let text = wait_for(&mut s, "the scan totals", |t| {
            t.contains("in 2 candidates") && t.contains("Reclaimable:")
        });
        assert!(text.contains("Root:        ~/code"), "{text}");

        press(&mut s, "3/eco:js");
        press_code(&mut s, KeyCode::Enter);
        // The candidates load after the scan ends.
        let text = wait_for(&mut s, "the js row", |t| !cleanup_rows(t).is_empty());
        let rows = cleanup_rows(&text);
        assert_eq!(rows.len(), 1, "{text}");
        assert!(rows[0].contains("~/code/web/node_modules"), "{text}");

        press(&mut s, " ");
        assert!(cleanup_rows(&screen(&mut s, 160, 30))[0].contains("[x]"));
        press(&mut s, "D");
        let text = screen(&mut s, 160, 30);
        assert!(
            text.contains("delete"),
            "the confirm asks for the word: {text}"
        );
        press(&mut s, "delete");
        press_code(&mut s, KeyCode::Enter);

        let text = wait_for(&mut s, "the deleted row leaves the list", |t| {
            !has_active_job(t) && cleanup_rows(t).is_empty() && t.contains("freed")
        });
        assert!(!node_modules.exists(), "node_modules is still on disk");
        assert!(target.exists(), "the filter kept target out of the cleanup");
        assert!(
            !text.lines().any(|l| l.contains("Node.js")),
            "the candidate is still listed: {text}"
        );
    });
}

/// True while the screen shows a queued or running job.
fn has_active_job(text: &str) -> bool {
    text.contains("queued") || text.contains("running")
}

#[test]
fn esc_cancels_a_running_scan() {
    isolated("esc_cancels_a_running_scan", |home| {
        let root = home.join("big");
        // Enough folders that the scan still runs when Esc arrives.
        for i in 0..3000 {
            fs::create_dir_all(root.join(format!("d{i}/e"))).expect("a folder");
        }
        let mut s = start(home, &root);
        // ponytail: a fast disk can end the scan before Esc; a few rescans make a miss unlikely.
        for _ in 0..5 {
            // The progress line names a folder under the root, after the scan has started.
            wait_for(&mut s, "the scan progress", |t| {
                t.lines()
                    .any(|l| l.contains("~/big") && !l.contains("Root:"))
            });
            press_code(&mut s, KeyCode::Esc);
            let text = wait_for(&mut s, "the scan ends", |t| !t.contains("Scanning"));
            if text.contains("Scan cancelled. Press r to scan again.") {
                return;
            }
            press(&mut s, "r");
        }
        panic!("Esc never cancelled the scan");
    });
}

#[test]
fn a_scan_error_shows_its_text() {
    isolated("a_scan_error_shows_its_text", |home| {
        let mut s = start(home, &home.join("missing"));
        let text = wait_for(&mut s, "the error", |t| {
            t.contains("missing") && t.contains("No such file") && !t.contains("Scanning")
        });
        assert!(!s.busy(), "the spinner stops: {text}");
    });
}

#[test]
fn a_tiny_terminal_renders_without_panic() {
    isolated("a_tiny_terminal_renders_without_panic", |home| {
        let root = home.join("code");
        project(&root, "web", "package.json", "node_modules");
        let mut s = start(home, &root);
        wait_for(&mut s, "the scan", |t| t.contains("Cleanable:"));
        for tab in "1234567".chars() {
            press(&mut s, &tab.to_string());
            for (width, height) in [(0, 0), (1, 1), (10, 3), (20, 6), (39, 11)] {
                // `TestBackend` cannot print a 0-column buffer, so this only draws.
                let mut terminal =
                    Terminal::new(TestBackend::new(width, height)).expect("test terminal");
                terminal.draw(|f| s.draw(f)).expect("draw");
            }
        }
        press(&mut s, "?");
        screen(&mut s, 39, 11);
    });
}
