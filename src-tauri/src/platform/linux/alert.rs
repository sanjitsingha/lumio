//! An alert for a timer that is over: a sound, and a notification that comes
//! up on elementary OS even while Do Not Disturb is on, since it was asked for.

use std::path::Path;
use std::process::Stdio;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Once;

use gtk::gio;
use gtk::gio::prelude::*;
use gtk::glib::{self, ToVariant};
use tauri::AppHandle;

use super::system_commands::has_program;
use super::{gala, launch, session, toggles};
use crate::platform::Alert;
use crate::storage::json_store;

const NOTIFICATIONS: &str = "org.freedesktop.Notifications";
const NOTIFICATIONS_PATH: &str = "/org/freedesktop/Notifications";
const TIMEOUT_MS: i32 = 3000;
/// elementary's notification server plays a sound of its own for every
/// category but this one, and reads none of the hints that should stop it.
const SOUNDLESS_CATEGORY: &str = "x-gnome.music";
const NORMAL: u8 = 1;
/// The only urgency elementary shows while Do Not Disturb is on.
const CRITICAL: u8 = 2;

/// What can play a WAV file, with what goes before its name; the first that works does.
const PLAYERS: &[(&str, &[&str])] = &[("pw-play", &[]), ("paplay", &[]), ("canberra-gtk-play", &["-f"]), ("aplay", &["-q"])];

/// The notification last shown, which the next one replaces.
static SHOWN: AtomicU32 = AtomicU32::new(0);

pub fn can_play() -> bool {
    PLAYERS.iter().any(|(program, _)| has_program(program))
}

/// Plays a WAV, kept in `file` for the player, and returns once it is over.
pub fn play(wav: &[u8], file: &Path) {
    if let Err(e) = json_store::write_atomic(file, wav) {
        log::warn!("the sound alert could not be written: {e}");
        return;
    }
    for (program, args) in PLAYERS.iter().filter(|(program, _)| has_program(program)) {
        let played = launch::command(program)
            .args(*args)
            .arg(file)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        match played {
            Ok(status) if status.success() => return,
            Ok(status) => log::warn!("{program} could not play the sound alert: {status}"),
            Err(e) => log::warn!("{program} could not be started: {e}"),
        }
    }
}

fn do_not_disturb() -> bool {
    const KEY: &str = "do-not-disturb";
    toggles::settings("io.elementary.notifications", KEY).is_some_and(|s| s.boolean(KEY))
}

fn hints(urgency: u8, sound: bool) -> glib::Variant {
    let hints = glib::VariantDict::new(None);
    hints.insert_value("desktop-entry", &"Lummo".to_variant());
    hints.insert_value("urgency", &urgency.to_variant());
    if !sound {
        hints.insert_value("suppress-sound", &true.to_variant());
        if session::is_pantheon() {
            hints.insert_value("category", &SOUNDLESS_CATEGORY.to_variant());
        }
    }
    hints.end()
}

/// Shows the notification; a click on it calls `on_click`.
pub fn notify(app: &AppHandle, alert: &Alert, on_click: fn(&AppHandle)) {
    listen(app, on_click);
    let urgency = if do_not_disturb() { CRITICAL } else { NORMAL };
    let icon = alert.icon.map_or_else(|| "lummo".to_string(), |path| gio::File::for_path(path).uri().to_string());
    // the body may hold markup, the title may not
    let args = glib::Variant::tuple_from_iter([
        "Focus".to_variant(),
        SHOWN.load(Ordering::SeqCst).to_variant(),
        icon.to_variant(),
        alert.title.to_variant(),
        glib::markup_escape_text(alert.body).as_str().to_variant(),
        ["default", "Open"].as_slice().to_variant(),
        hints(urgency, alert.sound),
        (-1i32).to_variant(),
    ]);
    let shown = gala::session_bus().and_then(|bus| {
        bus.call_sync(
            Some(NOTIFICATIONS),
            NOTIFICATIONS_PATH,
            NOTIFICATIONS,
            "Notify",
            Some(&args),
            Some(glib::VariantTy::new("(u)").map_err(|e| e.to_string())?),
            gio::DBusCallFlags::NONE,
            TIMEOUT_MS,
            gio::Cancellable::NONE,
        )
        .map_err(|e| e.to_string())
    });
    match shown {
        Ok(reply) => SHOWN.store(reply.child_value(0).get().unwrap_or(0), Ordering::SeqCst),
        Err(e) => log::warn!("could not show a notification: {e}"),
    }
}

/// Hears clicks on the notification, for as long as Lummo runs.
fn listen(app: &AppHandle, on_click: fn(&AppHandle)) {
    static LISTENING: Once = Once::new();
    LISTENING.call_once(|| {
        let handle = app.clone();
        // signals arrive on the main thread
        let _ = app.run_on_main_thread(move || {
            let Ok(bus) = gala::session_bus() else { return };
            #[allow(deprecated)]
            bus.signal_subscribe(
                Some(NOTIFICATIONS),
                Some(NOTIFICATIONS),
                Some("ActionInvoked"),
                Some(NOTIFICATIONS_PATH),
                None,
                gio::DBusSignalFlags::NONE,
                move |_, _, _, _, _, params| {
                    let id = params.try_child_value(0).and_then(|v| v.get::<u32>());
                    let action = params.try_child_value(1).and_then(|v| v.get::<String>());
                    if id == Some(SHOWN.load(Ordering::SeqCst)) && action.as_deref() == Some("default") {
                        on_click(&handle);
                    }
                },
            );
            // the subscription ends with its connection
            std::mem::forget(bus);
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hints_have_the_types_the_specification_gives_them() {
        let quiet = hints(CRITICAL, false);
        assert_eq!(quiet.type_().as_str(), "a{sv}");
        let get = |hints: &glib::Variant, key: &str| glib::VariantDict::new(Some(hints)).lookup_value(key, None);
        assert_eq!(get(&quiet, "urgency").unwrap().get::<u8>(), Some(2));
        assert_eq!(get(&quiet, "desktop-entry").unwrap().get::<String>().as_deref(), Some("Lummo"));
        assert_eq!(get(&quiet, "suppress-sound").unwrap().get::<bool>(), Some(true));
        assert!(get(&hints(NORMAL, true), "suppress-sound").is_none());
    }
}
