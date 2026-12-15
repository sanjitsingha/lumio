// App commands are declared explicitly so that every window needs a capability
// grant (see `capabilities/`) before it can call them.
const COMMANDS: &[&str] = &[
    // settings
    "get_settings",
    "update_settings",
    "reset_settings",
    // search
    "search",
    "execute_result",
    "get_recent_items",
    "clear_search_history",
    "get_index_status",
    "rebuild_index",
    "get_commands",
    "get_installed_applications",
    // spotlight window
    "hide_spotlight",
    "set_spotlight_height",
    "open_settings_window",
    // spotlight's quick files
    "get_screenshots",
    "copy_screenshot",
    "get_clips",
    "copy_clip",
    // spotlight's currency answers
    "get_currency_rates",
    // the focus timer
    "get_focus",
    "start_focus",
    "pause_focus",
    "resume_focus",
    "end_focus",
    "set_focus_sound",
    // AI: the key in Settings, answers in Spotlight
    "connect_ai",
    "test_ai",
    "disconnect_ai",
    "open_ai_key_page",
    "ask_ai",
    "cancel_ai",
    "open_ai_source",
    // shortcuts
    "get_shortcut_status",
    "begin_shortcut_recording",
    "end_shortcut_recording",
    "set_shortcut",
    "reset_shortcuts",
    "validate_shortcut",
    // caps lock
    "get_capslock_support",
    // system
    "get_platform_info",
    "get_auto_quit_status",
    // Key Click
    "show_click_labels",
    "get_browser_access",
    "set_browser_access",
    // Download Any
    "get_download_any",
    "set_up_download_any",
    "look_up_video",
    "choose_download_folder",
    "take_download_link",
    "start_download",
    "cancel_download",
    "clear_download",
    "reveal_download",
    "delete_download",
    "open_download",
    // Super Snippet
    "get_snippets",
    "check_snippet",
    "save_snippet",
    "delete_snippet",
    "pin_snippet",
    "duplicate_snippet",
    "preview_snippet",
    "copy_snippet",
    "get_system_appearance",
    "get_browsers",
    "clear_cache",
    "open_repository",
    "quit_app",
    // updates
    "get_update_status",
    "check_for_updates",
    "download_update",
    "install_update",
    "open_release_page",
];

fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .expect("failed to run tauri-build");
}
