//! Integration tests for `dclean scan` and `dclean clean` grouping, filters, and bulk action flags.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn setup_workspace(dir: &Path) -> PathBuf {
    let _ = fs::remove_dir_all(dir);
    let rules = dir.join("config/dclean/rules.d");
    fs::create_dir_all(&rules).unwrap();
    fs::write(
        rules.join("custom.toml"),
        r#"
[[rule]]
id = "cmd-art"
name = "Cmd Art"
ecosystem = "rust"
safety = "safe"
markers = ["cmd.mark"]
dirs = ["cmd_out"]
clean_cmd = "touch ran_cmd && rm -rf cmd_out"
restore = "cargo build"

[[rule]]
id = "plain-art"
name = "Plain Art"
ecosystem = "js"
safety = "caution"
markers = ["plain.mark"]
dirs = ["plain_out"]
restore = "npm run build"
"#,
    )
    .unwrap();

    let ws = dir.join("home/ws");
    let app = ws.join("app");
    fs::create_dir_all(app.join("cmd_out")).unwrap();
    fs::write(app.join("cmd.mark"), "").unwrap();
    fs::write(app.join("cmd_out/bin"), vec![1u8; 8192]).unwrap();

    fs::create_dir_all(app.join("plain_out")).unwrap();
    fs::write(app.join("plain.mark"), "").unwrap();
    fs::write(app.join("plain_out/bundle.js"), vec![2u8; 4096]).unwrap();

    // In a Git repository that tracks nothing, the artifacts are clear for a bulk cleanup.
    let init = Command::new("git")
        .arg("-C")
        .arg(&ws)
        .args(["init", "-q"])
        .status();
    assert!(init.unwrap().success());
    ws
}

fn dclean(dir: &Path, args: &[&str]) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_dclean"));
    cmd.env("HOME", dir.join("home"))
        .env("XDG_CONFIG_HOME", common::no_engines(dir.join("config")))
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    cmd
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn temp(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("dclean-cli-group-{name}-{}", std::process::id()))
}

#[test]
fn scan_supports_group_by_and_filters_in_json_and_text() {
    let dir = temp("scan");
    let ws = setup_workspace(&dir);

    let out = dclean(
        &dir,
        &[
            "scan",
            &ws.display().to_string(),
            "--group-by",
            "project",
            "--json",
        ],
    )
    .output()
    .unwrap();
    let stdout = text(&out.stdout);
    assert!(out.status.success(), "{stdout}{}", text(&out.stderr));
    let json: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(json["schema_version"], 1, "{json}");
    let groups = json["groups"].as_array().expect("groups array in json");
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0]["count"], 2);
    assert_eq!(groups[0]["safety"]["safe"], 1);
    assert_eq!(groups[0]["safety"]["caution"], 1);

    let filtered = dclean(
        &dir,
        &[
            "scan",
            &ws.display().to_string(),
            "--safety",
            "safe",
            "--ecosystem",
            "rust",
            "--min-size",
            "1K",
            "--group-by",
            "ecosystem",
        ],
    )
    .output()
    .unwrap();
    let f_stdout = text(&filtered.stdout);
    assert!(
        filtered.status.success(),
        "{f_stdout}{}",
        text(&filtered.stderr)
    );
    assert!(f_stdout.contains("rust (1 item, 1 safe)"), "{f_stdout}");
    assert!(!f_stdout.contains("plain_out"), "{f_stdout}");

    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn clean_dry_run_prefer_command_and_ignore() {
    let dir = temp("clean");
    let ws = setup_workspace(&dir);
    let app = ws.join("app");

    // Dry-run with --prefer-command plans `command` for cmd_out and `trash` for plain_out without touching disk.
    let dry = dclean(
        &dir,
        &[
            "clean",
            &ws.display().to_string(),
            "--prefer-command",
            "--group-by",
            "project",
            "--dry-run",
            "--json",
        ],
    )
    .output()
    .unwrap();
    let dry_out = text(&dry.stdout);
    assert!(dry.status.success(), "{dry_out}{}", text(&dry.stderr));
    let dry_json: serde_json::Value = serde_json::from_str(&dry_out).unwrap();
    assert_eq!(dry_json["schema_version"], 1, "{dry_json}");
    let plan = dry_json["items"].as_array().unwrap();
    assert_eq!(plan.len(), 2);
    let total: u64 = plan.iter().map(|p| p["size"].as_u64().unwrap()).sum();
    assert_eq!(dry_json["total_bytes"], total, "{dry_json}");
    let mut fields: Vec<_> = plan[0].as_object().unwrap().keys().cloned().collect();
    fields.sort();
    assert_eq!(
        fields,
        [
            "action",
            "clean_cmd",
            "logical_bytes",
            "path",
            "reclaimable_bytes",
            "rule_id",
            "safety",
            "size"
        ],
        "{dry_json}"
    );
    assert!(
        plan.iter()
            .any(|p| p["rule_id"] == "cmd-art" && p["action"] == "command")
    );
    assert!(
        plan.iter()
            .any(|p| p["rule_id"] == "plain-art" && p["action"] == "trash")
    );
    assert!(app.join("cmd_out").exists());
    assert!(app.join("plain_out").exists());

    // --prefer-command --delete --yes runs the clean_cmd for cmd_out and permanently deletes plain_out.
    let run = dclean(
        &dir,
        &[
            "clean",
            &app.join("cmd_out").display().to_string(),
            &app.join("plain_out").display().to_string(),
            "--prefer-command",
            "--delete",
            "--yes",
        ],
    )
    .output()
    .unwrap();
    assert!(
        run.status.success(),
        "{}{}",
        text(&run.stdout),
        text(&run.stderr)
    );
    assert!(
        app.join("ran_cmd").exists(),
        "clean_cmd should have run for cmd_out"
    );
    assert!(!app.join("cmd_out").exists());
    assert!(!app.join("plain_out").exists());

    // Recreate plain_out and verify --ignore records it in config.toml without deleting it.
    fs::create_dir_all(app.join("plain_out")).unwrap();
    fs::write(app.join("plain_out/bundle.js"), vec![2u8; 4096]).unwrap();
    let ign = dclean(
        &dir,
        &[
            "clean",
            &app.join("plain_out").display().to_string(),
            "--ignore",
        ],
    )
    .output()
    .unwrap();
    assert!(
        ign.status.success(),
        "{}{}",
        text(&ign.stdout),
        text(&ign.stderr)
    );
    assert!(app.join("plain_out").exists());
    let cfg = fs::read_to_string(dir.join("config/dclean/config.toml")).unwrap();
    assert!(cfg.contains("plain_out"), "{cfg}");

    fs::remove_dir_all(&dir).unwrap();
}
