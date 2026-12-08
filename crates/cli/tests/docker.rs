//! `dclean docker` with a fake `docker` first on PATH that prints recorded outputs.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../app/fixtures/docker");

/// A folder whose `bin/docker`, when `script` is set, answers `context inspect` with `context`
/// and runs `script` for anything else.
fn setup(name: &str, context: &str, script: Option<&str>) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dclean-cli-docker-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("bin")).unwrap();
    if let Some(script) = script {
        let fake = dir.join("bin/docker");
        fs::write(
            &fake,
            format!(
                "#!/bin/sh\nif [ \"$1\" = context ]; then echo '{context}'; exit 0; fi\n{script}\n"
            ),
        )
        .unwrap();
        fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();
    }
    dir
}

fn dclean(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_dclean"))
        .env("HOME", dir.join("home"))
        .env("XDG_CONFIG_HOME", dir.join("config"))
        .env("PATH", dir.join("bin"))
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

fn run(name: &str, context: &str, script: Option<&str>) -> (String, serde_json::Value) {
    let dir = setup(name, context, script);
    let plain = dclean(&dir, &["docker"]);
    let json = dclean(&dir, &["docker", "--json"]);
    fs::remove_dir_all(&dir).unwrap();
    assert!(
        plain.status.success(),
        "{}",
        String::from_utf8_lossy(&plain.stderr)
    );
    assert!(
        json.status.success(),
        "{}",
        String::from_utf8_lossy(&json.stderr)
    );
    (
        String::from_utf8_lossy(&plain.stdout).into_owned(),
        serde_json::from_slice(&json.stdout).unwrap(),
    )
}

const LOCAL: &str = "unix:///var/run/docker.sock";

#[test]
fn docker_cli_prints_the_engine_report_with_volumes_apart() {
    let cat = format!("/bin/cat '{FIXTURES}/df.jsonl'");
    let (text, json) = run("ok", LOCAL, Some(&cat));
    assert_eq!(json["schema_version"], 1, "{json}");
    assert_eq!(json["state"], "ok", "{json}");
    assert_eq!(json["endpoint"], LOCAL, "{json}");
    assert_eq!(json["categories"].as_array().unwrap().len(), 4, "{json}");
    assert_eq!(json["categories"][2]["kind"], "volumes", "{json}");
    assert_eq!(json["reclaimable_bytes"], 2_284_012_290u64, "{json}");
    assert!(
        text.contains("engine estimates, apart from host disk usage"),
        "{text}"
    );
    assert!(
        text.contains("possible user data, not in the total"),
        "{text}"
    );
    assert!(text.contains("Build cache"), "{text}");
}

/// The install folders outside HOME where `dclean docker` looks when PATH has no `docker`.
const SYSTEM_CLIS: [&str; 3] = [
    "/usr/local/bin/docker",
    "/opt/homebrew/bin/docker",
    "/Applications/Docker.app/Contents/Resources/bin/docker",
];

#[test]
fn docker_cli_shows_each_unavailable_state() {
    let stopped = format!("/bin/cat '{FIXTURES}/df-stopped.stderr' >&2; exit 1");
    let table = format!("/bin/cat '{FIXTURES}/df-table.txt'");
    let mut cases = vec![
        (
            "stopped",
            LOCAL,
            Some(stopped.as_str()),
            "engine_unavailable",
            "is stopped",
        ),
        (
            "table",
            LOCAL,
            Some(table.as_str()),
            "unsupported",
            "cannot read",
        ),
        (
            "remote",
            "ssh://me@build-host",
            Some("exit 1"),
            "remote",
            "remote engine ssh://me@build-host",
        ),
    ];
    // A machine with Docker in a system folder has no missing CLI to show.
    if !SYSTEM_CLIS.iter().any(|cli| Path::new(cli).is_file()) {
        cases.push(("missing", LOCAL, None, "missing_cli", "no `docker` command"));
    }
    for (name, context, script, state, message) in cases {
        let (text, json) = run(name, context, script);
        assert_eq!(json["state"], state, "{json}");
        assert_eq!(json["reclaimable_bytes"], 0, "{json}");
        assert!(json["categories"].as_array().unwrap().is_empty(), "{json}");
        assert!(text.contains(message), "{name}: {text}");
    }
}

#[test]
fn docker_cli_stops_a_slow_engine_at_the_time_limit() {
    let dir = setup("slow", LOCAL, Some("exec /bin/sleep 30"));
    let start = Instant::now();
    let out = dclean(&dir, &["docker", "--json"]);
    let elapsed = start.elapsed();
    fs::remove_dir_all(&dir).unwrap();

    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["state"], "timeout", "{json}");
    assert!(elapsed < Duration::from_secs(15), "{elapsed:?}");
}
