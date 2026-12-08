//! `dclean analysis` on the history of cleanups under a temporary HOME.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// A HOME with the projects `ok` and `bad`, each with a `mark` file and an `art` folder, and two
/// rules: `good` deletes `art` of `ok`, and `broken` fails with its clean command on `bad`.
fn setup(dir: &Path) {
    let _ = fs::remove_dir_all(dir);
    let rules = dir.join("config/dclean/rules.d");
    fs::create_dir_all(&rules).unwrap();
    for (id, marker, cmd) in [("good", "okmark", "true"), ("broken", "badmark", "false")] {
        fs::write(
            rules.join(format!("{id}.toml")),
            format!(
                "[[rule]]\nid = \"{id}\"\nname = \"{id}\"\necosystem = \"js\"\nsafety = \"safe\"\n\
                 markers = [\"{marker}\"]\ndirs = [\"art\"]\nclean_cmd = \"{cmd}\"\n"
            ),
        )
        .unwrap();
    }
    for (project, marker) in [("ok", "okmark"), ("bad", "badmark")] {
        let project = dir.join("home").join(project);
        fs::create_dir_all(project.join("art")).unwrap();
        fs::write(project.join(marker), "").unwrap();
        fs::write(project.join("art/f"), vec![1u8; 8192]).unwrap();
    }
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

fn json(output: &Output) -> serde_json::Value {
    assert!(output.status.success(), "{}", text(&output.stderr));
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["schema_version"], 1, "{value}");
    value
}

fn temp(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("dclean-cli-analysis-{name}-{}", std::process::id()))
}

#[test]
fn analysis_reports_the_cleanups_and_applies_each_filter() {
    let dir = temp("filters");
    setup(&dir);
    let ok = dir.join("home/ok/art").display().to_string();
    let bad = dir.join("home/bad/art").display().to_string();
    dclean(&dir, &["clean", "--method", "delete", "--yes", &ok]);
    dclean(&dir, &["clean", "--command", "--yes", &bad]);

    let all = json(&dclean(&dir, &["analysis", "--json"]));
    let recent = json(&dclean(&dir, &["analysis", "--since", "1d", "--json"]));
    let by_rule = json(&dclean(&dir, &["analysis", "--rule", "broken", "--json"]));
    let by_project = json(&dclean(
        &dir,
        &["analysis", "--project", "home/ok", "--json"],
    ));
    let by_eco = json(&dclean(
        &dir,
        &["analysis", "--ecosystem", "rust", "--json"],
    ));
    let table = dclean(&dir, &["analysis"]);
    let bad_since = dclean(&dir, &["analysis", "--since", "soon"]);
    fs::remove_dir_all(&dir).unwrap();

    let counts = |v: &serde_json::Value| (v["cleanups"].as_u64(), v["failures"].as_u64());
    assert_eq!(counts(&all), (Some(2), Some(1)));
    assert!(all["freed_bytes"].as_u64().unwrap() >= 8192);
    assert_eq!(all["by_day"].as_array().unwrap().len(), 1);
    assert_eq!(all["failing_rules"][0]["rule_id"], "broken");
    assert_eq!(counts(&recent), counts(&all));
    assert_eq!(counts(&by_rule), (Some(1), Some(1)));
    assert_eq!(counts(&by_project), (Some(1), Some(0)));
    assert_eq!(counts(&by_eco), (Some(0), Some(0)));

    let table = text(&table.stdout);
    assert!(table.contains("Freed by day (UTC)"), "{table}");
    assert!(table.contains("broken"), "{table}");
    assert!(table.contains(&ok.replace("/art", "")), "{table}");
    assert!(!bad_since.status.success());
    let stderr = text(&bad_since.stderr);
    assert!(stderr.contains("soon: start with a number"), "{stderr}");
}
