//! `dclean config init` in a temporary config folder.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn dclean(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_dclean"))
        .env("HOME", dir.join("home"))
        .env("XDG_CONFIG_HOME", dir.join("config"))
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dclean-cli-config-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

#[test]
fn config_init_writes_a_commented_file_and_an_empty_rules_d_and_keeps_them() {
    let dir = temp("init");
    let config = dir.join("config/dclean");
    let first = dclean(&dir, &["config", "init"]);
    let written = fs::read_to_string(config.join("config.toml")).unwrap();
    let rules_d = fs::read_dir(config.join("rules.d")).unwrap().count();
    fs::write(config.join("config.toml"), "# mine\n").unwrap();
    fs::write(config.join("rules.d/mine.toml"), "").unwrap();
    let second = dclean(&dir, &["config", "init"]);
    let kept = fs::read_to_string(config.join("config.toml")).unwrap();
    let rule_kept = config.join("rules.d/mine.toml").exists();
    fs::remove_dir_all(&dir).unwrap();

    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    let stdout = String::from_utf8_lossy(&first.stdout);
    assert_eq!(
        stdout.trim(),
        config.join("config.toml").display().to_string()
    );
    assert!(written.starts_with("# dclean configuration."), "{written}");
    assert_eq!(rules_d, 0);
    assert!(
        second.status.success(),
        "{}",
        String::from_utf8_lossy(&second.stderr)
    );
    assert_eq!(kept, "# mine\n");
    assert!(rule_kept);
}
