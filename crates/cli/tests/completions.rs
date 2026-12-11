//! `dclean completions` prints a script and writes nothing, so a package build can run it.

use std::process::{Command, Stdio};

#[test]
fn completions_touch_no_config() {
    let dir = std::env::temp_dir().join(format!("dclean-cli-completions-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let config = dir.join("config");
    std::fs::create_dir_all(dir.join("home")).unwrap();
    std::fs::create_dir_all(&config).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_dclean"))
        .env("HOME", dir.join("home"))
        .env("XDG_CONFIG_HOME", &config)
        .args(["completions", "bash"])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let left: Vec<_> = std::fs::read_dir(&config)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    std::fs::remove_dir_all(&dir).unwrap();

    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("dclean"));
    assert!(left.is_empty(), "the config folder holds {left:?}");
}
