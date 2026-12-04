//! The names downloads are saved under, made from the video's title.

use std::path::Path;

/// Long enough for any title one would read, short enough for Windows' 260-character paths.
const MAX_CHARS: usize = 120;
/// Names Windows keeps for devices, which cannot be a file's name.
const RESERVED: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9", "LPT1", "LPT2",
    "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// A file name (without its extension) from a title, which is safe on
/// Windows and Linux: "AC/DC: Live | 1991" is "AC-DC - Live - 1991".
pub fn file_stem(title: &str) -> String {
    let mut out = String::with_capacity(title.len());
    for c in title.chars() {
        match c {
            ':' => out.push_str(" -"),
            '/' | '\\' => out.push('-'),
            '|' => out.push_str(" - "),
            '"' => out.push('\''),
            '<' | '>' | '?' | '*' => {}
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    let words: Vec<&str> = out.split_whitespace().collect();
    let mut stem: String = words.join(" ").chars().take(MAX_CHARS).collect();
    // Windows drops dots and spaces at the end; a dot in front hides a file on Linux
    stem = stem.trim_end_matches(['.', ' ']).trim_start_matches(['.', ' ']).to_string();
    // "- -" left where a part was taken out
    while stem.contains("- -") {
        stem = stem.replace("- -", "-");
    }
    if stem.is_empty() {
        return "video".into();
    }
    let device = stem.split('.').next().unwrap_or("").trim_end();
    if RESERVED.iter().any(|r| r.eq_ignore_ascii_case(device)) {
        stem.insert(0, '_');
    }
    stem
}

/// `stem`, or "stem (2)", "stem (3)" and so on: the first whose file is not
/// there and not `taken` by a download that is still going.
pub fn free_stem(dir: &Path, stem: &str, ext: &str, taken: impl Fn(&Path) -> bool) -> String {
    let free = |candidate: &str| {
        let path = dir.join(format!("{candidate}.{ext}"));
        !path.exists() && !taken(&path)
    };
    if free(stem) {
        return stem.to_string();
    }
    (2..)
        .map(|n| format!("{stem} ({n})"))
        .find(|candidate| free(candidate))
        .unwrap_or_else(|| stem.to_string())
}

/// yt-dlp reads `%` in a file name as the start of a field.
pub fn output_template(stem: &str) -> String {
    format!("{}.%(ext)s", stem.replace('%', "%%"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_titles_into_safe_names() {
        assert_eq!(file_stem("AC/DC: Live | 1991"), "AC-DC - Live - 1991");
        assert_eq!(file_stem("  What?  Is \"this\" <really> *it*... "), "What Is 'this' really it");
        assert_eq!(file_stem("Line\nbreak\ttab"), "Line break tab");
        assert_eq!(file_stem(".hidden"), "hidden");
        assert_eq!(file_stem("???"), "video");
        assert_eq!(file_stem("con"), "_con");
        assert_eq!(file_stem("NUL.txt"), "_NUL.txt");
        assert_eq!(file_stem("Console"), "Console");
        assert_eq!(file_stem("日本語のタイトル"), "日本語のタイトル");
        assert_eq!(file_stem(&"a".repeat(300)).chars().count(), MAX_CHARS);
    }

    #[test]
    fn finds_a_name_not_in_use() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Song.mp3"), b"").unwrap();
        std::fs::write(dir.path().join("Song (2).mp3"), b"").unwrap();
        assert_eq!(free_stem(dir.path(), "Song", "mp3", |_| false), "Song (3)");
        assert_eq!(free_stem(dir.path(), "Song", "mp4", |_| false), "Song");
        let running = dir.path().join("Song.mp4");
        assert_eq!(free_stem(dir.path(), "Song", "mp4", |p| p == running), "Song (2)");
    }

    #[test]
    fn keeps_percent_signs_from_yt_dlp() {
        assert_eq!(output_template("100% Pure (1080p)"), "100%% Pure (1080p).%(ext)s");
    }
}
