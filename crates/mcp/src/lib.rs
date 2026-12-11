//! MCP stdio server for dclean. An AI client can read scans and installed apps, propose rules
//! (switched off), drive the desktop app, and move candidates or uninstall plan items to the
//! Trash when the config allows it.
//! It never deletes permanently and never runs a clean command.
//!
//! The tools call [`App`], the same operations as the UI and the CLI. The limits of an AI client
//! live here, not in the app.
//!
//! Stdout is the MCP channel: nothing in this crate prints to stdout.

use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;

use dclean_app::ipc::{self, GuiRequest, GuiResponse};
use dclean_app::{App, AppError, CleanResult, Filter, JobAction, JobRequest};
use dclean_core::{
    Config, McpConfig, Method, Rule, RuleFile, expand_home, format_size, proposed_file,
};
use rmcp::handler::server::tool::ToolCallContext;
use rmcp::handler::server::{router::tool::ToolRouter, wrapper::Parameters};
use rmcp::model::{CallToolRequestParams, CallToolResponse, JsonObject};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler, ServiceExt, tool, tool_handler, tool_router};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

type ToolResult = Result<String, String>;

/// Starts the server on stdin and stdout and runs until the client disconnects.
pub fn run(config: Config, dir: PathBuf) -> anyhow::Result<()> {
    if !config.mcp.enabled {
        anyhow::bail!(
            "the MCP server is off. Add `[mcp]` with `enabled = true` to {} (default ~/.config/dclean/config.toml)",
            dir.join("config.toml").display()
        );
    }
    tokio::runtime::Runtime::new()?.block_on(async {
        let service = Server::new(config, dir)
            .serve(rmcp::transport::stdio())
            .await?;
        service.waiting().await?;
        Ok(())
    })
}

#[derive(Clone)]
pub struct Server {
    /// Holds the last scan and cache list: `trash` accepts only their candidates.
    app: App,
    mcp: McpConfig,
    dir: PathBuf,
    tool_router: ToolRouter<Self>,
}

#[derive(Deserialize, JsonSchema)]
pub struct PathArgs {
    /// A folder or file path. "~/" is the home folder.
    pub path: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct PathsArgs {
    /// Paths exactly as the `scan` or `list_caches` results show them.
    pub paths: Vec<String>,
}

#[derive(Deserialize, JsonSchema)]
pub struct WorktreesArgs {
    /// Also read the GitHub pull request of each pushed worktree with `gh`, over the network.
    #[serde(default)]
    pub check_prs: bool,
}

#[derive(Deserialize, JsonSchema)]
pub struct AppIdArgs {
    /// The id of an app, as `list_apps` shows it.
    pub id: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct ItemsArgs {
    /// Item paths exactly as the last `plan_uninstall` result of their app shows them.
    pub paths: Vec<String>,
}

#[derive(Deserialize, JsonSchema)]
pub struct RuleArgs {
    /// Rule id: lowercase letters, digits, and dashes, for example "bazel".
    pub id: String,
    /// Display name, for example "Bazel".
    pub name: String,
    /// Group in the UI, for example js, rust, go, apple, python, jvm.
    pub ecosystem: String,
    /// "safe", "caution", or "dangerous".
    pub safety: String,
    /// Project rule: sibling file names that identify the project. "*.ext" matches a suffix.
    #[serde(default)]
    pub markers: Vec<String>,
    /// Project rule: artifact folder names next to a marker.
    #[serde(default)]
    pub dirs: Vec<String>,
    /// Global rule: cache paths, "~/" is the home folder.
    #[serde(default)]
    pub paths: Vec<String>,
    /// The tool's own clean command, if it has one.
    pub clean_cmd: Option<String>,
    /// How the content comes back after a cleanup.
    pub restore: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct SectionArgs {
    /// The id of a section: `gui_state` lists them in `sections`.
    pub section: String,
}

/// The Cleanup tab filters. A missing field leaves that filter unchanged.
#[derive(Deserialize, Serialize, JsonSchema)]
pub struct FilterArgs {
    pub query: Option<String>,
    /// Any of "safe", "caution", "dangerous".
    pub safety: Option<Vec<String>>,
    pub ecosystem: Option<String>,
    pub min_bytes: Option<u64>,
}

#[derive(Deserialize, JsonSchema)]
pub struct RescanArgs {
    /// Folder to scan. Without it the app scans its current root again.
    pub root: Option<String>,
}

/// `value` as a JSON document with `schema_version`. An array needs a key around it.
fn to_json(value: &impl Serialize) -> ToolResult {
    let document = dclean_app::json_document(value).map_err(|e| e.message)?;
    serde_json::to_string_pretty(&document).map_err(|e| e.to_string())
}

/// Parses a plain string into a core enum, such as Safety, through its serde names.
fn parse<T: serde::de::DeserializeOwned>(what: &str, value: &str) -> Result<T, String> {
    serde_json::from_value(json!(value)).map_err(|_| format!("unknown {what} {value:?}"))
}

/// Runs blocking work (file IO, a scan) off the async runtime.
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| e.to_string())
}

#[tool_router]
impl Server {
    pub fn new(config: Config, dir: PathBuf) -> Self {
        Self {
            mcp: config.mcp.clone(),
            app: App::new(config, dir.clone(), Arc::new(|_| {})),
            dir,
            tool_router: Self::tool_router(),
        }
    }

    /// Calls the app on a blocking thread and returns the JSON of its result.
    async fn call<T: Serialize + Send + 'static>(
        &self,
        f: impl FnOnce(&App) -> Result<T, AppError> + Send + 'static,
    ) -> ToolResult {
        let app = self.app.clone();
        let value = blocking(move || f(&app)).await?.map_err(|e| e.message)?;
        to_json(&value)
    }

    #[tool(
        description = "Scan a folder. Returns the summary (total_bytes, entries, unreadable, unreadable_paths, cleanable_bytes, candidates; unreadable above 0 means the totals are incomplete), the 20 biggest children, and the build artifacts that rules mark as cleanable (path, size in bytes, rule_id, safety, restore)."
    )]
    async fn scan(&self, Parameters(args): Parameters<PathArgs>) -> ToolResult {
        self.call(move |app| {
            let state = app.scan(Some(args.path))?;
            let summary = state
                .summary
                .ok_or_else(|| AppError::new("the scan has no summary"))?;
            let mut top = app.list_children(0)?;
            top.truncate(20);
            Ok(json!({
                "root": state.root,
                "total_human": format_size(summary.total_bytes),
                "cleanable_human": format_size(summary.cleanable_bytes),
                "summary": summary,
                "top_children": top,
                "candidates": app.list_candidates()?,
            }))
        })
        .await
    }

    #[tool(
        description = "List the global tool caches that exist on this machine (path, size in bytes, rule_id, safety, restore), largest first."
    )]
    async fn list_caches(&self) -> ToolResult {
        self.call(|app| Ok(json!({ "caches": app.list_caches()? })))
            .await
    }

    #[tool(
        description = "List the linked Git worktrees of the last scan (path, branch, head, repo, size in bytes), largest first, each with its state (integrated, pr_merged, pr_closed, pr_open, pushed, not_pushed, dirty, locked, blocked, unknown) and the evidence of the state. Only integrated and pr_merged worktrees are finished. check_prs reads the pull requests with gh. Read-only: it never removes a worktree."
    )]
    async fn list_worktrees(&self, Parameters(args): Parameters<WorktreesArgs>) -> ToolResult {
        self.call(move |app| {
            let worktrees = if args.check_prs {
                app.check_worktree_prs()?
            } else {
                app.list_worktrees()
            };
            Ok(json!({ "worktrees": worktrees }))
        })
        .await
    }

    #[tool(
        description = "List the cleanup rules, also the disabled ones: id, name, ecosystem, safety, kind, markers, dirs, paths, clean_cmd, restore, enabled, and what the last scan found."
    )]
    async fn list_rules(&self) -> ToolResult {
        self.call(|app| Ok(json!({ "rules": app.list_rules()? })))
            .await
    }

    #[tool(
        description = "Explain a path: the rule that matches it (from the last scan or the global cache rules), its safety and restore text, its size in the last scan, whether the config protects or ignores it, and its git_state when it is a Git checkout or inside one: { state, work }, where state is { kind: checked, root, changed, untracked, stashes, unpushed } (the work that a move to the Trash would lose) or { kind: unknown, root, reason }, and work names that work or why the state is unknown (null when there is none)."
    )]
    async fn explain_path(&self, Parameters(args): Parameters<PathArgs>) -> ToolResult {
        self.call(move |app| {
            let path = expand_home(&args.path);
            let path = dunce::canonicalize(&path).unwrap_or(path);
            let shown = path.display().to_string();
            let candidate = app.candidate_holding(&shown)?;
            let rules = app.list_rules()?;
            let rule = match &candidate {
                Some(c) => rules.iter().find(|r| r.id == c.rule_id),
                None => rules
                    .iter()
                    .find(|r| r.paths.iter().any(|p| path.starts_with(expand_home(p)))),
            };
            Ok(json!({
                "path": path,
                "rule": rule.map(|r| json!({
                    "id": r.id, "name": r.name, "safety": r.safety,
                    "restore": r.restore, "clean_cmd": r.clean_cmd, "enabled": r.enabled,
                })),
                "inside_candidate": candidate.map(|c| c.path),
                "scanned_size": app.entry_at(&shown).ok().map(|e| e.size),
                "protected_or_ignored": app.get_config().config.is_excluded(&path),
                "git_state": app.git_state(&shown)?,
            }))
        })
        .await
    }

    #[tool(
        description = "Propose a new cleanup rule. Writes rules.d/proposed-<id>.toml in the dclean config folder with enabled = false, so it has no effect until the user reviews it and sets enabled = true. A project rule needs markers and dirs; a global rule needs paths. Never overwrites a file."
    )]
    async fn propose_rule(&self, Parameters(args): Parameters<RuleArgs>) -> ToolResult {
        let rule = Rule {
            safety: parse("safety", &args.safety)?,
            id: args.id,
            name: args.name,
            ecosystem: args.ecosystem,
            markers: args.markers,
            dirs: args.dirs,
            paths: args.paths,
            clean_cmd: args.clean_cmd,
            docs_url: None,
            manual_cmd: None,
            items: Vec::new(),
            restore: args.restore,
            enabled: false,
            min_age_days: 0,
            min_size: 0,
            keep_newest: 0,
            command_only: false,
            description: None,
            disposition: None,
        };
        rule.validate().map_err(|e| e.to_string())?;
        let rules_dir = self.dir.join("rules.d");
        let file = rules_dir.join(proposed_file(&rule.id));
        let text =
            toml::to_string_pretty(&RuleFile { rule: vec![rule] }).map_err(|e| e.to_string())?;
        let target = file.clone();
        blocking(move || {
            std::fs::create_dir_all(&rules_dir)
                .and_then(|()| {
                    std::fs::OpenOptions::new()
                        .write(true)
                        .create_new(true)
                        .open(&target)
                })
                .and_then(|mut f| f.write_all(text.as_bytes()))
        })
        .await?
        .map_err(|e| format!("{}: {e}", file.display()))?;
        Ok(format!(
            "Wrote {}. The rule is off: ask the user to review the file and set enabled = true.",
            file.display()
        ))
    }

    #[tool(
        description = "Move cleanup candidates to the Trash. Each path must be a candidate from the last scan or list_caches result. Works only when the user set [mcp] allow_trash = true. Never deletes permanently. Refuses a path in a Git checkout that holds work (changed or untracked files, stashes, or commits not pushed) or whose Git state is unknown: the user moves it from the UI after a confirmation. Returns the result for each path and the bytes freed."
    )]
    async fn trash(&self, Parameters(args): Parameters<PathsArgs>) -> ToolResult {
        if !self.mcp.allow_trash {
            return Err("moving to the Trash is off. The user can set `allow_trash = true` under [mcp] in config.toml".into());
        }
        // The app refuses a path that is not a candidate and records each cleanup in its history.
        // The MCP server never asks, so it refuses a path whose move the UI confirms first.
        self.call(move |app| {
            let mut results = Vec::new();
            let mut paths = Vec::new();
            for path in args.paths {
                let refusal = match app.git_state(&path) {
                    Ok(report) => report.and_then(|r| r.work).map(|work| {
                        format!(
                            "the Trash would lose Git work ({work}): ask the user to move it from the UI"
                        )
                    }),
                    Err(e) => Some(format!(
                        "the Git state is unknown: {}: ask the user to move it from the UI",
                        e.message
                    )),
                };
                match refusal {
                    Some(error) => results.push(CleanResult {
                        path,
                        ok: false,
                        freed_bytes: 0,
                        error: Some(error),
                    }),
                    None => paths.push(path),
                }
            }
            results.extend(app.clean(&paths, Method::Trash));
            let freed: u64 = results.iter().map(|r| r.freed_bytes).sum();
            Ok(json!({
                "freed": freed,
                "freed_human": format_size(freed),
                "results": results,
            }))
        })
        .await
    }

    #[tool(
        description = "List the installed apps: id, name, version, path, source (bundle, desktop, flatpak, snap), and package."
    )]
    async fn list_apps(&self) -> ToolResult {
        self.call(|app| Ok(json!({ "apps": app.list_apps() })))
            .await
    }

    #[tool(
        description = "Plan the uninstall of an app without changing anything: the app and its leftovers, each with path, size in bytes, confidence (high, medium, low), and needs_root. A flatpak or a snap has the package manager command in `command`. Read only."
    )]
    async fn plan_uninstall(&self, Parameters(args): Parameters<AppIdArgs>) -> ToolResult {
        self.call(move |app| app.plan_uninstall(&args.id)).await
    }

    #[tool(
        description = "Move items of the last plan_uninstall result to the Trash, one job per item. Works only when the user set [mcp] allow_trash = true. Never deletes permanently. An item that needs root, or that changed since the plan, fails. Returns the jobs with their state, freed_bytes, and error."
    )]
    async fn uninstall(&self, Parameters(args): Parameters<ItemsArgs>) -> ToolResult {
        if !self.mcp.allow_trash {
            return Err("moving to the Trash is off. The user can set `allow_trash = true` under [mcp] in config.toml".into());
        }
        // The app refuses a path that is not an item of a plan and records each move in its history.
        self.call(move |app| {
            let requests = args
                .paths
                .into_iter()
                .map(|path| JobRequest {
                    path,
                    action: JobAction::Uninstall,
                })
                .collect();
            let ids: Vec<u32> = app.start_jobs(requests).iter().map(|j| j.id).collect();
            Ok(json!({ "jobs": app.wait_jobs(&ids, |_| {}) }))
        })
        .await
    }

    async fn gui(&self, req: GuiRequest) -> ToolResult {
        if !self.mcp.gui_link {
            return Err("the GUI link is off. The user can set `gui_link = true` under [mcp] in config.toml".into());
        }
        let dir = self.dir.clone();
        match blocking(move || ipc::request(&dir, &req)).await? {
            Ok(GuiResponse::Ok { state }) => to_json(&state),
            Ok(GuiResponse::Error { message }) => Err(message),
            Err(e) => Err(format!(
                "no dclean app serves the GUI link ({}). Open the dclean desktop app or run `dclean web`",
                e.message
            )),
        }
    }

    #[tool(
        description = "Show what the dclean desktop app shows now: section, sections, root, filters, selection."
    )]
    async fn gui_state(&self) -> ToolResult {
        self.gui(GuiRequest::State).await
    }

    #[tool(description = "Switch the dclean desktop app to a section.")]
    async fn gui_navigate(&self, Parameters(args): Parameters<SectionArgs>) -> ToolResult {
        self.gui(GuiRequest::Navigate {
            section: args.section,
        })
        .await
    }

    #[tool(description = "Set the filters of the Cleanup tab in the dclean desktop app.")]
    async fn gui_set_filter(&self, Parameters(args): Parameters<FilterArgs>) -> ToolResult {
        let filter: Filter = serde_json::to_value(&args)
            .and_then(serde_json::from_value)
            .map_err(|e| format!("bad filter: {e}"))?;
        self.gui(GuiRequest::SetFilter { filter }).await
    }

    #[tool(
        description = "Select candidates in the dclean desktop app so the user can review and clean them there."
    )]
    async fn gui_select(&self, Parameters(args): Parameters<PathsArgs>) -> ToolResult {
        let paths = args.paths.iter().map(|p| expand_home(p)).collect();
        self.gui(GuiRequest::Select { paths }).await
    }

    #[tool(description = "Make the dclean desktop app scan a folder again.")]
    async fn gui_rescan(&self, Parameters(args): Parameters<RescanArgs>) -> ToolResult {
        let root = args.root.as_deref().map(expand_home);
        self.gui(GuiRequest::Rescan { root }).await
    }
}

/// A short summary of the arguments of a call: the first non-empty one of the paths, the path,
/// the app id, the section, and the root, else every value.
fn summary(args: Option<&JsonObject>) -> String {
    let text = |v: &Value| match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Array(items) => items
            .iter()
            .map(|i| i.as_str().map_or_else(|| i.to_string(), str::to_owned))
            .collect::<Vec<_>>()
            .join(", "),
        other => other.to_string(),
    };
    let Some(args) = args else {
        return String::new();
    };
    match ["paths", "path", "id", "section", "root"]
        .iter()
        .find_map(|k| args.get(*k).map(text).filter(|t| !t.is_empty()))
    {
        Some(t) => t,
        None => args
            .values()
            .map(text)
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join(" "),
    }
}

/// The error of a call, and the bytes that a `trash` or an `uninstall` call moved to the Trash.
fn outcome(tool: &str, response: &Result<CallToolResponse, ErrorData>) -> (Option<String>, u64) {
    let result = match response {
        Ok(CallToolResponse::Complete(result)) => result,
        Ok(_) => return (None, 0),
        Err(e) => return (Some(e.message.to_string()), 0),
    };
    let text = result
        .content
        .first()
        .and_then(|c| c.as_text())
        .map_or("", |t| t.text.as_str());
    if result.is_error == Some(true) {
        return (Some(text.to_owned()), 0);
    }
    if tool != "trash" && tool != "uninstall" {
        return (None, 0);
    }
    let value: Option<Value> = serde_json::from_str(text).ok();
    let moved = value.and_then(|v| match tool {
        "trash" => v["freed"].as_u64(),
        _ => v["jobs"]
            .as_array()
            .map(|jobs| jobs.iter().filter_map(|j| j["freed_bytes"].as_u64()).sum()),
    });
    let trashed = moved.unwrap_or_else(|| {
        // Stderr only: stdout is the MCP channel.
        eprintln!("dclean: the result of {tool} has no moved bytes; the MCP history records 0");
        0
    });
    (None, trashed)
}

#[tool_handler(
    router = self.tool_router,
    name = "dclean",
    instructions = "dclean finds developer caches and build artifacts. Call scan or list_caches first. Propose rules with propose_rule; they stay off until the user enables them. trash moves only scanned candidates to the Trash, and only when the user allows it. list_apps and plan_uninstall read the installed apps; uninstall moves items of a plan to the Trash, also only when the user allows it."
)]
impl ServerHandler for Server {
    /// Runs the tool and records the call, a success or an error, in `history.db`.
    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let tool = request.name.to_string();
        let args = summary(request.arguments.as_ref());
        let response = self
            .tool_router
            .call(ToolCallContext::new(self, request, context))
            .await;
        let (error, trashed) = outcome(&tool, &response);
        let app = self.app.clone();
        let recorded =
            blocking(move || app.record_mcp_call(&tool, &args, error.as_deref(), trashed)).await;
        if let Err(e) = recorded {
            eprintln!("dclean: cannot record an MCP call: {e}");
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dclean-mcp-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn rule_args(id: &str) -> Parameters<RuleArgs> {
        Parameters(RuleArgs {
            id: id.into(),
            name: "Bazel".into(),
            ecosystem: "bazel".into(),
            safety: "safe".into(),
            markers: vec!["WORKSPACE".into()],
            dirs: vec!["bazel-out".into()],
            paths: vec![],
            clean_cmd: Some("bazel clean".into()),
            restore: "The next build recreates it.".into(),
        })
    }

    #[tokio::test]
    async fn propose_rule_writes_a_disabled_rule_once() {
        let dir = temp_dir("propose");
        let server = Server::new(Config::default(), dir.clone());

        assert!(server.propose_rule(rule_args("Bad/Id")).await.is_err());
        server.propose_rule(rule_args("bazel")).await.unwrap();
        let text = std::fs::read_to_string(dir.join("rules.d/proposed-bazel.toml")).unwrap();
        let again = server.propose_rule(rule_args("bazel")).await;
        let rules = Config::default().rules_in(&dir).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();

        let parsed: RuleFile = toml::from_str(&text).unwrap();
        assert_eq!(parsed.rule.len(), 1);
        assert!(!parsed.rule[0].enabled);
        assert!(again.is_err(), "an existing file is not overwritten");
        assert!(
            !rules.iter().any(|r| r.id == "bazel"),
            "a proposed rule stays off"
        );
    }

    #[tokio::test]
    async fn list_rules_is_a_versioned_document() {
        let server = Server::new(Config::default(), temp_dir("list-rules"));
        let reply = server.list_rules().await.unwrap();
        let document: serde_json::Value = serde_json::from_str(&reply).unwrap();

        assert_eq!(document["schema_version"], 1, "{reply}");
        assert!(
            document["rules"]
                .as_array()
                .unwrap()
                .iter()
                .any(|r| r["id"] == "cargo"),
            "{reply}"
        );
    }

    #[tokio::test]
    async fn trash_refuses_when_off_or_not_a_candidate() {
        let dir = temp_dir("trash");
        std::fs::create_dir_all(dir.join("keep")).unwrap();
        let keep = dir.join("keep").display().to_string();

        let off = Server::new(Config::default(), dir.clone());
        let refused = off
            .trash(Parameters(PathsArgs {
                paths: vec![keep.clone()],
            }))
            .await;
        assert!(refused.unwrap_err().contains("allow_trash"));

        let mut config = Config::default();
        config.mcp.allow_trash = true;
        let on = Server::new(config, dir.clone());
        let reply = on
            .trash(Parameters(PathsArgs { paths: vec![keep] }))
            .await
            .unwrap();
        let still_there = dir.join("keep").exists();
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(reply.contains("not a candidate"));
        assert!(reply.contains(r#""freed": 0"#));
        assert!(reply.contains(r#""schema_version": 1"#), "{reply}");
        assert!(still_there);
    }

    /// A Cargo project in a new Git repository `<dir>/repo` with an untracked `target`, and a
    /// server that can move to the Trash.
    fn git_project(name: &str) -> (PathBuf, PathBuf, Server) {
        let dir = temp_dir(name);
        let repo = dir.join("repo");
        std::fs::create_dir_all(repo.join("target/debug")).unwrap();
        std::fs::write(repo.join("Cargo.toml"), "[package]\n").unwrap();
        std::fs::write(repo.join("target/debug/out"), "x").unwrap();
        git_in(&repo, &["init", "-q"]);
        let mut config = Config::default();
        config.mcp.allow_trash = true;
        let server = Server::new(config, dir.join("config"));
        (dir, repo, server)
    }

    fn git_in(repo: &Path, args: &[&str]) {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(repo)
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
    }

    /// Scans `repo` and asks the trash tool for its `target`: the reply, and whether `target`
    /// still exists.
    async fn trash_target(server: &Server, repo: &Path) -> (String, bool) {
        server
            .scan(Parameters(PathArgs {
                path: repo.display().to_string(),
            }))
            .await
            .unwrap();
        let target = dunce::canonicalize(repo.join("target")).unwrap();
        let reply = server
            .trash(Parameters(PathsArgs {
                paths: vec![target.display().to_string()],
            }))
            .await
            .unwrap();
        (reply, target.exists())
    }

    #[tokio::test]
    async fn mcp_git_state() {
        let (dir, repo, server) = git_project("git-state");
        let explain = |path: PathBuf| {
            server.explain_path(Parameters(PathArgs {
                path: path.display().to_string(),
            }))
        };
        let reply: Value = serde_json::from_str(&explain(repo.clone()).await.unwrap()).unwrap();
        let outside: Value = serde_json::from_str(&explain(dir.clone()).await.unwrap()).unwrap();
        let root = dunce::canonicalize(&repo).unwrap().display().to_string();
        // `target` is untracked, so the Trash would lose it: the tool refuses it.
        let (trash, still_there) = trash_target(&server, &repo).await;
        std::fs::remove_dir_all(&dir).unwrap();

        let state = &reply["git_state"]["state"];
        assert_eq!(state["kind"], "checked", "{reply}");
        assert_eq!(state["root"], root.as_str(), "{reply}");
        assert_eq!(state["untracked"], 2, "{reply}");
        assert_eq!(reply["git_state"]["work"], "2 untracked files", "{reply}");
        assert_eq!(outside["git_state"], Value::Null, "{outside}");
        assert!(trash.contains("1 untracked file"), "{trash}");
        assert!(trash.contains(r#""freed": 0"#), "{trash}");
        assert!(still_there);
    }

    #[tokio::test]
    async fn mcp_git_state_blocked() {
        let (dir, repo, server) = git_project("git-state-blocked");
        std::fs::write(repo.join(".gitignore"), "target/\n").unwrap();
        git_in(&repo, &["config", "filter.x.clean", "true"]);
        let (trash, still_there) = trash_target(&server, &repo).await;
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(trash.contains("the Git state is unknown"), "{trash}");
        assert!(trash.contains(r#""freed": 0"#), "{trash}");
        assert!(still_there);
    }

    /// A clean command or the removal of an item deletes for good, so only the user starts one.
    /// The test reads this file without its tests, where no command job may start.
    #[test]
    fn mcp_tools_never_run_a_command() {
        let source = include_str!("lib.rs");
        let code = &source[..source.find("#[cfg(test)]").unwrap()];
        for call in [
            concat!("JobAction::", "Command"),
            concat!(".remove_", "items("),
            concat!(".remove_all_", "items("),
            concat!(".run_clean_", "command("),
        ] {
            assert!(!code.contains(call), "an MCP tool calls {call}");
        }
    }

    /// Emptying the Trash deletes for good, so only the user starts it, from the UI, TUI, or CLI.
    #[test]
    fn no_tool_empties_the_trash() {
        let tools: Vec<String> = Server::tool_router()
            .list_all()
            .into_iter()
            .map(|t| format!("{} {}", t.name, t.description.unwrap_or_default()).to_lowercase())
            .collect();
        assert!(
            tools
                .iter()
                .all(|t| !t.contains("empty") && !t.contains("purge")),
            "{tools:?}"
        );
    }

    #[tokio::test]
    async fn apps_tools_read_and_uninstall_needs_allow_trash() {
        let dir = temp_dir("apps");
        let off = Server::new(Config::default(), dir.clone());
        let mut config = Config::default();
        config.mcp.allow_trash = true;
        let on = Server::new(config, dir.clone());
        let item = dir.join("item").display().to_string();

        let tools: Vec<String> = Server::tool_router()
            .list_all()
            .into_iter()
            .map(|t| t.name.into_owned())
            .collect();
        let missing = on
            .plan_uninstall(Parameters(AppIdArgs {
                id: "com.example.no-such-app".into(),
            }))
            .await;
        let refused = off
            .uninstall(Parameters(ItemsArgs {
                paths: vec![item.clone()],
            }))
            .await;
        let not_planned = on
            .uninstall(Parameters(ItemsArgs { paths: vec![item] }))
            .await
            .unwrap();
        let _ = std::fs::remove_dir_all(&dir);

        for name in ["list_apps", "plan_uninstall", "uninstall"] {
            assert!(tools.iter().any(|t| t == name), "{name} in {tools:?}");
        }
        assert!(missing.unwrap_err().contains("no app with the id"));
        assert!(refused.unwrap_err().contains("allow_trash"));
        assert!(
            not_planned.contains("not an item of an uninstall plan"),
            "{not_planned}"
        );
        assert!(
            not_planned.contains(r#""state": "failed""#),
            "{not_planned}"
        );
    }

    /// Calls the tool `name` through `call_tool`, as an MCP client does.
    async fn call(
        server: &Server,
        name: &'static str,
        args: Value,
    ) -> Result<CallToolResponse, ErrorData> {
        let (transport, _client) = tokio::io::duplex(4096);
        let running = rmcp::service::serve_directly(server.clone(), transport, None);
        let context = RequestContext::new(
            rmcp::model::NumberOrString::Number(1),
            running.peer().clone(),
        );
        let request = match args {
            Value::Object(args) => CallToolRequestParams::new(name).with_arguments(args),
            _ => CallToolRequestParams::new(name),
        };
        server.call_tool(request, context).await
    }

    /// The first text of a tool result.
    fn text(response: CallToolResponse) -> String {
        match response {
            CallToolResponse::Complete(result) => result.content[0].as_text().unwrap().text.clone(),
            _ => panic!("not a complete result"),
        }
    }

    /// A successful result with this text.
    fn done(text: &str) -> Result<CallToolResponse, ErrorData> {
        Ok(
            rmcp::model::CallToolResult::success(vec![rmcp::model::ContentBlock::text(text)])
                .into(),
        )
    }

    #[tokio::test]
    async fn mcp_records_each_tool_call() {
        let dir = temp_dir("record");
        let server = Server::new(Config::default(), dir.clone());

        call(&server, "list_rules", Value::Null).await.unwrap();
        call(
            &server,
            "trash",
            json!({ "paths": ["/src/web/node_modules"] }),
        )
        .await
        .unwrap();
        let unknown = call(&server, "no_such_tool", Value::Null).await;
        let calls = server.app.mcp_calls(10).unwrap();
        let stats = server.app.mcp_stats().unwrap();
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(unknown.is_err());
        assert_eq!(calls.len(), 3);
        assert_eq!(
            (calls[0].tool.as_str(), calls[0].ok),
            ("no_such_tool", false)
        );
        assert_eq!(
            (calls[1].tool.as_str(), calls[1].args.as_str(), calls[1].ok),
            ("trash", "/src/web/node_modules", false)
        );
        assert!(
            calls[1].error.as_deref().unwrap().contains("allow_trash"),
            "{calls:?}"
        );
        assert_eq!((calls[2].tool.as_str(), calls[2].ok), ("list_rules", true));
        assert_eq!((stats.calls, stats.errors), (3, 2));
        // A trash or an uninstall call records the bytes that its result reports as moved.
        assert_eq!(
            outcome("trash", &done(r#"{"freed": 300, "results": []}"#)),
            (None, 300)
        );
        assert_eq!(
            outcome(
                "uninstall",
                &done(r#"{"jobs": [{"freed_bytes": 100}, {"freed_bytes": 200}]}"#)
            ),
            (None, 300)
        );
        assert_eq!(outcome("trash", &done("not json")), (None, 0));
        assert_eq!(outcome("list_rules", &done("{}")), (None, 0));
    }

    #[test]
    fn mcp_summary_prefers_the_paths_then_the_path_then_the_id_else_every_value() {
        let summary_of = |args: Value| match args {
            Value::Object(args) => summary(Some(&args)),
            _ => summary(None),
        };

        assert_eq!(
            summary_of(json!({ "paths": ["/a", "/b"], "path": "/p" })),
            "/a, /b"
        );
        assert_eq!(summary_of(json!({ "root": "/r", "path": "/p" })), "/p");
        // A project rule of propose_rule has no paths: its id names it.
        assert_eq!(
            summary_of(json!({ "id": "bazel", "name": "Bazel", "paths": [] })),
            "bazel"
        );
        // gui_set_filter has none of the keys: every value that is set.
        assert_eq!(
            summary_of(json!({ "query": "node", "ecosystem": null })),
            "node"
        );
        assert_eq!(summary_of(Value::Null), "");
    }

    #[tokio::test]
    async fn trash_records_history_through_the_app() {
        let dir = temp_dir("history");
        std::fs::create_dir_all(dir.join("web/node_modules/dep")).unwrap();
        std::fs::write(dir.join("web/package.json"), "{}").unwrap();
        let mut config = Config::default();
        config.mcp.allow_trash = true;
        // The scan never runs the real docker or podman.
        config.rules.disabled = vec!["docker-system-prune".into(), "podman".into()];
        let server = Server::new(config, dir.join("config"));

        let scanned = server
            .scan(Parameters(PathArgs {
                path: dir.display().to_string(),
            }))
            .await
            .unwrap();
        let candidate = server.app.list_candidates().unwrap().remove(0).path;
        // A folder gone since the scan fails the identity check, so nothing reaches the Trash.
        std::fs::remove_dir_all(&candidate).unwrap();
        let reply = text(
            call(&server, "trash", json!({ "paths": [candidate.clone()] }))
                .await
                .unwrap(),
        );
        let history = server
            .app
            .history(&dclean_app::HistoryFilter::default())
            .unwrap();
        let recorded = server.app.mcp_calls(1).unwrap().remove(0);
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(scanned.contains(r#""rule_id": "node""#), "{scanned}");
        assert!(reply.contains(r#""ok": false"#), "{reply}");
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].path, candidate);
        assert_eq!(history[0].method, dclean_app::HistoryMethod::Trash);
        let freed: Value = serde_json::from_str(&reply).unwrap();
        assert_eq!(
            (recorded.tool.as_str(), recorded.trashed_bytes),
            ("trash", freed["freed"].as_u64().unwrap())
        );
    }
}
