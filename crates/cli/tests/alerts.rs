//! `dclean alerts` and the `Alerts:` block of `dclean scan`, after two scans of a temporary HOME
//! with growth in between.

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

/// A temporary HOME with one JavaScript project (ecosystem `js`), and a config with `alerts`.
fn setup(name: &str, alerts: &str) -> (PathBuf, PathBuf, String) {
    let dir = std::env::temp_dir().join(format!("dclean-cli-alerts-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let web = dir.join("home/web");
    fs::create_dir_all(web.join("node_modules")).unwrap();
    fs::write(web.join("package.json"), "{}").unwrap();
    fs::write(web.join("node_modules/a"), vec![1u8; 8192]).unwrap();
    fs::create_dir_all(dir.join("config/dclean")).unwrap();
    fs::write(dir.join("config/dclean/config.toml"), alerts).unwrap();
    // The review command names the real path of the root.
    let root = dir
        .join("home")
        .canonicalize()
        .unwrap()
        .display()
        .to_string();
    (dir, web, root)
}

const RULES: &str = r#"
[[alerts]]
id = "js-growth"
scope = "ecosystem"
key = "js"
growth_bytes = 4096

[[alerts]]
id = "huge"
scope = "total"
growth_percent = 1000
"#;

#[test]
fn alerts_scan_prints_the_alert_and_the_review_command() {
    let (dir, web, root) = setup("scan", RULES);
    let first = dclean(&dir, &["scan", &root]);
    fs::write(web.join("node_modules/b"), vec![1u8; 8192]).unwrap();
    let grown = dclean(&dir, &["scan", &root]);
    let steady = dclean(&dir, &["scan", &root]);
    let json = dclean(&dir, &["scan", &root, "--json"]);
    fs::remove_dir_all(&dir).unwrap();

    assert!(first.status.success(), "{}", text(&first.stderr));
    assert!(!text(&first.stdout).contains("Alerts:"), "no baseline yet");
    assert!(grown.status.success(), "{}", text(&grown.stderr));
    let shown = text(&grown.stdout);
    assert!(
        shown.contains("\nAlerts:\njs-growth: ecosystem js"),
        "{shown}"
    );
    assert!(
        shown.contains(&format!("Review: dclean scan {root} --ecosystem js")),
        "{shown}"
    );
    assert!(!shown.contains("huge"), "{shown}");
    assert!(
        !text(&steady.stdout).contains("Alerts:"),
        "reset without growth"
    );
    let doc: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
    assert_eq!(doc["schema_version"], 1, "{doc}");
    assert_eq!(doc["alerts"], serde_json::json!([]), "{doc}");
}

#[test]
fn alerts_list_and_check_json_show_rule_baseline_current_and_threshold() {
    let (dir, web, root) = setup("check", RULES);
    let list = dclean(&dir, &["alerts", "list"]);
    let list_json = dclean(&dir, &["alerts", "list", "--json"]);
    assert!(dclean(&dir, &["scan", &root]).status.success());
    let one = dclean(&dir, &["alerts", "check", &root]);
    fs::write(web.join("node_modules/b"), vec![1u8; 8192]).unwrap();
    assert!(dclean(&dir, &["scan", &root]).status.success());
    let check = dclean(&dir, &["alerts", "check", &root, "--json"]);
    let table = dclean(&dir, &["alerts", "check", &root]);
    fs::write(dir.join("config/dclean/config.toml"), "").unwrap();
    let empty = dclean(&dir, &["alerts", "list"]);
    fs::remove_dir_all(&dir).unwrap();

    let listed = text(&list.stdout);
    assert!(
        listed.contains("js-growth") && listed.contains("ecosystem"),
        "{listed}"
    );
    assert!(
        listed.contains("+4.0 KiB") || listed.contains("+4 KiB"),
        "{listed}"
    );
    assert!(listed.contains("+1000%"), "{listed}");
    let rules: serde_json::Value = serde_json::from_slice(&list_json.stdout).unwrap();
    assert_eq!(rules["rules"][0]["id"], "js-growth", "{rules}");
    assert!(rules["config"].as_str().unwrap().ends_with("config.toml"));

    assert!(
        text(&one.stdout).contains("scan it again later"),
        "{}",
        text(&one.stdout)
    );

    assert!(check.status.success(), "{}", text(&check.stderr));
    let doc: serde_json::Value = serde_json::from_slice(&check.stdout).unwrap();
    assert_eq!(doc["schema_version"], 1, "{doc}");
    assert_eq!(doc["reason"], serde_json::Value::Null, "{doc}");
    let alert = &doc["alerts"][0];
    assert_eq!(doc["alerts"].as_array().unwrap().len(), 1, "{doc}");
    assert_eq!(alert["rule_id"], "js-growth", "{doc}");
    assert_eq!(alert["scope"], "ecosystem", "{doc}");
    let (baseline, current) = (
        alert["baseline"].as_u64().unwrap(),
        alert["current"].as_u64().unwrap(),
    );
    assert!(current >= baseline + 8192, "{doc}");
    assert_eq!(alert["growth_bytes"], 4096, "{doc}");
    assert!(table.status.success(), "an alert is no failure");
    assert!(
        text(&table.stdout).contains("threshold +"),
        "{}",
        text(&table.stdout)
    );

    assert!(
        text(&empty.stdout).contains("No alert rules"),
        "{}",
        text(&empty.stdout)
    );
}
