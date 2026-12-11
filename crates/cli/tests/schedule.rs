//! `dclean schedule` in a temporary HOME, with fake `launchctl` and `systemctl` first on PATH
//! that only log their arguments. Windows has no launchctl or systemctl.
#![cfg(unix)]

mod common;

use std::fs::{self, File};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn temp(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("dclean-cli-schedule-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("home/w/web/node_modules")).unwrap();
    fs::write(dir.join("home/w/web/package.json"), "{}").unwrap();
    fs::write(dir.join("home/w/web/node_modules/f"), vec![1u8; 4096]).unwrap();
    fs::create_dir_all(dir.join("bin")).unwrap();
    for tool in ["launchctl", "systemctl"] {
        let fake = dir.join("bin").join(tool);
        fs::write(
            &fake,
            "#!/bin/sh\necho \"$(basename \"$0\") $*\" >> \"$DCLEAN_FAKE_LOG\"\n",
        )
        .unwrap();
        fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();
    }
    dir
}

fn dclean(dir: &Path, args: &[&str]) -> Output {
    let path = format!("{}:/usr/bin:/bin", dir.join("bin").display());
    Command::new(env!("CARGO_BIN_EXE_dclean"))
        .env("HOME", dir.join("home"))
        .env("XDG_CONFIG_HOME", common::no_engines(dir.join("config")))
        .env("PATH", path)
        .env("DCLEAN_FAKE_LOG", dir.join("fake.log"))
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn add(dir: &Path, name: &str) {
    let root = dir.join("home/w").display().to_string();
    let out = dclean(dir, &["schedule", "add", name, &root, "--every", "daily"]);
    assert!(out.status.success(), "{}", text(&out.stderr));
}

fn log(dir: &Path) -> Vec<String> {
    fs::read_to_string(dir.join("fake.log"))
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

fn uid(dir: &Path) -> u32 {
    use std::os::unix::fs::MetadataExt;
    fs::metadata(dir).unwrap().uid()
}

fn units(dir: &Path, name: &str) -> Vec<PathBuf> {
    if cfg!(target_os = "macos") {
        let file = format!("dev.d0whc3r.dclean.report.{name}.plist");
        return vec![dir.join("home/Library/LaunchAgents").join(file)];
    }
    let user = dir.join("config/systemd/user");
    vec![
        user.join(format!("dclean-report-{name}.service")),
        user.join(format!("dclean-report-{name}.timer")),
    ]
}

fn schedules(dir: &Path) -> PathBuf {
    dir.join("config/dclean/schedules")
}

fn list(dir: &Path) -> serde_json::Value {
    let out = dclean(dir, &["schedule", "list", "--json"]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    serde_json::from_slice(&out.stdout).unwrap()
}

#[cfg(unix)]
#[test]
fn schedule_add_writes_a_user_unit_that_only_runs_the_report() {
    let dir = temp("add");
    add(&dir, "daily");
    let unit = fs::read_to_string(&units(&dir, "daily")[0]).unwrap();
    let timer = units(&dir, "daily")
        .get(1)
        .map(|t| fs::read_to_string(t).unwrap());
    let spec = fs::read_to_string(schedules(&dir).join("daily.toml")).unwrap();
    let mode = fs::metadata(schedules(&dir)).unwrap().permissions().mode() & 0o777;
    let calls = log(&dir);
    let listed = list(&dir);
    let uid = uid(&dir);
    fs::remove_dir_all(&dir).unwrap();

    let exe = env!("CARGO_BIN_EXE_dclean");
    if cfg!(target_os = "macos") {
        let args: Vec<_> = unit
            .split("<array>")
            .nth(1)
            .unwrap()
            .split("</array>")
            .next()
            .unwrap()
            .lines()
            .filter_map(|l| l.trim().strip_prefix("<string>")?.strip_suffix("</string>"))
            .collect();
        assert_eq!(args, [exe, "schedule", "run", "daily"]);
        let plist = plist_name("daily");
        assert!(
            calls.iter().all(
                |c| c.starts_with(&format!("launchctl bootstrap gui/{uid} "))
                    && c.ends_with(&plist)
            ),
            "{calls:?}"
        );
    } else {
        let exec: Vec<_> = unit.lines().filter(|l| l.starts_with("Exec")).collect();
        // `current_exe` is the real path on Linux.
        let exe = dunce::canonicalize(exe).unwrap();
        let exec_start = format!("ExecStart=\"{}\" schedule run daily", exe.display());
        assert_eq!(exec, [exec_start]);
        assert!(timer.unwrap().contains("OnCalendar=*-*-* 09:00:00"));
        assert_eq!(
            calls,
            [
                "systemctl --user daemon-reload",
                "systemctl --user enable --now dclean-report-daily.timer"
            ]
        );
    }
    assert_eq!(calls.len(), if cfg!(target_os = "macos") { 1 } else { 2 });
    assert!(!spec.contains("command"), "{spec}");
    assert!(spec.contains("every = \"daily\""), "{spec}");
    assert_eq!(mode, 0o700);
    assert_eq!(listed["schedules"][0]["health"], "never", "{listed}");
    assert_eq!(listed["schedules"][0]["root"], "~/w", "{listed}");
}

fn plist_name(name: &str) -> String {
    format!("dev.d0whc3r.dclean.report.{name}.plist")
}

#[test]
fn schedule_pause_resume_remove_drive_the_user_scheduler() {
    let dir = temp("cycle");
    add(&dir, "weekly");
    let pause = dclean(&dir, &["schedule", "pause", "weekly"]);
    let paused = list(&dir);
    let again = dclean(&dir, &["schedule", "pause", "weekly"]);
    let resume = dclean(&dir, &["schedule", "resume", "weekly"]);
    let resumed = list(&dir);
    let remove = dclean(&dir, &["schedule", "remove", "weekly"]);
    let removed = list(&dir);
    let left: Vec<_> = units(&dir, "weekly").iter().map(|u| u.exists()).collect();
    let spec_left = schedules(&dir).join("weekly.toml").exists();
    let calls = log(&dir);
    let uid = uid(&dir);
    fs::remove_dir_all(&dir).unwrap();

    for out in [&pause, &resume, &remove] {
        assert!(out.status.success(), "{}", text(&out.stderr));
    }
    assert_eq!(again.status.code(), Some(1));
    assert_eq!(paused["schedules"][0]["health"], "paused", "{paused}");
    assert_eq!(resumed["schedules"][0]["paused"], false, "{resumed}");
    assert_eq!(removed["schedules"], serde_json::json!([]), "{removed}");
    assert!(left.iter().all(|e| !e), "{left:?}");
    assert!(!spec_left);
    let expected: Vec<String> = if cfg!(target_os = "macos") {
        let plist = dir
            .join("home/Library/LaunchAgents")
            .join(plist_name("weekly"))
            .display()
            .to_string();
        let bootstrap = format!("launchctl bootstrap gui/{uid} {plist}");
        let bootout = format!("launchctl bootout gui/{uid}/dev.d0whc3r.dclean.report.weekly");
        vec![bootstrap.clone(), bootout.clone(), bootstrap, bootout]
    } else {
        let timer = "dclean-report-weekly.timer";
        vec![
            "systemctl --user daemon-reload".into(),
            format!("systemctl --user enable --now {timer}"),
            format!("systemctl --user disable --now {timer}"),
            format!("systemctl --user enable --now {timer}"),
            format!("systemctl --user disable --now {timer}"),
            "systemctl --user daemon-reload".into(),
        ]
    };
    assert_eq!(calls, expected);
}

#[test]
fn schedule_refuses_a_bad_name_and_an_unknown_spec_field() {
    let dir = temp("refuse");
    let root = dir.join("home/w").display().to_string();
    let bad = dclean(
        &dir,
        &["schedule", "add", "Bad_Name", &root, "--every", "daily"],
    );
    fs::create_dir_all(schedules(&dir)).unwrap();
    fs::write(
        schedules(&dir).join("evil.toml"),
        format!(
            "root = \"{root}\"\nevery = \"daily\"\nat = \"09:00\"\npaused = false\n\
             created_at = \"2026-01-01T00:00:00Z\"\ncommand = \"rm -rf ~\"\n"
        ),
    )
    .unwrap();
    let evil = dclean(&dir, &["schedule", "run", "evil"]);
    let status_written = schedules(&dir).join("evil.status.json").exists();
    let calls = log(&dir);
    fs::remove_dir_all(&dir).unwrap();

    assert_eq!(bad.status.code(), Some(2), "{}", text(&bad.stderr));
    assert_eq!(evil.status.code(), Some(1));
    let error: serde_json::Value = serde_json::from_slice(&evil.stderr).unwrap();
    let message = error["error"]["message"].as_str().unwrap();
    assert!(message.contains("unknown field"), "{message}");
    assert!(!status_written);
    assert!(calls.is_empty(), "{calls:?}");
}

#[test]
fn overlap_schedule_run_while_locked_exits_1_and_keeps_status() {
    let dir = temp("overlap");
    add(&dir, "busy");
    let first = dclean(&dir, &["schedule", "run", "busy"]);
    assert!(first.status.success(), "{}", text(&first.stderr));
    let status = schedules(&dir).join("busy.status.json");
    let report = dir.join("config/dclean/reports/busy.json");
    let (status_before, report_before) = (fs::read(&status).unwrap(), fs::read(&report).unwrap());

    let lock = File::open(schedules(&dir).join("busy.lock")).unwrap();
    lock.try_lock().unwrap();
    let second = dclean(&dir, &["schedule", "run", "busy"]);
    let listed = list(&dir);
    drop(lock);
    let (status_after, report_after) = (fs::read(&status).unwrap(), fs::read(&report).unwrap());
    fs::remove_dir_all(&dir).unwrap();

    assert_eq!(second.status.code(), Some(1));
    assert!(
        text(&second.stderr).contains("still running"),
        "{}",
        text(&second.stderr)
    );
    assert_eq!(status_before, status_after);
    assert_eq!(report_before, report_after);
    assert_eq!(listed["schedules"][0]["health"], "running", "{listed}");
    let saved: serde_json::Value = serde_json::from_slice(&report_after).unwrap();
    assert_eq!(saved["schedule"], "busy", "{saved}");
}

#[test]
fn missed_schedule_list_shows_a_run_that_did_not_happen() {
    let dir = temp("missed");
    add(&dir, "late");
    add(&dir, "fresh");
    let spec = schedules(&dir).join("late.toml");
    let text_spec = fs::read_to_string(&spec).unwrap();
    let old: String = text_spec
        .lines()
        .map(|l| {
            if l.starts_with("created_at") {
                "created_at = \"2020-01-01T00:00:00Z\"\n".to_owned()
            } else {
                format!("{l}\n")
            }
        })
        .collect();
    fs::write(&spec, old).unwrap();
    let listed = list(&dir);
    let table = dclean(&dir, &["schedule", "list"]);
    fs::remove_dir_all(&dir).unwrap();

    let health: Vec<_> = listed["schedules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| (s["name"].as_str().unwrap(), s["health"].as_str().unwrap()))
        .collect();
    assert_eq!(health, [("fresh", "never"), ("late", "missed")]);
    assert!(text(&table.stdout).contains("missed"));
}

#[test]
fn output_failure_schedule_run_records_a_failed_status() {
    let dir = temp("failed");
    add(&dir, "nowhere");
    fs::write(dir.join("config/dclean/reports"), "a file, not a folder").unwrap();
    let out = dclean(&dir, &["schedule", "run", "nowhere"]);
    let status: serde_json::Value =
        serde_json::from_slice(&fs::read(schedules(&dir).join("nowhere.status.json")).unwrap())
            .unwrap();
    let listed = list(&dir);
    fs::remove_dir_all(&dir).unwrap();

    assert_eq!(out.status.code(), Some(1));
    let error: serde_json::Value = serde_json::from_slice(&out.stderr).unwrap();
    assert!(
        error["error"]["message"]
            .as_str()
            .unwrap()
            .contains("reports"),
        "{error}"
    );
    assert_eq!(status["exit_code"], 1, "{status}");
    assert!(status["ended_at"].is_string(), "{status}");
    assert!(
        status["error"].as_str().unwrap().contains("reports"),
        "{status}"
    );
    assert_eq!(listed["schedules"][0]["health"], "failed", "{listed}");
}
