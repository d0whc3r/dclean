//! `dclean schedule`: read-only storage reports that launchd (macOS), a systemd user timer
//! (Linux), or Task Scheduler (Windows) runs as the current user. A unit runs only `dclean schedule run NAME`, which scans
//! and writes a report; no schedule can clean.

use std::fs::{self, File, OpenOptions, TryLockError};
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use clap::{Subcommand, ValueEnum};
use dclean_app::{App, json_document, rfc3339};
use dclean_core::{Config, config_dir, expand_home};
use serde::{Deserialize, Serialize};

use crate::report::{self, home_form, write_private};
use crate::{absolute, err, print_json};

#[derive(Subcommand)]
pub enum ScheduleAction {
    /// Add a schedule and register it with launchd (macOS) or a systemd user timer (Linux).
    Add {
        #[arg(value_parser = parse_name)]
        name: String,
        /// Folder to scan. Defaults to the start folder of `dclean scan`.
        root: Option<PathBuf>,
        #[arg(long, value_enum)]
        every: Every,
        /// Local time of the run, HH:MM. A weekly report runs on Monday.
        #[arg(long, default_value = "09:00", value_parser = parse_at)]
        at: String,
    },
    /// List the schedules with the health of each one and its last run.
    List {
        #[arg(long)]
        json: bool,
    },
    /// Stop the runs of a schedule and keep its files.
    Pause {
        #[arg(value_parser = parse_name)]
        name: String,
    },
    /// Start the runs of a paused schedule again.
    Resume {
        #[arg(value_parser = parse_name)]
        name: String,
    },
    /// Unregister a schedule and delete its unit, spec, status, lock, and report.
    Remove {
        #[arg(value_parser = parse_name)]
        name: String,
    },
    /// Scan now, write the report, and record the status. The scheduler runs this command.
    Run {
        #[arg(value_parser = parse_name)]
        name: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Every {
    Daily,
    Weekly,
}

impl Every {
    fn seconds(self) -> u64 {
        match self {
            Every::Daily => 86_400,
            Every::Weekly => 7 * 86_400,
        }
    }
}

/// `schedules/NAME.toml`. It has no command: the unit runs `dclean schedule run NAME` only.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Spec {
    root: String,
    every: Every,
    at: String,
    paused: bool,
    created_at: String,
}

/// `schedules/NAME.status.json`: the last run, written when it starts and again when it ends.
#[derive(Clone, Serialize, Deserialize)]
struct Status {
    schema_version: u32,
    schedule: String,
    started_at: String,
    ended_at: Option<String>,
    exit_code: Option<i32>,
    error: Option<String>,
    partial: bool,
    report: Option<String>,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Health {
    Paused,
    Never,
    Running,
    Interrupted,
    Failed,
    Partial,
    Missed,
    Ok,
}

#[derive(Serialize)]
struct Listed {
    name: String,
    root: String,
    every: Every,
    at: String,
    paused: bool,
    created_at: String,
    health: Health,
    last_run: Option<Status>,
}

pub fn run(app: &App, config: &Config, dir: &Path, action: ScheduleAction) -> Result<()> {
    match action {
        ScheduleAction::Add {
            name,
            root,
            every,
            at,
        } => add(config, dir, &name, root, every, at),
        ScheduleAction::List { json } => list(dir, json),
        ScheduleAction::Pause { name } => set_paused(dir, &name, true),
        ScheduleAction::Resume { name } => set_paused(dir, &name, false),
        ScheduleAction::Remove { name } => remove(dir, &name),
        ScheduleAction::Run { name } => {
            if let Err(e) = run_now(app, dir, &name) {
                let document = json_document(&serde_json::json!({
                    "error": { "message": format!("{e:#}") }
                }))
                .map_err(err)?;
                eprintln!("{}", serde_json::to_string_pretty(&document)?);
                std::process::exit(1);
            }
            Ok(())
        }
    }
}

fn add(
    config: &Config,
    dir: &Path,
    name: &str,
    root: Option<PathBuf>,
    every: Every,
    at: String,
) -> Result<()> {
    refuse_root()?;
    let spec_file = file(dir, name, "toml");
    if spec_file.exists() {
        bail!("a schedule named {name} exists");
    }
    let root = match root {
        Some(root) => absolute(&root)?,
        None => config.scan.default_root().display().to_string(),
    };
    if !Path::new(&root).is_dir() {
        bail!("{root} is not a folder");
    }
    private_dir(&dir.join("schedules"))?;
    let spec = Spec {
        root,
        every,
        at,
        paused: false,
        created_at: rfc3339(SystemTime::now()),
    };
    write_private(&spec_file, toml::to_string(&spec)?.as_bytes())?;
    let registered = write_units(name, &spec).and_then(|()| {
        if cfg!(target_os = "linux") {
            systemctl(&["daemon-reload"])?;
        }
        enable(name)
    });
    if let Err(e) = registered {
        for f in unit_files(name).iter().chain([&spec_file]) {
            let _ = fs::remove_file(f);
        }
        let _ = unregister(name);
        return Err(e);
    }
    println_clean!("added {name}: {}", registration(name));
    Ok(())
}

fn list(dir: &Path, json: bool) -> Result<()> {
    let mut names: Vec<String> = match fs::read_dir(dir.join("schedules")) {
        Ok(entries) => entries
            .filter_map(|e| {
                let name = e.ok()?.file_name().into_string().ok()?;
                Some(name.strip_suffix(".toml")?.to_owned())
            })
            .collect(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(e.into()),
    };
    names.sort();
    let now = unix_now();
    let mut listed = Vec::new();
    for name in names {
        let spec = load(dir, &name)?;
        let status: Option<Status> = fs::read(file(dir, &name, "status.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok());
        let health = health(
            &spec,
            status.as_ref(),
            locked(&file(dir, &name, "lock")),
            now,
        );
        listed.push(Listed {
            root: home_form(Path::new(&spec.root)),
            name,
            every: spec.every,
            at: spec.at,
            paused: spec.paused,
            created_at: spec.created_at,
            health,
            last_run: status,
        });
    }
    if json {
        return print_json(&serde_json::json!({ "schedules": listed }));
    }
    for s in listed {
        let health = serde_json::to_value(&s.health)?;
        let every = serde_json::to_value(s.every)?;
        println_clean!(
            "{:<20} {:<7} {}  {:<12} {}",
            s.name,
            every.as_str().unwrap_or_default(),
            s.at,
            health.as_str().unwrap_or_default(),
            s.root
        );
    }
    Ok(())
}

fn set_paused(dir: &Path, name: &str, paused: bool) -> Result<()> {
    let mut spec = load(dir, name)?;
    match (spec.paused, paused) {
        (true, true) => bail!("{name} is already paused"),
        (false, false) => bail!("{name} is not paused"),
        (_, true) => disable(name)?,
        (_, false) => enable(name)?,
    }
    spec.paused = paused;
    write_private(&file(dir, name, "toml"), toml::to_string(&spec)?.as_bytes())
}

fn remove(dir: &Path, name: &str) -> Result<()> {
    let spec = load(dir, name)?;
    if !spec.paused
        && let Err(e) = disable(name)
    {
        eprintln_clean!("{e:#}");
    }
    for f in unit_files(name) {
        remove_file(&f)?;
    }
    unregister(name)?;
    if cfg!(target_os = "linux") {
        systemctl(&["daemon-reload"])?;
    }
    for f in [
        file(dir, name, "status.json"),
        file(dir, name, "lock"),
        dir.join("reports").join(format!("{name}.json")),
        file(dir, name, "toml"),
    ] {
        remove_file(&f)?;
    }
    Ok(())
}

/// Scans the root of the schedule and writes `reports/NAME.json`, with the status before and
/// after. A second run of the same schedule waits for nothing: it fails at once.
fn run_now(app: &App, dir: &Path, name: &str) -> Result<()> {
    refuse_root()?;
    let spec = load(dir, name)?;
    if spec.paused {
        bail!("{name} is paused: run `dclean schedule resume {name}` first");
    }
    let mut options = OpenOptions::new();
    options.create(true).truncate(false).write(true);
    #[cfg(unix)]
    options.mode(0o600);
    let lock = options.open(file(dir, name, "lock"))?;
    match lock.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => bail!("a run of {name} is still running"),
        Err(TryLockError::Error(e)) => return Err(e.into()),
    }
    let mut status = Status {
        schema_version: dclean_app::JSON_SCHEMA_VERSION,
        schedule: name.to_owned(),
        started_at: rfc3339(SystemTime::now()),
        ended_at: None,
        exit_code: None,
        error: None,
        partial: false,
        report: None,
    };
    write_status(dir, &status)?;
    let reports = dir.join("reports");
    let report_file = reports.join(format!("{name}.json"));
    let result = private_dir(&reports)
        .and_then(|()| report::build(app, Some(spec.root), Some(name)))
        .and_then(|r| {
            write_private(&report_file, report::render(&r, true)?.as_bytes())?;
            Ok(r.partial)
        });
    status.ended_at = Some(rfc3339(SystemTime::now()));
    match &result {
        Ok(partial) => {
            status.exit_code = Some(0);
            status.partial = *partial;
            status.report = Some(home_form(&report_file));
        }
        Err(e) => {
            status.exit_code = Some(1);
            status.error = Some(format!("{e:#}"));
        }
    }
    write_status(dir, &status)?;
    result.map(drop)
}

/// The health of a schedule, from the status of its last run and its lock, at `now` (Unix
/// seconds). A run is missed when the last start (or the creation) is older than the period
/// plus one hour.
fn health(spec: &Spec, status: Option<&Status>, locked: bool, now: u64) -> Health {
    if spec.paused {
        return Health::Paused;
    }
    if locked {
        return Health::Running;
    }
    let last = status.map_or(&spec.created_at, |s| &s.started_at);
    let late = unix_secs(last).is_some_and(|t| now.saturating_sub(t) > spec.every.seconds() + 3600);
    match status {
        Some(s) if s.ended_at.is_none() => Health::Interrupted,
        Some(s) if s.exit_code != Some(0) => Health::Failed,
        _ if late => Health::Missed,
        Some(s) if s.partial => Health::Partial,
        Some(_) => Health::Ok,
        None => Health::Never,
    }
}

#[cfg(unix)]
fn refuse_root() -> Result<()> {
    refuse_uid(rustix::process::geteuid().as_raw())
}

// ponytail: Windows does not refuse an elevated shell: the check needs a token API that is
// unsafe. Read the token elevation if elevated schedules cause trouble.
#[cfg(windows)]
fn refuse_root() -> Result<()> {
    Ok(())
}

#[cfg(unix)]
fn refuse_uid(uid: u32) -> Result<()> {
    if uid == 0 {
        bail!("dclean schedule does not run as root: run it as the user whose files it reports");
    }
    Ok(())
}

fn parse_name(name: &str) -> Result<String, String> {
    let allowed = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit();
    let ok = name.len() <= 32
        && name.starts_with(allowed)
        && name.chars().all(|c| allowed(c) || c == '-');
    if !ok {
        return Err("use 1 to 32 of a-z, 0-9, and -, and start with a letter or a digit".into());
    }
    Ok(name.to_owned())
}

fn parse_at(at: &str) -> Result<String, String> {
    hour_minute(at)
        .map(|(h, m)| format!("{h:02}:{m:02}"))
        .ok_or_else(|| "use HH:MM, for example 09:00".into())
}

fn hour_minute(at: &str) -> Option<(u8, u8)> {
    let (h, m) = at.split_once(':')?;
    let (h, m) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then_some((h, m))
}

/// "2026-12-07T10:00:00Z" as Unix seconds, the inverse of [`rfc3339`].
fn unix_secs(text: &str) -> Option<u64> {
    let n = |range: std::ops::Range<usize>| text.get(range)?.parse::<u64>().ok();
    let (year, month, day) = (n(0..4)?, n(5..7)?, n(8..10)?);
    // Days from a civil date: http://howardhinnant.github.io/date_algorithms.html#days_from_civil
    let year = if month <= 2 {
        year.checked_sub(1)?
    } else {
        year
    };
    let (era, yoe) = (year / 400, year % 400);
    let doy = (153 * ((month + 9) % 12) + 2) / 5 + day.checked_sub(1)?;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = (era * 146_097 + doe).checked_sub(719_468)?;
    Some(days * 86_400 + n(11..13)? * 3600 + n(14..16)? * 60 + n(17..19)?)
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn file(dir: &Path, name: &str, ext: &str) -> PathBuf {
    dir.join("schedules").join(format!("{name}.{ext}"))
}

fn load(dir: &Path, name: &str) -> Result<Spec> {
    let path = file(dir, name, "toml");
    let text = fs::read_to_string(&path).with_context(|| format!("no schedule named {name}"))?;
    toml::from_str(&text).with_context(|| format!("cannot read {}", path.display()))
}

fn write_status(dir: &Path, status: &Status) -> Result<()> {
    let text = serde_json::to_string_pretty(status)? + "\n";
    write_private(&file(dir, &status.schedule, "status.json"), text.as_bytes())
}

fn private_dir(path: &Path) -> Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    builder.mode(0o700);
    builder
        .create(path)
        .with_context(|| format!("cannot create {}", path.display()))
}

fn remove_file(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(e).with_context(|| format!("cannot delete {}", path.display()))
        }
        _ => Ok(()),
    }
}

/// True while a run holds the lock of the schedule.
fn locked(path: &Path) -> bool {
    File::open(path).is_ok_and(|f| matches!(f.try_lock(), Err(TryLockError::WouldBlock)))
}

// The scheduler: launchd on macOS, a systemd user timer on Linux, Task Scheduler on Windows. Each
// runs by bare name, so a test puts fakes first on PATH.

fn label(name: &str) -> String {
    format!("dev.d0whc3r.dclean.report.{name}")
}

/// The config folder of the user, which the unit pins so the run finds this schedule.
fn xdg_config_home() -> PathBuf {
    let dir = config_dir();
    dir.parent().map_or(dir.clone(), Path::to_path_buf)
}

/// The plist on macOS; the service, then the timer, on Linux; none on Windows, where Task
/// Scheduler keeps the task.
fn unit_files(name: &str) -> Vec<PathBuf> {
    if cfg!(windows) {
        return Vec::new();
    }
    if cfg!(target_os = "macos") {
        let agents = expand_home("~/Library/LaunchAgents");
        return vec![agents.join(format!("{}.plist", label(name)))];
    }
    let user = xdg_config_home().join("systemd/user");
    vec![
        user.join(format!("dclean-report-{name}.service")),
        user.join(format!("dclean-report-{name}.timer")),
    ]
}

/// Where the schedule is registered: its first unit file, or its task on Windows.
fn registration(name: &str) -> String {
    match unit_files(name).first() {
        Some(file) => file.display().to_string(),
        None => format!("the task {} of Task Scheduler", task(name)),
    }
}

/// The name of the task of a schedule in Task Scheduler, in the folder `dclean`.
fn task(name: &str) -> String {
    format!(r"dclean\report-{name}")
}

#[cfg(windows)]
fn write_units(name: &str, spec: &Spec) -> Result<()> {
    let exe = std::env::current_exe()?.display().to_string();
    let (hour, minute) = hour_minute(&spec.at).with_context(|| format!("bad time {}", spec.at))?;
    let start = format!("{hour:02}:{minute:02}");
    // The task runs as the user, with the environment of the user, so it finds the same config.
    let command = format!("\"{exe}\" schedule run {name}");
    let task = task(name);
    let mut args = vec![
        "/Create", "/F", "/TN", &task, "/TR", &command, "/ST", &start,
    ];
    args.extend(match spec.every {
        Every::Daily => ["/SC", "DAILY"].as_slice(),
        Every::Weekly => ["/SC", "WEEKLY", "/D", "MON"].as_slice(),
    });
    call("schtasks", &args)
}

#[cfg(unix)]
fn write_units(name: &str, spec: &Spec) -> Result<()> {
    let exe = std::env::current_exe()?.display().to_string();
    let xdg = xdg_config_home().display().to_string();
    let at = hour_minute(&spec.at).with_context(|| format!("bad time {}", spec.at))?;
    let files = unit_files(name);
    let texts = if cfg!(target_os = "macos") {
        vec![plist(name, &exe, &xdg, spec.every, at)]
    } else {
        vec![service(name, &exe, &xdg), timer(name, spec.every, at)]
    };
    for (path, text) in files.iter().zip(texts) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, text).with_context(|| format!("cannot write {}", path.display()))?;
    }
    Ok(())
}

#[cfg(unix)]
fn enable(name: &str) -> Result<()> {
    if cfg!(target_os = "macos") {
        let plist = unit_files(name)[0].display().to_string();
        return call("launchctl", &["bootstrap", &gui_domain(), &plist]);
    }
    systemctl(&["enable", "--now", &format!("dclean-report-{name}.timer")])
}

#[cfg(windows)]
fn enable(name: &str) -> Result<()> {
    call("schtasks", &["/Change", "/TN", &task(name), "/ENABLE"])
}

#[cfg(unix)]
fn disable(name: &str) -> Result<()> {
    if cfg!(target_os = "macos") {
        let target = format!("{}/{}", gui_domain(), label(name));
        return call("launchctl", &["bootout", &target]);
    }
    systemctl(&["disable", "--now", &format!("dclean-report-{name}.timer")])
}

#[cfg(windows)]
fn disable(name: &str) -> Result<()> {
    call("schtasks", &["/Change", "/TN", &task(name), "/DISABLE"])
}

/// Deletes the task of a schedule on Windows. On Unix the unit files are the registration.
fn unregister(name: &str) -> Result<()> {
    if cfg!(windows) {
        return call("schtasks", &["/Delete", "/F", "/TN", &task(name)]);
    }
    Ok(())
}

#[cfg(unix)]
fn gui_domain() -> String {
    format!("gui/{}", rustix::process::getuid().as_raw())
}

fn systemctl(args: &[&str]) -> Result<()> {
    call("systemctl", &[&["--user"], args].concat())
}

fn call(tool: &str, args: &[&str]) -> Result<()> {
    let out = Command::new(tool)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .with_context(|| format!("cannot run {tool}"))?;
    if !out.status.success() {
        bail!(
            "`{tool} {}` failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(())
}

#[cfg(unix)]
fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// A double-quoted systemd value: `%` is a specifier, `\` and `"` are escapes.
#[cfg(unix)]
fn systemd_quote(text: &str) -> String {
    let text = text
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('%', "%%");
    format!("\"{text}\"")
}

#[cfg(unix)]
fn plist(name: &str, exe: &str, xdg: &str, every: Every, (hour, minute): (u8, u8)) -> String {
    let weekday = match every {
        Every::Daily => "",
        Every::Weekly => "\n        <key>Weekday</key>\n        <integer>1</integer>",
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{label}</string>
    <key>ProgramArguments</key>
    <array>
        <string>{exe}</string>
        <string>schedule</string>
        <string>run</string>
        <string>{name}</string>
    </array>
    <key>EnvironmentVariables</key>
    <dict>
        <key>XDG_CONFIG_HOME</key>
        <string>{xdg}</string>
    </dict>
    <key>StartCalendarInterval</key>
    <dict>
        <key>Hour</key>
        <integer>{hour}</integer>
        <key>Minute</key>
        <integer>{minute}</integer>{weekday}
    </dict>
    <key>ProcessType</key>
    <string>Background</string>
    <key>LowPriorityIO</key>
    <true/>
    <key>Nice</key>
    <integer>10</integer>
</dict>
</plist>
"#,
        label = label(name),
        exe = xml_escape(exe),
        xdg = xml_escape(xdg),
    )
}

#[cfg(unix)]
fn service(name: &str, exe: &str, xdg: &str) -> String {
    format!(
        "[Unit]\nDescription=dclean storage report {name}\n\n[Service]\nType=oneshot\n\
         ExecStart={} schedule run {name}\nEnvironment={}\nNice=10\nIOSchedulingClass=idle\n\
         NoNewPrivileges=yes\n",
        systemd_quote(exe).replace('$', "$$"),
        systemd_quote(&format!("XDG_CONFIG_HOME={xdg}")),
    )
}

#[cfg(unix)]
fn timer(name: &str, every: Every, (hour, minute): (u8, u8)) -> String {
    let day = match every {
        Every::Daily => "",
        Every::Weekly => "Mon ",
    };
    format!(
        "[Unit]\nDescription=dclean storage report {name}\n\n[Timer]\n\
         OnCalendar={day}*-*-* {hour:02}:{minute:02}:00\nPersistent=true\n\n\
         [Install]\nWantedBy=timers.target\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn schedule_units_name_only_schedule_run() {
        let exe = "/opt/d clean/<dclean>";
        let p = plist("daily", exe, "/home/u/.config", Every::Weekly, (9, 5));
        let args = p
            .split("<array>")
            .nth(1)
            .and_then(|rest| rest.split("</array>").next())
            .unwrap();
        let strings: Vec<_> = args
            .lines()
            .filter_map(|l| l.trim().strip_prefix("<string>")?.strip_suffix("</string>"))
            .collect();
        assert_eq!(
            strings,
            ["/opt/d clean/&lt;dclean&gt;", "schedule", "run", "daily"]
        );
        assert!(p.contains("<key>Weekday</key>\n        <integer>1</integer>"));
        assert!(p.contains("<integer>5</integer>"));

        let s = service("daily", "/opt/50%/dclean", "/home/u/.config");
        let exec: Vec<_> = s.lines().filter(|l| l.starts_with("Exec")).collect();
        assert_eq!(exec, ["ExecStart=\"/opt/50%%/dclean\" schedule run daily"]);
        assert!(s.contains("Environment=\"XDG_CONFIG_HOME=/home/u/.config\"\n"));
        assert!(s.contains("NoNewPrivileges=yes"));

        let t = timer("daily", Every::Weekly, (9, 5));
        assert!(t.contains("OnCalendar=Mon *-*-* 09:05:00\n"));
        assert!(t.contains("Persistent=true"));
        assert!(timer("x", Every::Daily, (23, 0)).contains("OnCalendar=*-*-* 23:00:00\n"));
    }

    #[cfg(unix)]
    #[test]
    fn schedule_refuses_root_uid() {
        assert!(refuse_uid(0).is_err());
        assert!(refuse_uid(501).is_ok());
    }

    #[test]
    fn schedule_names_and_times_are_checked() {
        assert!(parse_name("daily-home2").is_ok());
        for bad in ["", "-x", "Daily", "a_b", "a/b", &"a".repeat(33)] {
            assert!(parse_name(bad).is_err(), "{bad}");
        }
        assert_eq!(parse_at("7:5"), Ok("07:05".into()));
        assert!(parse_at("24:00").is_err());
        assert!(parse_at("09").is_err());
    }

    #[test]
    fn schedule_health_missed_failed_running_interrupted() {
        let day = 86_400;
        let now = 1_800_000_000;
        let at = |secs: u64| rfc3339(UNIX_EPOCH + std::time::Duration::from_secs(secs));
        assert_eq!(unix_secs(&at(now)), Some(now));
        let spec = |paused| Spec {
            root: "/w".into(),
            every: Every::Daily,
            at: "09:00".into(),
            paused,
            created_at: at(now - 2 * day),
        };
        let run = |started: u64, ended: bool, exit_code: i32, partial: bool| Status {
            schema_version: 1,
            schedule: "x".into(),
            started_at: at(started),
            ended_at: ended.then(|| at(started + 60)),
            exit_code: ended.then_some(exit_code),
            error: None,
            partial,
            report: None,
        };
        let recent = now - 3600;
        let h = |paused, status: Option<Status>, locked| {
            health(&spec(paused), status.as_ref(), locked, now)
        };
        assert_eq!(h(true, None, false), Health::Paused);
        assert_eq!(h(false, None, true), Health::Running);
        assert_eq!(h(false, None, false), Health::Missed);
        assert_eq!(
            h(false, Some(run(recent, false, 0, false)), false),
            Health::Interrupted
        );
        assert_eq!(
            h(false, Some(run(recent, true, 1, false)), false),
            Health::Failed
        );
        assert_eq!(
            h(false, Some(run(recent, true, 0, true)), false),
            Health::Partial
        );
        assert_eq!(
            h(false, Some(run(recent, true, 0, false)), false),
            Health::Ok
        );
        assert_eq!(
            h(false, Some(run(now - day - 7200, true, 0, false)), false),
            Health::Missed
        );
        let fresh = Spec {
            created_at: at(recent),
            ..spec(false)
        };
        assert_eq!(health(&fresh, None, false, now), Health::Never);
    }
}
