//! The Windows key on its own. Windows keeps it for the Start menu and does
//! not let `RegisterHotKey` have it, so a low-level keyboard hook looks for a
//! Windows key that goes down and up with nothing else pressed in between.
//!
//! Just before Windows sees that key come up, the hook presses a key that no
//! keyboard has. The Windows key then no longer counts as pressed on its own,
//! and Start stays closed. Win+that key is also registered as a hotkey here:
//! that is how the press is noticed, and like any hotkey it entitles Lummo to
//! take the keyboard focus. Win+E, Win+L and the like are left alone, and
//! Ctrl+Esc still opens Start.
//!
//! The hook keeps no record of keys. It remembers one thing: whether anything
//! else was pressed while the Windows key was down.

use std::cell::Cell;
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::Duration;

use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, RegisterHotKey, SendInput, UnregisterHotKey, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT,
    KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, MOD_NOREPEAT, MOD_WIN, VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, PostThreadMessageW, SetWindowsHookExW, TranslateMessage,
    UnhookWindowsHookEx, HC_ACTION, KBDLLHOOKSTRUCT, LLKHF_UP, MSG, WH_KEYBOARD_LL, WM_HOTKEY, WM_QUIT,
};

/// Unassigned: no keyboard sends it and no app listens for it.
const NO_KEY: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);
const HOTKEY_ID: i32 = 1;

/// Marks the keys that Lummo presses itself (`dwExtraInfo`), so that its own
/// "Open Start Menu" command is not taken for the user's Windows key.
pub const OWN_KEYS: usize = 0x4C75_6D6D;

/// One press of the Windows key, as it goes on.
#[derive(Debug, Clone, Copy, Default)]
struct Press {
    alone: bool,
}

impl Press {
    /// `repeated`: it was down already (key repeat). `others_held`: a modifier
    /// or the other Windows key is down too.
    fn down(&mut self, repeated: bool, others_held: bool) {
        if !repeated {
            self.alone = !others_held;
        }
    }

    fn other_key_down(&mut self) {
        self.alone = false;
    }

    /// Whether this ends a press of the Windows key on its own.
    fn up(&mut self) -> bool {
        std::mem::take(&mut self.alone)
    }
}

thread_local! {
    static PRESS: Cell<Press> = const { Cell::new(Press { alone: false }) };
}

fn is_down(key: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(key.0 as i32) < 0 }
}

/// Presses [`NO_KEY`]. Called from the hook, so it comes before the key event being looked at.
fn press_no_key() {
    let key = |flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: NO_KEY, wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: OWN_KEYS } },
    };
    unsafe { SendInput(&[key(KEYBD_EVENT_FLAGS(0)), key(KEYEVENTF_KEYUP)], std::mem::size_of::<INPUT>() as i32) };
}

fn on_key(info: &KBDLLHOOKSTRUCT) {
    let up = info.flags.contains(LLKHF_UP);
    let mut press = PRESS.get();
    let windows_key = [VK_LWIN, VK_RWIN].into_iter().find(|k| k.0 as u32 == info.vkCode);
    match windows_key {
        Some(_) if up => {
            let alone = press.up();
            // before pressing a key: that runs this hook again
            PRESS.set(press);
            if alone {
                press_no_key();
            }
            return;
        }
        Some(key) => {
            let other = if key == VK_LWIN { VK_RWIN } else { VK_LWIN };
            // the key's own state is still the one from before this event
            press.down(is_down(key), [VK_CONTROL, VK_SHIFT, VK_MENU, other].into_iter().any(is_down));
        }
        None if !up => press.other_key_down(),
        None => {}
    }
    PRESS.set(press);
}

unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // SAFETY: for WH_KEYBOARD_LL with HC_ACTION, lparam points to a KBDLLHOOKSTRUCT.
        let info = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        if info.dwExtraInfo != OWN_KEYS {
            on_key(info);
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

/// Watches the Windows key until dropped.
pub struct WinKey {
    thread: u32,
    handle: Option<JoinHandle<()>>,
}

impl WinKey {
    /// Calls `on_press` (on a thread of its own) for each press of the Windows
    /// key on its own. With `None` the press only does not open Start.
    pub fn watch(on_press: Option<Box<dyn Fn() + Send>>) -> Result<Self, String> {
        let (ready_tx, ready_rx) = mpsc::channel::<Result<u32, String>>();
        let handle = std::thread::Builder::new()
            .name("lummo-win-key".into())
            .spawn(move || run(on_press, ready_tx))
            .map_err(|e| e.to_string())?;
        let thread = ready_rx.recv_timeout(Duration::from_secs(3)).map_err(|_| "the keyboard hook did not start".to_string())??;
        Ok(Self { thread, handle: Some(handle) })
    }
}

impl Drop for WinKey {
    fn drop(&mut self) {
        if let Err(e) = unsafe { PostThreadMessageW(self.thread, WM_QUIT, WPARAM(0), LPARAM(0)) } {
            log::warn!("could not stop watching the Windows key: {e}");
            return;
        }
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn run(on_press: Option<Box<dyn Fn() + Send>>, ready: mpsc::Sender<Result<u32, String>>) {
    if on_press.is_some() {
        if let Err(e) = unsafe { RegisterHotKey(None, HOTKEY_ID, MOD_WIN | MOD_NOREPEAT, NO_KEY.0 as u32) } {
            let _ = ready.send(Err(format!("RegisterHotKey failed: {e}")));
            return;
        }
    }
    let module = unsafe { GetModuleHandleW(None) }.ok().map(|m| m.into());
    let hook = match unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), module, 0) } {
        Ok(hook) => hook,
        Err(e) => {
            if on_press.is_some() {
                let _ = unsafe { UnregisterHotKey(None, HOTKEY_ID) };
            }
            let _ = ready.send(Err(format!("SetWindowsHookExW failed: {e}")));
            return;
        }
    };
    let _ = ready.send(Ok(unsafe { GetCurrentThreadId() }));
    let mut msg = MSG::default();
    // GetMessageW also pumps the hook; it returns 0 on WM_QUIT and -1 on error.
    while unsafe { GetMessageW(&mut msg, None, 0, 0) }.0 > 0 {
        if msg.message == WM_HOTKEY {
            if let Some(on_press) = &on_press {
                on_press();
            }
            continue;
        }
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    unsafe {
        let _ = UnhookWindowsHookEx(hook);
        if on_press.is_some() {
            let _ = UnregisterHotKey(None, HOTKEY_ID);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_press_on_its_own_counts() {
        let mut press = Press::default();
        press.down(false, false);
        assert!(press.up());
        assert!(!press.up(), "a second release is not a press");

        // Win+E
        press.down(false, false);
        press.other_key_down();
        assert!(!press.up());

        // Ctrl+Win
        press.down(false, true);
        assert!(!press.up());
    }

    #[test]
    fn key_repeat_neither_starts_nor_clears_a_press() {
        let mut press = Press::default();
        press.down(false, false);
        press.down(true, false);
        assert!(press.up(), "held for a while");

        press.down(false, false);
        press.other_key_down();
        press.down(true, false);
        assert!(!press.up(), "Win+E with the Windows key held on");
    }

    #[test]
    fn a_release_that_was_not_seen_does_not_spoil_the_next_press() {
        // Win+L: the lock screen gets the release
        let mut press = Press::default();
        press.down(false, false);
        press.other_key_down();
        press.down(false, false);
        assert!(press.up());
    }
}
