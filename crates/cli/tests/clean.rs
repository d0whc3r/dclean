//! `dclean clean` and `dclean history` on a temporary HOME: the dry run, the refusals, and the
//! failures.

mod common;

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
    dunce::canonicalize(&home).unwrap()
}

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
fn dry_run_format_prints_the_prompt_and_the_paths_of_the_app() {
    let dir = temp("format");
    let home = setup(&dir);
    fs::create_dir_all(home.join("my web/node_modules")).unwrap();
    fs::write(home.join("my web/package.json"), "{}").unwrap();
    let paths: Vec<String> = ["my web/node_modules", "bad/art"]
        .iter()
        .map(|p| home.join(p).display().to_string())
        .collect();
    let run = |format: &str| {
        let mut args = vec!["clean", "--dry-run", "--format", format];
        args.extend(paths.iter().map(String::as_str));
        dclean(&dir, &args)
    };
    let (prompt, list) = (run("prompt"), run("paths"));
    let refused = dclean(&dir, &["clean", "--format", "paths", &paths[0]]);
    let ignore = dclean(
        &dir,
        &[
            "clean",
            "--dry-run",
            "--ignore",
            "--format",
            "paths",
            &paths[0],
        ],
    );
    let app = dclean_app::App::new(
        dclean_core::Config::default(),
        dir.join("config/dclean"),
        std::sync::Arc::new(|_| {}),
    );
    for p in &paths {
        app.add_candidate(p).unwrap();
    }
    let expected = app.export_selection(&paths).unwrap();
    let kept = home.join("bad/art/f").exists();
    fs::remove_dir_all(&dir).unwrap();

    assert!(prompt.status.success(), "{}", text(&prompt.stderr));
    assert_eq!(text(&prompt.stdout), expected.prompt);
    assert!(
        expected.prompt.contains("Official clean command: `false`"),
        "{}",
        expected.prompt
    );
    assert_eq!(text(&list.stdout), expected.paths);
    assert_eq!(expected.paths, format!("{}\n{}\n", paths[0], paths[1]));
    assert!(!refused.status.success());
    assert!(
        text(&refused.stderr).contains("--dry-run"),
        "{}",
        text(&refused.stderr)
    );
    assert!(!ignore.status.success());
    assert!(
        text(&ignore.stderr).contains("--ignore"),
        "{}",
        text(&ignore.stderr)
    );
    assert!(kept);
}

#[test]
fn dry_run_free_after() {
    let dir = temp("free-after");
    let home = setup(&dir);
    let path = home.join("web/node_modules").display().to_string();
    let delete = dclean(&dir, &["clean", "--dry-run", "--delete", &path]);
    let trash = dclean(&dir, &["clean", "--dry-run", &path]);
    let json = dclean(&dir, &["clean", "--dry-run", "--delete", "--json", &path]);
    fs::remove_dir_all(&dir).unwrap();

    assert!(delete.status.success(), "{}", text(&delete.stderr));
    let deleted = text(&delete.stdout);
    let line = deleted
        .lines()
        .find(|l| l.starts_with("free on "))
        .unwrap_or_else(|| panic!("no free space line: {deleted}"));
    assert!(
        line.contains(" now, ") && line.ends_with(" after"),
        "{line}"
    );
    let trashed = text(&trash.stdout);
    // The size in the parentheses is the reclaimable size, which depends on the block size of the filesystem.
    assert!(
        trashed.contains("; 1 moved to the Trash (")
            && trashed.contains("): frees space when the Trash is emptied"),
        "{trashed}"
    );
    let plan: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
    let volume = &plan["free_space"]["volumes"][0];
    let gain = volume["free_after"].as_u64().unwrap() - volume["free_bytes"].as_u64().unwrap();
    assert_eq!(gain, plan["reclaimable_bytes"].as_u64().unwrap(), "{plan}");
    assert_eq!(
        plan["free_space"]["left_out"],
        serde_json::json!([]),
        "{plan}"
    );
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
    // The disk size also counts the blocks of the folder itself: 0 on APFS, 4 KiB on ext4.
    assert!(event["freed_bytes"].as_u64().unwrap() >= 8192, "{event}");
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

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {}", text(&out.stderr));
}

#[test]
fn artifact_guard_job_cli_skips_guarded_candidates_of_a_scanned_folder() {
    let dir = temp("guard");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("config/dclean")).unwrap();
    let home = dir.join("home");
    let repo = home.join("repo");
    for project in ["web", "api"] {
        fs::create_dir_all(repo.join(project).join("node_modules")).unwrap();
        fs::write(repo.join(project).join("package.json"), "{}").unwrap();
        fs::write(
            repo.join(project).join("node_modules/f.js"),
            vec![1u8; 8192],
        )
        .unwrap();
    }
    git(&repo, &["init", "-q"]);
    git(&repo, &["add", "web"]);
    git(&repo, &["commit", "-qm", "init"]);
    fs::create_dir_all(home.join("loose/node_modules")).unwrap();
    fs::write(home.join("loose/package.json"), "{}").unwrap();
    fs::write(home.join("loose/node_modules/f.js"), vec![1u8; 8192]).unwrap();
    let home = dunce::canonicalize(&home).unwrap();
    let path = |p: &str| home.join(p).display().to_string();
    let root = home.display().to_string();

    let plan = dclean(&dir, &["clean", &root, "--dry-run", "--json"]);
    let plan: serde_json::Value = serde_json::from_slice(&plan.stdout).unwrap();
    let planned: Vec<&str> = plan["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["path"].as_str().unwrap())
        .collect();
    let dry_text = text(&dclean(&dir, &["clean", &root, "--dry-run"]).stdout);
    let run = dclean(&dir, &["clean", &root, "--delete", "--yes", "--json"]);
    let report: serde_json::Value = serde_json::from_slice(&run.stdout).unwrap();
    let after_bulk = [
        Path::new(&path("repo/web/node_modules")).exists(),
        Path::new(&path("repo/api/node_modules")).exists(),
        Path::new(&path("loose/node_modules")).exists(),
    ];
    // A single artifact path is a direct cleanup: an unknown guard does not stop it.
    let direct = dclean(
        &dir,
        &["clean", "--delete", "--yes", &path("loose/node_modules")],
    );
    let loose_gone = !Path::new(&path("loose/node_modules")).exists();
    fs::remove_dir_all(&dir).unwrap();

    assert_eq!(planned, [path("repo/api/node_modules")], "{plan}");
    let skipped = plan["skipped"].as_array().unwrap();
    let reason_of = |p: String| {
        skipped
            .iter()
            .find(|s| s["path"] == p.as_str())
            .map(|s| s["reason"].as_str().unwrap().to_owned())
            .unwrap_or_default()
    };
    assert!(
        reason_of(path("repo/web/node_modules")).contains("Git tracks 1 file(s)"),
        "{plan}"
    );
    assert!(
        reason_of(path("loose/node_modules")).contains("not in a Git repository"),
        "{plan}"
    );
    assert!(
        dry_text.contains(&format!(
            "skipped  {}: Git tracks",
            path("repo/web/node_modules")
        )),
        "{dry_text}"
    );
    assert_eq!(report["skipped"].as_array().unwrap().len(), 2, "{report}");
    assert_eq!(after_bulk, [true, false, true], "{report}");
    assert!(
        direct.status.success() && loose_gone,
        "{}",
        text(&direct.stderr)
    );
}
