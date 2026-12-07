//! Event names shared with the frontend (`src/services/events.js`).

pub const SETTINGS_CHANGED: &str = "lummo://settings-changed";
pub const SPOTLIGHT_SHOWN: &str = "lummo://spotlight-shown";
/// Spotlight is closing: the page fades out before the window hides.
pub const SPOTLIGHT_HIDING: &str = "lummo://spotlight-hiding";
pub const SPOTLIGHT_HIDDEN: &str = "lummo://spotlight-hidden";
/// The focus session changed (its whole state).
pub const FOCUS_CHANGED: &str = "lummo://focus-changed";
/// Download Any's tools or downloads changed (its whole state).
pub const DOWNLOAD_ANY_CHANGED: &str = "lummo://download-any-changed";
/// A link was opened in Download Any from Spotlight; its page takes it (`take_download_link`).
pub const DOWNLOAD_ANY_LINK: &str = "lummo://download-any-link";
/// A snippet was added, changed or deleted (the whole list).
pub const SNIPPETS_CHANGED: &str = "lummo://snippets-changed";
/// Spotlight shows a page of one of Lummo's apps inside it (the payload: its result id).
pub const OPEN_INSIDE: &str = "lummo://open-inside";
pub const NAVIGATE: &str = "lummo://navigate";
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub const APPEARANCE_CHANGED: &str = "lummo://appearance-changed";
pub const UPDATE_STATUS: &str = "lummo://update-status";
pub const NOTICE: &str = "lummo://notice";
