use tauri::{AppHandle, Emitter, Manager, State};

use crate::analytics;
use crate::app_state::AppState;
use crate::error::{AppError, AppResult};
use crate::events;
use crate::search::apps::ApplicationChoice;
use crate::search::engine::is_off;
use crate::search::inbuilt;
use crate::search::types::{CommandEntry, ExecuteMode, IndexStatus, SearchResponse, SearchResult};
use crate::window_manager;

const MAX_QUERY_CHARS: usize = 256;
const MAX_ID_BYTES: usize = 4096;
/// The pages of Lummo's apps that open inside Spotlight rather than in the Lummo window.
const OPENS_IN_SPOTLIGHT: &[&str] = &[
    "lummo:supersnippet/new",
    "lummo:supersnippet/all",
    "lummo:downloadany/new",
    "lummo:downloadany/history",
    "lummo:autoquit/apps",
];
const APP_INDEX_MAX_AGE: std::time::Duration = std::time::Duration::from_secs(15 * 60);

#[tauri::command]
pub async fn search(state: State<'_, AppState>, query: String, request_id: u64) -> AppResult<SearchResponse> {
    if query.chars().count() > MAX_QUERY_CHARS {
        return Err(AppError::Invalid("Search text is too long.".into()));
    }
    let engine = state.engine.clone();
    let settings = state.settings();
    tauri::async_runtime::spawn_blocking(move || {
        engine.search(&query, &settings.spotlight, &settings.commands, &settings.inbuilt_off(), request_id)
    })
        .await
        .map_err(|e| AppError::Platform(format!("search task failed: {e}")))
}

/// The quick actions and settings pages listed on the Shortcut page, without
/// the apps this copy of Lummo leaves out.
#[tauri::command]
pub async fn get_commands(state: State<'_, AppState>) -> AppResult<Vec<CommandEntry>> {
    let engine = state.engine.clone();
    let left_out: Vec<String> = inbuilt::unavailable().iter().map(|app| format!("lummo:{app}")).collect();
    tauri::async_runtime::spawn_blocking(move || {
        let left_out: Vec<&str> = left_out.iter().map(String::as_str).collect();
        engine.commands().into_iter().filter(|c| !is_off(&c.result.id, &left_out)).collect()
    })
        .await
        .map_err(|e| AppError::Platform(e.to_string()))
}

#[tauri::command]
pub async fn get_installed_applications(state: State<'_, AppState>) -> AppResult<Vec<ApplicationChoice>> {
    let apps = state.engine.apps.clone();
    tauri::async_runtime::spawn_blocking(move || {
        if apps.is_stale(APP_INDEX_MAX_AGE) {
            apps.refresh();
        }
        apps.application_choices()
    })
    .await
    .map_err(|e| AppError::Platform(e.to_string()))
}

#[tauri::command]
pub async fn execute_result(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    mode: ExecuteMode,
    query: Option<String>,
) -> AppResult<()> {
    if id.len() > MAX_ID_BYTES || id.contains('\0') {
        return Err(AppError::Invalid("Invalid result.".into()));
    }
    let settings = state.settings();
    if let Some(app) = settings.inbuilt_off().into_iter().find(|app| id == *app || id.starts_with(&format!("{app}/"))) {
        let name = match app {
            "lummo:downloadany" => "Download Any",
            "lummo:autoquit" => "Auto Quit",
            "lummo:keyclick" => "Key Click",
            _ => "Super Snippet",
        };
        return Err(AppError::Invalid(format!("{name} is turned off.")));
    }
    let engine = state.engine.clone();
    let keep_history = settings.spotlight.keep_history;
    let query: String = query.unwrap_or_default().chars().take(MAX_QUERY_CHARS).collect();
    // these open in Spotlight, which stays open for them
    if OPENS_IN_SPOTLIGHT.contains(&id.as_str()) {
        engine.remember(&id, &query, keep_history);
        if let Some(window) = app.get_webview_window(window_manager::SPOTLIGHT) {
            window.emit(events::OPEN_INSIDE, &id).map_err(|e| AppError::Platform(e.to_string()))?;
        }
        return Ok(());
    }
    let outcome = tauri::async_runtime::spawn_blocking(move || engine.execute(&id, mode, &query, keep_history))
        .await
        .map_err(|e| AppError::Platform(format!("launch task failed: {e}")))?;
    match outcome {
        Ok(item) => {
            log::info!("opened {:?} “{}”", item.kind, item.title);
            analytics::result_opened(item.kind);
            window_manager::hide_spotlight(&app);
            Ok(())
        }
        Err(e) => {
            log::warn!("could not open result: {e}");
            Err(e)
        }
    }
}

#[tauri::command]
pub async fn get_recent_items(state: State<'_, AppState>, limit: Option<usize>) -> AppResult<Vec<SearchResult>> {
    let settings = state.settings();
    if !settings.spotlight.keep_history {
        return Ok(Vec::new());
    }
    let engine = state.engine.clone();
    let limit = limit.unwrap_or(6).clamp(1, 20);
    tauri::async_runtime::spawn_blocking(move || engine.recent(limit, &settings.commands, &settings.inbuilt_off()))
        .await
        .map_err(|e| AppError::Platform(e.to_string()))
}

#[tauri::command]
pub fn clear_search_history(app: AppHandle, state: State<'_, AppState>) {
    state.engine.history.clear();
    log::info!("search history cleared");
    let _ = app.emit(events::NOTICE, "Search history cleared.");
}

#[tauri::command]
pub fn get_index_status(state: State<'_, AppState>) -> IndexStatus {
    let mut status = state.engine.files.status();
    status.apps = state.engine.apps.len();
    if status.error.is_none() {
        status.error = state.engine.apps.error();
    }
    status
}

#[tauri::command]
pub fn rebuild_index(state: State<'_, AppState>) {
    state.engine.files.rebuild();
    let engine = state.engine.clone();
    std::thread::spawn(move || {
        engine.apps.refresh();
        engine.refresh_availability();
    });
}
