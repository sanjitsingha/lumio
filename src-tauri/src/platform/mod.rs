//! Operating-system integration. Each platform module exposes the same
//! submodules (`apps`, `launch`, `quick_actions`, `system_settings`, `capslock`,
//! `caret`, `cursor`, `overlay`, `autostart`, `appearance`) so the rest of the
//! app is platform neutral.

use serde::Serialize;

#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(target_os = "linux")]
use linux as imp;

#[cfg(windows)]
pub mod windows;
#[cfg(windows)]
use self::windows as imp;

#[cfg(not(any(target_os = "linux", windows)))]
compile_error!("Lummo supports Linux and Windows only.");

pub use imp::{
    alert, appearance, apps, auto_quit, autostart, browser, capslock, caret, cursor, file_dialog, ime, launch, overlay,
    quick_actions, secrets, system_settings,
};

/// What is said when a timer is over.
pub struct Alert<'a> {
    pub title: &'a str,
    pub body: &'a str,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub icon: Option<&'a std::path::Path>,
    /// The system plays its own sound with it, where Lummo could not play one.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub sound: bool,
}

/// What a file dialog (`file_dialog::ask`) asks for.
#[derive(Clone, Copy)]
pub enum FileAsk<'a> {
    Folder,
    /// A file of this kind to open.
    Open(FileKind<'a>),
    /// Where to save a file of this kind, with the name it is given at first.
    Save(FileKind<'a>, &'a str),
}

/// The files a dialog shows: their kind's name ("Snippets") and extension ("json").
#[derive(Clone, Copy)]
pub struct FileKind<'a> {
    pub name: &'a str,
    pub extension: &'a str,
}

/// A web browser that can open links (Settings → Spotlight → Browser for web searches).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Browser {
    /// Registry key name on Windows, desktop-file id on Linux.
    pub id: String,
    pub name: String,
}

/// Whether a directory entry is hidden (dot-files on Linux, the hidden or
/// system attribute on Windows).
pub fn is_hidden(entry: &std::fs::DirEntry, name: &str) -> bool {
    imp::is_hidden(entry, name)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformInfo {
    /// `linux` or `windows`.
    pub os: &'static str,
    pub os_name: String,
    pub os_version: String,
    pub arch: &'static str,
    /// `wayland` / `x11` on Linux.
    pub session_type: Option<String>,
    pub desktop: Option<String>,
    pub tray_supported: bool,
    pub tray_detail: Option<String>,
    /// Whether the Spotlight window can be positioned by the app.
    pub can_position_windows: bool,
}

pub fn info() -> PlatformInfo {
    imp::info()
}

/// Installed from the Microsoft Store (an MSIX package), which updates Lummo
/// and starts it at sign-in in its own way.
pub fn from_store() -> bool {
    #[cfg(windows)]
    return imp::is_packaged();
    #[cfg(not(windows))]
    return false;
}

/// Receives Caps Lock readings (initial state first, then each change).
pub type StateCallback = std::sync::Arc<dyn Fn(bool) + Send + Sync>;

/// How (and whether) Caps Lock can be observed in this session.
#[derive(Debug, Clone)]
pub struct DetectionSupport {
    pub available: bool,
    pub method: &'static str,
    pub detail: String,
}
