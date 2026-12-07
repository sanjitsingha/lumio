//! Typing a snippet's keyword in any app puts the snippet in its place.
//!
//! The platform watches the keyboard (`platform::{windows,linux}::typing`) and tells
//! each character typed, each Backspace, and each break: a shortcut, a key
//! that moves the caret, a click, another window in front. [`Typed`] keeps
//! only as much of it as the longest keyword can reach back, in memory, and
//! says when it ends with a keyword that is not the end of a longer word. The
//! keyword is then taken out again and the snippet, filled in, put in its
//! place, in any app but Lummo itself and those Super Snippet is turned off in.
//!
//! The keyboard is watched only while Super Snippet is on and a snippet has a
//! keyword. Nothing typed is ever logged or written down.

use std::sync::{Mutex, RwLock};

use tauri::{AppHandle, Manager};

use super::Snippet;
use crate::app_state::AppState;

/// The fewest characters kept, so a break is noticed even before a keyword.
const KEPT_AT_LEAST: usize = 64;

/// What the keyboard did, as far as keywords care.
#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// A character typed, with the keyboard layout of the window in front.
    Char(char),
    Backspace,
    /// What was typed before cannot be followed: the caret moved, a shortcut
    /// was pressed, another window came to the front.
    Break,
}

/// The end of what has been typed since the last break.
#[derive(Debug, Default)]
pub struct Typed {
    chars: Vec<char>,
}

#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
impl Typed {
    /// Follows one key; when what was typed now ends with one of `keywords`
    /// (longest first), that keyword, and the typing starts over.
    pub fn key<'k>(&mut self, key: Key, keywords: &'k [Keyword]) -> Option<&'k Keyword> {
        match key {
            Key::Char(c) => self.chars.push(c),
            Key::Backspace => {
                self.chars.pop();
                return None;
            }
            Key::Break => {
                self.chars.clear();
                return None;
            }
        }
        let found = keywords.iter().find(|k| self.ends_with(&k.chars));
        if found.is_some() {
            self.chars.clear();
        } else {
            let keep = keywords.first().map_or(0, |k| k.chars.len() + 1).max(KEPT_AT_LEAST);
            if self.chars.len() > keep * 2 {
                self.chars.drain(..self.chars.len() - keep);
            }
        }
        found
    }

    /// Ends with `keyword`, and what comes before it, if anything, is not a
    /// letter or digit: `/addr` is not found in `path/addr`.
    fn ends_with(&self, keyword: &[char]) -> bool {
        let Some(start) = self.chars.len().checked_sub(keyword.len()) else { return false };
        self.chars[start..] == *keyword && start.checked_sub(1).is_none_or(|before| !self.chars[before].is_alphanumeric())
    }
}

/// A snippet's keyword, as it is looked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keyword {
    pub chars: Vec<char>,
    /// The snippet's ID.
    pub snippet: String,
}

/// The keywords of `snippets`, longest first, so `/addr2` wins over `/addr`.
pub fn keywords(snippets: &[Snippet]) -> Vec<Keyword> {
    let mut keywords: Vec<Keyword> = snippets
        .iter()
        .filter_map(|s| s.keyword.as_deref().filter(|k| !k.is_empty()).map(|k| Keyword { chars: k.chars().collect(), snippet: s.id.clone() }))
        .collect();
    keywords.sort_by_key(|k| std::cmp::Reverse(k.chars.len()));
    keywords
}

/// Super Snippet's typing in other apps: the keywords looked for, what has
/// been typed, and the keyboard being watched.
#[derive(Default)]
pub struct Expansion {
    #[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
    keywords: RwLock<Vec<Keyword>>,
    #[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
    typed: Mutex<Typed>,
    #[cfg(windows)]
    watching: Mutex<Option<crate::platform::windows::typing::Typing>>,
    #[cfg(target_os = "linux")]
    watching: Mutex<Option<crate::platform::linux::typing::Typing>>,
}

/// Takes in the snippets' keywords as they are now, and watches the keyboard
/// or stops, as the settings and the keywords say.
pub fn update(app: &AppHandle, snippets: &[Snippet]) {
    let Some(expansion) = app.try_state::<Expansion>() else { return };
    let keywords = keywords(snippets);
    let any = !keywords.is_empty();
    *expansion.keywords.write().unwrap_or_else(|e| e.into_inner()) = keywords;
    let settings = app.state::<AppState>().settings();
    let on = any && settings.super_snippet.enabled && !settings.addons.is_removed("supersnippet");
    watch(app, &expansion, on);
}

#[cfg(any(windows, target_os = "linux"))]
fn watch(app: &AppHandle, expansion: &Expansion, on: bool) {
    #[cfg(target_os = "linux")]
    use crate::platform::linux::typing::Typing;
    #[cfg(windows)]
    use crate::platform::windows::typing::Typing;
    let mut watching = expansion.watching.lock().unwrap_or_else(|e| e.into_inner());
    if on == watching.is_some() {
        return;
    }
    if !on {
        *watching = None;
        expansion.typed.lock().unwrap_or_else(|e| e.into_inner()).key(Key::Break, &[]);
        log::info!("snippets: keywords are no longer watched for");
        return;
    }
    let app = app.clone();
    match Typing::watch(move |key| on_key(&app, key)) {
        Ok(typing) => {
            *watching = Some(typing);
            log::info!("snippets: watching for keywords");
        }
        Err(e) => log::error!("snippets: keywords cannot be watched for: {e}"),
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
fn watch(_app: &AppHandle, _expansion: &Expansion, _on: bool) {}

/// One key from the keyboard, on the thread that follows them.
#[cfg(any(windows, target_os = "linux"))]
fn on_key(app: &AppHandle, key: Key) {
    let Some(expansion) = app.try_state::<Expansion>() else { return };
    let found = {
        let keywords = expansion.keywords.read().unwrap_or_else(|e| e.into_inner());
        let mut typed = expansion.typed.lock().unwrap_or_else(|e| e.into_inner());
        typed.key(key, &keywords).cloned()
    };
    if let Some(keyword) = found {
        expand(app, &keyword);
    }
}

/// Puts the snippet in place of its keyword, just typed, in the app in front.
#[cfg(any(windows, target_os = "linux"))]
fn expand(app: &AppHandle, keyword: &Keyword) {
    #[cfg(target_os = "linux")]
    use crate::platform::linux::typing;
    #[cfg(windows)]
    use crate::platform::windows::typing;
    let settings = app.state::<AppState>().settings().super_snippet;
    if !settings.enabled || typing::lummo_in_front() {
        return;
    }
    if !settings.disabled_applications.is_empty() {
        #[cfg(windows)]
        let front = crate::platform::windows::auto_quit::foreground_app(&settings.disabled_applications);
        #[cfg(target_os = "linux")]
        let front = typing::front_app();
        if front.is_some_and(|app| settings.disabled_applications.contains(&app)) {
            return;
        }
    }
    let rendered = match super::fill(app, &keyword.snippet, &Default::default()) {
        Ok((_, rendered)) => rendered,
        // why, but never what: that is the user's text
        Err(e) => return log::warn!("snippets: a keyword was typed, but its snippet could not be filled in: {e}"),
    };
    // which snippet, never what was typed
    log::info!("snippets: a keyword was typed, putting snippet {} in its place", keyword.snippet);
    typing::keys_up();
    let erase = keyword.chars.len();
    let put = if typing::quick_to_type(&rendered.text) {
        typing::erase(erase).and_then(|()| typing::type_text(&rendered.text))
    } else {
        crate::clips::paste_text(app, &rendered.text, || typing::erase(erase).and_then(|()| typing::paste()))
    };
    if let Err(e) = put {
        return log::warn!("snippets: a snippet could not be put in: {e}");
    }
    if let Some(back) = rendered.cursor_from_end.filter(|&n| n > 0) {
        if let Err(e) = typing::press_left(back) {
            log::warn!("snippets: the cursor could not be moved: {e}");
        }
    }
    super::used(app, &keyword.snippet);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keyword(text: &str) -> Keyword {
        Keyword { chars: text.chars().collect(), snippet: text.to_string() }
    }

    fn spelled(keyword: &Keyword) -> String {
        keyword.chars.iter().collect()
    }

    fn keywords(texts: &[&str]) -> Vec<Keyword> {
        let mut all: Vec<Keyword> = texts.iter().map(|t| keyword(t)).collect();
        all.sort_by_key(|k| std::cmp::Reverse(k.chars.len()));
        all
    }

    /// The keywords found while typing `text`, `\u{8}` a Backspace and `|` a break.
    fn found(text: &str, kws: &[Keyword]) -> Vec<String> {
        let mut typed = Typed::default();
        text.chars()
            .filter_map(|c| {
                let key = match c {
                    '\u{8}' => Key::Backspace,
                    '|' => Key::Break,
                    c => Key::Char(c),
                };
                typed.key(key, kws).map(spelled)
            })
            .collect()
    }

    #[test]
    fn a_keyword_is_found_as_its_last_character_is_typed() {
        let kws = keywords(&["/addr", "/sig"]);
        assert_eq!(found("/addr", &kws), ["/addr"]);
        assert_eq!(found("Dear Sir, /sig", &kws), ["/sig"]);
        assert_eq!(found("/ad", &kws), Vec::<String>::new());
        // found again after it was put in
        assert_eq!(found("/sig and /sig", &kws), ["/sig", "/sig"]);
    }

    #[test]
    fn not_at_the_end_of_a_longer_word() {
        let kws = keywords(&["/home", ";addr"]);
        assert_eq!(found("https://site.com/home", &kws), Vec::<String>::new());
        assert_eq!(found("my;addr", &kws), Vec::<String>::new());
        assert_eq!(found("(/home", &kws), ["/home"]);
        assert_eq!(found("C:/home", &kws), ["/home"]);
    }

    #[test]
    fn the_longest_keyword_that_fits_wins() {
        // "/addr" is found first as it is typed; "/addr2" only when typed apart
        let kws = keywords(&["/addr", "/addr2"]);
        assert_eq!(found("/addr", &kws), ["/addr"]);
        let kws = keywords(&["/a2", "/b/a2"]);
        assert_eq!(found("/b/a2", &kws), ["/b/a2"]);
    }

    #[test]
    fn backspaces_and_breaks_are_followed() {
        let kws = keywords(&["/sig"]);
        assert_eq!(found("/six\u{8}g", &kws), ["/sig"]);
        assert_eq!(found("/si|g", &kws), Vec::<String>::new());
        assert_eq!(found("/si\u{8}\u{8}\u{8}\u{8}/sig", &kws), ["/sig"]);
        // a break is a start: what comes before cannot make it part of a word
        assert_eq!(found("abc|/sig", &kws), ["/sig"]);
    }

    #[test]
    fn keywords_in_other_scripts_and_long_typing() {
        let kws = keywords(&["/ঘর", "/🙏"]);
        assert_eq!(found("ঠিকানা /ঘর", &kws), ["/ঘর"]);
        assert_eq!(found("/🙏", &kws), ["/🙏"]);
        let long = "a ".repeat(500) + "/ঘর";
        assert_eq!(found(&long, &kws), ["/ঘর"]);
    }

    #[test]
    fn snippets_without_keywords_are_not_looked_for() {
        let snippet = |id: &str, keyword: Option<&str>| Snippet {
            id: id.into(),
            name: id.into(),
            text: String::new(),
            keyword: keyword.map(str::to_string),
            tags: Vec::new(),
            pinned: false,
            use_count: 0,
            last_used_at: None,
            created_at: 0,
            updated_at: 0,
        };
        let found = super::keywords(&[snippet("a", Some("/a")), snippet("b", None), snippet("c", Some("/abc"))]);
        assert_eq!(found.iter().map(|k| (spelled(k), k.snippet.as_str())).collect::<Vec<_>>(), [("/abc".to_string(), "c"), ("/a".to_string(), "a")]);
    }
}
