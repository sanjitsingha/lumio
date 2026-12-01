//! Applications that are part of Lummo. They are found like any other and
//! open inside Spotlight, which stays open for them.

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

/// `public/inbuilt/<id>.svg` is the icon of each.
pub static INBUILT: &[InbuiltApp] = &[InbuiltApp {
    id: FOCUS,
    name: "Focus",
    description: "Focus Timer",
    keywords: &["focus timer", "timer", "pomodoro", "countdown", "focus session", "deep work", "concentrate", "study timer"],
}];

/// Opens an app of [`INBUILT`].
pub type Open = Arc<dyn Fn(&'static str) + Send + Sync>;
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
        let app = find(local_id).ok_or_else(|| AppError::NotFound("This application is no longer part of Lummo.".into()))?;
        (self.open)(app.id);
        Ok(ExecutedItem { kind: ResultKind::App, title: app.name.into(), subtitle: app.description.into() })
    }

    fn resolve(&self, local_id: &str) -> Option<SearchResult> {
        find(local_id).map(|app| self.to_result(app, app.id, 0.0))
    }

    fn opens_inside(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::fuzzy::Query;
    use std::sync::Mutex;

    fn provider(status: Option<&'static str>) -> (InbuiltProvider, Arc<Mutex<Vec<&'static str>>>) {
        let opened: Arc<Mutex<Vec<&'static str>>> = Arc::default();
        let record = opened.clone();
        let open: Open = Arc::new(move |id| record.lock().unwrap().push(id));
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
        for raw in ["chrome", "files", "time in dubai", "x"] {
            assert!(found(raw).is_empty(), "{raw}");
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
        assert_eq!(*opened.lock().unwrap(), [FOCUS]);
    }

    #[test]
    fn each_has_an_icon() {
        for app in INBUILT {
            let icon = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../public/inbuilt/{}.svg", app.id));
            assert!(icon.is_file(), "{}", icon.display());
        }
    }
}
