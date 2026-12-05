//! Auto Quit on Windows. The open windows are the ones Alt+Tab offers, each
//! told to its app as the taskbar groups them: by the AppUserModelID it
//! carries, else by the program showing it, against the program the app's
//! Start menu shortcut starts. An app is quit as its close buttons would quit
//! it: each of its windows is sent WM_CLOSE, so one with unsaved work asks
//! first, and one that lives on in the notification area goes there.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use windows::core::{w, BOOL, GUID, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HWND, LPARAM, PROPERTYKEY, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWM_CLOAKED_SHELL};
use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::SystemInformation::{GetLocalTime, GetTickCount};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, IsWindowEnabled, LASTINPUTINFO};
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::Shell::{IShellItem2, IVirtualDesktopManager, SHCreateItemFromParsingName, VirtualDesktopManager};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, GetAncestor, GetClassNameW, GetForegroundWindow, GetShellWindow, GetWindow, GetWindowLongPtrW,
    GetWindowThreadProcessId, IsWindowVisible, PostMessageW, GA_ROOTOWNER, GWL_EXSTYLE, GW_OWNER, WM_CLOSE,
    WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
};

use super::jump_list::string_property;

pub const SUPPORTED: bool = true;

/// `System.AppUserModel.ID`: the app a window says it belongs to.
const PKEY_APP_ID: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3), pid: 5 };
/// `System.Link.TargetParsingPath`: the program a Start menu shortcut starts.
const PKEY_LINK_TARGET: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xb9b4b3fc_2b51_4a42_b5d8_324146afcf25), pid: 2 };
/// How long the program an app's shortcut starts is taken as known.
const PROGRAM_KEPT: Duration = Duration::from_secs(10 * 60);

#[derive(Debug, Clone, Default, PartialEq)]
pub struct OpenWindow {
    /// Its app's AppsFolder parsing name, as Lummo's app keys are. A window
    /// of an app without a rule has its own AppUserModelID or program here.
    pub app_id: String,
    pub focused: bool,
    pub hwnd: isize,
}

/// Every window Alt+Tab offers, Lummo's own left out; `apps` are the apps
/// with a rule, the ones a window is told to.
pub fn windows(apps: &[String]) -> Option<Vec<OpenWindow>> {
    let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
    let programs = programs(apps);
    let active = unsafe { GetAncestor(GetForegroundWindow(), GA_ROOTOWNER) };
    let mut processes: HashMap<u32, Process> = HashMap::new();
    let mut process = |pid: u32| processes.entry(pid).or_insert_with(|| Process::read(pid)).clone();
    let open = listed()
        .into_iter()
        .map(|hwnd| OpenWindow { app_id: app_of_window(hwnd, apps, &programs, &mut process), focused: hwnd == active, hwnd: hwnd.0 as isize })
        .collect();
    if com {
        unsafe { CoUninitialize() };
    }
    Some(open)
}

/// The app of the window in front, told as [`windows`] tells them: one of
/// `apps` when it is one of them. None when no window is in front.
pub fn foreground_app(apps: &[String]) -> Option<String> {
    let active = unsafe { GetAncestor(GetForegroundWindow(), GA_ROOTOWNER) };
    if active.is_invalid() {
        return None;
    }
    let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
    let app = app_of_window(active, apps, &programs(apps), &mut Process::read);
    if com {
        unsafe { CoUninitialize() };
    }
    Some(app)
}

/// Which app a window is: by the AppUserModelID it carries or its program's,
/// told to one of `apps` where it is one of them, else that ID or the program.
fn app_of_window(hwnd: HWND, apps: &[String], programs: &[Option<String>], process: &mut impl FnMut(u32) -> Process) -> String {
    let shown_by = process(pid_of(hwnd));
    let app_id = window_app_id(hwnd)
        .or(shown_by.app_id)
        // a Store app's frame belongs to ApplicationFrameHost; the app runs the window inside
        .or_else(|| {
            let inside = unsafe { FindWindowExW(Some(hwnd), None, w!("Windows.UI.Core.CoreWindow"), PCWSTR::null()) };
            inside.ok().and_then(|inside| process(pid_of(inside)).app_id)
        })
        .or_else(|| is_folder_window(hwnd).then(|| FILE_EXPLORER.to_string()));
    let app = app_of(apps, programs, app_id.as_deref(), &shown_by.exe).cloned();
    app.or(app_id).unwrap_or(shown_by.exe)
}

/// Which of the apps a window is, much as the taskbar groups windows: by the
/// AppUserModelID it carries, else by the program showing it.
fn app_of<'a>(apps: &'a [String], programs: &[Option<String>], app_id: Option<&str>, exe: &str) -> Option<&'a String> {
    match app_id {
        Some(id) => apps.iter().find(|app| same_app(id, app)),
        None => apps.iter().zip(programs).find(|(_, program)| program.as_deref() == Some(exe)).map(|(app, _)| app),
    }
}

/// A browser's profiles have the browser's ID and their own
/// (`Chrome.UserData.Profile15`) and are the browser; its web apps
/// (`Chrome._crx_…`) are apps of their own.
fn same_app(window: &str, app: &str) -> bool {
    let (Some(start), Some(rest)) = (window.get(..app.len()), window.get(app.len()..)) else { return false };
    start.eq_ignore_ascii_case(app) && (rest.is_empty() || (rest.starts_with('.') && !rest.contains("_crx_")))
}

/// The windows Alt+Tab offers, on any virtual desktop.
fn listed() -> Vec<HWND> {
    unsafe extern "system" fn add(hwnd: HWND, found: LPARAM) -> BOOL {
        if offered(hwnd) {
            unsafe { (*(found.0 as *mut Vec<HWND>)).push(hwnd) };
        }
        true.into()
    }
    let mut found: Vec<HWND> = Vec::new();
    let _ = unsafe { EnumWindows(Some(add), LPARAM(&mut found as *mut Vec<HWND> as isize)) };
    let (me, desktop) = (std::process::id(), unsafe { GetShellWindow() });
    let desktops: Option<IVirtualDesktopManager> = unsafe { CoCreateInstance(&VirtualDesktopManager, None, CLSCTX_ALL) }.ok();
    found.retain(|&hwnd| hwnd != desktop && pid_of(hwnd) != me && !hidden(hwnd, desktops.as_ref()));
    found
}

fn offered(hwnd: HWND) -> bool {
    if !unsafe { IsWindowVisible(hwnd) }.as_bool() {
        return false;
    }
    let style = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
    // dialogs and palettes belong to the window that owns them
    let owned = unsafe { GetWindow(hwnd, GW_OWNER) }.is_ok();
    style & WS_EX_APPWINDOW.0 != 0 || !(owned || style & WS_EX_TOOLWINDOW.0 != 0)
}

/// Visible to Windows but not shown. The shell hides (cloaks) the windows of
/// other virtual desktops, which are open; the frames Store apps leave behind
/// (Settings, the touch keyboard's) are cloaked too, on no desktop.
fn hidden(hwnd: HWND, desktops: Option<&IVirtualDesktopManager>) -> bool {
    let mut cloaked = 0u32;
    let _ = unsafe { DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, (&mut cloaked as *mut u32).cast(), 4) };
    if cloaked == 0 {
        return false;
    }
    let desktop = desktops.and_then(|d| unsafe { d.GetWindowDesktopId(hwnd) }.ok());
    cloaked != DWM_CLOAKED_SHELL || desktop.is_none_or(|id| id == GUID::zeroed())
}

/// File Explorer's app: its windows carry no AppUserModelID, and its Start
/// menu entry starts no program.
const FILE_EXPLORER: &str = "Microsoft.Windows.Explorer";

/// A File Explorer (or Control Panel) window, which the taskbar groups as File Explorer.
fn is_folder_window(hwnd: HWND) -> bool {
    let mut class = [0u16; 32];
    let length = unsafe { GetClassNameW(hwnd, &mut class) } as usize;
    String::from_utf16_lossy(&class[..length]) == "CabinetWClass"
}

fn pid_of(hwnd: HWND) -> u32 {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    pid
}

/// The AppUserModelID a window was given, as the taskbar reads it.
fn window_app_id(hwnd: HWND) -> Option<String> {
    let store: IPropertyStore = unsafe { SHGetPropertyStoreForWindow(hwnd) }.ok()?;
    string_property(&store, &PKEY_APP_ID)
}

#[derive(Clone, Default)]
struct Process {
    /// Its program's path, lowercased.
    exe: String,
    /// A Store (packaged) app's AppUserModelID.
    app_id: Option<String>,
}

impl Process {
    fn read(pid: u32) -> Self {
        let Ok(handle) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }) else {
            return Self::default();
        };
        let mut path = [0u16; 1024];
        let mut length = path.len() as u32;
        let exe = unsafe { QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut length) }
            .map(|()| text(&path[..length as usize]).to_lowercase())
            .unwrap_or_default();
        let mut id = [0u16; 256];
        let mut length = id.len() as u32;
        let app_id = (unsafe { GetApplicationUserModelId(handle, &mut length, Some(PWSTR(id.as_mut_ptr()))) } == ERROR_SUCCESS)
            .then(|| text(&id))
            .filter(|id| !id.is_empty());
        unsafe {
            let _ = CloseHandle(handle);
        }
        Self { exe, app_id }
    }
}

/// UTF-16 up to its terminating NUL.
fn text(wide: &[u16]) -> String {
    String::from_utf16_lossy(&wide[..wide.iter().position(|&c| c == 0).unwrap_or(wide.len())])
}

/// Each app's shortcut program, and when it was looked up.
type Programs = HashMap<String, (Instant, Option<String>)>;
static PROGRAMS: Mutex<Option<Programs>> = Mutex::new(None);

/// The program each app's Start menu shortcut starts, lowercased: None for
/// Store apps, which are told apart by their AppUserModelID.
fn programs(apps: &[String]) -> Vec<Option<String>> {
    let mut guard = PROGRAMS.lock().unwrap_or_else(|e| e.into_inner());
    let known = guard.get_or_insert_with(HashMap::new);
    apps.iter()
        .map(|app| match known.get(app) {
            Some((at, program)) if at.elapsed() < PROGRAM_KEPT => program.clone(),
            _ => {
                let program = shortcut_program(app);
                known.insert(app.clone(), (Instant::now(), program.clone()));
                program
            }
        })
        .collect()
}

fn shortcut_program(app: &str) -> Option<String> {
    let path = HSTRING::from(format!("shell:AppsFolder\\{app}"));
    let item: IShellItem2 = unsafe { SHCreateItemFromParsingName(&path, None) }.ok()?;
    let raw = unsafe { item.GetString(&PKEY_LINK_TARGET) }.ok()?;
    let target = unsafe { raw.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(raw.0 as *const _)) };
    target.map(|t| t.to_lowercase()).filter(|t| t.ends_with(".exe"))
}

/// How long the keyboard and mouse were not touched.
pub fn idle_ms() -> Option<u64> {
    let mut info = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    // both count milliseconds since Windows started, and wrap together
    unsafe { GetLastInputInfo(&mut info) }.as_bool().then(|| u64::from(unsafe { GetTickCount() }.wrapping_sub(info.dwTime)))
}

/// The local time, in minutes since 1970 as the clock on the wall says.
pub fn local_minutes() -> Option<i64> {
    let now = unsafe { GetLocalTime() };
    let days = days_since_1970(i64::from(now.wYear), i64::from(now.wMonth), i64::from(now.wDay));
    Some(days * 24 * 60 + i64::from(now.wHour) * 60 + i64::from(now.wMinute))
}

/// Days from 1970-01-01 to a date of the Gregorian calendar.
fn days_since_1970(year: i64, month: i64, day: i64) -> i64 {
    // counted from March, so the leap day ends the year
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year - era * 400;
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}

/// Closes the app's windows, as their close buttons would.
pub fn quit(app_id: &str, windows: &[OpenWindow], _start: Option<&str>) -> Result<(), String> {
    let mine: Vec<HWND> =
        windows.iter().filter(|w| w.app_id == app_id).map(|w| HWND(w.hwnd as *mut core::ffi::c_void)).collect();
    if mine.is_empty() {
        return Err("none of its windows is open".into());
    }
    // a window its own dialog has disabled is asking something: left to that
    let free: Vec<HWND> = mine.into_iter().filter(|&hwnd| unsafe { IsWindowEnabled(hwnd) }.as_bool()).collect();
    if free.is_empty() {
        return Err("it is waiting for an answer".into());
    }
    let mut failed = None;
    let mut closed = 0;
    for hwnd in free {
        match unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) } {
            Ok(()) => closed += 1,
            // an app run as administrator does not take messages from Lummo
            Err(e) => failed = Some(e.message()),
        }
    }
    if closed > 0 {
        Ok(())
    } else {
        Err(failed.unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_are_told_to_their_app_as_the_taskbar_groups_them() {
        let apps = ["Chrome".to_string(), "{6D809377-6AF0-444B-8957-A3773F02200E}\\Notepad++\\notepad++.exe".to_string()];
        let programs = [
            Some(r"c:\program files\google\chrome\application\chrome.exe".to_string()),
            Some(r"c:\program files\notepad++\notepad++.exe".to_string()),
        ];
        let chrome = r"c:\program files\google\chrome\application\chrome.exe";
        assert_eq!(app_of(&apps, &programs, Some("chrome"), chrome), Some(&apps[0]));
        assert_eq!(app_of(&apps, &programs, None, chrome), Some(&apps[0]));
        // a profile's windows are Chrome's; a web app Chrome shows is an app of its own
        assert_eq!(app_of(&apps, &programs, Some("Chrome.UserData.Profile15"), chrome), Some(&apps[0]));
        assert_eq!(app_of(&apps, &programs, Some("Chrome._crx_abcdef"), chrome), None);
        assert_eq!(app_of(&apps, &programs, Some("Chrome._crx_abcdef.UserData.Profile15"), chrome), None);
        assert_eq!(app_of(&apps, &programs, Some("ChromeCanary"), chrome), None);
        assert_eq!(app_of(&apps, &programs, None, r"c:\program files\notepad++\notepad++.exe"), Some(&apps[1]));
        assert_eq!(app_of(&apps, &programs, None, r"c:\windows\notepad.exe"), None);
        let calculator = ["Microsoft.WindowsCalculator_8wekyb3d8bbwe!App".to_string()];
        assert_eq!(app_of(&calculator, &[None], Some("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"), ""), Some(&calculator[0]));
        assert_eq!(app_of(&calculator, &[None], None, ""), None);
    }

    #[test]
    fn dates_are_counted_in_days_since_1970() {
        assert_eq!(days_since_1970(1970, 1, 1), 0);
        assert_eq!(days_since_1970(1969, 12, 31), -1);
        assert_eq!(days_since_1970(2000, 3, 1), 11_017);
        assert_eq!(days_since_1970(2024, 2, 29), 19_782);
        assert_eq!(days_since_1970(2024, 3, 1), 19_783);
        assert_eq!(days_since_1970(2026, 12, 31) + 1, days_since_1970(2027, 1, 1));
    }

    #[test]
    #[ignore = "reads the real desktop"]
    fn lists_the_open_windows() {
        let apps = [
            "Chrome".to_string(),
            "Microsoft.VisualStudioCode".to_string(),
            FILE_EXPLORER.to_string(),
            "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App".to_string(),
        ];
        println!("{:#?}", windows(&apps));
        println!("idle {:?} ms, local {:?}", idle_ms(), local_minutes());
    }
}
