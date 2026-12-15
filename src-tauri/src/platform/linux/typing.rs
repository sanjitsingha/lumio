//! Typing in other apps, for Super Snippet's keywords (`snippets::expand`).
//!
//! Wayland lets no app see another's keys, but the input method sees them
//! all: every app that types through IBus (GTK and Qt apps, Wayland apps
//! through Gala, X11 apps through ibus-x11) hands it each key with
//! `ProcessKeyEvent`. Lummo watches copies of those calls on IBus's bus, as
//! it watches the text cursor for the Caps Lock indicator (`ime.rs`), and
//! turns each key into a character, a Backspace or a break: a shortcut, a key
//! that types nothing (an arrow, Enter, Esc), another field, or the caret
//! moved without typing, as a click does. The keys only go on to a thread of
//! their own; nothing is kept or written down here. The watched calls are
//! swallowed, so nothing ever answers them.
//!
//! Then it types for Super Snippet through Mutter's virtual keyboard (the
//! RemoteDesktop session the window commands use): Backspaces over the
//! keyword, the snippet or a paste, and Left to where `{cursor}` leaves the
//! caret. Keys arriving while it types are its own, and are not followed.

use std::sync::mpsc;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use gtk::gdk;
use gtk::gio;
use gtk::glib::{self, ToVariant};

use super::{auto_quit, gala, ime};
use crate::snippets::Key;

const INPUT_CONTEXT: &str = "org.freedesktop.IBus.InputContext";
const WATCHED: [&str; 6] = ["ProcessKeyEvent", "FocusIn", "FocusOut", "Reset", "SetCursorLocation", "SetCursorLocationRelative"];

/// IBus's key state bits (`IBusModifierType`).
const RELEASE: u32 = 1 << 30;
const CONTROL: u32 = 1 << 2;
const ALT: u32 = 1 << 3;
const MOD4: u32 = 1 << 6;
const SUPER: u32 = 1 << 26;
const META: u32 = 1 << 28;

/// X keysyms Lummo types with.
const BACKSPACE: u32 = 0xff08;
const LEFT: u32 = 0xff51;
const CONTROL_L: u32 = 0xffe3;
const SHIFT_L: u32 = 0xffe1;
const V: u32 = 0x76;

/// An app moves its caret on screen right after a key; a move this long
/// after the last key was not typing (a click, the app scrolled to it).
const MOVED_BY_ITSELF: Duration = Duration::from_millis(300);
/// Text up to this long, on one line and in plain ASCII, is typed; anything
/// else is pasted, which is quicker and the same in every app.
const TYPED_AT_MOST: usize = 20;
/// How long to wait for the keys held while a keyword was typed to be let go.
const KEYS_UP_WAIT: Duration = Duration::from_millis(600);
/// How long after Lummo's own last key the keys that come are still its own.
const OWN_KEYS_FOR: Duration = Duration::from_millis(400);

/// Until when the keys IBus sees are Lummo's own typing.
static OWN_UNTIL: Mutex<Option<Instant>> = Mutex::new(None);

fn own_keys_until(until: Instant) {
    *OWN_UNTIL.lock().unwrap_or_else(|e| e.into_inner()) = Some(until);
}

fn typing_now() -> bool {
    OWN_UNTIL.lock().unwrap_or_else(|e| e.into_inner()).is_some_and(|until| Instant::now() < until)
}

/// What one key does for keywords; None for a key let go or a modifier alone.
fn key_of(keyval: u32, state: u32) -> Option<Key> {
    if state & RELEASE != 0 {
        return None;
    }
    // Shift, Control, Alt, Super, Caps Lock, AltGr and the like, pressed alone
    if (0xffe1..=0xffee).contains(&keyval) || keyval == 0xfe03 || keyval == 0xff7e {
        return None;
    }
    if state & (CONTROL | ALT | MOD4 | SUPER | META) != 0 {
        return Some(Key::Break);
    }
    if keyval == BACKSPACE {
        return Some(Key::Backspace);
    }
    match gdk::keys::Key::from(keyval).to_unicode() {
        Some(c) if !c.is_control() => Some(Key::Char(c)),
        _ => Some(Key::Break),
    }
}

/// Where the keys go on to, and what tells a click from typing.
struct Seen {
    context: String,
    last_key: Option<Instant>,
}

/// The keys of every app that types through IBus, while it lives.
pub struct Typing {
    conn: gio::DBusConnection,
}

impl Typing {
    /// Watches the keys, and calls `on_key` for each, on a thread of its own.
    pub fn watch(on_key: impl Fn(Key) + Send + 'static) -> Result<Self, String> {
        let address = ime::address()?;
        let conn = gio::DBusConnection::for_address_sync(
            &address,
            gio::DBusConnectionFlags::AUTHENTICATION_CLIENT | gio::DBusConnectionFlags::MESSAGE_BUS_CONNECTION,
            None,
            gio::Cancellable::NONE,
        )
        .map_err(|e| format!("cannot connect to IBus ({e})"))?;
        let (keys, received) = mpsc::channel::<Key>();
        std::thread::Builder::new()
            .name("lummo-keywords".into())
            .spawn(move || {
                // ends when the watch is dropped and its sender with it
                for key in received {
                    on_key(key);
                }
            })
            .map_err(|e| e.to_string())?;
        let seen = Mutex::new(Seen { context: String::new(), last_key: None });
        conn.add_filter(move |_conn, message, incoming| {
            if !incoming || message.message_type() != gio::DBusMessageType::MethodCall {
                return Some(message.clone());
            }
            if message.interface().as_deref() != Some(INPUT_CONTEXT) {
                return Some(message.clone());
            }
            if !typing_now() {
                let mut seen = seen.lock().unwrap_or_else(|e| e.into_inner());
                let context = message.path().map(|p| p.to_string()).unwrap_or_default();
                let key = match message.member().as_deref() {
                    Some("ProcessKeyEvent") => {
                        let body = message.body();
                        let values = body.as_ref().and_then(|b| b.get::<(u32, u32, u32)>());
                        values.and_then(|(keyval, _, state)| key_of(keyval, state)).inspect(|_| seen.last_key = Some(Instant::now()))
                    }
                    Some("SetCursorLocation" | "SetCursorLocationRelative") => {
                        seen.last_key.is_none_or(|at| at.elapsed() > MOVED_BY_ITSELF).then_some(Key::Break)
                    }
                    // another field, or the app reset its typing (a click in GTK)
                    _ => Some(Key::Break),
                };
                if context != seen.context {
                    seen.context = context;
                    let _ = keys.send(Key::Break);
                }
                if let Some(key) = key {
                    let _ = keys.send(key);
                }
            }
            // another app's call: never let GDBus answer it
            None
        });
        for member in WATCHED {
            let rule = format!("type='method_call',interface='{INPUT_CONTEXT}',member='{member}',eavesdrop='true'");
            conn.call_sync(
                Some("org.freedesktop.DBus"),
                "/org/freedesktop/DBus",
                "org.freedesktop.DBus",
                "AddMatch",
                Some(&(rule,).to_variant()),
                None,
                gio::DBusCallFlags::NONE,
                1000,
                gio::Cancellable::NONE,
            )
            .map_err(|e| format!("IBus refused to share the keys ({e})"))?;
        }
        Ok(Self { conn })
    }
}

impl Drop for Typing {
    fn drop(&mut self) {
        let _ = self.conn.close_sync(gio::Cancellable::NONE);
    }
}

/// The app in front, by its desktop file id, as Gala says.
pub fn front_app() -> Option<String> {
    auto_quit::windows(&[])?.into_iter().find(|w| w.focused).map(|w| w.app_id)
}

pub fn lummo_in_front() -> bool {
    front_app().is_some_and(|app| app.eq_ignore_ascii_case("lummo.desktop"))
}

/// Terminals paste with Ctrl+Shift+V.
fn terminal_in_front() -> bool {
    let Some(windows) = auto_quit::windows(&[]) else { return false };
    windows.iter().filter(|w| w.focused).any(|w| {
        let name = format!("{} {}", w.app_id, w.wm_class).to_lowercase();
        ["terminal", "kitty", "alacritty", "konsole", "foot", "wezterm", "tilix", "xterm", "guake", "terminator", "ptyxis"]
            .iter()
            .any(|t| name.contains(t))
    })
}

/// Waits for the keys of the keyword to be let go: Mutter's idle time counts
/// from the last key or button event, a let-go included.
pub fn keys_up() {
    let Ok(bus) = gala::session_bus() else { return };
    let started = Instant::now();
    while started.elapsed() < KEYS_UP_WAIT {
        let idle = bus
            .call_sync(
                Some("org.gnome.Mutter.IdleMonitor"),
                "/org/gnome/Mutter/IdleMonitor/Core",
                "org.gnome.Mutter.IdleMonitor",
                "GetIdletime",
                None,
                Some(glib::VariantTy::new("(t)").expect("valid type")),
                gio::DBusCallFlags::NO_AUTO_START,
                500,
                gio::Cancellable::NONE,
            )
            .ok()
            .and_then(|reply| reply.child_value(0).get::<u64>());
        match idle {
            Some(ms) if ms >= 60 => return,
            Some(_) => std::thread::sleep(Duration::from_millis(15)),
            None => return,
        }
    }
}

/// Whether `text` is typed rather than pasted.
pub fn quick_to_type(text: &str) -> bool {
    text.chars().count() <= TYPED_AT_MOST && text.chars().all(|c| c.is_ascii_graphic() || c == ' ')
}

/// Keys pressed and let go one after another through Mutter's virtual
/// keyboard: each entry a keysym, held down with the keysyms before it in
/// its group (`&[CONTROL_L, V]` is Ctrl+V).
fn press(groups: &[&[u32]]) -> Result<(), String> {
    const REMOTE: &str = "org.gnome.Mutter.RemoteDesktop";
    const SESSION: &str = "org.gnome.Mutter.RemoteDesktop.Session";
    let bus = gala::session_bus()?;
    let call = |path: &str, iface: &str, method: &str, args: Option<glib::Variant>| {
        bus.call_sync(Some(REMOTE), path, iface, method, args.as_ref(), None, gio::DBusCallFlags::NONE, 2000, gio::Cancellable::NONE)
            .map_err(|e| e.to_string())
    };
    let reply = call("/org/gnome/Mutter/RemoteDesktop", REMOTE, "CreateSession", None)?;
    let session = reply.child_value(0).str().ok_or("no remote desktop session")?.to_string();
    own_keys_until(Instant::now() + Duration::from_secs(5));
    let result = call(&session, SESSION, "Start", None).and_then(|_| {
        let key = |keysym: u32, down: bool| call(&session, SESSION, "NotifyKeyboardKeysym", Some((keysym, down).to_variant())).map(drop);
        for group in groups {
            let pressed = group.iter().try_for_each(|k| key(*k, true));
            // let go of every key, even after a failed press
            let released = group.iter().rev().map(|k| key(*k, false)).collect::<Result<Vec<_>, _>>();
            pressed.and(released.map(drop))?;
        }
        Ok(())
    });
    let _ = call(&session, SESSION, "Stop", None);
    own_keys_until(Instant::now() + OWN_KEYS_FOR);
    result
}

/// Presses keys in the window in front (`&[&[SHIFT_L, F10]]` is Shift+F10),
/// as Key Click does for things it cannot click directly.
pub fn press_keys(groups: &[&[u32]]) -> Result<(), String> {
    press(groups)
}

/// Backspaces over what was typed.
pub fn erase(count: usize) -> Result<(), String> {
    press(&vec![&[BACKSPACE][..]; count])
}

/// Types plain text (`quick_to_type`): a keysym is its character for ASCII.
pub fn type_text(text: &str) -> Result<(), String> {
    let keys: Vec<[u32; 1]> = text.chars().map(|c| [u32::from(c)]).collect();
    press(&keys.iter().map(|k| &k[..]).collect::<Vec<_>>())
}

/// Ctrl+V, or Ctrl+Shift+V in a terminal.
pub fn paste() -> Result<(), String> {
    if terminal_in_front() {
        press(&[&[CONTROL_L, SHIFT_L, V]])
    } else {
        press(&[&[CONTROL_L, V]])
    }
}

/// Moves the caret back to where `{cursor}` leaves it.
pub fn press_left(count: usize) -> Result<(), String> {
    press(&vec![&[LEFT][..]; count])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_characters_backspaces_or_breaks() {
        assert_eq!(key_of(0x61, 0), Some(Key::Char('a')));
        assert_eq!(key_of(0x41, 1), Some(Key::Char('A')));
        assert_eq!(key_of(0x2f, 0), Some(Key::Char('/')));
        // the other starts a keyword can have: ; and ~ (Shift and the key under Esc)
        assert_eq!(key_of(0x3b, 0), Some(Key::Char(';')));
        assert_eq!(key_of(0x7e, 1), Some(Key::Char('~')));
        // é from its keysym, and from a keysym for any Unicode character
        assert_eq!(key_of(0xe9, 0), Some(Key::Char('é')));
        assert_eq!(key_of(0x0100_0905, 0), Some(Key::Char('अ')));
        assert_eq!(key_of(BACKSPACE, 0), Some(Key::Backspace));
        // Enter, Left, Esc, Tab
        for keysym in [0xff0d, LEFT, 0xff1b, 0xff09] {
            assert_eq!(key_of(keysym, 0), Some(Key::Break), "{keysym:x}");
        }
        // a shortcut
        assert_eq!(key_of(0x63, CONTROL), Some(Key::Break));
        assert_eq!(key_of(0x63, SUPER), Some(Key::Break));
        // let go, or a modifier alone
        assert_eq!(key_of(0x61, RELEASE), None);
        assert_eq!(key_of(SHIFT_L, 0), None);
        assert_eq!(key_of(CONTROL_L, CONTROL), None);
    }

    #[test]
    fn short_plain_text_is_typed_the_rest_pasted() {
        assert!(quick_to_type("Hello, World!"));
        assert!(!quick_to_type("two\nlines"));
        assert!(!quick_to_type("café"));
        assert!(!quick_to_type(&"x".repeat(TYPED_AT_MOST + 1)));
    }
}
