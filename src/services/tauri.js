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
  getInstalledApplications: () => invoke("get_installed_applications"),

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
  /** Key Click's labels, on the window in front (the Settings window, from its page). */
  showClickLabels: () => invoke("show_click_labels"),
  /** Linux: whether Chrome-type browsers show their buttons (null where that is no setting). */
  getBrowserAccess: () => invoke("get_browser_access"),
  setBrowserAccess: (on) => invoke("set_browser_access", { on }),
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

  // Download Any; most return its whole state:
  // `{ ready, missing: [{ name, megabytes }], setup: { state, … }, jobs: [...], folder }`
  getDownloadAny: () => invoke("get_download_any"),
  setUpDownloadAny: () => invoke("set_up_download_any"),
  /** `{ id, title, channel, duration, preview, choices: [{ id, kind, label, detail, size, ext }] }` */
  lookUpVideo: (url) => invoke("look_up_video", { url }),
  startDownload: (videoId, choiceId) => invoke("start_download", { videoId, choiceId }),
  cancelDownload: (id) => invoke("cancel_download", { id }),
  /** `id` null: every finished one. */
  clearDownload: (id = null) => invoke("clear_download", { id }),
  revealDownload: (id) => invoke("reveal_download", { id }),
  deleteDownload: (id) => invoke("delete_download", { id }),
  openDownload: (id) => invoke("open_download", { id }),
  /** The system's folder picker; the new state, or the same when the user cancels. */
  chooseDownloadFolder: () => invoke("choose_download_folder"),
  /** The link opened in Download Any from Spotlight, once; null when there is none. */
  takeDownloadLink: () => invoke("take_download_link"),

  // Super Snippet. A snippet is `{ id, name, text, keyword, tags, pinned, useCount, lastUsedAt, createdAt, updatedAt }`;
  // a draft `{ id (none for a new one), name, text, keyword, tags }`.
  getSnippets: () => invoke("get_snippets"),
  /** `{ errors: [{ field, message }], warnings: [...] }`; `field` is "name", "text" or "keyword". */
  checkSnippet: (draft) => invoke("check_snippet", { draft }),
  saveSnippet: (draft) => invoke("save_snippet", { draft }),
  deleteSnippet: (id) => invoke("delete_snippet", { id }),
  pinSnippet: (id, pinned) => invoke("pin_snippet", { id, pinned }),
  duplicateSnippet: (id) => invoke("duplicate_snippet", { id }),
  /**
   * `{ rendered: { text, cursorFromEnd, fields: [{ key, label, default, options }], unknown }, error }`;
   * `values` are those typed for its arguments so far, by key.
   */
  previewSnippet: (text, name = null, values = null) => invoke("preview_snippet", { text, name, values }),
  copySnippet: (id, values = {}) => invoke("copy_snippet", { id, values }),

  // AI
  connectAi: (provider, key) => invoke("connect_ai", { provider, key }),
  testAi: (provider) => invoke("test_ai", { provider }),
  disconnectAi: (provider) => invoke("disconnect_ai", { provider }),
  openAiKeyPage: (provider) => invoke("open_ai_key_page", { provider }),
  /**
   * `history`, `[{ question, answer }]`, is the conversation so far: the question is a follow-up.
   * `onEvent` hears `{ type: "searching" }`, `{ type: "source", source }`, `{ type: "text", text }`, then
   * `{ type: "done" }` or `{ type: "error", message }`; a source may also come last.
   */
  askAi: (question, history, onEvent) => {
    const channel = new Channel();
    channel.onmessage = onEvent;
    return invoke("ask_ai", { question, history, onEvent: channel });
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
