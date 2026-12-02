use tauri::AppHandle;

use crate::auto_quit::{self, Status};

/// Which of the chosen apps run, and when they were used or quit.
#[tauri::command]
pub fn get_auto_quit_status(app: AppHandle) -> Status {
    auto_quit::status(&app)
}
