//! The system's file dialogs: the common item dialog, asked for a folder, a
//! file to open or the place to save one.

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};

use tauri::{AppHandle, Manager};
use windows::core::{GUID, HRESULT, HSTRING, PCWSTR};
use windows::Win32::Foundation::{ERROR_CANCELLED, HWND};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FileOpenDialog, FileSaveDialog, IFileDialog, IShellItem, SHCreateItemFromParsingName, FOS_FILEMUSTEXIST,
    FOS_FORCEFILESYSTEM, FOS_OVERWRITEPROMPT, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS, SIGDN_FILESYSPATH,
};

use crate::platform::FileAsk;

/// Asks over the window labelled `window`, starting in the folder `start`;
/// `None` when the user cancels. It waits for the answer, so it is called on
/// a thread of its own, never the main one.
pub fn ask(app: &AppHandle, window: &str, title: &str, start: &Path, what: FileAsk<'_>) -> Result<Option<PathBuf>, String> {
    // HWND is a raw pointer; it crosses into this crate's HWND as a number
    let owner = app.get_webview_window(window).and_then(|w| w.hwnd().ok()).map(|hwnd| hwnd.0 as isize);
    let initialized = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
    let answer = show(owner.map(|hwnd| HWND(hwnd as _)), title, start, &what);
    if initialized {
        unsafe { CoUninitialize() };
    }
    answer.map_err(|e| format!("The file dialog did not open: {}", e.message()))
}

fn show(owner: Option<HWND>, title: &str, start: &Path, what: &FileAsk<'_>) -> windows::core::Result<Option<PathBuf>> {
    let class: &GUID = if matches!(what, FileAsk::Save(..)) { &FileSaveDialog } else { &FileOpenDialog };
    let dialog: IFileDialog = unsafe { CoCreateInstance(class, None, CLSCTX_INPROC_SERVER) }?;
    let options = match what {
        FileAsk::Folder => FOS_PICKFOLDERS | FOS_PATHMUSTEXIST,
        FileAsk::Open(_) => FOS_FILEMUSTEXIST | FOS_PATHMUSTEXIST,
        FileAsk::Save(..) => FOS_OVERWRITEPROMPT | FOS_PATHMUSTEXIST,
    };
    unsafe {
        dialog.SetOptions(dialog.GetOptions()? | options | FOS_FORCEFILESYSTEM)?;
        dialog.SetTitle(&HSTRING::from(title))?;
    }
    if let FileAsk::Open(kind) | FileAsk::Save(kind, _) = what {
        // the strings live until the dialog has copied them
        let name = HSTRING::from(format!("{} (*.{})", kind.name, kind.extension).as_str());
        let spec = HSTRING::from(format!("*.{}", kind.extension).as_str());
        let filter = COMDLG_FILTERSPEC { pszName: PCWSTR(name.as_ptr()), pszSpec: PCWSTR(spec.as_ptr()) };
        unsafe {
            dialog.SetFileTypes(&[filter])?;
            dialog.SetDefaultExtension(&HSTRING::from(kind.extension))?;
        }
    }
    if let FileAsk::Save(_, name) = what {
        unsafe { dialog.SetFileName(&HSTRING::from(*name))? };
    }
    let start = HSTRING::from(start.as_os_str());
    if let Ok(item) = unsafe { SHCreateItemFromParsingName::<_, _, IShellItem>(&start, None) } {
        let _ = unsafe { dialog.SetFolder(&item) };
    }
    if let Err(e) = unsafe { dialog.Show(owner) } {
        return if e.code() == HRESULT::from_win32(ERROR_CANCELLED.0) { Ok(None) } else { Err(e) };
    }
    let name = unsafe { dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH) }?;
    let path = PathBuf::from(OsString::from_wide(unsafe { name.as_wide() }));
    unsafe { CoTaskMemFree(Some(name.0 as _)) };
    Ok(Some(path))
}
