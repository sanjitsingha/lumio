//! Auto Quit is not on Windows yet: the Auto Quit page says so.

pub const SUPPORTED: bool = false;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct OpenWindow {
    pub app_id: String,
    pub focused: bool,
}

pub fn windows() -> Option<Vec<OpenWindow>> {
    None
}

pub fn idle_ms() -> Option<u64> {
    None
}

pub fn local_minutes() -> Option<i64> {
    None
}

pub fn quit(_app_id: &str, _windows: &[OpenWindow], _desktop_file: Option<&str>) -> Result<(), String> {
    Err("Auto Quit is not available on Windows yet".into())
}
