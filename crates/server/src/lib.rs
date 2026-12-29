//! The HTTP transport of docs/api.md for `dclean web`: `POST /api/<command>`, Server-Sent
//! Events on `GET /api/events`, and the built UI at `/`. It listens on 127.0.0.1 only and
//! needs the session token on every API request.

use std::convert::Infallible;
use std::net::Ipv4Addr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, Request, State};
use axum::http::{StatusCode, Uri, header};
use axum::middleware::{self, Next};
use axum::response::sse::{self, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use dclean_app::ipc::GuiState;
use dclean_app::{
    AnalysisFilter, App, AppError, Event, ExcludeKind, Exclusion, ExclusionChange, HistoryFilter,
    JobRequest, MAX_EXPORT_BYTES,
};
use dclean_core::{Config, McpConfig, Method, Rule};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use tokio::sync::broadcast;
use tokio_stream::{Stream, StreamExt, wrappers::BroadcastStream};

// The code that rust-embed generates calls std canonicalize, in an impl next to the struct.
#[allow(clippy::disallowed_methods)]
mod ui {
    #[derive(rust_embed::RustEmbed)]
    #[folder = "$DCLEAN_UI_DIR"]
    pub(crate) struct Ui;
}
use ui::Ui;

#[derive(Clone)]
struct Shared {
    app: App,
    events: broadcast::Sender<Event>,
    token: Arc<str>,
    port: u16,
}

/// Carries the port and the session token of `dclean web` into the process that a restart after
/// an update starts, as `<port>:<token>`, so the open page keeps working.
const SESSION_ENV: &str = "DCLEAN_WEB_SESSION";

/// The time between the answer of `restart_for_update` and the restart, so the answer reaches the
/// browser before the exec closes the socket.
const RESTART_DELAY: Duration = Duration::from_millis(300);

/// The port and the token of a restart after an update, from [`SESSION_ENV`].
fn resumed_session(value: Option<&str>) -> Option<(u16, String)> {
    let (port, token) = value?.split_once(':')?;
    let token_ok = token.len() == 32 && token.bytes().all(|b| b.is_ascii_hexdigit());
    let port = port.parse().ok().filter(|&p| p != 0)?;
    token_ok.then(|| (port, token.to_owned()))
}

/// Serves dclean on `127.0.0.1:port` (0 lets the OS pick) until the process ends.
/// `on_ready` gets the URL with the session token once the port is bound. After a restart for an
/// update, the server takes the port and the token of the process before it, and does not call
/// `on_ready`: the page is open already.
pub fn run(
    config: Config,
    dir: PathBuf,
    port: u16,
    on_ready: impl FnOnce(&str),
) -> std::io::Result<()> {
    tokio::runtime::Runtime::new()?.block_on(async {
        let resumed = resumed_session(std::env::var(SESSION_ENV).ok().as_deref());
        let port = resumed.as_ref().map_or(port, |(port, _)| *port);
        let listener = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await?;
        let port = listener.local_addr()?.port();
        let token = match &resumed {
            Some((_, token)) => token.clone(),
            None => new_token()?,
        };
        let (events, _) = broadcast::channel(256);
        let sender = events.clone();
        let app = App::new(
            config,
            dir,
            Arc::new(move |event| {
                // No open event stream is not an error.
                let _ = sender.send(event);
            }),
        );
        app.cache_scans_in(dclean_app::scan_cache_dir());
        // ponytail: Ctrl-C ends the process without the drop, so the socket file stays; the next start removes it.
        let _link = app.serve_gui_link().unwrap_or_else(|e| {
            eprintln!(
                "dclean web: the GUI link of the MCP tools is off: {}",
                e.message
            );
            None
        });
        app.start_update();
        if resumed.is_some() {
            println!("dclean web: restarted on port {port}");
        } else {
            on_ready(&format!("http://127.0.0.1:{port}/?token={token}"));
        }
        axum::serve(listener, router(app, events, &token, port)).await
    })
}

/// A random session token of 32 hex digits.
fn new_token() -> std::io::Result<String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|e| std::io::Error::other(e.to_string()))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn router(app: App, events: broadcast::Sender<Event>, token: &str, port: u16) -> Router {
    let shared = Shared {
        app,
        events,
        token: token.into(),
        port,
    };
    let api = Router::new()
        .route("/api/events", get(stream_events))
        // A scan export comes as a JSON string, where escapes can double its size. Only this
        // route takes such a body.
        .route(
            "/api/open_scan_export",
            post(open_scan_export).layer(DefaultBodyLimit::max(2 * MAX_EXPORT_BYTES)),
        )
        .route("/api/restart_for_update", post(restart_for_update))
        .route("/api/{command}", post(call))
        .route_layer(middleware::from_fn_with_state(
            shared.clone(),
            require_token,
        ));
    Router::new()
        .merge(api)
        .fallback(asset)
        .layer(middleware::from_fn_with_state(shared.clone(), require_host))
        .with_state(shared)
}

/// Refuses a Host header other than this server, against DNS rebinding.
async fn require_host(State(s): State<Shared>, req: Request, next: Next) -> Response {
    let host = req
        .headers()
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .unwrap_or_default();
    let port = s.port.to_string();
    let ok = ["127.0.0.1", "localhost"]
        .iter()
        .any(|name| host.strip_prefix(name).and_then(|r| r.strip_prefix(':')) == Some(&port));
    if ok {
        next.run(req).await
    } else {
        failure(StatusCode::FORBIDDEN, "wrong Host header")
    }
}

/// Needs `Authorization: Bearer <token>`, or `?token=<token>` for the event stream.
async fn require_token(State(s): State<Shared>, req: Request, next: Next) -> Response {
    let bearer = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.strip_prefix("Bearer "));
    let query = req
        .uri()
        .query()
        .and_then(|q| q.split('&').find_map(|kv| kv.strip_prefix("token=")));
    if bearer.or(query).is_some_and(|t| same(t, &s.token)) {
        next.run(req).await
    } else {
        failure(StatusCode::UNAUTHORIZED, "missing or wrong session token")
    }
}

/// Compares in constant time, so the answer time does not leak the token.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0, |acc, (x, y)| acc | (x ^ y))
            == 0
}

fn failure(status: StatusCode, message: impl Into<String>) -> Response {
    (status, Json(AppError::new(message))).into_response()
}

async fn stream_events(
    State(s): State<Shared>,
) -> Sse<impl Stream<Item = Result<sse::Event, Infallible>>> {
    // Subscribe before the first snapshot, so no event falls between the two. A (re)connected
    // client gets the current state first, and a lagging client gets it again in place of the
    // events it missed as a `state_updated`, so it never misses the end of a scan.
    // ponytail: `get_state` takes the app's std mutex on the async thread; the lock is brief.
    let snapshot = move |app: &App| Event::StateUpdated(app.get_state());
    let live = BroadcastStream::new(s.events.subscribe());
    let first = tokio_stream::once(snapshot(&s.app));
    let stream = first
        .chain(live.map(move |event| event.unwrap_or_else(|_lagged| snapshot(&s.app))))
        .filter_map(|event| {
            serde_json::to_string(&event)
                .ok()
                .map(|data| Ok(sse::Event::default().data(data)))
        });
    Sse::new(stream).keep_alive(KeepAlive::default())
}

/// The failure of an operation: 400 for bad arguments, 404 for an unknown command, 500 otherwise.
struct Failure(StatusCode, AppError);

impl From<AppError> for Failure {
    fn from(e: AppError) -> Self {
        Self(StatusCode::INTERNAL_SERVER_ERROR, e)
    }
}

async fn call(State(s): State<Shared>, Path(command): Path<String>, body: Bytes) -> Response {
    let args = if body.is_empty() {
        Ok(Value::Object(serde_json::Map::new()))
    } else {
        serde_json::from_slice(&body)
    };
    let args = match args {
        Ok(args) => args,
        Err(e) => return failure(StatusCode::BAD_REQUEST, format!("bad JSON body: {e}")),
    };
    drop(body);
    let app = s.app.clone();
    match tokio::task::spawn_blocking(move || dispatch(&app, &command, args)).await {
        Ok(Ok(value)) => Json(value).into_response(),
        Ok(Err(Failure(status, e))) => (status, Json(e)).into_response(),
        Err(e) => failure(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

/// Restarts into the release that the automatic update installed, with the same port and token,
/// once the answer is sent. 409 when no update waits, and while a scan or a job runs.
async fn restart_for_update(State(s): State<Shared>) -> Response {
    // ponytail: `ready_to_restart` takes the app's std mutex on the async thread; the lock is brief.
    let exe = match s.app.ready_to_restart() {
        Ok(exe) => exe,
        Err(e) => return (StatusCode::CONFLICT, Json(e)).into_response(),
    };
    let session = format!("{}:{}", s.port, s.token);
    tokio::task::spawn_blocking(move || {
        std::thread::sleep(RESTART_DELAY);
        let e = dclean_app::update::restart(&exe, &[(SESSION_ENV, &session)]);
        eprintln!("dclean web: {}", e.message);
    });
    Json(Value::Null).into_response()
}

/// `open_scan_export`, apart from `call`: it parses the text straight from the body, without a
/// `Value`, and drops the body before the open.
async fn open_scan_export(State(s): State<Shared>, body: Bytes) -> Response {
    let args = serde_json::from_slice::<TextArgs>(&body);
    drop(body);
    let text = match args {
        Ok(args) => args.text,
        Err(e) => return failure(StatusCode::BAD_REQUEST, format!("bad arguments: {e}")),
    };
    let app = s.app.clone();
    match tokio::task::spawn_blocking(move || app.open_scan_export(&text)).await {
        Ok(Ok(state)) => Json(state).into_response(),
        Ok(Err(e)) => (StatusCode::INTERNAL_SERVER_ERROR, Json(e)).into_response(),
        Err(e) => failure(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

#[derive(Deserialize)]
struct DiskArgs {
    #[serde(default)]
    path: Option<String>,
}

#[derive(Deserialize)]
struct RuleArgs {
    rule: Rule,
}

#[derive(Deserialize)]
struct RuleIdArgs {
    id: String,
}

#[derive(Deserialize)]
struct ExportArgs {
    ids: Vec<String>,
}

#[derive(Deserialize)]
struct TextArgs {
    text: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ImportArgs {
    text: String,
    only_valid: bool,
}

#[derive(Deserialize)]
struct TrashArgs {
    #[serde(default)]
    refresh: bool,
}

#[derive(Deserialize)]
struct RootArgs {
    root: Option<String>,
}

#[derive(Deserialize)]
struct NodeArgs {
    node: u32,
}

#[derive(Deserialize)]
struct CleanArgs {
    paths: Vec<String>,
    method: Method,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CleanWorktreesArgs {
    paths: Vec<String>,
    delete_branch: bool,
}

#[derive(Deserialize)]
struct UiStateArgs {
    state: GuiState,
}

#[derive(Deserialize)]
struct PathsArgs {
    paths: Vec<String>,
}

#[derive(Deserialize)]
struct PathArgs {
    path: String,
}

#[derive(Deserialize)]
struct FolderArgs {
    path: Option<String>,
}

#[derive(Deserialize)]
struct ExcludeArgs {
    paths: Vec<String>,
    kind: ExcludeKind,
}

#[derive(Deserialize)]
struct EditExclusionArgs {
    from: Option<Exclusion>,
    to: Option<Exclusion>,
    epoch: u64,
}

#[derive(Deserialize)]
struct UndoExclusionsArgs {
    change: ExclusionChange,
}

#[derive(Deserialize)]
struct HistoryArgs {
    #[serde(default)]
    filter: Option<HistoryFilter>,
}

#[derive(Deserialize)]
struct AnalysisArgs {
    #[serde(default)]
    filter: Option<AnalysisFilter>,
}

#[derive(Deserialize)]
struct McpClientArgs {
    client: String,
}

#[derive(Deserialize)]
struct McpWriteArgs {
    client: String,
    diff: String,
}

#[derive(Deserialize)]
struct McpArgs {
    mcp: McpConfig,
}

#[derive(Deserialize)]
struct LimitArgs {
    limit: u32,
}

#[derive(Deserialize)]
struct RuleEnabledArgs {
    id: String,
    enabled: bool,
}

#[derive(Deserialize)]
struct ItemArgs {
    path: String,
    table: String,
    rows: Vec<Vec<String>>,
}

#[derive(Deserialize)]
struct ItemTableArgs {
    path: String,
    table: String,
}

#[derive(Deserialize)]
struct JobsArgs {
    items: Vec<JobRequest>,
}

#[derive(Deserialize)]
struct AppIdArgs {
    id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DuplicatesArgs {
    #[serde(default)]
    roots: Vec<String>,
    #[serde(default)]
    references: Vec<String>,
    min_size: Option<u64>,
}

#[derive(Deserialize)]
struct JobIdArgs {
    id: u32,
}

fn args<T: DeserializeOwned>(value: Value) -> Result<T, Failure> {
    serde_json::from_value(value).map_err(|e| {
        Failure(
            StatusCode::BAD_REQUEST,
            AppError::new(format!("bad arguments: {e}")),
        )
    })
}

fn reply(value: impl serde::Serialize) -> Result<Value, Failure> {
    Ok(serde_json::to_value(value).map_err(AppError::from)?)
}

/// Runs one operation of docs/api.md by its command name.
fn dispatch(app: &App, command: &str, value: Value) -> Result<Value, Failure> {
    match command {
        "get_state" => reply(app.get_state()),
        "update_status" => reply(app.update_ready()),
        "start_scan" => reply(app.start_scan(args::<RootArgs>(value)?.root)?),
        "cancel_scan" => {
            app.cancel_scan();
            reply(())
        }
        "list_children" => reply(app.list_children(args::<NodeArgs>(value)?.node)?),
        "list_folder" => reply(app.list_folder(&args::<PathArgs>(value)?.path)?),
        "node_path" => reply(app.node_path(args::<NodeArgs>(value)?.node)?),
        "entry_at" => reply(app.entry_at(&args::<PathArgs>(value)?.path)?),
        "reveal_path" => reply(app.reveal_path(&args::<PathArgs>(value)?.path)?),
        "list_candidates" => reply(app.list_candidates()?),
        "list_caches" => reply(app.list_caches()?),
        "refresh_caches" => reply(app.refresh_caches()?),
        "measure_selection" => reply(app.measure_selection(&args::<PathsArgs>(value)?.paths)?),
        "export_selection" => reply(app.export_selection(&args::<PathsArgs>(value)?.paths)?),
        "list_rules" => reply(app.list_rules()?),
        "clean" => {
            let a: CleanArgs = args(value)?;
            reply(app.clean(&a.paths, a.method))
        }
        "run_clean_command" => reply(app.run_clean_command(&args::<PathArgs>(value)?.path)?),
        "list_worktrees" => reply(app.list_worktrees()),
        "list_stale_experiments" => reply(app.list_stale_experiments()),
        "check_worktree_prs" => reply(app.check_worktree_prs()?),
        "clean_worktrees" => {
            let a: CleanWorktreesArgs = args(value)?;
            reply(app.clean_worktrees(&a.paths, a.delete_branch))
        }
        "start_jobs" => reply(app.start_jobs(args::<JobsArgs>(value)?.items)),
        "list_items" => reply(app.list_items(&args::<PathArgs>(value)?.path)?),
        "git_state" => reply(app.git_state(&args::<PathArgs>(value)?.path)?),
        "remove_items" => {
            let a: ItemArgs = args(value)?;
            reply(app.remove_items(&a.path, &a.table, a.rows))
        }
        "remove_all_items" => {
            let a: ItemTableArgs = args(value)?;
            reply(app.remove_all_items(&a.path, &a.table))
        }
        "list_jobs" => reply(app.list_jobs()),
        "cancel_job" => reply(app.cancel_job(args::<JobIdArgs>(value)?.id)?),
        "list_apps" => reply(app.list_apps()),
        "start_apps" => reply(app.start_apps()?),
        "plan_uninstall" => reply(app.plan_uninstall(&args::<AppIdArgs>(value)?.id)?),
        "orphan_leftovers" => reply(app.orphan_leftovers()),
        "find_duplicates" => {
            let a: DuplicatesArgs = args(value)?;
            reply(app.start_duplicates(a.roots, a.references, a.min_size)?)
        }
        "resume_duplicates" => {
            let a: DuplicatesArgs = args(value)?;
            reply(app.resume_duplicates(a.roots, a.references, a.min_size)?)
        }
        "pause_duplicates" => reply(app.pause_duplicates()?),
        "cancel_duplicates" => reply(app.cancel_duplicates()?),
        "paused_duplicates" => reply(app.paused_duplicates()?),
        "exclude_paths" => {
            let a: ExcludeArgs = args(value)?;
            reply(app.exclude_paths(&a.paths, a.kind)?)
        }
        "list_exclusions" => reply(app.list_exclusions()),
        "edit_exclusion" => {
            let a: EditExclusionArgs = args(value)?;
            reply(app.edit_exclusion(a.from.as_ref(), a.to.as_ref(), a.epoch)?)
        }
        "undo_exclusions" => {
            reply(app.undo_exclusions(&args::<UndoExclusionsArgs>(value)?.change)?)
        }
        "set_rule_enabled" => {
            let a: RuleEnabledArgs = args(value)?;
            reply(app.set_rule_enabled(&a.id, a.enabled)?)
        }
        "save_rule" => reply(app.save_rule(&args::<RuleArgs>(value)?.rule)?),
        "delete_rule" => reply(app.delete_rule(&args::<RuleIdArgs>(value)?.id)?),
        "open_rule_docs" => reply(app.open_rule_docs(&args::<RuleIdArgs>(value)?.id)?),
        "rule_details" => reply(app.rule_details(&args::<RuleIdArgs>(value)?.id)?),
        "approve_rule" => reply(app.approve_rule(&args::<RuleIdArgs>(value)?.id)?),
        "test_rule" => reply(app.test_rule(&args::<RuleArgs>(value)?.rule)?),
        // The browser downloads the text: the HTTP route never writes a file.
        "export_rules" => reply(app.export_rules(&args::<ExportArgs>(value)?.ids, None)?),
        // The browser downloads the text: the HTTP route never writes a file.
        "export_scan" => reply(app.export_scan(None)?),
        "rule_draft_from" => reply(app.rule_draft_from(&args::<PathArgs>(value)?.path)?),
        "preview_rule_import" => reply(app.preview_rule_import(&args::<TextArgs>(value)?.text)?),
        "import_rules" => {
            let a: ImportArgs = args(value)?;
            reply(app.import_rules(&a.text, a.only_valid)?)
        }
        "get_config" => reply(app.get_config()),
        "disk_usage" => reply(app.disk_usage(args::<DiskArgs>(value)?.path.as_deref())?),
        "trash_status" => reply(app.trash_status(args::<TrashArgs>(value)?.refresh)),
        "history" => reply(app.history(&args::<HistoryArgs>(value)?.filter.unwrap_or_default())?),
        "analysis" => {
            reply(app.analysis(&args::<AnalysisArgs>(value)?.filter.unwrap_or_default())?)
        }
        "scan_diff" => reply(app.scan_diff(args::<RootArgs>(value)?.root.as_deref())?),
        "check_alerts" => reply(app.check_alerts(args::<RootArgs>(value)?.root.as_deref())?),
        "mcp_status" => reply(app.mcp_status()),
        "set_mcp_config" => reply(app.set_mcp_config(args::<McpArgs>(value)?.mcp)?),
        "mcp_clients" => reply(dclean_app::mcp_clients()),
        "plan_mcp_client_write" => reply(dclean_app::plan_mcp_client_write(
            &args::<McpClientArgs>(value)?.client,
        )?),
        "write_mcp_client" => {
            let a: McpWriteArgs = args(value)?;
            reply(dclean_app::write_mcp_client(&a.client, &a.diff)?)
        }
        "mcp_stats" => reply(app.mcp_stats()?),
        "mcp_calls" => reply(app.mcp_calls(args::<LimitArgs>(value)?.limit)?),
        "list_folders" => reply(dclean_app::list_folders(
            args::<FolderArgs>(value)?.path.as_deref(),
        )?),
        "list_volumes" => reply(dclean_app::list_volumes()?),
        "scan_roots" => reply(app.scan_roots()),
        "add_scan_root" => reply(app.add_scan_root(&args::<PathArgs>(value)?.path)?),
        "remove_scan_root" => reply(app.remove_scan_root(&args::<PathArgs>(value)?.path)?),
        "set_default_scan_root" => {
            reply(app.set_default_scan_root(&args::<PathArgs>(value)?.path)?)
        }
        "report_ui_state" => {
            app.report_ui_state(args::<UiStateArgs>(value)?.state);
            reply(())
        }
        _ => Err(Failure(
            StatusCode::NOT_FOUND,
            AppError::new(format!("unknown command {command}")),
        )),
    }
}

/// Serves a file of the built UI, and `index.html` for any other path.
async fn asset(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let file = Ui::get(path)
        .filter(|_| !path.is_empty())
        .or_else(|| Ui::get("index.html"));
    match file {
        Some(file) => (
            [(header::CONTENT_TYPE, file.metadata.mimetype().to_owned())],
            file.data,
        )
            .into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use tower::ServiceExt;

    const TOKEN: &str = "t0ken";

    fn test_router() -> Router {
        let dir = std::env::temp_dir().join(format!("dclean-server-{}", std::process::id()));
        let (events, _) = broadcast::channel(4);
        let app = App::new(Config::default(), dir, Arc::new(|_| {}));
        router(app, events, TOKEN, 4321)
    }

    fn post(command: &str, host: &str, token: Option<&str>, body: &str) -> Request {
        let mut req = Request::post(format!("/api/{command}")).header(header::HOST, host);
        if let Some(t) = token {
            req = req.header(header::AUTHORIZATION, format!("Bearer {t}"));
        }
        req.body(Body::from(body.to_owned())).unwrap()
    }

    async fn status(req: Request) -> StatusCode {
        test_router().oneshot(req).await.unwrap().status()
    }

    #[tokio::test]
    async fn a_request_without_the_token_gets_401() {
        assert_eq!(
            status(post("get_state", "127.0.0.1:4321", None, "")).await,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            status(post("get_state", "127.0.0.1:4321", Some("wrong"), "")).await,
            StatusCode::UNAUTHORIZED
        );
    }

    #[tokio::test]
    async fn a_foreign_host_is_refused() {
        assert_eq!(
            status(post("get_state", "evil.example:4321", Some(TOKEN), "")).await,
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            status(post("get_state", "localhost:9999", Some(TOKEN), "")).await,
            StatusCode::FORBIDDEN
        );
    }

    #[tokio::test]
    async fn a_host_that_only_looks_like_this_server_is_refused() {
        for host in [
            "127.0.0.1",
            "127.0.0.1:43210",
            "127.0.0.1:4321.evil.example",
            "127.0.0.1.evil.example:4321",
            "[::1]:4321",
            "",
        ] {
            assert_eq!(
                status(post("get_state", host, Some(TOKEN), "")).await,
                StatusCode::FORBIDDEN,
                "{host:?}"
            );
        }
        let no_host = Request::post("/api/get_state")
            .header(header::AUTHORIZATION, format!("Bearer {TOKEN}"))
            .body(Body::empty())
            .unwrap();
        assert_eq!(status(no_host).await, StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn update_restart_without_a_ready_update_gets_409() {
        assert_eq!(
            status(post(
                "restart_for_update",
                "localhost:4321",
                Some(TOKEN),
                ""
            ))
            .await,
            StatusCode::CONFLICT
        );
        assert_eq!(
            status(post("restart_for_update", "localhost:4321", None, "")).await,
            StatusCode::UNAUTHORIZED
        );
        let res = test_router()
            .oneshot(post("update_status", "localhost:4321", Some(TOKEN), ""))
            .await
            .unwrap();
        let body = axum::body::to_bytes(res.into_body(), 1 << 10)
            .await
            .unwrap();
        assert_eq!(&body[..], b"null");
    }

    #[test]
    fn update_session_takes_only_a_port_and_a_session_token() {
        let token = "0123456789abcdef0123456789abcdef";
        assert_eq!(
            resumed_session(Some(&format!("4321:{token}"))),
            Some((4321, token.to_owned()))
        );
        assert_eq!(resumed_session(None), None);
        assert_eq!(resumed_session(Some(&format!("0:{token}"))), None);
        assert_eq!(resumed_session(Some("4321:short")), None);
        assert_eq!(resumed_session(Some(token)), None);
    }

    #[tokio::test]
    async fn get_state_round_trips_and_bad_args_get_400() {
        let res = test_router()
            .oneshot(post("get_state", "localhost:4321", Some(TOKEN), ""))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let body = axum::body::to_bytes(res.into_body(), 1 << 20)
            .await
            .unwrap();
        let state: dclean_app::AppState = serde_json::from_slice(&body).unwrap();
        assert!(!state.scanning);

        assert_eq!(
            status(post(
                "node_path",
                "localhost:4321",
                Some(TOKEN),
                r#"{"node":"x"}"#
            ))
            .await,
            StatusCode::BAD_REQUEST
        );
    }

    #[test]
    fn import_rules_with_only_valid_saves_the_valid_rules() {
        let dir = std::env::temp_dir().join(format!("dclean-server-import-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let app = App::new(Config::default(), dir.clone(), Arc::new(|_| {}));
        let rule = |id: &str, place: &str| {
            format!(
                "[[rule]]\nid = \"{id}\"\nname = \"{id}\"\nsafety = \"safe\"\n{place}\nrestore = \"x\"\n"
            )
        };
        let text = rule("myzig", "markers = [\"build.zig\"]\ndirs = [\"zig-out\"]")
            + &rule("myhome", "paths = [\"~\"]");
        let args = serde_json::json!({ "text": text, "onlyValid": true });
        let saved = dispatch(&app, "import_rules", args).ok().unwrap();
        assert_eq!(saved, serde_json::json!(["myzig"]));
        assert!(dir.join("rules.d/myzig.toml").is_file());
        assert!(!dir.join("rules.d/myhome.toml").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn list_folder_reads_a_folder_from_disk() {
        let dir = std::env::temp_dir().join(format!("dclean-server-folder-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("cache/sub")).unwrap();
        let app = App::new(Config::default(), dir.join("config"), Arc::new(|_| {}));
        let path = dir.join("cache").display().to_string();
        let listed = dispatch(&app, "list_folder", serde_json::json!({ "path": path }))
            .ok()
            .unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(listed[0]["name"], "sub");
        assert_eq!(listed[0]["is_dir"], true);
    }

    #[tokio::test]
    async fn analysis_accepts_no_filter_and_a_filter() {
        for (body, code) in [
            ("", StatusCode::OK),
            (
                r#"{"filter":{"ecosystem":"Rust","since":0,"ok":false}}"#,
                StatusCode::OK,
            ),
            (r#"{"filter":{"method":"burn"}}"#, StatusCode::BAD_REQUEST),
        ] {
            assert_eq!(
                status(post("analysis", "localhost:4321", Some(TOKEN), body)).await,
                code,
                "{body}"
            );
        }
    }

    #[tokio::test]
    async fn reveal_path_refuses_a_path_that_is_not_a_scan_result() {
        for (body, code) in [
            (
                r#"{"path":"/no/such/dclean/reveal"}"#,
                StatusCode::INTERNAL_SERVER_ERROR,
            ),
            ("", StatusCode::BAD_REQUEST),
        ] {
            assert_eq!(
                status(post("reveal_path", "localhost:4321", Some(TOKEN), body)).await,
                code,
                "{body}"
            );
        }
    }

    #[tokio::test]
    async fn open_rule_docs_refuses_a_rule_without_docs_url() {
        for (body, code) in [
            (r#"{"id":"node"}"#, StatusCode::INTERNAL_SERVER_ERROR),
            (
                r#"{"id":"no-such-rule"}"#,
                StatusCode::INTERNAL_SERVER_ERROR,
            ),
            ("", StatusCode::BAD_REQUEST),
        ] {
            assert_eq!(
                status(post("open_rule_docs", "localhost:4321", Some(TOKEN), body)).await,
                code,
                "{body}"
            );
        }
    }

    #[tokio::test]
    async fn scan_diff_accepts_no_root_and_refuses_a_missing_root() {
        for (body, code) in [
            ("", StatusCode::OK),
            (r#"{"root":null}"#, StatusCode::OK),
            (
                r#"{"root":"/no/such/dclean/diff/root"}"#,
                StatusCode::INTERNAL_SERVER_ERROR,
            ),
        ] {
            assert_eq!(
                status(post("scan_diff", "localhost:4321", Some(TOKEN), body)).await,
                code,
                "{body}"
            );
        }
    }

    #[tokio::test]
    async fn check_alerts_accepts_no_root_and_refuses_a_missing_root() {
        for (body, code) in [
            ("", StatusCode::OK),
            (r#"{"root":null}"#, StatusCode::OK),
            (
                r#"{"root":"/no/such/dclean/alerts/root"}"#,
                StatusCode::INTERNAL_SERVER_ERROR,
            ),
        ] {
            assert_eq!(
                status(post("check_alerts", "localhost:4321", Some(TOKEN), body)).await,
                code,
                "{body}"
            );
        }
    }

    #[tokio::test]
    async fn history_accepts_no_filter_and_a_filter() {
        for body in [
            "",
            r#"{"filter":null}"#,
            r#"{"filter":{"method":"trash","limit":5}}"#,
        ] {
            assert_eq!(
                status(post("history", "localhost:4321", Some(TOKEN), body)).await,
                StatusCode::OK,
                "{body}"
            );
        }
        assert_eq!(
            status(post(
                "history",
                "localhost:4321",
                Some(TOKEN),
                r#"{"filter":{"method":"burn"}}"#
            ))
            .await,
            StatusCode::BAD_REQUEST
        );
    }

    #[tokio::test]
    async fn lagged_client_gets_snapshot() {
        let dir = std::env::temp_dir().join(format!("dclean-server-{}", std::process::id()));
        let (events, _) = broadcast::channel(4);
        let app = App::new(Config::default(), dir, Arc::new(|_| {}));
        let req = Request::get(format!("/api/events?token={TOKEN}"))
            .header(header::HOST, "127.0.0.1:4321")
            .body(Body::empty())
            .unwrap();
        let res = router(app, events.clone(), TOKEN, 4321)
            .oneshot(req)
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        // Overflow the buffer of 4 before the client reads anything.
        for entries in 0..10 {
            let progress = dclean_app::ScanProgress {
                phase: dclean_app::ScanPhase::Tree,
                elapsed_ms: 0,
                entries_per_sec: 0,
                entries,
                bytes: 0,
                current: String::new(),
                unreadable: 0,
                candidates: 0,
                cleanable_bytes: 0,
                done: 0,
                total: 0,
            };
            events.send(Event::ScanProgress(progress)).unwrap();
        }
        let mut body = res.into_body().into_data_stream();
        let mut next = async || {
            let frame = body.next().await.unwrap().unwrap();
            let text = String::from_utf8(frame.to_vec()).unwrap();
            let json = text.trim().strip_prefix("data: ").unwrap().to_owned();
            serde_json::from_str::<Event>(&json).unwrap()
        };
        // The snapshot on connect, then the snapshot for the lag, then the events still buffered.
        assert!(matches!(next().await, Event::StateUpdated(s) if !s.scanning));
        assert!(matches!(next().await, Event::StateUpdated(s) if !s.scanning));
        assert!(matches!(next().await, Event::ScanProgress(p) if p.entries == 6));
    }

    #[tokio::test]
    async fn the_ui_is_served_without_a_token() {
        let req = Request::get("/")
            .header(header::HOST, "127.0.0.1:4321")
            .body(Body::empty())
            .unwrap();
        let res = test_router().oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        assert!(
            res.headers()[header::CONTENT_TYPE]
                .to_str()
                .unwrap()
                .starts_with("text/html")
        );
    }

    #[tokio::test]
    async fn scan_export_import_takes_a_large_body_only_on_its_own_route() {
        let text = format!("{{not json{}", " ".repeat(3 << 20));
        let body = serde_json::json!({ "text": text }).to_string();
        let res = test_router()
            .oneshot(post(
                "open_scan_export",
                "localhost:4321",
                Some(TOKEN),
                &body,
            ))
            .await
            .unwrap();
        let code = res.status();
        let reply = axum::body::to_bytes(res.into_body(), 1 << 20)
            .await
            .unwrap();
        let reply = String::from_utf8_lossy(&reply);
        assert_ne!(code, StatusCode::PAYLOAD_TOO_LARGE);
        assert!(reply.contains("not a dclean scan export"), "{reply}");

        let other = serde_json::json!({ "text": " ".repeat(3 << 20) }).to_string();
        assert_eq!(
            status(post(
                "preview_rule_import",
                "localhost:4321",
                Some(TOKEN),
                &other
            ))
            .await,
            StatusCode::PAYLOAD_TOO_LARGE
        );
        assert_eq!(
            status(post("open_scan_export", "localhost:4321", None, &body)).await,
            StatusCode::UNAUTHORIZED
        );
    }
}
