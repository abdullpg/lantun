//! Downloads a track for offline playback.
//!
//! A track resolves exactly like a play would (`AppState::resolve`): same cache, same
//! WEB_REMIX/VISIONOS/TVHTML5_SIMPLY/rustypipe fallback chain, same PoToken and cipher handling.
//! What's different is what happens to the stream once resolved — instead of a loopback proxy
//! feeding mpv, the bytes are written to a file, in the same bounded-range chunks `audioproxy.rs`
//! uses to get full speed out of googlevideo (`CHUNK` below): a plain streaming GET is throttled
//! to roughly 2x realtime, which would make a four-minute download take two minutes instead of a
//! few seconds.
//!
//! One track downloads at a time. The `downloads` table (`db.rs`) is the queue and the only
//! record of where things stand — `WORKER_RUNNING` just keeps a burst of `enqueue` calls from
//! starting a second worker loop, the same shape as `orchestrator::claim_heal`'s "one at a time".
//! `AppState::resolve` checks this table before ever asking YouTube, so a finished download plays
//! with no network at all, the same way a local file does (`local.rs`).
//!
//! `enqueue` also checks `playcache`'s automatic long-term cache before queuing anything: a track
//! already cached there (because the user actually listened to it once) is promoted straight into
//! a download by renaming the file, rather than fetched over the network a second time. See
//! `docs/OFFLINE-DOWNLOADS.md` for the full picture, including that cache.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tauri::{Emitter, Manager};
use tokio::io::AsyncWriteExt;

use crate::db::{now_secs, DownloadRow};
use crate::orchestrator::{PlaybackData, ResolveError};
use crate::state::AppState;

/// Same chunk size as the playback proxy (`audioproxy::CHUNK`): large enough to amortise the round
/// trip and stay in googlevideo's full-speed regime, small enough that a cancel mid-chunk loses
/// little work.
const CHUNK: u64 = 4 * 1024 * 1024;

/// How long one chunk may make no progress before this attempt gives up. The row stays `queued`
/// either way — see `run_one` — so this only bounds how long a stalled connection is waited on.
const STALL: Duration = Duration::from_secs(20);

/// How often a progress write reaches the database and the UI. A long track is hundreds of
/// chunks, and a DB `UPDATE` plus an event per *chunk* is the "flood IPC" problem
/// `player.svelte.ts`'s volume drag already has a name for.
const PROGRESS_EVERY: Duration = Duration::from_millis(500);

/// `true` while a worker loop is running. `enqueue` only spawns one if this is `false`, so a burst
/// of Download clicks starts one loop, not one per click, and the loop itself clears it on the way
/// out — see `spawn_worker_if_idle`.
static WORKER_RUNNING: AtomicBool = AtomicBool::new(false);

/// The video id downloading right now, and the switch that cancels it. One slot: only one track
/// downloads at a time, so there is never more than one to cancel. `karaoke::download::Cancel`
/// rather than a bare flag: it wakes a download blocked on the network at once (`tokio::select!`
/// against `cancelled()` below), the same way the karaoke model downloader does, instead of
/// waiting for the chunk in flight to finish or time out.
static ACTIVE: Mutex<Option<(String, Arc<karaoke::download::Cancel>)>> = Mutex::new(None);

/// Queue a track. `title`/`artists`/`thumbnail`/`duration_secs` ride along because `resolve`
/// fetches none of that — it only ever finds a stream — and the Downloads page has to show
/// something before the worker gets to it. A no-op for a local file (already on disk) or a track
/// already queued/downloading/done.
pub fn enqueue(
    state: &Arc<AppState>,
    video_id: &str,
    title: &str,
    artists: &str,
    thumbnail: Option<&str>,
    duration_secs: i64,
) {
    if crate::local::is_local_song(video_id) {
        return;
    }
    let queued =
        state.db.enqueue_download(video_id, title, artists, thumbnail, duration_secs, now_secs());
    if queued {
        // Already have the bytes from the automatic long-term cache (`playcache.rs`) — promote
        // them into this download instead of spending the network (and the wait) a second time.
        if let Some(cached) = state.db.get_audio_cache(video_id) {
            if let Some((path, bytes)) = promote_cached(state, video_id, &cached.file_path) {
                state.db.set_download_done(video_id, &path, bytes as i64);
                // The cache's own local cover moves over too, same reasoning as its audio: no
                // point refetching art the download would otherwise ask `fetch_thumbnail` for.
                if let Some(cover) = cached.thumbnail.as_deref() {
                    if let Some(moved) = promote_cached(state, video_id, cover) {
                        state.db.set_download_thumbnail(video_id, &moved.0);
                    }
                }
                state.db.delete_audio_cache(video_id);
                let _ = state.app.emit("downloads-changed", ());
                crate::lyrics::keep_offline(state);
                return;
            }
        }
    }
    let _ = state.app.emit("downloads-changed", ());
    if queued {
        spawn_worker_if_idle(state);
    }
}

/// Moves a long-term-cache file into the downloads dir under this videoId's own name. `None` when
/// the cached file is already gone (forgotten by eviction between the check above and this move,
/// or deleted by hand) — the caller falls back to the ordinary network fetch.
fn promote_cached(state: &AppState, video_id: &str, cached_path: &str) -> Option<(String, u64)> {
    let src = Path::new(cached_path);
    let bytes = std::fs::metadata(src).ok()?.len();
    let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("m4a");
    let dest = downloads_dir(state).join(format!("{}.{ext}", sanitize(video_id)));
    std::fs::rename(src, &dest).ok()?;
    Some((dest.to_string_lossy().into_owned(), bytes))
}

/// Cancel a download in progress, or drop one still waiting its turn (a finished one is forgotten
/// with [`remove`] instead, which also deletes its file).
pub fn cancel(state: &AppState, video_id: &str) {
    let active = ACTIVE.lock().unwrap();
    match active.as_ref().filter(|(id, _)| id == video_id) {
        Some((_, flag)) => flag.cancel(),
        None => {
            drop(active);
            state.db.delete_download(video_id);
        }
    }
    let _ = state.app.emit("downloads-changed", ());
}

/// Forget a finished or failed download: the row, and the file if it made it to disk.
pub fn remove(state: &AppState, video_id: &str) {
    // The thumbnail is either a local copy beside the audio or still a URL, which fails harmlessly.
    if let Some(row) = state.db.get_download(video_id) {
        for path in [row.file_path, row.thumbnail].into_iter().flatten() {
            let _ = std::fs::remove_file(path);
        }
    }
    state.db.delete_download(video_id);
    let _ = state.app.emit("downloads-changed", ());
}

/// Called once at startup: anything the last run left `downloading` was actually interrupted
/// (nothing resumes until this runs), so put it back in the queue and pick up where the table
/// says things stand.
pub fn resume(state: Arc<AppState>) {
    reconcile_finished(&state);
    state.db.requeue_stuck_downloads();
    spawn_worker_if_idle(&state);
}

/// A finished download is user-owned and is never evicted automatically. If its file was removed
/// outside the app, however, retaining a `done` row makes the UI promise offline playback that
/// cannot work. Forget only those broken rows; queued/failed work and every existing file stay.
fn reconcile_finished(state: &AppState) {
    for row in state.db.list_downloads() {
        if row.state != "done" {
            continue;
        }
        let valid = row
            .file_path
            .as_deref()
            .and_then(|path| std::fs::metadata(path).ok())
            .is_some_and(|meta| meta.is_file() && meta.len() > 0);
        if !valid {
            state.db.delete_download(&row.video_id);
            tracing::warn!(video_id = %row.video_id, "removed missing finished download during startup reconciliation");
        }
    }
}

fn downloads_dir(state: &AppState) -> PathBuf {
    let dir =
        state.app.path().app_data_dir().unwrap_or_else(|_| std::env::temp_dir()).join("downloads");
    std::fs::create_dir_all(&dir).ok();
    cleanup_stale_parts(&dir);
    dir
}

/// Preserve recent partial downloads for resume, but remove abandoned parts after a week so a
/// failed or interrupted download cannot grow storage indefinitely outside the database limit.
fn cleanup_stale_parts(dir: &Path) {
    const MAX_AGE: Duration = Duration::from_secs(7 * 24 * 60 * 60);
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let now = std::time::SystemTime::now();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("part") {
            continue;
        }
        let stale = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|at| now.duration_since(at).ok())
            .is_some_and(|age| age > MAX_AGE);
        if stale {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// A downloaded file's `PlaybackData`: same shape as `local::playback_data` — the path is the
/// "stream", mpv opens it directly, and nothing here ever expires (`AppState::resolve` checks this
/// table before the stream cache, which is what makes a download outrank a cache hit). `thumbnail`
/// is the row's own — the local copy `fetch_thumbnail` saved, once it has one, so the queue item
/// backfills to art that still opens with no network, not the remote URL it was queued under.
pub fn playback_data(
    video_id: &str,
    path: &str,
    thumbnail: Option<String>,
) -> Result<PlaybackData, ()> {
    if !Path::new(path).is_file() {
        return Err(());
    }
    Ok(PlaybackData {
        video_id: video_id.to_owned(),
        stream_url: path.to_owned(),
        itag: 0,
        headers: std::collections::HashMap::new(),
        expires_in_seconds: i64::MAX / 2,
        loudness_db: None,
        playback_ping: None,
        title: None,
        artists: None,
        duration: None,
        is_video: None,
        is_episode: None,
        live: false,
        thumbnail,
        stream_client: "download".to_owned(),
    })
}

fn spawn_worker_if_idle(state: &Arc<AppState>) {
    if WORKER_RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    let state = state.clone();
    tauri::async_runtime::spawn(async move {
        while let Some(row) = state.db.next_queued_download() {
            run_one(&state, row).await;
        }
        WORKER_RUNNING.store(false, Ordering::SeqCst);
        // An enqueue between the last look and the line above found the worker "running".
        if state.db.next_queued_download().is_some() {
            spawn_worker_if_idle(&state);
        }
    });
}

async fn run_one(state: &Arc<AppState>, row: DownloadRow) {
    let video_id = row.video_id.clone();
    let cancel_flag = Arc::new(karaoke::download::Cancel::new());
    *ACTIVE.lock().unwrap() = Some((video_id.clone(), cancel_flag.clone()));
    state.db.set_download_downloading(&video_id);
    let _ = state.app.emit("downloads-changed", ());

    let result =
        download_one(state, &video_id, row.duration_secs, &cancel_flag, &downloads_dir(state))
            .await;
    *ACTIVE.lock().unwrap() = None;

    match result {
        Ok((path, bytes)) => {
            state.db.set_download_done(&video_id, &path, bytes as i64);
            crate::lyrics::keep_offline(state);
            // Best-effort and separate from the audio's own success: a thumbnail that fails to
            // fetch leaves the row with the remote URL it was queued under, same as before this
            // existed — never why a download is marked failed.
            if let Some(url) = row.thumbnail.as_deref() {
                match fetch_thumbnail(&video_id, url, &downloads_dir(state)).await {
                    Ok(local) => state.db.set_download_thumbnail(&video_id, &local),
                    Err(e) => tracing::debug!(video_id, error = %e, "thumbnail fetch failed"),
                }
            }
        }
        Err(DlError::Cancelled) => {
            tracing::debug!(video_id, "download cancelled");
            state.db.delete_download(&video_id);
        }
        Err(e) => {
            tracing::warn!(video_id, error = %e, "download failed");
            state.db.set_download_failed(&video_id, &e.to_string());
        }
    }
    let _ = state.app.emit("downloads-changed", ());
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum DlError {
    #[error("{0}")]
    Resolve(#[from] ResolveError),
    #[error("network error: {0}")]
    Network(String),
    #[error("disk error: {0}")]
    Io(String),
    #[error("cancelled")]
    Cancelled,
}

fn io_err(e: std::io::Error) -> DlError {
    DlError::Io(e.to_string())
}

/// How much of a thumbnail response this will read before giving up — real covers are tens of
/// KB; this is generous headroom, not a size we expect to use.
const THUMB_MAX_BYTES: usize = 8 * 1024 * 1024;

/// True for a URL served by one of YouTube's own image CDNs. `row.thumbnail` comes from the same
/// innertube metadata every other thumbnail in the app displays, but `fetch_thumbnail` is the one
/// place that URL turns into an outbound request this process makes on its own (not just a `src`
/// the webview loads), so it gets the same host allowlist `orchestrator::is_youtube_stream` uses
/// for stream URLs before mpv ever opens one.
pub(crate) fn is_youtube_thumb_host(url: &str) -> bool {
    reqwest::Url::parse(url).is_ok_and(|u| {
        u.scheme() == "https"
            && u.host_str().is_some_and(|h| {
                h == "i.ytimg.com"
                    || h.ends_with(".ytimg.com")
                    || h.ends_with(".ggpht.com")
                    || h.ends_with(".googleusercontent.com")
            })
    })
}

/// Saves a plain copy of the track's thumbnail into `dir` (`<videoId>.jpg`) so a kept track still
/// has art once there's no network to fetch the original from. Thumbnails are tens of KB — a
/// plain GET, not the chunked fetch the audio itself needs to dodge googlevideo's throttle.
/// Shared by the explicit Downloads queue (into `downloads_dir`) and `playcache`'s automatic
/// cache (into its own dir), same as `download_one`.
pub(crate) async fn fetch_thumbnail(
    video_id: &str,
    url: &str,
    dir: &Path,
) -> Result<String, DlError> {
    if !is_youtube_thumb_host(url) {
        return Err(DlError::Network("thumbnail URL isn't a YouTube image host".into()));
    }
    let resp = crate::http::client()
        .get(url)
        .timeout(Duration::from_secs(10))
        .send()
        .await
        .map_err(|e| DlError::Network(e.without_url().to_string()))?
        .error_for_status()
        .map_err(|e| DlError::Network(e.without_url().to_string()))?;
    if resp.content_length().is_some_and(|len| len > THUMB_MAX_BYTES as u64) {
        return Err(DlError::Network("thumbnail response too large".into()));
    }
    use futures_util::StreamExt;
    let mut stream = resp.bytes_stream();
    let mut buf = Vec::new();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| DlError::Network(e.without_url().to_string()))?;
        if buf.len() + chunk.len() > THUMB_MAX_BYTES {
            return Err(DlError::Network("thumbnail response too large".into()));
        }
        buf.extend_from_slice(&chunk);
    }
    let path = dir.join(format!("{}.jpg", sanitize(video_id)));
    tokio::fs::write(&path, &buf).await.map_err(io_err)?;
    Ok(path.to_string_lossy().into_owned())
}

/// The total file size googlevideo reports in `Content-Range: bytes 0-4194303/123456789`.
fn parse_total(content_range: &str) -> Option<u64> {
    content_range.rsplit('/').next()?.trim().parse().ok()
}

fn parse_range_start(content_range: &str) -> Option<u64> {
    content_range.strip_prefix("bytes ")?.split_once('-')?.0.parse().ok()
}

/// A plausible extension for the itag YouTube resolved, so a file in the downloads folder looks
/// like what it is. mpv plays by content, not by extension, so a wrong guess here costs nothing
/// but tidiness — the common itags are AAC in an MP4 container (140/141) or Opus in WebM
/// (249/250/251); anything else defaults to the more common of the two.
fn content_ext(itag: i64) -> &'static str {
    match itag {
        249 | 250 | 251 | 774 | 171 | 172 => "webm",
        _ => "m4a",
    }
}

/// Only what a filesystem on any of the three platforms accepts; a videoId is already this, an
/// upload's `set_video_id` might not be.
fn sanitize(id: &str) -> String {
    id.chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect()
}

/// Fetches a track's audio into `dir`, named after its videoId. Shared by the explicit Downloads
/// queue (`run_one`, into `downloads_dir`) and `playcache`'s automatic long-term cache (into its
/// own capped, evictable directory) — same resolve chain, same chunked-GET pacing, only the
/// destination differs.
pub(crate) async fn download_one(
    state: &Arc<AppState>,
    video_id: &str,
    duration_secs: i64,
    cancel: &Arc<karaoke::download::Cancel>,
    dir: &Path,
) -> Result<(String, u64), DlError> {
    // Best quality available, not whatever the live streaming "quality" setting is — a kept copy
    // (download or long-term cache, both land here) should never be worse than it has to be.
    let data = state.resolve_for_keeping(video_id, false, duration_secs).await?;
    let ext = content_ext(data.itag);
    let stem = sanitize(video_id);
    let dest = dir.join(format!("{stem}.{ext}"));
    // The itag is in the name so a resume never splices two different streams together.
    let part = dir.join(format!("{stem}.{}.{ext}.part", data.itag));

    let client = crate::http::client();
    let mut have = tokio::fs::metadata(&part).await.map(|m| m.len()).unwrap_or(0);
    let mut file = if have > 0 {
        tokio::fs::OpenOptions::new().append(true).open(&part).await.map_err(io_err)?
    } else {
        tokio::fs::File::create(&part).await.map_err(io_err)?
    };

    let mut total: Option<u64> = None;
    let mut last_progress = std::time::Instant::now();
    loop {
        if cancel.is_cancelled() {
            let _ = file.flush().await;
            return Err(DlError::Cancelled);
        }
        if total.is_some_and(|t| have >= t) {
            break;
        }
        let end = have + CHUNK - 1;
        let end = total.map_or(end, |t| end.min(t - 1));
        let mut req = client.get(&data.stream_url).header("Range", format!("bytes={have}-{end}"));
        for (k, v) in &data.headers {
            req = req.header(k.as_str(), v.as_str());
        }
        // Raced against `cancel`, not just checked between chunks: without this a cancel click
        // waited out the chunk in flight (STALL's full 20s on a slow link) before it took effect.
        let resp = tokio::select! {
            _ = cancel.cancelled() => return Err(DlError::Cancelled),
            r = tokio::time::timeout(STALL, req.send()) => r
                .map_err(|_| DlError::Network("stalled".into()))
                .and_then(|r| r.map_err(|e| DlError::Network(e.without_url().to_string())))?,
        };
        if !resp.status().is_success() {
            // The part is longer than the stream: it can never resume, so the next try starts over.
            if have > 0 && resp.status() == reqwest::StatusCode::RANGE_NOT_SATISFIABLE {
                let _ = tokio::fs::remove_file(&part).await;
            }
            return Err(DlError::Network(format!("HTTP {}", resp.status())));
        }
        // A resumed download must receive the requested range. If an upstream or proxy ignores
        // Range and returns the full object with 200, appending it would corrupt the file and
        // leave the loop without a trustworthy total size.
        if have > 0 {
            let valid_resume = resp.status() == reqwest::StatusCode::PARTIAL_CONTENT
                && resp
                    .headers()
                    .get(reqwest::header::CONTENT_RANGE)
                    .and_then(|v| v.to_str().ok())
                    .and_then(parse_range_start)
                    == Some(have);
            if !valid_resume {
                let _ = tokio::fs::remove_file(&part).await;
                return Err(DlError::Network("upstream did not honor the resume range".into()));
            }
        }
        if total.is_none() {
            total = resp
                .headers()
                .get(reqwest::header::CONTENT_RANGE)
                .and_then(|v| v.to_str().ok())
                .and_then(parse_total);
            if total.is_none() && resp.status() == reqwest::StatusCode::OK {
                total = resp.content_length();
            }
        }
        let bytes = tokio::select! {
            _ = cancel.cancelled() => return Err(DlError::Cancelled),
            r = tokio::time::timeout(STALL, resp.bytes()) => r
                .map_err(|_| DlError::Network("stalled".into()))
                .and_then(|r| r.map_err(|e| DlError::Network(e.without_url().to_string())))?,
        };
        if bytes.is_empty() {
            break; // the server has nothing more, whatever a missing Content-Range left `total` as
        }
        file.write_all(&bytes).await.map_err(io_err)?;
        have += bytes.len() as u64;
        if last_progress.elapsed() >= PROGRESS_EVERY {
            state.db.set_download_progress(video_id, have as i64, total.map(|t| t as i64));
            let _ = state.app.emit(
                "download-progress",
                serde_json::json!({ "videoId": video_id, "bytesDone": have, "bytesTotal": total }),
            );
            last_progress = std::time::Instant::now();
        }
    }
    file.flush().await.map_err(io_err)?;
    file.sync_all().await.map_err(io_err)?;
    drop(file);
    // An empty or short body must not be kept as a finished track.
    if have == 0 || total.is_some_and(|t| have < t) {
        return Err(DlError::Network(format!("truncated at {have} bytes")));
    }
    tokio::fs::rename(&part, &dest).await.map_err(io_err)?;
    state.db.set_download_progress(video_id, have as i64, Some(have as i64));
    Ok((dest.to_string_lossy().into_owned(), have))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_total_out_of_a_content_range_header() {
        assert_eq!(parse_total("bytes 0-4194303/123456789"), Some(123456789));
        assert_eq!(parse_total("bytes 4194304-8388607/123456789"), Some(123456789));
        assert_eq!(parse_total("not a content-range"), None);
        assert_eq!(parse_total("bytes 0-10/*"), None);
        assert_eq!(parse_range_start("bytes 4194304-8388607/123456789"), Some(4194304));
        assert_eq!(parse_range_start("not a content-range"), None);
    }

    #[test]
    fn guesses_an_extension_from_the_itag() {
        assert_eq!(content_ext(140), "m4a");
        assert_eq!(content_ext(251), "webm");
        assert_eq!(content_ext(249), "webm");
        assert_eq!(content_ext(999), "m4a"); // unknown itag: the more common of the two
    }

    #[test]
    fn sanitizes_ids_down_to_filesystem_safe_characters() {
        assert_eq!(sanitize("dQw4w9WgXcQ"), "dQw4w9WgXcQ");
        assert_eq!(sanitize("a-B_c123"), "a-B_c123");
        assert_eq!(sanitize("../../etc/passwd"), "______etc_passwd");
    }

    #[test]
    fn only_youtubes_own_image_cdns_are_fetched_as_thumbnails() {
        assert!(is_youtube_thumb_host("https://i.ytimg.com/vi/abc/hq.jpg"));
        assert!(is_youtube_thumb_host("https://yt3.ggpht.com/y=s512"));
        assert!(is_youtube_thumb_host("https://lh3.googleusercontent.com/x=w512"));
        assert!(!is_youtube_thumb_host("http://i.ytimg.com/vi/abc/hq.jpg"), "plain http, no https");
        assert!(!is_youtube_thumb_host("https://evil.example.com/i.ytimg.com"));
        assert!(!is_youtube_thumb_host("https://169.254.169.254/latest/meta-data"));
        assert!(!is_youtube_thumb_host("not a url"));
    }
}
