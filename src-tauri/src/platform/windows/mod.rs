//! Windows 10 / 11.

pub mod alert;
pub mod appearance;
pub mod auto_quit;
pub mod apps;
pub mod autostart;
pub mod browser;
pub mod capslock;
pub mod caret;
pub mod cursor;
pub mod file_dialog;
pub mod ime;
mod jump_list;
pub mod key_click;
pub mod launch;
pub mod overlay;
pub mod quick_actions;
mod registry;
pub mod restore;
pub mod secrets;
mod system_commands;
pub mod system_settings;
mod toggles;
pub mod typing;
pub mod win_key;

use std::os::windows::fs::MetadataExt;

use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_SYSTEM};
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;

use super::PlatformInfo;

/// Hidden or system attribute, or a dot-name: developer tools (`.vscode`,
/// `.cargo`, `.npm`, …) create dot-folders in Windows home folders too, and
/// they are as unwanted in search there as on Linux.
pub fn is_hidden(entry: &std::fs::DirEntry, name: &str) -> bool {
    name.starts_with('.')
        || entry
            .metadata()
            .map(|m| m.file_attributes() & (FILE_ATTRIBUTE_HIDDEN.0 | FILE_ATTRIBUTE_SYSTEM.0) != 0)
            .unwrap_or(false)
}

const CURRENT_VERSION: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
const FIRST_WINDOWS_11_BUILD: u32 = 22000;

fn build() -> u32 {
    registry::read_string(HKEY_LOCAL_MACHINE, CURRENT_VERSION, "CurrentBuild").and_then(|b| b.parse().ok()).unwrap_or(0)
}

/// ProductName still says "Windows 10" on Windows 11; the build number tells them apart.
fn is_windows_11() -> bool {
    build() >= FIRST_WINDOWS_11_BUILD
}

/// Running from an MSIX package, as the Microsoft Store installs it.
pub fn is_packaged() -> bool {
    use windows::Win32::Foundation::APPMODEL_ERROR_NO_PACKAGE;
    use windows::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName;
    static PACKAGED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *PACKAGED.get_or_init(|| {
        let mut length = 0u32;
        // without a package this fails at once; with one it asks for a buffer
        let status = unsafe { GetCurrentPackageFullName(&mut length, None) };
        status != APPMODEL_ERROR_NO_PACKAGE
    })
}

pub fn info() -> PlatformInfo {
    let build = build();
    let os_name = if build >= FIRST_WINDOWS_11_BUILD { "Windows 11" } else { "Windows 10" }.to_string();
    let display = registry::read_string(HKEY_LOCAL_MACHINE, CURRENT_VERSION, "DisplayVersion").unwrap_or_default();
    PlatformInfo {
        os: "windows",
        os_name,
        os_version: if display.is_empty() { build.to_string() } else { format!("{display} (build {build})") },
        arch: std::env::consts::ARCH,
        session_type: None,
        desktop: None,
        tray_supported: true,
        tray_detail: None,
        can_position_windows: true,
    }
}
