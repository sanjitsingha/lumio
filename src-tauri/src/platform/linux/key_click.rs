//! Key Click on Linux (elementary OS).
//!
//! The accessibility bus (AT-SPI), which screen readers read too, lists what
//! can be clicked in the window Gala has in front: through `Collection` where
//! the app has it (GTK 3, Chromium, Firefox, Qt), else by walking the window's
//! shown objects, every question of a level sent at once (GTK 4). Positions
//! become screen positions as for the text cursor (`caret.rs`): apps on
//! Wayland report them inside their window, whose place comes from Gala's
//! window actors.
//!
//! The labels are drawn on the same click-through XWayland window as the Caps
//! Lock indicator, so the window in front keeps the keyboard focus. While they
//! are shown, Gala grabs the label letters (with and without Shift),
//! Backspace and Esc, so the app does not get them. Any other input, a click,
//! another key or a move of the mouse, ends Key Click: Mutter's idle time
//! starts over with it, and no grabbed key follows.
//!
//! The thing chosen is clicked through AT-SPI itself (its action, such as
//! "click" or "press"), which needs no pointer and works on Wayland. A field
//! gets the focus; something with no action gets the focus and Enter; with
//! Shift the focus and Shift+F10, which opens its menu.
//!
//! Gala keeps a grab when its client goes away, so a file marks the grabs
//! while they exist, and the next start lets go of any a crash left behind.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use gtk::cairo::{Context, FontSlant, FontWeight, Format, ImageSurface};
use gtk::gio::{self, prelude::SettingsExt};
use gtk::glib::{self, ToVariant};

use super::caret::{self, CaretTracker, Obj};
use super::gala::{self, FocusedWindow};
use super::overlay::Overlay;
use super::typing;
use crate::capslock::geometry::Rect;
use crate::capslock::render::Frame;
use crate::key_click::{self, Press, Session, Step};

const ACTION: &str = "org.a11y.atspi.Action";
const APPLICATION: &str = "org.a11y.atspi.Application";

/// AT-SPI roles (`AtspiRole`) of the things to label.
mod role {
    pub const CHECK_BOX: u32 = 7;
    pub const CHECK_MENU_ITEM: u32 = 8;
    pub const COMBO_BOX: u32 = 11;
    pub const LIST_ITEM: u32 = 32;
    pub const MENU: u32 = 33;
    pub const MENU_ITEM: u32 = 35;
    pub const PAGE_TAB: u32 = 37;
    pub const PASSWORD_TEXT: u32 = 40;
    pub const PUSH_BUTTON: u32 = 43;
    pub const RADIO_BUTTON: u32 = 44;
    pub const RADIO_MENU_ITEM: u32 = 45;
    pub const SPIN_BUTTON: u32 = 52;
    pub const TABLE_CELL: u32 = 56;
    pub const TEXT: u32 = 61;
    pub const TOGGLE_BUTTON: u32 = 62;
    pub const ENTRY: u32 = 79;
    pub const LINK: u32 = 88;
    pub const TREE_ITEM: u32 = 91;
    pub const DOCUMENT_WEB: u32 = 95;
    pub const PUSH_BUTTON_MENU: u32 = 129;
}

/// Labelled in every app.
const CLICKABLE: &[u32] = &[
    role::PUSH_BUTTON,
    role::PUSH_BUTTON_MENU,
    role::TOGGLE_BUTTON,
    role::CHECK_BOX,
    role::RADIO_BUTTON,
    role::LINK,
    role::MENU,
    role::MENU_ITEM,
    role::CHECK_MENU_ITEM,
    role::RADIO_MENU_ITEM,
    role::PAGE_TAB,
    role::TREE_ITEM,
    role::COMBO_BOX,
    role::ENTRY,
    role::TEXT,
    role::PASSWORD_TEXT,
    role::SPIN_BUTTON,
];
/// Labelled outside web pages only: on a page every bullet point and table
/// cell would get one.
const ROWS: &[u32] = &[role::LIST_ITEM, role::TABLE_CELL];
/// Typed into rather than clicked: they get the focus.
const FIELDS: &[u32] = &[role::ENTRY, role::TEXT, role::PASSWORD_TEXT, role::SPIN_BUTTON];
/// Nothing to label inside these.
const LEAVES: &[u32] = &[
    role::PUSH_BUTTON,
    role::TOGGLE_BUTTON,
    role::CHECK_BOX,
    role::RADIO_BUTTON,
    role::ENTRY,
    role::PASSWORD_TEXT,
    role::SPIN_BUTTON,
];
/// The actions that are a click, most fitting first (toolkits name them
/// differently; Chromium leaves them unnamed, and its first is the click).
const CLICK_ACTIONS: &[&str] = &["click", "press", "activate", "jump", "toggle", "open", "select", "expand or contract"];

/// How long "Nothing to click here" shows.
const MESSAGE_FOR: Duration = Duration::from_millis(1400);
/// How often the labels check for other input.
const WATCH_EVERY: Duration = Duration::from_millis(50);
/// Input that a grabbed key does not follow within this long ends Key Click
/// (Shift pressed before a letter is followed by it).
const OTHER_INPUT_WAIT: Duration = Duration::from_millis(700);
/// Nothing touched for this long after the hotkey: from then on other input counts.
const SETTLED_AFTER: u32 = 150;
/// Bounds for walking a window without `Collection`.
const MAX_NODES: usize = 4000;
const MAX_FIND_TIME: Duration = Duration::from_secs(3);
/// Questions sent at once, well under the bus's limit of waiting replies.
const BATCH: usize = 400;
const CALL_TIMEOUT_MS: i32 = 1500;

const SHIFT_L: u32 = 0xffe1;
const F10: u32 = 0xffc7;
const RETURN: u32 = 0xff0d;

const LABEL: (f64, f64, f64) = (1.0, 214.0 / 255.0, 64.0 / 255.0);
const LABEL_EDGE: (f64, f64, f64) = (176.0 / 255.0, 132.0 / 255.0, 0.0);
const TEXT: (f64, f64, f64) = (26.0 / 255.0, 20.0 / 255.0, 0.0);
/// The letters of a label already typed.
const TYPED: (f64, f64, f64) = (150.0 / 255.0, 112.0 / 255.0, 0.0);

/// Whether Key Click works here: on elementary OS (Gala grabs the keys and
/// places the windows) with the accessibility bus.
pub fn supported() -> bool {
    static SUPPORTED: OnceLock<bool> = OnceLock::new();
    *SUPPORTED.get_or_init(|| {
        let gala = gala::session_bus().is_ok_and(|bus| gala::gala_available(&bus));
        let ok = gala && caret::support().is_ok() && super::overlay::support().is_ok();
        if !ok {
            log::info!("Key Click needs elementary OS's window manager, the accessibility bus and XWayland");
        }
        ok
    })
}

/// Something to label, and how to click it.
#[derive(Debug, Clone)]
struct Target {
    obj: Obj,
    place: Rect,
    field: bool,
}

/// What `find` found in the window in front.
#[derive(Debug, Clone)]
struct Labels {
    /// Where the labels may go: the window on screen.
    area: Rect,
    targets: Vec<Target>,
    message: Option<&'static str>,
}

/// Labels the window in front (called on a thread of its own).
pub fn show() -> Result<(), String> {
    let context = key_thread()?;
    let started = Instant::now();
    let labels = find()?;
    log::info!("Key Click: {} things to click, found in {} ms", labels.targets.len(), started.elapsed().as_millis());
    context.invoke(move || begin(labels));
    Ok(())
}

// ---------------------------------------------------------------- finding

/// How an app's positions become screen positions.
#[derive(Debug, Clone, Copy)]
struct Placement {
    /// `COORD_SCREEN`, or `COORD_WINDOW` (GTK 4, whose screen positions are all 0).
    coords: u32,
    /// Divided by this (Chromium's window and own controls with a text scaling factor)…
    scale: f64,
    /// …then this added.
    offset: (i32, i32),
    area: Rect,
}

fn find() -> Result<Labels, String> {
    let mut a11y = CaretTracker::new()?;
    let focus = a11y.focused_window().ok_or("no window is in front")?;
    find_in(&mut a11y, &focus)
}

fn find_in(a11y: &mut CaretTracker, focus: &FocusedWindow) -> Result<Labels, String> {
    let window = a11y
        .focused_windows(Some(focus))
        .into_iter()
        .next()
        .ok_or_else(|| format!("\"{}\" is not on the accessibility bus", focus.title))?;
    let toolkit = toolkit(a11y, &window);
    let gtk4 = toolkit.0 == "GTK" && toolkit.1.starts_with('4');
    let web_toolkit = toolkit.0 == "Chromium" || toolkit.0.contains("Gecko") || toolkit.0 == "WebKitGTK";
    let placement = placement(a11y, &window, focus, gtk4).ok_or("the window in front could not be placed")?;
    log::debug!("Key Click: {} {} window {placement:?}", toolkit.0, toolkit.1);

    let mut roles: Vec<u32> = CLICKABLE.to_vec();
    if !web_toolkit {
        roles.extend_from_slice(ROWS);
    }
    roles.push(role::DOCUMENT_WEB);
    let found = match matches(a11y, &window, &roles) {
        Some(found) => found,
        None => walk(a11y, &window, &roles),
    };

    // where each is, in the app's coordinates
    let extents = batch(
        a11y.bus(),
        found.iter().map(|(obj, _, _)| Call::new(obj, caret::COMPONENT, "GetExtents", Some((placement.coords,).to_variant()), "((iiii))")).collect(),
    );
    let rect_of = |reply: &Option<glib::Variant>| {
        let ((x, y, width, height),) = reply.as_ref()?.get::<((i32, i32, i32, i32),)>()?;
        Some(Rect { x, y, width, height })
    };
    let pages: Vec<Rect> = found.iter().zip(&extents).filter(|((_, r, _), _)| *r == role::DOCUMENT_WEB).filter_map(|(_, e)| rect_of(e)).collect();
    let mut pool: Vec<Target> = Vec::new();
    for ((obj, role, state), reply) in found.iter().zip(&extents) {
        if *role == role::DOCUMENT_WEB {
            continue;
        }
        if *role == role::TEXT && !caret::has(*state, caret::EDITABLE) {
            continue;
        }
        let Some(raw) = rect_of(reply) else { continue };
        // Chromium scales its window and its own controls, not its web pages
        let in_page = pages.iter().any(|p| p.contains(raw.x + raw.width / 2, raw.y + raw.height / 2));
        let scale = if in_page { 1.0 } else { placement.scale };
        let place = to_screen(raw, scale, placement.offset);
        let Some(place) = key_click::clip(&place, &placement.area) else { continue };
        pool.push(Target { obj: obj.clone(), place, field: FIELDS.contains(role) });
    }
    let targets = in_order(pool);
    // Chromium shows only its bare frame until accessibility is on at its start
    let message = match (targets.is_empty(), toolkit.0 == "Chromium" && found.is_empty()) {
        (false, _) => None,
        (true, true) if browser_access() == Some(true) => Some("Restart this browser so Key Click can see its buttons"),
        (true, true) => Some("Turn on Chrome-type browsers in Key Click's settings"),
        (true, false) => Some("Nothing to click here"),
    };
    Ok(Labels { area: placement.area, targets, message })
}

/// Developer aid (`lummo --dev-key-click-find [title]`): finds what Key Click
/// would label in the window titled `title` (or the one in front), without
/// showing labels or grabbing keys; logs it and writes the labels to `png`.
#[cfg(feature = "dev-snapshot")]
pub fn dev_find(title: Option<&str>, png: &std::path::Path) {
    let started = Instant::now();
    let found = CaretTracker::new().and_then(|mut a11y| {
        let focus = match title {
            Some(title) => gala::session_bus()?
                .call_sync(
                    Some("org.pantheon.gala"),
                    "/org/pantheon/gala/DesktopInterface",
                    "org.pantheon.gala.DesktopIntegration",
                    "GetWindows",
                    None,
                    Some(glib::VariantTy::new("(a(ta{sv}))").expect("valid type")),
                    gio::DBusCallFlags::NO_AUTO_START,
                    500,
                    gio::Cancellable::NONE,
                )
                .ok()
                .and_then(|reply| {
                    let windows = reply.child_value(0);
                    (0..windows.n_children()).find_map(|i| {
                        let props = glib::VariantDict::new(Some(&windows.child_value(i).child_value(1)));
                        let get = |key: &str| props.lookup_value(key, None);
                        let name = get("title").and_then(|v| v.get::<String>()).unwrap_or_default();
                        name.starts_with(title).then(|| FocusedWindow {
                            title: name,
                            width: get("width").and_then(|v| v.get::<u32>()).unwrap_or(0) as i32,
                            height: get("height").and_then(|v| v.get::<u32>()).unwrap_or(0) as i32,
                            x11: get("client-type").and_then(|v| v.get::<u32>()) == Some(1),
                        })
                    })
                })
                .ok_or_else(|| format!("no window titled {title}"))?,
            None => a11y.focused_window().ok_or("no window is in front")?,
        };
        find_in(&mut a11y, &focus)
    });
    match found {
        Ok(labels) => {
            log::info!(
                "dev Key Click: {} things in {:?}, area {:?}, {:?}",
                labels.targets.len(),
                started.elapsed(),
                labels.area,
                labels.message
            );
            for t in labels.targets.iter().take(60) {
                log::info!("dev Key Click: {:?} field={} {}", t.place, t.field, t.obj.path);
            }
            let letters: Vec<char> = key_click::LETTERS.chars().collect();
            let shown = Shown {
                area: labels.area,
                session: Session::new(key_click::labels(labels.targets.len(), &letters)),
                targets: labels.targets,
                message: labels.message,
                since: Instant::now(),
                grabs: HashMap::new(),
                settled: false,
                idle: 0,
                other_input: None,
                watch: None,
            };
            if let Some(frame) = render(&shown) {
                let written = ImageSurface::create_for_data(
                    frame.rgba.chunks_exact(4).flat_map(|p| u32::from_be_bytes([p[3], p[0], p[1], p[2]]).to_ne_bytes()).collect::<Vec<u8>>(),
                    Format::ARgb32,
                    frame.width as i32,
                    frame.height as i32,
                    frame.width as i32 * 4,
                )
                .map_err(|e| e.to_string())
                .and_then(|surface| {
                    let mut file = std::fs::File::create(png).map_err(|e| e.to_string())?;
                    surface.write_to_png(&mut file).map_err(|e| e.to_string())
                });
                log::info!("dev Key Click: labels drawn to {} ({written:?})", png.display());
            }
        }
        Err(e) => log::warn!("dev Key Click: {e}"),
    }
}

/// A toolkit's name and version, from the app's root object ("GTK", "4.14.5").
fn toolkit(a11y: &CaretTracker, window: &Obj) -> (String, String) {
    let root = Obj { bus: window.bus.clone(), path: caret::ROOT_PATH.into() };
    let get = |name: &str| a11y.property(&root, APPLICATION, name).and_then(|v| v.get::<String>()).unwrap_or_default();
    (get("ToolkitName"), get("Version"))
}

fn placement(a11y: &mut CaretTracker, window: &Obj, focus: &FocusedWindow, gtk4: bool) -> Option<Placement> {
    let surface = a11y.extents_in(window, caret::COORD_SCREEN)?;
    if !a11y.wayland() || focus.x11 {
        // X11 apps know where they are
        return Some(Placement { coords: caret::COORD_SCREEN, scale: 1.0, offset: (0, 0), area: surface });
    }
    let actors = a11y.gala_actors()?;
    let frame = (focus.width, focus.height);
    if gtk4 {
        // GTK 4 reports positions in its frame, which sits inside the window's
        // shadow: as much of it on each side, which is close enough for labels
        let actor = caret::actor_around_frame(&actors, frame)?;
        let x = actor.x + (actor.width - frame.0) / 2;
        let y = actor.y + (actor.height - frame.1) / 2;
        let area = Rect { x, y, width: frame.0, height: frame.1 };
        return Some(Placement { coords: caret::COORD_WINDOW, scale: 1.0, offset: (x, y), area });
    }
    let actor = caret::pick_window_actor(&actors, (surface.width, surface.height), Some(frame))?;
    let offset = (actor.x - surface.x, actor.y - surface.y);
    Some(Placement { coords: caret::COORD_SCREEN, scale: caret::toolkit_scale(surface, actor), offset, area: actor })
}

fn to_screen(r: Rect, scale: f64, (dx, dy): (i32, i32)) -> Rect {
    let s = |v: i32| (v as f64 / scale).round() as i32;
    Rect { x: s(r.x) + dx, y: s(r.y) + dy, width: s(r.width).max(1), height: s(r.height).max(1) }
}

/// The labels' order: reading order, one per place (`key_click::arrange`).
fn in_order(mut pool: Vec<Target>) -> Vec<Target> {
    let places = key_click::arrange(pool.iter().map(|t| t.place).collect());
    places.into_iter().filter_map(|place| pool.iter().position(|t| t.place == place).map(|i| pool.swap_remove(i))).collect()
}

/// The shown objects of `window` with one of `roles`, with their role and
/// state, through `Collection`; `None` where the app does not have it.
fn matches(a11y: &CaretTracker, window: &Obj, roles: &[u32]) -> Option<Vec<(Obj, u32, u64)>> {
    let rule = (
        bits::<2>(&[caret::SHOWING, caret::VISIBLE]),
        caret::MATCH_ALL,
        HashMap::<String, String>::new(),
        caret::MATCH_ALL,
        bits::<4>(&roles.iter().copied().filter(|r| *r < 128).collect::<Vec<_>>()),
        caret::MATCH_ANY,
        Vec::<String>::new(),
        caret::MATCH_ALL,
        false,
    );
    let args = (rule, caret::SORT_CANONICAL, key_click::MAX_TARGETS as i32 * 2, true).to_variant();
    let reply = a11y.call(window, caret::COLLECTION, "GetMatches", Some(args), "(a(so))")?;
    let objs = caret::refs(&reply.child_value(0));
    let details = batch(
        a11y.bus(),
        objs.iter()
            .flat_map(|obj| {
                [
                    Call::new(obj, caret::ACCESSIBLE, "GetRole", None, "(u)"),
                    Call::new(obj, caret::ACCESSIBLE, "GetState", None, "(au)"),
                ]
            })
            .collect(),
    );
    Some(objs.into_iter().zip(details.chunks(2)).filter_map(|(obj, d)| Some((obj, role_of(&d[0])?, state_of(&d[1])))).collect())
}

/// The same as `matches`, by walking the shown objects of `window` a level
/// at a time.
fn walk(a11y: &CaretTracker, window: &Obj, roles: &[u32]) -> Vec<(Obj, u32, u64)> {
    let started = Instant::now();
    let mut found = Vec::new();
    let mut level = vec![window.clone()];
    let mut seen = 0;
    while !level.is_empty() && seen < MAX_NODES && started.elapsed() < MAX_FIND_TIME {
        seen += level.len();
        let replies = batch(
            a11y.bus(),
            level
                .iter()
                .flat_map(|obj| {
                    [
                        Call::new(obj, caret::ACCESSIBLE, "GetRole", None, "(u)"),
                        Call::new(obj, caret::ACCESSIBLE, "GetState", None, "(au)"),
                        Call::new(obj, caret::ACCESSIBLE, "GetChildren", None, "(a(so))"),
                    ]
                })
                .collect(),
        );
        let mut next = Vec::new();
        for (obj, r) in level.iter().zip(replies.chunks(3)) {
            let state = state_of(&r[1]);
            let is_window = obj == window;
            if !is_window && !(caret::has(state, caret::SHOWING) && caret::has(state, caret::VISIBLE)) {
                continue;
            }
            let role = role_of(&r[0]).unwrap_or(0);
            if !is_window && roles.contains(&role) {
                found.push((obj.clone(), role, state));
                if LEAVES.contains(&role) {
                    continue;
                }
            }
            if let Some(children) = &r[2] {
                next.extend(caret::refs(&children.child_value(0)));
            }
        }
        level = next;
    }
    log::debug!("Key Click walked {seen} objects in {} ms", started.elapsed().as_millis());
    found
}

fn role_of(reply: &Option<glib::Variant>) -> Option<u32> {
    reply.as_ref()?.get::<(u32,)>().map(|(r,)| r)
}

fn state_of(reply: &Option<glib::Variant>) -> u64 {
    reply
        .as_ref()
        .and_then(|v| v.child_value(0).get::<Vec<u32>>())
        .map(|words| words.iter().take(2).enumerate().fold(0u64, |acc, (i, w)| acc | (*w as u64) << (32 * i)))
        .unwrap_or(0)
}

/// An `ai` bit set of `N` words, as AT-SPI's match rules take them.
fn bits<const N: usize>(numbers: &[u32]) -> Vec<i32> {
    let mut words = [0u32; N];
    for n in numbers {
        if let Some(word) = words.get_mut(*n as usize / 32) {
            *word |= 1 << (n % 32);
        }
    }
    words.iter().map(|w| *w as i32).collect()
}

/// One question to an accessible object.
struct Call {
    obj: Obj,
    iface: &'static str,
    method: &'static str,
    args: Option<glib::Variant>,
    reply: &'static str,
}

impl Call {
    fn new(obj: &Obj, iface: &'static str, method: &'static str, args: Option<glib::Variant>, reply: &'static str) -> Self {
        Self { obj: obj.clone(), iface, method, args, reply }
    }
}

/// Asks all `calls` at once rather than one after another, a few hundred at
/// a time, and returns the replies in their order (`None` for a failed one).
/// Apps answer in turn, but no time is lost waiting between questions.
fn batch(bus: &gio::DBusConnection, calls: Vec<Call>) -> Vec<Option<glib::Variant>> {
    let mut replies: Vec<Option<glib::Variant>> = Vec::with_capacity(calls.len());
    let context = glib::MainContext::new();
    let asked = context.with_thread_default(|| {
        for chunk in calls.chunks(BATCH) {
            let answers: Rc<RefCell<Vec<Option<glib::Variant>>>> = Rc::new(RefCell::new(vec![None; chunk.len()]));
            let waiting = Rc::new(Cell::new(chunk.len()));
            for (i, call) in chunk.iter().enumerate() {
                let answers = answers.clone();
                let waiting = waiting.clone();
                let Ok(reply_type) = glib::VariantTy::new(call.reply) else {
                    waiting.set(waiting.get() - 1);
                    continue;
                };
                bus.call(
                    Some(&call.obj.bus),
                    &call.obj.path,
                    call.iface,
                    call.method,
                    call.args.as_ref(),
                    Some(reply_type),
                    gio::DBusCallFlags::NO_AUTO_START,
                    CALL_TIMEOUT_MS,
                    gio::Cancellable::NONE,
                    move |reply| {
                        answers.borrow_mut()[i] = reply.ok();
                        waiting.set(waiting.get() - 1);
                    },
                );
            }
            // every call ends, in its answer or its time-out
            while waiting.get() > 0 {
                context.iteration(true);
            }
            replies.extend(answers.take());
        }
    });
    if asked.is_err() {
        log::warn!("Key Click could not ask the accessibility bus");
    }
    replies.resize(calls.len(), None);
    replies
}

// ---------------------------------------------------------------- keys and labels

/// Chromium, and apps built on it, show their buttons to screen readers only
/// when this is on as they start. It does not start a screen reader.
const BROWSER_ACCESS: (&str, &str) = ("org.gnome.desktop.interface", "toolkit-accessibility");

/// Whether Chrome-type browsers show their buttons; `None` without the setting.
pub fn browser_access() -> Option<bool> {
    let (schema, key) = BROWSER_ACCESS;
    super::toggles::settings(schema, key).map(|settings| settings.boolean(key))
}

pub fn set_browser_access(on: bool) -> Result<(), String> {
    let (schema, key) = BROWSER_ACCESS;
    super::toggles::required(schema, key)?.set_boolean(key, on).map_err(|e| e.to_string())?;
    gio::Settings::sync();
    log::info!("Key Click: Chrome-type browsers {}", if on { "on" } else { "off" });
    Ok(())
}

/// The accelerators grabbed while labels are shown, and what each is.
fn keys() -> Vec<(String, Press, bool)> {
    let mut keys: Vec<(String, Press, bool)> = Vec::new();
    for c in key_click::LETTERS.chars() {
        keys.push((c.to_string(), Press::Letter(c), false));
        keys.push((format!("<Shift>{c}"), Press::Letter(c), true));
    }
    keys.push(("BackSpace".into(), Press::Backspace, false));
    keys.push(("Escape".into(), Press::Leave, false));
    keys
}

/// The file that says Lummo holds grabs (it goes at log-out with Gala's).
fn grabs_marker() -> PathBuf {
    glib::user_runtime_dir().join("lummo-key-click-grabs")
}

/// Lets go of the keys a crash left grabbed: Gala hands an accelerator
/// already grabbed back to whoever grabs it again.
pub fn release_leftover_keys() {
    if !grabs_marker().exists() {
        return;
    }
    std::thread::spawn(|| {
        let Ok(bus) = gala::session_bus() else { return };
        for (accel, _, _) in keys() {
            if let Ok(id) = gala::grab_accelerator(&bus, &accel) {
                if id != 0 {
                    let _ = gala::ungrab_accelerator(&bus, id);
                }
            }
        }
        let _ = std::fs::remove_file(grabs_marker());
        log::info!("Key Click let go of the keys left grabbed");
    });
}

struct Shown {
    area: Rect,
    targets: Vec<Target>,
    session: Session,
    message: Option<&'static str>,
    /// When the labels came, or the last grabbed key.
    since: Instant,
    /// Grabbed accelerator ids and what they are.
    grabs: HashMap<u32, (Press, bool)>,
    /// The user let go of everything after the hotkey: other input counts.
    settled: bool,
    /// Mutter's idle time at the last look.
    idle: u32,
    /// Other input came at this time; Key Click ends unless a grabbed key follows.
    other_input: Option<Instant>,
    /// The 50 ms look at other input, on this thread's own main context.
    watch: Option<glib::Source>,
}

thread_local! {
    static SHOWN: RefCell<Option<Shown>> = const { RefCell::new(None) };
    static OVERLAY: RefCell<Option<Overlay>> = const { RefCell::new(None) };
    static BUS: RefCell<Option<gio::DBusConnection>> = const { RefCell::new(None) };
}

/// The thread that shows the labels and hears the keys, with its main context.
fn key_thread() -> Result<glib::MainContext, String> {
    static CONTEXT: OnceLock<Result<glib::MainContext, String>> = OnceLock::new();
    CONTEXT
        .get_or_init(|| {
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::Builder::new()
                .name("lummo-key-click".into())
                .spawn(move || {
                    let context = glib::MainContext::new();
                    let ran = context.with_thread_default(|| {
                        let bus = match gala::session_bus() {
                            Ok(bus) => bus,
                            Err(e) => {
                                let _ = tx.send(Err(e));
                                return;
                            }
                        };
                        let _subscription = gala::on_accelerator_activated(&bus, |action, _| on_accelerator(action));
                        BUS.set(Some(bus));
                        let _ = tx.send(Ok(glib::MainContext::ref_thread_default()));
                        glib::MainLoop::new(Some(&glib::MainContext::ref_thread_default()), false).run();
                    });
                    if ran.is_err() {
                        log::warn!("Key Click could not start its thread");
                    }
                })
                .map_err(|e| e.to_string())?;
            rx.recv().map_err(|e| e.to_string())?
        })
        .clone()
}

fn bus() -> Option<gio::DBusConnection> {
    BUS.with_borrow(|bus| bus.clone())
}

/// Shows `labels` and grabs the keys that type them.
fn begin(labels: Labels) {
    end();
    let Some(bus) = bus() else { return };
    let letters: Vec<char> = key_click::LETTERS.chars().collect();
    let names = key_click::labels(labels.targets.len(), &letters);
    let mut grabs = HashMap::new();
    if labels.message.is_none() {
        let _ = std::fs::write(grabs_marker(), b"");
        for (accel, press, shift) in keys() {
            match gala::grab_accelerator(&bus, &accel) {
                Ok(id) if id != 0 => {
                    grabs.insert(id, (press, shift));
                }
                other => {
                    log::warn!("Key Click could not grab {accel}: {other:?}");
                    release(&bus, &grabs);
                    return;
                }
            }
        }
    }
    let shown = Shown {
        area: labels.area,
        targets: labels.targets,
        session: Session::new(names),
        message: labels.message,
        since: Instant::now(),
        grabs,
        settled: false,
        idle: 0,
        other_input: None,
        watch: Some(every(WATCH_EVERY, watch)),
    };
    SHOWN.set(Some(shown));
    draw();
}

/// Runs `f` every `period` on this thread's main context. (`timeout_add_local`
/// would use the app's main context, which the GTK thread owns, and panic.)
fn every(period: Duration, f: fn()) -> glib::Source {
    let source = glib::timeout_source_new(period, None, glib::Priority::DEFAULT, move || {
        f();
        glib::ControlFlow::Continue
    });
    source.attach(Some(&glib::MainContext::ref_thread_default()));
    source
}

fn release(bus: &gio::DBusConnection, grabs: &HashMap<u32, (Press, bool)>) {
    for id in grabs.keys() {
        let _ = gala::ungrab_accelerator(bus, *id);
    }
    let _ = std::fs::remove_file(grabs_marker());
}

/// Hides the labels and lets go of the keys.
fn end() {
    let Some(shown) = SHOWN.take() else { return };
    if let Some(bus) = bus() {
        release(&bus, &shown.grabs);
    }
    if let Some(watch) = shown.watch {
        watch.destroy();
    }
    OVERLAY.with_borrow_mut(|overlay| {
        if let Some(overlay) = overlay {
            overlay.hide();
        }
    });
}

fn on_accelerator(action: u32) {
    let step = SHOWN.with_borrow_mut(|shown| {
        let shown = shown.as_mut()?;
        let (press, shift) = *shown.grabs.get(&action)?;
        shown.since = Instant::now();
        shown.other_input = None;
        // its release starts the idle time over: wait for quiet again
        shown.settled = false;
        Some((shown.session.press(press), shift))
    });
    match step {
        Some((Step::Narrowed, _)) => draw(),
        Some((Step::Chosen(i), shift)) => {
            let target = SHOWN.with_borrow(|shown| shown.as_ref().and_then(|s| s.targets.get(i).cloned()));
            end();
            if let Some(target) = target {
                std::thread::spawn(move || click(&target, shift));
            }
        }
        Some((Step::Left, _)) => end(),
        Some((Step::Ignored, _)) | None => {}
    }
}

/// Ends Key Click after its message, after a while with nothing typed, or
/// at input that is not a label's key.
fn watch() {
    let idle = bus().and_then(|bus| idle_time(&bus));
    let over = SHOWN.with_borrow_mut(|shown| {
        let Some(shown) = shown.as_mut() else { return false };
        let elapsed = shown.since.elapsed();
        if (shown.message.is_some() && elapsed > MESSAGE_FOR) || elapsed > key_click::IDLE {
            return true;
        }
        let Some(idle) = idle else { return false };
        if shown.settled && idle < shown.idle && shown.other_input.is_none() {
            shown.other_input = Some(Instant::now());
        }
        if idle >= SETTLED_AFTER {
            shown.settled = true;
        }
        shown.idle = idle;
        shown.other_input.is_some_and(|at| at.elapsed() > OTHER_INPUT_WAIT)
    });
    if over {
        end();
    }
}

/// Milliseconds since the last key, click or move of the mouse.
fn idle_time(bus: &gio::DBusConnection) -> Option<u32> {
    let reply = bus
        .call_sync(
            Some("org.gnome.Mutter.IdleMonitor"),
            "/org/gnome/Mutter/IdleMonitor/Core",
            "org.gnome.Mutter.IdleMonitor",
            "GetIdletime",
            None,
            Some(glib::VariantTy::new("(t)").expect("valid type")),
            gio::DBusCallFlags::NO_AUTO_START,
            500,
            gio::Cancellable::NONE,
        )
        .ok()?;
    reply.child_value(0).get::<u64>().map(|ms| ms.min(u32::MAX as u64) as u32)
}

fn draw() {
    let frame = SHOWN.with_borrow(|shown| shown.as_ref().and_then(|s| render(s).map(|f| (f, s.area))));
    let Some((frame, area)) = frame else { return };
    OVERLAY.with_borrow_mut(|overlay| {
        if overlay.is_none() {
            match Overlay::new() {
                Ok(new) => *overlay = Some(new),
                Err(e) => log::warn!("Key Click could not make its window: {e}"),
            }
        }
        if let Some(overlay) = overlay {
            overlay.present(Some(&frame), area.x, area.y, 1.0);
        }
    });
}

/// The labels (or the message) over the window, as a picture of its size.
fn render(shown: &Shown) -> Option<Frame> {
    let (width, height) = (shown.area.width.max(1), shown.area.height.max(1));
    let mut surface = ImageSurface::create(Format::ARgb32, width, height).ok()?;
    {
        let cr = Context::new(&surface).ok()?;
        cr.select_font_face("Sans", FontSlant::Normal, FontWeight::Bold);
        let local = Rect { x: 0, y: 0, width, height };
        match shown.message {
            Some(message) => {
                cr.set_font_size(15.0);
                let text = cr.text_extents(message).ok()?;
                let font = cr.font_extents().ok()?;
                let (w, h) = (text.x_advance() + 28.0, font.ascent() + font.descent() + 16.0);
                let (x, y) = ((width as f64 - w) / 2.0, (height as f64 - h) / 2.0);
                label_box(&cr, x, y, w, h, 7.0);
                set(&cr, TEXT);
                cr.move_to(x + 14.0, y + 8.0 + font.ascent());
                let _ = cr.show_text(message);
            }
            None => {
                cr.set_font_size(12.5);
                let font = cr.font_extents().ok()?;
                let typed = shown.session.typed().to_uppercase();
                for (i, target) in shown.targets.iter().enumerate() {
                    if !shown.session.matches(i) {
                        continue;
                    }
                    let Some(label) = shown.session.labels().get(i) else { continue };
                    let label = label.to_uppercase();
                    let advance = cr.text_extents(&label).ok()?.x_advance();
                    let (w, h) = ((advance + 8.0).ceil() as i32, (font.ascent() + font.descent() + 2.0).ceil() as i32);
                    let place = Rect { x: target.place.x - shown.area.x, y: target.place.y - shown.area.y, ..target.place };
                    let (x, y) = key_click::label_at(&place, w, h, &local);
                    label_box(&cr, x as f64 + 0.5, y as f64 + 0.5, w as f64 - 1.0, h as f64 - 1.0, 3.0);
                    let (done, rest) = label.split_at(typed.len().min(label.len()));
                    let baseline = y as f64 + 1.0 + font.ascent();
                    cr.move_to(x as f64 + 4.0, baseline);
                    set(&cr, TYPED);
                    let _ = cr.show_text(done);
                    set(&cr, TEXT);
                    let _ = cr.show_text(rest);
                }
            }
        }
    }
    surface.flush();
    let stride = surface.stride() as usize;
    let data = surface.data().ok()?;
    // cairo's premultiplied ARGB words (BGRA in memory here) to premultiplied RGBA
    let mut rgba = Vec::with_capacity(width as usize * height as usize * 4);
    for row in data.chunks(stride).take(height as usize) {
        for p in row[..width as usize * 4].chunks_exact(4) {
            let argb = u32::from_ne_bytes([p[0], p[1], p[2], p[3]]);
            rgba.extend_from_slice(&[(argb >> 16) as u8, (argb >> 8) as u8, argb as u8, (argb >> 24) as u8]);
        }
    }
    Some(Frame { width: width as u32, height: height as u32, rgba, margin: 0 })
}

/// A rounded label: filled, with a darker edge.
fn label_box(cr: &Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    use std::f64::consts::{FRAC_PI_2, PI};
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -FRAC_PI_2, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, FRAC_PI_2);
    cr.arc(x + r, y + h - r, r, FRAC_PI_2, PI);
    cr.arc(x + r, y + r, r, PI, PI + FRAC_PI_2);
    cr.close_path();
    set(cr, LABEL);
    let _ = cr.fill_preserve();
    set(cr, LABEL_EDGE);
    cr.set_line_width(1.0);
    let _ = cr.stroke();
}

fn set(cr: &Context, (r, g, b): (f64, f64, f64)) {
    cr.set_source_rgb(r, g, b);
}

// ---------------------------------------------------------------- clicking

/// Clicks `target` the way its app offers: its click action, the focus for a
/// field, else the focus and Enter; with `right`, the focus and Shift+F10.
fn click(target: &Target, right: bool) {
    // the label's key, and Shift, are let go first: the app sees no keys held
    typing::keys_up();
    let Ok(a11y) = CaretTracker::new() else { return };
    let focus = || {
        a11y.call(&target.obj, caret::COMPONENT, "GrabFocus", None, "(b)").and_then(|r| r.get::<(bool,)>()).is_some_and(|(ok,)| ok)
    };
    let press = |keys: &[&[u32]]| {
        if let Err(e) = typing::press_keys(keys) {
            log::warn!("Key Click could not press keys: {e}");
        }
    };
    if right {
        if focus() {
            press(&[&[SHIFT_L, F10]]);
        }
        return;
    }
    if target.field {
        focus();
        return;
    }
    let actions: Vec<String> = a11y
        .call(&target.obj, ACTION, "GetActions", None, "(a(sss))")
        .and_then(|r| r.child_value(0).get::<Vec<(String, String, String)>>())
        .map(|list| list.into_iter().map(|(name, _, _)| name.to_lowercase()).collect())
        .unwrap_or_default();
    if let Some(index) = click_action(&actions) {
        let done = a11y.call(&target.obj, ACTION, "DoAction", Some((index as i32,).to_variant()), "(b)");
        if done.and_then(|r| r.get::<(bool,)>()).is_some_and(|(ok,)| ok) {
            return;
        }
    }
    if focus() {
        press(&[&[RETURN]]);
    }
}

/// Which of the actions is the click: the best-named one, else the first
/// (Chromium leaves them unnamed); `None` without actions.
fn click_action(actions: &[String]) -> Option<usize> {
    CLICK_ACTIONS
        .iter()
        .find_map(|wanted| actions.iter().position(|a| a == wanted))
        .or_else(|| (!actions.is_empty()).then_some(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roles_make_bit_sets() {
        assert_eq!(bits::<2>(&[caret::SHOWING, caret::VISIBLE]), [(1 << 25) | (1 << 30), 0]);
        assert_eq!(bits::<4>(&[role::LINK, role::TREE_ITEM]), [0, 0, (1 << 24) | (1 << 27), 0]);
        // beyond the set: left out rather than wrapped
        assert_eq!(bits::<4>(&[role::PUSH_BUTTON_MENU]), [0, 0, 0, 0]);
        assert_eq!(bits::<1>(&[31]), [i32::MIN]);
    }

    #[test]
    fn the_click_is_the_best_named_action() {
        let names = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(click_action(&names(&["activate", "click"])), Some(1));
        assert_eq!(click_action(&names(&["", ""])), Some(0), "Chromium's unnamed ones");
        assert_eq!(click_action(&names(&["toggle"])), Some(0));
        assert_eq!(click_action(&[]), None);
    }

    #[test]
    fn every_letter_is_grabbed_with_and_without_shift() {
        let keys = keys();
        assert_eq!(keys.len(), key_click::LETTERS.len() * 2 + 2);
        assert!(keys.iter().any(|(a, p, s)| a == "<Shift>s" && *p == Press::Letter('s') && *s));
        assert!(keys.iter().any(|(a, p, _)| a == "Escape" && *p == Press::Leave));
    }

    #[test]
    fn targets_keep_their_objects_in_reading_order() {
        let t = |path: &str, x, y| Target {
            obj: Obj { bus: ":1.1".into(), path: path.into() },
            place: Rect { x, y, width: 40, height: 20 },
            field: false,
        };
        let ordered = in_order(vec![t("/b", 300, 10), t("/a", 10, 10), t("/c", 10, 100), t("/same", 11, 11)]);
        let paths: Vec<&str> = ordered.iter().map(|t| t.obj.path.as_str()).collect();
        assert_eq!(paths, ["/a", "/b", "/c"]);
    }

    #[test]
    fn scaled_positions_reach_the_screen() {
        let r = Rect { x: 120, y: 60, width: 24, height: 12 };
        assert_eq!(to_screen(r, 1.2, (10, 20)), Rect { x: 110, y: 70, width: 20, height: 10 });
        assert_eq!(to_screen(r, 1.0, (0, 0)), r);
    }
}
