//! The snippets themselves: what one is, what makes one valid, and how they
//! are kept (`snippets.json` in Lummo's data folder), imported and exported.

use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use time::PlainDateTime;

use super::placeholder::{self, Context};
use crate::storage::json_store;

/// Of the file: a later Lummo that changes it reads this to know what it has.
const VERSION: u32 = 1;
pub const MAX_TEXT: usize = 65_536;
pub const MAX_KEYWORD: usize = 32;
const MAX_NAME: usize = 200;
const MAX_TAGS: usize = 20;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snippet {
    pub id: String,
    pub name: String,
    pub text: String,
    /// Typed anywhere, it is replaced by the text.
    #[serde(default)]
    pub keyword: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub use_count: u64,
    /// Seconds since 1970, like the times below.
    #[serde(default)]
    pub last_used_at: Option<u64>,
    #[serde(default)]
    pub created_at: u64,
    #[serde(default)]
    pub updated_at: u64,
}

/// What the editor sends: a new snippet (no id) or a change to one.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Draft {
    pub id: Option<String>,
    pub name: String,
    pub text: String,
    pub keyword: Option<String>,
    pub tags: Vec<String>,
}

/// What is wrong with a draft (it cannot be saved) and what is worth a word.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Check {
    pub errors: Vec<Problem>,
    pub warnings: Vec<Problem>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Problem {
    /// "name", "text" or "keyword": where the editor shows it.
    pub field: &'static str,
    pub message: String,
}

impl Check {
    fn error(&mut self, field: &'static str, message: impl Into<String>) {
        self.errors.push(Problem { field, message: message.into() });
    }

    fn warning(&mut self, field: &'static str, message: impl Into<String>) {
        self.warnings.push(Problem { field, message: message.into() });
    }

    /// The errors in one sentence, for a draft saved without the editor.
    pub fn summary(&self) -> String {
        self.errors.iter().map(|p| p.message.as_str()).collect::<Vec<_>>().join(" ")
    }
}

/// A snippet as exported and imported: Raycast's snippet format.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Portable {
    pub name: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keyword: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSummary {
    pub imported: usize,
    /// Already there: the same name and text.
    pub skipped: usize,
    /// Without a name or text, or too long.
    pub invalid: usize,
    /// Imported without their keyword, which another snippet has or which is not valid.
    pub keyword_dropped: Vec<String>,
}

/// Why a keyword cannot be one; none when it can.
pub fn keyword_problem(keyword: &str) -> Option<String> {
    if keyword.chars().count() > MAX_KEYWORD {
        return Some(format!("A keyword has at most {MAX_KEYWORD} characters."));
    }
    let c = keyword.chars().find(|c| c.is_whitespace() || c.is_control() || matches!(c, '"' | '\'' | '`'))?;
    Some(if c.is_whitespace() || c.is_control() {
        "A keyword cannot have spaces in it.".into()
    } else {
        "A keyword cannot have quotation marks or backticks in it.".into()
    })
}

/// No surrounding spaces; empty is none.
fn clean_keyword(keyword: Option<&str>) -> Option<String> {
    keyword.map(str::trim).filter(|k| !k.is_empty()).map(str::to_string)
}

/// Trimmed, without empty ones or the same tag twice.
fn clean_tags(tags: &[String]) -> Vec<String> {
    let mut clean: Vec<String> = Vec::new();
    for tag in tags.iter().map(|t| t.trim()).filter(|t| !t.is_empty()) {
        if !clean.iter().any(|c| c.to_lowercase() == tag.to_lowercase()) && clean.len() < MAX_TAGS {
            clean.push(tag.to_string());
        }
    }
    clean
}

#[derive(Debug, Default)]
pub struct Store {
    snippets: Vec<Snippet>,
}

/// Fills a draft in to find what in it is wrong: other snippets as they are,
/// the draft in place of the one it changes, nothing on the clipboard.
struct Checking<'a> {
    store: &'a Store,
    draft: &'a Draft,
    now: PlainDateTime,
}

impl Context for Checking<'_> {
    fn now(&self) -> PlainDateTime {
        self.now
    }
    fn clipboard(&self, _offset: usize) -> Option<String> {
        None
    }
    fn snippet(&self, name: &str) -> Option<String> {
        if name == self.draft.name.trim() {
            return Some(self.draft.text.clone());
        }
        self.store.others(self.draft.id.as_deref()).find(|s| s.name == name).map(|s| s.text.clone())
    }
    fn argument(&self, _key: &str) -> Option<String> {
        None
    }
    fn uuid(&self) -> String {
        String::new()
    }
}

impl Store {
    pub fn all(&self) -> &[Snippet] {
        &self.snippets
    }

    pub fn get(&self, id: &str) -> Option<&Snippet> {
        self.snippets.iter().find(|s| s.id == id)
    }

    /// The snippet `{snippet name="…"}` means: the first of that name.
    pub fn named(&self, name: &str) -> Option<&Snippet> {
        self.snippets.iter().find(|s| s.name == name)
    }

    /// Every snippet but the one with `id`.
    fn others<'a>(&'a self, id: Option<&'a str>) -> impl Iterator<Item = &'a Snippet> {
        self.snippets.iter().filter(move |s| Some(s.id.as_str()) != id)
    }

    /// What is wrong with a draft, and what is worth a word. `now` fills in
    /// dates, which only need to be a time the draft can be written for.
    pub fn check(&self, draft: &Draft, now: PlainDateTime) -> Check {
        let mut check = Check::default();
        let name = draft.name.trim();
        if name.is_empty() {
            check.error("name", "Give the snippet a name.");
        } else if name.chars().count() > MAX_NAME {
            check.error("name", format!("A name has at most {MAX_NAME} characters."));
        }

        let length = draft.text.chars().count();
        if draft.text.trim().is_empty() {
            check.error("text", "Write the text the snippet puts in.");
        } else if length > MAX_TEXT {
            check.error("text", format!("A snippet has at most 65,536 characters; this one has {length}."));
        } else {
            let ctx = Checking { store: self, draft, now };
            match placeholder::render(&draft.text, Some(name), &ctx) {
                Err(message) => check.error("text", message),
                Ok(rendered) => {
                    for unknown in rendered.unknown {
                        check.warning("text", format!("{{{unknown}}} is not a placeholder Lummo knows, so it is put in as it is written."));
                    }
                }
            }
        }

        if let Some(keyword) = clean_keyword(draft.keyword.as_deref()) {
            if let Some(problem) = keyword_problem(&keyword) {
                check.error("keyword", problem);
            } else if let Some(other) = self.others(draft.id.as_deref()).find(|s| s.keyword.as_deref() == Some(keyword.as_str())) {
                check.error("keyword", format!("“{keyword}” is already the keyword of “{}”.", other.name));
            } else {
                for other in self.others(draft.id.as_deref()) {
                    let Some(theirs) = other.keyword.as_deref() else { continue };
                    if theirs.starts_with(keyword.as_str()) {
                        check.warning("keyword", format!("“{theirs}” ({}) starts with “{keyword}”, so typing it puts this snippet in first.", other.name));
                    } else if keyword.starts_with(theirs) {
                        check.warning("keyword", format!("“{keyword}” starts with “{theirs}” ({}), so typing it puts that snippet in first.", other.name));
                    }
                }
            }
        }
        check
    }

    /// Saves a draft: a new snippet, or the change to one. `id` names a new one.
    pub fn save(&mut self, draft: &Draft, now: PlainDateTime, seconds: u64, id: impl FnOnce() -> String) -> Result<Snippet, Check> {
        let check = self.check(draft, now);
        if !check.errors.is_empty() {
            return Err(check);
        }
        let (name, text, keyword, tags) =
            (draft.name.trim().to_string(), draft.text.clone(), clean_keyword(draft.keyword.as_deref()), clean_tags(&draft.tags));
        if let Some(existing) = draft.id.as_deref() {
            let Some(snippet) = self.snippets.iter_mut().find(|s| s.id == existing) else {
                let mut gone = Check::default();
                gone.error("name", "This snippet was deleted.");
                return Err(gone);
            };
            snippet.name = name;
            snippet.text = text;
            snippet.keyword = keyword;
            snippet.tags = tags;
            snippet.updated_at = seconds;
            return Ok(snippet.clone());
        }
        let snippet = Snippet {
            id: id(),
            name,
            text,
            keyword,
            tags,
            pinned: false,
            use_count: 0,
            last_used_at: None,
            created_at: seconds,
            updated_at: seconds,
        };
        self.snippets.push(snippet.clone());
        Ok(snippet)
    }

    pub fn delete(&mut self, id: &str) -> bool {
        let before = self.snippets.len();
        self.snippets.retain(|s| s.id != id);
        self.snippets.len() != before
    }

    pub fn set_pinned(&mut self, id: &str, pinned: bool) -> bool {
        match self.snippets.iter_mut().find(|s| s.id == id) {
            Some(snippet) => {
                snippet.pinned = pinned;
                true
            }
            None => false,
        }
    }

    /// A copy, "… copy", without the keyword, which only one snippet can have.
    pub fn duplicate(&mut self, id: &str, seconds: u64, new_id: String) -> Option<Snippet> {
        let original = self.get(id)?;
        let copy = Snippet {
            id: new_id,
            name: format!("{} copy", original.name),
            keyword: None,
            pinned: false,
            use_count: 0,
            last_used_at: None,
            created_at: seconds,
            updated_at: seconds,
            ..original.clone()
        };
        let at = self.snippets.iter().position(|s| s.id == id).map_or(self.snippets.len(), |i| i + 1);
        self.snippets.insert(at, copy.clone());
        Some(copy)
    }

    /// Adds snippets from an export: Raycast's list of `{ name, text, keyword, tags }`,
    /// or Lummo's own file. One already there (same name and text) is skipped;
    /// one whose keyword is taken comes in without it.
    pub fn import(&mut self, json: &str, seconds: u64, mut new_id: impl FnMut() -> String) -> Result<ImportSummary, String> {
        let value: Value = serde_json::from_str(json).map_err(|_| "This is not a snippets file: it is not JSON.".to_string())?;
        let items = match value {
            Value::Array(items) => items,
            Value::Object(mut file) => match file.remove("snippets") {
                Some(Value::Array(items)) => items,
                _ => return Err("This is not a snippets file: it has no list of snippets.".into()),
            },
            _ => return Err("This is not a snippets file: it has no list of snippets.".into()),
        };
        let mut summary = ImportSummary::default();
        for item in items {
            let Ok(portable) = serde_json::from_value::<Portable>(item) else {
                summary.invalid += 1;
                continue;
            };
            let name = portable.name.trim().to_string();
            if name.is_empty() || name.chars().count() > MAX_NAME || portable.text.trim().is_empty() || portable.text.chars().count() > MAX_TEXT {
                summary.invalid += 1;
                continue;
            }
            if self.snippets.iter().any(|s| s.name == name && s.text == portable.text) {
                summary.skipped += 1;
                continue;
            }
            let mut keyword = clean_keyword(portable.keyword.as_deref());
            if let Some(k) = &keyword {
                if keyword_problem(k).is_some() || self.snippets.iter().any(|s| s.keyword.as_deref() == Some(k.as_str())) {
                    summary.keyword_dropped.push(name.clone());
                    keyword = None;
                }
            }
            self.snippets.push(Snippet {
                id: new_id(),
                name,
                text: portable.text,
                keyword,
                tags: clean_tags(&portable.tags),
                pinned: false,
                use_count: 0,
                last_used_at: None,
                created_at: seconds,
                updated_at: seconds,
            });
            summary.imported += 1;
        }
        Ok(summary)
    }

    /// The snippets with these ids (all of them for none), in Raycast's format, and how many they are.
    pub fn export(&self, ids: Option<&[String]>) -> (String, usize) {
        let chosen: Vec<Portable> = self
            .snippets
            .iter()
            .filter(|s| ids.is_none_or(|ids| ids.contains(&s.id)))
            .map(|s| Portable { name: s.name.clone(), text: s.text.clone(), keyword: s.keyword.clone(), tags: s.tags.clone() })
            .collect();
        (serde_json::to_string_pretty(&chosen).unwrap_or_else(|_| "[]".into()), chosen.len())
    }

    /// Counts a use of the snippet, which ranks it higher; false when it is gone.
    pub fn used(&mut self, id: &str, seconds: u64) -> bool {
        let Some(snippet) = self.snippets.iter_mut().find(|s| s.id == id) else { return false };
        snippet.use_count += 1;
        snippet.last_used_at = Some(seconds);
        true
    }

    /// Reads the file; a missing one is no snippets. One that cannot be read
    /// is put aside, so that saving does not write over what it may still hold.
    pub fn load(path: &Path) -> Store {
        let value = match json_store::read_json_value(path) {
            Ok(None) => return Store::default(),
            Ok(Some(Ok(value))) => value,
            Ok(Some(Err(e))) => {
                log::warn!("snippets: the file is not JSON ({e}); it is put aside");
                let _ = json_store::quarantine(path, "corrupt");
                return Store::default();
            }
            Err(e) => {
                log::warn!("snippets: the file could not be read ({e})");
                let _ = json_store::quarantine(path, "corrupt");
                return Store::default();
            }
        };
        let items = match value.get("snippets") {
            Some(Value::Array(items)) => items.clone(),
            _ => Vec::new(),
        };
        let total = items.len();
        let snippets: Vec<Snippet> = items.into_iter().filter_map(|item| serde_json::from_value(item).ok()).collect();
        if snippets.len() != total {
            log::warn!("snippets: {} of {total} could not be read and were left out", total - snippets.len());
        }
        Store { snippets }
    }

    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        #[derive(Serialize)]
        struct File<'a> {
            version: u32,
            snippets: &'a [Snippet],
        }
        json_store::write_json_atomic(path, &File { version: VERSION, snippets: &self.snippets })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snippets::placeholder::morning;

    fn draft(name: &str, text: &str, keyword: Option<&str>) -> Draft {
        Draft { id: None, name: name.into(), text: text.into(), keyword: keyword.map(str::to_string), tags: Vec::new() }
    }

    /// A store with these snippets, given ids s1, s2, …
    fn store(items: &[(&str, &str, Option<&str>)]) -> Store {
        let mut store = Store::default();
        for (i, (name, text, keyword)) in items.iter().enumerate() {
            store.save(&draft(name, text, *keyword), morning(), 100, || format!("s{}", i + 1)).unwrap();
        }
        store
    }

    fn errors(check: &Check) -> Vec<(&str, &str)> {
        check.errors.iter().map(|p| (p.field, p.message.as_str())).collect()
    }

    #[test]
    fn keywords_have_no_spaces_or_quotes() {
        for good in [";addr", ";;td", "!sig", "//mom", "₹rate", "x+y=z", "a-b_c", "@me", "ঘর", ";a1"] {
            assert_eq!(keyword_problem(good), None, "{good}");
        }
        for bad in [";a b", "a\tb", "\"q\"", "it's", "`code`", &"k".repeat(33)] {
            assert!(keyword_problem(bad).is_some(), "{bad}");
        }
    }

    #[test]
    fn checks_a_draft() {
        let store = store(&[("Address", "KINS Hospital", Some(";addr"))]);
        let check = store.check(&draft("  ", " ", Some("a b")), morning());
        assert_eq!(check.errors.iter().map(|p| p.field).collect::<Vec<_>>(), ["name", "text", "keyword"]);

        let check = store.check(&draft("Other", "x", Some(";addr")), morning());
        assert_eq!(errors(&check), [("keyword", "“;addr” is already the keyword of “Address”.")]);
        // the same snippet keeps its own keyword
        let mut same = draft("Address", "KINS Hospital, Siliguri", Some(";addr"));
        same.id = Some("s1".into());
        assert!(store.check(&same, morning()).errors.is_empty());

        let check = store.check(&draft("Text", "{cursor}{cursor} {mystery}", None), morning());
        assert!(errors(&check)[0].1.contains("only one {cursor}"));
        let check = store.check(&draft("Text", "{mystery} here", None), morning());
        assert!(check.errors.is_empty());
        assert!(check.warnings[0].message.contains("{mystery}"));

        let long = "x".repeat(MAX_TEXT + 1);
        assert!(errors(&store.check(&draft("Long", &long, None), morning()))[0].1.contains("65,536"));
        assert!(store.check(&draft("Long", &"ঘ".repeat(MAX_TEXT), None), morning()).errors.is_empty());
    }

    #[test]
    fn warns_of_keywords_that_start_others() {
        let store = store(&[("Address", "A", Some(";addr")), ("At", "B", Some(";at"))]);
        let check = store.check(&draft("Short", "C", Some(";a")), morning());
        assert!(check.errors.is_empty());
        assert_eq!(check.warnings.len(), 2);
        let check = store.check(&draft("Longer", "C", Some(";addr2")), morning());
        assert!(check.warnings[0].message.contains("“;addr2” starts with “;addr”"));
    }

    #[test]
    fn finds_loops_through_other_snippets() {
        let mut store = store(&[("B", "b", None), ("A", "a {snippet name=B}", None)]);
        let mut b = draft("B", "b {snippet name=A}", None);
        b.id = Some("s1".into());
        assert!(errors(&store.check(&b, morning()))[0].1.contains("put inside itself"));
        assert!(store.save(&b, morning(), 200, || unreachable!()).is_err());
        assert!(store.check(&draft("C", "{snippet name=Nobody}", None), morning()).errors[0].message.contains("Nobody"));
    }

    #[test]
    fn saves_changes_pins_duplicates_and_deletes() {
        let mut store = store(&[("Address", "KINS Hospital", Some(";addr"))]);
        let mut change = draft(" Hospital address ", "KINS Hospital, Siliguri", Some("  "));
        change.id = Some("s1".into());
        change.tags = vec![" Work ".into(), "work".into(), "".into(), "Address".into()];
        let saved = store.save(&change, morning(), 300, || unreachable!()).unwrap();
        assert_eq!((saved.name.as_str(), saved.keyword.as_deref(), saved.tags.as_slice()), ("Hospital address", None, ["Work".to_string(), "Address".to_string()].as_slice()));
        assert_eq!((saved.created_at, saved.updated_at), (100, 300));

        assert!(store.set_pinned("s1", true));
        let copy = store.duplicate("s1", 400, "s9".into()).unwrap();
        assert_eq!((copy.name.as_str(), copy.keyword, copy.pinned, copy.created_at), ("Hospital address copy", None, false, 400));
        assert_eq!(store.all().iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ["s1", "s9"]);

        assert!(store.delete("s1"));
        assert!(!store.delete("s1"));
        let mut gone = draft("X", "y", None);
        gone.id = Some("s1".into());
        assert_eq!(errors(&store.save(&gone, morning(), 1, String::new).unwrap_err()), [("name", "This snippet was deleted.")]);
    }

    #[test]
    fn imports_raycast_snippets() {
        let mut store = store(&[("Hospital address", "KINS Hospital", Some(";addr"))]);
        let json = r#"[
            { "name": "Hospital address", "text": "KINS Hospital", "keyword": ";addr" },
            { "name": "Second address", "text": "Other place", "keyword": ";addr" },
            { "name": "Today", "text": "{date format=\"dd-MM-yyyy\"}", "keyword": ";td", "tags": ["dates"] },
            { "name": "Bad keyword", "text": "x", "keyword": "a b" },
            { "name": "", "text": "no name" },
            { "text": "no name at all" },
            { "name": "Today", "text": "{date format=\"dd-MM-yyyy\"}", "keyword": ";td2" },
            42
        ]"#;
        let mut n = 0;
        let summary = store
            .import(json, 500, || {
                n += 1;
                format!("i{n}")
            })
            .unwrap();
        assert_eq!(
            summary,
            ImportSummary { imported: 3, skipped: 2, invalid: 3, keyword_dropped: vec!["Second address".into(), "Bad keyword".into()] }
        );
        let today = store.all().iter().find(|s| s.name == "Today").unwrap();
        assert_eq!((today.keyword.as_deref(), today.tags.as_slice()), (Some(";td"), ["dates".to_string()].as_slice()));

        // Lummo's own file imports too; anything else says what it is not
        assert_eq!(store.import(r#"{ "version": 1, "snippets": [] }"#, 1, String::new).unwrap(), ImportSummary::default());
        assert!(store.import("not json", 1, String::new).is_err());
        assert!(store.import(r#"{ "a": 1 }"#, 1, String::new).is_err());
    }

    #[test]
    fn exports_what_imports() {
        let mut store = store(&[("Address", "KINS Hospital", Some(";addr")), ("Plain", "Just text", None)]);
        store.save(&Draft { id: Some("s2".into()), name: "Plain".into(), text: "Just text".into(), keyword: None, tags: vec!["misc".into()] }, morning(), 1, String::new).unwrap();
        let (json, count) = store.export(None);
        assert_eq!(count, 2);
        let back: Vec<Portable> = serde_json::from_str(&json).unwrap();
        assert_eq!(back[0], Portable { name: "Address".into(), text: "KINS Hospital".into(), keyword: Some(";addr".into()), tags: vec![] });
        assert_eq!(back[1].tags, ["misc"]);
        assert!(!json.contains("\"keyword\": null"));
        let (json_one, one) = store.export(Some(&["s2".to_string()]));
        let only: Vec<Portable> = serde_json::from_str(&json_one).unwrap();
        assert_eq!((only.len(), one), (1, 1));

        let mut other = Store::default();
        assert_eq!(other.import(&json, 1, || uuid::Uuid::new_v4().to_string()).unwrap().imported, 2);
    }

    #[test]
    fn counts_uses() {
        let mut store = store(&[("Address", "KINS Hospital", None)]);
        assert!(store.used("s1", 700));
        assert!(store.used("s1", 800));
        let used = store.get("s1").unwrap();
        assert_eq!((used.use_count, used.last_used_at, used.updated_at), (2, Some(800), 100));
        assert!(!store.used("gone", 900));
    }

    #[test]
    fn keeps_snippets_in_a_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("snippets.json");
        assert!(Store::load(&path).all().is_empty());
        let store = store(&[("Greeting", "নমস্কার 🙏 {cursor}", Some(";nm"))]);
        store.save_to(&path).unwrap();
        let loaded = Store::load(&path);
        assert_eq!(loaded.all(), store.all());

        // one snippet that cannot be read does not lose the rest
        let text = std::fs::read_to_string(&path).unwrap().replacen("\"snippets\": [", "\"snippets\": [ { \"broken\": true },", 1);
        std::fs::write(&path, text).unwrap();
        assert_eq!(Store::load(&path).all().len(), 1);

        // a file that is not JSON is put aside, not written over
        std::fs::write(&path, "{ not json").unwrap();
        assert!(Store::load(&path).all().is_empty());
        assert!(!path.exists());
    }
}
