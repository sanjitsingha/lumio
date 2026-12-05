//! Typing in other apps, for Super Snippet's keywords (`snippets::expand`).
//!
//! A low-level keyboard hook turns each key pressed into what it types, with
//! the keyboard layout of the window in front: a character, a Backspace, or a
//! break (a shortcut, a key that types nothing, such as an arrow, Enter or
//! Esc, another window in front). A low-level mouse hook makes a click a
//! break too, as it may move the caret. The hooks only pass the keys on, to a
//! thread of their own; nothing is kept or written down here.
//!
//! Then it types for Super Snippet: Backspaces over the keyword, the snippet
//! or Ctrl+V, and Left to where `{cursor}` leaves the caret. Those keys carry
//! [`OWN_KEYS`], so Lummo's hooks, these included, do not take them for the user's.

use std::cell::{Cell, RefCell};
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, GetKeyboardLayout, SendInput, ToUnicodeEx, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT,
    KEYBD_EVENT_FLAGS, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, VIRTUAL_KEY, VK_BACK, VK_CAPITAL,
    VK_CONTROL, VK_LCONTROL, VK_LEFT, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MENU, VK_NUMLOCK, VK_PACKET, VK_RCONTROL, VK_RETURN,
    VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SCROLL, VK_SHIFT, VK_TAB,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetForegroundWindow, GetMessageW, GetWindowThreadProcessId, PostThreadMessageW,
    SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx, HC_ACTION, KBDLLHOOKSTRUCT, MSG, WH_KEYBOARD_LL, WH_MOUSE_LL,
    WM_KEYDOWN, WM_LBUTTONDOWN, WM_MBUTTONDOWN, WM_QUIT, WM_RBUTTONDOWN, WM_SYSKEYDOWN, WM_XBUTTONDOWN,
};

use super::win_key::OWN_KEYS;
use crate::snippets::Key;

/// `ToUnicodeEx` leaves the keyboard's state as it was (Windows 10 1607 and
/// later), so a dead key (´ then e) still makes é in the app.
const KEEP_KEYBOARD_STATE: u32 = 0x4;

/// Text up to this long, on one line and in plain ASCII, is typed; anything
/// else is pasted, which is quicker and the same in every app.
const TYPED_AT_MOST: usize = 20;

/// How long to wait for the keys held while a keyword was typed to be let go.
const KEYS_UP_WAIT: Duration = Duration::from_millis(600);

thread_local! {
    /// Where the hooks, on their thread, pass the keys on to.
    static KEYS: RefCell<Option<mpsc::Sender<Key>>> = const { RefCell::new(None) };
    /// The window that was in front at the last key.
    static FRONT: Cell<isize> = const { Cell::new(0) };
}

fn pass_on(key: Key) {
    KEYS.with_borrow(|keys| {
        if let Some(keys) = keys {
            let _ = keys.send(key);
        }
    });
}

fn is_down(key: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(key.0 as i32) < 0 }
}

/// Keys that type nothing by themselves and change no text.
const MODIFIERS: &[VIRTUAL_KEY] = &[
    VK_SHIFT, VK_LSHIFT, VK_RSHIFT, VK_CONTROL, VK_LCONTROL, VK_RCONTROL, VK_MENU, VK_LMENU, VK_RMENU, VK_CAPITAL, VK_NUMLOCK,
    VK_SCROLL,
];

/// What a key going down typed, or `None` for a key that changes nothing (a
/// modifier, a dead key waiting for the next).
fn key_of(info: &KBDLLHOOKSTRUCT) -> Option<Key> {
    let key = VIRTUAL_KEY(info.vkCode as u16);
    if MODIFIERS.contains(&key) {
        return None;
    }
    let front = unsafe { GetForegroundWindow() };
    // typing in another window does not carry on what was typed in the last
    if FRONT.replace(front.0 as isize) != front.0 as isize {
        pass_on(Key::Break);
    }
    if key == VK_BACK {
        return Some(Key::Backspace);
    }
    // another program's typing (the touch keyboard's, say) comes as characters
    if key == VK_PACKET {
        return Some(char::from_u32(info.scanCode).filter(|c| !c.is_control()).map_or(Key::Break, Key::Char));
    }
    let (ctrl, alt) = (is_down(VK_CONTROL), is_down(VK_MENU));
    // a shortcut; Ctrl and Alt together are AltGr, which types on many layouts
    if is_down(VK_LWIN) || is_down(VK_RWIN) || ctrl != alt {
        return Some(Key::Break);
    }
    typed(info, front)
}

/// The character a key types in the window in front, with its layout and the
/// Shift, AltGr, Caps Lock and Num Lock held now.
fn typed(info: &KBDLLHOOKSTRUCT, front: HWND) -> Option<Key> {
    let mut state = [0u8; 256];
    for key in [VK_SHIFT, VK_LSHIFT, VK_RSHIFT, VK_CONTROL, VK_LCONTROL, VK_RCONTROL, VK_MENU, VK_LMENU, VK_RMENU] {
        if is_down(key) {
            state[key.0 as usize] = 0x80;
        }
    }
    for key in [VK_CAPITAL, VK_NUMLOCK] {
        if unsafe { GetKeyState(key.0 as i32) } & 1 != 0 {
            state[key.0 as usize] |= 1;
        }
    }
    let layout = unsafe { GetKeyboardLayout(GetWindowThreadProcessId(front, None)) };
    let mut units = [0u16; 8];
    let count = unsafe { ToUnicodeEx(info.vkCode, info.scanCode, &state, &mut units, KEEP_KEYBOARD_STATE, Some(layout)) };
    match count {
        // a dead key: the next key makes the character
        n if n < 0 => None,
        // types nothing: an arrow, a function key
        0 => Some(Key::Break),
        _ => {
            let text = String::from_utf16_lossy(&units[..count as usize]);
            let mut chars = text.chars().filter(|c| !c.is_control());
            match (chars.next(), chars.next()) {
                (Some(c), None) => Some(Key::Char(c)),
                // Enter, Tab, Esc; or more than one character, which a keyword does not follow
                _ => Some(Key::Break),
            }
        }
    }
}

unsafe extern "system" fn keyboard_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && matches!(wparam.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN) {
        // SAFETY: for WH_KEYBOARD_LL with HC_ACTION, lparam points to a KBDLLHOOKSTRUCT.
        let info = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        if info.dwExtraInfo != OWN_KEYS {
            if let Some(key) = key_of(info) {
                pass_on(key);
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

unsafe extern "system" fn mouse_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && matches!(wparam.0 as u32, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN) {
        pass_on(Key::Break);
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

/// Watches the keyboard until dropped.
pub struct Typing {
    thread: u32,
    hooks: Option<JoinHandle<()>>,
    follower: Option<JoinHandle<()>>,
}

impl Typing {
    /// Calls `on_key` with each key, in order, on a thread of its own, which
    /// may take its time: the keys wait for it, the keyboard does not.
    pub fn watch(mut on_key: impl FnMut(Key) + Send + 'static) -> Result<Self, String> {
        let (keys, followed) = mpsc::channel::<Key>();
        let follower = std::thread::Builder::new()
            .name("lummo-snippet-keys".into())
            .spawn(move || followed.into_iter().for_each(&mut on_key))
            .map_err(|e| e.to_string())?;
        let (ready_tx, ready_rx) = mpsc::channel::<Result<u32, String>>();
        let hooks = std::thread::Builder::new()
            .name("lummo-typing-hook".into())
            .spawn(move || run(keys, ready_tx))
            .map_err(|e| e.to_string())?;
        // when the hooks did not start, their thread has ended, and with it the follower
        let thread = ready_rx.recv_timeout(Duration::from_secs(3)).map_err(|_| "the keyboard hook did not start".to_string())??;
        Ok(Self { thread, hooks: Some(hooks), follower: Some(follower) })
    }
}

impl Drop for Typing {
    fn drop(&mut self) {
        if let Err(e) = unsafe { PostThreadMessageW(self.thread, WM_QUIT, WPARAM(0), LPARAM(0)) } {
            log::warn!("could not stop watching the keyboard for keywords: {e}");
            return;
        }
        if let Some(hooks) = self.hooks.take() {
            let _ = hooks.join();
        }
        // the follower ends with the keys; it is not waited for from itself
        if let Some(follower) = self.follower.take() {
            if follower.thread().id() != std::thread::current().id() {
                let _ = follower.join();
            }
        }
    }
}

fn run(keys: mpsc::Sender<Key>, ready: mpsc::Sender<Result<u32, String>>) {
    KEYS.set(Some(keys));
    let module = unsafe { GetModuleHandleW(None) }.ok().map(|m| m.into());
    let keyboard = match unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_hook), module, 0) } {
        Ok(hook) => hook,
        Err(e) => {
            let _ = ready.send(Err(format!("SetWindowsHookExW failed: {e}")));
            return;
        }
    };
    let mouse = unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), module, 0) }
        .map_err(|e| log::warn!("clicks will not break keywords: {e}"))
        .ok();
    let _ = ready.send(Ok(unsafe { GetCurrentThreadId() }));
    let mut msg = MSG::default();
    // GetMessageW also pumps the hooks; it returns 0 on WM_QUIT and -1 on error.
    while unsafe { GetMessageW(&mut msg, None, 0, 0) }.0 > 0 {
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    unsafe {
        let _ = UnhookWindowsHookEx(keyboard);
        if let Some(mouse) = mouse {
            let _ = UnhookWindowsHookEx(mouse);
        }
    }
    KEYS.set(None);
}

// --- typing ------------------------------------------------------------------

/// Whether a Lummo window is in front, where keywords are not put in: its own
/// fields include the snippet editor's.
pub fn lummo_in_front() -> bool {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid)) };
    pid == std::process::id()
}

/// Waits a moment for the keys held while typing (Shift for a capital) to be
/// let go, so they do not join the keys typed next.
pub fn keys_up() {
    let held = || [VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN].into_iter().any(is_down);
    let started = Instant::now();
    while held() && started.elapsed() < KEYS_UP_WAIT {
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Short text on one line is typed rather than pasted.
pub fn quick_to_type(text: &str) -> bool {
    text.len() <= TYPED_AT_MOST && text.chars().all(|c| c.is_ascii() && !c.is_ascii_control())
}

fn key_input(key: VIRTUAL_KEY, up: bool) -> INPUT {
    let mut flags = if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) };
    if key == VK_LEFT {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: key, wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: OWN_KEYS } },
    }
}

/// One UTF-16 unit typed as it is, whatever the keyboard layout.
fn unit_input(unit: u16, up: bool) -> INPUT {
    let flags = if up { KEYEVENTF_UNICODE | KEYEVENTF_KEYUP } else { KEYEVENTF_UNICODE };
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0), wScan: unit, dwFlags: flags, time: 0, dwExtraInfo: OWN_KEYS } },
    }
}

fn press(key: VIRTUAL_KEY) -> [INPUT; 2] {
    [key_input(key, false), key_input(key, true)]
}

fn send(inputs: &[INPUT]) -> Result<(), String> {
    if inputs.is_empty() {
        return Ok(());
    }
    let sent = unsafe { SendInput(inputs, std::mem::size_of::<INPUT>() as i32) };
    if sent as usize == inputs.len() {
        Ok(())
    } else {
        // an app run as administrator does not take keys from one that is not
        Err(format!("only {sent} of {} keys were taken", inputs.len()))
    }
}

/// Backspace `count` times, over the keyword just typed.
pub fn erase(count: usize) -> Result<(), String> {
    send(&(0..count).flat_map(|_| press(VK_BACK)).collect::<Vec<_>>())
}

/// Types `text`: a line break as Enter, a tab as Tab, anything else as it is.
pub fn type_text(text: &str) -> Result<(), String> {
    let mut inputs = Vec::new();
    for c in text.replace("\r\n", "\n").chars() {
        match c {
            '\n' => inputs.extend(press(VK_RETURN)),
            '\t' => inputs.extend(press(VK_TAB)),
            c => {
                let mut units = [0u16; 2];
                for &unit in c.encode_utf16(&mut units).iter() {
                    inputs.extend([unit_input(unit, false), unit_input(unit, true)]);
                }
            }
        }
    }
    send(&inputs)
}

/// Ctrl+V.
pub fn paste() -> Result<(), String> {
    send(&[key_input(VK_CONTROL, false), key_input(VIRTUAL_KEY(u16::from(b'V')), false), key_input(VIRTUAL_KEY(u16::from(b'V')), true), key_input(VK_CONTROL, true)])
}

/// Left `count` times, to where `{cursor}` leaves the caret.
pub fn press_left(count: usize) -> Result<(), String> {
    send(&(0..count).flat_map(|_| press(VK_LEFT)).collect::<Vec<_>>())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_short_plain_lines_are_typed() {
        assert!(quick_to_type("Thanks, see you"));
        assert!(!quick_to_type("Thank you for writing to us today."));
        assert!(!quick_to_type("Line one\nline two"));
        assert!(!quick_to_type("ধন্যবাদ"));
        assert!(!quick_to_type("Thanks 🙏"));
    }
}
