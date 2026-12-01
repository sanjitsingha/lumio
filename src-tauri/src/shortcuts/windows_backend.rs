//! Windows: hotkeys through the Tauri plugin, and the Windows key on its own,
//! which Windows does not register as one (`platform/windows/win_key.rs`).

use std::sync::{Mutex, MutexGuard};

use tauri::AppHandle;

use super::accelerator::Accelerator;
use super::backend::{ActivationSink, BackendKind, RegisterError, ShortcutBackend};
use super::plugin_backend::PluginBackend;
use crate::platform::windows::win_key::WinKey;

pub struct WindowsBackend {
    app: AppHandle,
    plugin: PluginBackend,
    sink: ActivationSink,
    /// While the Windows key is a shortcut.
    win_key: Mutex<Option<WinKey>>,
    /// While a shortcut is recorded: keeps Start closed, so the Windows key can be one.
    start_closed: Mutex<Option<WinKey>>,
}

fn lock(key: &Mutex<Option<WinKey>>) -> MutexGuard<'_, Option<WinKey>> {
    key.lock().unwrap_or_else(|e| e.into_inner())
}

impl WindowsBackend {
    pub fn new(app: AppHandle, plugin: PluginBackend, sink: ActivationSink) -> Self {
        Self { app, plugin, sink, win_key: Mutex::default(), start_closed: Mutex::default() }
    }
}

impl ShortcutBackend for WindowsBackend {
    fn kind(&self) -> BackendKind {
        self.plugin.kind()
    }

    fn label(&self) -> String {
        self.plugin.label()
    }

    fn register(&self, accel: Accelerator) -> Result<(), RegisterError> {
        if accel != Accelerator::SUPER {
            return self.plugin.register(accel);
        }
        let mut win_key = lock(&self.win_key);
        if win_key.is_some() {
            return Ok(());
        }
        let (app, sink) = (self.app.clone(), self.sink.clone());
        let on_press = move || {
            // where the plugin's hotkeys arrive too; the hook's thread must not wait
            let sink = sink.clone();
            let _ = app.run_on_main_thread(move || sink(Accelerator::SUPER, None));
        };
        let watching = WinKey::watch(Some(Box::new(on_press))).map_err(|e| {
            log::error!("could not watch the Windows key: {e}");
            RegisterError::Failed(format!("Windows did not let Lummo use the Windows key: {e}"))
        })?;
        *win_key = Some(watching);
        Ok(())
    }

    fn unregister(&self, accel: Accelerator) -> Result<(), RegisterError> {
        if accel != Accelerator::SUPER {
            return self.plugin.unregister(accel);
        }
        lock(&self.win_key).take();
        Ok(())
    }

    fn recording(&self, on: bool) {
        let mut start_closed = lock(&self.start_closed);
        if !on {
            start_closed.take();
        } else if start_closed.is_none() {
            match WinKey::watch(None) {
                Ok(watching) => *start_closed = Some(watching),
                Err(e) => log::warn!("Start may open while a shortcut is recorded: {e}"),
            }
        }
    }
}
