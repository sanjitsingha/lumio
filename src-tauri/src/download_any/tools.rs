//! The free tools Download Any works with, which it downloads once into its
//! own folder: yt-dlp, which reads YouTube and downloads from it; FFmpeg,
//! which puts a video's picture and sound together and makes MP3s; and
//! QuickJS, which runs the JavaScript YouTube checks downloaders with (2 MB,
//! where Deno, which yt-dlp suggests, is 98 MB). FFmpeg, and Deno, already
//! installed on the computer are used instead. yt-dlp is always
//! Download Any's own copy, which it keeps up to date (YouTube changes often,
//! and the copies systems ship are soon too old).

use std::ffi::OsString;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::process;

const EXE: &str = if cfg!(windows) { ".exe" } else { "" };
const CHECK_TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    YtDlp,
    QuickJs,
    Ffmpeg,
}

impl Tool {
    const ALL: [Tool; 3] = [Tool::YtDlp, Tool::QuickJs, Tool::Ffmpeg];

    pub fn name(self) -> &'static str {
        match self {
            Tool::YtDlp => "yt-dlp",
            Tool::QuickJs => "QuickJS",
            Tool::Ffmpeg => "FFmpeg",
        }
    }

    /// About how much is downloaded for it.
    pub fn megabytes(self) -> u32 {
        match (self, cfg!(windows)) {
            (Tool::YtDlp, true) => 24,
            (Tool::YtDlp, false) => 41,
            (Tool::QuickJs, true) => 2,
            (Tool::QuickJs, false) => 3,
            (Tool::Ffmpeg, true) => 93,
            (Tool::Ffmpeg, false) => 65,
        }
    }

    fn url(self) -> &'static str {
        #[cfg(windows)]
        return match self {
            Tool::YtDlp => "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe",
            Tool::QuickJs => "https://github.com/quickjs-ng/quickjs/releases/latest/download/qjs-windows-x86_64.exe",
            // the shared build: a third of the size, as its programs share their libraries
            Tool::Ffmpeg => {
                "https://github.com/yt-dlp/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl-shared.zip"
            }
        };
        #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
        return match self {
            Tool::YtDlp => "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_linux_aarch64",
            Tool::QuickJs => "https://github.com/quickjs-ng/quickjs/releases/latest/download/qjs-linux-aarch64",
            Tool::Ffmpeg => {
                "https://github.com/yt-dlp/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-linuxarm64-gpl.tar.xz"
            }
        };
        #[cfg(all(target_os = "linux", not(target_arch = "aarch64")))]
        return match self {
            Tool::YtDlp => "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_linux",
            Tool::QuickJs => "https://github.com/quickjs-ng/quickjs/releases/latest/download/qjs-linux-x86_64",
            Tool::Ffmpeg => "https://github.com/yt-dlp/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-linux64-gpl.tar.xz",
        };
    }
}

/// Where a tool is: in Download Any's folder, or on the system's `PATH`
/// (where yt-dlp finds it by itself: FFmpeg, and Deno, which it runs unasked).
#[derive(Debug, Clone, PartialEq)]
enum Location {
    Ours(PathBuf),
    System,
}

/// The tools, all there.
#[derive(Debug, Clone)]
pub struct Tools {
    pub yt_dlp: PathBuf,
    ffmpeg: Location,
    js: Location,
}

impl Tools {
    /// What every run of yt-dlp starts with: none of the user's own yt-dlp
    /// settings, and where FFmpeg and QuickJS are.
    pub fn args(&self) -> Vec<OsString> {
        let mut args: Vec<OsString> = vec!["--ignore-config".into()];
        if let Location::Ours(dir) = &self.ffmpeg {
            args.push("--ffmpeg-location".into());
            args.push(dir.into());
        }
        if let Location::Ours(path) = &self.js {
            let mut runtime = OsString::from("quickjs:");
            runtime.push(path);
            args.push("--js-runtimes".into());
            args.push(runtime);
        }
        args
    }
}

pub struct Found {
    yt_dlp: Option<PathBuf>,
    ffmpeg: Option<Location>,
    js: Option<Location>,
}

impl Found {
    pub fn missing(&self) -> Vec<Tool> {
        Tool::ALL
            .into_iter()
            .filter(|tool| match tool {
                Tool::YtDlp => self.yt_dlp.is_none(),
                Tool::QuickJs => self.js.is_none(),
                Tool::Ffmpeg => self.ffmpeg.is_none(),
            })
            .collect()
    }

    pub fn ready(self) -> Option<Tools> {
        Some(Tools { yt_dlp: self.yt_dlp?, ffmpeg: self.ffmpeg?, js: self.js? })
    }
}

fn yt_dlp_path(bin: &Path) -> PathBuf {
    bin.join(format!("yt-dlp{EXE}"))
}

/// yt-dlp knows QuickJS by this name.
fn quickjs_path(bin: &Path) -> PathBuf {
    bin.join(format!("qjs{EXE}"))
}

/// Where the first version of Download Any kept Deno, removed when QuickJS comes in its place.
fn old_deno_path(bin: &Path) -> PathBuf {
    bin.join(format!("deno{EXE}"))
}

fn ffmpeg_dir(bin: &Path) -> PathBuf {
    bin.join("ffmpeg")
}

fn on_path(program: &str) -> bool {
    let Some(path) = std::env::var_os("PATH") else { return false };
    std::env::split_paths(&path).any(|dir| dir.join(format!("{program}{EXE}")).is_file())
}

/// Which tools are there, in `bin` (Download Any's folder) or on the system.
pub fn find(bin: &Path) -> Found {
    let ours = ffmpeg_dir(bin);
    let ffmpeg = if ours.join(format!("ffmpeg{EXE}")).is_file() && ours.join(format!("ffprobe{EXE}")).is_file() {
        Some(Location::Ours(ours))
    } else if on_path("ffmpeg") && on_path("ffprobe") {
        Some(Location::System)
    } else {
        None
    };
    let quickjs = quickjs_path(bin);
    let js = if quickjs.is_file() {
        Some(Location::Ours(quickjs))
    } else if on_path("deno") {
        Some(Location::System)
    } else {
        None
    };
    Found { yt_dlp: Some(yt_dlp_path(bin)).filter(|p| p.is_file()), ffmpeg, js }
}

/// Downloads a tool into `bin`, telling `progress` the bytes downloaded and,
/// when the server says it, how many there are.
pub fn install(bin: &Path, tool: Tool, progress: &mut dyn FnMut(u64, Option<u64>)) -> Result<(), String> {
    let partial = bin.join(".partial");
    let _ = fs::remove_dir_all(&partial);
    fs::create_dir_all(&partial).map_err(|e| e.to_string())?;
    let result = install_into(bin, &partial, tool, progress);
    let _ = fs::remove_dir_all(&partial);
    result
}

fn install_into(bin: &Path, partial: &Path, tool: Tool, progress: &mut dyn FnMut(u64, Option<u64>)) -> Result<(), String> {
    match tool {
        Tool::YtDlp => {
            let file = partial.join(format!("yt-dlp{EXE}"));
            download(tool.url(), &file, progress)?;
            make_executable(&file)?;
            runs(&file, &["--version"])?;
            replace(&file, &yt_dlp_path(bin))
        }
        Tool::QuickJs => {
            let file = partial.join(format!("qjs{EXE}"));
            download(tool.url(), &file, progress)?;
            make_executable(&file)?;
            runs(&file, &["-e", "0"])?;
            replace(&file, &quickjs_path(bin))?;
            let _ = fs::remove_file(old_deno_path(bin));
            Ok(())
        }
        Tool::Ffmpeg => {
            let dir = partial.join("ffmpeg");
            fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            unpack_ffmpeg(partial, &dir, progress)?;
            for program in ["ffmpeg", "ffprobe"] {
                let file = dir.join(format!("{program}{EXE}"));
                make_executable(&file)?;
            }
            runs(&dir.join(format!("ffmpeg{EXE}")), &["-version"])?;
            replace(&dir, &ffmpeg_dir(bin))
        }
    }
}

/// FFmpeg's `bin` folder from the archive, without FFplay.
#[cfg(windows)]
fn unpack_ffmpeg(partial: &Path, dir: &Path, progress: &mut dyn FnMut(u64, Option<u64>)) -> Result<(), String> {
    let archive = partial.join("ffmpeg.zip");
    download(Tool::Ffmpeg.url(), &archive, progress)?;
    unzip(&archive, dir, |entry| {
        let name = entry.file_name()?.to_str()?;
        let in_bin = entry.parent()?.file_name()? == "bin";
        (in_bin && !name.starts_with("ffplay")).then(|| PathBuf::from(name))
    })
    .map(|_| ())
}

#[cfg(unix)]
fn unpack_ffmpeg(partial: &Path, dir: &Path, progress: &mut dyn FnMut(u64, Option<u64>)) -> Result<(), String> {
    let archive = partial.join("ffmpeg.tar.xz");
    download(Tool::Ffmpeg.url(), &archive, progress)?;
    let status = std::process::Command::new("tar")
        .arg("-xJf")
        .arg(&archive)
        .arg("-C")
        .arg(dir)
        .args(["--strip-components=2", "--wildcards", "*/bin/ffmpeg", "*/bin/ffprobe"])
        .status()
        .map_err(|e| format!("tar could not be run: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("tar could not unpack FFmpeg ({status})"))
    }
}

fn download(url: &str, to: &Path, progress: &mut dyn FnMut(u64, Option<u64>)) -> Result<(), String> {
    tauri::async_runtime::block_on(async {
        let client = reqwest::Client::builder()
            .user_agent(concat!("Lummo/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(20))
            .read_timeout(Duration::from_secs(60))
            .build()
            .map_err(|e| e.to_string())?;
        let mut response = client.get(url).send().await.map_err(|e| e.to_string())?;
        if !response.status().is_success() {
            return Err(format!("the server answered {}", response.status()));
        }
        let total = response.content_length();
        let mut file = File::create(to).map_err(|e| e.to_string())?;
        let mut done = 0u64;
        progress(0, total);
        while let Some(chunk) = response.chunk().await.map_err(|e| e.to_string())? {
            file.write_all(&chunk).map_err(|e| e.to_string())?;
            done += chunk.len() as u64;
            progress(done, total);
        }
        file.sync_all().map_err(|e| e.to_string())?;
        match total {
            Some(total) if total != done => Err("the download was cut short".into()),
            _ => Ok(()),
        }
    })
}

/// Unpacks the files `keep` names a place for (relative to `into`); the rest are left.
/// Only FFmpeg for Windows comes in a zip.
#[cfg(windows)]
fn unzip(archive: &Path, into: &Path, keep: impl Fn(&Path) -> Option<PathBuf>) -> Result<usize, String> {
    let file = File::open(archive).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(std::io::BufReader::new(file)).map_err(|e| e.to_string())?;
    let mut count = 0;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
        if entry.is_dir() {
            continue;
        }
        let Some(target) = entry.enclosed_name().and_then(|name| keep(&name)) else { continue };
        let mut out = File::create(into.join(target)).map_err(|e| e.to_string())?;
        std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
        count += 1;
    }
    if count == 0 {
        return Err("the archive did not hold what was expected".into());
    }
    Ok(count)
}

#[cfg(unix)]
fn make_executable(file: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(file, fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())
}

#[cfg(windows)]
fn make_executable(file: &Path) -> Result<(), String> {
    if file.is_file() {
        Ok(())
    } else {
        Err(format!("{} is missing", file.display()))
    }
}

/// Whether a downloaded program starts on this computer.
fn runs(program: &Path, args: &[&str]) -> Result<(), String> {
    let mut cmd = process::command(program);
    cmd.args(args);
    let output = process::output(cmd, CHECK_TIMEOUT).map_err(|e| format!("it does not start: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!("it does not start ({})", output.status))
    }
}

/// Puts a file or folder in place of the one there.
fn replace(from: &Path, to: &Path) -> Result<(), String> {
    if to.is_dir() {
        fs::remove_dir_all(to).map_err(|e| e.to_string())?;
    } else if to.exists() {
        fs::remove_file(to).map_err(|e| e.to_string())?;
    }
    fs::rename(from, to).map_err(|e| e.to_string())
}

/// Brings yt-dlp up to date; says what it did.
pub fn update_yt_dlp(tools: &Tools) -> Result<String, String> {
    let mut cmd = process::command(&tools.yt_dlp);
    cmd.arg("-U");
    let output = process::output(cmd, CHECK_TIMEOUT)?;
    let said = String::from_utf8_lossy(&output.stdout);
    let last = said.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").trim().to_string();
    if output.status.success() {
        Ok(last)
    } else {
        Err(if last.is_empty() { output.status.to_string() } else { last })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_its_own_tools_and_says_what_is_missing() {
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path();
        let found = find(bin);
        assert!(found.missing().contains(&Tool::YtDlp));
        fs::write(yt_dlp_path(bin), b"").unwrap();
        fs::write(quickjs_path(bin), b"").unwrap();
        fs::create_dir_all(ffmpeg_dir(bin)).unwrap();
        for program in ["ffmpeg", "ffprobe"] {
            fs::write(ffmpeg_dir(bin).join(format!("{program}{EXE}")), b"").unwrap();
        }
        let tools = find(bin).ready().expect("all there");
        let args: Vec<String> = tools.args().iter().map(|a| a.to_string_lossy().into_owned()).collect();
        assert_eq!(args[0], "--ignore-config");
        assert_eq!(args[1..3], ["--ffmpeg-location".to_string(), ffmpeg_dir(bin).display().to_string()]);
        assert_eq!(args[3..5], ["--js-runtimes".to_string(), format!("quickjs:{}", quickjs_path(bin).display())]);
    }

    #[cfg(windows)]
    #[test]
    fn unpacks_only_what_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("a.zip");
        {
            let mut zip = zip::ZipWriter::new(File::create(&archive).unwrap());
            let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            for name in ["ffmpeg-x/bin/ffmpeg.exe", "ffmpeg-x/bin/ffplay.exe", "ffmpeg-x/bin/avcodec.dll", "ffmpeg-x/doc/a.html", "../evil.exe"] {
                zip.start_file(name, options).unwrap();
                zip.write_all(name.as_bytes()).unwrap();
            }
            zip.finish().unwrap();
        }
        let out = dir.path().join("out");
        fs::create_dir_all(&out).unwrap();
        let kept = unzip(&archive, &out, |entry| {
            let name = entry.file_name()?.to_str()?;
            (entry.parent()?.file_name()? == "bin" && !name.starts_with("ffplay")).then(|| PathBuf::from(name))
        })
        .unwrap();
        assert_eq!(kept, 2);
        assert_eq!(fs::read_to_string(out.join("ffmpeg.exe")).unwrap(), "ffmpeg-x/bin/ffmpeg.exe");
        assert!(out.join("avcodec.dll").is_file() && !out.join("ffplay.exe").exists());
        assert!(!dir.path().join("evil.exe").exists());
    }
}
