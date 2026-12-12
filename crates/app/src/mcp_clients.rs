//! The MCP clients that dclean can guide: one table for the UI, the CLI, and the docs site. Each
//! client was checked against its official docs; `docs_url` links the page.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use dclean_core::expand_home;
use serde::{Deserialize, Serialize};
use specta::Type;

use crate::{AppError, write_private};

/// The name of the dclean entry in a client config.
const NAME: &str = "dclean";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum McpConfigFormat {
    Json,
    Toml,
    Yaml,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum McpScope {
    /// One file for the user, in the home folder.
    User,
    /// One file in each project folder.
    Project,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum McpDetectState {
    Registered,
    NotRegistered,
    /// The config file does not exist.
    NoFile,
    /// The file exists, but dclean cannot read or parse it: `reason` says why.
    Unreadable,
    /// A project file or a client without a documented file: dclean does not look.
    NotChecked,
}

/// What dclean found in the config file of a client on this machine. It only reads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct McpDetected {
    pub state: McpDetectState,
    /// The file that dclean read.
    pub path: Option<String>,
    pub reason: Option<String>,
}

/// The config file of a client.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct McpClientFile {
    /// `~/` is the home folder; a project file is relative to the project folder.
    pub macos_path: String,
    pub linux_path: String,
    pub format: McpConfigFormat,
    pub scope: McpScope,
    /// The text to add, with the full path of the `dclean` binary.
    pub snippet: String,
    /// True when Add to this client can write the entry: a user JSON file of a client without
    /// a CLI command.
    pub writable: bool,
}

/// One MCP client and the way to add dclean to it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct McpClient {
    pub id: String,
    pub name: String,
    /// The official docs page of its MCP setup.
    pub docs_url: String,
    /// The CLI command that adds dclean, with the full path of the binary.
    pub command: Option<String>,
    pub file: Option<McpClientFile>,
    pub detected: McpDetected,
}

/// The change that Add to this client makes. `write_mcp_client` writes it only when it gets
/// the same `diff` back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct McpWritePlan {
    pub client: String,
    pub path: String,
    /// The changed lines with two lines of context: `+` added, ` ` kept.
    pub diff: String,
    /// The copy of the file before the write; null when the file is new.
    pub backup: Option<String>,
}

struct Spec {
    id: &'static str,
    name: &'static str,
    docs_url: &'static str,
    /// `{bin}` is the binary path quoted for a shell, `{json_bin}` quoted as a JSON string, and
    /// `{arg}` is `command_arg` filled and quoted for a shell as one argument.
    command: Option<&'static str>,
    command_arg: Option<&'static str>,
    file: Option<FileSpec>,
}

struct FileSpec {
    macos: &'static str,
    linux: &'static str,
    format: McpConfigFormat,
    scope: McpScope,
    /// The dotted path of the servers table, for example `mcpServers` or `mcp.servers`.
    key: &'static str,
    /// The value of the dclean entry, with `{json_bin}` or `{yaml_bin}`. A YAML entry has one
    /// line per key.
    entry: &'static str,
    writable: bool,
}

const STDIO_ENTRY: &str = r#"{ "command": {json_bin}, "args": ["mcp"] }"#;

const CLIENTS: &[Spec] = &[
    Spec {
        id: "claude-code",
        name: "Claude Code",
        docs_url: "https://code.claude.com/docs/en/mcp",
        command: Some("claude mcp add --transport stdio --scope user dclean -- {bin} mcp"),
        command_arg: None,
        file: Some(FileSpec {
            macos: "~/.claude.json",
            linux: "~/.claude.json",
            format: McpConfigFormat::Json,
            scope: McpScope::User,
            key: "mcpServers",
            entry: r#"{ "type": "stdio", "command": {json_bin}, "args": ["mcp"] }"#,
            writable: false,
        }),
    },
    Spec {
        id: "claude-desktop",
        name: "Claude Desktop",
        docs_url: "https://modelcontextprotocol.io/docs/develop/connect-local-servers",
        command: None,
        command_arg: None,
        file: Some(FileSpec {
            macos: "~/Library/Application Support/Claude/claude_desktop_config.json",
            linux: "~/.config/Claude/claude_desktop_config.json",
            format: McpConfigFormat::Json,
            scope: McpScope::User,
            key: "mcpServers",
            entry: STDIO_ENTRY,
            writable: true,
        }),
    },
    Spec {
        id: "codex",
        name: "Codex CLI",
        docs_url: "https://developers.openai.com/codex/mcp",
        command: Some("codex mcp add dclean -- {bin} mcp"),
        command_arg: None,
        file: Some(FileSpec {
            macos: "~/.codex/config.toml",
            linux: "~/.codex/config.toml",
            format: McpConfigFormat::Toml,
            scope: McpScope::User,
            key: "mcp_servers",
            entry: "command = {json_bin}\nargs = [\"mcp\"]",
            writable: false,
        }),
    },
    Spec {
        id: "gemini",
        name: "Gemini CLI",
        docs_url: "https://geminicli.com/docs/tools/mcp-server/",
        command: Some("gemini mcp add -s user dclean {bin} mcp"),
        command_arg: None,
        file: Some(FileSpec {
            macos: "~/.gemini/settings.json",
            linux: "~/.gemini/settings.json",
            format: McpConfigFormat::Json,
            scope: McpScope::User,
            key: "mcpServers",
            entry: STDIO_ENTRY,
            writable: false,
        }),
    },
    Spec {
        id: "cursor",
        name: "Cursor",
        // cursor.com/docs/mcp redirects here; its table marks `type` as required for STDIO.
        docs_url: "https://docs.grok.com/build/agents-window/mcp",
        command: None,
        command_arg: None,
        file: Some(FileSpec {
            macos: "~/.cursor/mcp.json",
            linux: "~/.cursor/mcp.json",
            format: McpConfigFormat::Json,
            scope: McpScope::User,
            key: "mcpServers",
            entry: r#"{ "type": "stdio", "command": {json_bin}, "args": ["mcp"] }"#,
            writable: true,
        }),
    },
    Spec {
        id: "vscode",
        name: "VS Code (GitHub Copilot)",
        docs_url: "https://code.visualstudio.com/docs/copilot/customization/mcp-servers",
        // The docs do not give the path of the user profile mcp.json for each system.
        command: Some("code --add-mcp {arg}"),
        command_arg: Some(
            r#"{"name":"dclean","type":"stdio","command":{json_bin},"args":["mcp"]}"#,
        ),
        file: None,
    },
    Spec {
        id: "windsurf",
        name: "Windsurf",
        // The docs name two files: the one that Cascade opens and the one that discovery reads.
        docs_url: "https://docs.windsurf.com/plugins/cascade/mcp",
        command: None,
        command_arg: None,
        file: None,
    },
    Spec {
        id: "zed",
        name: "Zed",
        docs_url: "https://zed.dev/docs/ai/mcp",
        command: None,
        command_arg: None,
        file: Some(FileSpec {
            macos: "~/.config/zed/settings.json",
            linux: "~/.config/zed/settings.json",
            format: McpConfigFormat::Json,
            scope: McpScope::User,
            key: "context_servers",
            entry: r#"{ "command": {json_bin}, "args": ["mcp"], "env": {} }"#,
            writable: true,
        }),
    },
    Spec {
        id: "cline",
        name: "Cline",
        // The docs give the file of the Cline CLI; the VS Code extension opens its file from
        // its MCP Servers view.
        docs_url: "https://docs.cline.bot/mcp/configuring-mcp-servers",
        command: Some("cline mcp add dclean --yes -- {bin} mcp"),
        command_arg: None,
        file: Some(FileSpec {
            macos: "~/.cline/data/settings/cline_mcp_settings.json",
            linux: "~/.cline/data/settings/cline_mcp_settings.json",
            format: McpConfigFormat::Json,
            scope: McpScope::User,
            key: "mcpServers",
            entry: STDIO_ENTRY,
            writable: false,
        }),
    },
    Spec {
        id: "continue",
        name: "Continue",
        // Continue also reads a JSON file in the format of Claude Desktop from this folder.
        docs_url: "https://docs.continue.dev/customize/deep-dives/mcp",
        command: None,
        command_arg: None,
        file: Some(FileSpec {
            macos: ".continue/mcpServers/dclean.json",
            linux: ".continue/mcpServers/dclean.json",
            format: McpConfigFormat::Json,
            scope: McpScope::Project,
            key: "mcpServers",
            entry: STDIO_ENTRY,
            writable: false,
        }),
    },
    Spec {
        id: "goose",
        name: "Goose",
        docs_url: "https://goose-docs.ai/docs/getting-started/using-extensions",
        command: None,
        command_arg: None,
        file: Some(FileSpec {
            macos: "~/.config/goose/config.yaml",
            linux: "~/.config/goose/config.yaml",
            format: McpConfigFormat::Yaml,
            scope: McpScope::User,
            key: "extensions",
            entry: "name: dclean\ncmd: {yaml_bin}\nargs: [mcp]\nenabled: true\ntype: stdio\ntimeout: 300",
            writable: false,
        }),
    },
    Spec {
        id: "opencode",
        name: "opencode",
        docs_url: "https://opencode.ai/docs/mcp-servers",
        command: Some("opencode mcp add --global dclean -- {bin} mcp"),
        command_arg: None,
        file: Some(FileSpec {
            macos: "~/.config/opencode/opencode.json",
            linux: "~/.config/opencode/opencode.json",
            format: McpConfigFormat::Json,
            scope: McpScope::User,
            key: "mcp.servers",
            entry: r#"{ "type": "local", "command": [{json_bin}, "mcp"] }"#,
            writable: false,
        }),
    },
];

/// The full path of the `dclean` CLI: `exe` when it is the CLI, else the first `dclean` on
/// `path` (the value of PATH) or in `~/.local/bin` (where install.sh puts it), else the bare
/// name `dclean`. The desktop app on macOS gets the PATH of launchd, and a desktop client may not
/// have the shell PATH either.
fn find_binary(exe: Option<&Path>, path: Option<&OsStr>, home: &Path) -> String {
    if let Some(exe) = exe.filter(|e| e.file_name().is_some_and(|n| n == NAME)) {
        return exe.display().to_string();
    }
    path.into_iter()
        .flat_map(std::env::split_paths)
        .chain([home.join(".local/bin")])
        .map(|dir| dir.join(NAME))
        .find(|file| file.is_file())
        .map_or_else(|| NAME.into(), |file| file.display().to_string())
}

/// [`find_binary`] for this process.
pub fn dclean_binary() -> String {
    let exe = std::env::current_exe().ok();
    let path = dclean_core::shell::executable_path();
    find_binary(exe.as_deref(), path.as_deref(), &expand_home("~"))
}

/// Every client, with what dclean finds in its config file now.
pub fn mcp_clients() -> Vec<McpClient> {
    clients_at(&dclean_binary(), &expand_home("~"))
}

/// The command that registers dclean in Claude Code, for `mcp_status`.
pub(crate) fn claude_code_command(bin: &str) -> String {
    CLIENTS
        .iter()
        .find(|s| s.id == "claude-code")
        .and_then(|s| command(s, bin))
        .unwrap_or_default()
}

/// The change that Add to this client makes to the config file of `id`. Writes nothing.
pub fn plan_mcp_client_write(id: &str) -> Result<McpWritePlan, AppError> {
    plan_at(id, &dclean_binary(), &expand_home("~")).map(|(plan, _)| plan)
}

/// Writes the dclean entry into the config file of `id` when `diff` is the diff of the plan now,
/// after a copy of the file to `<file>.dclean-backup`.
pub fn write_mcp_client(id: &str, diff: &str) -> Result<McpWritePlan, AppError> {
    write_at(id, &dclean_binary(), &expand_home("~"), diff)
}

/// The Markdown page of the docs site: every client with its command or file and snippet.
pub fn mcp_clients_markdown(bin: &str) -> String {
    let mut out = String::new();
    for spec in CLIENTS {
        out.push_str(&format!(
            "\n## {}\n\nOfficial docs: <{}>\n",
            spec.name, spec.docs_url
        ));
        if let Some(command) = command(spec, bin) {
            out.push_str(&format!("\nRun:\n\n```sh\n{command}\n```\n"));
        }
        match &spec.file {
            Some(file) => {
                let scope = match file.scope {
                    McpScope::User => "user",
                    McpScope::Project => "project",
                };
                let lang = match file.format {
                    McpConfigFormat::Json => "json",
                    McpConfigFormat::Toml => "toml",
                    McpConfigFormat::Yaml => "yaml",
                };
                let lead = if spec.command.is_some() {
                    "The command writes this"
                } else {
                    "Add this"
                };
                let paths = if file.macos == file.linux {
                    format!("`{}`", file.macos)
                } else {
                    format!("`{}` on macOS and `{}` on Linux", file.macos, file.linux)
                };
                out.push_str(&format!(
                    "\n{lead} to {paths} ({}, {scope} scope):\n\n```{lang}\n{}\n```\n",
                    lang.to_uppercase(),
                    snippet(file, bin)
                ));
            }
            None if spec.command.is_none() => out.push_str(&format!(
                "\nThe docs of this client do not give one config file for macOS and Linux. Follow its docs to add a stdio server named `dclean` that runs `{bin}` with the argument `mcp`.\n"
            )),
            None => {}
        }
    }
    out
}

fn clients_at(bin: &str, home: &Path) -> Vec<McpClient> {
    CLIENTS
        .iter()
        .map(|spec| McpClient {
            id: spec.id.into(),
            name: spec.name.into(),
            docs_url: spec.docs_url.into(),
            command: command(spec, bin),
            file: spec.file.as_ref().map(|f| McpClientFile {
                macos_path: f.macos.into(),
                linux_path: f.linux.into(),
                format: f.format,
                scope: f.scope,
                snippet: snippet(f, bin),
                writable: f.writable,
            }),
            detected: detect(spec, home),
        })
        .collect()
}

/// The template with the binary path: `{bin}` quoted for a shell, `{json_bin}` as JSON, and
/// `{yaml_bin}` as a single-quoted YAML string.
fn fill(template: &str, bin: &str) -> String {
    // A JSON string is also a valid TOML basic string.
    let json = serde_json::Value::from(bin).to_string();
    let yaml = format!("'{}'", bin.replace('\'', "''"));
    template
        .replace("{bin}", &shell_quote(bin))
        .replace("{json_bin}", &json)
        .replace("{yaml_bin}", &yaml)
}

/// One shell argument: the text as it is when it is safe, else in single quotes.
fn shell_quote(text: &str) -> String {
    let safe = text
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "/._-+~".contains(c));
    if safe {
        text.to_string()
    } else {
        format!("'{}'", text.replace('\'', r"'\''"))
    }
}

/// The CLI command of a client with the binary path.
fn command(spec: &Spec, bin: &str) -> Option<String> {
    let arg = spec.command_arg.map(|a| shell_quote(&fill(a, bin)));
    spec.command
        .map(|c| fill(c, bin).replace("{arg}", arg.as_deref().unwrap_or_default()))
}

/// The text to add: the entry inside its servers table.
fn snippet(file: &FileSpec, bin: &str) -> String {
    let entry = fill(file.entry, bin);
    match file.format {
        McpConfigFormat::Json => {
            let keys: Vec<&str> = file.key.split('.').chain([NAME]).collect();
            let mut out = String::from("{\n");
            for (depth, key) in keys.iter().enumerate() {
                out.push_str(&format!("{}\"{key}\": ", "  ".repeat(depth + 1)));
                if depth + 1 < keys.len() {
                    out.push_str("{\n");
                }
            }
            out.push_str(&entry);
            for depth in (0..keys.len()).rev() {
                out.push_str(&format!("\n{}}}", "  ".repeat(depth)));
            }
            out
        }
        McpConfigFormat::Toml => format!("[{}.{NAME}]\n{entry}", file.key),
        McpConfigFormat::Yaml => {
            let lines: Vec<String> = entry.lines().map(|l| format!("    {l}")).collect();
            format!("{}:\n  {NAME}:\n{}", file.key, lines.join("\n"))
        }
    }
}

fn local_path(file: &FileSpec, home: &Path) -> PathBuf {
    let path = if cfg!(target_os = "macos") {
        file.macos
    } else {
        file.linux
    };
    path.strip_prefix("~/")
        .map_or_else(|| PathBuf::from(path), |rest| home.join(rest))
}

fn detected(state: McpDetectState, path: Option<&Path>, reason: Option<String>) -> McpDetected {
    McpDetected {
        state,
        path: path.map(|p| p.display().to_string()),
        reason,
    }
}

/// Reads the user config file of a client, and only reads.
fn detect(spec: &Spec, home: &Path) -> McpDetected {
    let Some(file) = spec.file.as_ref().filter(|f| f.scope == McpScope::User) else {
        return detected(McpDetectState::NotChecked, None, None);
    };
    let path = local_path(file, home);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return detected(McpDetectState::NoFile, Some(&path), None);
        }
        Err(e) => return detected(McpDetectState::Unreadable, Some(&path), Some(e.to_string())),
    };
    match registered(file, &text) {
        Ok(true) => detected(McpDetectState::Registered, Some(&path), None),
        Ok(false) => detected(McpDetectState::NotRegistered, Some(&path), None),
        Err(reason) => detected(McpDetectState::Unreadable, Some(&path), Some(reason)),
    }
}

/// Whether the text has a dclean entry in the servers table; an error when it does not parse.
fn registered(file: &FileSpec, text: &str) -> Result<bool, String> {
    let keys = file.key.split('.');
    match file.format {
        McpConfigFormat::Json => {
            let value = parse_json(text)?;
            let table = keys.into_iter().try_fold(&value, |v, k| v.get(k));
            Ok(table.and_then(|t| t.get(NAME)).is_some())
        }
        McpConfigFormat::Toml => {
            let value: toml::Table = text.parse().map_err(|e| format!("not valid TOML: {e}"))?;
            let mut table = Some(&value);
            for key in keys {
                table = table
                    .and_then(|t| t.get(key))
                    .and_then(toml::Value::as_table);
            }
            Ok(table.is_some_and(|t| t.contains_key(NAME)))
        }
        // ponytail: no YAML parser in the workspace, so a line `dclean:` counts as the entry;
        // parse the YAML when a client needs a write or an exact check.
        McpConfigFormat::Yaml => Ok(text.lines().any(|l| l.trim() == "dclean:")),
    }
}

/// The text with its comments and trailing commas blanked out (JSONC, as in VS Code and Zed),
/// at the same byte offsets, so the offsets of the result point into the original text.
fn blank_jsonc(text: &str) -> String {
    let mut out = text.as_bytes().to_vec();
    let mut i = 0;
    let mut in_string = false;
    while i < out.len() {
        let c = out[i];
        if in_string {
            match c {
                b'\\' => i += 1,
                b'"' => in_string = false,
                _ => {}
            }
        } else if c == b'"' {
            in_string = true;
        } else if c == b'/' && out.get(i + 1) == Some(&b'/') {
            while i < out.len() && out[i] != b'\n' {
                out[i] = b' ';
                i += 1;
            }
            continue;
        } else if c == b'/' && out.get(i + 1) == Some(&b'*') {
            let end = text[i + 2..]
                .find("*/")
                .map_or(out.len(), |e| i + 2 + e + 2);
            for b in &mut out[i..end] {
                if *b != b'\n' {
                    *b = b' ';
                }
            }
            i = end;
            continue;
        }
        i += 1;
    }
    // A comma before a closing bracket, with only blanks between.
    for i in 0..out.len() {
        if out[i] == b','
            && out[i + 1..]
                .iter()
                .find(|b| !b.is_ascii_whitespace())
                .is_some_and(|b| matches!(b, b'}' | b']'))
            && !inside_string(&out, i)
        {
            out[i] = b' ';
        }
    }
    // Only ASCII bytes were replaced, by spaces, so the text is still UTF-8.
    String::from_utf8(out).unwrap_or_default()
}

fn inside_string(bytes: &[u8], at: usize) -> bool {
    let mut in_string = false;
    let mut i = 0;
    while i < at {
        match bytes[i] {
            b'\\' if in_string => i += 1,
            b'"' => in_string = !in_string,
            _ => {}
        }
        i += 1;
    }
    in_string
}

fn parse_json(text: &str) -> Result<serde_json::Value, String> {
    let value: serde_json::Value =
        serde_json::from_str(&blank_jsonc(text)).map_err(|e| format!("not valid JSON: {e}"))?;
    if !value.is_object() {
        return Err("not valid JSON: the file is not an object".into());
    }
    Ok(value)
}

/// The byte offset of the `{` of the value of the top-level `key`, or of the top-level object
/// when `key` is `None`. `blank` is a parsed object from [`blank_jsonc`].
fn object_start(blank: &str, key: Option<&str>) -> Option<usize> {
    let bytes = blank.as_bytes();
    let top = bytes.iter().position(|&b| b == b'{')?;
    let Some(key) = key else { return Some(top) };
    let quoted = serde_json::Value::from(key).to_string();
    let mut depth = 0;
    let mut i = top;
    while i < bytes.len() {
        match bytes[i] {
            b'{' | b'[' => depth += 1,
            b'}' | b']' => depth -= 1,
            b'"' => {
                let end = string_end(bytes, i);
                let rest = blank[end..].trim_start();
                if depth == 1 && blank[i..end] == quoted && rest.starts_with(':') {
                    let value = rest[1..].trim_start();
                    return value.starts_with('{').then(|| blank.len() - value.len());
                }
                i = end;
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// The offset just after the string that starts at `start`.
fn string_end(bytes: &[u8], start: usize) -> usize {
    let mut i = start + 1;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 1,
            b'"' => return i + 1,
            _ => {}
        }
        i += 1;
    }
    bytes.len()
}

/// The text with the dclean entry added as the first member of the servers object. The rest
/// of the text stays as it is.
fn insert_json(text: &str, key: &str, entry: &str) -> Result<String, String> {
    if text.trim().is_empty() {
        return Ok(format!(
            "{{\n  \"{key}\": {{\n    \"{NAME}\": {entry}\n  }}\n}}\n"
        ));
    }
    let value = parse_json(text)?;
    let blank = blank_jsonc(text);
    let unit = text
        .lines()
        .skip(1)
        .find_map(|l| {
            let indent = &l[..l.len() - l.trim_start().len()];
            (!indent.is_empty() && !l.trim().is_empty()).then_some(indent)
        })
        .unwrap_or("  ");
    let (at, member) = match value.get(key) {
        Some(table) if table.is_object() => {
            let at = object_start(&blank, Some(key)).ok_or("cannot find the servers object")?;
            (at, format!("\"{NAME}\": {entry}"))
        }
        Some(_) => return Err(format!("\"{key}\" is not an object")),
        None => {
            let at = object_start(&blank, None).ok_or("cannot find the top-level object")?;
            let member = format!("\"{key}\": {{\n{unit}{unit}\"{NAME}\": {entry}\n{unit}}}");
            (at, member)
        }
    };
    let line_start = text[..at].rfind('\n').map_or(0, |n| n + 1);
    let line = &text[line_start..at];
    let indent = &line[..line.len() - line.trim_start().len()];
    let inner = format!("{indent}{unit}");
    let member = member.replace('\n', &format!("\n{indent}"));
    let rest = &text[at + 1..];
    // An empty object keeps what it holds, comments included, after the new member.
    let sep = if !blank[at + 1..].trim_start().starts_with('}') {
        ",".to_string()
    } else if rest.starts_with('\n') {
        String::new()
    } else {
        format!("\n{indent}")
    };
    Ok(format!("{}\n{inner}{member}{sep}{rest}", &text[..=at]))
}

/// The lines that differ, with two lines of context: `-` removed, `+` added, ` ` kept.
fn line_diff(old: &str, new: &str) -> String {
    let old: Vec<&str> = old.lines().collect();
    let new: Vec<&str> = new.lines().collect();
    let prefix = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
    let max = old.len().min(new.len()) - prefix;
    let suffix = old
        .iter()
        .rev()
        .zip(new.iter().rev())
        .take(max)
        .take_while(|(a, b)| a == b)
        .count();
    let from = prefix.saturating_sub(2);
    let mut out = Vec::new();
    out.extend(old[from..prefix].iter().map(|l| format!(" {l}")));
    out.extend(
        old[prefix..old.len() - suffix]
            .iter()
            .map(|l| format!("-{l}")),
    );
    out.extend(
        new[prefix..new.len() - suffix]
            .iter()
            .map(|l| format!("+{l}")),
    );
    let end = (old.len() - suffix + 2).min(old.len());
    out.extend(old[old.len() - suffix..end].iter().map(|l| format!(" {l}")));
    out.join("\n")
}

/// The plan and the new text of the file.
fn plan_at(id: &str, bin: &str, home: &Path) -> Result<(McpWritePlan, String), AppError> {
    let spec = CLIENTS
        .iter()
        .find(|s| s.id == id)
        .ok_or_else(|| AppError::new(format!("unknown MCP client {id}")))?;
    let file = spec.file.as_ref().filter(|f| f.writable).ok_or_else(|| {
        AppError::new(format!(
            "dclean does not write the config of {}: follow its setup",
            spec.name
        ))
    })?;
    if !Path::new(bin).is_absolute() {
        return Err(AppError::new(format!(
            "dclean cannot find the full path of the {NAME} binary, and {} may not have your PATH: install the dclean CLI in ~/.local/bin or on PATH, then try again",
            spec.name
        )));
    }
    let path = local_path(file, home);
    let old = match std::fs::read_to_string(&path) {
        Ok(text) => Some(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let parent = path.parent().unwrap_or(Path::new("/"));
            if !parent.is_dir() {
                return Err(AppError::new(format!(
                    "{} does not exist: start {} once, then try again",
                    parent.display(),
                    spec.name
                )));
            }
            None
        }
        Err(e) => {
            return Err(AppError::new(format!(
                "cannot read {}: {e}",
                path.display()
            )));
        }
    };
    let old_text = old.as_deref().unwrap_or("");
    let fail = |reason: String| AppError::new(format!("{}: {reason}", path.display()));
    if old.is_some() && registered(file, old_text).map_err(fail)? {
        return Err(fail(format!("{} is already registered", NAME)));
    }
    let new = insert_json(old_text, file.key, &fill(file.entry, bin)).map_err(fail)?;
    let backup = old
        .is_some()
        .then(|| format!("{}.dclean-backup", path.display()));
    let plan = McpWritePlan {
        client: spec.id.into(),
        path: path.display().to_string(),
        diff: line_diff(old_text, &new),
        backup,
    };
    Ok((plan, new))
}

fn write_at(id: &str, bin: &str, home: &Path, diff: &str) -> Result<McpWritePlan, AppError> {
    let (plan, new) = plan_at(id, bin, home)?;
    if plan.diff != diff {
        return Err(AppError::new(format!(
            "{} changed since you saw the diff: review it again",
            plan.path
        )));
    }
    let path = Path::new(&plan.path);
    // A symlinked config, as in a dotfiles repository, keeps its link: the write goes to its
    // target.
    let target = dunce::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    // The new file and the backup keep the mode of the old file; a new file stays 0600.
    let mode = std::fs::metadata(&target).ok().map(|m| m.permissions());
    let write = |to: &Path, bytes: &[u8]| -> std::io::Result<()> {
        write_private(to, bytes)?;
        match &mode {
            Some(mode) => std::fs::set_permissions(to, mode.clone()),
            None => Ok(()),
        }
    };
    if let Some(backup) = &plan.backup {
        write(Path::new(backup), &std::fs::read(&target)?)?;
    }
    write(&target, new.as_bytes())?;
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BIN: &str = "/opt/dclean bin/dclean";

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dclean-mcpc-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn client<'a>(clients: &'a [McpClient], id: &str) -> &'a McpClient {
        clients.iter().find(|c| c.id == id).unwrap()
    }

    #[test]
    fn mcp_clients_table_covers_every_client_with_docs_and_a_way_to_add_dclean() {
        let home = temp("table");
        let clients = clients_at(BIN, &home);
        std::fs::remove_dir_all(&home).unwrap();

        let names: Vec<&str> = clients.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "Claude Code",
                "Claude Desktop",
                "Codex CLI",
                "Gemini CLI",
                "Cursor",
                "VS Code (GitHub Copilot)",
                "Windsurf",
                "Zed",
                "Cline",
                "Continue",
                "Goose",
                "opencode"
            ]
        );
        for c in &clients {
            assert!(c.docs_url.starts_with("https://"), "{}", c.name);
            for text in c.command.iter().chain(c.file.iter().map(|f| &f.snippet)) {
                assert!(text.contains("dclean bin/dclean"), "{}: {text}", c.name);
            }
            if let Some(file) = &c.file {
                assert!(!file.macos_path.is_empty() && !file.linux_path.is_empty());
                assert!(!file.writable || c.command.is_none(), "{}", c.name);
            }
        }
    }

    #[test]
    fn mcp_clients_commands_and_snippets_quote_the_full_binary_path() {
        let clients = clients_at(BIN, Path::new("/nonexistent"));
        assert_eq!(
            client(&clients, "claude-code").command.as_deref(),
            Some(
                "claude mcp add --transport stdio --scope user dclean -- '/opt/dclean bin/dclean' mcp"
            )
        );
        let codex = client(&clients, "codex").file.as_ref().unwrap();
        assert_eq!(codex.format, McpConfigFormat::Toml);
        assert_eq!(
            codex.snippet,
            "[mcp_servers.dclean]\ncommand = \"/opt/dclean bin/dclean\"\nargs = [\"mcp\"]"
        );
        let cursor = client(&clients, "cursor").file.as_ref().unwrap();
        let value: serde_json::Value = serde_json::from_str(&cursor.snippet).unwrap();
        assert_eq!(value["mcpServers"]["dclean"]["command"], BIN);
        let opencode = client(&clients, "opencode").file.as_ref().unwrap();
        let value: serde_json::Value = serde_json::from_str(&opencode.snippet).unwrap();
        assert_eq!(value["mcp"]["servers"]["dclean"]["command"][0], BIN);
        let goose = client(&clients, "goose").file.as_ref().unwrap();
        assert_eq!(goose.format, McpConfigFormat::Yaml);
        assert!(
            goose
                .snippet
                .starts_with("extensions:\n  dclean:\n    name: dclean\n")
        );
        assert!(client(&clients, "windsurf").file.is_none());
    }

    #[test]
    fn mcp_clients_markdown_lists_every_client() {
        let page = mcp_clients_markdown("/path/to/dclean");
        for spec in CLIENTS {
            assert!(page.contains(&format!("## {}", spec.name)));
            assert!(page.contains(spec.docs_url));
        }
    }

    #[test]
    fn mcp_clients_write_detection_reads_registered_missing_and_unreadable_files() {
        let home = temp("detect");
        std::fs::create_dir_all(home.join(".cursor")).unwrap();
        std::fs::write(
            home.join(".cursor/mcp.json"),
            r#"{ "mcpServers": { "dclean": { "command": "x" } } }"#,
        )
        .unwrap();
        std::fs::create_dir_all(home.join(".gemini")).unwrap();
        std::fs::write(home.join(".gemini/settings.json"), "{ not json").unwrap();
        std::fs::create_dir_all(home.join(".codex")).unwrap();
        std::fs::write(
            home.join(".codex/config.toml"),
            "[mcp_servers.other]\ncommand = \"o\"\n",
        )
        .unwrap();
        std::fs::create_dir_all(home.join(".config/zed")).unwrap();
        std::fs::write(
            home.join(".config/zed/settings.json"),
            "// Zed settings\n{\n  \"context_servers\": {\n    \"dclean\": { \"command\": \"x\" }, // mine\n  },\n}\n",
        )
        .unwrap();
        let clients = clients_at(BIN, &home);
        std::fs::remove_dir_all(&home).unwrap();

        let state = |id| client(&clients, id).detected.state;
        assert_eq!(state("cursor"), McpDetectState::Registered);
        assert_eq!(
            state("zed"),
            McpDetectState::Registered,
            "JSONC with comments"
        );
        assert_eq!(state("codex"), McpDetectState::NotRegistered);
        assert_eq!(state("claude-desktop"), McpDetectState::NoFile);
        assert_eq!(state("continue"), McpDetectState::NotChecked);
        let gemini = &client(&clients, "gemini").detected;
        assert_eq!(gemini.state, McpDetectState::Unreadable);
        assert!(
            gemini
                .reason
                .as_deref()
                .unwrap()
                .starts_with("not valid JSON")
        );
        assert!(
            gemini
                .path
                .as_deref()
                .unwrap()
                .ends_with(".gemini/settings.json")
        );
    }

    #[test]
    fn mcp_clients_write_adds_only_dclean_and_keeps_the_rest_and_a_backup() {
        let home = temp("write");
        let dir = home.join(".cursor");
        std::fs::create_dir_all(&dir).unwrap();
        let old = "{\n    \"theme\": \"dark\",\n    \"mcpServers\": {\n        \"other\": { \"command\": \"o\" }\n    }\n}\n";
        std::fs::write(dir.join("mcp.json"), old).unwrap();

        let (plan, _) = plan_at("cursor", BIN, &home).unwrap();
        let unchanged = std::fs::read_to_string(dir.join("mcp.json")).unwrap();
        let refused = write_at("cursor", BIN, &home, "another diff");
        write_at("cursor", BIN, &home, &plan.diff).unwrap();
        let new = std::fs::read_to_string(dir.join("mcp.json")).unwrap();
        let backup = std::fs::read_to_string(dir.join("mcp.json.dclean-backup")).unwrap();
        let again = plan_at("cursor", BIN, &home);
        std::fs::remove_dir_all(&home).unwrap();

        assert_eq!(unchanged, old, "the plan writes nothing");
        assert!(refused.is_err(), "no write without the confirmed diff");
        assert_eq!(
            plan.diff,
            "     \"theme\": \"dark\",\n     \"mcpServers\": {\n+        \"dclean\": { \"type\": \"stdio\", \"command\": \"/opt/dclean bin/dclean\", \"args\": [\"mcp\"] },\n         \"other\": { \"command\": \"o\" }\n     }"
        );
        assert_eq!(backup, old);
        let removed: String = new.replace(
            "\n        \"dclean\": { \"type\": \"stdio\", \"command\": \"/opt/dclean bin/dclean\", \"args\": [\"mcp\"] },",
            "",
        );
        assert_eq!(removed, old, "only the dclean entry is added");
        let value: serde_json::Value = serde_json::from_str(&new).unwrap();
        assert_eq!(value["mcpServers"]["other"]["command"], "o");
        assert!(again.unwrap_err().message.contains("already registered"));
    }

    #[test]
    fn mcp_clients_write_adds_the_servers_key_to_jsonc_and_creates_a_new_file() {
        let home = temp("jsonc");
        std::fs::create_dir_all(home.join(".config/zed")).unwrap();
        let old = "// Zed\n{\n  \"theme\": \"One\", // a comment\n}\n";
        std::fs::write(home.join(".config/zed/settings.json"), old).unwrap();
        std::fs::create_dir_all(home.join(".cursor")).unwrap();

        let (_, zed) = plan_at("zed", BIN, &home).unwrap();
        let (cursor, created) = plan_at("cursor", BIN, &home).unwrap();
        let no_folder = plan_at("claude-desktop", BIN, &home);
        let cli_client = plan_at("claude-code", BIN, &home);
        std::fs::remove_dir_all(&home).unwrap();

        assert_eq!(
            zed,
            "// Zed\n{\n  \"context_servers\": {\n    \"dclean\": { \"command\": \"/opt/dclean bin/dclean\", \"args\": [\"mcp\"], \"env\": {} }\n  },\n  \"theme\": \"One\", // a comment\n}\n"
        );
        assert!(parse_json(&zed).is_ok());
        assert_eq!(cursor.backup, None);
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&created).unwrap()["mcpServers"]["dclean"]["args"]
                [0],
            "mcp"
        );
        assert!(no_folder.unwrap_err().message.contains("does not exist"));
        assert!(cli_client.is_err(), "a CLI client gets only its command");
    }

    #[test]
    fn mcp_clients_write_keeps_a_comment_in_an_empty_servers_object() {
        let old = "{\n  \"mcpServers\": {\n    // \"old\": { \"command\": \"o\" }\n  }\n}\n";
        let out = insert_json(old, "mcpServers", "{}").unwrap();
        assert_eq!(
            out,
            "{\n  \"mcpServers\": {\n    \"dclean\": {}\n    // \"old\": { \"command\": \"o\" }\n  }\n}\n"
        );
        assert!(parse_json(&out).is_ok());
        let inline = insert_json("{ \"mcpServers\": { /* none */ } }", "mcpServers", "{}").unwrap();
        assert_eq!(
            inline,
            "{ \"mcpServers\": {\n  \"dclean\": {}\n /* none */ } }"
        );
        assert!(parse_json(&inline).is_ok());
    }

    #[test]
    fn mcp_clients_write_keeps_a_comment_in_an_empty_top_level_object() {
        let out = insert_json("{\n  // my settings\n}\n", "mcpServers", "{}").unwrap();
        assert_eq!(
            out,
            "{\n  \"mcpServers\": {\n    \"dclean\": {}\n  }\n  // my settings\n}\n"
        );
        assert!(parse_json(&out).is_ok());
    }

    #[cfg(unix)]
    #[test]
    fn mcp_clients_write_goes_through_a_symlink_and_keeps_the_mode() {
        use std::os::unix::fs::PermissionsExt;

        let home = temp("symlink");
        let dotfiles = home.join("dotfiles");
        std::fs::create_dir_all(&dotfiles).unwrap();
        std::fs::create_dir_all(home.join(".cursor")).unwrap();
        let target = dotfiles.join("cursor-mcp.json");
        let old = "{\n  \"mcpServers\": {\n    \"other\": { \"command\": \"o\" }\n  }\n}\n";
        std::fs::write(&target, old).unwrap();
        std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o644)).unwrap();
        let link = home.join(".cursor/mcp.json");
        std::os::unix::fs::symlink(&target, &link).unwrap();

        let (plan, _) = plan_at("cursor", BIN, &home).unwrap();
        write_at("cursor", BIN, &home, &plan.diff).unwrap();
        let is_link = std::fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink();
        let new = std::fs::read_to_string(&target).unwrap();
        let mode = std::fs::metadata(&target).unwrap().permissions().mode() & 0o777;
        let backup_path = PathBuf::from(plan.backup.unwrap());
        let backup = std::fs::read_to_string(&backup_path).unwrap();
        let backup_mode = std::fs::metadata(&backup_path)
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        std::fs::remove_dir_all(&home).unwrap();

        assert!(is_link, "the link stays a link");
        assert!(
            new.contains("\"dclean\"") && new.contains("\"other\""),
            "{new}"
        );
        assert_eq!(backup, old);
        assert_eq!((mode, backup_mode), (0o644, 0o644));
    }

    #[test]
    fn mcp_clients_write_refuses_a_bare_binary_name() {
        let home = temp("bare");
        std::fs::create_dir_all(home.join(".cursor")).unwrap();
        let plan = plan_at("cursor", "dclean", &home);
        let write = write_at("cursor", "dclean", &home, "");
        std::fs::remove_dir_all(&home).unwrap();

        assert!(plan.unwrap_err().message.contains("full path"));
        assert!(write.unwrap_err().message.contains("full path"));
    }

    #[test]
    fn mcp_clients_binary_is_the_cli_then_path_then_local_bin_then_the_bare_name() {
        let home = temp("binary");
        let on_path = home.join("bin");
        let local = home.join(".local/bin");
        std::fs::create_dir_all(&on_path).unwrap();
        std::fs::create_dir_all(&local).unwrap();
        let path = std::env::join_paths([home.join("empty"), on_path.clone()]).unwrap();
        let cli = Path::new("/usr/bin/dclean");
        let desktop = Path::new("/Applications/dclean.app/Contents/MacOS/dclean-desktop");

        let none = find_binary(Some(desktop), Some(&path), &home);
        std::fs::write(local.join("dclean"), "").unwrap();
        let local_only = find_binary(Some(desktop), Some(&path), &home);
        std::fs::write(on_path.join("dclean"), "").unwrap();
        let both = find_binary(Some(desktop), Some(&path), &home);
        let exe = find_binary(Some(cli), Some(&path), &home);
        std::fs::remove_dir_all(&home).unwrap();

        assert_eq!(none, "dclean");
        assert_eq!(local_only, local.join("dclean").display().to_string());
        assert_eq!(both, on_path.join("dclean").display().to_string());
        assert_eq!(exe, "/usr/bin/dclean");
    }

    #[test]
    fn mcp_clients_vscode_command_quotes_the_json_argument() {
        let clients = clients_at("/opt/it's/dclean", Path::new("/nonexistent"));
        assert_eq!(
            client(&clients, "vscode").command.as_deref(),
            Some(
                r#"code --add-mcp '{"name":"dclean","type":"stdio","command":"/opt/it'\''s/dclean","args":["mcp"]}'"#
            )
        );
    }

    #[test]
    fn mcp_clients_write_fills_an_empty_servers_object() {
        let out = insert_json("{\n  \"mcpServers\": {}\n}\n", "mcpServers", "{}").unwrap();
        assert_eq!(out, "{\n  \"mcpServers\": {\n    \"dclean\": {}\n  }\n}\n");
    }

    #[test]
    fn mcp_clients_write_refuses_a_file_that_does_not_parse() {
        let home = temp("bad");
        std::fs::create_dir_all(home.join(".cursor")).unwrap();
        std::fs::write(home.join(".cursor/mcp.json"), "{ \"mcpServers\": [").unwrap();
        let plan = plan_at("cursor", BIN, &home);
        let after = std::fs::read_to_string(home.join(".cursor/mcp.json")).unwrap();
        std::fs::remove_dir_all(&home).unwrap();

        assert!(plan.unwrap_err().message.contains("not valid JSON"));
        assert_eq!(after, "{ \"mcpServers\": [");
    }
}
