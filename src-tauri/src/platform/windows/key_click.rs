//! Key Click on Windows.
//!
//! UI Automation, which Narrator reads too, lists what can be clicked in the
//! foreground window and in the menus and popups of its own in front of it.
//! A layered window over them shows the labels: it lets clicks through and is
//! never activated, so the window keeps the keyboard focus. While the labels
//! are shown, a low-level keyboard hook reads the letters typed and keeps
//! them from the app, and a mouse hook ends Key Click at the first click or
//! turn of the wheel. Both hooks are there only while the labels are.
//!
//! The click is a real one, in the middle of the thing chosen, as a person
//! would click it; the pointer then goes back where it was.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::mem::ManuallyDrop;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use windows::core::{w, BOOL};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, VARIANT_FALSE, VARIANT_TRUE, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreatePen, CreateSolidBrush, DeleteDC,
    DeleteObject, EndPaint, FillRect, GetTextExtentPoint32W, InvalidateRect, RoundRect, SelectObject, SetBkMode,
    SetTextColor, TextOutW, UpdateWindow, ANTIALIASED_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, FW_BOLD, HDC,
    HGDIOBJ, OUT_DEFAULT_PRECIS, PAINTSTRUCT, PS_SOLID, SRCCOPY, TRANSPARENT,
};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Variant::{VARIANT, VARIANT_0, VARIANT_0_0, VARIANT_0_0_0, VT_BOOL, VT_I4};
use windows::Win32::UI::Accessibility::{
    AutomationElementMode_None, CUIAutomation8, IUIAutomation, IUIAutomation2, IUIAutomationCacheRequest,
    IUIAutomationCondition, TreeScope_Descendants, UIA_BoundingRectanglePropertyId, UIA_ButtonControlTypeId,
    UIA_CheckBoxControlTypeId, UIA_ComboBoxControlTypeId, UIA_ControlTypePropertyId, UIA_DataItemControlTypeId,
    UIA_EditControlTypeId, UIA_HyperlinkControlTypeId, UIA_IsEnabledPropertyId,
    UIA_IsExpandCollapsePatternAvailablePropertyId, UIA_IsInvokePatternAvailablePropertyId, UIA_IsOffscreenPropertyId,
    UIA_IsSelectionItemPatternAvailablePropertyId, UIA_IsTogglePatternAvailablePropertyId, UIA_ListItemControlTypeId,
    UIA_MenuItemControlTypeId, UIA_RadioButtonControlTypeId, UIA_SplitButtonControlTypeId, UIA_TabItemControlTypeId,
    UIA_TreeItemControlTypeId, UIA_CONTROLTYPE_ID, UIA_PROPERTY_ID,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
    MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEINPUT, MOUSE_EVENT_FLAGS, VIRTUAL_KEY, VK_BACK, VK_CAPITAL,
    VK_CONTROL, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MENU, VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, CreateWindowExW, DefWindowProcW, DispatchMessageW, EnumWindows, GetAncestor, GetClassNameW,
    GetCursorPos, GetForegroundWindow, GetMessageW, GetSystemMetrics, GetWindowRect, GetWindowThreadProcessId,
    IsWindowVisible, KillTimer, PostMessageW, RegisterClassW, SetCursorPos, SetLayeredWindowAttributes, SetTimer,
    SetWindowPos, SetWindowsHookExW, ShowWindow, TranslateMessage, UnhookWindowsHookEx, GA_ROOT, GA_ROOTOWNER,
    HC_ACTION, HHOOK, HWND_TOPMOST, KBDLLHOOKSTRUCT, LLKHF_UP, LWA_COLORKEY, MSG, MSLLHOOKSTRUCT, SM_CXVIRTUALSCREEN,
    SM_CYVIRTUALSCREEN, SM_SWAPBUTTON, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE,
    WH_KEYBOARD_LL, WH_MOUSE_LL, WM_APP, WM_ERASEBKGND, WM_LBUTTONDOWN, WM_MBUTTONDOWN, WM_MOUSEHWHEEL, WM_MOUSEWHEEL,
    WM_PAINT, WM_RBUTTONDOWN, WM_TIMER, WM_XBUTTONDOWN, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

use crate::capslock::geometry::Rect;
use crate::key_click::{self, Press, Session, Step};

pub fn supported() -> bool {
    true
}

/// A new set of labels to show (`WPARAM` 0).
const WM_SHOW: u32 = WM_APP + 0x51;
/// The label of a thing was typed: `WPARAM` its index, `LPARAM` 1 for a right click.
const WM_CHOSEN: u32 = WM_APP + 0x52;
/// Key Click ends without a click.
const WM_LEAVE: u32 = WM_APP + 0x53;
const WATCH_TIMER: usize = 1;
const WATCH_EVERY_MS: u32 = 100;
/// How long "Nothing to click here" is shown.
const MESSAGE_FOR: Duration = Duration::from_millis(1400);

/// UI Automation waits this long for an app before it gives up on it.
const CONNECTION_TIMEOUT_MS: u32 = 2000;
const TRANSACTION_TIMEOUT_MS: u32 = 5000;

/// Marks Lummo's own click (`dwExtraInfo`), which the mouse hook lets be.
const OWN_CLICK: usize = 0x4C75_4B43;

/// The colour that is not drawn: the window shows what is behind it there.
const SEE_THROUGH: COLORREF = rgb(255, 0, 255);
const LABEL: COLORREF = rgb(255, 214, 64);
const LABEL_EDGE: COLORREF = rgb(176, 132, 0);
const TEXT: COLORREF = rgb(26, 20, 0);
/// The letters already typed of a label.
const TYPED: COLORREF = rgb(150, 112, 0);

const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF(r as u32 | (g as u32) << 8 | (b as u32) << 16)
}

/// What is shown: the labels of `places`, or `message` where there is nothing to click.
struct Labels {
    /// The foreground window (as a number, to cross threads): Key Click ends
    /// when another one comes to the front.
    window: isize,
    /// Where the labels are shown, on the screen.
    area: Rect,
    places: Vec<Rect>,
    /// The window's scale (1.0 at 96 dpi).
    scale: f32,
    message: Option<&'static str>,
}

struct Overlay {
    hwnd: isize,
    tx: Mutex<Sender<Labels>>,
}

static OVERLAY: OnceLock<Result<Overlay, String>> = OnceLock::new();

fn overlay() -> Result<&'static Overlay, String> {
    OVERLAY.get_or_init(start).as_ref().map_err(Clone::clone)
}

/// Labels what can be clicked in the window in front.
pub fn show() -> Result<(), String> {
    let overlay = overlay()?;
    // UI Automation needs COM on this thread; S_FALSE (already initialised) is fine
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let foreground = unsafe { GetForegroundWindow() };
    if foreground.is_invalid() || foreground.0 as isize == overlay.hwnd {
        return Err("no window is in front".into());
    }
    let started = Instant::now();
    let find_now = || unsafe { find(foreground) }.map_err(|e| format!("UI Automation failed: {e}"));
    let mut labels = find_now()?;
    let window = HWND(labels.window as *mut _);
    if class_of(window) == CHROMIUM && !warmed(labels.window) {
        // its first answer has little in it: ask again until the answer stops growing
        for _ in 0..WARM_TRIES {
            std::thread::sleep(WARM_WAIT);
            let again = find_now()?;
            let grew = again.places.len() > labels.places.len();
            labels = again;
            if !grew {
                break;
            }
        }
    }
    log::info!("Key Click: {} things to click, found in {} ms", labels.places.len(), started.elapsed().as_millis());
    overlay.tx.lock().unwrap_or_else(|e| e.into_inner()).send(labels).map_err(|e| e.to_string())?;
    unsafe { PostMessageW(Some(HWND(overlay.hwnd as *mut _)), WM_SHOW, WPARAM(0), LPARAM(0)) }.map_err(|e| e.to_string())
}

// ---------------------------------------------------------------- finding

/// The windows of Chromium: Chrome, Edge, and apps made with Electron such as
/// VS Code. Chromium builds what UI Automation reads only once something
/// asks for it, so a window's first answer has little in it.
const CHROMIUM: &str = "Chrome_WidgetWin_1";
const WARM_TRIES: usize = 4;
const WARM_WAIT: Duration = Duration::from_millis(250);
/// The Chromium windows already asked, which answer in full.
static WARM: Mutex<Vec<isize>> = Mutex::new(Vec::new());

/// Whether `window` was asked before; it counts as asked from now on.
fn warmed(window: isize) -> bool {
    let mut warm = WARM.lock().unwrap_or_else(|e| e.into_inner());
    if warm.contains(&window) {
        return true;
    }
    // closed windows' numbers are not worth keeping for ever
    if warm.len() >= 64 {
        warm.remove(0);
    }
    warm.push(window);
    false
}

fn automation() -> windows::core::Result<IUIAutomation> {
    let automation: IUIAutomation = unsafe { CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER) }?;
    if let Ok(timeouts) = windows::core::Interface::cast::<IUIAutomation2>(&automation) {
        let _ = unsafe { timeouts.SetConnectionTimeout(CONNECTION_TIMEOUT_MS) };
        let _ = unsafe { timeouts.SetTransactionTimeout(TRANSACTION_TIMEOUT_MS) };
    }
    Ok(automation)
}

/// The things to label in `foreground` and in front of it.
unsafe fn find(foreground: HWND) -> windows::core::Result<Labels> {
    let automation = automation()?;
    let condition = clickable(&automation)?;
    let cache = automation.CreateCacheRequest()?;
    cache.AddProperty(UIA_BoundingRectanglePropertyId)?;
    // only the rectangles are wanted, not the elements themselves
    cache.SetAutomationElementMode(AutomationElementMode_None)?;

    let screen = virtual_screen();
    let root = GetAncestor(foreground, GA_ROOT);
    let root = if root.is_invalid() { foreground } else { root };
    // the menus and popups in front first: what they cover of the window has no label
    let mut windows = in_front_of(root);
    windows.push(root);
    let mut covered: Vec<Rect> = Vec::new();
    let mut places = Vec::new();
    let mut area: Option<Rect> = None;
    for window in windows {
        let Some(frame) = frame(window).and_then(|f| key_click::clip(&f, &screen)) else { continue };
        for place in places_in(&automation, &condition, &cache, window) {
            let Some(seen) = key_click::clip(&place, &frame) else { continue };
            let (x, y) = key_click::click_point(&seen);
            if !covered.iter().any(|c| c.contains(x, y)) {
                places.push(seen);
            }
        }
        area = Some(area.map_or(frame, |a| key_click::union(&a, &frame)));
        covered.push(frame);
    }
    let places = key_click::arrange(places);
    let area = area.unwrap_or(screen);
    let dpi = GetDpiForWindow(root);
    let scale = if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 };
    let message = places.is_empty().then_some("Nothing to click here");
    Ok(Labels { window: root.0 as isize, area, places, scale, message })
}

/// What can be clicked, shown and turned on: anything that can be invoked,
/// toggled, selected or opened, and the kinds of control that are clicked
/// even where the app does not say so (fields, links, list items).
unsafe fn clickable(automation: &IUIAutomation) -> windows::core::Result<IUIAutomationCondition> {
    let property = |id: UIA_PROPERTY_ID, on: bool| automation.CreatePropertyCondition(id, &boolean(on)).map(Some);
    let control = |id: UIA_CONTROLTYPE_ID| automation.CreatePropertyCondition(UIA_ControlTypePropertyId, &number(id.0)).map(Some);
    let any = [
        property(UIA_IsInvokePatternAvailablePropertyId, true)?,
        property(UIA_IsTogglePatternAvailablePropertyId, true)?,
        property(UIA_IsSelectionItemPatternAvailablePropertyId, true)?,
        property(UIA_IsExpandCollapsePatternAvailablePropertyId, true)?,
        control(UIA_ButtonControlTypeId)?,
        control(UIA_SplitButtonControlTypeId)?,
        control(UIA_HyperlinkControlTypeId)?,
        control(UIA_EditControlTypeId)?,
        control(UIA_CheckBoxControlTypeId)?,
        control(UIA_RadioButtonControlTypeId)?,
        control(UIA_ComboBoxControlTypeId)?,
        control(UIA_MenuItemControlTypeId)?,
        control(UIA_TabItemControlTypeId)?,
        control(UIA_ListItemControlTypeId)?,
        control(UIA_TreeItemControlTypeId)?,
        control(UIA_DataItemControlTypeId)?,
    ];
    let any = automation.CreateOrConditionFromNativeArray(&any)?;
    automation.CreateAndConditionFromNativeArray(&[
        Some(any),
        property(UIA_IsOffscreenPropertyId, false)?,
        property(UIA_IsEnabledPropertyId, true)?,
    ])
}

/// The screen rectangles of what can be clicked in `window`.
unsafe fn places_in(
    automation: &IUIAutomation,
    condition: &IUIAutomationCondition,
    cache: &IUIAutomationCacheRequest,
    window: HWND,
) -> Vec<Rect> {
    let Ok(root) = automation.ElementFromHandle(window) else { return Vec::new() };
    let found = match root.FindAllBuildCache(TreeScope_Descendants, condition, cache) {
        Ok(found) => found,
        Err(e) => {
            log::debug!("Key Click: UI Automation could not search a window: {e}");
            return Vec::new();
        }
    };
    let count = found.Length().unwrap_or(0);
    (0..count)
        .filter_map(|i| found.GetElement(i).ok())
        .filter_map(|element| element.CachedBoundingRectangle().ok())
        .map(rect)
        .collect()
}

/// The visible windows of the same app in front of `root`, front first:
/// its menus, and the popups it owns (a browser's menu, a list that dropped
/// down). Windows of other apps in front, such as the taskbar, are left out.
unsafe fn in_front_of(root: HWND) -> Vec<HWND> {
    let mut all: Vec<HWND> = Vec::new();
    // top-level windows from the top of the order down
    let _ = EnumWindows(Some(collect), LPARAM(&mut all as *mut Vec<HWND> as isize));
    let mut app = 0u32;
    GetWindowThreadProcessId(root, Some(&mut app));
    let owner = GetAncestor(root, GA_ROOTOWNER);
    let ours = overlay().map(|o| o.hwnd).unwrap_or_default();
    all.into_iter()
        .take_while(|w| *w != root)
        .filter(|w| w.0 as isize != ours && IsWindowVisible(*w).as_bool() && !cloaked(*w))
        .filter(|w| {
            let mut process = 0u32;
            GetWindowThreadProcessId(*w, Some(&mut process));
            process == app && (GetAncestor(*w, GA_ROOTOWNER) == owner || class_of(*w) == "#32768")
        })
        .collect()
}

unsafe extern "system" fn collect(window: HWND, all: LPARAM) -> BOOL {
    // SAFETY: `all` is the vector `in_front_of` passes, alive during EnumWindows
    let all = unsafe { &mut *(all.0 as *mut Vec<HWND>) };
    all.push(window);
    BOOL(1)
}

fn class_of(window: HWND) -> String {
    let mut class = [0u16; 32];
    let len = unsafe { GetClassNameW(window, &mut class) }.max(0) as usize;
    String::from_utf16_lossy(&class[..len])
}

/// Windows that are there but not shown (another desktop's, a suspended app's).
fn cloaked(window: HWND) -> bool {
    let mut cloaked = 0u32;
    let size = std::mem::size_of::<u32>() as u32;
    unsafe { DwmGetWindowAttribute(window, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut _, size) }.is_ok() && cloaked != 0
}

/// The window's frame as it is seen, without the invisible borders for resizing.
fn frame(window: HWND) -> Option<Rect> {
    let mut bounds = RECT::default();
    let size = std::mem::size_of::<RECT>() as u32;
    let seen = unsafe { DwmGetWindowAttribute(window, DWMWA_EXTENDED_FRAME_BOUNDS, &mut bounds as *mut RECT as *mut _, size) };
    if seen.is_err() {
        unsafe { GetWindowRect(window, &mut bounds) }.ok()?;
    }
    let frame = rect(bounds);
    (frame.width > 0 && frame.height > 0).then_some(frame)
}

fn virtual_screen() -> Rect {
    unsafe {
        Rect {
            x: GetSystemMetrics(SM_XVIRTUALSCREEN),
            y: GetSystemMetrics(SM_YVIRTUALSCREEN),
            width: GetSystemMetrics(SM_CXVIRTUALSCREEN),
            height: GetSystemMetrics(SM_CYVIRTUALSCREEN),
        }
    }
}

fn rect(r: RECT) -> Rect {
    Rect { x: r.left, y: r.top, width: r.right - r.left, height: r.bottom - r.top }
}

fn boolean(on: bool) -> VARIANT {
    variant(VT_BOOL, VARIANT_0_0_0 { boolVal: if on { VARIANT_TRUE } else { VARIANT_FALSE } })
}

fn number(value: i32) -> VARIANT {
    variant(VT_I4, VARIANT_0_0_0 { lVal: value })
}

fn variant(vt: windows::Win32::System::Variant::VARENUM, value: VARIANT_0_0_0) -> VARIANT {
    VARIANT { Anonymous: VARIANT_0 { Anonymous: ManuallyDrop::new(VARIANT_0_0 { vt, Anonymous: value, ..Default::default() }) } }
}

// ---------------------------------------------------------------- showing

/// What the overlay's thread shows now.
struct Shown {
    window: HWND,
    area: Rect,
    places: Vec<Rect>,
    session: Session,
    scale: f32,
    message: Option<&'static str>,
    /// The last key typed, or when the labels came.
    since: Instant,
    /// Keys held down when the labels came, such as the hotkey's: their
    /// repeats are not presses.
    held: HashSet<u32>,
    /// Keys whose press Key Click kept from the app: their release is kept too.
    kept: HashSet<u32>,
}

thread_local! {
    static SHOWN: RefCell<Option<Shown>> = const { RefCell::new(None) };
    static HOOKS: RefCell<Vec<HHOOK>> = const { RefCell::new(Vec::new()) };
    static WINDOW: Cell<isize> = const { Cell::new(0) };
}

fn start() -> Result<Overlay, String> {
    let (tx, rx) = mpsc::channel::<Labels>();
    let (ready_tx, ready_rx) = mpsc::channel::<Result<isize, String>>();
    std::thread::Builder::new()
        .name("lummo-key-click".into())
        .spawn(move || unsafe {
            match create_window() {
                Ok(hwnd) => {
                    WINDOW.set(hwnd.0 as isize);
                    let _ = ready_tx.send(Ok(hwnd.0 as isize));
                    run(rx);
                }
                Err(e) => {
                    let _ = ready_tx.send(Err(e));
                }
            }
        })
        .map_err(|e| e.to_string())?;
    let hwnd = ready_rx.recv().map_err(|e| e.to_string())??;
    Ok(Overlay { hwnd, tx: Mutex::new(tx) })
}

unsafe fn create_window() -> Result<HWND, String> {
    let instance = GetModuleHandleW(None).map_err(|e| e.to_string())?;
    let class = WNDCLASSW {
        lpfnWndProc: Some(wndproc),
        hInstance: instance.into(),
        lpszClassName: w!("LummoKeyClick"),
        ..Default::default()
    };
    RegisterClassW(&class);
    let hwnd = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
        w!("LummoKeyClick"),
        w!("Lummo Key Click"),
        WS_POPUP,
        0,
        0,
        1,
        1,
        None,
        None,
        Some(instance.into()),
        None,
    )
    .map_err(|e| format!("CreateWindowExW failed: {e}"))?;
    SetLayeredWindowAttributes(hwnd, SEE_THROUGH, 255, LWA_COLORKEY).map_err(|e| e.to_string())?;
    Ok(hwnd)
}

fn run(rx: Receiver<Labels>) {
    let mut msg = MSG::default();
    while unsafe { GetMessageW(&mut msg, None, 0, 0) }.0 > 0 {
        if msg.message == WM_SHOW {
            // only the newest: an older one is of a window as it was
            if let Some(labels) = rx.try_iter().last() {
                begin(msg.hwnd, labels);
            }
            continue;
        }
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

fn this_window() -> HWND {
    HWND(WINDOW.get() as *mut _)
}

/// Shows `labels` over their window, and starts reading the keyboard.
fn begin(hwnd: HWND, labels: Labels) {
    end();
    let letters: Vec<char> = key_click::LETTERS.chars().collect();
    let names = key_click::labels(labels.places.len(), &letters);
    let held = (1u32..=254).filter(|vk| unsafe { GetAsyncKeyState(*vk as i32) } < 0).collect();
    let hooks = labels.message.is_none();
    let area = labels.area;
    SHOWN.with_borrow_mut(|shown| {
        *shown = Some(Shown {
            window: HWND(labels.window as *mut _),
            area,
            places: labels.places,
            session: Session::new(names),
            scale: labels.scale,
            message: labels.message,
            since: Instant::now(),
            held,
            kept: HashSet::new(),
        });
    });
    if hooks && !hook() {
        end();
        return;
    }
    unsafe {
        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), area.x, area.y, area.width, area.height, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        let _ = InvalidateRect(Some(hwnd), None, false);
        let _ = UpdateWindow(hwnd);
        SetTimer(Some(hwnd), WATCH_TIMER, WATCH_EVERY_MS, None);
    }
}

/// Hides the labels and lets the keyboard and mouse be.
fn end() {
    unhook();
    let hwnd = this_window();
    let was = SHOWN.with_borrow_mut(Option::take).is_some();
    if was {
        unsafe {
            let _ = KillTimer(Some(hwnd), WATCH_TIMER);
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
    }
}

fn hook() -> bool {
    let module = unsafe { GetModuleHandleW(None) }.ok().map(|m| m.into());
    let keyboard = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_keyboard), module, 0) };
    let mouse = unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(on_mouse), module, 0) };
    let ok = keyboard.is_ok() && mouse.is_ok();
    HOOKS.with_borrow_mut(|hooks| hooks.extend(keyboard.iter().chain(mouse.iter()).copied()));
    if !ok {
        log::warn!("Key Click could not watch the keyboard: {:?} {:?}", keyboard.err(), mouse.err());
    }
    ok
}

fn unhook() {
    for hook in HOOKS.with_borrow_mut(std::mem::take) {
        let _ = unsafe { UnhookWindowsHookEx(hook) };
    }
}

fn post(message: u32, wparam: usize, lparam: isize) {
    let _ = unsafe { PostMessageW(Some(this_window()), message, WPARAM(wparam), LPARAM(lparam)) };
}

fn is_modifier(vk: u32) -> bool {
    [VK_SHIFT, VK_LSHIFT, VK_RSHIFT, VK_CONTROL, VK_LCONTROL, VK_RCONTROL, VK_MENU, VK_LMENU, VK_RMENU, VK_LWIN, VK_RWIN, VK_CAPITAL]
        .iter()
        .any(|k| k.0 as u32 == vk)
}

fn is_down(key: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(key.0 as i32) < 0 }
}

/// Whether to keep the key from the app. Modifiers always go through, so
/// Shift can be held for a right click and the app never sees one stuck.
fn on_key(info: &KBDLLHOOKSTRUCT) -> bool {
    let vk = info.vkCode;
    if is_modifier(vk) {
        return false;
    }
    let up = info.flags.contains(LLKHF_UP);
    let step = SHOWN.with(|cell| {
        let Ok(mut shown) = cell.try_borrow_mut() else { return None };
        let shown = shown.as_mut()?;
        if up {
            shown.held.remove(&vk);
            return Some((shown.kept.remove(&vk), None));
        }
        if shown.held.contains(&vk) {
            // held since before the labels came: the hotkey, repeating
            return Some((true, None));
        }
        shown.kept.insert(vk);
        shown.since = Instant::now();
        let press = match vk {
            0x41..=0x5A => Press::Letter(char::from(vk as u8).to_ascii_lowercase()),
            v if v == VK_BACK.0 as u32 => Press::Backspace,
            _ => Press::Leave,
        };
        Some((true, Some(shown.session.press(press))))
    });
    let Some((keep, step)) = step else { return false };
    match step {
        Some(Step::Narrowed) => unsafe {
            let _ = InvalidateRect(Some(this_window()), None, false);
        },
        Some(Step::Chosen(i)) => post(WM_CHOSEN, i, isize::from(is_down(VK_SHIFT))),
        Some(Step::Left) => post(WM_LEAVE, 0, 0),
        Some(Step::Ignored) | None => {}
    }
    keep
}

unsafe extern "system" fn on_keyboard(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // SAFETY: for WH_KEYBOARD_LL with HC_ACTION, lparam points to a KBDLLHOOKSTRUCT
        let info = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        if on_key(info) {
            return LRESULT(1);
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

/// A click or a turn of the wheel anywhere ends Key Click; it goes through.
unsafe extern "system" fn on_mouse(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // SAFETY: for WH_MOUSE_LL with HC_ACTION, lparam points to a MSLLHOOKSTRUCT
        let info = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
        let pressed = [WM_LBUTTONDOWN, WM_RBUTTONDOWN, WM_MBUTTONDOWN, WM_XBUTTONDOWN, WM_MOUSEWHEEL, WM_MOUSEHWHEEL]
            .contains(&(wparam.0 as u32));
        if pressed && info.dwExtraInfo != OWN_CLICK {
            post(WM_LEAVE, 0, 0);
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            paint(hwnd);
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_TIMER if wparam.0 == WATCH_TIMER => {
            watch();
            LRESULT(0)
        }
        WM_CHOSEN => {
            let place = SHOWN.with_borrow(|shown| shown.as_ref().and_then(|s| s.places.get(wparam.0).copied()));
            end();
            if let Some(place) = place {
                let right = lparam.0 != 0;
                std::thread::spawn(move || click(key_click::click_point(&place), right));
            }
            LRESULT(0)
        }
        WM_LEAVE => {
            end();
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// Ends Key Click when its window is no longer in front, when nothing was
/// typed for a while, or when the message has been read.
fn watch() {
    let over = SHOWN.with_borrow(|shown| {
        let Some(shown) = shown else { return false };
        let elapsed = shown.since.elapsed();
        let front = unsafe { GetAncestor(GetForegroundWindow(), GA_ROOT) };
        (shown.message.is_some() && elapsed > MESSAGE_FOR) || elapsed > key_click::IDLE || front != shown.window
    });
    if over {
        end();
    }
}

// ---------------------------------------------------------------- drawing

fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let dc = unsafe { BeginPaint(hwnd, &mut ps) };
    SHOWN.with(|cell| {
        if let Ok(shown) = cell.try_borrow() {
            if let Some(shown) = shown.as_ref() {
                unsafe { draw(dc, shown) };
            }
        }
    });
    unsafe {
        let _ = EndPaint(hwnd, &ps);
    }
}

/// Draws into a bitmap first, then all at once, so nothing flickers.
unsafe fn draw(dc: HDC, shown: &Shown) {
    let (width, height) = (shown.area.width, shown.area.height);
    let memory = CreateCompatibleDC(Some(dc));
    let bitmap = CreateCompatibleBitmap(dc, width, height);
    let old_bitmap = SelectObject(memory, HGDIOBJ(bitmap.0));
    let clear = CreateSolidBrush(SEE_THROUGH);
    FillRect(memory, &RECT { left: 0, top: 0, right: width, bottom: height }, clear);
    let _ = DeleteObject(HGDIOBJ(clear.0));

    let s = |v: f32| (v * shown.scale).round() as i32;
    let size = if shown.message.is_some() { 15.0 } else { 12.5 };
    let font = CreateFontW(
        -s(size),
        0,
        0,
        0,
        FW_BOLD.0 as i32,
        0,
        0,
        0,
        DEFAULT_CHARSET,
        OUT_DEFAULT_PRECIS,
        CLIP_DEFAULT_PRECIS,
        ANTIALIASED_QUALITY,
        0,
        w!("Segoe UI"),
    );
    let pen = CreatePen(PS_SOLID, s(1.0).max(1), LABEL_EDGE);
    let fill = CreateSolidBrush(LABEL);
    let old_font = SelectObject(memory, HGDIOBJ(font.0));
    let old_pen = SelectObject(memory, HGDIOBJ(pen.0));
    let old_fill = SelectObject(memory, HGDIOBJ(fill.0));
    SetBkMode(memory, TRANSPARENT);

    let (pad_x, pad_y, round) = (s(4.0), s(1.0), s(6.0));
    let local = Rect { x: 0, y: 0, width, height };
    let measure = |text: &[u16]| {
        let mut size = SIZE::default();
        let _ = GetTextExtentPoint32W(memory, text, &mut size);
        size
    };
    if let Some(message) = shown.message {
        let text: Vec<u16> = message.encode_utf16().collect();
        let size = measure(&text);
        let (w, h) = (size.cx + s(14.0) * 2, size.cy + s(8.0) * 2);
        let (x, y) = ((width - w) / 2, (height - h) / 2);
        let _ = RoundRect(memory, x, y, x + w, y + h, s(10.0), s(10.0));
        SetTextColor(memory, TEXT);
        let _ = TextOutW(memory, x + s(14.0), y + s(8.0), &text);
    } else {
        let typed: Vec<u16> = shown.session.typed().to_uppercase().encode_utf16().collect();
        for (i, place) in shown.places.iter().enumerate() {
            if !shown.session.matches(i) {
                continue;
            }
            let Some(label) = shown.session.labels().get(i) else { continue };
            let text: Vec<u16> = label.to_uppercase().encode_utf16().collect();
            let size = measure(&text);
            let (w, h) = (size.cx + pad_x * 2, size.cy + pad_y * 2);
            let place = Rect { x: place.x - shown.area.x, y: place.y - shown.area.y, ..*place };
            let (x, y) = key_click::label_at(&place, w, h, &local);
            let _ = RoundRect(memory, x, y, x + w, y + h, round, round);
            let (done, rest) = text.split_at(typed.len().min(text.len()));
            SetTextColor(memory, TYPED);
            let _ = TextOutW(memory, x + pad_x, y + pad_y, done);
            SetTextColor(memory, TEXT);
            let _ = TextOutW(memory, x + pad_x + measure(done).cx, y + pad_y, rest);
        }
    }

    let _ = BitBlt(dc, 0, 0, width, height, Some(memory), 0, 0, SRCCOPY);
    SelectObject(memory, old_font);
    SelectObject(memory, old_pen);
    SelectObject(memory, old_fill);
    SelectObject(memory, old_bitmap);
    let _ = DeleteObject(HGDIOBJ(font.0));
    let _ = DeleteObject(HGDIOBJ(pen.0));
    let _ = DeleteObject(HGDIOBJ(fill.0));
    let _ = DeleteObject(HGDIOBJ(bitmap.0));
    let _ = DeleteDC(memory);
}

// ---------------------------------------------------------------- clicking

/// Clicks at (`x`, `y`) on the screen, then puts the pointer back.
fn click((x, y): (i32, i32), right: bool) {
    let mut before = POINT::default();
    let had = unsafe { GetCursorPos(&mut before) }.is_ok();
    if unsafe { SetCursorPos(x, y) }.is_err() {
        log::warn!("Key Click could not move the pointer");
        return;
    }
    // the app sees the pointer arrive before the button goes down, as with a hand on the mouse
    std::thread::sleep(Duration::from_millis(15));
    // with the buttons swapped (for the left hand), the physical buttons are sent
    let swapped = unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0;
    let (down, up) = if right != swapped {
        (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP)
    } else {
        (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP)
    };
    let button = |flags: MOUSE_EVENT_FLAGS| INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 { mi: MOUSEINPUT { dx: 0, dy: 0, mouseData: 0, dwFlags: flags, time: 0, dwExtraInfo: OWN_CLICK } },
    };
    let sent = unsafe { SendInput(&[button(down), button(up)], std::mem::size_of::<INPUT>() as i32) };
    if sent != 2 {
        log::warn!("Key Click's click was not sent (the window may run as administrator)");
    }
    std::thread::sleep(Duration::from_millis(40));
    if had {
        let _ = unsafe { SetCursorPos(before.x, before.y) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
    use windows::Win32::UI::WindowsAndMessaging::{
        DestroyWindow, PostQuitMessage, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLOSE, WS_CHILD, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
    };

    fn key(vk: u32, up: bool) -> KBDLLHOOKSTRUCT {
        let flags = if up { LLKHF_UP } else { Default::default() };
        KBDLLHOOKSTRUCT { vkCode: vk, flags, ..Default::default() }
    }

    fn showing(count: usize, held: &[u32]) {
        let letters: Vec<char> = key_click::LETTERS.chars().collect();
        SHOWN.with_borrow_mut(|shown| {
            *shown = Some(Shown {
                window: HWND::default(),
                area: Rect { x: 0, y: 0, width: 100, height: 100 },
                places: vec![Rect { x: 0, y: 0, width: 10, height: 10 }; count],
                session: Session::new(key_click::labels(count, &letters)),
                scale: 1.0,
                message: None,
                since: Instant::now(),
                held: held.iter().copied().collect(),
                kept: HashSet::new(),
            })
        });
    }

    fn typed() -> String {
        SHOWN.with_borrow(|shown| shown.as_ref().map(|s| s.session.typed().to_string()).unwrap_or_default())
    }

    #[test]
    fn keys_are_kept_from_the_app_only_while_labels_are_shown() {
        // nothing shown: everything goes through
        assert!(!on_key(&key(0x53, false)));
        // 30 labels: "s" alone is not one, so it narrows them down
        showing(30, &[]);
        assert!(on_key(&key(0x53, false)), "a letter of a label");
        assert_eq!(typed(), "s");
        assert!(on_key(&key(0x53, true)), "and its release");
        assert!(!on_key(&key(VK_LSHIFT.0 as u32, false)), "Shift goes through, for a right click");
        assert!(!on_key(&key(VK_LSHIFT.0 as u32, true)));
        assert!(on_key(&key(VK_BACK.0 as u32, false)));
        assert_eq!(typed(), "");
        assert!(on_key(&key(VK_ESCAPE.0 as u32, false)), "Esc leaves, and the app does not see it");
        SHOWN.with_borrow_mut(Option::take);
    }

    #[test]
    fn the_hotkey_still_held_is_not_a_press() {
        // Ctrl+Alt+Space: Space was down when the labels came
        let space = 0x20;
        showing(30, &[space]);
        assert!(on_key(&key(space, false)), "its repeats do not leave");
        assert_eq!(typed(), "");
        assert!(!on_key(&key(space, true)), "its release is the app's, which saw it go down");
        assert!(on_key(&key(space, false)), "pressed again, it is a key like the others");
        SHOWN.with_borrow_mut(Option::take);
    }

    /// A window with two buttons and a field, on a thread of its own that
    /// answers UI Automation as an app's would.
    fn test_window() -> (HWND, std::thread::JoinHandle<()>) {
        let (tx, rx) = mpsc::channel::<isize>();
        let thread = std::thread::spawn(move || unsafe {
            let make = |class, text, style: WINDOW_STYLE, parent: Option<HWND>, x, y, w, h| {
                CreateWindowExW(WINDOW_EX_STYLE(0), class, text, style, x, y, w, h, parent, None, None, None).unwrap()
            };
            let top = make(w!("STATIC"), w!("Key Click test"), WS_OVERLAPPEDWINDOW | WS_VISIBLE, None, 100, 100, 420, 240);
            make(w!("BUTTON"), w!("One"), WS_CHILD | WS_VISIBLE, Some(top), 10, 10, 100, 30);
            make(w!("BUTTON"), w!("Two"), WS_CHILD | WS_VISIBLE, Some(top), 120, 10, 100, 30);
            make(w!("EDIT"), w!(""), WS_CHILD | WS_VISIBLE, Some(top), 10, 60, 210, 24);
            tx.send(top.0 as isize).unwrap();
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                if msg.message == WM_CLOSE {
                    let _ = DestroyWindow(top);
                    PostQuitMessage(0);
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        });
        (HWND(rx.recv().unwrap() as *mut _), thread)
    }

    /// Draws labels as `draw` does on screen, into a picture: set
    /// `KEY_CLICK_PICTURE` to the PNG file to write.
    #[test]
    #[ignore = "writes a picture of the labels to $KEY_CLICK_PICTURE"]
    fn draws_the_labels() {
        use windows::Win32::Graphics::Gdi::{GetDC, GetDIBits, ReleaseDC, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS};
        let Some(path) = std::env::var_os("KEY_CLICK_PICTURE") else { return };
        let (width, height) = (560, 200);
        let places: Vec<Rect> = (0..24).map(|i| Rect { x: 12 + (i % 8) * 68, y: 14 + (i / 8) * 60, width: 60, height: 28 }).collect();
        showing(places.len(), &[]);
        SHOWN.with_borrow_mut(|shown| {
            let shown = shown.as_mut().unwrap();
            shown.area = Rect { x: 0, y: 0, width, height };
            shown.places = places;
            shown.scale = 1.5;
            // a letter typed: the labels that go on with it stay, that letter dimmed
            let first = shown.session.labels().iter().find(|l| l.len() == 2).unwrap().chars().next().unwrap();
            shown.session.press(Press::Letter(first));
        });
        let mut pixels = vec![0u8; (width * height * 4) as usize];
        unsafe {
            let screen = GetDC(None);
            let memory = CreateCompatibleDC(Some(screen));
            let bitmap = CreateCompatibleBitmap(screen, width, height);
            let old = SelectObject(memory, HGDIOBJ(bitmap.0));
            SHOWN.with_borrow(|shown| draw(memory, shown.as_ref().unwrap()));
            SelectObject(memory, old);
            let mut info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    biHeight: -height,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            GetDIBits(memory, bitmap, 0, height as u32, Some(pixels.as_mut_ptr() as *mut _), &mut info, DIB_RGB_COLORS);
            let _ = DeleteObject(HGDIOBJ(bitmap.0));
            let _ = DeleteDC(memory);
            ReleaseDC(None, screen);
        }
        SHOWN.with_borrow_mut(Option::take);
        // what is not drawn shows a window's grey behind it
        let rgba: Vec<u8> = pixels
            .chunks_exact(4)
            .flat_map(|p| if (p[2], p[1], p[0]) == (255, 0, 255) { [236, 236, 236, 255] } else { [p[2], p[1], p[0], 255] })
            .collect();
        let file = std::fs::File::create(path).unwrap();
        let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), width as u32, height as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header().unwrap().write_image_data(&rgba).unwrap();
    }

    /// The button the window of `typing_a_label_clicks_its_button` saw clicked.
    static CLICKED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

    unsafe extern "system" fn test_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        use windows::Win32::UI::WindowsAndMessaging::{BN_CLICKED, WM_COMMAND};
        if msg == WM_COMMAND && (wparam.0 >> 16) as u32 == BN_CLICKED {
            CLICKED.store(wparam.0 & 0xFFFF, std::sync::atomic::Ordering::SeqCst);
        }
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    /// Key Click from start to end, on the desktop: labels on a window in
    /// front, a label typed, its button clicked. `KEY_CLICK_SCREENSHOT` names
    /// a PNG file for a picture of the labels on the window.
    #[test]
    #[ignore = "drives the desktop: a window comes to the front, keys are pressed and the pointer moves"]
    fn typing_a_label_clicks_its_button() {
        use windows::Win32::UI::Input::KeyboardAndMouse::{KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, INPUT_KEYBOARD};
        use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, SetForegroundWindow, HMENU};
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let (tx, rx) = mpsc::channel::<(isize, isize)>();
        let thread = std::thread::spawn(move || unsafe {
            let instance = GetModuleHandleW(None).unwrap();
            let class = WNDCLASSW { lpfnWndProc: Some(test_proc), hInstance: instance.into(), lpszClassName: w!("KeyClickTest"), ..Default::default() };
            RegisterClassW(&class);
            let top = CreateWindowExW(WINDOW_EX_STYLE(0), w!("KeyClickTest"), w!("Key Click test"), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 200, 200, 420, 200, None, None, Some(instance.into()), None).unwrap();
            let button = |text, id: isize, x| {
                CreateWindowExW(WINDOW_EX_STYLE(0), w!("BUTTON"), text, WS_CHILD | WS_VISIBLE, x, 20, 120, 40, Some(top), Some(HMENU(id as *mut _)), None, None).unwrap()
            };
            button(w!("One"), 101, 20);
            let two = button(w!("Two"), 102, 160);
            tx.send((top.0 as isize, two.0 as isize)).unwrap();
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                if msg.message == WM_CLOSE {
                    let _ = DestroyWindow(top);
                    PostQuitMessage(0);
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        });
        let (top, two) = rx.recv().unwrap();
        let (top, two) = (HWND(top as *mut _), HWND(two as *mut _));
        let close = || unsafe {
            let _ = PostMessageW(Some(top), WM_CLOSE, WPARAM(0), LPARAM(0));
        };
        std::thread::sleep(Duration::from_millis(300));
        unsafe {
            let _ = SetForegroundWindow(top);
        }
        std::thread::sleep(Duration::from_millis(200));
        if unsafe { GetForegroundWindow() } != top {
            close();
            panic!("the test window could not come to the front");
        }

        show().unwrap();
        std::thread::sleep(Duration::from_millis(400));
        let overlay = HWND(overlay().unwrap().hwnd as *mut _);
        assert!(unsafe { IsWindowVisible(overlay) }.as_bool(), "the labels are shown");
        if let Some(path) = std::env::var_os("KEY_CLICK_SCREENSHOT") {
            screenshot(top, &path);
        }

        // the label on Two, as Key Click made it
        let labels = unsafe { find(top) }.unwrap();
        let mut button = RECT::default();
        unsafe { GetWindowRect(two, &mut button) }.unwrap();
        let index = labels.places.iter().position(|p| rect(button).contains(key_click::click_point(p).0, key_click::click_point(p).1)).unwrap();
        let letters: Vec<char> = key_click::LETTERS.chars().collect();
        let label = key_click::labels(labels.places.len(), &letters)[index].clone();
        let key = |vk: u16, flags| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
        };
        for c in label.to_ascii_uppercase().chars() {
            let vk = c as u16;
            unsafe { SendInput(&[key(vk, KEYBD_EVENT_FLAGS(0)), key(vk, KEYEVENTF_KEYUP)], std::mem::size_of::<INPUT>() as i32) };
            std::thread::sleep(Duration::from_millis(60));
        }
        std::thread::sleep(Duration::from_millis(400));
        let clicked = CLICKED.load(std::sync::atomic::Ordering::SeqCst);
        let hidden = !unsafe { IsWindowVisible(overlay) }.as_bool();
        close();
        thread.join().unwrap();
        assert!(hidden, "the labels are gone after the click");
        assert_eq!(clicked, 102, "typing {label} clicked Two");
    }

    /// The screen where `window` is, with what is on top of it, as a PNG file.
    fn screenshot(window: HWND, path: &std::ffi::OsStr) {
        use windows::Win32::Graphics::Gdi::{GetDC, GetDIBits, ReleaseDC, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CAPTUREBLT, DIB_RGB_COLORS, ROP_CODE};
        let area = frame(window).unwrap();
        let (width, height) = (area.width, area.height);
        let mut pixels = vec![0u8; (width * height * 4) as usize];
        unsafe {
            let screen = GetDC(None);
            let memory = CreateCompatibleDC(Some(screen));
            let bitmap = CreateCompatibleBitmap(screen, width, height);
            let old = SelectObject(memory, HGDIOBJ(bitmap.0));
            let _ = BitBlt(memory, 0, 0, width, height, Some(screen), area.x, area.y, ROP_CODE(SRCCOPY.0 | CAPTUREBLT.0));
            SelectObject(memory, old);
            let mut info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    biHeight: -height,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            GetDIBits(memory, bitmap, 0, height as u32, Some(pixels.as_mut_ptr() as *mut _), &mut info, DIB_RGB_COLORS);
            let _ = DeleteObject(HGDIOBJ(bitmap.0));
            let _ = DeleteDC(memory);
            ReleaseDC(None, screen);
        }
        let rgba: Vec<u8> = pixels.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], 255]).collect();
        let file = std::fs::File::create(path).unwrap();
        let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), width as u32, height as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header().unwrap().write_image_data(&rgba).unwrap();
    }

    #[test]
    fn a_chromium_window_is_warmed_once() {
        assert!(!warmed(0x1234));
        assert!(warmed(0x1234));
        assert!(!warmed(0x5678));
    }

    #[test]
    #[ignore = "shows a window on the desktop for a moment"]
    fn ui_automation_finds_the_buttons_and_the_field() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let (window, thread) = test_window();
        let started = Instant::now();
        let labels = unsafe { find(window) }.unwrap();
        println!("{} places in {:?}: {:?}", labels.places.len(), started.elapsed(), labels.places);
        let _ = unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        thread.join().unwrap();
        // the two buttons and the field, and the title bar's buttons
        assert!(labels.places.len() >= 3, "{:?}", labels.places);
        assert!(labels.message.is_none());
        let frame = labels.area;
        assert!(labels.places.iter().all(|p| key_click::clip(p, &frame) == Some(*p)), "all inside the window");
    }
}
