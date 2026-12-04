//! What Download Any knows of YouTube: which links it takes, and what it
//! offers for a video, made from what yt-dlp says of it (`yt-dlp -J`).
//!
//! Above 360p YouTube keeps a video's picture and its sound apart, so each
//! size is one picture format and the best sound, which FFmpeg puts together
//! in an MP4. H.264 is chosen where YouTube has it, as every player plays it;
//! above 1080p there is only VP9 or AV1.

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};

const NOT_YOUTUBE: &str = "Only YouTube links for now.";
const NOT_A_VIDEO: &str = "That link does not lead to a YouTube video.";
/// Hosts whose links name a video by `?v=` or by a path such as `/shorts/<id>`.
const HOSTS: &[&str] =
    &["youtube.com", "www.youtube.com", "m.youtube.com", "music.youtube.com", "youtube-nocookie.com", "www.youtube-nocookie.com"];
/// What an MP3 made at yt-dlp's best quality (LAME V0) comes to, in kbit/s.
const MP3_KBPS: f64 = 245.0;

/// The video a link names, by its 11-character id; a bare id is taken too.
pub fn video_id(input: &str) -> Result<String, String> {
    let text = input.trim();
    if text.is_empty() {
        return Err("Paste a link to a YouTube video.".into());
    }
    if is_id(text) {
        return Ok(text.to_string());
    }
    let full = if text.contains("://") { text.to_string() } else { format!("https://{text}") };
    let url = tauri::Url::parse(&full).map_err(|_| NOT_YOUTUBE.to_string())?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(NOT_YOUTUBE.into());
    }
    let host = url.host_str().unwrap_or("").to_ascii_lowercase();
    let segments: Vec<&str> = url.path_segments().map(|s| s.filter(|p| !p.is_empty()).collect()).unwrap_or_default();
    let id = if host == "youtu.be" || host == "www.youtu.be" {
        segments.first().map(|s| s.to_string())
    } else if HOSTS.contains(&host.as_str()) {
        match segments.as_slice() {
            [] | ["watch"] => url.query_pairs().find(|(k, _)| k == "v").map(|(_, v)| v.into_owned()),
            ["shorts" | "live" | "embed" | "v" | "e", id, ..] => Some(id.to_string()),
            _ => None,
        }
    } else {
        return Err(NOT_YOUTUBE.into());
    };
    match id {
        Some(id) if is_id(&id) => Ok(id),
        _ if url.query_pairs().any(|(k, _)| k == "list") => Err("That is a playlist. Paste a link to one of its videos.".into()),
        _ => Err(NOT_A_VIDEO.into()),
    }
}

/// The video a link names, for a link only: what Spotlight offers to open in
/// Download Any. A bare id is not taken, being a word like any other there,
/// nor is text with a space in it.
pub fn linked_video(text: &str) -> Option<String> {
    let text = text.trim();
    if is_id(text) || text.contains(char::is_whitespace) {
        return None;
    }
    video_id(text).ok()
}

pub fn is_id(text: &str) -> bool {
    text.len() == 11 && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// The plain link yt-dlp is given: no playlist, no time, nothing else.
pub fn watch_url(id: &str) -> String {
    format!("https://www.youtube.com/watch?v={id}")
}

/// Pictures YouTube keeps of every video, largest first; not every video has the first two.
pub const THUMBNAILS: &[(&str, u32, u32)] =
    &[("maxresdefault", 1280, 720), ("hq720", 1280, 720), ("sddefault", 640, 480), ("hqdefault", 480, 360)];

pub fn thumbnail_url(id: &str, name: &str) -> String {
    format!("https://i.ytimg.com/vi/{id}/{name}.jpg")
}

/// The small picture shown while a video is chosen (320×180, which every video has).
pub fn preview_url(id: &str) -> String {
    thumbnail_url(id, "mqdefault")
}

// ---- what yt-dlp says --------------------------------------------------------

/// The part of `yt-dlp -J` read here. Every field is optional, and one of an
/// unexpected type is taken as missing, so a change in yt-dlp cannot break the
/// whole answer.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Info {
    #[serde(rename = "_type", deserialize_with = "text")]
    kind: Option<String>,
    #[serde(deserialize_with = "text")]
    id: Option<String>,
    #[serde(deserialize_with = "text")]
    title: Option<String>,
    #[serde(deserialize_with = "text")]
    channel: Option<String>,
    #[serde(deserialize_with = "text")]
    uploader: Option<String>,
    #[serde(deserialize_with = "number")]
    duration: Option<f64>,
    #[serde(deserialize_with = "text")]
    live_status: Option<String>,
    formats: Vec<Format>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Format {
    format_id: String,
    #[serde(deserialize_with = "text")]
    format_note: Option<String>,
    #[serde(deserialize_with = "text")]
    ext: Option<String>,
    #[serde(deserialize_with = "text")]
    protocol: Option<String>,
    #[serde(deserialize_with = "text")]
    vcodec: Option<String>,
    #[serde(deserialize_with = "text")]
    acodec: Option<String>,
    #[serde(deserialize_with = "number")]
    width: Option<f64>,
    #[serde(deserialize_with = "number")]
    height: Option<f64>,
    #[serde(deserialize_with = "number")]
    fps: Option<f64>,
    #[serde(deserialize_with = "number")]
    tbr: Option<f64>,
    #[serde(deserialize_with = "number")]
    abr: Option<f64>,
    #[serde(deserialize_with = "number")]
    filesize: Option<f64>,
    #[serde(deserialize_with = "number")]
    filesize_approx: Option<f64>,
    #[serde(deserialize_with = "text")]
    dynamic_range: Option<String>,
    #[serde(deserialize_with = "number")]
    language_preference: Option<f64>,
    /// `true`, `false` or, from some sites, `"maybe"`.
    has_drm: serde_json::Value,
}

fn text<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    Ok(serde_json::Value::deserialize(d)?.as_str().map(str::to_string))
}

fn number<'de, D: Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
    Ok(serde_json::Value::deserialize(d)?.as_f64().filter(|n| n.is_finite()))
}

pub fn parse_info(json: &[u8]) -> Result<Info, String> {
    let info: Info = serde_json::from_slice(json).map_err(|e| format!("yt-dlp's answer could not be read: {e}"))?;
    if matches!(info.kind.as_deref(), Some("playlist" | "multi_video")) {
        return Err("That is a playlist. Paste a link to one of its videos.".into());
    }
    if matches!(info.live_status.as_deref(), Some("is_live" | "is_upcoming")) {
        return Err("This is a live stream. It can be downloaded once it is over.".into());
    }
    Ok(info)
}

// ---- what is offered ---------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Video,
    Audio,
    Thumbnail,
}

/// How a choice is made.
#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    /// yt-dlp downloads these formats (picture, then sound) and FFmpeg puts them in an MP4.
    Mp4 { formats: Vec<(String, Option<u64>)> },
    /// yt-dlp downloads the sound and FFmpeg makes an MP3 of it.
    Mp3 { format: String },
    /// A picture downloaded as it is.
    Jpg { url: String },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    pub id: String,
    pub kind: Kind,
    /// What it is chosen by: "1080p60", "MP3", "1280×720".
    pub label: String,
    /// "MP4 · H.264", "Best quality", "JPG".
    pub detail: String,
    /// About how large the file will be, in bytes.
    pub size: Option<u64>,
    /// "mp4", "mp3", "jpg".
    pub ext: &'static str,
    #[serde(skip)]
    pub source: Source,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Video {
    pub id: String,
    pub title: String,
    pub channel: Option<String>,
    /// In seconds.
    pub duration: Option<u64>,
    /// A small picture of it, as a `data:` URL.
    pub preview: Option<String>,
    pub choices: Vec<Choice>,
}

impl Video {
    pub fn choice(&self, id: &str) -> Option<&Choice> {
        self.choices.iter().find(|c| c.id == id)
    }
}

/// What is offered for a video: each size it has, its sound as an MP3, and
/// `thumbnail`, the largest picture of it there is (`(url, width, height)`).
pub fn video(info: Info, fallback_id: &str, thumbnail: Option<(String, u32, u32)>, preview: Option<String>) -> Video {
    let duration = info.duration.filter(|d| *d > 0.0);
    let usable: Vec<&Format> = info.formats.iter().filter(|f| usable(f)).collect();
    let sounds: Vec<&Format> = usable.iter().copied().filter(|f| is_audio_only(f)).collect();
    let mut choices = Vec::new();

    let for_mp4 = best_audio(&sounds, true);
    let mut sizes: BTreeMap<(u32, u32), &Format> = BTreeMap::new();
    for f in usable.iter().copied().filter(|f| has(&f.vcodec) && (has(&f.acodec) || for_mp4.is_some())) {
        let Some(quality) = quality(f) else { continue };
        let better = match sizes.get(&quality) {
            Some(kept) => video_rank(f) > video_rank(kept),
            None => true,
        };
        if better {
            sizes.insert(quality, f);
        }
    }
    for (&(lines, fps), f) in sizes.iter().rev() {
        let mut formats = vec![(f.format_id.clone(), size_of(f, duration))];
        if !has(&f.acodec) {
            if let Some(sound) = for_mp4 {
                formats.push((sound.format_id.clone(), size_of(sound, duration)));
            }
        }
        let size = formats.iter().map(|(_, size)| *size).sum::<Option<u64>>();
        let label = if fps > 0 { format!("{lines}p{fps}") } else { format!("{lines}p") };
        let mut detail = vec!["MP4".to_string(), codec_name(f.vcodec.as_deref().unwrap_or(""))];
        match lines {
            2160 => detail.insert(0, "4K".into()),
            4320 => detail.insert(0, "8K".into()),
            _ => {}
        }
        if !is_sdr(f) {
            detail.push("HDR".into());
        }
        choices.push(Choice {
            id: format!("video-{label}"),
            kind: Kind::Video,
            label,
            detail: detail.join(" · "),
            size,
            ext: "mp4",
            source: Source::Mp4 { formats },
        });
    }

    if let Some(sound) = best_audio(&sounds, false) {
        choices.push(Choice {
            id: "audio-mp3".into(),
            kind: Kind::Audio,
            label: "MP3".into(),
            detail: "Best quality".into(),
            size: duration.map(|d| (d * MP3_KBPS * 125.0) as u64),
            ext: "mp3",
            source: Source::Mp3 { format: sound.format_id.clone() },
        });
    }

    if let Some((url, width, height)) = thumbnail {
        choices.push(Choice {
            id: "thumbnail".into(),
            kind: Kind::Thumbnail,
            label: format!("{width}×{height}"),
            detail: "JPG".into(),
            size: None,
            ext: "jpg",
            source: Source::Jpg { url },
        });
    }

    let id = info.id.filter(|id| is_id(id)).unwrap_or_else(|| fallback_id.to_string());
    let title = info.title.map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).unwrap_or_else(|| id.clone());
    Video {
        title,
        channel: info.channel.or(info.uploader).filter(|c| !c.trim().is_empty()),
        duration: duration.map(|d| d.round() as u64),
        preview,
        choices,
        id,
    }
}

fn has(codec: &Option<String>) -> bool {
    codec.as_deref().is_some_and(|c| !c.is_empty() && c != "none")
}

fn is_audio_only(f: &Format) -> bool {
    has(&f.acodec) && !has(&f.vcodec)
}

/// Formats that can be downloaded: not the storyboards, not protected, not
/// YouTube Premium's (which need an account), and with an id that is safe to pass on.
fn usable(f: &Format) -> bool {
    let id_ok = !f.format_id.is_empty()
        && f.format_id.len() <= 32
        && f.format_id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    let drm = matches!(f.has_drm, serde_json::Value::Bool(true) | serde_json::Value::String(_));
    let storyboard = f.protocol.as_deref() == Some("mhtml") || f.ext.as_deref() == Some("mhtml");
    let premium = f.format_note.as_deref().is_some_and(|n| n.to_ascii_lowercase().contains("premium"));
    id_ok && !drm && !storyboard && !premium && (has(&f.vcodec) || has(&f.acodec))
}

/// A video's size as YouTube names it, `(1080, 60)` for "1080p60", the
/// frame rate 0 up to 30: from YouTube's own label, else from the picture's size.
fn quality(f: &Format) -> Option<(u32, u32)> {
    if let Some(note) = f.format_note.as_deref() {
        let digits: String = note.chars().take_while(char::is_ascii_digit).collect();
        if let (Ok(lines), Some(rest)) = (digits.parse::<u32>(), note[digits.len()..].strip_prefix('p')) {
            if lines > 0 {
                let fps: String = rest.chars().take_while(char::is_ascii_digit).collect();
                return Some((lines, fps.parse().unwrap_or(0)));
            }
        }
    }
    let height = f.height.filter(|h| *h > 0.0)?;
    let fps = f.fps.filter(|fps| *fps > 30.5).map_or(0, |fps| fps.round() as u32);
    Some((standard_lines(f.width.filter(|w| *w > 0.0), height), fps))
}

/// The lines YouTube names a picture by: the shorter side, or for a picture
/// wider than 16:9 the height of the 16:9 picture as wide, rounded up to a
/// usual size (1920×800 is "1080p").
fn standard_lines(width: Option<f64>, height: f64) -> u32 {
    const SIZES: [u32; 9] = [144, 240, 360, 480, 720, 1080, 1440, 2160, 4320];
    let (long, short) = match width {
        Some(w) if w >= height => (w, height),
        Some(w) => (height, w),
        None => (height * 16.0 / 9.0, height),
    };
    let lines = short.max(long * 9.0 / 16.0);
    SIZES.into_iter().find(|s| lines <= f64::from(*s) * 1.02).unwrap_or(lines.round() as u32)
}

fn is_sdr(f: &Format) -> bool {
    f.dynamic_range.as_deref().is_none_or(|r| r.eq_ignore_ascii_case("SDR"))
}

/// H.264 first, as it plays everywhere, then VP9, then AV1.
fn codec_rank(codec: &str) -> u8 {
    match codec.split('.').next().unwrap_or("") {
        "avc1" | "avc3" | "h264" => 3,
        "vp09" | "vp9" => 2,
        "av01" => 1,
        _ => 0,
    }
}

fn codec_name(codec: &str) -> String {
    match codec.split('.').next().unwrap_or("") {
        "avc1" | "avc3" | "h264" => "H.264".into(),
        "vp09" | "vp9" => "VP9".into(),
        "av01" => "AV1".into(),
        "hev1" | "hvc1" | "h265" => "H.265".into(),
        other => other.to_ascii_uppercase(),
    }
}

fn direct(f: &Format) -> bool {
    f.protocol.as_deref().is_none_or(|p| p == "https" || p == "http")
}

/// Which of two pictures of the same size is kept: SDR, then H.264, then a
/// plain download over a stream in parts, then picture and sound apart (as
/// the sound kept with a picture is the poorer), then the higher bit rate.
fn video_rank(f: &Format) -> (bool, u8, bool, bool, i64) {
    let rate = f.tbr.unwrap_or(0.0) as i64;
    (is_sdr(f), codec_rank(f.vcodec.as_deref().unwrap_or("")), direct(f), !has(&f.acodec), rate)
}

/// The sound: the video's own language before a dub, the full range before
/// YouTube's compressed ("DRC") copy, AAC where it goes into an MP4, a plain
/// download, then the highest bit rate.
fn best_audio<'a>(sounds: &[&'a Format], for_mp4: bool) -> Option<&'a Format> {
    sounds.iter().copied().max_by_key(|f| {
        let language = f.language_preference.unwrap_or(0.0) as i64;
        let drc = f.format_id.ends_with("-drc") || f.format_note.as_deref().is_some_and(|n| n.contains("DRC"));
        let aac = for_mp4 && f.acodec.as_deref().is_some_and(|c| c.starts_with("mp4a"));
        let rate = f.abr.or(f.tbr).unwrap_or(0.0) as i64;
        (language, !drc, aac, direct(f), rate)
    })
}

/// The file's size if YouTube says it, else about what its bit rate comes to.
fn size_of(f: &Format, duration: Option<f64>) -> Option<u64> {
    let bytes = f.filesize.or(f.filesize_approx).or_else(|| Some(f.tbr? * 125.0 * duration?))?;
    (bytes > 0.0).then_some(bytes as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn takes_every_kind_of_video_link() {
        let id = "dQw4w9WgXcQ";
        for link in [
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ&list=PL123&index=2&t=42s",
            "  youtube.com/watch?feature=share&v=dQw4w9WgXcQ ",
            "http://m.youtube.com/watch?v=dQw4w9WgXcQ",
            "https://music.youtube.com/watch?v=dQw4w9WgXcQ&si=abc",
            "https://youtu.be/dQw4w9WgXcQ?si=xyz&t=3",
            "youtu.be/dQw4w9WgXcQ",
            "https://www.youtube.com/shorts/dQw4w9WgXcQ",
            "https://www.youtube.com/live/dQw4w9WgXcQ?feature=share",
            "https://www.youtube-nocookie.com/embed/dQw4w9WgXcQ",
            "dQw4w9WgXcQ",
        ] {
            assert_eq!(video_id(link).as_deref(), Ok(id), "{link}");
        }
    }

    #[test]
    fn says_why_a_link_is_not_taken() {
        assert_eq!(video_id("").unwrap_err(), "Paste a link to a YouTube video.");
        assert_eq!(video_id("https://vimeo.com/123456").unwrap_err(), NOT_YOUTUBE);
        assert_eq!(video_id("https://youtube.com.evil.example/watch?v=dQw4w9WgXcQ").unwrap_err(), NOT_YOUTUBE);
        assert_eq!(video_id("file:///C:/video.mp4").unwrap_err(), NOT_YOUTUBE);
        assert!(video_id("https://www.youtube.com/playlist?list=PL123").unwrap_err().contains("playlist"));
        assert_eq!(video_id("https://www.youtube.com/@channel").unwrap_err(), NOT_A_VIDEO);
        assert_eq!(video_id("https://www.youtube.com/watch?v=short").unwrap_err(), NOT_A_VIDEO);
        assert_eq!(watch_url("dQw4w9WgXcQ"), "https://www.youtube.com/watch?v=dQw4w9WgXcQ");
    }

    #[test]
    fn spotlight_takes_links_and_only_links() {
        for link in ["https://www.youtube.com/watch?v=dQw4w9WgXcQ&list=PL1", "youtu.be/dQw4w9WgXcQ", " youtube.com/shorts/dQw4w9WgXcQ "] {
            assert_eq!(linked_video(link).as_deref(), Some("dQw4w9WgXcQ"), "{link}");
        }
        // a bare id is a word like any other in Spotlight, and a link in a sentence is not pasted alone
        for text in ["dQw4w9WgXcQ", "hello_world", "watch youtu.be/dQw4w9WgXcQ", "youtube", "https://www.youtube.com/playlist?list=PL1", ""] {
            assert_eq!(linked_video(text), None, "{text}");
        }
    }

    fn info(formats: serde_json::Value) -> Info {
        let json = json!({ "id": "dQw4w9WgXcQ", "title": " Never Gonna ", "channel": "Rick", "duration": 212.0, "formats": formats });
        parse_info(json.to_string().as_bytes()).unwrap()
    }

    fn fmt(id: &str, note: &str, vcodec: &str, acodec: &str, height: u32, extra: serde_json::Value) -> serde_json::Value {
        let mut f = json!({
            "format_id": id, "format_note": note, "vcodec": vcodec, "acodec": acodec, "protocol": "https",
            "width": height * 16 / 9, "height": height, "tbr": height as f64, "filesize": height as u64 * 10_000,
        });
        if vcodec == "none" {
            f["width"] = json!(null);
            f["height"] = json!(null);
        }
        for (k, v) in extra.as_object().unwrap() {
            f[k] = v.clone();
        }
        f
    }

    /// Much as YouTube answers for a 60 fps video with a 4K HDR copy.
    fn youtube() -> Info {
        info(json!([
            { "format_id": "sb0", "format_note": "storyboard", "vcodec": "none", "acodec": "none", "ext": "mhtml", "protocol": "mhtml" },
            fmt("139", "low", "none", "mp4a.40.5", 0, json!({ "abr": 48.0, "filesize": 1_000_000 })),
            fmt("140", "medium", "none", "mp4a.40.2", 0, json!({ "abr": 129.5, "filesize": 3_400_000 })),
            fmt("140-drc", "medium, DRC", "none", "mp4a.40.2", 0, json!({ "abr": 129.5 })),
            fmt("251", "medium", "none", "opus", 0, json!({ "abr": 140.0, "filesize": 3_600_000 })),
            fmt("251-1", "German", "none", "opus", 0, json!({ "abr": 160.0, "language_preference": -1 })),
            fmt("18", "360p", "avc1.42001E", "mp4a.40.2", 360, json!({ "tbr": 600.0 })),
            fmt("134", "360p", "avc1.4d401e", "none", 360, json!({})),
            fmt("243", "360p", "vp09.00.21.08", "none", 360, json!({ "tbr": 900.0 })),
            fmt("298", "720p60", "avc1.4d4020", "none", 720, json!({ "fps": 60 })),
            fmt("302", "720p60", "vp09.00.40.08", "none", 720, json!({ "fps": 60, "tbr": 5000.0 })),
            fmt("299", "1080p60", "avc1.64002a", "none", 1080, json!({ "fps": 60, "filesize": null, "filesize_approx": 50_000_000 })),
            fmt("399", "1080p60", "av01.0.09M.08", "none", 1080, json!({ "fps": 60 })),
            fmt("315", "2160p60", "vp09.00.51.08", "none", 2160, json!({ "fps": 60 })),
            fmt("701", "2160p60 HDR", "av01.0.13M.10.0.110.09.16.09.0", "none", 2160, json!({ "fps": 60, "dynamic_range": "HDR10", "tbr": 40000.0 })),
            fmt("616", "1080p Premium", "vp09.00.40.08", "none", 1080, json!({ "protocol": "m3u8_native" })),
            fmt("999", "1440p", "vp09.00.50.08", "none", 1440, json!({ "has_drm": true })),
        ]))
    }

    fn sources(video: &Video) -> Vec<(String, String, Source)> {
        video.choices.iter().map(|c| (c.label.clone(), c.detail.clone(), c.source.clone())).collect()
    }

    fn mp4(ids: &[(&str, Option<u64>)]) -> Source {
        Source::Mp4 { formats: ids.iter().map(|(id, size)| (id.to_string(), *size)).collect() }
    }

    #[test]
    fn offers_each_size_once_with_the_best_sound() {
        let video = video(youtube(), "x", Some(("https://i.ytimg.com/vi/dQw4w9WgXcQ/maxresdefault.jpg".into(), 1280, 720)), None);
        assert_eq!((video.title.as_str(), video.channel.as_deref(), video.duration), ("Never Gonna", Some("Rick"), Some(212)));
        let aac = ("140", Some(3_400_000));
        assert_eq!(
            sources(&video),
            vec![
                ("2160p60".into(), "4K · MP4 · VP9".into(), mp4(&[("315", Some(21_600_000)), aac])),
                ("1080p60".into(), "MP4 · H.264".into(), mp4(&[("299", Some(50_000_000)), aac])),
                ("720p60".into(), "MP4 · H.264".into(), mp4(&[("298", Some(7_200_000)), aac])),
                ("360p".into(), "MP4 · H.264".into(), mp4(&[("134", Some(3_600_000)), aac])),
                ("MP3".into(), "Best quality".into(), Source::Mp3 { format: "251".into() }),
                ("1280×720".into(), "JPG".into(), Source::Jpg { url: "https://i.ytimg.com/vi/dQw4w9WgXcQ/maxresdefault.jpg".into() }),
            ]
        );
        let sizes: Vec<Option<u64>> = video.choices.iter().map(|c| c.size).collect();
        assert_eq!(sizes[1], Some(53_400_000), "picture and sound together");
        assert_eq!(sizes[4], Some((212.0 * MP3_KBPS * 125.0) as u64));
        assert_eq!(video.choice("video-1080p60").map(|c| c.ext), Some("mp4"));
    }

    #[test]
    fn hdr_only_when_there_is_nothing_else() {
        let video = video(
            info(json!([
                fmt("140", "medium", "none", "mp4a.40.2", 0, json!({})),
                fmt("701", "2160p60 HDR", "av01.0.13M.10", "none", 2160, json!({ "dynamic_range": "HDR10" })),
            ])),
            "x",
            None,
            None,
        );
        assert_eq!(video.choices[0].detail, "4K · MP4 · AV1 · HDR");
    }

    #[test]
    fn without_any_sound_apart_only_whole_formats_are_offered() {
        let video = video(
            info(json!([
                fmt("18", "360p", "avc1.42001E", "mp4a.40.2", 360, json!({})),
                fmt("137", "1080p", "avc1.640028", "none", 1080, json!({})),
            ])),
            "x",
            None,
            None,
        );
        assert_eq!(sources(&video), vec![("360p".into(), "MP4 · H.264".into(), mp4(&[("18", Some(3_600_000))]))]);
    }

    #[test]
    fn names_sizes_without_youtubes_label() {
        let f = |w: Option<f64>, h: f64, fps: Option<f64>| {
            quality(&Format { width: w, height: Some(h), fps, ..Format::default() }).unwrap()
        };
        assert_eq!(f(Some(1920.0), 1080.0, Some(30.0)), (1080, 0));
        assert_eq!(f(Some(1920.0), 800.0, Some(24.0)), (1080, 0), "a wide film");
        assert_eq!(f(Some(1080.0), 1920.0, Some(60.0)), (1080, 60), "a Short");
        assert_eq!(f(Some(854.0), 480.0, None), (480, 0));
        assert_eq!(f(Some(426.0), 240.0, None), (240, 0));
        assert_eq!(f(None, 720.0, Some(29.97)), (720, 0));
        assert_eq!(f(Some(7680.0), 4320.0, Some(60.0)), (4320, 60));
    }

    #[test]
    fn stops_at_playlists_and_live_streams() {
        assert!(parse_info(br#"{"_type":"playlist","entries":[]}"#).unwrap_err().contains("playlist"));
        assert!(parse_info(br#"{"id":"x","live_status":"is_live"}"#).unwrap_err().contains("live stream"));
        assert!(parse_info(b"not json").is_err());
        // a field of an unexpected type is only missing
        let info = parse_info(br#"{"id":"dQw4w9WgXcQ","title":5,"duration":"long","formats":[]}"#).unwrap();
        let video = video(info, "x", None, None);
        assert_eq!((video.title.as_str(), video.duration, video.choices.len()), ("dQw4w9WgXcQ", None, 0));
    }

    #[test]
    fn passes_on_only_safe_format_ids() {
        let video = video(
            info(json!([
                fmt("140", "medium", "none", "mp4a.40.2", 0, json!({})),
                fmt("137 --exec rm", "1080p", "avc1", "none", 1080, json!({})),
            ])),
            "x",
            None,
            None,
        );
        assert_eq!(video.choices.iter().map(|c| c.label.as_str()).collect::<Vec<_>>(), vec!["MP3"]);
    }
}
