use std::collections::HashMap;

use tauri::AppHandle;

use crate::error::{AppError, AppResult};
use crate::snippets::{self, Check, Draft, Exported, ImportSummary, Preview, Snippet};

#[tauri::command]
pub fn get_snippets(app: AppHandle) -> Vec<Snippet> {
    snippets::list(&app)
}

/// What is wrong with a snippet being edited, and what is worth a word; nothing is saved.
#[tauri::command]
pub fn check_snippet(app: AppHandle, draft: Draft) -> Check {
    snippets::check(&app, &draft)
}

/// A new snippet (no id) or a change to one.
#[tauri::command]
pub fn save_snippet(app: AppHandle, draft: Draft) -> AppResult<Snippet> {
    snippets::save(&app, &draft).map_err(AppError::Invalid)
}

#[tauri::command]
pub fn delete_snippet(app: AppHandle, id: String) -> AppResult<()> {
    snippets::delete(&app, &id).map_err(AppError::Platform)
}

#[tauri::command]
pub fn pin_snippet(app: AppHandle, id: String, pinned: bool) -> AppResult<()> {
    snippets::pin(&app, &id, pinned).map_err(AppError::Invalid)
}

#[tauri::command]
pub fn duplicate_snippet(app: AppHandle, id: String) -> AppResult<Snippet> {
    snippets::duplicate(&app, &id).map_err(AppError::Invalid)
}

/// A snippet's text as it would be put in; `name` is its own, `values` those
/// typed for its arguments so far.
#[tauri::command]
pub fn preview_snippet(app: AppHandle, text: String, name: Option<String>, values: Option<HashMap<String, String>>) -> Preview {
    snippets::preview(&app, &text, name.as_deref(), &values.unwrap_or_default())
}

/// Puts a snippet on the clipboard, filled in with `values` for its arguments.
#[tauri::command]
pub async fn copy_snippet(app: AppHandle, id: String, values: HashMap<String, String>) -> AppResult<()> {
    on_own_thread("lummo-snippet-copy", move || snippets::copy(&app, &id, &values)).await
}

/// Asks for an export (Raycast's or Lummo's) and adds its snippets; null when the user cancels.
#[tauri::command]
pub async fn import_snippets(app: AppHandle) -> AppResult<Option<ImportSummary>> {
    on_own_thread("lummo-snippet-import", move || snippets::import(&app)).await
}

/// Asks where to save the snippets with these ids (all for null) and saves them; null when the user cancels.
#[tauri::command]
pub async fn export_snippets(app: AppHandle, ids: Option<Vec<String>>) -> AppResult<Option<Exported>> {
    on_own_thread("lummo-snippet-export", move || snippets::export(&app, ids.as_deref())).await
}

/// Runs `work` on a thread of its own: a file dialog waits there for the
/// user, and on Linux the clipboard is read through the main thread, which
/// must stay free for it.
async fn on_own_thread<T: Send + 'static>(name: &str, work: impl FnOnce() -> Result<T, String> + Send + 'static) -> AppResult<T> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    std::thread::Builder::new().name(name.into()).spawn(move || {
        let _ = tx.send(work());
    })?;
    rx.await.map_err(|_| AppError::Platform("Super Snippet stopped before it was done.".into()))?.map_err(AppError::Platform)
}
