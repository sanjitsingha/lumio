//! Focus, a timer that is part of Lummo: found like an application
//! (`search/inbuilt.rs`) and used on its page in the Lummo window (`FocusPane.jsx`). One
//! session runs at a time. Only when it ends is kept, so it goes on while
//! its page is closed, while the computer sleeps and through a restart of
//! Lummo. When it is over a notification says so, with a chime unless the
//! sound alert is off.

mod chime;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use crate::app_state::AppState;
use crate::events;
use crate::platform::{self, Alert};
use crate::storage::json_store;
use crate::window_manager;

const MAX_TITLE_CHARS: usize = 80;
/// Ten hours.
const MAX_SECONDS: u64 = 10 * 3600;
/// A thread's clock stops while the computer sleeps, so the time is looked at this often.
const CHECK_EVERY: Duration = Duration::from_secs(5);
/// A session that ended longer ago than this, while Lummo was not running or the computer slept, is over without an alert.
const LATE_MS: u64 = 5 * 60 * 1000;
/// The icon Spotlight shows Focus with, for its notification.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
const ICON: &[u8] = include_bytes!("../../../public/inbuilt/focus.svg");

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Phase {
    /// When it ends, in milliseconds since 1970.
    Running { ends_at: u64 },
    /// What is left, in milliseconds.
    Paused { left: u64 },
    /// When it ended, in milliseconds since 1970.
    Done { at: u64 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    title: String,
    /// How long it was set for.
    seconds: u64,
    phase: Phase,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FocusState {
    session: Option<Session>,
    /// The length last used, which the next session starts with.
    seconds: u64,
    /// The sound alert.
    sound: bool,
}

impl Default for FocusState {
    fn default() -> Self {
        Self { session: None, seconds: 25 * 60, sound: true }
    }
}

impl FocusState {
    fn start(&mut self, title: &str, seconds: u64, sound: bool, now: u64) {
        self.seconds = seconds;
        self.sound = sound;
        let phase = Phase::Running { ends_at: now + seconds * 1000 };
        self.session = Some(Session { title: clean_title(title), seconds, phase });
    }

    fn pause(&mut self, now: u64) {
        if let Some(session) = &mut self.session {
            if let Phase::Running { ends_at } = session.phase {
                session.phase = Phase::Paused { left: ends_at.saturating_sub(now) };
            }
        }
    }

    fn resume(&mut self, now: u64) {
        if let Some(session) = &mut self.session {
            if let Phase::Paused { left } = session.phase {
                session.phase = Phase::Running { ends_at: now + left };
            }
        }
    }

    /// Ends a session whose time is up, and returns it with when that was.
    fn finish(&mut self, now: u64) -> Option<(Session, u64)> {
        let session = self.session.as_mut()?;
        let Phase::Running { ends_at } = session.phase else { return None };
        if ends_at > now {
            return None;
        }
        session.phase = Phase::Done { at: ends_at };
        Some((session.clone(), ends_at))
    }

    /// What Spotlight says below Focus's name: "Write the report · 18 min left".
    fn status(&self, now: u64) -> Option<String> {
        let session = self.session.as_ref()?;
        let state = match session.phase {
            Phase::Running { ends_at } => left_name(ends_at.saturating_sub(now)),
            Phase::Paused { left } => format!("Paused, {}", left_name(left)),
            Phase::Done { .. } => "Time’s up".to_string(),
        };
        Some(if session.title.is_empty() { state } else { format!("{} · {state}", session.title) })
    }
}

fn clean_title(title: &str) -> String {
    let words: Vec<&str> = title.split(|c: char| c.is_whitespace() || c.is_control()).filter(|w| !w.is_empty()).collect();
    words.join(" ").chars().take(MAX_TITLE_CHARS).collect::<String>().trim_end().to_string()
}

fn left_name(ms: u64) -> String {
    let minutes = ms.div_ceil(60_000);
    match (minutes / 60, minutes % 60) {
        _ if ms < 60_000 => "less than a minute left".into(),
        (0, m) => format!("{m} min left"),
        (h, 0) => format!("{h} h left"),
        (h, m) => format!("{h} h {m} min left"),
    }
}

/// "Your 25 minutes are up."
fn over_text(seconds: u64) -> String {
    let parts: Vec<String> = [(seconds / 3600, "hour"), (seconds % 3600 / 60, "minute"), (seconds % 60, "second")]
        .into_iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, unit)| if n == 1 { format!("1 {unit}") } else { format!("{n} {unit}s") })
        .collect();
    let one = parts.len() == 1 && parts[0].starts_with("1 ");
    format!("Your {} {} up.", parts.join(" "), if one { "is" } else { "are" })
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

struct Focus {
    state: Mutex<FocusState>,
    path: PathBuf,
    /// Bumped by every change, so that a thread waiting for an earlier end stops.
    generation: AtomicU64,
}

impl Focus {
    fn lock(&self) -> MutexGuard<'_, FocusState> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// An unreadable file starts Focus afresh.
fn load(path: &Path) -> FocusState {
    let mut state = match json_store::read_json_value(path) {
        Ok(Some(Ok(value))) => serde_json::from_value(value).unwrap_or_default(),
        _ => FocusState::default(),
    };
    state.seconds = state.seconds.clamp(60, MAX_SECONDS);
    state
}

fn save(path: &Path, state: &FocusState) {
    if let Err(e) = json_store::write_json_atomic(path, state) {
        log::warn!("could not save the focus session: {e}");
    }
}

/// Loads the last session and goes on with it; one whose time has come ends at once.
pub fn start(app: &AppHandle) {
    let path = app.state::<AppState>().paths.data_dir.join("focus.json");
    let state = Mutex::new(load(&path));
    app.manage(Focus { state, path, generation: AtomicU64::new(0) });
    watch(app);
}

pub fn state(app: &AppHandle) -> FocusState {
    app.state::<Focus>().lock().clone()
}

/// What Spotlight says below Focus's name, while there is a session.
pub fn status(app: &AppHandle) -> Option<String> {
    app.try_state::<Focus>()?.lock().status(now_ms())
}

/// Opens Focus's page in the Lummo window.
pub fn open(app: &AppHandle) {
    window_manager::open_settings(app, Some("focus"));
}

pub(crate) fn play_completion_sound(app: &AppHandle) {
    if !platform::alert::can_play() {
        return;
    }
    let file = app
        .state::<AppState>()
        .paths
        .cache_dir
        .join("snippet-completion.wav");
    let spawned = std::thread::Builder::new()
        .name("lummo-snippet-chime".into())
        .spawn(move || platform::alert::play(&chime::completion_wav(), &file));
    if let Err(e) = spawned {
        log::warn!("the Super Snippet completion sound could not be played: {e}");
    }
}

fn change(app: &AppHandle, how: impl FnOnce(&mut FocusState, u64)) -> FocusState {
    let focus = app.state::<Focus>();
    let state = {
        let mut state = focus.lock();
        how(&mut state, now_ms());
        save(&focus.path, &state);
        state.clone()
    };
    tell(app, &state);
    watch(app);
    state
}

fn tell(app: &AppHandle, state: &FocusState) {
    if let Err(e) = app.emit(events::FOCUS_CHANGED, state.clone()) {
        log::warn!("could not tell the Focus page about the session: {e}");
    }
}

pub fn begin(app: &AppHandle, title: &str, seconds: u64, sound: bool) -> Result<FocusState, String> {
    if !(1..=MAX_SECONDS).contains(&seconds) {
        return Err("Choose a time between 1 minute and 10 hours.".into());
    }
    // the title stays out of the log
    log::info!("focus session started: {seconds} s, sound alert {}", if sound { "on" } else { "off" });
    Ok(change(app, |state, now| state.start(title, seconds, sound, now)))
}

pub fn pause(app: &AppHandle) -> FocusState {
    change(app, |state, now| state.pause(now))
}

pub fn resume(app: &AppHandle) -> FocusState {
    change(app, |state, now| state.resume(now))
}

/// Stops the session, or clears one that is over.
pub fn end(app: &AppHandle) -> FocusState {
    change(app, |state, _| state.session = None)
}

pub fn set_sound(app: &AppHandle, on: bool) -> FocusState {
    change(app, |state, _| state.sound = on)
}

/// Waits for the end of the running session, if there is one.
fn watch(app: &AppHandle) {
    let focus = app.state::<Focus>();
    let generation = focus.generation.fetch_add(1, Ordering::SeqCst) + 1;
    let ends_at = match focus.lock().session.as_ref().map(|s| &s.phase) {
        Some(Phase::Running { ends_at }) => *ends_at,
        _ => return,
    };
    let app = app.clone();
    let spawned = std::thread::Builder::new().name("lummo-focus".into()).spawn(move || loop {
        if app.state::<Focus>().generation.load(Ordering::SeqCst) != generation {
            return;
        }
        let left = ends_at.saturating_sub(now_ms());
        if left == 0 {
            finish(&app);
            return;
        }
        std::thread::sleep(Duration::from_millis(left).min(CHECK_EVERY));
    });
    if let Err(e) = spawned {
        log::error!("the focus session cannot be timed: {e}");
    }
}

fn finish(app: &AppHandle) {
    let focus = app.state::<Focus>();
    let now = now_ms();
    let (ended, state) = {
        let mut state = focus.lock();
        let ended = state.finish(now);
        if ended.is_some() {
            save(&focus.path, &state);
        }
        (ended, state.clone())
    };
    let Some((session, at)) = ended else { return };
    tell(app, &state);
    log::info!("focus session over");
    if now.saturating_sub(at) <= LATE_MS {
        alert(app, &session, state.sound);
    }
}

fn alert(app: &AppHandle, session: &Session, sound: bool) {
    let cache = app.state::<AppState>().paths.cache_dir.clone();
    let chimes = sound && platform::alert::can_play();
    if chimes {
        let file = cache.join("focus-chime.wav");
        let spawned =
            std::thread::Builder::new().name("lummo-chime".into()).spawn(move || platform::alert::play(&chime::wav(), &file));
        if let Err(e) = spawned {
            log::warn!("the sound alert could not be played: {e}");
        }
    }
    let icon = cache.join("focus.svg");
    let icon = json_store::write_atomic(&icon, ICON).ok().map(|()| icon.as_path());
    let title = if session.title.is_empty() { "Focus" } else { &session.title };
    let alert = Alert { title, body: &over_text(session.seconds), icon, sound: sound && !chimes };
    platform::alert::notify(app, &alert, open);
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINUTE: u64 = 60_000;

    fn started() -> FocusState {
        let mut state = FocusState::default();
        state.start("  Write the\n report ", 25 * 60, false, 1_000);
        state
    }

    fn phase(state: &FocusState) -> &Phase {
        &state.session.as_ref().unwrap().phase
    }

    #[test]
    fn a_session_runs_pauses_goes_on_and_ends() {
        let mut state = started();
        assert_eq!(state.session.as_ref().unwrap().title, "Write the report");
        assert_eq!(phase(&state), &Phase::Running { ends_at: 1_000 + 25 * MINUTE });
        assert_eq!((state.seconds, state.sound), (25 * 60, false), "kept for the next one");
        assert_eq!(state.finish(1_000 + 24 * MINUTE), None);

        state.pause(1_000 + 10 * MINUTE);
        assert_eq!(phase(&state), &Phase::Paused { left: 15 * MINUTE });
        // a paused one never ends, however long
        assert_eq!(state.finish(u64::MAX), None);
        state.pause(1_000 + 20 * MINUTE);
        assert_eq!(phase(&state), &Phase::Paused { left: 15 * MINUTE }, "pausing twice loses nothing");

        state.resume(1_000 + 60 * MINUTE);
        assert_eq!(phase(&state), &Phase::Running { ends_at: 1_000 + 75 * MINUTE });
        let (session, at) = state.finish(1_000 + 80 * MINUTE).unwrap();
        assert_eq!((session.title.as_str(), at), ("Write the report", 1_000 + 75 * MINUTE));
        assert_eq!(phase(&state), &Phase::Done { at });
        assert_eq!(state.finish(u64::MAX), None, "it ends once");
        state.resume(0);
        assert_eq!(phase(&state), &Phase::Done { at });
    }

    #[test]
    fn says_how_far_it_is() {
        let mut state = FocusState::default();
        assert_eq!(state.status(0), None);
        state.start("", 90 * 60, true, 0);
        assert_eq!(state.status(0).as_deref(), Some("1 h 30 min left"));
        assert_eq!(state.status(30 * MINUTE).as_deref(), Some("1 h left"));
        assert_eq!(state.status(72 * MINUTE + 1).as_deref(), Some("18 min left"));
        assert_eq!(state.status(89 * MINUTE + 1).as_deref(), Some("less than a minute left"));
        let mut state = started();
        assert_eq!(state.status(1_000).as_deref(), Some("Write the report · 25 min left"));
        state.pause(1_000 + 5 * MINUTE);
        assert_eq!(state.status(u64::MAX).as_deref(), Some("Write the report · Paused, 20 min left"));
        state.resume(0);
        state.finish(u64::MAX);
        assert_eq!(state.status(0).as_deref(), Some("Write the report · Time’s up"));
    }

    #[test]
    fn says_what_is_up() {
        for (seconds, text) in [
            (25 * 60, "Your 25 minutes are up."), (60, "Your 1 minute is up."), (3600, "Your 1 hour is up."),
            (5400, "Your 1 hour 30 minutes are up."), (7200, "Your 2 hours are up."), (6, "Your 6 seconds are up."),
        ] {
            assert_eq!(over_text(seconds), text);
        }
    }

    #[test]
    fn titles_are_one_short_line() {
        assert_eq!(clean_title(" a\t\n b\u{7} "), "a b");
        assert_eq!(clean_title(""), "");
        assert_eq!(clean_title(&"é".repeat(200)).chars().count(), MAX_TITLE_CHARS);
        assert_eq!(clean_title(&format!("{} x", "a".repeat(MAX_TITLE_CHARS - 1))).chars().count(), MAX_TITLE_CHARS - 1);
    }

    #[test]
    fn a_session_survives_a_restart_and_a_bad_file_does_not_matter() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("focus.json");
        assert_eq!(load(&path), FocusState::default());
        let mut state = started();
        for how in [FocusState::pause, FocusState::resume] {
            how(&mut state, 5_000);
            save(&path, &state);
            assert_eq!(load(&path), state);
        }
        std::fs::write(&path, "{ not json").unwrap();
        assert_eq!(load(&path), FocusState::default());
        std::fs::write(&path, r#"{ "seconds": 99999999, "session": { "title": 5 } }"#).unwrap();
        assert_eq!(load(&path).session, None);
        std::fs::write(&path, r#"{ "seconds": 99999999 }"#).unwrap();
        assert_eq!(load(&path).seconds, MAX_SECONDS);
    }

    #[test]
    fn the_page_reads_the_state_as_it_is_sent() {
        let sent = serde_json::to_value(started()).unwrap();
        assert_eq!(sent["session"]["phase"], serde_json::json!({ "state": "running", "endsAt": 1_000 + 25 * MINUTE }));
        assert_eq!((sent["session"]["seconds"].as_u64(), sent["sound"].as_bool()), (Some(1500), Some(false)));
    }
}
