//! `dclean rules` on the rules.d of a temporary config folder.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const ZIG: &str = r#"[[rule]]
id = "myzig"
name = "Zig output"
ecosystem = "zig"
safety = "safe"
markers = ["build.zig"]
dirs = ["zig-out"]
restore = "zig build"
"#;

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dclean-cli-rules-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("projects/web/zig-out")).unwrap();
    fs::write(dir.join("projects/web/build.zig"), "").unwrap();
    fs::write(dir.join("projects/web/zig-out/bin"), vec![1u8; 8 << 10]).unwrap();
    dir
}

/// `dclean rules <args>` with the config of `dir`, `stdin` as input, and `env` set.
fn rules(dir: &Path, args: &[&str], stdin: &str, env: &[(&str, &str)]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_dclean"))
        .env("XDG_CONFIG_HOME", dir.join("config"))
        .env_remove("VISUAL")
        .envs(env.iter().copied())
        .arg("rules")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn rules_d(dir: &Path) -> PathBuf {
    dir.join("config/dclean/rules.d")
}

#[test]
fn add_test_export_edit_clone_and_remove_a_rule() {
    let dir = temp("flow");
    let projects = dir.join("projects").display().to_string();

    let test = rules(&dir, &["test", "--json", "--scan", &projects], ZIG, &[]);
    assert!(test.status.success(), "{test:?}");
    let found: serde_json::Value = serde_json::from_slice(&test.stdout).unwrap();
    assert_eq!(found["schema_version"], 1, "{found}");
    assert_eq!(found["count"], 1);
    assert!(!rules_d(&dir).exists(), "a test wrote a rule");

    let add = rules(&dir, &["add", "--json"], ZIG, &[]);
    assert!(add.status.success(), "{add:?}");
    let added: serde_json::Value = serde_json::from_slice(&add.stdout).unwrap();
    assert_eq!(added["schema_version"], 1, "{added}");
    assert_eq!(added["ids"], serde_json::json!(["myzig"]), "{added}");
    assert!(rules_d(&dir).join("myzig.toml").is_file());

    let export = rules(&dir, &["export", "myzig"], "", &[]);
    assert!(String::from_utf8_lossy(&export.stdout).contains("id = \"myzig\""));

    let edit = rules(
        &dir,
        &["edit", "myzig"],
        "",
        &[("EDITOR", "sed -i.bak s/Zig\\ output/Zig\\ build/")],
    );
    assert!(edit.status.success(), "{edit:?}");
    let saved = fs::read_to_string(rules_d(&dir).join("myzig.toml")).unwrap();
    assert!(saved.contains("Zig build"), "{saved}");

    let clone = rules(&dir, &["clone", "myzig", "myzig-two"], "", &[]);
    assert!(clone.status.success(), "{clone:?}");
    assert!(rules_d(&dir).join("myzig-two.toml").is_file());

    let list = rules(&dir, &["--json"], "", &[]);
    let list: serde_json::Value = serde_json::from_slice(&list.stdout).unwrap();
    assert_eq!(list["schema_version"], 1, "{list}");
    let origin = |id: &str| {
        list["rules"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == id)
            .map(|r| r["origin"].clone())
    };
    assert_eq!(origin("myzig"), Some("custom".into()));
    assert_eq!(origin("cargo"), Some("builtin".into()));

    for id in ["myzig", "myzig-two"] {
        assert!(rules(&dir, &["remove", id], "", &[]).status.success());
    }
    assert!(!rules(&dir, &["remove", "cargo"], "", &[]).status.success());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn an_invalid_rule_exits_1_with_the_reason_and_writes_nothing() {
    let dir = temp("invalid");
    let home = ZIG
        .replace("markers = [\"build.zig\"]\n", "")
        .replace("dirs = [\"zig-out\"]", "paths = [\"~\"]");
    let add = rules(&dir, &["add"], &home, &[]);
    assert_eq!(add.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&add.stderr).contains("expected a rooted path"),
        "{add:?}"
    );
    assert!(!rules_d(&dir).exists());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn approve_switches_on_a_proposed_rule() {
    let dir = temp("approve");
    fs::create_dir_all(rules_d(&dir)).unwrap();
    fs::write(
        rules_d(&dir).join("proposed-myzig.toml"),
        format!("{ZIG}enabled = false\n"),
    )
    .unwrap();
    let approve = rules(&dir, &["approve", "myzig"], "", &[]);
    assert!(approve.status.success(), "{approve:?}");
    assert!(!rules_d(&dir).join("proposed-myzig.toml").exists());
    let saved = fs::read_to_string(rules_d(&dir).join("myzig.toml")).unwrap();
    assert!(saved.contains("enabled = true"), "{saved}");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn an_error_in_a_package_fails_the_rule_load_and_names_the_package() {
    let dir = temp("package");
    let pkg = dir.join("team-rules");
    fs::create_dir_all(&pkg).unwrap();
    fs::write(
        pkg.join("dclean-package.toml"),
        "schema = 2\nname = \"team\"\nversion = \"1.0.0\"\nauthor = \"Ops\"\n",
    )
    .unwrap();
    fs::write(pkg.join("zig.toml"), ZIG).unwrap();
    let config = dir.join("config/dclean");
    fs::create_dir_all(&config).unwrap();
    fs::write(
        config.join("config.toml"),
        format!("[rules]\npackages = [{:?}]\n", pkg.display().to_string()),
    )
    .unwrap();

    let out = rules(&dir, &[], "", &[]);
    let stderr = String::from_utf8_lossy(&out.stderr);
    fs::remove_dir_all(&dir).unwrap();
    assert!(!out.status.success(), "{out:?}");
    assert!(stderr.contains(&pkg.display().to_string()), "{stderr}");
    assert!(stderr.contains("schema 2 is not supported"), "{stderr}");
}

#[test]
fn new_from_print_writes_nothing_and_an_unchanged_or_empty_draft_saves_nothing() {
    let dir = temp("new-from");
    let folder = dir.join("projects/web/zig-out").display().to_string();

    let print = rules(&dir, &["new", "--from", &folder, "--print"], "", &[]);
    assert!(print.status.success(), "{print:?}");
    let draft = String::from_utf8_lossy(&print.stdout);
    assert!(draft.contains("id = \"zig-out\""), "{draft}");
    assert!(draft.contains("safety = \"caution\""), "{draft}");

    for editor in ["true", "cp /dev/null"] {
        let new = rules(&dir, &["new", "--from", &folder], "", &[("VISUAL", editor)]);
        assert!(new.status.success(), "{new:?}");
        assert!(
            String::from_utf8_lossy(&new.stdout).contains("nothing saved"),
            "{new:?}"
        );
    }
    assert!(!rules_d(&dir).exists(), "a draft was saved");

    let new = rules(
        &dir,
        &["new", "--from", &folder],
        "",
        &[("VISUAL", "sed -i.bak s/TODO.*\\\"/zig\\ build\\\"/")],
    );
    assert!(new.status.success(), "{new:?}");
    assert!(rules_d(&dir).join("zig-out.toml").is_file());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn new_from_a_missing_path_fails_with_the_path() {
    let dir = temp("new-from-missing");
    let gone = dir.join("gone").display().to_string();
    let new = rules(&dir, &["new", "--from", &gone, "--print"], "", &[]);
    assert_eq!(new.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&new.stderr).contains(&gone),
        "{new:?}"
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn export_several_rules_to_a_file_and_warn_about_a_clean_cmd() {
    let dir = temp("export");
    assert!(rules(&dir, &["add"], ZIG, &[]).status.success());
    let file = dir.join("exported.toml");
    let out = rules(
        &dir,
        &[
            "export",
            "myzig",
            "cargo",
            "--output",
            &file.display().to_string(),
        ],
        "",
        &[],
    );
    assert!(out.status.success(), "{out:?}");
    let text = fs::read_to_string(&file).unwrap();
    assert!(
        text.contains("id = \"myzig\"") && text.contains("id = \"cargo\""),
        "{text}"
    );
    assert_eq!(text.matches("[[rule]]").count(), 2, "{text}");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("cargo has a clean_cmd") && !stderr.contains("myzig"),
        "{stderr}"
    );

    let unknown = rules(&dir, &["export", "myzig", "nope", "--json"], "", &[]);
    assert_eq!(unknown.status.code(), Some(1));
    fs::remove_dir_all(dir).unwrap();
}
