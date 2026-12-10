use tauri::AppHandle;

/// Labels what can be clicked in the window in front: Key Click's page tries
/// it on the Settings window itself.
#[tauri::command]
pub fn show_click_labels(app: AppHandle) {
    crate::key_click::show(&app);
}
