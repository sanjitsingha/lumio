//! Auto Quit on elementary OS: Gala lists the open windows, with their app
//! and which one has the keyboard. It cannot close another app's windows, so
//! the app's main process is asked to quit (SIGTERM), as when logging out.

use std::collections::{HashMap, HashSet};
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::process::Stdio;

use gtk::gio;
use gtk::glib;

use super::{desktop_entry, gala, launch};

pub const SUPPORTED: bool = true;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct OpenWindow {
    /// Its desktop file id ("helium.desktop"), as Lummo's app keys are.
    pub app_id: String,
    pub focused: bool,
    pub wm_class: String,
    /// The Flatpak id of a sandboxed app.
    pub sandbox: Option<String>,
}

/// Every open window; None when Gala cannot be asked. Gala names each
/// window's app itself, so the apps with a rule are not needed.
pub fn windows(_apps: &[String]) -> Option<Vec<OpenWindow>> {
    let bus = gala::session_bus().ok()?;
    let reply = bus
        .call_sync(
            Some("org.pantheon.gala"),
            "/org/pantheon/gala/DesktopInterface",
            "org.pantheon.gala.DesktopIntegration",
            "GetWindows",
            None,
            Some(glib::VariantTy::new("(a(ta{sv}))").expect("valid type")),
            gio::DBusCallFlags::NO_AUTO_START,
            1000,
            gio::Cancellable::NONE,
        )
        .ok()?;
    let list = reply.child_value(0);
    Some(
        (0..list.n_children())
            .map(|i| {
                let props = glib::VariantDict::new(Some(&list.child_value(i).child_value(1)));
                let text = |key: &str| props.lookup_value(key, None).and_then(|v| v.get::<String>());
                OpenWindow {
                    app_id: text("app-id").unwrap_or_default(),
                    focused: props.lookup_value("has-focus", None).and_then(|v| v.get::<bool>()).unwrap_or(false),
                    wm_class: text("wm-class").unwrap_or_default(),
                    sandbox: text("sandboxed-app-id").filter(|s| !s.is_empty()),
                }
            })
            .collect(),
    )
}

/// How long the keyboard and mouse were not touched, as Mutter's idle monitor says.
pub fn idle_ms() -> Option<u64> {
    let bus = gala::session_bus().ok()?;
    let reply = bus
        .call_sync(
            Some("org.gnome.Mutter.IdleMonitor"),
            "/org/gnome/Mutter/IdleMonitor/Core",
            "org.gnome.Mutter.IdleMonitor",
            "GetIdletime",
            None,
            Some(glib::VariantTy::new("(t)").expect("valid type")),
            gio::DBusCallFlags::NO_AUTO_START,
            1000,
            gio::Cancellable::NONE,
        )
        .ok()?;
    reply.child_value(0).get::<u64>()
}

/// The local time, in minutes since 1970 as the clock on the wall says.
pub fn local_minutes() -> Option<i64> {
    let now = glib::DateTime::now_local().ok()?;
    Some((now.to_unix() + now.utc_offset().as_seconds()).div_euclid(60))
}

/// Names that many programs run under: never a sign of one app.
const SHARED_NAMES: &[&str] = &[
    "python", "python3", "java", "sh", "bash", "env", "node", "electron", "wine", "flatpak", "gjs", "perl", "ruby",
    "sudo", "snap", "bwrap", "lummo",
];

/// The program of a desktop file's `Exec` line: `/opt/app/app %U` → "app".
fn exec_program(exec: &str) -> Option<String> {
    let mut words = exec.split_whitespace().filter(|w| !w.starts_with('%'));
    let mut first = words.next()?;
    if first == "env" || first.ends_with("/env") {
        first = words.find(|w| !w.contains('='))?;
    }
    let name = first.trim_matches('"').rsplit('/').next()?.to_string();
    (!name.is_empty()).then_some(name)
}

/// The names its processes go by: the window class, and the program it is started with.
fn process_names(windows: &[&OpenWindow], exec: Option<&str>) -> HashSet<String> {
    windows
        .iter()
        .map(|w| w.wm_class.to_lowercase())
        .chain(exec.and_then(exec_program).map(|p| p.to_lowercase()))
        .filter(|n| !n.is_empty() && !SHARED_NAMES.contains(&n.as_str()))
        .collect()
}

/// The processes of a match whose parent is not one of them: the app itself, not its helpers.
fn roots(matched: &HashMap<u32, u32>) -> Vec<u32> {
    let mut roots: Vec<u32> = matched.iter().filter(|(_, parent)| !matched.contains_key(parent)).map(|(pid, _)| *pid).collect();
    roots.sort_unstable();
    roots
}

struct Process {
    pid: u32,
    parent: u32,
    comm: String,
    exe: String,
    cgroup: String,
}

/// The user's own processes, Lummo left out.
fn processes() -> Vec<Process> {
    let me = std::process::id();
    let uid = std::fs::metadata("/proc/self").map(|m| m.uid()).ok();
    let Ok(dir) = std::fs::read_dir("/proc") else { return Vec::new() };
    dir.filter_map(|entry| {
        let entry = entry.ok()?;
        let pid: u32 = entry.file_name().to_str()?.parse().ok()?;
        if pid == me || pid <= 1 || entry.metadata().ok().map(|m| m.uid()) != uid {
            return None;
        }
        let path = entry.path();
        let stat = std::fs::read_to_string(path.join("stat")).ok()?;
        // "pid (comm) state ppid …": comm may hold spaces and brackets
        let parent = stat.rsplit_once(')')?.1.split_whitespace().nth(1)?.parse().ok()?;
        Some(Process {
            pid,
            parent,
            comm: std::fs::read_to_string(path.join("comm")).unwrap_or_default().trim().to_lowercase(),
            exe: std::fs::read_link(path.join("exe"))
                .ok()
                .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()))
                .unwrap_or_default(),
            cgroup: std::fs::read_to_string(path.join("cgroup")).unwrap_or_default(),
        })
    })
    .collect()
}

fn belongs(process: &Process, names: &HashSet<String>, sandboxes: &[String]) -> bool {
    if !sandboxes.is_empty() {
        return sandboxes.iter().any(|id| process.cgroup.contains(&format!("app-flatpak-{id}-")));
    }
    // the kernel cuts names to 15 bytes
    names.iter().any(|n| process.exe == *n || process.comm == n.chars().take(15).collect::<String>())
}

/// Asks the app to quit. `exec` is its desktop file, for the program it runs.
pub fn quit(app_id: &str, windows: &[OpenWindow], desktop_file: Option<&str>) -> Result<(), String> {
    let mine: Vec<&OpenWindow> = windows.iter().filter(|w| w.app_id == app_id).collect();
    let exec = desktop_file
        .and_then(|f| std::fs::read_to_string(Path::new(f)).ok())
        .and_then(|text| desktop_entry::parse(&text, &[]))
        .and_then(|entry| entry.exec);
    let names = process_names(&mine, exec.as_deref());
    let sandboxes: Vec<String> = mine.iter().filter_map(|w| w.sandbox.clone()).collect();
    if names.is_empty() && sandboxes.is_empty() {
        return Err("its processes cannot be told apart from others".into());
    }
    let matched: HashMap<u32, u32> =
        processes().into_iter().filter(|p| belongs(p, &names, &sandboxes)).map(|p| (p.pid, p.parent)).collect();
    let roots = roots(&matched);
    if roots.is_empty() {
        return Err("no process of it was found".into());
    }
    let status = launch::command("kill")
        .arg("-TERM")
        .args(roots.iter().map(u32::to_string))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("kill ended with {status}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_are_read_from_exec_lines() {
        for (exec, program) in [
            ("/opt/helium/helium %U", Some("helium")),
            ("firefox %u", Some("firefox")),
            ("env GDK_BACKEND=x11 /usr/bin/slack --silent %U", Some("slack")),
            ("\"/opt/My App/app\"", Some("My")),
            ("", None),
        ] {
            assert_eq!(exec_program(exec).as_deref(), program, "{exec}");
        }
    }

    #[test]
    fn shared_names_never_pick_processes() {
        let w = OpenWindow { app_id: "x.desktop".into(), wm_class: "Python3".into(), ..Default::default() };
        assert!(process_names(&[&w], Some("python3 /opt/x.py")).is_empty());
        let w = OpenWindow { wm_class: "Helium".into(), ..w };
        assert_eq!(process_names(&[&w], Some("/opt/helium/helium %U")), HashSet::from(["helium".to_string()]));
    }

    #[test]
    fn only_the_app_itself_is_asked_to_quit() {
        // the browser (10) and its helpers (11, 12 and 13 below 12); 20 was started apart
        let matched = HashMap::from([(10, 1), (11, 10), (12, 10), (13, 12), (20, 5)]);
        assert_eq!(roots(&matched), [10, 20]);
    }

    #[test]
    fn processes_are_matched_by_name_or_sandbox() {
        let p = |comm: &str, exe: &str, cgroup: &str| Process { pid: 9, parent: 1, comm: comm.into(), exe: exe.into(), cgroup: cgroup.into() };
        let names = HashSet::from(["helium".to_string(), "averyveryverylongname".to_string()]);
        assert!(belongs(&p("helium", "", ""), &names, &[]));
        assert!(belongs(&p("x", "helium", ""), &names, &[]));
        assert!(belongs(&p("averyveryverylo", "", ""), &names, &[]));
        assert!(!belongs(&p("heliumx", "chrome", ""), &names, &[]));
        let code = ["com.visualstudio.code".to_string()];
        assert!(belongs(&p("code", "", "0::/user.slice/app.slice/app-flatpak-com.visualstudio.code-634460719.scope"), &names, &code));
        assert!(!belongs(&p("helium", "helium", "0::/app.slice/app-org.chromium.Chromium-1.scope"), &names, &code));
    }

    #[test]
    #[ignore = "reads the real session"]
    fn lists_the_open_windows() {
        println!("{:#?}", windows(&[]));
    }
}
