//! `dclean trash` on the Trash of a temporary HOME.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// A HOME whose Trash holds two items. Returns the folder of the trashed items.
fn setup(dir: &Path) -> PathBuf {
    let _ = fs::remove_dir_all(dir);
    let items = if cfg!(target_os = "macos") {
        dir.join("home/.Trash")
    } else {
        dir.join("home/.local/share/Trash/files")
    };
    fs::create_dir_all(items.join("folder")).unwrap();
    fs::write(items.join("folder/data"), vec![1u8; 64 << 10]).unwrap();
    fs::write(items.join("file"), b"x").unwrap();
    items
}

/// `dclean trash <args>` with the HOME and the config of `dir`, and no terminal.
fn trash(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_dclean"))
        .env("HOME", dir.join("home"))
        .env("XDG_CONFIG_HOME", common::no_engines(dir.join("config")))
        .env("XDG_DATA_HOME", dir.join("home/.local/share"))
        .arg("trash")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

fn json(output: &Output) -> serde_json::Value {
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["schema_version"], 1, "{value}");
    value
}

fn temp(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("dclean-cli-trash-{name}-{}", std::process::id()))
}

#[test]
fn trash_status_prints_bytes_items_and_access() {
    let dir = temp("status");
    setup(&dir);

    let out = trash(&dir, &["status", "--json"]);
    let text = trash(&dir, &["status"]);
    fs::remove_dir_all(&dir).unwrap();

    assert!(out.status.success());
    let status = json(&out);
    assert_eq!(status["items"], 2);
    assert_eq!(status["accessible"], true);
    assert!(status["bytes"].as_u64().unwrap() >= 64 << 10);
    assert!(String::from_utf8_lossy(&text.stdout).contains("in 2 items"));
}

#[test]
fn trash_empty_without_a_terminal_or_with_dry_run_changes_nothing() {
    let dir = temp("refuse");
    let items = setup(&dir);

    let refused = trash(&dir, &["empty"]);
    let dry_run = trash(&dir, &["empty", "--dry-run", "--json"]);
    let left = fs::read_dir(&items).unwrap().count();
    fs::remove_dir_all(&dir).unwrap();

    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("--yes"));
    assert!(dry_run.status.success());
    assert_eq!(json(&dry_run)["dry_run"], true);
    assert_eq!(left, 2);
}

#[test]
fn trash_empty_with_yes_deletes_the_items_and_reports_the_freed_bytes() {
    let dir = temp("empty");
    let items = setup(&dir);

    let out = trash(&dir, &["empty", "--yes", "--json"]);
    let left = fs::read_dir(&items).unwrap().count();
    fs::remove_dir_all(&dir).unwrap();

    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(json(&out)["freed_bytes"].as_u64().unwrap() >= 64 << 10);
    assert_eq!(left, 0);
}
