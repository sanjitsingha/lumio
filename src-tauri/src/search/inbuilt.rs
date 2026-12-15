//! Applications that are part of Lummo. They are found like any other and
//! open on their page in the Lummo window.

use std::sync::Arc;

use super::fuzzy::{fold, CONTIGUOUS_MATCH};
use super::types::{ExecuteMode, ResultIcon, ResultKind, SearchResult};
use super::{ExecutedItem, SearchContext, SearchProvider};
use crate::error::{AppError, AppResult};
use crate::storage::settings::SpotlightSettings;

pub struct InbuiltApp {
    pub id: &'static str,
    /// False hides it for now: Spotlight and the Shortcut page leave it out.
    pub shown: bool,
    pub name: &'static str,
    pub description: &'static str,
    pub keywords: &'static [&'static str],
}

pub const FOCUS: &str = "focus";
pub const DOWNLOAD_ANY: &str = "downloadany";
pub const SUPER_SNIPPET: &str = "supersnippet";
pub const AUTO_QUIT: &str = "autoquit";
pub const KEY_CLICK: &str = "keyclick";

/// The apps the Linux copy leaves out where they cannot work: Key Click needs
/// elementary OS's window manager (Gala) and the accessibility bus.
pub const NOT_ON_THIS_LINUX: &[&str] = &[KEY_CLICK];

/// The apps the Microsoft Store's copy leaves out. Download Any downloads yt-dlp
/// and FFmpeg after install and mostly downloads from YouTube, which the Store's
/// policies on downloaded code (10.2.2) and on third-party content (11.2, 11.8)
/// put at risk; its tools folder would also be virtualized in the package.
pub const LEFT_OUT_OF_STORE: &[&str] = &[DOWNLOAD_ANY];

/// The apps this copy of Lummo leaves out: none, [`LEFT_OUT_OF_STORE`] in the
/// Store's copy, or [`NOT_ON_THIS_LINUX`] on a Linux without them. They are nowhere: not in
/// Spotlight, Settings, Addons or the Shortcut page.
pub fn unavailable() -> &'static [&'static str] {
    if cfg!(target_os = "linux") {
        return if crate::platform::key_click::supported() { &[] } else { NOT_ON_THIS_LINUX };
    }
    if crate::platform::from_store() { LEFT_OUT_OF_STORE } else { &[] }
}

/// Whether this copy of Lummo has `app` (`downloadany`).
pub fn available(app: &str) -> bool {
    !unavailable().contains(&app)
}

/// `public/inbuilt/<id>.svg` (or `.png`, which `ResultIcon.jsx` is told of) is the icon of each.
pub static INBUILT: &[InbuiltApp] = &[
    InbuiltApp {
        id: FOCUS,
        shown: false,
        name: "Focus",
        description: "Focus Timer",
        keywords: &["focus timer", "timer", "pomodoro", "countdown", "focus session", "deep work", "concentrate", "study timer"],
    },
    InbuiltApp {
        id: DOWNLOAD_ANY,
        shown: true,
        name: "Download Any",
        description: "YouTube Downloader",
        keywords: &[
            "youtube",
            "youtube downloader",
            "video downloader",
            "download video",
            "youtube to mp3",
            "mp3",
            "thumbnail",
        ],
    },
    InbuiltApp {
        id: SUPER_SNIPPET,
        shown: true,
        name: "Super Snippet",
        description: "Text Expander",
        keywords: &["snippets", "text expander", "text replacement", "templates", "canned responses", "autotext"],
    },
    InbuiltApp {
        id: AUTO_QUIT,
        shown: true,
        name: "Auto Quit",
        description: "Quit Apps Automatically",
        keywords: &["quit apps", "close apps", "auto close", "app timer"],
    },
    InbuiltApp {
        id: KEY_CLICK,
        shown: true,
        name: "Key Click",
        description: "Click with the Keyboard",
        keywords: &[
            "click",
            "keyboard click",
            "click buttons",
            "no mouse",
            "mouseless",
            "hints",
            "link hints",
            "vimium",
            "homerow",
            "shortcat",
        ],
    },
];

/// A page of an app of [`INBUILT`], with an alias and a hotkey of its own:
/// `lummo:<app>/<view>` opens the app's page at that view.
pub struct InbuiltAction {
    pub app: &'static str,
    pub view: &'static str,
    pub name: &'static str,
}

pub static INBUILT_ACTIONS: &[InbuiltAction] = &[
    InbuiltAction { app: SUPER_SNIPPET, view: "new", name: "Create Snippet" },
    InbuiltAction { app: SUPER_SNIPPET, view: "all", name: "All Snippets" },
    InbuiltAction { app: DOWNLOAD_ANY, view: "new", name: "New Download" },
    InbuiltAction { app: DOWNLOAD_ANY, view: "history", name: "Download History" },
    InbuiltAction { app: AUTO_QUIT, view: "apps", name: "Apps to Quit" },
    // labels the window in front, rather than opening a page (`key_click::show`)
    InbuiltAction { app: KEY_CLICK, view: CLICK_WITH_KEYBOARD, name: "Click with Keyboard" },
];

/// The view of Key Click that labels the window in front: `lummo:keyclick/labels`.
pub const CLICK_WITH_KEYBOARD: &str = "labels";

impl InbuiltAction {
    /// Its local id: `supersnippet/new`.
    pub fn local_id(&self) -> String {
        format!("{}/{}", self.app, self.view)
    }
}

fn find_action(local_id: &str) -> Option<&'static InbuiltAction> {
    INBUILT_ACTIONS.iter().find(|a| local_id.split_once('/') == Some((a.app, a.view)))
}

/// Opens an app of [`INBUILT`]: Download Any with the video a pasted link
/// names, or the app's page at one of its views ([`INBUILT_ACTIONS`]).
pub type Open = Arc<dyn Fn(&'static str, Option<&str>, Option<&'static str>) + Send + Sync>;

/// Before the video's id in the local id of "Open in Download Any".
const VIDEO: &str = "downloadany/";
/// Above any match: a link pasted alone asks for nothing else.
const LINK_SCORE: f32 = 10_000.0;
/// What an app says of itself right now, in place of its description.
pub type Status = Arc<dyn Fn(&'static str) -> Option<String> + Send + Sync>;

pub struct InbuiltProvider {
    open: Open,
    status: Status,
}

impl InbuiltProvider {
    pub fn new(open: Open, status: Status) -> Self {
        Self { open, status }
    }

    fn to_result(&self, app: &InbuiltApp, id: &'static str, score: f32) -> SearchResult {
        SearchResult {
            id: format!("lummo:{id}"),
            kind: ResultKind::App,
            title: app.name.into(),
            subtitle: (self.status)(id).unwrap_or_else(|| app.description.into()),
            icon: ResultIcon::Inbuilt { name: id },
            score,
            reveal: false,
            note: None,
            actions: Vec::new(),
        }
    }

    /// One of the apps' pages, as an action: "Create Snippet" in Super Snippet.
    fn action_result(&self, action: &InbuiltAction, score: f32) -> SearchResult {
        let app = find(action.app).expect("an action's app is part of Lummo");
        SearchResult {
            id: format!("lummo:{}", action.local_id()),
            kind: ResultKind::Action,
            title: action.name.into(),
            subtitle: app.name.into(),
            icon: ResultIcon::Inbuilt { name: action.app },
            score,
            reveal: false,
            note: None,
            actions: Vec::new(),
        }
    }

    /// "Open in Download Any", for a YouTube link pasted in Spotlight.
    fn video_result(&self, video: &str, score: f32) -> SearchResult {
        SearchResult {
            id: format!("lummo:{VIDEO}{video}"),
            kind: ResultKind::Action,
            title: "Open in Download Any".into(),
            subtitle: format!("youtube.com/watch?v={video}"),
            icon: ResultIcon::Inbuilt { name: DOWNLOAD_ANY },
            score,
            reveal: false,
            note: None,
            actions: Vec::new(),
        }
    }
}

/// The video of an "Open in Download Any" local id.
fn video(local_id: &str) -> Option<&str> {
    local_id.strip_prefix(VIDEO).filter(|id| crate::download_any::is_video_id(id))
}

fn find(local_id: &str) -> Option<&'static InbuiltApp> {
    INBUILT.iter().find(|app| app.id == local_id && app.shown)
}

impl SearchProvider for InbuiltProvider {
    fn id(&self) -> &'static str {
        "lummo"
    }

    fn enabled(&self, settings: &SpotlightSettings) -> bool {
        settings.search_applications
    }

    fn search(&self, ctx: &SearchContext<'_>, out: &mut Vec<SearchResult>) {
        if let Some(video) = crate::download_any::linked_video(ctx.raw) {
            out.push(self.video_result(&video, LINK_SCORE));
            return;
        }
        for app in INBUILT.iter().filter(|a| a.shown) {
            let name = ctx.query.score(&fold(app.name), true);
            let keyword = app
                .keywords
                .iter()
                .filter_map(|k| ctx.query.score(&fold(k), true))
                .filter(|s| *s >= CONTIGUOUS_MATCH)
                .max()
                .map(|s| s * 9 / 10);
            if let Some(score) = name.max(keyword) {
                out.push(self.to_result(app, app.id, score as f32));
            }
        }
        for action in INBUILT_ACTIONS {
            // above the app itself: "snippet" is most likely to make one
            if let Some(score) = ctx.query.score(&fold(action.name), true) {
                out.push(self.action_result(action, (score * 11 / 10) as f32));
            }
        }
    }

    fn execute(&self, local_id: &str, _mode: ExecuteMode) -> AppResult<ExecutedItem> {
        if let Some(action) = find_action(local_id) {
            (self.open)(action.app, None, Some(action.view));
            return Ok(ExecutedItem { kind: ResultKind::Action, title: action.name.into(), subtitle: find(action.app).map(|a| a.name).unwrap_or("").into() });
        }
        if let Some(video) = video(local_id) {
            (self.open)(DOWNLOAD_ANY, Some(video), None);
            let result = self.video_result(video, 0.0);
            return Ok(ExecutedItem { kind: result.kind, title: result.title, subtitle: result.subtitle });
        }
        let app = find(local_id).ok_or_else(|| AppError::NotFound("This application is no longer part of Lummo.".into()))?;
        (self.open)(app.id, None, None);
        Ok(ExecutedItem { kind: ResultKind::App, title: app.name.into(), subtitle: app.description.into() })
    }

    fn resolve(&self, local_id: &str) -> Option<SearchResult> {
        if let Some(action) = find_action(local_id) {
            return Some(self.action_result(action, 0.0));
        }
        if let Some(video) = video(local_id) {
            return Some(self.video_result(video, 0.0));
        }
        find(local_id).map(|app| self.to_result(app, app.id, 0.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::fuzzy::Query;
    use std::sync::Mutex;

    type Opened = Arc<Mutex<Vec<(&'static str, Option<String>)>>>;

    fn provider(status: Option<&'static str>) -> (InbuiltProvider, Opened) {
        let opened: Opened = Arc::default();
        let record = opened.clone();
        let open: Open = Arc::new(move |id, video, view| record.lock().unwrap().push((id, video.or(view).map(str::to_string))));
        (InbuiltProvider::new(open, Arc::new(move |_| status.map(str::to_string))), opened)
    }

    fn found(raw: &str) -> Vec<SearchResult> {
        let query = Query::new(raw);
        let settings = SpotlightSettings::default();
        let ctx = SearchContext { raw, query: &query, settings: &settings, limit: 24 };
        let mut out = Vec::new();
        provider(None).0.search(&ctx, &mut out);
        out
    }

    #[test]
    fn focus_is_hidden_for_now() {
        for raw in ["focus", "Foc", "timer", "pomodoro", "focus timer", "countdown"] {
            assert!(found(raw).iter().all(|r| r.id != "lummo:focus"), "{raw}");
        }
        let (provider, _) = provider(None);
        assert!(provider.resolve(FOCUS).is_none());
        for raw in ["chrome", "files", "time in dubai", "z"] {
            assert!(found(raw).is_empty(), "{raw}");
        }
    }

    #[test]
    fn download_any_is_found_by_what_it_does() {
        for raw in ["download any", "Download", "youtube", "YouTube downloader", "mp3", "thumbnail", "video downloader"] {
            let found = found(raw);
            // the app first, its pages after it
            assert!(!found.is_empty(), "{raw}");
            assert_eq!((found[0].id.as_str(), found[0].subtitle.as_str()), ("lummo:downloadany", "YouTube Downloader"));
        }
    }

    #[test]
    fn super_snippet_is_found_by_what_it_does() {
        for raw in ["super snippet", "Snippet", "snippets", "text expander", "templates", "canned responses"] {
            let found = found(raw);
            // the app first, its pages after it
            assert!(!found.is_empty(), "{raw}");
            assert_eq!((found[0].id.as_str(), found[0].subtitle.as_str()), ("lummo:supersnippet", "Text Expander"));
        }
    }

    #[test]
    fn it_opens_and_says_how_it_is() {
        let (provider, opened) = provider(Some("2 apps"));
        assert_eq!(provider.resolve(AUTO_QUIT).unwrap().subtitle, "2 apps");
        assert!(provider.resolve("nope").is_none());
        let item = provider.execute(AUTO_QUIT, ExecuteMode::Open).unwrap();
        assert_eq!((item.title.as_str(), item.kind), ("Auto Quit", ResultKind::App));
        assert!(provider.execute("nope", ExecuteMode::Open).is_err());
        assert_eq!(*opened.lock().unwrap(), [(AUTO_QUIT, None)]);
    }

    #[test]
    fn a_pasted_youtube_link_opens_in_download_any() {
        let results = found("https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=42s");
        assert_eq!(results.len(), 1);
        let result = &results[0];
        assert_eq!(
            (result.id.as_str(), result.title.as_str(), result.kind),
            ("lummo:downloadany/dQw4w9WgXcQ", "Open in Download Any", ResultKind::Action)
        );
        assert!(result.score >= LINK_SCORE);

        let (provider, opened) = provider(None);
        let (_, local) = crate::search::split_id(&result.id).unwrap();
        assert_eq!(provider.resolve(local).unwrap().subtitle, "youtube.com/watch?v=dQw4w9WgXcQ");
        let item = provider.execute(local, ExecuteMode::Open).unwrap();
        assert_eq!(item.title, "Open in Download Any");
        assert_eq!(*opened.lock().unwrap(), [(DOWNLOAD_ANY, Some("dQw4w9WgXcQ".to_string()))]);
        for bad in ["downloadany/", "downloadany/short", "downloadany/../../etc/passwd"] {
            assert!(provider.execute(bad, ExecuteMode::Open).is_err(), "{bad}");
            assert!(provider.resolve(bad).is_none(), "{bad}");
        }
        // a bare id is searched like any other word
        assert!(found("dQw4w9WgXcQ").is_empty());
    }

    #[test]
    fn the_apps_pages_open_by_name_and_as_commands() {
        let (provider, opened) = provider(None);
        let found = found("create snippet");
        assert_eq!((found[0].id.as_str(), found[0].subtitle.as_str()), ("lummo:supersnippet/new", "Super Snippet"));
        assert_eq!(provider.resolve("downloadany/history").unwrap().title, "Download History");
        provider.execute("autoquit/apps", ExecuteMode::Open).unwrap();
        provider.execute("downloadany/new", ExecuteMode::Open).unwrap();
        assert_eq!(*opened.lock().unwrap(), [("autoquit", Some("apps".into())), ("downloadany", Some("new".into()))]);
        assert!(provider.resolve("supersnippet/nope").is_none());
    }

    #[test]
    fn each_has_an_icon() {
        for app in INBUILT {
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../public/inbuilt");
            let found = ["svg", "png"].iter().any(|ext| dir.join(format!("{}.{ext}", app.id)).is_file());
            assert!(found, "no icon for {} in {}", app.id, dir.display());
        }
    }
}
