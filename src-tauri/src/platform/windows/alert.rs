//! An alert for a timer that is over: a sound and a notification.

use std::path::Path;

use tauri::AppHandle;
use tauri_plugin_notification::NotificationExt;
use windows::core::PCWSTR;
use windows::Win32::Media::Audio::{PlaySoundW, SND_MEMORY, SND_NODEFAULT, SND_SYNC};

use crate::platform::Alert;

pub fn can_play() -> bool {
    true
}

/// Plays a WAV and returns once it is over.
pub fn play(wav: &[u8], _file: &Path) {
    // with SND_MEMORY the name is the sound itself
    let played = unsafe { PlaySoundW(PCWSTR(wav.as_ptr().cast()), None, SND_MEMORY | SND_SYNC | SND_NODEFAULT) };
    if !played.as_bool() {
        log::warn!("the sound alert could not be played");
    }
}

/// Shows the notification, which is silent: the sound alert is played apart.
pub fn notify(app: &AppHandle, alert: &Alert, _on_click: fn(&AppHandle)) {
    if let Err(e) = app.notification().builder().title(alert.title).body(alert.body).show() {
        log::warn!("could not show a notification: {e}");
    }
}
