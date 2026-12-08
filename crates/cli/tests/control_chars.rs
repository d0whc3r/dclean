//! The text output of the CLI holds no control character when a rule and a path hold an ESC
//! sequence.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// A rule with ESC sequences in its description and its artifact folder name. `Rule::validate`
/// refuses a control character in a name.
const RULE: &str = r#"[[rule]]
id = "esc"
name = "Esc red"
description = "Moves \u001b[2J the \u001b]0;title\u0007 cursor"
ecosystem = "zig"
safety = "safe"
markers = ["build.zig"]
dirs = ["out\u001b[1Aput"]
restore = "zig build"

[[rule]]
id = "esc-cache"
name = "Esc cache"
safety = "safe"
paths = ["~/.cache/tool\u001bc"]
"#;

/// A HOME with the rule [`RULE`], the project `w/we<ESC>[31mb` with its artifact folder, a
/// cache folder of the cache rule, and two copies of one file. Returns the HOME.
fn setup(name: &str) -> PathBuf {
    let dir = std::env::temp_dir()
        .canonicalize()
        .unwrap()
        .join(format!("dclean-cli-ctrl-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let home = dir.join("home");
    let project = home.join("w/we\u{1b}[31mb");
    fs::create_dir_all(project.join("out\u{1b}[1Aput")).unwrap();
    fs::write(project.join("build.zig"), "").unwrap();
    fs::write(project.join("out\u{1b}[1Aput/f"), vec![1u8; 8192]).unwrap();
    fs::create_dir_all(home.join(".cache/tool\u{1b}c")).unwrap();
    fs::write(home.join(".cache/tool\u{1b}c/f"), vec![1u8; 4096]).unwrap();
    fs::write(home.join("w/copy\u{1b}[31m-a"), vec![2u8; 4096]).unwrap();
    fs::write(home.join("w/copy\u{1b}[31m-b"), vec![2u8; 4096]).unwrap();
    let config = common::no_engines(dir.join("config"));
    fs::write(config.join("dclean/rules.d/esc.toml"), RULE).unwrap();
    home
}

/// The stdout and stderr of `dclean <args>` with HOME `home`, after a check that it exits 0.
fn dclean(home: &Path, args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_dclean"))
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.parent().unwrap().join("config"))
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.status.success(), "{args:?}: {text}");
    text
}

/// Fails when `text` holds a control character other than tab and newline.
fn assert_no_controls(args: &[&str], text: &str) {
    assert!(
        !text
            .chars()
            .any(|c| c.is_control() && c != '\n' && c != '\t'),
        "{args:?} printed a control character: {text:?}"
    );
}

#[test]
fn cli_control_chars_are_removed_from_rules_paths_and_file_names() {
    let home = setup("all");
    let w = home.join("w").display().to_string();
    let artifact = home
        .join("w/we\u{1b}[31mb/out\u{1b}[1Aput")
        .display()
        .to_string();
    let runs: [&[&str]; 8] = [
        &["scan", &w],
        &["scan", &w, "--group-by", "rule"],
        &["rules", "--scan", &w],
        &["rules", "show", "esc"],
        &["caches"],
        &["clean", "--dry-run", &artifact],
        &["clean", "--delete", "--yes", &artifact],
        &["history"],
    ];
    let report = home.parent().unwrap().join("r.txt");
    dclean(
        &home,
        &["report", "--output", &report.display().to_string(), &w],
    );
    let text = fs::read_to_string(&report).unwrap();
    assert!(text.contains("web/output"), "{text}");
    assert_no_controls(&["report", "--output"], &text);
    let scan = dclean(&home, &["scan", &w]);
    assert!(scan.contains("web/output"), "{scan}");
    let show = dclean(&home, &["rules", "show", "esc"]);
    assert!(show.contains("Esc red (esc)"), "{show}");
    for args in runs {
        let text = dclean(&home, args);
        assert_no_controls(args, &text);
    }
    fs::remove_dir_all(home.parent().unwrap()).unwrap();
}

#[test]
fn cli_control_chars_are_removed_from_duplicate_file_names() {
    let home = setup("dups");
    let args = [
        "duplicates",
        "--min-size",
        "1K",
        &home.join("w").display().to_string(),
    ];
    let text = dclean(&home, &args);
    assert_no_controls(&args, &text);
    assert!(text.contains("copy-a"), "{text}");
    fs::remove_dir_all(home.parent().unwrap()).unwrap();
}
