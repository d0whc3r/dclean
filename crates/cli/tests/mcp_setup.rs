//! `dclean mcp setup` with a temporary HOME.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dclean-cli-mcp-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("home")).unwrap();
    dir
}

/// `dclean mcp setup <args>` with the HOME and the config of `dir`, and no terminal.
fn setup(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_dclean"))
        .env("HOME", dir.join("home"))
        .env("XDG_CONFIG_HOME", dir.join("config"))
        .args(["mcp", "setup"])
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn mcp_setup_cli_prints_the_command_or_the_snippet_with_the_full_binary_path() {
    let dir = temp("print");
    let list = setup(&dir, &[]);
    let claude = setup(&dir, &["claude-code"]);
    let cursor = setup(&dir, &["cursor"]);
    let unknown = setup(&dir, &["nope"]);
    fs::remove_dir_all(&dir).unwrap();

    let bin = env!("CARGO_BIN_EXE_dclean");
    assert!(list.status.success());
    assert!(stdout(&list).contains("cursor"), "{}", stdout(&list));
    assert!(stdout(&list).contains("no file at"));
    assert!(
        stdout(&claude).contains(&format!(
            "claude mcp add --transport stdio --scope user dclean -- {bin} mcp"
        )),
        "{}",
        stdout(&claude)
    );
    let cursor = stdout(&cursor);
    assert!(
        cursor.contains("~/.cursor/mcp.json (JSON, user scope)"),
        "{cursor}"
    );
    assert!(
        cursor.contains(&format!("\"command\": \"{bin}\"")),
        "{cursor}"
    );
    assert!(!unknown.status.success());
}

#[test]
fn mcp_setup_cli_write_shows_the_diff_and_writes_only_after_confirmation() {
    let dir = temp("write");
    let file = dir.join("home/.cursor/mcp.json");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    let old = "{\n  \"mcpServers\": {\n    \"other\": { \"command\": \"o\" }\n  }\n}\n";
    fs::write(&file, old).unwrap();

    let asked = setup(&dir, &["cursor", "--write"]);
    let unchanged = fs::read_to_string(&file).unwrap();
    let written = setup(&dir, &["cursor", "--write", "--yes"]);
    let new = fs::read_to_string(&file).unwrap();
    let backup = fs::read_to_string(dir.join("home/.cursor/mcp.json.dclean-backup")).unwrap();
    let cli_client = setup(&dir, &["claude-code", "--write", "--yes"]);
    fs::remove_dir_all(&dir).unwrap();

    assert!(
        !asked.status.success(),
        "no terminal and no --yes: no write"
    );
    assert!(
        stdout(&asked).contains("+    \"dclean\": {"),
        "{}",
        stdout(&asked)
    );
    assert_eq!(unchanged, old);
    assert!(
        written.status.success(),
        "{}",
        String::from_utf8_lossy(&written.stderr)
    );
    assert!(new.contains("\"dclean\"") && new.contains("\"other\": { \"command\": \"o\" }"));
    assert_eq!(backup, old);
    assert!(
        !cli_client.status.success(),
        "a CLI client gets only its command"
    );
}
