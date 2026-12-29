//! The Tauri shell of dclean: one command per operation of docs/api.md, each a thin wrapper
//! over `dclean-app`, and the app events as Tauri events.

use std::ffi::OsString;
use std::sync::Arc;

use dclean_app::ipc::GuiState;
use dclean_app::{
    AlertCheck, Analysis, AnalysisFilter, App, AppError, AppState, Candidate, CleanResult,
    CommandOutput, ConfigView, DiskUsage, DuplicateSearch, Emit, Event, ExcludeKind, Exclusion,
    ExclusionChange, ExclusionList, FolderEntry, FolderList, GuiLink, HistoryEntry, HistoryFilter,
    InstalledApp, ItemList, Job, JobRequest, McpCall, McpClient, McpStats, McpStatus, McpWritePlan,
    OrphanReport, PathCrumb, PausedDuplicates, Plan, RuleDetails, RuleImportCheck, RuleTest,
    RuleView, ScanDiff, ScanRoot, SelectionExport, SelectionSize, StaleExperiment, TreeEntry,
    Volume,
};
use dclean_core::{GitReport, McpConfig, Method, Rule, TrashStatus, Worktree};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{Manager, State};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
use tauri_specta::Event as _;

#[cfg(any(debug_assertions, test))]
const BINDINGS_PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../packages/api/src/bindings.ts"
);

/// Every app event, as the tagged JSON of [`Event`].
#[derive(Clone, Serialize, Deserialize, Type, tauri_specta::Event)]
#[tauri_specta(event_name = "app_event")]
pub struct AppEvent(Event);

/// Runs a blocking operation of the app off the async runtime.
async fn blocking<T: Send + 'static>(
    app: &App,
    f: impl FnOnce(&App) -> Result<T, AppError> + Send + 'static,
) -> Result<T, AppError> {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || f(&app)).await?
}

#[tauri::command]
async fn get_state(app: State<'_, App>) -> Result<AppState, AppError> {
    blocking(&app, |a| Ok(a.get_state())).await
}

#[tauri::command]
async fn start_scan(app: State<'_, App>, root: Option<String>) -> Result<(), AppError> {
    blocking(&app, move |a| a.start_scan(root)).await
}

#[tauri::command]
async fn cancel_scan(app: State<'_, App>) -> Result<(), AppError> {
    blocking(&app, |a| {
        a.cancel_scan();
        Ok(())
    })
    .await
}

#[tauri::command]
async fn list_children(app: State<'_, App>, node: u32) -> Result<Vec<TreeEntry>, AppError> {
    blocking(&app, move |a| a.list_children(node)).await
}

#[tauri::command]
async fn list_folder(app: State<'_, App>, path: String) -> Result<Vec<FolderEntry>, AppError> {
    blocking(&app, move |a| a.list_folder(&path)).await
}

#[tauri::command]
async fn node_path(app: State<'_, App>, node: u32) -> Result<Vec<PathCrumb>, AppError> {
    blocking(&app, move |a| a.node_path(node)).await
}

#[tauri::command]
async fn reveal_path(app: State<'_, App>, path: String) -> Result<(), AppError> {
    blocking(&app, move |a| a.reveal_path(&path)).await
}

#[tauri::command]
async fn open_rule_docs(app: State<'_, App>, id: String) -> Result<(), AppError> {
    blocking(&app, move |a| a.open_rule_docs(&id)).await
}

#[tauri::command]
async fn rule_details(app: State<'_, App>, id: String) -> Result<RuleDetails, AppError> {
    blocking(&app, move |a| a.rule_details(&id)).await
}

#[tauri::command]
async fn entry_at(app: State<'_, App>, path: String) -> Result<TreeEntry, AppError> {
    blocking(&app, move |a| a.entry_at(&path)).await
}

#[tauri::command]
async fn list_candidates(app: State<'_, App>) -> Result<Vec<Candidate>, AppError> {
    blocking(&app, App::list_candidates).await
}

#[tauri::command]
async fn list_caches(app: State<'_, App>) -> Result<Vec<Candidate>, AppError> {
    blocking(&app, App::list_caches).await
}

#[tauri::command]
async fn refresh_caches(app: State<'_, App>) -> Result<Vec<Candidate>, AppError> {
    blocking(&app, App::refresh_caches).await
}

#[tauri::command]
async fn measure_selection(
    app: State<'_, App>,
    paths: Vec<String>,
) -> Result<SelectionSize, AppError> {
    blocking(&app, move |a| a.measure_selection(&paths)).await
}

#[tauri::command]
async fn export_selection(
    app: State<'_, App>,
    paths: Vec<String>,
) -> Result<SelectionExport, AppError> {
    blocking(&app, move |a| a.export_selection(&paths)).await
}

#[tauri::command]
async fn list_rules(app: State<'_, App>) -> Result<Vec<RuleView>, AppError> {
    blocking(&app, App::list_rules).await
}

#[tauri::command]
async fn clean(
    app: State<'_, App>,
    paths: Vec<String>,
    method: Method,
) -> Result<Vec<CleanResult>, AppError> {
    blocking(&app, move |a| Ok(a.clean(&paths, method))).await
}

#[tauri::command]
async fn run_clean_command(app: State<'_, App>, path: String) -> Result<CommandOutput, AppError> {
    blocking(&app, move |a| a.run_clean_command(&path)).await
}

#[tauri::command]
async fn list_stale_experiments(app: State<'_, App>) -> Result<Vec<StaleExperiment>, AppError> {
    blocking(&app, |a| Ok(a.list_stale_experiments())).await
}

#[tauri::command]
async fn list_worktrees(app: State<'_, App>) -> Result<Vec<Worktree>, AppError> {
    blocking(&app, |a| Ok(a.list_worktrees())).await
}

#[tauri::command]
async fn check_worktree_prs(app: State<'_, App>) -> Result<Vec<Worktree>, AppError> {
    blocking(&app, App::check_worktree_prs).await
}

#[tauri::command]
async fn clean_worktrees(
    app: State<'_, App>,
    paths: Vec<String>,
    delete_branch: bool,
) -> Result<Vec<CleanResult>, AppError> {
    blocking(&app, move |a| Ok(a.clean_worktrees(&paths, delete_branch))).await
}

#[tauri::command]
async fn git_state(app: State<'_, App>, path: String) -> Result<Option<GitReport>, AppError> {
    blocking(&app, move |a| a.git_state(&path)).await
}

#[tauri::command]
async fn list_items(app: State<'_, App>, path: String) -> Result<Vec<ItemList>, AppError> {
    blocking(&app, move |a| a.list_items(&path)).await
}

#[tauri::command]
async fn remove_items(
    app: State<'_, App>,
    path: String,
    table: String,
    rows: Vec<Vec<String>>,
) -> Result<Vec<Job>, AppError> {
    blocking(&app, move |a| Ok(a.remove_items(&path, &table, rows))).await
}

#[tauri::command]
async fn remove_all_items(
    app: State<'_, App>,
    path: String,
    table: String,
) -> Result<Job, AppError> {
    blocking(&app, move |a| Ok(a.remove_all_items(&path, &table))).await
}

#[tauri::command]
async fn start_jobs(app: State<'_, App>, items: Vec<JobRequest>) -> Result<Vec<Job>, AppError> {
    blocking(&app, move |a| Ok(a.start_jobs(items))).await
}

#[tauri::command]
async fn list_jobs(app: State<'_, App>) -> Result<Vec<Job>, AppError> {
    blocking(&app, |a| Ok(a.list_jobs())).await
}

#[tauri::command]
async fn cancel_job(app: State<'_, App>, id: u32) -> Result<(), AppError> {
    blocking(&app, move |a| a.cancel_job(id)).await
}

#[tauri::command]
async fn list_apps(app: State<'_, App>) -> Result<Vec<InstalledApp>, AppError> {
    blocking(&app, |a| Ok(a.list_apps())).await
}

#[tauri::command]
async fn start_apps(app: State<'_, App>) -> Result<(), AppError> {
    blocking(&app, App::start_apps).await
}

#[tauri::command]
async fn orphan_leftovers(app: State<'_, App>) -> Result<OrphanReport, AppError> {
    blocking(&app, |a| Ok(a.orphan_leftovers())).await
}

#[tauri::command]
async fn find_duplicates(
    app: State<'_, App>,
    roots: Vec<String>,
    references: Vec<String>,
    min_size: Option<u64>,
) -> Result<DuplicateSearch, AppError> {
    blocking(&app, move |a| {
        a.start_duplicates(roots, references, min_size)
    })
    .await
}

#[tauri::command]
async fn resume_duplicates(
    app: State<'_, App>,
    roots: Vec<String>,
    references: Vec<String>,
    min_size: Option<u64>,
) -> Result<DuplicateSearch, AppError> {
    blocking(&app, move |a| {
        a.resume_duplicates(roots, references, min_size)
    })
    .await
}

#[tauri::command]
async fn pause_duplicates(app: State<'_, App>) -> Result<(), AppError> {
    blocking(&app, App::pause_duplicates).await
}

#[tauri::command]
async fn cancel_duplicates(app: State<'_, App>) -> Result<(), AppError> {
    blocking(&app, App::cancel_duplicates).await
}

#[tauri::command]
async fn paused_duplicates(app: State<'_, App>) -> Result<Option<PausedDuplicates>, AppError> {
    blocking(&app, App::paused_duplicates).await
}

#[tauri::command]
async fn plan_uninstall(app: State<'_, App>, id: String) -> Result<Plan, AppError> {
    blocking(&app, move |a| a.plan_uninstall(&id)).await
}

#[tauri::command]
async fn exclude_paths(
    app: State<'_, App>,
    paths: Vec<String>,
    kind: ExcludeKind,
) -> Result<ExclusionChange, AppError> {
    blocking(&app, move |a| a.exclude_paths(&paths, kind)).await
}

#[tauri::command]
async fn list_exclusions(app: State<'_, App>) -> Result<ExclusionList, AppError> {
    blocking(&app, |a| Ok(a.list_exclusions())).await
}

#[tauri::command]
async fn edit_exclusion(
    app: State<'_, App>,
    from: Option<Exclusion>,
    to: Option<Exclusion>,
    epoch: u64,
) -> Result<ExclusionChange, AppError> {
    blocking(&app, move |a| {
        a.edit_exclusion(from.as_ref(), to.as_ref(), epoch)
    })
    .await
}

#[tauri::command]
async fn undo_exclusions(app: State<'_, App>, change: ExclusionChange) -> Result<(), AppError> {
    blocking(&app, move |a| a.undo_exclusions(&change)).await
}

#[tauri::command]
async fn set_rule_enabled(app: State<'_, App>, id: String, enabled: bool) -> Result<(), AppError> {
    blocking(&app, move |a| a.set_rule_enabled(&id, enabled)).await
}

#[tauri::command]
async fn save_rule(app: State<'_, App>, rule: Rule) -> Result<(), AppError> {
    blocking(&app, move |a| a.save_rule(&rule)).await
}

#[tauri::command]
async fn delete_rule(app: State<'_, App>, id: String) -> Result<(), AppError> {
    blocking(&app, move |a| a.delete_rule(&id)).await
}

#[tauri::command]
async fn approve_rule(app: State<'_, App>, id: String) -> Result<(), AppError> {
    blocking(&app, move |a| a.approve_rule(&id)).await
}

#[tauri::command]
async fn test_rule(app: State<'_, App>, rule: Rule) -> Result<RuleTest, AppError> {
    blocking(&app, move |a| a.test_rule(&rule)).await
}

#[tauri::command]
async fn export_rules(
    app: State<'_, App>,
    ids: Vec<String>,
    path: Option<String>,
) -> Result<String, AppError> {
    blocking(&app, move |a| a.export_rules(&ids, path.as_deref())).await
}

#[tauri::command]
async fn export_scan(
    app: State<'_, App>,
    path: Option<String>,
) -> Result<Option<String>, AppError> {
    blocking(&app, move |a| a.export_scan(path.as_deref())).await
}

#[tauri::command]
async fn open_scan_export(app: State<'_, App>, text: String) -> Result<AppState, AppError> {
    blocking(&app, move |a| a.open_scan_export(&text)).await
}

#[tauri::command]
async fn rule_draft_from(app: State<'_, App>, path: String) -> Result<Rule, AppError> {
    blocking(&app, move |a| a.rule_draft_from(&path)).await
}

#[tauri::command]
async fn preview_rule_import(
    app: State<'_, App>,
    text: String,
) -> Result<Vec<RuleImportCheck>, AppError> {
    blocking(&app, move |a| a.preview_rule_import(&text)).await
}

#[tauri::command]
async fn import_rules(
    app: State<'_, App>,
    text: String,
    only_valid: bool,
) -> Result<Vec<String>, AppError> {
    blocking(&app, move |a| a.import_rules(&text, only_valid)).await
}

#[tauri::command]
async fn get_config(app: State<'_, App>) -> Result<ConfigView, AppError> {
    blocking(&app, |a| Ok(a.get_config())).await
}

#[tauri::command]
async fn disk_usage(app: State<'_, App>, path: Option<String>) -> Result<DiskUsage, AppError> {
    blocking(&app, move |a| a.disk_usage(path.as_deref())).await
}

#[tauri::command]
async fn trash_status(app: State<'_, App>, refresh: bool) -> Result<TrashStatus, AppError> {
    blocking(&app, move |a| Ok(a.trash_status(refresh))).await
}

#[tauri::command]
async fn history(
    app: State<'_, App>,
    filter: Option<HistoryFilter>,
) -> Result<Vec<HistoryEntry>, AppError> {
    blocking(&app, move |a| a.history(&filter.unwrap_or_default())).await
}

#[tauri::command]
async fn analysis(
    app: State<'_, App>,
    filter: Option<AnalysisFilter>,
) -> Result<Analysis, AppError> {
    blocking(&app, move |a| a.analysis(&filter.unwrap_or_default())).await
}

#[tauri::command]
async fn scan_diff(app: State<'_, App>, root: Option<String>) -> Result<ScanDiff, AppError> {
    blocking(&app, move |a| a.scan_diff(root.as_deref())).await
}

#[tauri::command]
async fn check_alerts(app: State<'_, App>, root: Option<String>) -> Result<AlertCheck, AppError> {
    blocking(&app, move |a| a.check_alerts(root.as_deref())).await
}

#[tauri::command]
async fn mcp_status(app: State<'_, App>) -> Result<McpStatus, AppError> {
    blocking(&app, |a| Ok(a.mcp_status())).await
}

#[tauri::command]
async fn set_mcp_config(app: State<'_, App>, mcp: McpConfig) -> Result<(), AppError> {
    blocking(&app, move |a| a.set_mcp_config(mcp)).await
}

#[tauri::command]
async fn mcp_clients(app: State<'_, App>) -> Result<Vec<McpClient>, AppError> {
    blocking(&app, |_| Ok(dclean_app::mcp_clients())).await
}

#[tauri::command]
async fn plan_mcp_client_write(
    app: State<'_, App>,
    client: String,
) -> Result<McpWritePlan, AppError> {
    blocking(&app, move |_| dclean_app::plan_mcp_client_write(&client)).await
}

#[tauri::command]
async fn write_mcp_client(
    app: State<'_, App>,
    client: String,
    diff: String,
) -> Result<McpWritePlan, AppError> {
    blocking(&app, move |_| dclean_app::write_mcp_client(&client, &diff)).await
}

#[tauri::command]
async fn mcp_stats(app: State<'_, App>) -> Result<McpStats, AppError> {
    blocking(&app, |a| a.mcp_stats()).await
}

#[tauri::command]
async fn mcp_calls(app: State<'_, App>, limit: u32) -> Result<Vec<McpCall>, AppError> {
    blocking(&app, move |a| a.mcp_calls(limit)).await
}

#[tauri::command]
async fn list_folders(app: State<'_, App>, path: Option<String>) -> Result<FolderList, AppError> {
    blocking(&app, move |_| dclean_app::list_folders(path.as_deref())).await
}

#[tauri::command]
async fn list_volumes(app: State<'_, App>) -> Result<Vec<Volume>, AppError> {
    blocking(&app, |_| dclean_app::list_volumes()).await
}

#[tauri::command]
async fn scan_roots(app: State<'_, App>) -> Result<Vec<ScanRoot>, AppError> {
    blocking(&app, |a| Ok(a.scan_roots())).await
}

#[tauri::command]
async fn add_scan_root(app: State<'_, App>, path: String) -> Result<Vec<ScanRoot>, AppError> {
    blocking(&app, move |a| a.add_scan_root(&path)).await
}

#[tauri::command]
async fn remove_scan_root(app: State<'_, App>, path: String) -> Result<Vec<ScanRoot>, AppError> {
    blocking(&app, move |a| a.remove_scan_root(&path)).await
}

#[tauri::command]
async fn set_default_scan_root(
    app: State<'_, App>,
    path: String,
) -> Result<Vec<ScanRoot>, AppError> {
    blocking(&app, move |a| a.set_default_scan_root(&path)).await
}

#[tauri::command]
async fn report_ui_state(app: State<'_, App>, state: GuiState) -> Result<(), AppError> {
    blocking(&app, move |a| {
        a.report_ui_state(state);
        Ok(())
    })
    .await
}

fn specta_builder() -> tauri_specta::Builder<tauri::Wry> {
    tauri_specta::Builder::new()
        .commands(tauri_specta::collect_commands![
            get_state,
            start_scan,
            cancel_scan,
            list_children,
            list_folder,
            node_path,
            entry_at,
            list_candidates,
            list_caches,
            refresh_caches,
            measure_selection,
            export_selection,
            list_rules,
            clean,
            run_clean_command,
            list_worktrees,
            list_stale_experiments,
            check_worktree_prs,
            clean_worktrees,
            start_jobs,
            git_state,
            list_items,
            remove_items,
            remove_all_items,
            list_jobs,
            cancel_job,
            list_apps,
            start_apps,
            plan_uninstall,
            orphan_leftovers,
            find_duplicates,
            resume_duplicates,
            pause_duplicates,
            cancel_duplicates,
            paused_duplicates,
            exclude_paths,
            list_exclusions,
            edit_exclusion,
            undo_exclusions,
            set_rule_enabled,
            save_rule,
            delete_rule,
            approve_rule,
            test_rule,
            export_rules,
            rule_draft_from,
            preview_rule_import,
            import_rules,
            get_config,
            disk_usage,
            trash_status,
            history,
            analysis,
            scan_diff,
            check_alerts,
            mcp_status,
            set_mcp_config,
            mcp_clients,
            plan_mcp_client_write,
            write_mcp_client,
            mcp_stats,
            mcp_calls,
            reveal_path,
            open_rule_docs,
            rule_details,
            list_folders,
            list_volumes,
            scan_roots,
            add_scan_root,
            remove_scan_root,
            set_default_scan_root,
            report_ui_state,
            export_scan,
            open_scan_export,
        ])
        .events(tauri_specta::collect_events![AppEvent])
        // The UI checks the size of a picked scan export before it reads the file.
        .constant("MAX_EXPORT_BYTES", dclean_app::MAX_EXPORT_BYTES)
        // The GUI link carries the filter as JSON; the UI reads it as this type.
        .typ::<dclean_app::Filter>()
        // tauri-specta rc.29 throws by default; the client reads the status-tagged result.
        .error_handling(tauri_specta::ErrorHandlingMode::Result)
        // Sizes stay below 2^53, so u64 becomes a TypeScript number.
        .dangerously_cast_bigints_to_number()
        // One TypeScript type per Rust type, as docs/api.md names them.
        .disable_serde_phases()
}

#[cfg(any(debug_assertions, test))]
fn export_bindings(
    builder: &tauri_specta::Builder<tauri::Wry>,
) -> Result<(), specta_typescript::Error> {
    builder.export(specta_typescript::Typescript::default(), BINDINGS_PATH)
}

/// Forwards the app events to the webview.
fn emitter(handle: tauri::AppHandle) -> Emit {
    Arc::new(move |event| {
        if let Err(e) = AppEvent(event).emit(&handle) {
            eprintln!("dclean: cannot send an event to the window: {e}");
        }
    })
}

/// The folder to scan from the first argument of the app, which a file manager passes with
/// Open with. `Ok(None)` when there is no argument; an error for a path that is not a folder.
fn folder_argument(arg: Option<OsString>) -> Result<Option<String>, String> {
    let Some(arg) = arg else {
        return Ok(None);
    };
    let path = arg
        .into_string()
        .map_err(|a| format!("{}: the path is not UTF-8", a.to_string_lossy()))?;
    match std::fs::metadata(&path) {
        Ok(meta) if meta.is_dir() => Ok(Some(path)),
        Ok(_) => Err(format!("{path}: not a folder")),
        Err(e) => Err(format!("{path}: {e}")),
    }
}

/// Starts a scan of the folder of the first argument, or shows why it cannot.
fn scan_folder_argument(app: &tauri::App, state: &App) {
    // Only the Linux desktop entry passes a folder; old macOS Finder passes `-psn_*`.
    if !cfg!(target_os = "linux") {
        return;
    }
    let result = folder_argument(std::env::args_os().nth(1)).and_then(|folder| {
        folder.map_or(Ok(()), |f| state.start_scan(Some(f)).map_err(|e| e.message))
    });
    if let Err(message) = result {
        app.dialog()
            .message(message)
            .title("dclean cannot scan the folder")
            .kind(MessageDialogKind::Error)
            .show(|_| {});
    }
}

const CHECK_UPDATES: &str = "check-for-updates";

fn desktop_menu(app: &tauri::AppHandle) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    use tauri::menu::{Menu, MenuItem};

    let menu = Menu::default(app)?;
    // The first macOS submenu is the application menu. Its first item is About.
    #[cfg(target_os = "macos")]
    let parent = menu.items()?.into_iter().next();
    #[cfg(not(target_os = "macos"))]
    let parent = menu.get(tauri::menu::HELP_SUBMENU_ID);
    let item = MenuItem::with_id(app, CHECK_UPDATES, "Check for Updates…", true, None::<&str>)?;
    let submenu = parent
        .as_ref()
        .and_then(|item| item.as_submenu())
        .ok_or_else(|| std::io::Error::other("missing default update menu"))?;
    submenu.insert(&item, 1)?;
    Ok(menu)
}

pub fn run() {
    #[cfg(target_os = "macos")]
    dclean_core::shell::init_desktop_path();

    let specta = specta_builder();

    #[cfg(debug_assertions)]
    if let Err(e) = export_bindings(&specta) {
        eprintln!("dclean: cannot export the TypeScript bindings: {e}");
    }

    let result = tauri::Builder::default()
        .menu(desktop_menu)
        .on_menu_event(|app, event| {
            if event.id() == CHECK_UPDATES
                && let Err(error) = tauri::Emitter::emit(app, CHECK_UPDATES, ())
            {
                eprintln!("dclean: cannot request an update: {error}");
            }
        })
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .invoke_handler(specta.invoke_handler())
        .setup(move |app| {
            specta.mount_events(app)?;
            if let Some(window) = app.get_webview_window("main")
                && let Err(e) = window.set_title(&format!("dclean v{}", env!("CARGO_PKG_VERSION")))
            {
                eprintln!("dclean: cannot set the window title: {e}");
            }
            let state = App::load(emitter(app.handle().clone())).map_err(|e| e.message)?;
            match state.serve_gui_link() {
                Ok(Some(link)) => {
                    app.manage(link);
                }
                Ok(None) => {}
                Err(e) => eprintln!(
                    "dclean: the GUI link of the MCP tools is off: {}",
                    e.message
                ),
            }
            scan_folder_argument(app, &state);
            app.manage(state);
            Ok(())
        })
        .build(tauri::generate_context!());
    match result {
        // The process exits inside `run`, so the socket file goes here and not in a drop.
        Ok(app) => app.run(|handle, event| {
            if let tauri::RunEvent::Exit = event
                && let Some(link) = handle.try_state::<GuiLink>()
            {
                link.close();
            }
        }),
        Err(e) => {
            eprintln!("dclean: cannot start the app: {e}");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn export_bindings() {
        super::export_bindings(&super::specta_builder()).expect("export the TypeScript bindings");
    }

    fn parse(arg: Option<&str>) -> Result<Option<String>, String> {
        super::folder_argument(arg.map(std::ffi::OsString::from))
    }

    #[test]
    fn folder_argument() {
        let dir = env!("CARGO_MANIFEST_DIR");
        assert_eq!(parse(Some(dir)), Ok(Some(dir.to_owned())));
        assert_eq!(parse(None), Ok(None));
    }

    #[test]
    fn folder_argument_refuses() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        for path in [dir.join("no-such-folder"), dir.join("Cargo.toml")] {
            let path = path.display().to_string();
            let error = parse(Some(&path)).expect_err("a refusal");
            assert!(error.starts_with(&path), "{error}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn folder_argument_refuses_non_utf8() {
        use std::os::unix::ffi::OsStringExt;
        let arg = std::ffi::OsString::from_vec(b"/tmp/\xff".to_vec());
        let error = super::folder_argument(Some(arg)).expect_err("a refusal");
        assert!(error.ends_with("the path is not UTF-8"), "{error}");
    }
}
