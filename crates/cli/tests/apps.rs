//! `dclean apps` on a fake app under a temporary HOME.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// A HOME with one app with the id `com.example.fake` and one leftover; returns both paths.
fn fake_home(home: &Path) -> (PathBuf, PathBuf) {
    let _ = fs::remove_dir_all(home);
    let (app, leftover) = if cfg!(target_os = "macos") {
        let app = home.join("Applications/Fake.app");
        fs::create_dir_all(app.join("Contents")).unwrap();
        fs::write(
            app.join("Contents/Info.plist"),
            r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict><key>CFBundleIdentifier</key><string>com.example.fake</string></dict></plist>"#,
        )
        .unwrap();
        (app, home.join("Library/Caches/com.example.fake"))
    } else {
        let app = home.join(".local/share/applications/com.example.fake.desktop");
        fs::create_dir_all(app.parent().unwrap()).unwrap();
        fs::write(&app, "[Desktop Entry]\nType=Application\nName=Fake\n").unwrap();
        (app, home.join(".cache/com.example.fake"))
    };
    fs::create_dir_all(&leftover).unwrap();
    fs::write(leftover.join("data"), "x").unwrap();
    (app, leftover)
}

fn dclean(home: &Path, args: &[&str]) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_dclean"));
    for var in [
        "XDG_CONFIG_HOME",
        "XDG_CACHE_HOME",
        "XDG_DATA_HOME",
        "XDG_STATE_HOME",
    ] {
        cmd.env_remove(var);
    }
    cmd.env("HOME", home)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

#[test]
fn apps_show_and_remove_without_confirmation() {
    let home = std::env::temp_dir().join(format!("dclean-cli-apps-{}", std::process::id()));
    let (app, leftover) = fake_home(&home);

    let show = dclean(&home, &["apps", "show", "com.example.fake", "--json"]);
    let remove = dclean(&home, &["apps", "remove", "com.example.fake"]);
    let missing = dclean(&home, &["apps", "show", "com.example.missing"]);
    let kept = app.exists() && leftover.exists();
    fs::remove_dir_all(&home).unwrap();

    let plan = String::from_utf8_lossy(&show.stdout);
    assert!(show.status.success(), "{plan}");
    assert!(
        plan.contains(&format!("\"path\": \"{}\"", leftover.display())),
        "{plan}"
    );
    assert!(plan.contains("\"confidence\": \"high\""), "{plan}");
    assert!(plan.contains("\"schema_version\": 1"), "{plan}");

    let dry_run = String::from_utf8_lossy(&remove.stdout);
    assert!(!remove.status.success());
    assert!(
        dry_run.contains(&leftover.display().to_string()),
        "{dry_run}"
    );
    assert!(String::from_utf8_lossy(&remove.stderr).contains("add --yes"));
    assert!(kept, "nothing moves without a confirmation");

    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("no app with the id"));
}

#[test]
fn apps_list_shows_sizes_and_scope_and_filters() {
    let home = std::env::temp_dir().join(format!("dclean-cli-apps-list-{}", std::process::id()));
    let (app, _) = fake_home(&home);

    let list = dclean(
        &home,
        &[
            "apps", "list", "--scope", "user", "--sort", "size", "--json",
        ],
    );
    let big = dclean(
        &home,
        &["apps", "list", "--scope", "user", "--min-size", "1T"],
    );
    let bad = dclean(&home, &["apps", "list", "--min-size", "lots"]);
    fs::remove_dir_all(&home).unwrap();

    let text = String::from_utf8_lossy(&list.stdout);
    assert!(list.status.success(), "{text}");
    assert!(
        text.contains(&format!("\"path\": \"{}\"", app.display())),
        "{text}"
    );
    assert!(text.contains("\"scope\": \"user\""), "{text}");
    assert!(text.contains("\"leftover_bytes\""), "{text}");
    let listed: serde_json::Value = serde_json::from_slice(&list.stdout).unwrap();
    assert_eq!(listed["schema_version"], 1, "{listed}");
    assert!(listed["apps"].is_array(), "{listed}");
    assert!(
        !text.contains("\"scope\": \"system\""),
        "system apps are hidden: {text}"
    );
    assert!(big.status.success());
    assert!(!String::from_utf8_lossy(&big.stdout).contains("com.example.fake"));
    assert!(!bad.status.success());
    assert!(String::from_utf8_lossy(&bad.stderr).contains("--min-size"));
}

/// Calculator is a protected app of every macOS.
#[cfg(target_os = "macos")]
#[test]
fn apps_remove_refuses_a_system_app() {
    let home = std::env::temp_dir().join(format!("dclean-cli-apps-sys-{}", std::process::id()));
    fs::create_dir_all(&home).unwrap();

    let list = dclean(&home, &["apps", "list", "--scope", "system"]);
    let remove = dclean(&home, &["apps", "remove", "com.apple.calculator", "--yes"]);
    fs::remove_dir_all(&home).unwrap();

    assert!(String::from_utf8_lossy(&list.stdout).contains("com.apple.calculator"));
    assert!(!remove.status.success());
    let stderr = String::from_utf8_lossy(&remove.stderr);
    assert!(stderr.contains("protected system app"), "{stderr}");
    assert!(Path::new("/System/Applications/Calculator.app").exists());
}
