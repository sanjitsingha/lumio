//! The system's file dialogs: GTK's native file chooser, which is the desktop
//! portal's own dialog where there is one, asked for a folder, a file to open
//! or the place to save one.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

use gtk::prelude::*;
use tauri::{AppHandle, Manager};

use crate::platform::FileAsk;

/// Asks over the window labelled `window`, starting in the folder `start`;
/// `None` when the user cancels. It waits for the answer, so it is called on
/// a thread of its own, never the main one (where GTK shows the dialog).
pub fn ask(app: &AppHandle, window: &str, title: &str, start: &Path, what: FileAsk<'_>) -> Result<Option<PathBuf>, String> {
    let (action, accept) = match what {
        FileAsk::Folder => (gtk::FileChooserAction::SelectFolder, "Select"),
        FileAsk::Open(_) => (gtk::FileChooserAction::Open, "Open"),
        FileAsk::Save(..) => (gtk::FileChooserAction::Save, "Save"),
    };
    // (the filter's name, its pattern), and the name a saved file is given at first
    let filter = match what {
        FileAsk::Open(kind) | FileAsk::Save(kind, _) => {
            Some((format!("{} (*.{})", kind.name, kind.extension), format!("*.{}", kind.extension)))
        }
        FileAsk::Folder => None,
    };
    let name = match what {
        FileAsk::Save(_, name) => Some(name.to_string()),
        _ => None,
    };
    let (tx, rx) = mpsc::channel();
    let parent = app.get_webview_window(window);
    let title = title.to_string();
    let start = start.to_path_buf();
    app.run_on_main_thread(move || {
        let parent = parent.and_then(|w| w.gtk_window().ok());
        let dialog = gtk::FileChooserNative::new(Some(title.as_str()), parent.as_ref(), action, Some(accept), Some("Cancel"));
        dialog.set_modal(true);
        dialog.set_create_folders(true);
        dialog.set_current_folder(&start);
        if let Some((filter_name, pattern)) = filter {
            let filter = gtk::FileFilter::new();
            filter.set_name(Some(filter_name.as_str()));
            filter.add_pattern(&pattern);
            dialog.add_filter(filter);
        }
        if let Some(name) = name {
            dialog.set_do_overwrite_confirmation(true);
            dialog.set_current_name(&name);
        }
        // a native dialog keeps no reference to itself: this one is held until it answers
        let held = RefCell::new(Some((dialog.clone(), tx)));
        dialog.connect_response(move |dialog, response| {
            let Some((kept, tx)) = held.borrow_mut().take() else { return };
            let picked = if response == gtk::ResponseType::Accept { dialog.filename() } else { None };
            let _ = tx.send(picked);
            dialog.destroy();
            // let go of it once its answer has been given, not while it is being given
            gtk::glib::idle_add_local_once(move || drop(kept));
        });
        dialog.show();
    })
    .map_err(|e| format!("The file dialog did not open: {e}"))?;
    rx.recv().map_err(|_| "The file dialog closed without an answer.".to_string())
}
