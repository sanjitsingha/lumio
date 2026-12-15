//! Key Click: clicks any button, link, tab or field of the window in front
//! with the keyboard. Each thing that can be clicked gets a label of a letter
//! or two; typing a label clicks it, and with Shift held right-clicks it.
//! Backspace takes back a letter; Esc, any other key or a click leaves.
//!
//! What can be clicked is read from the accessibility interface that screen
//! readers use (UI Automation on Windows); this module holds what does not
//! depend on the system: the labels, the letters typed, and the order.

use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager};

use crate::app_state::AppState;
use crate::capslock::geometry::Rect;
use crate::search::inbuilt::KEY_CLICK;
use crate::window_manager;

/// The letters of the labels: the home row and the keys next to it, typed
/// without moving the hands (as Vimium's).
pub const LETTERS: &str = "sadfjklewcmpgh";

/// Labels are left when nothing is typed for this long.
pub const IDLE: Duration = Duration::from_secs(30);

/// At most this many things are labelled: three letters each are enough.
pub const MAX_TARGETS: usize = 1500;

/// Labels for `count` things, each different and none the start of another,
/// so a label is clicked as soon as it is typed. As many as can have one
/// letter, the rest two (or three); Vimium's way of making them.
pub fn labels(count: usize, letters: &[char]) -> Vec<String> {
    // one letter cannot make two labels that do not start one another
    if count == 0 || letters.len() < 2 {
        return Vec::new();
    }
    let mut made = vec![String::new()];
    let mut taken = 0;
    // each label taken off the front is replaced by one per letter, longer by that letter
    while made.len() - taken < count || made.len() == 1 {
        let start = made[taken].clone();
        taken += 1;
        made.extend(letters.iter().map(|c| format!("{c}{start}")));
    }
    let mut chosen = made[taken..taken + count].to_vec();
    chosen.sort();
    // made back to front, so labels that share a first letter are spread out
    chosen.into_iter().map(|label| label.chars().rev().collect()).collect()
}

/// A key pressed while the labels are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    Letter(char),
    Backspace,
    /// Esc, or any other key: Key Click leaves.
    Leave,
}

/// What a press did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// The labels that still match changed.
    Narrowed,
    /// A letter that no label goes on with, or Backspace with nothing typed.
    Ignored,
    /// The label of this thing was typed in full.
    Chosen(usize),
    Left,
}

/// The letters typed so far against the labels shown.
#[derive(Debug, Clone)]
pub struct Session {
    labels: Vec<String>,
    typed: String,
}

impl Session {
    pub fn new(labels: Vec<String>) -> Self {
        Self { labels, typed: String::new() }
    }

    pub fn labels(&self) -> &[String] {
        &self.labels
    }

    pub fn typed(&self) -> &str {
        &self.typed
    }

    /// Whether the label of thing `i` still begins with what was typed.
    pub fn matches(&self, i: usize) -> bool {
        self.labels.get(i).is_some_and(|label| label.starts_with(&self.typed))
    }

    pub fn press(&mut self, press: Press) -> Step {
        match press {
            Press::Leave => Step::Left,
            Press::Backspace if self.typed.pop().is_some() => Step::Narrowed,
            Press::Backspace => Step::Ignored,
            Press::Letter(c) => {
                let next = format!("{}{}", self.typed, c.to_ascii_lowercase());
                if let Some(i) = self.labels.iter().position(|label| *label == next) {
                    return Step::Chosen(i);
                }
                if !self.labels.iter().any(|label| label.starts_with(&next)) {
                    return Step::Ignored;
                }
                self.typed = next;
                Step::Narrowed
            }
        }
    }
}

/// The places to label, in reading order (by rows of a few pixels, then left
/// to right), one for things that cover the same place, such as a list item
/// and the button that fills it, and at most [`MAX_TARGETS`].
pub fn arrange(mut places: Vec<Rect>) -> Vec<Rect> {
    const ROW: i32 = 6;
    places.retain(|r| r.width >= 4 && r.height >= 4);
    places.sort_by_key(|r| (r.y.div_euclid(ROW), r.x, r.y));
    let mut kept: Vec<Rect> = Vec::with_capacity(places.len().min(MAX_TARGETS));
    for place in places {
        if kept.len() == MAX_TARGETS {
            break;
        }
        if !kept.iter().any(|k| same_place(k, &place)) {
            kept.push(place);
        }
    }
    kept
}

fn same_place(a: &Rect, b: &Rect) -> bool {
    const NEAR: i32 = 3;
    (a.x - b.x).abs() <= NEAR
        && (a.y - b.y).abs() <= NEAR
        && (a.width - b.width).abs() <= NEAR
        && (a.height - b.height).abs() <= NEAR
}

/// Where a click on `place` goes: its middle.
// Windows clicks at a point and joins windows; Linux clicks through AT-SPI
#[cfg_attr(not(windows), allow(dead_code))]
pub fn click_point(place: &Rect) -> (i32, i32) {
    (place.x + place.width / 2, place.y + place.height / 2)
}

/// The part of `a` inside `b`, if any.
pub fn clip(a: &Rect, b: &Rect) -> Option<Rect> {
    let (left, top) = (a.x.max(b.x), a.y.max(b.y));
    let (right, bottom) = ((a.x + a.width).min(b.x + b.width), (a.y + a.height).min(b.y + b.height));
    (right > left && bottom > top).then_some(Rect { x: left, y: top, width: right - left, height: bottom - top })
}

/// The smallest rectangle holding both.
// Windows clicks at a point and joins windows; Linux clicks through AT-SPI
#[cfg_attr(not(windows), allow(dead_code))]
pub fn union(a: &Rect, b: &Rect) -> Rect {
    let (left, top) = (a.x.min(b.x), a.y.min(b.y));
    let (right, bottom) = ((a.x + a.width).max(b.x + b.width), (a.y + a.height).max(b.y + b.height));
    Rect { x: left, y: top, width: right - left, height: bottom - top }
}

/// Where the label (`width` × `height`) of `place` goes: at its left edge,
/// in the middle of its height, and inside `area` (where labels are shown).
pub fn label_at(place: &Rect, width: i32, height: i32, area: &Rect) -> (i32, i32) {
    let x = place.x;
    let y = place.y + (place.height - height) / 2;
    let x = x.min(area.x + area.width - width).max(area.x);
    let y = y.min(area.y + area.height - height).max(area.y);
    (x, y)
}

/// Whether Key Click works on this system.
pub fn supported() -> bool {
    crate::platform::key_click::supported()
}

/// Shows the labels on the window in front: from its hotkey, from Spotlight
/// (once Spotlight is gone and the window behind it is in front again), or
/// from Key Click's page.
pub fn show(app: &AppHandle) {
    let id = format!("lummo:{KEY_CLICK}");
    let installed = app.try_state::<AppState>().is_some_and(|state| !state.settings().inbuilt_off().contains(&id.as_str()));
    if !installed || !supported() {
        log::info!("Key Click is not installed or not supported here");
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        wait_for_spotlight(&app);
        if let Err(e) = crate::platform::key_click::show() {
            log::warn!("Key Click: {e}");
        }
    });
}

/// Spotlight hides once its command has run; until then it is in front.
fn wait_for_spotlight(app: &AppHandle) {
    let visible = || {
        app.get_webview_window(window_manager::SPOTLIGHT).and_then(|w| w.is_visible().ok()).unwrap_or(false)
    };
    if !visible() {
        return;
    }
    let deadline = Instant::now() + Duration::from_millis(1500);
    while visible() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(15));
    }
    // the window behind it takes the focus back
    std::thread::sleep(Duration::from_millis(120));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn letters(s: &str) -> Vec<char> {
        s.chars().collect()
    }

    #[test]
    fn labels_are_unique_and_none_starts_another() {
        for count in [0, 1, 3, 4, 13, 14, 15, 60, 196, 197, 700] {
            let made = labels(count, &letters(LETTERS));
            assert_eq!(made.len(), count);
            for (i, a) in made.iter().enumerate() {
                for (j, b) in made.iter().enumerate() {
                    assert!(i == j || !b.starts_with(a.as_str()), "{a} starts {b} ({count} labels)");
                }
            }
        }
    }

    #[test]
    fn as_many_labels_as_can_have_one_letter_do() {
        assert_eq!(labels(3, &letters("abc")), ["a", "b", "c"]);
        // one letter gives way to the two-letter labels that start with it
        assert_eq!(labels(4, &letters("abc")), ["aa", "b", "ab", "c"]);
        assert!(labels(14, &letters(LETTERS)).iter().all(|l| l.len() == 1));
        assert!(labels(196, &letters(LETTERS)).iter().all(|l| l.len() == 2));
        assert!(labels(197, &letters(LETTERS)).iter().any(|l| l.len() == 3));
    }

    #[test]
    fn typing_a_label_chooses_its_thing() {
        let mut session = Session::new(labels(4, &letters("abc")));
        // "aa", "b", "ab", "c"
        assert_eq!(session.press(Press::Letter('x')), Step::Ignored);
        assert_eq!(session.press(Press::Letter('A')), Step::Narrowed, "capitals count");
        assert!(session.matches(0) && !session.matches(1) && session.matches(2));
        assert_eq!(session.press(Press::Letter('c')), Step::Ignored, "no label goes on with it");
        assert_eq!(session.press(Press::Backspace), Step::Narrowed);
        assert_eq!(session.typed(), "");
        assert_eq!(session.press(Press::Backspace), Step::Ignored);
        assert_eq!(session.press(Press::Letter('a')), Step::Narrowed);
        assert_eq!(session.press(Press::Letter('b')), Step::Chosen(2));
        assert_eq!(Session::new(labels(4, &letters("abc"))).press(Press::Letter('c')), Step::Chosen(3));
        assert_eq!(session.press(Press::Leave), Step::Left);
    }

    #[test]
    fn places_are_read_in_rows_and_each_is_labelled_once() {
        let r = |x, y, width, height| Rect { x, y, width, height };
        let arranged = arrange(vec![
            r(300, 12, 80, 24),
            r(10, 10, 80, 24),
            // the button filling the list item above, a pixel off
            r(11, 11, 79, 23),
            r(10, 100, 200, 30),
            // too small to be a target
            r(500, 10, 2, 20),
        ]);
        assert_eq!(arranged, [r(10, 10, 80, 24), r(300, 12, 80, 24), r(10, 100, 200, 30)]);
        assert_eq!(click_point(&r(10, 100, 200, 30)), (110, 115));
    }

    #[test]
    fn rectangles_are_clipped_and_joined() {
        let r = |x, y, width, height| Rect { x, y, width, height };
        assert_eq!(clip(&r(-20, 10, 100, 50), &r(0, 0, 1920, 1080)), Some(r(0, 10, 80, 50)));
        assert_eq!(clip(&r(2000, 10, 100, 50), &r(0, 0, 1920, 1080)), None);
        assert_eq!(union(&r(0, 0, 10, 10), &r(20, 5, 10, 30)), r(0, 0, 30, 35));
    }

    #[test]
    fn labels_sit_at_the_left_in_the_middle_and_on_screen() {
        let r = |x, y, width, height| Rect { x, y, width, height };
        let area = r(0, 0, 1000, 800);
        assert_eq!(label_at(&r(100, 100, 200, 40), 20, 16, &area), (100, 112));
        // at the bottom right corner: kept inside
        assert_eq!(label_at(&r(990, 795, 30, 10), 20, 16, &area), (980, 784));
    }
}
