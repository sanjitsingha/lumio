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
    pub name: &'static str,
    pub description: &'static str,
    pub keywords: &'static [&'static str],
}

pub const FOCUS: &str = "focus";
pub const DOWNLOAD_ANY: &str = "downloadany";
pub const SUPER_SNIPPET: &str = "supersnippet";

/// `public/inbuilt/<id>.svg` (or `.png`, which `ResultIcon.jsx` is told of) is the icon of each.
pub static INBUILT: &[InbuiltApp] = &[
    InbuiltApp {
        id: FOCUS,
        name: "Focus",
        description: "Focus Timer",
        keywords: &["focus timer", "timer", "pomodoro", "countdown", "focus session", "deep work", "concentrate", "study timer"],
    },
    InbuiltApp {
        id: DOWNLOAD_ANY,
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
        name: "Super Snippet",
        description: "Text Expander",
        keywords: &["snippets", "text expander", "text replacement", "templates", "canned responses", "autotext"],
    },
];

/// Opens an app of [`INBUILT`]; Download Any with the video a pasted link names.
pub type Open = Arc<dyn Fn(&'static str, Option<&str>) + Send + Sync>;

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
    INBUILT.iter().find(|app| app.id == local_id)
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
        for app in INBUILT {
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
    }

    fn execute(&self, local_id: &str, _mode: ExecuteMode) -> AppResult<ExecutedItem> {
        if let Some(video) = video(local_id) {
            (self.open)(DOWNLOAD_ANY, Some(video));
            let result = self.video_result(video, 0.0);
            return Ok(ExecutedItem { kind: result.kind, title: result.title, subtitle: result.subtitle });
        }
        let app = find(local_id).ok_or_else(|| AppError::NotFound("This application is no longer part of Lummo.".into()))?;
        (self.open)(app.id, None);
        Ok(ExecutedItem { kind: ResultKind::App, title: app.name.into(), subtitle: app.description.into() })
    }

    fn resolve(&self, local_id: &str) -> Option<SearchResult> {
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
        let open: Open = Arc::new(move |id, video| record.lock().unwrap().push((id, video.map(str::to_string))));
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
    fn focus_is_found_like_an_application() {
        for raw in ["focus", "Foc", "fcous", "timer", "pomodoro", "focus timer", "countdown"] {
            let found = found(raw);
            assert_eq!(found.len(), 1, "{raw}");
            assert_eq!((found[0].id.as_str(), found[0].kind, found[0].subtitle.as_str()), ("lummo:focus", ResultKind::App, "Focus Timer"));
        }
        for raw in ["chrome", "files", "time in dubai", "z"] {
            assert!(found(raw).is_empty(), "{raw}");
        }
    }

    #[test]
    fn download_any_is_found_by_what_it_does() {
        for raw in ["download any", "Download", "youtube", "YouTube downloader", "mp3", "thumbnail", "video downloader"] {
            let found = found(raw);
            assert_eq!(found.len(), 1, "{raw}");
            assert_eq!((found[0].id.as_str(), found[0].subtitle.as_str()), ("lummo:downloadany", "YouTube Downloader"));
        }
    }

    #[test]
    fn super_snippet_is_found_by_what_it_does() {
        for raw in ["super snippet", "Snippet", "snippets", "text expander", "templates", "canned responses"] {
            let found = found(raw);
            assert_eq!(found.len(), 1, "{raw}");
            assert_eq!((found[0].id.as_str(), found[0].subtitle.as_str()), ("lummo:supersnippet", "Text Expander"));
        }
    }

    #[test]
    fn it_opens_and_says_how_it_is() {
        let (provider, opened) = provider(Some("18 min left"));
        assert_eq!(provider.resolve(FOCUS).unwrap().subtitle, "18 min left");
        assert!(provider.resolve("nope").is_none());
        let item = provider.execute(FOCUS, ExecuteMode::Open).unwrap();
        assert_eq!((item.title.as_str(), item.kind), ("Focus", ResultKind::App));
        assert!(provider.execute("nope", ExecuteMode::Open).is_err());
        assert_eq!(*opened.lock().unwrap(), [(FOCUS, None)]);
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
    fn each_has_an_icon() {
        for app in INBUILT {
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../public/inbuilt");
            let found = ["svg", "png"].iter().any(|ext| dir.join(format!("{}.{ext}", app.id)).is_file());
            assert!(found, "no icon for {} in {}", app.id, dir.display());
        }
    }
}
