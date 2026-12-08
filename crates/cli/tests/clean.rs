//! `dclean clean` and `dclean history` on a temporary HOME: the dry run, the refusals, and the
//! failures.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// A HOME with `web` (`package.json`, `node_modules/f` of 8 KiB), `bad` (`badmark`, `art/f`) with
/// the rule `broken` whose clean command fails, and `notes`, a folder that no rule matches.
/// Returns the real path of HOME.
fn setup(dir: &Path) -> PathBuf {
    let _ = fs::remove_dir_all(dir);
    let rules = dir.join("config/dclean/rules.d");
    fs::create_dir_all(&rules).unwrap();
    fs::write(
        rules.join("broken.toml"),
        "[[rule]]\nid = \"broken\"\nname = \"Broken\"\nsafety = \"safe\"\nmarkers = [\"badmark\"]\n\
         dirs = [\"art\"]\nclean_cmd = \"false\"\n",
    )
    .unwrap();
    let home = dir.join("home");
    fs::create_dir_all(home.join("web/node_modules")).unwrap();
    fs::write(home.join("web/package.json"), "{}").unwrap();
    fs::write(home.join("web/node_modules/f"), vec![1u8; 8192]).unwrap();
    fs::create_dir_all(home.join("bad/art")).unwrap();
    fs::write(home.join("bad/badmark"), "").unwrap();
    fs::write(home.join("bad/art/f"), vec![1u8; 4096]).unwrap();
    fs::create_dir_all(home.join("notes")).unwrap();
    home.canonicalize().unwrap()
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

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn history(dir: &Path) -> Vec<serde_json::Value> {
    let out = dclean(dir, &["history", "--json"]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let mut body: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(body["schema_version"], 1, "{body}");
    serde_json::from_value(body["history"].take()).unwrap()
}

fn temp(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("dclean-cli-clean-{name}-{}", std::process::id()))
}

#[test]
fn clean_dry_run_prints_the_plan_and_changes_nothing() {
    let dir = temp("dry-run");
    let home = setup(&dir);
    let art = home.join("web/node_modules");
    let out = dclean(&dir, &["clean", "--dry-run", &art.display().to_string()]);
    let kept = art.join("f").exists();
    let events = history(&dir);
    fs::remove_dir_all(&dir).unwrap();

    assert!(out.status.success(), "{}", text(&out.stderr));
    let stdout = text(&out.stdout);
    assert!(
        stdout.contains(&format!("trash    node           {}", art.display())),
        "{stdout}"
    );
    assert!(stdout.contains("dry-run: 1 folder, disk "), "{stdout}");
    assert!(kept);
    assert!(events.is_empty(), "{events:?}");
}

#[test]
fn dry_run_shows_disk_logical_and_reclaimable_bytes() {
    let dir = temp("sizes");
    let home = setup(&dir);
    let art = home.join("web/node_modules");
    // A hard link outside the candidate keeps the blocks of `f` after the cleanup.
    fs::hard_link(art.join("f"), home.join("web/kept")).unwrap();
    let path = art.display().to_string();
    let text_out = dclean(&dir, &["clean", "--dry-run", &path]);
    let json_out = dclean(&dir, &["clean", "--dry-run", "--json", &path]);
    fs::remove_dir_all(&dir).unwrap();

    assert!(text_out.status.success(), "{}", text(&text_out.stderr));
    let stdout = text(&text_out.stdout);
    let header = stdout.lines().next().unwrap();
    for column in ["disk", "logical", "reclaim"] {
        assert!(header.contains(column), "{stdout}");
    }
    assert!(stdout.contains("logical 8.0 KiB, reclaimable "), "{stdout}");
    assert!(
        stdout.contains("note: hard links outside keep blocks"),
        "{stdout}"
    );

    assert!(json_out.status.success(), "{}", text(&json_out.stderr));
    let plan: serde_json::Value = serde_json::from_slice(&json_out.stdout).unwrap();
    assert_eq!(plan["logical_bytes"], 8192, "{plan}");
    assert!(plan["reclaimable_bytes"].as_u64().unwrap() < 8192, "{plan}");
    let notes = plan["size_notes"].as_array().unwrap();
    assert!(notes.contains(&"hard_links".into()), "{plan}");
    let estimated = plan["estimated"].as_bool().unwrap();
    assert_eq!(
        estimated,
        notes.iter().any(|n| n == "clones" || n == "unreadable"),
        "{plan}"
    );
    // Each estimate note has its line, and an estimate has a `~`.
    for note in notes
        .iter()
        .filter(|n| *n == "clones" || *n == "unreadable")
    {
        assert!(stdout.contains("~ estimate: "), "{note} {stdout}");
    }
    assert_eq!(estimated, stdout.contains("reclaimable ~"), "{stdout}");
    let item = &plan["items"][0];
    assert_eq!(item["logical_bytes"], 8192, "{plan}");
    assert!(item["reclaimable_bytes"].is_u64(), "{plan}");
}

#[test]
fn history_json_lists_a_clean() {
    let dir = temp("history");
    let home = setup(&dir);
    let art = home.join("web/node_modules");
    let out = dclean(
        &dir,
        &[
            "clean",
            "--method",
            "delete",
            "--yes",
            &art.display().to_string(),
        ],
    );
    let gone = !art.exists();
    let events = history(&dir);
    fs::remove_dir_all(&dir).unwrap();

    assert!(out.status.success(), "{}", text(&out.stderr));
    assert!(gone);
    assert_eq!(events.len(), 1, "{events:?}");
    let event = &events[0];
    assert_eq!(event["path"], art.display().to_string());
    assert_eq!(event["method"], "delete");
    assert_eq!(event["ok"], true);
    assert_eq!(event["rule_id"], "node");
    assert_eq!(event["freed_bytes"], 8192);
}

#[test]
fn clean_refuses_a_path_that_is_not_a_candidate_and_a_protected_path() {
    let dir = temp("refuse");
    let home = setup(&dir);
    let art = home.join("web/node_modules");
    let notes = dclean(
        &dir,
        &["clean", "--yes", &home.join("notes").display().to_string()],
    );
    let protect = dclean(
        &dir,
        &["config", "protect", &home.join("web").display().to_string()],
    );
    let protected = dclean(
        &dir,
        &[
            "clean",
            "--method",
            "delete",
            "--yes",
            &art.display().to_string(),
        ],
    );
    let kept = art.join("f").exists();
    fs::remove_dir_all(&dir).unwrap();

    assert!(!notes.status.success());
    let stderr = text(&notes.stderr);
    assert!(
        stderr.contains("notes: no enabled rule matches it"),
        "{stderr}"
    );
    assert!(protect.status.success(), "{}", text(&protect.stderr));
    assert!(!protected.status.success());
    let stderr = text(&protected.stderr);
    assert!(
        stderr.contains("node_modules: the config protects or ignores it"),
        "{stderr}"
    );
    assert!(kept);
}

#[test]
fn a_failing_clean_command_exits_non_zero() {
    let dir = temp("command");
    let home = setup(&dir);
    let art = home.join("bad/art");
    let out = dclean(
        &dir,
        &["clean", "--command", "--yes", &art.display().to_string()],
    );
    let kept = art.join("f").exists();
    let events = history(&dir);
    fs::remove_dir_all(&dir).unwrap();

    assert_eq!(out.status.code(), Some(1));
    let stderr = text(&out.stderr);
    assert!(stderr.contains("`false` failed"), "{stderr}");
    assert!(stderr.contains("1 of 1 paths failed"), "{stderr}");
    assert!(kept);
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0]["ok"], false);
}

#[test]
fn delete_without_a_terminal_or_yes_refuses_and_keeps_the_folder() {
    let dir = temp("no-tty");
    let home = setup(&dir);
    let art = home.join("web/node_modules");
    let out = dclean(
        &dir,
        &["clean", "--method", "delete", &art.display().to_string()],
    );
    let kept = art.join("f").exists();
    fs::remove_dir_all(&dir).unwrap();

    assert!(!out.status.success());
    let stderr = text(&out.stderr);
    assert!(
        stderr.contains("no terminal to ask, add --yes to confirm"),
        "{stderr}"
    );
    assert!(kept);
}

#[test]
fn json_contract_partial_clean_prints_only_the_report() {
    let dir = temp("partial");
    let home = setup(&dir);
    let art = home.join("bad/art").display().to_string();
    let out = dclean(&dir, &["clean", "--command", "--json", &art]);
    fs::remove_dir_all(&dir).unwrap();

    assert_eq!(out.status.code(), Some(1));
    assert!(out.stderr.is_empty(), "{}", text(&out.stderr));
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["schema_version"], 1, "{report}");
    assert_eq!(report["failed"], 1, "{report}");
    assert!(report.get("error").is_none(), "{report}");
}
