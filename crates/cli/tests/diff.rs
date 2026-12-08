//! `dclean diff` after two scans of a temporary HOME, with growth in between.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn dclean(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_dclean"))
        .env("HOME", dir.join("home"))
        .env("XDG_CONFIG_HOME", common::no_engines(dir.join("config")))
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dclean-cli-diff-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

#[test]
fn diff_compares_the_two_newest_scans_of_a_folder() {
    let dir = temp("growth");
    let web = dir.join("home/web");
    fs::create_dir_all(web.join("node_modules")).unwrap();
    fs::write(web.join("package.json"), "{}").unwrap();
    fs::write(web.join("node_modules/a"), vec![1u8; 8192]).unwrap();
    let root = dir.join("home").display().to_string();

    let alone = dclean(&dir, &["diff", &root]);
    assert!(dclean(&dir, &["scan", &root]).status.success());
    fs::write(web.join("node_modules/b"), vec![1u8; 8192]).unwrap();
    assert!(dclean(&dir, &["scan", &root]).status.success());
    let json = dclean(&dir, &["diff", &root, "--json"]);
    let table = dclean(&dir, &["diff", &root]);
    let missing = dclean(&dir, &["diff", "/no/such/dclean/diff/root"]);
    fs::remove_dir_all(&dir).unwrap();

    assert!(alone.status.success(), "{}", text(&alone.stderr));
    assert!(text(&alone.stdout).contains("No scan of this folder yet."));

    assert!(json.status.success(), "{}", text(&json.stderr));
    let diff: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
    assert_eq!(diff["schema_version"], 1, "{diff}");
    assert_eq!(diff["reason"], serde_json::Value::Null, "{diff}");
    let cleanable = &diff["cleanable"];
    assert!(cleanable["change"].as_i64().unwrap() >= 8192, "{diff}");
    assert_eq!(diff["by_project"][0]["status"], "grown", "{diff}");

    assert!(table.status.success(), "{}", text(&table.stderr));
    let shown = text(&table.stdout);
    assert!(shown.contains("Cleanable"), "{shown}");
    assert!(shown.contains("grown"), "{shown}");

    assert!(!missing.status.success());
}
