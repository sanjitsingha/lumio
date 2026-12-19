use tauri::ipc::Channel;
use tauri::{AppHandle, State};

use crate::ai::{self, AiEvent, AiProvider, Turn};
use crate::app_state::{self, AppState};
use crate::error::{AppError, AppResult};
use crate::platform;
use crate::storage::settings::{AiSettings, Settings};

fn save(app: &AppHandle, ai: &AiSettings) -> AppResult<Settings> {
    app_state::update_settings(app, &serde_json::json!({ "ai": ai }))
}

/// Tests a key and, when it works, adds its provider.
#[tauri::command]
pub async fn connect_ai(app: AppHandle, state: State<'_, AppState>, provider: AiProvider, key: String) -> AppResult<Settings> {
    let next = ai::connect(&state.settings().ai, provider, &key).await.map_err(AppError::Platform)?;
    save(&app, &next)
}

/// Tests a saved key again.
#[tauri::command]
pub async fn test_ai(app: AppHandle, state: State<'_, AppState>, provider: AiProvider) -> AppResult<Settings> {
    let next = ai::test(&state.settings().ai, provider).await.map_err(AppError::Platform)?;
    save(&app, &next)
}

#[tauri::command]
pub async fn disconnect_ai(app: AppHandle, state: State<'_, AppState>, provider: AiProvider) -> AppResult<Settings> {
    let next = ai::disconnect(&state.settings().ai, provider).await.map_err(AppError::Platform)?;
    save(&app, &next)
}

/// Opens the provider's page where a key is made.
#[tauri::command]
pub fn open_ai_key_page(provider: AiProvider) -> AppResult<()> {
    platform::launch::open_url(provider.key_page()).map_err(AppError::Launch)
}

/// Answers a question, a follow-up when `history` holds the conversation so far; the text arrives on the channel.
#[tauri::command]
pub fn ask_ai(
    app: AppHandle,
    state: State<'_, AppState>,
    question: String,
    history: Option<Vec<Turn>>,
    on_event: Channel<AiEvent>,
) -> AppResult<()> {
    ai::ask(app, state.settings().ai, &question, history.unwrap_or_default(), on_event).map_err(AppError::Invalid)
}

#[tauri::command]
pub fn cancel_ai() {
    ai::cancel();
}

/// Opens the Wikipedia page shown with an answer.
#[tauri::command]
pub fn open_ai_source(url: String) -> AppResult<()> {
    if !ai::wiki::is_wikipedia(&url) {
        return Err(AppError::Invalid("Only Wikipedia pages can be opened.".into()));
    }
    platform::launch::open_url(&url).map_err(AppError::Launch)
}
