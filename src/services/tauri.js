// Typed-by-convention wrappers around backend commands. Command names and
// argument keys mirror `src-tauri/src/commands/*` (snake_case -> camelCase).
import { Channel, invoke } from "@tauri-apps/api/core";

export const api = {
  // settings
  getSettings: (takeNotices = false) => invoke("get_settings", { takeNotices }),
  updateSettings: (patch) => invoke("update_settings", { patch }),
  resetSettings: (section = null) => invoke("reset_settings", { section }),

  // search
  search: (query, requestId) => invoke("search", { query, requestId }),
  executeResult: (id, mode, query) => invoke("execute_result", { id, mode, query }),
  getRecentItems: (limit = 6) => invoke("get_recent_items", { limit }),
  clearSearchHistory: () => invoke("clear_search_history"),
  getIndexStatus: () => invoke("get_index_status"),
  rebuildIndex: () => invoke("rebuild_index"),
  getCommands: () => invoke("get_commands"),

  // windows
  hideSpotlight: () => invoke("hide_spotlight"),
  setSpotlightHeight: (height, viewportWidth) => invoke("set_spotlight_height", { height, viewportWidth }),
  openSettingsWindow: (pane = null) => invoke("open_settings_window", { pane }),
  getScreenshots: () => invoke("get_screenshots"),
  copyScreenshot: (name) => invoke("copy_screenshot", { name }),
  getClips: () => invoke("get_clips"),
  copyClip: (id) => invoke("copy_clip", { id }),
  getCurrencyRates: () => invoke("get_currency_rates"),

  // shortcuts
  getShortcutStatus: () => invoke("get_shortcut_status"),
  beginShortcutRecording: () => invoke("begin_shortcut_recording"),
  endShortcutRecording: () => invoke("end_shortcut_recording"),
  setShortcut: (slot, accelerator) => invoke("set_shortcut", { slot, accelerator }),
  resetShortcuts: (slot = null) => invoke("reset_shortcuts", { slot }),
  validateShortcut: (slot, accelerator) => invoke("validate_shortcut", { slot, accelerator }),

  // caps lock
  getCapsLockSupport: () => invoke("get_capslock_support"),

  // system
  getPlatformInfo: () => invoke("get_platform_info"),
  getAutoQuitStatus: () => invoke("get_auto_quit_status"),
  getSystemAppearance: () => invoke("get_system_appearance"),
  getBrowsers: () => invoke("get_browsers"),
  clearCache: () => invoke("clear_cache"),
  openRepository: () => invoke("open_repository"),
  quitApp: () => invoke("quit_app"),

  // updates
  getUpdateStatus: () => invoke("get_update_status"),
  checkForUpdates: () => invoke("check_for_updates"),
  downloadUpdate: () => invoke("download_update"),
  installUpdate: () => invoke("install_update"),
  openSitePage: (page) => invoke("open_release_page", { page }),
  openReleasePage: () => invoke("open_release_page"),

  // Focus, the timer inside Spotlight; each returns its whole state:
  // `{ session: { title, seconds, phase } | null, seconds, sound }`
  getFocus: () => invoke("get_focus"),
  startFocus: (title, seconds, sound) => invoke("start_focus", { title, seconds, sound }),
  pauseFocus: () => invoke("pause_focus"),
  resumeFocus: () => invoke("resume_focus"),
  endFocus: () => invoke("end_focus"),
  setFocusSound: (on) => invoke("set_focus_sound", { on }),

  // AI
  connectAi: (provider, key) => invoke("connect_ai", { provider, key }),
  testAi: (provider) => invoke("test_ai", { provider }),
  disconnectAi: (provider) => invoke("disconnect_ai", { provider }),
  openAiKeyPage: (provider) => invoke("open_ai_key_page", { provider }),
  /**
   * `onEvent` hears `{ type: "searching" }`, `{ type: "source", source }`, `{ type: "text", text }`, then
   * `{ type: "done" }` or `{ type: "error", message }`; a source may also come last.
   */
  askAi: (question, onEvent) => {
    const channel = new Channel();
    channel.onmessage = onEvent;
    return invoke("ask_ai", { question, onEvent: channel });
  },
  cancelAi: () => invoke("cancel_ai"),
  openAiSource: (url) => invoke("open_ai_source", { url }),
};

/** Backend errors arrive as `{ code, message }`; anything else is stringified. */
export function errorMessage(error) {
  if (!error) return "Something went wrong.";
  if (typeof error === "string") return error;
  return error.message || String(error);
}

export function errorCode(error) {
  return (error && typeof error === "object" && error.code) || "unknown";
}
