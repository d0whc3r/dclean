//! `dclean report` on a temporary HOME: the document, a partial scan, and an output failure.

mod common;

use std::fs;
#[cfg(unix)]
use std::os::unix::fs::{MetadataExt, PermissionsExt};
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

/// A HOME with `w/web` (`package.json`, `node_modules/f` of 8 KiB).
fn setup(name: &str) -> (PathBuf, PathBuf) {
    let dir = std::env::temp_dir().join(format!("dclean-cli-report-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let w = dir.join("home/w");
    fs::create_dir_all(w.join("web/node_modules")).unwrap();
    fs::write(w.join("web/package.json"), "{}").unwrap();
    fs::write(w.join("web/node_modules/f"), vec![1u8; 8192]).unwrap();
    (dir, w)
}

#[cfg(unix)]
#[test]
fn report_json_names_scope_times_and_schema_version() {
    let (dir, w) = setup("json");
    let root = w.display().to_string();
    let out = dclean(&dir, &["report", &root, "--json"]);
    let file = dir.join("report.json");
    let written = dclean(
        &dir,
        &[
            "report",
            &root,
            "--json",
            "--output",
            &file.display().to_string(),
        ],
    );
    let saved = fs::read(&file).unwrap();
    let mode = fs::metadata(&file).unwrap().mode() & 0o777;
    let plain = dclean(&dir, &["report", &root]);
    fs::remove_dir_all(&dir).unwrap();

    assert!(out.status.success(), "{}", text(&out.stderr));
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["schema_version"], 1, "{report}");
    assert_eq!(report["schedule"], serde_json::Value::Null, "{report}");
    assert_eq!(report["root"], "~/w", "{report}");
    for key in ["started_at", "ended_at"] {
        assert!(report[key].as_str().unwrap().ends_with('Z'), "{report}");
    }
    assert!(report["total_bytes"].as_u64().unwrap() >= 8192, "{report}");
    assert_eq!(report["partial"], false, "{report}");
    assert_eq!(report["unreadable"], 0, "{report}");
    assert_eq!(report["top"][0]["name"], "web", "{report}");
    let candidates = &report["candidates"];
    assert_eq!(candidates["count"], 1, "{report}");
    assert_eq!(candidates["top"][0]["path"], "web/node_modules", "{report}");
    assert_eq!(candidates["top"][0]["rule_id"], "node", "{report}");
    assert!(
        candidates["by_ecosystem"].as_object().unwrap().len() == 1,
        "{report}"
    );
    assert!(!text(&out.stdout).contains(&root), "{report}");

    assert!(written.status.success(), "{}", text(&written.stderr));
    assert!(written.stdout.is_empty());
    assert_eq!(mode, 0o600);
    let saved: serde_json::Value = serde_json::from_slice(&saved).unwrap();
    assert_eq!(saved["candidates"], report["candidates"]);

    assert!(plain.status.success(), "{}", text(&plain.stderr));
    assert!(text(&plain.stdout).contains("Storage report of ~/w"));
}

#[cfg(unix)]
#[test]
fn report_partial_scan_sets_partial_and_omits_unreadable_paths() {
    use std::os::unix::fs::MetadataExt;
    let (dir, w) = setup("partial");
    let closed = w.join("secret-closed");
    fs::create_dir_all(&closed).unwrap();
    // Root reads every folder, so the denial below cannot happen.
    if fs::metadata(&w).unwrap().uid() == 0 {
        fs::remove_dir_all(&dir).unwrap();
        return;
    }
    fs::set_permissions(&closed, fs::Permissions::from_mode(0o000)).unwrap();
    let root = w.display().to_string();
    let json = dclean(&dir, &["report", &root, "--json"]);
    let plain = dclean(&dir, &["report", &root]);
    fs::set_permissions(&closed, fs::Permissions::from_mode(0o755)).unwrap();
    fs::remove_dir_all(&dir).unwrap();

    assert!(json.status.success(), "{}", text(&json.stderr));
    let report: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
    assert_eq!(report["partial"], true, "{report}");
    assert!(report["unreadable"].as_u64().unwrap() >= 1, "{report}");
    assert!(plain.status.success(), "{}", text(&plain.stderr));
    assert!(text(&plain.stdout).contains("Partial scan"));
    for out in [&json, &plain] {
        let all = text(&out.stdout) + &text(&out.stderr);
        assert!(!all.contains("secret-closed"), "{all}");
    }
}

#[test]
fn output_failure_report_exits_1_with_error_document_and_no_file() {
    let (dir, w) = setup("output");
    let blocker = dir.join("blocker");
    fs::write(&blocker, "a file, not a folder").unwrap();
    let target = blocker.join("x.json");
    let out = dclean(
        &dir,
        &[
            "report",
            &w.display().to_string(),
            "--json",
            "--output",
            &target.display().to_string(),
        ],
    );
    let left: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    let still_a_file = fs::metadata(&blocker).unwrap().is_file();
    fs::remove_dir_all(&dir).unwrap();

    assert_eq!(out.status.code(), Some(1), "{}", text(&out.stderr));
    let error: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(error["schema_version"], 1, "{error}");
    assert!(
        error["error"]["message"]
            .as_str()
            .unwrap()
            .contains("x.json"),
        "{error}"
    );
    assert!(still_a_file);
    assert!(
        left.iter().all(|n| !n.to_string_lossy().contains("x.json")),
        "{left:?}"
    );
}
