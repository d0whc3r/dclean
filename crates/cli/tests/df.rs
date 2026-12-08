//! `dclean df` on the volume of a temporary folder.

mod common;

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

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dclean-cli-df-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("home")).unwrap();
    dir
}

#[test]
fn df_prints_the_volume_in_json_and_text_and_refuses_a_missing_path() {
    let dir = temp("report");
    let path = dir.display().to_string();
    let json = dclean(&dir, &["df", &path, "--json"]);
    let table = dclean(&dir, &["df", &path]);
    let missing = dclean(&dir, &["df", "/no/such/dclean/df/path"]);
    std::fs::remove_dir_all(&dir).unwrap();

    assert!(json.status.success(), "{}", text(&json.stderr));
    let report: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
    assert_eq!(report["schema_version"], 1, "{report}");
    let bytes = |key: &str| {
        report[key]
            .as_u64()
            .unwrap_or_else(|| panic!("{key}: {report}"))
    };
    let mount = report["mount"].as_str().unwrap();
    assert!(Path::new(mount).is_absolute(), "{report}");
    assert!(bytes("total_bytes") > 0, "{report}");
    assert!(bytes("total_bytes") >= bytes("used_bytes"), "{report}");
    assert!(bytes("total_bytes") >= bytes("free_bytes"), "{report}");
    let used_percent = report["used_percent"].as_f64().unwrap();
    assert!((0.0..=100.0).contains(&used_percent), "{report}");
    assert!(report["reclaimable_artifacts_bytes"].is_null(), "{report}");

    assert!(table.status.success(), "{}", text(&table.stderr));
    let table = text(&table.stdout);
    assert!(table.starts_with(&format!("{mount}: ")), "{table}");
    assert!(
        table.contains(" used of ") && table.contains(" free"),
        "{table}"
    );

    assert!(!missing.status.success());
    let stderr = text(&missing.stderr);
    assert!(stderr.contains("/no/such/dclean/df/path"), "{stderr}");
}
