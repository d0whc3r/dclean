//! `dclean clean --jobs` on projects under a temporary HOME, with a rule of the test.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// A HOME with `projects` projects, each with a `mark` file and an `art` folder, and the rule
/// `slow` that cleans `art` with `cmd`. Returns the `art` folders.
fn setup(dir: &Path, projects: usize, cmd: &str) -> Vec<PathBuf> {
    let _ = fs::remove_dir_all(dir);
    let rules = dir.join("config/dclean/rules.d");
    fs::create_dir_all(&rules).unwrap();
    fs::write(
        rules.join("slow.toml"),
        format!(
            "[[rule]]\nid = \"slow\"\nname = \"Slow\"\nsafety = \"safe\"\nmarkers = [\"mark\"]\n\
             dirs = [\"art\"]\nclean_cmd = \"{cmd}\"\n"
        ),
    )
    .unwrap();
    (0..projects)
        .map(|i| {
            let project = dir.join(format!("home/p{i}"));
            fs::create_dir_all(project.join("art")).unwrap();
            fs::write(project.join("mark"), "").unwrap();
            fs::write(project.join("art/f"), vec![1u8; 8192]).unwrap();
            project.join("art")
        })
        .collect()
}

/// `dclean clean <args>` with the HOME and the config of `dir`.
fn clean(dir: &Path, args: &[&str]) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_dclean"));
    cmd.env("HOME", dir.join("home"))
        .env("XDG_CONFIG_HOME", common::no_engines(dir.join("config")))
        .arg("clean")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    cmd
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// A folder in the real path of the temp folder: dclean skips a cache path with a symlink
/// component, such as `/var` on macOS.
fn temp(name: &str) -> PathBuf {
    std::env::temp_dir()
        .canonicalize()
        .unwrap()
        .join(format!("dclean-cli-jobs-{name}-{}", std::process::id()))
}

#[test]
fn clean_jobs_cleans_every_path_through_the_registry() {
    let dir = temp("delete");
    let arts = setup(&dir, 3, "true");
    let paths: Vec<String> = arts.iter().map(|a| a.display().to_string()).collect();
    let mut args = vec!["--jobs", "2", "--method", "delete", "--yes"];
    args.extend(paths.iter().map(String::as_str));

    let out = clean(&dir, &args).output().unwrap();
    let gone = arts.iter().all(|a| !a.exists());
    fs::remove_dir_all(&dir).unwrap();

    let stdout = text(&out.stdout);
    assert!(out.status.success(), "{stdout}{}", text(&out.stderr));
    assert_eq!(stdout.matches("freed ").count(), 3, "{stdout}");
    assert!(gone);
}

#[test]
fn clean_jobs_refuses_more_than_four() {
    let dir = temp("five");
    let arts = setup(&dir, 1, "true");

    let out = clean(&dir, &["--jobs", "5", &arts[0].display().to_string()])
        .output()
        .unwrap();
    let kept = arts[0].exists();
    fs::remove_dir_all(&dir).unwrap();

    assert!(!out.status.success());
    assert!(text(&out.stderr).contains("1..=4"), "{}", text(&out.stderr));
    assert!(kept);
}

#[test]
fn clean_jobs_ctrl_c_cancels_the_queued_jobs() {
    let dir = temp("ctrl-c");
    let arts = setup(&dir, 3, "touch started; sleep 2; rm -rf art");
    let paths: Vec<String> = arts.iter().map(|a| a.display().to_string()).collect();
    let mut args = vec!["--jobs", "1", "--command"];
    args.extend(paths.iter().map(String::as_str));
    let started = |art: &PathBuf| art.with_file_name("started").exists();

    let child = clean(&dir, &args).spawn().unwrap();
    let start = Instant::now();
    while !started(&arts[0]) {
        assert!(start.elapsed() < Duration::from_secs(10), "no job started");
        std::thread::sleep(Duration::from_millis(20));
    }
    Command::new("kill")
        .args(["-INT", &child.id().to_string()])
        .status()
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let ran: Vec<bool> = arts.iter().map(started).collect();
    let first_cleaned = !arts[0].exists();
    fs::remove_dir_all(&dir).unwrap();

    let stderr = text(&out.stderr);
    assert!(!out.status.success(), "the cancelled jobs fail the run");
    assert_eq!(ran, [true, false, false], "{stderr}");
    assert!(first_cleaned, "the running job ends by itself");
    assert_eq!(stderr.matches(": cancelled").count(), 2, "{stderr}");
}

#[test]
fn clean_json_and_text_report_freed_vs_trash_and_remaining_reclaimable() {
    let dir = temp("report");
    let arts = setup(&dir, 1, "rm -f art/f && echo x > art/keep");
    let art = arts[0].display().to_string();

    // Partial clean command leaves `art/keep` on disk: remaining_reclaimable_bytes > 0.
    let out = clean(&dir, &["--command", "--json", &art])
        .output()
        .unwrap();
    let stdout = text(&out.stdout);
    assert!(out.status.success(), "{stdout}{}", text(&out.stderr));
    let report: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(report["schema_version"], 1, "{report}");
    assert_eq!(report["results"][0]["method"], "command", "{report}");
    assert!(report["freed_bytes"].as_u64().unwrap() > 0, "{report}");
    assert_eq!(report["trashed_bytes"].as_u64().unwrap(), 0, "{report}");
    assert!(
        report["remaining_reclaimable_bytes"].as_u64().unwrap() > 0,
        "{report}"
    );
    assert_eq!(report["failed"].as_u64().unwrap(), 0, "{report}");

    // Permanent delete removes the rest: remaining_reclaimable_bytes == 0.
    let out_del = clean(&dir, &["--method", "delete", "--yes", "--json", &art])
        .output()
        .unwrap();
    let stdout_del = text(&out_del.stdout);
    assert!(
        out_del.status.success(),
        "{stdout_del}{}",
        text(&out_del.stderr)
    );
    let report_del: serde_json::Value = serde_json::from_str(&stdout_del).unwrap();
    assert!(
        report_del["freed_bytes"].as_u64().unwrap() > 0,
        "{report_del}"
    );
    assert_eq!(
        report_del["trashed_bytes"].as_u64().unwrap(),
        0,
        "{report_del}"
    );
    assert_eq!(
        report_del["remaining_reclaimable_bytes"].as_u64().unwrap(),
        0,
        "{report_del}"
    );

    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn caches_reports_reclaimable_bytes_in_json_and_text() {
    let dir = temp("caches");
    let _ = fs::remove_dir_all(&dir);
    let cache = dir.join("my-cache");
    let rules = dir.join("config/dclean/rules.d");
    fs::create_dir_all(&cache).unwrap();
    fs::create_dir_all(&rules).unwrap();
    fs::write(cache.join("blob"), vec![1u8; 8192]).unwrap();
    fs::write(
        dir.join("config/dclean/config.toml"),
        "protected = [\"~\"]\n",
    )
    .unwrap();
    fs::write(
        rules.join("tmp-cache.toml"),
        format!(
            "[[rule]]\nid = \"tmp-cache\"\nname = \"Tmp\"\nsafety = \"safe\"\npaths = [\"{}\"]\n",
            cache.display()
        ),
    )
    .unwrap();

    let run = |extra: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_dclean"))
            .env("HOME", dir.join("home"))
            .env("XDG_CONFIG_HOME", common::no_engines(dir.join("config")))
            .arg("caches")
            .args(extra)
            .output()
            .unwrap()
    };

    let json_out = run(&["--json"]);
    let text_out = run(&[]);
    fs::remove_dir_all(&dir).unwrap();

    assert!(json_out.status.success(), "{}", text(&json_out.stderr));
    let value: serde_json::Value = serde_json::from_slice(&json_out.stdout).unwrap();
    assert_eq!(value["schema_version"], 1, "{value}");
    assert!(value["reclaimable_bytes"].as_u64().unwrap() > 0, "{value}");
    // The built-in system rules also find caches of the host, such as /var/cache/apt on Linux.
    let mine = value["caches"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["path"].as_str().unwrap().ends_with("my-cache"))
        .count();
    assert_eq!(mine, 1, "{value}");

    assert!(text_out.status.success(), "{}", text(&text_out.stderr));
    assert!(
        text(&text_out.stdout).contains("Reclaimable in caches:"),
        "{}",
        text(&text_out.stdout)
    );
}

#[test]
fn json_contract_ctrl_c_prints_one_complete_report() {
    let dir = temp("ctrl-c-json");
    let arts = setup(&dir, 3, "touch started; sleep 2; rm -rf art");
    let paths: Vec<String> = arts.iter().map(|a| a.display().to_string()).collect();
    let mut args = vec!["--jobs", "1", "--command", "--json"];
    args.extend(paths.iter().map(String::as_str));

    let child = clean(&dir, &args).spawn().unwrap();
    let start = Instant::now();
    while !arts[0].with_file_name("started").exists() {
        assert!(start.elapsed() < Duration::from_secs(10), "no job started");
        std::thread::sleep(Duration::from_millis(20));
    }
    Command::new("kill")
        .args(["-INT", &child.id().to_string()])
        .status()
        .unwrap();
    let out = child.wait_with_output().unwrap();
    fs::remove_dir_all(&dir).unwrap();

    assert_eq!(out.status.code(), Some(1), "{}", text(&out.stderr));
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["schema_version"], 1, "{report}");
    let cancelled = report["results"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["ok"] == false && r["error"] == "cancelled")
        .count();
    assert_eq!(cancelled, 2, "{report}");
}
