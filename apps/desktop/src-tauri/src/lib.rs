//! The Tauri shell of dclean: one command per operation of docs/api.md, each a thin wrapper
//! over `dclean-app`, and the app events as Tauri events.

use std::sync::Arc;

use dclean_app::{
    App, AppError, AppState, Candidate, CleanResult, CommandOutput, ConfigView, DiskUsage, Emit,
    Event, ExcludeKind, GUI_COMMAND, GuiLink, HistoryEntry, PathCrumb, RuleView, SCAN_FINISHED,
    SCAN_PROGRESS, ScanProgress, TreeEntry,
};
use dclean_core::Method;
use dclean_core::ipc::{GuiRequest, GuiState};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{Manager, State};
use tauri_specta::Event as _;

#[cfg(any(debug_assertions, test))]
const BINDINGS_PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../packages/api/src/bindings.ts"
);

#[derive(Clone, Serialize, Deserialize, Type, tauri_specta::Event)]
#[tauri_specta(event_name = "scan_progress")]
pub struct ScanProgressEvent(ScanProgress);

#[derive(Clone, Serialize, Deserialize, Type, tauri_specta::Event)]
#[tauri_specta(event_name = "scan_finished")]
pub struct ScanFinishedEvent(AppState);

#[derive(Clone, Serialize, Deserialize, Type, tauri_specta::Event)]
#[tauri_specta(event_name = "gui_command")]
pub struct GuiCommandEvent(GuiRequest);

/// Runs a blocking operation of the app off the async runtime.
async fn blocking<T: Send + 'static>(
    app: &App,
    f: impl FnOnce(&App) -> Result<T, AppError> + Send + 'static,
) -> Result<T, AppError> {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || f(&app)).await?
}

#[tauri::command]
#[specta::specta]
async fn get_state(app: State<'_, App>) -> Result<AppState, AppError> {
    Ok(app.get_state())
}

#[tauri::command]
#[specta::specta]
async fn start_scan(app: State<'_, App>, root: Option<String>) -> Result<(), AppError> {
    blocking(&app, move |a| a.start_scan(root)).await
}

#[tauri::command]
#[specta::specta]
async fn cancel_scan(app: State<'_, App>) -> Result<(), AppError> {
    app.cancel_scan();
    Ok(())
}

#[tauri::command]
#[specta::specta]
async fn list_children(app: State<'_, App>, node: u32) -> Result<Vec<TreeEntry>, AppError> {
    blocking(&app, move |a| a.list_children(node)).await
}

#[tauri::command]
#[specta::specta]
async fn node_path(app: State<'_, App>, node: u32) -> Result<Vec<PathCrumb>, AppError> {
    app.node_path(node)
}

#[tauri::command]
#[specta::specta]
async fn list_candidates(app: State<'_, App>) -> Result<Vec<Candidate>, AppError> {
    blocking(&app, App::list_candidates).await
}

#[tauri::command]
#[specta::specta]
async fn list_caches(app: State<'_, App>) -> Result<Vec<Candidate>, AppError> {
    blocking(&app, App::list_caches).await
}

#[tauri::command]
#[specta::specta]
async fn list_rules(app: State<'_, App>) -> Result<Vec<RuleView>, AppError> {
    blocking(&app, App::list_rules).await
}

#[tauri::command]
#[specta::specta]
async fn clean(
    app: State<'_, App>,
    paths: Vec<String>,
    method: Method,
) -> Result<Vec<CleanResult>, AppError> {
    blocking(&app, move |a| Ok(a.clean(&paths, method))).await
}

#[tauri::command]
#[specta::specta]
async fn run_clean_command(app: State<'_, App>, path: String) -> Result<CommandOutput, AppError> {
    blocking(&app, move |a| a.run_clean_command(&path)).await
}

#[tauri::command]
#[specta::specta]
async fn exclude_path(
    app: State<'_, App>,
    path: String,
    kind: ExcludeKind,
) -> Result<(), AppError> {
    blocking(&app, move |a| a.exclude_path(&path, kind)).await
}

#[tauri::command]
#[specta::specta]
async fn set_rule_enabled(app: State<'_, App>, id: String, enabled: bool) -> Result<(), AppError> {
    blocking(&app, move |a| a.set_rule_enabled(&id, enabled)).await
}

#[tauri::command]
#[specta::specta]
async fn get_config(app: State<'_, App>) -> Result<ConfigView, AppError> {
    Ok(app.get_config())
}

#[tauri::command]
#[specta::specta]
async fn disk_usage(app: State<'_, App>) -> Result<DiskUsage, AppError> {
    blocking(&app, App::disk_usage).await
}

#[tauri::command]
#[specta::specta]
async fn history(app: State<'_, App>) -> Result<Vec<HistoryEntry>, AppError> {
    Ok(app.history())
}

#[tauri::command]
#[specta::specta]
async fn report_ui_state(app: State<'_, App>, state: GuiState) -> Result<(), AppError> {
    app.report_ui_state(state);
    Ok(())
}

fn specta_builder() -> tauri_specta::Builder<tauri::Wry> {
    tauri_specta::Builder::new()
        .commands(tauri_specta::collect_commands![
            get_state,
            start_scan,
            cancel_scan,
            list_children,
            node_path,
            list_candidates,
            list_caches,
            list_rules,
            clean,
            run_clean_command,
            exclude_path,
            set_rule_enabled,
            get_config,
            disk_usage,
            history,
            report_ui_state,
        ])
        .events(tauri_specta::collect_events![
            ScanProgressEvent,
            ScanFinishedEvent,
            GuiCommandEvent
        ])
        .constant("SCAN_PROGRESS", SCAN_PROGRESS)
        .constant("SCAN_FINISHED", SCAN_FINISHED)
        .constant("GUI_COMMAND", GUI_COMMAND)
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
        let sent = match event {
            Event::ScanProgress(p) => ScanProgressEvent(p).emit(&handle),
            Event::ScanFinished(s) => ScanFinishedEvent(s).emit(&handle),
            Event::GuiCommand(r) => GuiCommandEvent(r).emit(&handle),
        };
        if let Err(e) = sent {
            eprintln!("dclean: cannot send an event to the window: {e}");
        }
    })
}

pub fn run() {
    let specta = specta_builder();

    #[cfg(debug_assertions)]
    if let Err(e) = export_bindings(&specta) {
        eprintln!("dclean: cannot export the TypeScript bindings: {e}");
    }

    let result = tauri::Builder::default()
        .invoke_handler(specta.invoke_handler())
        .setup(move |app| {
            specta.mount_events(app);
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
}
