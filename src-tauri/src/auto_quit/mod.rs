//! Auto Quit: quits the applications chosen in Settings → Auto Quit once they
//! were not used, or were open, for as long as each rule says, once the user
//! is away, or at a time of day. "Not used for" and "Open for" wait until none
//! of the app's windows has the keyboard; a time of day is kept to the minute.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::app_state::AppState;
use crate::platform::auto_quit::{self as platform, OpenWindow};
use crate::storage::settings::{AutoQuitRule, QuitWhen};

/// How often the open windows are looked at, while there is a rule.
const CHECK_EVERY: Duration = Duration::from_secs(10);
/// An app that was asked to quit is left alone this long, while it closes.
const QUIT_GRACE_MS: u64 = 60_000;

/// What Lummo saw of one app.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Seen {
    /// When its first window was seen, in ms since 1970.
    opened: u64,
    /// When one of its windows last had the keyboard.
    used: u64,
}

#[derive(Default)]
struct Tracker {
    running: HashMap<String, Seen>,
    /// When each app was last quit by Lummo.
    quit: HashMap<String, u64>,
    /// The local time of the last look, in minutes since 1970 as the clock on the wall says.
    last_local: Option<i64>,
    /// The day each app was last quit at its time of day, so that it is once a day.
    fired: HashMap<String, i64>,
}

static TRACKER: Mutex<Option<Tracker>> = Mutex::new(None);

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Whether the clock passed `at` (minutes after midnight) after `from` and up to `to`.
fn passed(from: i64, to: i64, at: u32) -> bool {
    const DAY: i64 = 24 * 60;
    let last = (to - i64::from(at)).div_euclid(DAY) * DAY + i64::from(at);
    last > from && last <= to
}

/// The day of a rule's time `at` when it is due now: during its minute, or
/// passed since the last look (the computer slept through it); else None.
fn time_of_day_due(last: Option<i64>, now: Option<i64>, at: u32) -> Option<i64> {
    const DAY: i64 = 24 * 60;
    let now = now?;
    let in_its_minute = now.rem_euclid(DAY) == i64::from(at);
    let slept_through = last.is_some_and(|from| passed(from, now, at));
    (in_its_minute || slept_through).then(|| (now - i64::from(at)).div_euclid(DAY))
}

/// What the user and the clock are doing now.
struct Now {
    ms: u64,
    /// How long the keyboard and mouse were not touched, if known.
    idle_ms: Option<u64>,
    /// Local time in minutes since 1970, if known.
    local: Option<i64>,
}

/// Takes what is open now into account and returns the apps whose time has come.
fn decide(tracker: &mut Tracker, rules: &[AutoQuitRule], windows: &[OpenWindow], now: &Now) -> Vec<String> {
    let mut due = Vec::new();
    let running = |app: &String| windows.iter().any(|w| &w.app_id == app);
    tracker.running.retain(|app, _| running(app));
    let last_local = tracker.last_local;
    tracker.last_local = now.local;
    for rule in rules {
        let mine: Vec<&OpenWindow> = windows.iter().filter(|w| w.app_id == rule.app).collect();
        if mine.is_empty() {
            continue;
        }
        let focused = mine.iter().any(|w| w.focused);
        let seen = tracker.running.entry(rule.app.clone()).or_insert(Seen { opened: now.ms, used: now.ms });
        if focused {
            seen.used = now.ms;
        }
        let seen = *seen;
        if tracker.quit.get(&rule.app).is_some_and(|at| now.ms.saturating_sub(*at) < QUIT_GRACE_MS) {
            continue;
        }
        let time = u64::from(rule.minutes) * 60_000;
        let quit = match rule.when {
            // nobody is there to be disturbed
            QuitWhen::Away => now.idle_ms.is_some_and(|idle| idle >= time),
            // a time of day is meant to the minute, also for the app in use
            QuitWhen::At => match time_of_day_due(last_local, now.local, rule.at) {
                Some(day) if tracker.fired.get(&rule.app) != Some(&day) => {
                    tracker.fired.insert(rule.app.clone(), day);
                    true
                }
                _ => false,
            },
            // the others never under the user's hands
            _ if focused => false,
            QuitWhen::Unused => now.ms.saturating_sub(seen.used) >= time,
            QuitWhen::Open => now.ms.saturating_sub(seen.opened) >= time,
        };
        if quit {
            due.push(rule.app.clone());
        }
    }
    due
}

/// Watches the open windows for as long as Lummo runs.
pub fn start(app: &AppHandle) {
    if !platform::SUPPORTED {
        return;
    }
    let app = app.clone();
    let spawned = std::thread::Builder::new().name("lummo-auto-quit".into()).spawn(move || loop {
        check(&app);
        std::thread::sleep(CHECK_EVERY);
    });
    if let Err(e) = spawned {
        log::error!("auto quit cannot run: {e}");
    }
}

fn check(app: &AppHandle) {
    let state = app.state::<AppState>();
    let all = state.settings();
    let removed = all.addons.is_removed("autoquit");
    let settings = all.auto_quit;
    let rules = settings.rules;
    let mut guard = TRACKER.lock().unwrap_or_else(|e| e.into_inner());
    let tracker = guard.get_or_insert_with(Tracker::default);
    // turned off: nothing is watched, and every rule starts over once it is on again
    if rules.is_empty() || !settings.enabled || removed {
        tracker.running.clear();
        return;
    }
    // nothing is decided on a window list that could not be read
    let apps: Vec<String> = rules.iter().map(|r| r.app.clone()).collect();
    let Some(windows) = platform::windows(&apps) else { return };
    let now = Now { ms: now_ms(), idle_ms: platform::idle_ms(), local: platform::local_minutes() };
    for app_id in decide(tracker, &rules, &windows, &now) {
        let rule = rules.iter().find(|r| r.app == app_id).expect("decided from the rules");
        let exec = state.engine.apps.target(&app_id);
        match platform::quit(&app_id, &windows, exec.as_deref()) {
            Ok(()) => {
                let why = match rule.when {
                    QuitWhen::Unused => format!("not used for {} min", rule.minutes),
                    QuitWhen::Open => format!("open for {} min", rule.minutes),
                    QuitWhen::Away => format!("away for {} min", rule.minutes),
                    QuitWhen::At => format!("at {:02}:{:02}", rule.at / 60, rule.at % 60),
                };
                log::info!("auto quit: asked {app_id} to quit ({why})");
                if settings.completion_sound {
                    crate::focus::play_completion_sound(app);
                }
                tracker.quit.insert(app_id.clone(), now.ms);
                tracker.running.remove(&app_id);
            }
            Err(e) => {
                log::warn!("auto quit: could not quit {app_id}: {e}");
                // tried again after the grace, not every few seconds
                tracker.quit.insert(app_id, now.ms);
            }
        }
    }
}

/// What the Auto Quit page says of one app.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStatus {
    pub app: String,
    pub running: bool,
    /// When one of its windows last had the keyboard, while it runs.
    pub used_at: Option<u64>,
    pub opened_at: Option<u64>,
    /// When Lummo last quit it.
    pub quit_at: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub supported: bool,
    pub apps: Vec<AppStatus>,
}

pub fn status(app: &AppHandle) -> Status {
    let rules = app.state::<AppState>().settings().auto_quit.rules;
    let guard = TRACKER.lock().unwrap_or_else(|e| e.into_inner());
    let apps = rules
        .iter()
        .map(|rule| {
            let seen = guard.as_ref().and_then(|t| t.running.get(&rule.app));
            AppStatus {
                app: rule.app.clone(),
                running: seen.is_some(),
                used_at: seen.map(|s| s.used),
                opened_at: seen.map(|s| s.opened),
                quit_at: guard.as_ref().and_then(|t| t.quit.get(&rule.app).copied()),
            }
        })
        .collect();
    Status { supported: platform::SUPPORTED, apps }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: u64 = 60_000;

    fn rule(app: &str, when: QuitWhen, minutes: u32) -> AutoQuitRule {
        AutoQuitRule { app: app.into(), when, minutes, at: 23 * 60 }
    }

    fn window(app: &str, focused: bool) -> OpenWindow {
        OpenWindow { app_id: app.into(), focused, ..Default::default() }
    }

    fn at(ms: u64) -> Now {
        Now { ms, idle_ms: None, local: None }
    }

    #[test]
    fn an_app_not_used_for_its_time_is_quit() {
        let mut t = Tracker::default();
        let rules = [rule("helium.desktop", QuitWhen::Unused, 30)];
        let open = [window("helium.desktop", false), window("code.desktop", true)];
        assert!(decide(&mut t, &rules, &open, &at(0)).is_empty());
        assert!(decide(&mut t, &rules, &open, &at(29 * MIN)).is_empty());
        // used again: its time starts over
        assert!(decide(&mut t, &rules, &[window("helium.desktop", true)], &at(29 * MIN)).is_empty());
        assert!(decide(&mut t, &rules, &open, &at(58 * MIN)).is_empty());
        assert_eq!(decide(&mut t, &rules, &open, &at(59 * MIN)), ["helium.desktop"]);
    }

    #[test]
    fn an_app_open_for_its_time_is_quit_once_it_is_left() {
        let mut t = Tracker::default();
        let rules = [rule("slack.desktop", QuitWhen::Open, 60)];
        assert!(decide(&mut t, &rules, &[window("slack.desktop", true)], &at(0)).is_empty());
        // never while it is in use
        assert!(decide(&mut t, &rules, &[window("slack.desktop", true)], &at(90 * MIN)).is_empty());
        assert_eq!(decide(&mut t, &rules, &[window("slack.desktop", false)], &at(91 * MIN)), ["slack.desktop"]);
    }

    #[test]
    fn closed_and_opened_again_starts_over_and_a_quit_app_gets_time_to_close() {
        let mut t = Tracker::default();
        let rules = [rule("a.desktop", QuitWhen::Open, 5)];
        decide(&mut t, &rules, &[window("a.desktop", false)], &at(0));
        decide(&mut t, &rules, &[], &at(4 * MIN));
        assert!(decide(&mut t, &rules, &[window("a.desktop", false)], &at(6 * MIN)).is_empty());
        assert_eq!(decide(&mut t, &rules, &[window("a.desktop", false)], &at(11 * MIN)), ["a.desktop"]);
        t.quit.insert("a.desktop".into(), 11 * MIN);
        assert!(decide(&mut t, &rules, &[window("a.desktop", false)], &at(11 * MIN + 30_000)).is_empty());
        assert_eq!(decide(&mut t, &rules, &[window("a.desktop", false)], &at(12 * MIN)), ["a.desktop"]);
        // apps without a rule are never quit
        assert!(decide(&mut t, &[], &[window("b.desktop", false)], &at(99 * MIN)).is_empty());
    }

    #[test]
    fn an_app_is_quit_once_the_user_is_away_even_if_it_has_the_keyboard() {
        let mut t = Tracker::default();
        let rules = [rule("game.desktop", QuitWhen::Away, 20)];
        let open = [window("game.desktop", true)];
        let away = |minutes: u64| Now { ms: 0, idle_ms: Some(minutes * MIN), local: None };
        assert!(decide(&mut t, &rules, &open, &away(19)).is_empty());
        assert_eq!(decide(&mut t, &rules, &open, &away(20)), ["game.desktop"]);
        // without an idle time, never
        assert!(decide(&mut Tracker::default(), &rules, &open, &at(99 * MIN)).is_empty());
    }

    #[test]
    fn an_app_is_quit_at_its_time_of_day_once() {
        let day = 24 * 60 * 400;
        let clock = |h: i64, m: i64| Now { ms: 0, idle_ms: None, local: Some(day + h * 60 + m) };
        let mut t = Tracker::default();
        let rules = [AutoQuitRule { at: 23 * 60, ..rule("mail.desktop", QuitWhen::At, 0) }];
        let (left, used) = ([window("mail.desktop", false)], [window("mail.desktop", true)]);
        assert!(decide(&mut t, &rules, &used, &clock(22, 59)).is_empty());
        // on time, even while it is in use
        assert_eq!(decide(&mut t, &rules, &used, &clock(23, 0)), ["mail.desktop"]);
        // opened again in that minute or later that night: not again until the next day
        t.quit.clear();
        assert!(decide(&mut t, &rules, &left, &clock(23, 0)).is_empty());
        assert!(decide(&mut t, &rules, &left, &clock(23, 30)).is_empty());
        assert!(decide(&mut t, &rules, &left, &clock(24 + 22, 59)).is_empty());
        assert_eq!(decide(&mut t, &rules, &left, &clock(24 + 23, 0)), ["mail.desktop"]);
        // a computer asleep over the time quits it on waking; past midnight too
        assert!(passed(day + 22 * 60, day + 24 * 60 + 60, 23 * 60));
        assert!(passed(day + 23 * 60 + 50, day + 24 * 60 + 10, 0));
        assert!(!passed(day + 23 * 60, day + 23 * 60 + 10, 23 * 60));
    }

    #[test]
    fn a_rule_set_for_the_minute_it_is_quits_at_once() {
        let day = 24 * 60 * 400;
        let mut t = Tracker::default();
        let rules = [AutoQuitRule { at: 17 * 60 + 40, ..rule("appcenter.desktop", QuitWhen::At, 0) }];
        // Lummo's very first look, during that minute
        let now = Now { ms: 0, idle_ms: None, local: Some(day + 17 * 60 + 40) };
        assert_eq!(decide(&mut t, &rules, &[window("appcenter.desktop", false)], &now), ["appcenter.desktop"]);
        // asleep through it, waking later: quit on waking
        let mut t = Tracker { last_local: Some(day + 17 * 60), ..Default::default() };
        let now = Now { ms: 0, idle_ms: None, local: Some(day + 18 * 60) };
        assert_eq!(decide(&mut t, &rules, &[window("appcenter.desktop", false)], &now), ["appcenter.desktop"]);
    }
}
