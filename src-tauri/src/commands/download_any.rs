use tauri::AppHandle;

use crate::download_any::{self, DownloadAnyState, Video};
use crate::error::{AppError, AppResult};

#[tauri::command]
pub fn get_download_any(app: AppHandle) -> DownloadAnyState {
    download_any::state(&app)
}

/// Downloads the tools Download Any needs; the page hears how it goes. The
/// Store's copy leaves Download Any out and never downloads them.
#[tauri::command]
pub fn set_up_download_any(app: AppHandle) -> AppResult<DownloadAnyState> {
    if !crate::search::inbuilt::available(crate::search::inbuilt::DOWNLOAD_ANY) {
        return Err(AppError::Unsupported("Download Any is not part of this copy of Lummo.".into()));
    }
    Ok(download_any::set_up(&app))
}

/// What can be downloaded of the video a link names. yt-dlp takes a few seconds, on a thread of its own.
#[tauri::command]
pub async fn look_up_video(app: AppHandle, url: String) -> AppResult<Video> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    std::thread::Builder::new().name("lummo-look-up".into()).spawn(move || {
        let _ = tx.send(download_any::look_up(&app, &url));
    })?;
    rx.await.map_err(|_| AppError::Platform("The look-up stopped.".into()))?.map_err(AppError::Invalid)
}

/// The link opened in Download Any from Spotlight, for the page to look up; null when there is none.
#[tauri::command]
pub fn take_download_link(app: AppHandle) -> Option<String> {
    download_any::take_link(&app)
}

/// Asks for the folder downloads are saved in. The picker waits for the user, on a thread of its own.
#[tauri::command]
pub async fn choose_download_folder(app: AppHandle) -> AppResult<DownloadAnyState> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    std::thread::Builder::new().name("lummo-folder-picker".into()).spawn(move || {
        let _ = tx.send(download_any::choose_folder(&app));
    })?;
    rx.await.map_err(|_| AppError::Platform("The folder picker closed.".into()))?.map_err(AppError::Platform)
}

#[tauri::command]
pub fn start_download(app: AppHandle, video_id: String, choice_id: String) -> AppResult<DownloadAnyState> {
    download_any::download(&app, &video_id, &choice_id).map_err(AppError::Invalid)
}

#[tauri::command]
pub fn cancel_download(app: AppHandle, id: u64) -> DownloadAnyState {
    download_any::cancel(&app, id)
}

/// Takes a finished download off the list, or every finished one when `id` is null.
#[tauri::command]
pub fn clear_download(app: AppHandle, id: Option<u64>) -> DownloadAnyState {
    download_any::clear(&app, id)
}

#[tauri::command]
pub fn reveal_download(app: AppHandle, id: u64) -> AppResult<()> {
    download_any::reveal(&app, id).map_err(AppError::Launch)
}

#[tauri::command]
pub fn delete_download(app: AppHandle, id: u64) -> AppResult<DownloadAnyState> {
    download_any::delete_file(&app, id).map_err(AppError::Launch)
}

#[tauri::command]
pub fn open_download(app: AppHandle, id: u64) -> AppResult<()> {
    download_any::open_file(&app, id).map_err(AppError::Launch)
}
