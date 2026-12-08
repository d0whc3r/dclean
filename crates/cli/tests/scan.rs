//! `dclean scan --json` on a temporary tree with a Node.js and a Rust project.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// A HOME with `w/web` (`package.json`, `node_modules/f` of 8 KiB) and `w/rs` (`Cargo.toml`,
/// `target/f` of 4 KiB).
fn setup(dir: &Path) -> PathBuf {
    let _ = fs::remove_dir_all(dir);
    let w = dir.join("home/w");
    for (project, marker, art, size) in [
        ("web", "package.json", "node_modules", 8192),
        ("rs", "Cargo.toml", "target", 4096),
    ] {
        fs::create_dir_all(w.join(project).join(art)).unwrap();
        fs::write(w.join(project).join(marker), "").unwrap();
        fs::write(w.join(project).join(art).join("f"), vec![1u8; size]).unwrap();
    }
    w
}

fn dclean(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_dclean"))
        .env("HOME", dir.join("home"))
        .env("XDG_CONFIG_HOME", dir.join("config"))
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

/// The `(rule_id, path, size)` of each candidate of `dclean scan <w> --json`, sorted by rule.
fn candidates(dir: &Path, w: &Path) -> Vec<(String, PathBuf, u64)> {
    let out = dclean(dir, &["scan", &w.display().to_string(), "--json"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let body: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(body["schema_version"], 1, "{body}");
    let mut found: Vec<_> = body["candidates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            (
                c["rule_id"].as_str().unwrap().to_owned(),
                PathBuf::from(c["path"].as_str().unwrap()),
                c["size"].as_u64().unwrap(),
            )
        })
        .collect();
    found.sort();
    found
}

fn temp(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("dclean-cli-scan-{name}-{}", std::process::id()))
}

#[test]
fn scan_json_lists_each_artifact_with_its_rule_and_size() {
    let dir = temp("contract");
    let w = setup(&dir);
    let real = w.canonicalize().unwrap();
    let found = candidates(&dir, &w);
    fs::remove_dir_all(&dir).unwrap();

    assert_eq!(found.len(), 2, "{found:?}");
    assert_eq!(found[0].0, "cargo");
    assert_eq!(found[0].1, real.join("rs/target"));
    assert!(found[0].2 >= 4096, "{found:?}");
    assert_eq!(found[1].0, "node");
    assert_eq!(found[1].1, real.join("web/node_modules"));
    assert!(found[1].2 >= 8192, "{found:?}");
}

#[test]
fn a_rule_switched_off_in_rules_d_finds_nothing() {
    let dir = temp("disabled");
    let w = setup(&dir);
    let rules = dir.join("config/dclean/rules.d");
    fs::create_dir_all(&rules).unwrap();
    fs::write(
        rules.join("cargo.toml"),
        "[[rule]]\nid = \"cargo\"\nname = \"Cargo\"\nsafety = \"safe\"\nmarkers = [\"Cargo.toml\"]\n\
         dirs = [\"target\"]\nenabled = false\n",
    )
    .unwrap();
    let found = candidates(&dir, &w);
    fs::remove_dir_all(&dir).unwrap();

    let ids: Vec<_> = found.iter().map(|(id, _, _)| id.as_str()).collect();
    assert_eq!(ids, ["node"]);
}

#[test]
fn scan_reports_an_unreadable_folder_and_marks_the_scan_incomplete() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let dir = temp("unreadable");
    let w = setup(&dir);
    let closed = w.join("closed");
    fs::create_dir_all(&closed).unwrap();
    // Root reads every folder, so the denial below cannot happen.
    if fs::metadata(&w).unwrap().uid() == 0 {
        fs::remove_dir_all(&dir).unwrap();
        return;
    }
    fs::set_permissions(&closed, fs::Permissions::from_mode(0o000)).unwrap();
    let root = w.display().to_string();
    let expected = w.canonicalize().unwrap().join("closed");
    let json = dclean(&dir, &["scan", &root, "--json"]);
    let text = dclean(&dir, &["scan", &root]);
    fs::set_permissions(&closed, fs::Permissions::from_mode(0o755)).unwrap();
    fs::remove_dir_all(&dir).unwrap();

    assert!(
        json.status.success(),
        "{}",
        String::from_utf8_lossy(&json.stderr)
    );
    let body: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
    let summary = &body["state"]["summary"];
    assert_eq!(summary["unreadable"], 1, "{body}");
    let unreadable = &summary["unreadable_paths"][0];
    assert_eq!(unreadable["path"], expected.display().to_string(), "{body}");
    assert_eq!(unreadable["operation"], "read_dir", "{body}");
    assert_eq!(unreadable["reason"], "denied", "{body}");

    let shown = String::from_utf8_lossy(&text.stdout);
    assert!(shown.contains("Incomplete scan: 1 entries"), "{shown}");
    assert!(shown.contains("permission denied"), "{shown}");
    assert!(shown.contains("Full Disk Access"), "{shown}");
    assert!(shown.contains("never asks for root"), "{shown}");
}

#[test]
fn json_contract_scan_missing_folder_prints_an_error_document() {
    let dir = temp("missing");
    let missing = dir.join("no-such-folder").display().to_string();
    let out = dclean(&dir, &["scan", &missing, "--json"]);
    let _ = fs::remove_dir_all(&dir);

    assert_eq!(out.status.code(), Some(1));
    assert!(
        out.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let body: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(body["schema_version"], 1, "{body}");
    assert!(
        !body["error"]["message"].as_str().unwrap().is_empty(),
        "{body}"
    );
    assert_eq!(body.as_object().unwrap().len(), 2, "{body}");
}

#[test]
fn json_contract_usage_error_exits_2() {
    let dir = temp("usage");
    let out = dclean(&dir, &["scan", "--json", "--top", "nope"]);
    let _ = fs::remove_dir_all(&dir);

    assert_eq!(out.status.code(), Some(2));
    assert!(
        out.stdout.is_empty(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert!(!out.stderr.is_empty());
}
