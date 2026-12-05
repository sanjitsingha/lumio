//! The system's folder picker: GTK's native file chooser, which is the desktop
//! portal's own dialog where there is one.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

use gtk::prelude::*;
use tauri::{AppHandle, Manager};

/// Asks over the window labelled `window`, starting in the folder `start`;
/// `None` when the user cancels. It waits for the answer, so it is called on
/// a thread of its own, never the main one (where GTK shows the dialog).
pub fn ask(app: &AppHandle, window: &str, title: &str, start: &Path) -> Result<Option<PathBuf>, String> {
    let (tx, rx) = mpsc::channel();
    let parent = app.get_webview_window(window);
    let title = title.to_string();
    let start = start.to_path_buf();
    app.run_on_main_thread(move || {
        let parent = parent.and_then(|w| w.gtk_window().ok());
        let dialog = gtk::FileChooserNative::new(
            Some(title.as_str()),
            parent.as_ref(),
            gtk::FileChooserAction::SelectFolder,
            Some("Select"),
            Some("Cancel"),
        );
        dialog.set_modal(true);
        dialog.set_create_folders(true);
        dialog.set_current_folder(&start);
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
