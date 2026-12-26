//! Caches, downloads, offline and disk usage.

use super::*;

/// Wipe the streaming caches (URL cache + mpv's on-disk audio cache), not offline songs. context/14.
#[tauri::command]
pub async fn clear_caches(app: tauri::AppHandle, state: St<'_>) -> Result<(), String> {
    state.clear_caches();
    clear_web_cache(&app);
    Ok(())
}

/// The webview's HTTP cache: the artwork and files it loaded. Only that, so settings in local
/// storage and offline covers (`covers/`) stay.
#[cfg(windows)]
pub(super) fn clear_web_cache(app: &tauri::AppHandle) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2Profile2, ICoreWebView2_13, COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE,
    };
    use windows::core::Interface;

    let Some(win) = app.get_webview_window("main") else { return };
    let _ = win.with_webview(|wv| {
        // SAFETY: COM calls on the webview's own thread, which `with_webview` runs this on.
        let cleared = unsafe {
            wv.controller()
                .CoreWebView2()
                .and_then(|core| core.cast::<ICoreWebView2_13>())
                .and_then(|core| core.Profile())
                .and_then(|profile| profile.cast::<ICoreWebView2Profile2>())
                .and_then(|profile| {
                    profile.ClearBrowsingData(
                        COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE,
                        &webview2_com::ClearBrowsingDataCompletedHandler::create(Box::new(|_| {
                            Ok(())
                        })),
                    )
                })
        };
        if let Err(e) = cleared {
            tracing::debug!(error = %e, "could not clear the webview's cache");
        }
    });
}

#[cfg(not(windows))]
pub(super) fn clear_web_cache(_: &tauri::AppHandle) {}

/// Drops the webview caches nothing will read again, and says how much that freed. Scripts compiled
/// for another build of the app (`build` differs from the last start's) are dead weight; past `cap`
/// bytes together, the HTTP and compiled-script caches both go. WebView2 lets them grow to hundreds
/// of MB (265 MB and 172 MB were measured) and rebuilds them on use. Only safe before any webview
/// holds `profile` open.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn trim_web_caches(profile: &std::path::Path, cap: u64, build: &str) -> u64 {
    let dirs = [profile.join("Cache"), profile.join("Code Cache")];
    let size = || dirs.iter().map(|d| disk_size(d)).sum::<u64>();
    let before = size();
    // A file still held is left behind; the next start gets it.
    let marker = profile.join("lantun-build");
    if std::fs::read_to_string(&marker).ok().as_deref() != Some(build) {
        let _ = std::fs::remove_dir_all(&dirs[1]);
        let _ = std::fs::write(&marker, build);
    }
    if size() > cap {
        for dir in &dirs {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
    before - size()
}

/// Just the automatic long-term audio cache (`playcache.rs`) — the Storage tab's own clear
/// action for that one category, without touching the URL cache or mpv's buffer.
#[tauri::command]
pub async fn clear_audio_long_cache(state: St<'_>) -> Result<(), String> {
    crate::playcache::clear(&state);
    Ok(())
}

// --- downloads (offline playback, download.rs) ---------------------------------------------

/// Queue a track for offline playback. A no-op (not an error) for a local file, or one already
/// queued, downloading, or done — see `download::enqueue`.
#[tauri::command]
pub async fn download_track(state: St<'_>, song: innertube::SongItem) -> Result<(), String> {
    let secs = crate::state::parse_duration_ms(song.duration.as_deref()) / 1000;
    crate::download::enqueue(
        &state.inner().clone(),
        &song.video_id,
        &song.title,
        &song.artists,
        song.thumbnail.as_deref(),
        secs,
    );
    Ok(())
}

/// Queue every track of a playlist/album, in order. Same per-track rules as `download_track`.
#[tauri::command]
pub async fn download_tracks(state: St<'_>, songs: Vec<innertube::SongItem>) -> Result<(), String> {
    let state = state.inner().clone();
    for song in songs {
        let secs = crate::state::parse_duration_ms(song.duration.as_deref()) / 1000;
        crate::download::enqueue(
            &state,
            &song.video_id,
            &song.title,
            &song.artists,
            song.thumbnail.as_deref(),
            secs,
        );
    }
    Ok(())
}

/// Cancel a download in progress, or drop one still queued.
#[tauri::command]
pub async fn cancel_download(state: St<'_>, video_id: String) -> Result<(), String> {
    crate::download::cancel(&state, &video_id);
    Ok(())
}

/// Forget a finished or failed download and delete its file.
#[tauri::command]
pub async fn remove_download(state: St<'_>, video_id: String) -> Result<(), String> {
    crate::download::remove(&state, &video_id);
    Ok(())
}

/// Every download, for the Downloads page. Newest-queued first.
/// Playlists with their covers, and lyrics for every song the app knows, fetched now in the
/// background instead of as each is visited or played.
#[tauri::command]
pub async fn keep_all_offline(state: St<'_>) -> Result<(), String> {
    if state.db.get_setting("offline_mode").as_deref() == Some("true") {
        return Err("offline".into());
    }
    crate::offline::sync(state.inner().clone());
    crate::lyrics::keep_everything(state.inner());
    Ok(())
}

/// Tracks the long-term cache holds, so their rows can say they play offline.
#[tauri::command]
pub async fn cached_ids(state: St<'_>) -> Result<Vec<String>, String> {
    Ok(state.db.audio_cache_entries().into_iter().map(|(id, _)| id).collect())
}

/// What one kept song has beside its audio, for its row's offline mark.
#[derive(serde::Serialize)]
pub struct OfflineMark {
    /// `None`: not asked for yet. `Some(false)`: no source had any.
    lyrics: Option<bool>,
    /// Sources whose lyrics are saved, for the picker offline.
    sources: usize,
    cover: bool,
}

#[tauri::command]
pub async fn offline_mark(state: St<'_>, video_id: String) -> Result<OfflineMark, String> {
    let now = crate::db::now_secs();
    Ok(OfflineMark {
        lyrics: state.db.get_lyrics_row(&video_id, now, i64::MAX).map(|(json, _)| json.is_some()),
        sources: state.db.lyrics_sources(&video_id).iter().filter(|(_, l)| l.is_some()).count(),
        cover: state.db.local_covers().contains_key(&video_id),
    })
}

#[tauri::command]
pub async fn list_downloads(state: St<'_>) -> Result<Vec<crate::db::DownloadRow>, String> {
    Ok(state.db.list_downloads())
}

/// Whether `video_id` has a finished download — the UI's download button reads this to show a
/// checkmark instead of the download icon.
#[tauri::command]
pub async fn is_downloaded(state: St<'_>, video_id: String) -> Result<bool, String> {
    Ok(state.db.get_download(&video_id).is_some_and(|r| r.state == "done"))
}

/// Bytes on disk by what they are, for Settings > Data & storage (#705).
#[derive(Debug, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageUsage {
    /// The SQLite file: settings, history, saved lyrics, the local library.
    pub library: u64,
    /// Tracks downloaded for offline playback (download.rs). Your own data, not a cache — this is
    /// the one category "Clear caches" never touches.
    pub downloads: u64,
    /// mpv's on-disk demuxer cache.
    pub audio: u64,
    /// Automatic long-term audio cache (`playcache.rs`): tracks kept around after a real play so
    /// a replay doesn't re-fetch them. A cache, not your own data — capped, evictable, and wiped
    /// by "Clear caches", unlike `downloads`.
    pub long_cache: u64,
    /// Karaoke instrumentals.
    pub karaoke: u64,
    /// Karaoke models and the ONNX Runtime.
    pub models: u64,
    /// The webview's own files: its HTTP cache (artwork), storage, service workers.
    pub web: u64,
    /// Logs, the player.js cache, local file artwork.
    pub other: u64,
}

/// Apparent size of a file, or of everything under a directory. Symlinks are not followed.
pub(super) fn disk_size(path: &std::path::Path) -> u64 {
    let Ok(meta) = std::fs::symlink_metadata(path) else { return 0 };
    if !meta.is_dir() {
        return meta.len();
    }
    std::fs::read_dir(path).into_iter().flatten().flatten().map(|e| disk_size(&e.path())).sum()
}

/// Sorts the app data dir's top-level entries. Anything we don't name is the webview's: on Linux
/// WebKitGTK keeps its folders here, beside ours.
pub(super) fn tally_data_dir(dir: &std::path::Path) -> StorageUsage {
    let mut u = StorageUsage::default();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let slot = match name.to_string_lossy().as_ref() {
            "downloads" => &mut u.downloads,
            "audio-cache" => &mut u.audio,
            "audio-longcache" => &mut u.long_cache,
            "karaoke-cache" => &mut u.karaoke,
            "models" | "runtime" => &mut u.models,
            // Also a quarantined `limusic.corrupt-<stamp>.sqlite`.
            n if n.starts_with("limusic.") && n.contains("sqlite") => &mut u.library,
            n if n.starts_with("limusic.") => &mut u.other,
            "cipher_cache" | "covers" | "app-icon.png" | "lyric-drafts" => &mut u.other,
            _ => &mut u.web,
        };
        *slot += disk_size(&entry.path());
    }
    u
}

#[derive(serde::Serialize)]
pub struct OfflineStatus {
    #[serde(flatten)]
    ready: crate::db::OfflineReady,
    /// Lyrics are being fetched right now.
    running: bool,
}

#[tauri::command]
pub async fn offline_ready(state: St<'_>) -> Result<OfflineStatus, String> {
    Ok(OfflineStatus { ready: state.db.offline_ready(), running: crate::lyrics::keeping() })
}

/// "Prepare now": fetch whatever lyrics the kept songs are missing.
#[tauri::command]
pub async fn prepare_offline(state: St<'_>) -> Result<(), String> {
    crate::lyrics::keep_offline(state.inner());
    Ok(())
}

#[tauri::command]
pub async fn storage_usage(app: tauri::AppHandle) -> Result<StorageUsage, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let p = app.path();
        let data = p.app_data_dir().map_err(|e| e.to_string())?;
        let mut u = tally_data_dir(&data);
        // The webview's folders outside the data dir: WebView2's under local data on Windows,
        // WKWebView's cache and website data on macOS. Same dir as `data` elsewhere, skipped.
        #[allow(unused_mut)]
        let mut extra = vec![p.app_local_data_dir(), p.app_cache_dir()];
        #[cfg(target_os = "macos")]
        extra.push(p.home_dir().map(|h| h.join("Library/WebKit").join(&app.config().identifier)));
        let mut seen = vec![data];
        for dir in extra.into_iter().flatten() {
            if !seen.contains(&dir) {
                // The AutoEQ headphone index sits beside the webview's folder and is not its cache.
                let index = disk_size(&dir.join("autoeq-index.md"));
                u.web += disk_size(&dir).saturating_sub(index);
                u.other += index;
                seen.push(dir);
            }
        }
        Ok(u)
    })
    .await
    .map_err(|e| e.to_string())?
}
