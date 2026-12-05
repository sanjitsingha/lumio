//! What each Windows setting was before Lummo first changed it, so that
//! Restore Windows Settings can put back every one Lummo changed. Kept in
//! `windows-settings.json` in Lummo's data folder: a setting already listed
//! keeps what it was before Lummo's first change.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use serde::{Deserialize, Serialize};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;

use super::registry::{self, Stored};
use super::toggles::{Refresh, ShellFlag, ADVANCED};
use crate::storage::json_store;

static FILE: OnceLock<PathBuf> = OnceLock::new();
/// One change at a time, so two quick commands cannot both miss an entry.
static LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum Saved {
    /// A value of the current user's registry; `was` is `None` when there was no such value.
    Value { key: String, name: String, was: Option<Was> },
    /// A File Explorer setting, which goes back through the shell so its open windows hear of it.
    Shell { flag: ShellFlag, was: bool },
}

/// A value as the registry stored it: its type and its bytes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Was {
    #[serde(rename = "type")]
    kind: u32,
    data: Vec<u8>,
}

/// Where the list is kept; until this is called nothing is remembered.
pub fn init(data_dir: &Path) {
    let _ = FILE.set(data_dir.join("windows-settings.json"));
}

fn load(file: &Path) -> Vec<Saved> {
    let Ok(bytes) = std::fs::read(file) else { return Vec::new() };
    serde_json::from_slice(&bytes).unwrap_or_else(|e| {
        log::warn!("the list of Windows settings to restore is unreadable: {e}");
        Vec::new()
    })
}

fn store(file: &Path, saved: &[Saved]) {
    let result = if saved.is_empty() {
        std::fs::remove_file(file).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) })
    } else {
        json_store::write_json_atomic(file, &saved)
    };
    if let Err(e) = result {
        log::warn!("could not keep the list of Windows settings to restore: {e}");
    }
}

fn remember(listed: impl Fn(&Saved) -> bool, now: impl FnOnce() -> Saved) {
    let Some(file) = FILE.get() else { return };
    let _one_at_a_time = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut saved = load(file);
    if !saved.iter().any(listed) {
        saved.push(now());
        store(file, &saved);
    }
}

/// Before Lummo changes a value of the current user's registry: whether it
/// exists, and its type and data.
pub fn value(key: &str, name: &str) {
    remember(
        |s| matches!(s, Saved::Value { key: k, name: n, .. } if k.eq_ignore_ascii_case(key) && n.eq_ignore_ascii_case(name)),
        || {
            let was = registry::read_stored(HKEY_CURRENT_USER, key, name).map(|s| Was { kind: s.kind, data: s.data });
            Saved::Value { key: key.to_string(), name: name.to_string(), was }
        },
    );
}

/// Before Lummo changes a File Explorer setting through the shell: the
/// setting, and the registry value the shell keeps it in.
pub fn shell(flag: ShellFlag) {
    remember(|s| matches!(s, Saved::Shell { flag: f, .. } if *f == flag), || Saved::Shell { flag, was: flag.is_on() });
    value(ADVANCED, flag.value_name());
}

/// Whether Lummo changed a Windows setting it can put back.
pub fn has_changes() -> bool {
    FILE.get().is_some_and(|file| file.exists())
}

/// Puts back what each setting was before Lummo first changed it: the same
/// type and data, or no value where there was none. What could not be put
/// back stays on the list for the next try.
pub fn restore() -> Result<(), String> {
    let Some(file) = FILE.get() else { return Ok(()) };
    let _one_at_a_time = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut saved = load(file);
    // the shell first, so that the exact values written after it are what stays
    saved.sort_by_key(|s| !matches!(s, Saved::Shell { .. }));
    let mut failed = Vec::new();
    for entry in saved {
        let result = match &entry {
            Saved::Shell { flag, was } => {
                flag.put(*was);
                Ok(())
            }
            Saved::Value { key, name, was: Some(was) } => {
                registry::write_stored(HKEY_CURRENT_USER, key, name, &Stored { kind: was.kind, data: was.data.clone() })
            }
            Saved::Value { key, name, was: None } => registry::delete_value(HKEY_CURRENT_USER, key, name),
        };
        if let Err(e) = result {
            log::warn!("could not restore {entry:?}: {e}");
            failed.push(entry);
        }
    }
    store(file, &failed);
    Refresh::Theme.announce();
    Refresh::Shell.announce();
    match failed.len() {
        0 => Ok(()),
        1 => Err("1 setting could not be put back".to_string()),
        n => Err(format!("{n} settings could not be put back")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_reads_back_what_it_wrote() {
        let saved = vec![
            Saved::Value { key: r"Software\A".into(), name: "On".into(), was: Some(Was { kind: 4, data: vec![1, 0, 0, 0] }) },
            Saved::Value { key: r"Software\B".into(), name: "Value".into(), was: Some(Was { kind: 1, data: vec![b'A', 0, 0, 0] }) },
            Saved::Value { key: r"Software\C".into(), name: "New".into(), was: None },
            Saved::Shell { flag: ShellFlag::HiddenFiles, was: false },
        ];
        let json = serde_json::to_string(&saved).unwrap();
        assert_eq!(serde_json::from_str::<Vec<Saved>>(&json).unwrap(), saved);
    }

    #[test]
    #[ignore = "writes and deletes a value under HKCU\\Software\\LummoRestoreTest"]
    fn values_come_back_with_their_type_and_data_or_go_away() {
        use windows::Win32::System::Registry::{RegDeleteTreeW, REG_BINARY};
        const KEY: &str = r"Software\LummoRestoreTest";
        let dir = std::env::temp_dir().join(format!("lummo-restore-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        init(&dir);

        let original = Stored { kind: REG_BINARY.0, data: vec![9, 8, 7] };
        registry::write_stored(HKEY_CURRENT_USER, KEY, "Kept", &original).unwrap();
        value(KEY, "Kept");
        value(KEY, "Absent");
        registry::write_dword(HKEY_CURRENT_USER, KEY, "Kept", 1).unwrap();
        registry::write_dword(HKEY_CURRENT_USER, KEY, "Absent", 1).unwrap();
        // a second change keeps the first original
        value(KEY, "Kept");
        assert!(has_changes());

        restore().unwrap();
        let kept = registry::read_stored(HKEY_CURRENT_USER, KEY, "Kept").unwrap();
        assert_eq!((kept.kind, kept.data), (original.kind, original.data));
        assert!(registry::read_stored(HKEY_CURRENT_USER, KEY, "Absent").is_none());
        assert!(!has_changes());

        unsafe {
            let _ = RegDeleteTreeW(HKEY_CURRENT_USER, &windows::core::HSTRING::from(KEY));
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}
