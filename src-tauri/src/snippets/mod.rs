//! Super Snippet, an app that is part of Lummo: text kept to be put in
//! quickly, filled in with the date, the clipboard, values asked for and
//! other snippets (`placeholder`).
//!
//! The snippets are kept in `snippets.json` in Lummo's data folder (`store`),
//! checked as they are saved, previewed, copied, imported and exported. Every
//! change is saved at once and told to the page.

mod placeholder;
mod store;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use time::{OffsetDateTime, PlainDateTime, SignedDuration};

use crate::app_state::AppState;
use crate::platform::{self, FileAsk, FileKind};
use crate::storage::history::now_secs;
use crate::window_manager::{self, SETTINGS};
use crate::{clips, events};
use placeholder::{Context, Rendered};
use store::Store;
pub use store::{Check, Draft, ImportSummary, Snippet};

/// Super Snippet's page in the Lummo window.
const PANE: &str = "supersnippet";
/// The files the import and export dialogs show.
const SNIPPETS_FILE: FileKind<'static> = FileKind { name: "Snippets", extension: "json" };
/// A bigger file is not an export of snippets.
const MAX_IMPORT: u64 = 32 * 1024 * 1024;

struct Snippets {
    path: PathBuf,
    store: Mutex<Store>,
}

pub fn start(app: &AppHandle) {
    let path = app.state::<AppState>().paths.data_dir.join("snippets.json");
    let store = Store::load(&path);
    log::info!("snippets: {} loaded", store.all().len());
    app.manage(Snippets { path, store: Mutex::new(store) });
}

/// Opens Super Snippet's page in the Lummo window.
pub fn open(app: &AppHandle) {
    window_manager::open_settings(app, Some(PANE));
}

fn lock(app: &AppHandle) -> MutexGuard<'_, Store> {
    app.state::<Snippets>().inner().store.lock().unwrap_or_else(|e| e.into_inner())
}

fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// Now, as the clock on the wall says: the system's own idea of the local
/// time (as Auto Quit reads it), to the second.
fn local_now() -> PlainDateTime {
    let utc = OffsetDateTime::now_utc();
    let offset = crate::platform::auto_quit::local_minutes()
        .map(|local| local - utc.unix_timestamp().div_euclid(60))
        // every time zone is whole quarters of an hour from UTC; this also
        // takes out a minute that ticked over between the two readings
        .map(|minutes| (minutes + 7).div_euclid(15) * 15)
        .unwrap_or(0);
    let local = utc.checked_add(SignedDuration::minutes(offset)).unwrap_or(utc);
    PlainDateTime::new(local.date(), local.time())
}

/// Saves the snippets and tells the page; done with the store still locked,
/// so two changes cannot write the file in the wrong order.
fn changed(app: &AppHandle, store: &Store) -> Result<(), String> {
    store.save_to(&app.state::<Snippets>().path).map_err(|e| format!("The snippets could not be saved: {e}"))?;
    let _ = app.emit(events::SNIPPETS_CHANGED, store.all());
    Ok(())
}

pub fn list(app: &AppHandle) -> Vec<Snippet> {
    lock(app).all().to_vec()
}

pub fn check(app: &AppHandle, draft: &Draft) -> Check {
    lock(app).check(draft, local_now())
}

pub fn save(app: &AppHandle, draft: &Draft) -> Result<Snippet, String> {
    let mut store = lock(app);
    let saved = store.save(draft, local_now(), now_secs(), new_id).map_err(|check| check.summary())?;
    changed(app, &store)?;
    Ok(saved)
}

pub fn delete(app: &AppHandle, id: &str) -> Result<(), String> {
    let mut store = lock(app);
    if store.delete(id) {
        changed(app, &store)?;
    }
    Ok(())
}

pub fn pin(app: &AppHandle, id: &str, pinned: bool) -> Result<(), String> {
    let mut store = lock(app);
    if !store.set_pinned(id, pinned) {
        return Err("This snippet was deleted.".into());
    }
    changed(app, &store)
}

pub fn duplicate(app: &AppHandle, id: &str) -> Result<Snippet, String> {
    let mut store = lock(app);
    let copy = store.duplicate(id, now_secs(), new_id()).ok_or("This snippet was deleted.")?;
    changed(app, &store)?;
    Ok(copy)
}

/// A snippet's text as it would be put in, for the page; or why it cannot be.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    rendered: Option<Rendered>,
    error: Option<String>,
}

/// Fills a preview in: the clipboard, which is not looked at for it, shows as
/// `[clipboard]`, and an argument with no value typed yet as its default or `[name]`.
struct Previewing<'a> {
    store: &'a Store,
    values: &'a HashMap<String, String>,
    now: PlainDateTime,
}

impl Context for Previewing<'_> {
    fn now(&self) -> PlainDateTime {
        self.now
    }
    fn clipboard(&self, _offset: usize) -> Option<String> {
        Some("[clipboard]".into())
    }
    fn snippet(&self, name: &str) -> Option<String> {
        self.store.named(name).map(|s| s.text.clone())
    }
    fn argument(&self, key: &str) -> Option<String> {
        self.values.get(key).filter(|value| !value.is_empty()).cloned()
    }
    fn uuid(&self) -> String {
        new_id()
    }
}

/// `name` is the snippet's own, which it cannot put inside itself; `values`
/// are those typed for its arguments so far.
pub fn preview(app: &AppHandle, text: &str, name: Option<&str>, values: &HashMap<String, String>) -> Preview {
    let store = lock(app);
    let ctx = Previewing { store: &store, values, now: local_now() };
    match placeholder::render(text, name.map(str::trim), &ctx) {
        Ok(rendered) => Preview { rendered: Some(rendered), error: None },
        Err(error) => Preview { rendered: None, error: Some(error) },
    }
}

/// Fills a snippet in to be put in: the clipboard as it is now (and its
/// history for older copies), and the values typed for its arguments.
struct Using<'a> {
    app: &'a AppHandle,
    snippets: &'a [Snippet],
    values: &'a HashMap<String, String>,
    now: PlainDateTime,
}

impl Context for Using<'_> {
    fn now(&self) -> PlainDateTime {
        self.now
    }
    fn clipboard(&self, offset: usize) -> Option<String> {
        if offset == 0 {
            clips::current_text(self.app)
        } else {
            clips::history_text(self.app, offset)
        }
    }
    fn snippet(&self, name: &str) -> Option<String> {
        self.snippets.iter().find(|s| s.name == name).map(|s| s.text.clone())
    }
    fn argument(&self, key: &str) -> Option<String> {
        self.values.get(key).cloned()
    }
    fn uuid(&self) -> String {
        new_id()
    }
}

/// Puts a snippet on the clipboard, filled in, and counts the use. Reading
/// the clipboard waits for the main thread on Linux, so this is never called there.
pub fn copy(app: &AppHandle, id: &str, values: &HashMap<String, String>) -> Result<(), String> {
    // filled in without the lock held, as reading the clipboard can take a moment
    let (snippet, all) = {
        let store = lock(app);
        (store.get(id).cloned().ok_or("This snippet was deleted.")?, store.all().to_vec())
    };
    let ctx = Using { app, snippets: &all, values, now: local_now() };
    let rendered = placeholder::render(&snippet.text, Some(&snippet.name), &ctx)?;
    clips::put_text(app, &rendered.text)?;
    let mut store = lock(app);
    if store.used(id, now_secs()) {
        if let Err(e) = changed(app, &store) {
            log::warn!("snippets: a use was not saved: {e}");
        }
    }
    Ok(())
}

/// Where the import and export dialogs start.
fn documents(app: &AppHandle) -> PathBuf {
    app.path().document_dir().or_else(|_| app.path().home_dir()).unwrap_or_default()
}

/// Asks for an export (Raycast's or Lummo's) and adds its snippets; none when
/// the user cancels. The dialog waits for the user, so this is never called on
/// the main thread.
pub fn import(app: &AppHandle) -> Result<Option<ImportSummary>, String> {
    let asked = platform::file_dialog::ask(app, SETTINGS, "Import Snippets", &documents(app), FileAsk::Open(SNIPPETS_FILE))?;
    let Some(path) = asked else { return Ok(None) };
    let unreadable = |e: std::io::Error| format!("The file could not be read: {e}");
    if std::fs::metadata(&path).map_err(unreadable)?.len() > MAX_IMPORT {
        return Err("This is not a snippets file: it is far too big.".into());
    }
    let text = String::from_utf8(std::fs::read(&path).map_err(unreadable)?)
        .map_err(|_| "This is not a snippets file: it is not text.".to_string())?;
    // some editors start a file with a byte order mark
    let json = text.strip_prefix('\u{feff}').unwrap_or(&text);

    let mut store = lock(app);
    let summary = store.import(json, now_secs(), new_id)?;
    if summary.imported > 0 {
        changed(app, &store)?;
    }
    log::info!("snippets: imported {}, skipped {}, invalid {}", summary.imported, summary.skipped, summary.invalid);
    Ok(Some(summary))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Exported {
    count: usize,
    file_name: String,
}

/// Asks where to save the snippets with these ids (all for none), in the
/// format Raycast and Lummo import, and saves them there; none when the user
/// cancels. The dialog waits for the user, so this is never called on the main thread.
pub fn export(app: &AppHandle, ids: Option<&[String]>) -> Result<Option<Exported>, String> {
    let (json, count) = lock(app).export(ids);
    if count == 0 {
        return Err("There are no snippets to export.".into());
    }
    let what = FileAsk::Save(SNIPPETS_FILE, "Snippets.json");
    let Some(mut path) = platform::file_dialog::ask(app, SETTINGS, "Export Snippets", &documents(app), what)? else {
        return Ok(None);
    };
    // GTK's dialog keeps a name as it was typed; the import dialog shows only .json files
    if path.extension().is_none() && !path.with_extension("json").exists() {
        path.set_extension("json");
    }
    std::fs::write(&path, json).map_err(|e| format!("The snippets could not be saved: {e}"))?;
    log::info!("snippets: exported {count}");
    let file_name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    Ok(Some(Exported { count, file_name }))
}
