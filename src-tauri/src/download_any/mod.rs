//! Download Any, an app that is part of Lummo: found like an application
//! (`search/inbuilt.rs`) and used on its page in the Lummo window
//! (`DownloadAnyPane.jsx`). For now it downloads from YouTube: a video at any
//! size it has, its sound as an MP3, or its thumbnail, into the Downloads
//! folder or one the user chose (the download location). yt-dlp does the
//! downloading, with FFmpeg and QuickJS (`tools.rs`), which are downloaded
//! once when the user sets Download Any up.
//!
//! Downloads go on while the page is closed. Each works in a folder of its
//! own, and yt-dlp moves the file into the download location only once it is
//! complete, so a download stopped half way leaves nothing behind there.

mod names;
mod process;
mod tools;
mod youtube;

use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Mutex, MutexGuard, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::Engine;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use crate::app_state::{self, AppState};
use crate::events;
use crate::platform;
use crate::storage::json_store;
use crate::window_manager;

pub use youtube::Video;
use youtube::{Kind, Source};

/// Download Any's page in the Lummo window.
pub const PANE: &str = "downloadany";
const LOOK_UP_TIMEOUT: Duration = Duration::from_secs(120);
/// yt-dlp is brought up to date at most this often, before a look-up.
const UPDATE_EVERY_SECS: u64 = 24 * 3600;
const PICTURE_TIMEOUT: Duration = Duration::from_secs(30);
/// Progress is told to the page at most this often.
const TELL_EVERY: Duration = Duration::from_millis(200);
const KEEP_VIDEOS: usize = 20;
const KEEP_JOBS: usize = 50;
/// The progress line yt-dlp prints, read by [`Tracker`]; a missing value is "NA".
const PROGRESS: &str = "download:[lummo] %(info.format_id)s %(progress.downloaded_bytes)s %(progress.total_bytes)s \
                        %(progress.total_bytes_estimate)s %(progress.speed)s %(progress.eta)s";

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Setup {
    Idle,
    /// Downloading the `step`th of `steps` tools.
    Running { tool: &'static str, step: usize, steps: usize, done: u64, total: Option<u64> },
    Failed { message: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum JobState {
    Running,
    Done,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    id: u64,
    video_id: String,
    title: String,
    kind: Kind,
    /// "1080p60", "MP3", "1280×720".
    label: String,
    file_name: String,
    /// The name of the folder it is saved in: "Downloads".
    folder: String,
    state: JobState,
    /// What it is doing: "Downloading", "Merging", "Converting to MP3".
    stage: String,
    /// From 0 to 1, while that is known.
    progress: Option<f64>,
    /// Bytes a second.
    speed: Option<f64>,
    /// Seconds left.
    eta: Option<u64>,
    error: Option<String>,
    #[serde(skip)]
    path: PathBuf,
    #[serde(skip)]
    pid: Option<u32>,
    #[serde(skip)]
    cancelled: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MissingTool {
    name: &'static str,
    megabytes: u32,
}

/// All the page shows, sent whole whenever it changes.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadAnyState {
    /// Every tool is there.
    ready: bool,
    missing: Vec<MissingTool>,
    setup: Setup,
    /// The newest first.
    jobs: Vec<Job>,
    /// Where downloads are saved: the download location.
    folder: String,
    /// Its name: "Downloads".
    folder_name: String,
}

/// What Download Any keeps between runs of Lummo, in its own folder.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Saved {
    /// The download location the user chose; none: the Downloads folder.
    folder: Option<PathBuf>,
}

struct Inner {
    setup: Setup,
    /// The download location the user chose; none: the Downloads folder.
    folder: Option<PathBuf>,
    /// A link opened from Spotlight, which the page takes and looks up when it shows.
    link: Option<String>,
    /// The videos looked up last, the newest last: what a download is chosen from.
    videos: Vec<Video>,
    jobs: Vec<Job>,
    next_job: u64,
    told_at: Option<Instant>,
}

struct DownloadAny {
    bin: PathBuf,
    work: PathBuf,
    /// When yt-dlp was last brought up to date, in seconds since 1970.
    updated_file: PathBuf,
    /// [`Saved`].
    saved_file: PathBuf,
    inner: Mutex<Inner>,
    /// Held to write while yt-dlp updates itself, and to read while it is started.
    exe: RwLock<()>,
    /// One look-up at a time.
    looking: Mutex<()>,
}

impl DownloadAny {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn job(&self, id: u64, change: impl FnOnce(&mut Job)) {
        if let Some(job) = self.lock().jobs.iter_mut().find(|j| j.id == id) {
            change(job);
        }
    }
}

pub fn start(app: &AppHandle) {
    let root = app.state::<AppState>().paths.data_dir.join("download-any");
    let work = root.join("work");
    // left by downloads Lummo was closed during
    let _ = std::fs::remove_dir_all(&work);
    let saved_file = root.join("settings.json");
    let saved: Saved = std::fs::read(&saved_file).ok().and_then(|data| serde_json::from_slice(&data).ok()).unwrap_or_default();
    let inner = Inner {
        setup: Setup::Idle,
        folder: saved.folder,
        link: None,
        videos: Vec::new(),
        jobs: Vec::new(),
        next_job: 1,
        told_at: None,
    };
    app.manage(DownloadAny {
        bin: root.join("bin"),
        work,
        updated_file: root.join("updated"),
        saved_file,
        inner: Mutex::new(inner),
        exe: RwLock::new(()),
        looking: Mutex::new(()),
    });
}

/// Stops the downloads that are going, as Lummo quits.
pub fn shutdown(app: &AppHandle) {
    let Some(dl) = app.try_state::<DownloadAny>() else { return };
    let pids: Vec<u32> = dl.lock().jobs.iter().filter(|j| j.state == JobState::Running).filter_map(|j| j.pid).collect();
    for pid in pids {
        process::stop_tree(pid);
    }
}

/// Opens Download Any's page in the Lummo window. With a video (from a link
/// pasted in Spotlight), the page looks it up: it takes the link when it
/// shows, and is told of it when it is showing already.
pub fn open(app: &AppHandle, video: Option<&str>) {
    let link = video.filter(|id| youtube::is_id(id)).map(youtube::watch_url);
    let told = link.is_some();
    if let (Some(link), Some(dl)) = (link, app.try_state::<DownloadAny>()) {
        dl.lock().link = Some(link);
    }
    window_manager::open_settings(app, Some(PANE));
    if told {
        let _ = app.emit(events::DOWNLOAD_ANY_LINK, ());
    }
}

/// The link opened from Spotlight that the page has not looked up yet; once.
pub fn take_link(app: &AppHandle) -> Option<String> {
    app.state::<DownloadAny>().lock().link.take()
}

/// The video a link pasted in Spotlight names, for Spotlight to offer to open
/// it here; a link only, not a bare id.
pub fn linked_video(text: &str) -> Option<String> {
    youtube::linked_video(text)
}

/// Whether `id` can be a video's id (one Spotlight issued for a link).
pub fn is_video_id(id: &str) -> bool {
    youtube::is_id(id)
}

/// What Spotlight says below Download Any's name while it downloads.
pub fn status(app: &AppHandle) -> Option<String> {
    let dl = app.try_state::<DownloadAny>()?;
    let inner = dl.lock();
    let running: Vec<&Job> = inner.jobs.iter().filter(|j| j.state == JobState::Running).collect();
    match running.as_slice() {
        [] => None,
        [job] => Some(match job.progress {
            Some(p) => format!("Downloading · {}%", (p * 100.0).floor() as u32),
            None => job.stage.clone(),
        }),
        jobs => Some(format!("Downloading {} files", jobs.len())),
    }
}

/// The Downloads folder, where downloads are saved until the user chooses another.
fn downloads_folder(app: &AppHandle) -> PathBuf {
    app.path().download_dir().ok().or_else(app_state::dirs_home).unwrap_or_default()
}

/// Where downloads are saved: the download location.
fn folder(app: &AppHandle) -> PathBuf {
    let chosen = app.state::<DownloadAny>().lock().folder.clone();
    chosen.unwrap_or_else(|| downloads_folder(app))
}

/// "Downloads"; a drive's root by its whole path, "D:\".
fn folder_name(folder: &Path) -> String {
    match folder.file_name() {
        Some(name) => name.to_string_lossy().into_owned(),
        None => folder.display().to_string(),
    }
}

pub fn state(app: &AppHandle) -> DownloadAnyState {
    let dl = app.state::<DownloadAny>();
    let missing = tools::find(&dl.bin).missing();
    let folder = folder(app);
    let inner = dl.lock();
    DownloadAnyState {
        ready: missing.is_empty(),
        missing: missing.iter().map(|t| MissingTool { name: t.name(), megabytes: t.megabytes() }).collect(),
        setup: inner.setup.clone(),
        jobs: inner.jobs.iter().rev().cloned().collect(),
        folder_name: folder_name(&folder),
        folder: folder.display().to_string(),
    }
}

/// Asks for the download location, in the system's folder picker over the
/// Lummo window, and keeps the answer. The Downloads folder chosen again is
/// no choice: downloads go on going there if it moves.
pub fn choose_folder(app: &AppHandle) -> Result<DownloadAnyState, String> {
    let picked = platform::file_dialog::ask(app, window_manager::SETTINGS, "Download Location", &folder(app))?;
    let Some(chosen) = picked else { return Ok(state(app)) };
    let chosen = (chosen != downloads_folder(app)).then_some(chosen);
    let dl = app.state::<DownloadAny>();
    json_store::write_json_atomic(&dl.saved_file, &Saved { folder: chosen.clone() })
        .map_err(|e| format!("The download location could not be saved: {e}"))?;
    log::info!("download any: download location {}", if chosen.is_some() { "chosen" } else { "back to Downloads" });
    dl.lock().folder = chosen;
    tell(app);
    Ok(state(app))
}

fn tell(app: &AppHandle) {
    app.state::<DownloadAny>().lock().told_at = Some(Instant::now());
    if let Err(e) = app.emit(events::DOWNLOAD_ANY_CHANGED, state(app)) {
        log::warn!("could not tell the Download Any page what changed: {e}");
    }
}

/// Tells the page, unless it was told a moment ago (for progress).
fn tell_soon(app: &AppHandle) {
    let recent = app.state::<DownloadAny>().lock().told_at.is_some_and(|at| at.elapsed() < TELL_EVERY);
    if !recent {
        tell(app);
    }
}

// ---- setting up --------------------------------------------------------------

/// Downloads the tools that are missing, on a thread of its own.
pub fn set_up(app: &AppHandle) -> DownloadAnyState {
    let dl = app.state::<DownloadAny>();
    {
        let mut inner = dl.lock();
        if matches!(inner.setup, Setup::Running { .. }) {
            drop(inner);
            return state(app);
        }
        inner.setup = Setup::Running { tool: "", step: 0, steps: 0, done: 0, total: None };
    }
    let handle = app.clone();
    let spawned = std::thread::Builder::new().name("lummo-download-any-setup".into()).spawn(move || install_missing(&handle));
    if let Err(e) = spawned {
        dl.lock().setup = Setup::Failed { message: format!("Setting up could not start: {e}") };
    }
    tell(app);
    state(app)
}

fn install_missing(app: &AppHandle) {
    let dl = app.state::<DownloadAny>();
    let missing = tools::find(&dl.bin).missing();
    let steps = missing.len();
    let mut failed = None;
    for (i, tool) in missing.into_iter().enumerate() {
        log::info!("download any: downloading {}", tool.name());
        let mut progress = |done: u64, total: Option<u64>| {
            dl.lock().setup = Setup::Running { tool: tool.name(), step: i + 1, steps, done, total };
            tell_soon(app);
        };
        if let Err(e) = tools::install(&dl.bin, tool, &mut progress) {
            log::warn!("download any: {} could not be set up: {e}", tool.name());
            failed = Some(format!("{} could not be downloaded: {e}", tool.name()));
            break;
        }
        if tool == tools::Tool::YtDlp {
            // a fresh copy needs no update today
            let _ = std::fs::write(&dl.updated_file, unix_now().to_string());
        }
    }
    if failed.is_none() {
        log::info!("download any: set up");
    }
    dl.lock().setup = failed.map_or(Setup::Idle, |message| Setup::Failed { message });
    tell(app);
}

fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Brings yt-dlp up to date once a day, while nothing downloads.
fn keep_up_to_date(dl: &DownloadAny, tools: &tools::Tools) {
    let now = unix_now();
    let last = std::fs::read_to_string(&dl.updated_file).ok().and_then(|s| s.trim().parse::<u64>().ok()).unwrap_or(0);
    if last <= now && now - last < UPDATE_EVERY_SECS {
        return;
    }
    if dl.lock().jobs.iter().any(|j| j.state == JobState::Running) {
        return;
    }
    let _updating = dl.exe.write().unwrap_or_else(|e| e.into_inner());
    match tools::update_yt_dlp(tools) {
        Ok(said) => log::info!("download any: {said}"),
        Err(e) => log::warn!("download any: yt-dlp could not be updated: {e}"),
    }
    let _ = std::fs::write(&dl.updated_file, now.to_string());
}

// ---- looking a video up ------------------------------------------------------

/// What can be downloaded of the video a link names. Takes a few seconds: run it off the main thread.
pub fn look_up(app: &AppHandle, link: &str) -> Result<Video, String> {
    let id = youtube::video_id(link)?;
    let dl = app.state::<DownloadAny>();
    let tools = tools::find(&dl.bin).ready().ok_or("Set up Download Any first.")?;
    let _one = dl.looking.lock().unwrap_or_else(|e| e.into_inner());
    keep_up_to_date(&dl, &tools);

    let mut cmd = process::command(&tools.yt_dlp);
    cmd.args(tools.args()).args(["--no-playlist", "--no-warnings", "-J"]).arg(youtube::watch_url(&id));
    let output = {
        let _starting = dl.exe.read().unwrap_or_else(|e| e.into_inner());
        process::output(cmd, LOOK_UP_TIMEOUT)
    }
    .map_err(|e| {
        if e.contains("too long") {
            "YouTube took too long to answer. Try again.".to_string()
        } else {
            format!("yt-dlp could not be run: {e}")
        }
    })?;
    if !output.status.success() {
        return Err(friendly_error(&String::from_utf8_lossy(&output.stderr)));
    }
    let info = youtube::parse_info(&output.stdout)?;
    let (thumbnail, preview) = pictures(&id);
    let video = youtube::video(info, &id, thumbnail, preview);
    if video.choices.is_empty() {
        return Err("YouTube offers nothing to download for this video.".into());
    }
    let mut inner = dl.lock();
    inner.videos.retain(|v| v.id != video.id);
    inner.videos.push(video.clone());
    let extra = inner.videos.len().saturating_sub(KEEP_VIDEOS);
    inner.videos.drain(..extra);
    Ok(video)
}

/// The largest thumbnail the video has, and a small picture of it as a `data:` URL.
fn pictures(id: &str) -> (Option<(String, u32, u32)>, Option<String>) {
    tauri::async_runtime::block_on(async {
        let Ok(client) = http_client() else { return (None, None) };
        let mut largest = None;
        for (name, width, height) in youtube::THUMBNAILS {
            let url = youtube::thumbnail_url(id, name);
            if client.head(&url).send().await.is_ok_and(|r| r.status().is_success()) {
                largest = Some((url, *width, *height));
                break;
            }
        }
        let preview = match client.get(youtube::preview_url(id)).send().await {
            Ok(r) if r.status().is_success() => r
                .bytes()
                .await
                .ok()
                .map(|b| format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(&b))),
            _ => None,
        };
        (largest, preview)
    })
}

fn http_client() -> reqwest::Result<reqwest::Client> {
    reqwest::Client::builder().user_agent(concat!("Lummo/", env!("CARGO_PKG_VERSION"))).timeout(PICTURE_TIMEOUT).build()
}

/// What yt-dlp's error comes to, in a sentence for the page.
fn friendly_error(stderr: &str) -> String {
    let lines = || stderr.lines().rev().map(str::trim);
    let line = lines().find(|l| l.starts_with("ERROR:")).or_else(|| lines().find(|l| !l.is_empty())).unwrap_or("");
    let mut message = line.trim_start_matches("ERROR:").trim();
    // "[youtube] dQw4w9WgXcQ: Video unavailable" is "Video unavailable"
    if message.starts_with('[') {
        if let Some(end) = message.find("] ") {
            message = &message[end + 2..];
            if let Some((id, rest)) = message.split_once(": ") {
                if !id.contains(' ') {
                    message = rest;
                }
            }
        }
    }
    let lower = message.to_ascii_lowercase();
    let said = if lower.contains("confirm your age") || lower.contains("age-restricted") || lower.contains("age restricted") {
        "YouTube asks to sign in to watch this video, because of its age limit. Download Any cannot sign in yet."
    } else if lower.contains("not a bot") {
        "YouTube wants to check that this is not a bot. Try again later."
    } else if lower.contains("private video") {
        "This video is private."
    } else if lower.contains("requested format is not available") {
        "YouTube no longer offers this quality. Look the video up again."
    } else if lower.contains("ffmpeg") && (lower.contains("not found") || lower.contains("not installed")) {
        "FFmpeg is missing. Set up Download Any again."
    } else if lower.contains("429") || lower.contains("too many requests") {
        "YouTube is limiting downloads from this computer for now. Try again later."
    } else if lower.contains("getaddrinfo") || lower.contains("timed out") || lower.contains("unable to download webpage") {
        "YouTube could not be reached. Check the internet connection and try again."
    } else if message.is_empty() {
        "yt-dlp stopped without saying why."
    } else {
        return message.chars().take(300).collect();
    };
    said.into()
}

// ---- downloading -------------------------------------------------------------

/// Starts downloading one of a looked-up video's choices into the download location.
pub fn download(app: &AppHandle, video_id: &str, choice_id: &str) -> Result<DownloadAnyState, String> {
    let dl = app.state::<DownloadAny>();
    let tools = tools::find(&dl.bin).ready().ok_or("Set up Download Any first.")?;
    let folder = folder(app);
    std::fs::create_dir_all(&folder)
        .map_err(|e| format!("The download location, {}, could not be made: {e}", folder.display()))?;
    let (job, source) = {
        let mut guard = dl.lock();
        let inner = &mut *guard;
        let again = || "Look the video up again.".to_string();
        let video = inner.videos.iter().find(|v| v.id == video_id).ok_or_else(again)?;
        let choice = video.choice(choice_id).ok_or_else(again)?.clone();
        let title = video.title.clone();
        let base = names::file_stem(&title);
        let base = match choice.kind {
            Kind::Video => format!("{base} ({})", choice.label),
            Kind::Audio => base,
            Kind::Thumbnail => format!("{base} (thumbnail)"),
        };
        let running: Vec<&Path> =
            inner.jobs.iter().filter(|j| j.state == JobState::Running).map(|j| j.path.as_path()).collect();
        let stem = names::free_stem(&folder, &base, choice.ext, |p| running.contains(&p));
        let file_name = format!("{stem}.{}", choice.ext);
        let job = Job {
            id: inner.next_job,
            video_id: video_id.to_string(),
            title,
            kind: choice.kind,
            label: choice.label.clone(),
            path: folder.join(&file_name),
            file_name,
            folder: folder_name(&folder),
            state: JobState::Running,
            stage: "Starting".into(),
            progress: None,
            speed: None,
            eta: None,
            error: None,
            pid: None,
            cancelled: false,
        };
        inner.next_job += 1;
        inner.jobs.push(job.clone());
        while inner.jobs.len() > KEEP_JOBS {
            let Some(oldest) = inner.jobs.iter().position(|j| j.state != JobState::Running) else { break };
            inner.jobs.remove(oldest);
        }
        (job, choice.source)
    };
    log::info!("download any: download {} started ({:?}, {})", job.id, job.kind, job.label);
    let handle = app.clone();
    let id = job.id;
    let spawned = std::thread::Builder::new()
        .name("lummo-download".into())
        .spawn(move || {
            let result = run(&handle, &job, &tools, &source);
            finish(&handle, id, result);
        })
        .map_err(|e| e.to_string());
    if let Err(e) = spawned {
        finish(app, id, Err(format!("The download could not start: {e}")));
    }
    tell(app);
    Ok(state(app))
}

fn run(app: &AppHandle, job: &Job, tools: &tools::Tools, source: &Source) -> Result<(), String> {
    let dl = app.state::<DownloadAny>();
    match source {
        Source::Jpg { url } => save_picture(url, &job.path),
        Source::Mp4 { .. } | Source::Mp3 { .. } => {
            let work = dl.work.join(job.id.to_string());
            let result = run_yt_dlp(app, job, tools, source, &work);
            let _ = std::fs::remove_dir_all(&work);
            result
        }
    }
}

fn save_picture(url: &str, to: &Path) -> Result<(), String> {
    let bytes = tauri::async_runtime::block_on(async {
        let response = http_client().map_err(|e| e.to_string())?.get(url).send().await.map_err(|e| e.to_string())?;
        if !response.status().is_success() {
            return Err(format!("YouTube answered {}", response.status()));
        }
        response.bytes().await.map_err(|e| e.to_string())
    })
    .map_err(|e| format!("The thumbnail could not be downloaded: {e}"))?;
    json_store::write_atomic(to, &bytes).map_err(|e| format!("The thumbnail could not be saved: {e}"))
}

/// `home:` or `temp:` and a folder, as `-P` takes it.
fn place(kind: &str, dir: &Path) -> OsString {
    let mut arg = OsString::from(kind);
    arg.push(dir);
    arg
}

fn run_yt_dlp(app: &AppHandle, job: &Job, tools: &tools::Tools, source: &Source, work: &Path) -> Result<(), String> {
    let dl = app.state::<DownloadAny>();
    std::fs::create_dir_all(work).map_err(|e| e.to_string())?;
    let folder = job.path.parent().unwrap_or(Path::new("."));
    let stem = job.path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let mut cmd = process::command(&tools.yt_dlp);
    cmd.args(tools.args())
        .args(["--no-playlist", "--no-warnings", "--newline", "--progress", "--no-mtime", "--progress-template", PROGRESS])
        .arg("-P")
        .arg(place("home:", folder))
        .arg("-P")
        .arg(place("temp:", work))
        .arg("-o")
        .arg(names::output_template(&stem));
    let parts = match source {
        Source::Mp4 { formats } => {
            let ids: Vec<&str> = formats.iter().map(|(id, _)| id.as_str()).collect();
            cmd.arg("-f").arg(ids.join("+"));
            cmd.args(["--merge-output-format", "mp4", "--remux-video", "mp4", "--embed-metadata"]);
            formats.clone()
        }
        Source::Mp3 { format } => {
            cmd.arg("-f").arg(format);
            cmd.args(["-x", "--audio-format", "mp3", "--audio-quality", "0", "--embed-metadata", "--embed-thumbnail"]);
            cmd.args(["--convert-thumbnails", "jpg"]);
            vec![(format.clone(), None)]
        }
        Source::Jpg { .. } => return Err("A thumbnail is not downloaded with yt-dlp.".into()),
    };
    cmd.arg(youtube::watch_url(&job.video_id)).stdout(Stdio::piped()).stderr(Stdio::piped());

    let mut child = {
        let _starting = dl.exe.read().unwrap_or_else(|e| e.into_inner());
        cmd.spawn().map_err(|e| format!("yt-dlp could not be run: {e}"))?
    };
    let pid = child.id();
    let mut stop = false;
    dl.job(job.id, |j| {
        j.pid = Some(pid);
        stop = j.cancelled;
    });
    if stop {
        process::stop_tree(pid);
    }
    let mut stderr = child.stderr.take().expect("stderr is piped");
    let errors = std::thread::spawn(move || {
        let mut text = String::new();
        let mut bytes = Vec::new();
        let _ = stderr.read_to_end(&mut bytes);
        text.push_str(&String::from_utf8_lossy(&bytes));
        text
    });
    let mut tracker = Tracker::new(parts);
    for line in BufReader::new(child.stdout.take().expect("stdout is piped")).split(b'\n') {
        let Ok(line) = line else { break };
        let Some(update) = tracker.read(&String::from_utf8_lossy(&line)) else { continue };
        dl.job(job.id, |j| match update {
            Update::Progress { progress, speed, eta } => {
                j.stage = "Downloading".into();
                j.progress = progress.or(j.progress);
                j.speed = speed;
                j.eta = eta;
            }
            Update::Stage(stage) => {
                j.stage = stage.into();
                j.progress = None;
                j.speed = None;
                j.eta = None;
            }
        });
        tell_soon(app);
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    let errors = errors.join().unwrap_or_default();
    if !status.success() {
        return Err(friendly_error(&errors));
    }
    if !job.path.is_file() {
        return Err("yt-dlp finished, but the file is not in the download location.".into());
    }
    Ok(())
}

fn finish(app: &AppHandle, id: u64, result: Result<(), String>) {
    let dl = app.state::<DownloadAny>();
    if result.is_ok() && app.state::<AppState>().settings().download_any.completion_sound {
        crate::focus::play_completion_sound(app);
    }
    dl.job(id, |job| {
        job.pid = None;
        job.speed = None;
        job.eta = None;
        match result {
            Ok(()) => {
                job.state = JobState::Done;
                job.stage = "Done".into();
                job.progress = Some(1.0);
            }
            Err(_) if job.cancelled => {
                job.state = JobState::Cancelled;
                job.stage = "Stopped".into();
            }
            Err(e) => {
                log::warn!("download any: download {id} failed: {e}");
                job.state = JobState::Failed;
                job.stage = "Failed".into();
                job.error = Some(e);
            }
        }
    });
    tell(app);
}

/// Stops a download; what it had downloaded is thrown away.
pub fn cancel(app: &AppHandle, id: u64) -> DownloadAnyState {
    let dl = app.state::<DownloadAny>();
    let mut pid = None;
    dl.job(id, |job| {
        if job.state == JobState::Running {
            job.cancelled = true;
            job.stage = "Stopping".into();
            pid = job.pid;
        }
    });
    if let Some(pid) = pid {
        // taskkill takes a moment
        std::thread::spawn(move || process::stop_tree(pid));
    }
    tell(app);
    state(app)
}

/// Takes a finished download off the list (its file stays), or all of them.
pub fn clear(app: &AppHandle, id: Option<u64>) -> DownloadAnyState {
    let dl = app.state::<DownloadAny>();
    dl.lock().jobs.retain(|j| j.state == JobState::Running || id.is_some_and(|id| j.id != id));
    tell(app);
    state(app)
}

fn done_file(app: &AppHandle, id: u64) -> Result<PathBuf, String> {
    let dl = app.state::<DownloadAny>();
    let path = dl
        .lock()
        .jobs
        .iter()
        .find(|j| j.id == id && j.state == JobState::Done)
        .map(|j| j.path.clone())
        .ok_or("This download is not finished.")?;
    if path.is_file() {
        Ok(path)
    } else {
        Err("The file is no longer there.".into())
    }
}

pub fn reveal(app: &AppHandle, id: u64) -> Result<(), String> {
    platform::launch::reveal_path(&done_file(app, id)?)
}

/// Deletes a finished download's file (to the Trash on Linux) and takes it off the list.
pub fn delete_file(app: &AppHandle, id: u64) -> Result<DownloadAnyState, String> {
    let path = done_file(app, id)?;
    #[cfg(target_os = "linux")]
    {
        use gtk::gio::prelude::FileExt;
        gtk::gio::File::for_path(&path).trash(gtk::gio::Cancellable::NONE).map_err(|e| e.to_string())?;
    }
    #[cfg(not(target_os = "linux"))]
    std::fs::remove_file(&path).map_err(|e| e.to_string())?;
    log::info!("download any: download {id} deleted");
    Ok(clear(app, Some(id)))
}

pub fn open_file(app: &AppHandle, id: u64) -> Result<(), String> {
    platform::launch::open_path(&done_file(app, id)?)
}

// ---- reading yt-dlp's progress -----------------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum Update {
    Progress { progress: Option<f64>, speed: Option<f64>, eta: Option<u64> },
    Stage(&'static str),
}

/// How far a download is, over all the formats it downloads in turn
/// (picture, then sound), weighed by their sizes when they are all known.
struct Tracker {
    parts: Vec<(String, Option<u64>)>,
    seen: Vec<String>,
    progress: f64,
}

impl Tracker {
    fn new(parts: Vec<(String, Option<u64>)>) -> Self {
        Self { parts, seen: Vec::new(), progress: 0.0 }
    }

    fn read(&mut self, line: &str) -> Option<Update> {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("[lummo] ") {
            let fields: Vec<&str> = rest.split_whitespace().collect();
            if fields.len() != 6 {
                return None;
            }
            let (format, done, total, estimate, speed, eta) = (fields[0], fields[1], fields[2], fields[3], fields[4], fields[5]);
            let number = |s: &str| s.parse::<f64>().ok().filter(|n| n.is_finite() && *n >= 0.0);
            if !self.seen.iter().any(|s| s == format) {
                self.seen.push(format.to_string());
            }
            let last = self.parts.len().saturating_sub(1);
            let index = self.parts.iter().position(|(id, _)| id == format).unwrap_or(self.seen.len() - 1).min(last);
            let fraction = match (number(done), number(total).or(number(estimate))) {
                (Some(done), Some(total)) if total > 0.0 => Some((done / total).clamp(0.0, 1.0)),
                _ => None,
            };
            if let Some(fraction) = fraction {
                self.progress = self.progress.max(self.overall(index, fraction));
            }
            return Some(Update::Progress {
                progress: fraction.map(|_| self.progress),
                speed: number(speed),
                eta: number(eta).map(|e| e as u64),
            });
        }
        let stage = match line.split(']').next()?.strip_prefix('[')? {
            "Merger" => "Merging",
            "ExtractAudio" => "Converting to MP3",
            "VideoRemuxer" | "VideoConvertor" => "Converting",
            "EmbedThumbnail" | "Metadata" | "ThumbnailsConvertor" | "FixupM4a" | "FixupM3u8" | "FixupDuration" => "Finishing",
            _ => return None,
        };
        Some(Update::Stage(stage))
    }

    fn overall(&self, index: usize, fraction: f64) -> f64 {
        if self.parts.len() <= 1 {
            return fraction;
        }
        let sizes: Option<Vec<f64>> = self.parts.iter().map(|(_, size)| size.filter(|s| *s > 0).map(|s| s as f64)).collect();
        let weights = sizes.unwrap_or_else(|| vec![1.0; self.parts.len()]);
        let all: f64 = weights.iter().sum();
        (weights[..index].iter().sum::<f64>() + weights[index] * fraction) / all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(format: &str, done: &str, total: &str) -> String {
        format!("[lummo] {format} {done} {total} NA 2097152.5 12")
    }

    #[test]
    fn follows_progress_over_picture_and_sound() {
        let mut tracker = Tracker::new(vec![("137".into(), Some(900)), ("140".into(), Some(100))]);
        assert_eq!(
            tracker.read(&line("137", "450", "900")),
            Some(Update::Progress { progress: Some(0.45), speed: Some(2097152.5), eta: Some(12) })
        );
        let Some(Update::Progress { progress, .. }) = tracker.read(&line("140", "50", "100")) else { panic!() };
        assert!((progress.unwrap() - 0.95).abs() < 1e-9);
        assert_eq!(tracker.read("[Merger] Merging formats into \"x.mp4\""), Some(Update::Stage("Merging")));
        assert_eq!(tracker.read("[youtube] dQw4w9WgXcQ: Downloading webpage"), None);
        assert_eq!(tracker.read("[download] Destination: x.f137.mp4"), None);
    }

    #[test]
    fn weighs_parts_alike_when_a_size_is_unknown_and_never_goes_back() {
        let mut tracker = Tracker::new(vec![("299".into(), None), ("140".into(), Some(100))]);
        let progress = |u: Option<Update>| match u {
            Some(Update::Progress { progress, .. }) => progress,
            other => panic!("{other:?}"),
        };
        assert_eq!(progress(tracker.read(&line("299", "100", "100"))), Some(0.5));
        // the picture again, as when yt-dlp tries a fragment twice
        assert_eq!(progress(tracker.read(&line("299", "10", "100"))), Some(0.5));
        // the sound, by its estimated size
        assert_eq!(progress(tracker.read("[lummo] 140 50 NA 100 NA NA")), Some(0.75));
        assert_eq!(progress(tracker.read("[lummo] 140 NA NA NA NA NA")), None);
        assert_eq!(tracker.read("[lummo] too few"), None);
    }

    #[test]
    fn follows_one_part_and_the_mp3_conversion() {
        let mut tracker = Tracker::new(vec![("251".into(), None)]);
        let Some(Update::Progress { progress, .. }) = tracker.read(&line("251", "1", "4")) else { panic!() };
        assert_eq!(progress, Some(0.25));
        assert_eq!(tracker.read("[ExtractAudio] Destination: x.mp3"), Some(Update::Stage("Converting to MP3")));
        assert_eq!(tracker.read("[EmbedThumbnail] ffmpeg: Adding thumbnail"), Some(Update::Stage("Finishing")));
    }

    #[test]
    fn says_what_went_wrong_in_a_sentence() {
        let err = |s: &str| friendly_error(s);
        assert_eq!(err("WARNING: x\nERROR: [youtube] dQw4w9WgXcQ: Video unavailable. This video has been removed"), "Video unavailable. This video has been removed");
        assert_eq!(err("ERROR: [youtube] abc: Sign in to confirm your age."), friendly_error("age-restricted"));
        assert!(err("ERROR: [youtube] abc: Sign in to confirm you’re not a bot").contains("not a bot"));
        assert_eq!(err("ERROR: [youtube] abc: Private video. Sign in if you've been granted access"), "This video is private.");
        assert!(err("ERROR: Unable to download webpage: HTTP Error 429: Too Many Requests").contains("limiting"));
        assert!(err("ERROR: Unable to download webpage: <urlopen error [Errno 11001] getaddrinfo failed>").contains("internet"));
        assert_eq!(err(""), "yt-dlp stopped without saying why.");
        assert_eq!(err("Traceback ...\nSomething broke"), "Something broke");
    }
}
