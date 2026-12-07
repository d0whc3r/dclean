//! MCP stdio server for dclean. An AI client can read scans, propose rules (switched off),
//! drive the desktop app, and move candidates to the Trash when the config allows it.
//! It never deletes permanently and never runs a clean command.
//!
//! Stdout is the MCP channel: nothing in this crate prints to stdout.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use dclean_core::ipc::{self, GuiRequest, GuiResponse};
use dclean_core::{
    Candidate, Config, Method, Rule, RuleFile, Tree, cache_candidates, clean, expand_home,
    format_size, project_candidates, scan,
};
use rmcp::handler::server::{router::tool::ToolRouter, wrapper::Parameters};
use rmcp::{ServerHandler, ServiceExt, tool, tool_handler, tool_router};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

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

/// What the last `scan` and `list_caches` calls found. `trash` accepts only these paths.
#[derive(Default)]
struct State {
    tree: Option<Tree>,
    found: Vec<Candidate>,
    caches: Vec<Candidate>,
}

#[derive(Clone)]
pub struct Server {
    config: Config,
    dir: PathBuf,
    // ponytail: one global lock; scans run outside it, so contention is only on short reads.
    state: Arc<Mutex<State>>,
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

fn lock(state: &Mutex<State>) -> std::sync::MutexGuard<'_, State> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

fn to_json(value: &impl Serialize) -> ToolResult {
    serde_json::to_string_pretty(value).map_err(|e| e.to_string())
}

/// Parses a plain string into a core enum, such as Safety, through its serde names.
fn parse<T: serde::de::DeserializeOwned>(what: &str, value: &str) -> Result<T, String> {
    serde_json::from_value(json!(value)).map_err(|_| format!("unknown {what} {value:?}"))
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| e.to_string())
}

/// Finds the node of `path` in `tree` by walking its components from the root.
fn find_node(tree: &Tree, path: &Path) -> Option<u32> {
    let rest = path.strip_prefix(&tree.root).ok()?;
    rest.components().try_fold(0, |i, part| {
        tree.children(i)
            .find(|&c| *tree.nodes[c as usize].name == *part.as_os_str().to_string_lossy())
    })
}

#[tool_router]
impl Server {
    pub fn new(config: Config, dir: PathBuf) -> Self {
        Self {
            config,
            dir,
            state: Arc::default(),
            tool_router: Self::tool_router(),
        }
    }

    fn rules(&self) -> Result<Vec<Rule>, String> {
        self.config.rules_in(&self.dir).map_err(|e| e.to_string())
    }

    #[tool(
        description = "Scan a folder. Returns its total size, entry count, unreadable count, the 20 biggest children, and the build artifacts that rules mark as cleanable (path, size in bytes, rule_id, safety)."
    )]
    async fn scan(&self, Parameters(args): Parameters<PathArgs>) -> ToolResult {
        let root = expand_home(&args.path)
            .canonicalize()
            .map_err(|e| format!("{}: {e}", args.path))?;
        let rules = self.rules()?;
        let config = self.config.clone();
        let (tree, found) = blocking(move || {
            let tree = scan(&root)?;
            let found = project_candidates(&tree, &rules, &config);
            Ok::<_, std::io::Error>((tree, found))
        })
        .await?
        .map_err(|e| e.to_string())?;

        let mut children: Vec<u32> = tree.children(0).collect();
        children.sort_by_key(|&i| std::cmp::Reverse(tree.nodes[i as usize].size));
        let top: Vec<_> = children
            .into_iter()
            .take(20)
            .map(|i| {
                let n = &tree.nodes[i as usize];
                json!({ "name": n.name, "size": n.size, "is_dir": n.is_dir })
            })
            .collect();
        let cleanable: u64 = found.iter().map(|c| c.size).sum();
        let reply = json!({
            "root": tree.root,
            "total_size": tree.nodes[0].size,
            "total_human": format_size(tree.nodes[0].size),
            "entries": tree.nodes.len(),
            "unreadable": tree.errors,
            "top_children": top,
            "cleanable_size": cleanable,
            "cleanable_human": format_size(cleanable),
            "candidates": found.iter().map(|c| json!({
                "path": c.path, "size": c.size, "rule_id": c.rule_id, "safety": c.safety,
            })).collect::<Vec<_>>(),
        });
        let mut state = lock(&self.state);
        state.tree = Some(tree);
        state.found = found;
        to_json(&reply)
    }

    #[tool(
        description = "List the global tool caches that exist on this machine (path, size in bytes, rule_id, safety), largest first."
    )]
    async fn list_caches(&self) -> ToolResult {
        let rules = self.rules()?;
        let config = self.config.clone();
        let caches = blocking(move || cache_candidates(&rules, &config)).await?;
        let reply: Vec<_> = caches
            .iter()
            .map(|c| json!({ "path": c.path, "size": c.size, "rule_id": c.rule_id, "safety": c.safety }))
            .collect();
        lock(&self.state).caches = caches;
        to_json(&reply)
    }

    #[tool(
        description = "List the enabled cleanup rules: id, name, ecosystem, safety, markers, dirs, paths, clean_cmd, restore."
    )]
    async fn list_rules(&self) -> ToolResult {
        to_json(&self.rules()?)
    }

    #[tool(
        description = "Explain a path: the rule that matches it (from the last scan or the global cache rules), its safety and restore text, its size in the last scan, and whether the config protects or ignores it."
    )]
    async fn explain_path(&self, Parameters(args): Parameters<PathArgs>) -> ToolResult {
        let path = expand_home(&args.path);
        let path = path.canonicalize().unwrap_or(path);
        let rules = self.rules()?;
        let state = lock(&self.state);
        let candidate = state
            .found
            .iter()
            .chain(&state.caches)
            .find(|c| path.starts_with(&c.path));
        let rule = match candidate {
            Some(c) => rules.iter().find(|r| r.id == c.rule_id),
            None => rules
                .iter()
                .find(|r| r.paths.iter().any(|p| path.starts_with(expand_home(p)))),
        };
        let scanned_size = state
            .tree
            .as_ref()
            .and_then(|t| find_node(t, &path).map(|i| t.nodes[i as usize].size));
        to_json(&json!({
            "path": path,
            "rule": rule.map(|r| json!({
                "id": r.id, "name": r.name, "safety": r.safety,
                "restore": r.restore, "clean_cmd": r.clean_cmd,
            })),
            "inside_candidate": candidate.map(|c| &c.path),
            "scanned_size": scanned_size,
            "protected_or_ignored": self.config.is_excluded(&path),
        }))
    }

    #[tool(
        description = "Propose a new cleanup rule. Writes rules.d/proposed-<id>.toml in the dclean config folder with enabled = false, so it has no effect until the user reviews it and sets enabled = true. A project rule needs markers and dirs; a global rule needs paths. Never overwrites a file."
    )]
    async fn propose_rule(&self, Parameters(args): Parameters<RuleArgs>) -> ToolResult {
        let id_ok = !args.id.is_empty()
            && args
                .id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        if !id_ok {
            return Err("id must use only lowercase letters, digits, and dashes".into());
        }
        if (args.markers.is_empty() || args.dirs.is_empty()) && args.paths.is_empty() {
            return Err("give markers and dirs (project rule) or paths (global rule)".into());
        }
        let rule = Rule {
            safety: parse("safety", &args.safety)?,
            id: args.id,
            name: args.name,
            ecosystem: args.ecosystem,
            markers: args.markers,
            dirs: args.dirs,
            paths: args.paths,
            clean_cmd: args.clean_cmd,
            restore: args.restore,
            enabled: false,
            min_age_days: 0,
            min_size: 0,
            command_only: false,
        };
        let rules_dir = self.dir.join("rules.d");
        let file = rules_dir.join(format!("proposed-{}.toml", rule.id));
        let text =
            toml::to_string_pretty(&RuleFile { rule: vec![rule] }).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(&rules_dir)
            .and_then(|()| {
                std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&file)
            })
            .and_then(|mut f| f.write_all(text.as_bytes()))
            .map_err(|e| format!("{}: {e}", file.display()))?;
        Ok(format!(
            "Wrote {}. The rule is off: ask the user to review the file and set enabled = true.",
            file.display()
        ))
    }

    #[tool(
        description = "Move cleanup candidates to the Trash. Each path must be a candidate from the last scan or list_caches result. Works only when the user set [mcp] allow_trash = true. Never deletes permanently. Returns the result for each path and the bytes freed."
    )]
    async fn trash(&self, Parameters(args): Parameters<PathsArgs>) -> ToolResult {
        if !self.config.mcp.allow_trash {
            return Err("moving to the Trash is off. The user can set `allow_trash = true` under [mcp] in config.toml".into());
        }
        let picked: Vec<(String, Option<Candidate>)> = {
            let state = lock(&self.state);
            args.paths
                .into_iter()
                .map(|p| {
                    let path = expand_home(&p);
                    let c = state
                        .found
                        .iter()
                        .chain(&state.caches)
                        .find(|c| c.path == path);
                    (p, c.cloned())
                })
                .collect()
        };
        let results = blocking(move || {
            picked
                .into_iter()
                .map(|(path, c)| match c {
                    None => (
                        path,
                        Err("not a candidate from the last scan or list_caches".to_string()),
                        0,
                    ),
                    Some(c) => match clean(&c, Method::Trash) {
                        Ok(()) => (path, Ok(()), c.size),
                        Err(e) => (path, Err(e.to_string()), 0),
                    },
                })
                .collect::<Vec<_>>()
        })
        .await?;
        let freed: u64 = results.iter().map(|r| r.2).sum();
        {
            let mut state = lock(&self.state);
            let state = &mut *state;
            for (path, ok, _) in &results {
                if ok.is_ok() {
                    let path = expand_home(path);
                    state.found.retain(|c| c.path != path);
                    state.caches.retain(|c| c.path != path);
                }
            }
        }
        to_json(&json!({
            "freed": freed,
            "freed_human": format_size(freed),
            "results": results.iter().map(|(path, r, size)| match r {
                Ok(()) => json!({ "path": path, "ok": true, "size": size }),
                Err(e) => json!({ "path": path, "ok": false, "error": e }),
            }).collect::<Vec<_>>(),
        }))
    }

    async fn gui(&self, req: GuiRequest) -> ToolResult {
        if !self.config.mcp.gui_link {
            return Err("the GUI link is off. The user can set `gui_link = true` under [mcp] in config.toml".into());
        }
        let dir = self.dir.clone();
        match blocking(move || ipc::request(&dir, &req)).await? {
            Ok(GuiResponse::Ok { state }) => to_json(&state),
            Ok(GuiResponse::Error { message }) => Err(message),
            Err(e) => Err(format!(
                "no dclean app serves the GUI link ({e}). Open the dclean desktop app or run `dclean web`"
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
        // The app checks the shape of the filter.
        let filter = serde_json::to_value(&args).map_err(|e| format!("bad filter: {e}"))?;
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

#[tool_handler(
    router = self.tool_router,
    name = "dclean",
    instructions = "dclean finds developer caches and build artifacts. Call scan or list_caches first. Propose rules with propose_rule; they stay off until the user enables them. trash moves only scanned candidates to the Trash, and only when the user allows it."
)]
impl ServerHandler for Server {}

#[cfg(test)]
mod tests {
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
        let rules = server.rules().unwrap();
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
        assert!(still_there);
    }
}
