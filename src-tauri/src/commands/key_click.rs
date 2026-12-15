use tauri::AppHandle;

/// Labels what can be clicked in the window in front: Key Click's page tries
/// it on the Settings window itself.
#[tauri::command]
pub fn show_click_labels(app: AppHandle) {
    crate::key_click::show(&app);
}

/// Whether Chrome-type browsers show their buttons to Key Click. `None` where
/// that is no setting (Windows, where they always do).
#[tauri::command]
pub fn get_browser_access() -> Option<bool> {
    #[cfg(target_os = "linux")]
    {
        crate::platform::linux::key_click::browser_access()
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

/// Lets Chrome-type browsers show their buttons, from their next start.
#[tauri::command]
pub fn set_browser_access(on: bool) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        crate::platform::linux::key_click::set_browser_access(on)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = on;
        Err("this is not a setting here".into())
    }
}
