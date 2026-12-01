//! The Super key on its own, on elementary OS. Its compositor (Gala) notices
//! the press itself and runs the command in its `overlay-action` setting
//! (System Settings' "⌘ key"), so Lummo puts its own command there and puts
//! the earlier one back when it lets go of the shortcut or quits.
//!
//! The earlier command is kept inside Lummo's. So it cannot get lost, even if
//! Lummo is killed, and it is what Super does again if Lummo is uninstalled.

use gtk::gio;
use gtk::gio::prelude::*;
use gtk::glib;

use super::{autostart, session, toggles};

/// Gala's settings on elementary OS 8, and on 7.
const SCHEMAS: &[&str] = &["io.elementary.desktop.wm.behavior", "org.pantheon.desktop.gala.behavior"];
const KEY: &str = "overlay-action";

/// `$0` is Lummo and `$1` the earlier command.
const SCRIPT: &str = r#"[ -x "$0" ] && exec "$0" --super; exec sh -c "$1""#;
/// The last argument: whether the earlier command was the user's choice or the system's default.
const CHOSEN: &str = "lummo-restores-chosen";
const DEFAULT: &str = "lummo-restores-default";

/// What Super did before Lummo.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Earlier {
    command: String,
    chosen: bool,
}

fn settings() -> Option<gio::Settings> {
    if !session::is_pantheon() {
        return None;
    }
    SCHEMAS.iter().find_map(|schema| toggles::settings(schema, KEY))
}

/// Whether Lummo can have the Super key here.
pub fn available() -> bool {
    settings().is_some()
}

fn lummo_command(lummo: &str, earlier: &Earlier) -> String {
    let how = if earlier.chosen { CHOSEN } else { DEFAULT };
    ["sh", "-c", SCRIPT, lummo, &earlier.command, how]
        .map(|arg| glib::shell_quote(arg).to_string_lossy().into_owned())
        .join(" ")
}

/// The earlier command inside one of Lummo's; `None` for any other command.
fn earlier_in(command: &str) -> Option<Earlier> {
    let args = glib::shell_parse_argv(command).ok()?;
    let args: Vec<_> = args.iter().map(|a| a.to_string_lossy()).collect();
    let [.., command, how] = args.as_slice() else { return None };
    match &**how {
        CHOSEN => Some(Earlier { command: command.to_string(), chosen: true }),
        DEFAULT => Some(Earlier { command: command.to_string(), chosen: false }),
        _ => None,
    }
}

pub fn take() -> Result<(), String> {
    let settings = settings().ok_or("this desktop keeps the Super key to itself")?;
    let current = settings.string(KEY).to_string();
    // Lummo's own command is still there if it was killed
    let earlier = earlier_in(&current).unwrap_or_else(|| Earlier { command: current, chosen: settings.user_value(KEY).is_some() });
    let lummo = autostart::executable()?;
    settings.set_string(KEY, &lummo_command(&lummo, &earlier)).map_err(|e| e.to_string())?;
    gio::Settings::sync();
    Ok(())
}

/// Does nothing if the setting was changed to something else meanwhile.
pub fn give_back() -> Result<(), String> {
    let Some(settings) = settings() else { return Ok(()) };
    let Some(earlier) = earlier_in(&settings.string(KEY)) else { return Ok(()) };
    if earlier.chosen {
        settings.set_string(KEY, &earlier.command).map_err(|e| e.to_string())?;
    } else {
        settings.reset(KEY);
    }
    gio::Settings::sync();
    Ok(())
}

/// Gala runs the command without saying when Super was pressed, and grants the
/// keyboard focus only to what is newer than the last input. Its event times,
/// like X11's, are the monotonic clock's milliseconds, so now will do.
pub fn pressed_at() -> u32 {
    (glib::monotonic_time() / 1000) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_earlier_command_survives_in_lummos() {
        for command in ["", "io.elementary.wingpanel --toggle-indicator=app-launcher", r#"sh -c 'echo "it'\''s" $HOME'"#] {
            for chosen in [true, false] {
                let earlier = Earlier { command: command.into(), chosen };
                let ours = lummo_command("/opt/my apps/lummo", &earlier);
                assert_eq!(earlier_in(&ours), Some(earlier), "{ours}");
                let args = glib::shell_parse_argv(&ours).unwrap();
                assert_eq!(args[2], SCRIPT);
                assert_eq!(args[3], "/opt/my apps/lummo");
            }
        }
        assert_eq!(earlier_in(""), None);
        assert_eq!(earlier_in("io.elementary.wingpanel --toggle-indicator=app-launcher"), None);
    }

    #[test]
    fn super_runs_lummo_or_else_the_earlier_command() {
        let dir = tempfile::tempdir().unwrap();
        let marker = dir.path().join("earlier");
        let earlier = Earlier { command: format!("touch '{}'", marker.display()), chosen: true };
        let run = |lummo: &str| {
            let args = glib::shell_parse_argv(lummo_command(lummo, &earlier)).unwrap();
            std::process::Command::new(&args[0]).args(&args[1..]).status().unwrap().success()
        };
        assert!(run("/bin/true"));
        assert!(!marker.exists(), "Lummo is there");
        assert!(run("/no/such/lummo"));
        assert!(marker.exists(), "Lummo was uninstalled");
    }
}
