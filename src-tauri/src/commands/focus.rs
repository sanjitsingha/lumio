use tauri::AppHandle;

use crate::error::{AppError, AppResult};
use crate::focus::{self, FocusState};

#[tauri::command]
pub fn get_focus(app: AppHandle) -> FocusState {
    focus::state(&app)
}

#[tauri::command]
pub fn start_focus(app: AppHandle, title: String, seconds: u64, sound: bool) -> AppResult<FocusState> {
    focus::begin(&app, &title, seconds, sound).map_err(AppError::Invalid)
}

#[tauri::command]
pub fn pause_focus(app: AppHandle) -> FocusState {
    focus::pause(&app)
}

#[tauri::command]
pub fn resume_focus(app: AppHandle) -> FocusState {
    focus::resume(&app)
}

#[tauri::command]
pub fn end_focus(app: AppHandle) -> FocusState {
    focus::end(&app)
}

#[tauri::command]
pub fn set_focus_sound(app: AppHandle, on: bool) -> FocusState {
    focus::set_sound(&app, on)
}
