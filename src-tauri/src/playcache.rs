//! Automatic long-term audio cache: a background copy of a track's audio, kept across restarts so
//! a replay never re-fetches it — the thing `downloads.rs` does on purpose, done quietly for every
//! track the user actually listens to, within a capped, evictable budget (default 1 GiB, Settings
//! "audio_cache_limit_mb").
//!
//! Triggered from `AppState::on_position` once a play crosses the real-play threshold
//! (`state::history_threshold`, the same latch that gates watch history and On Repeat) — not on
//! every track opened, which would cache a quick skip's bytes for nothing. A track already
//! downloaded, already cached, or local needs none of this; `resolve` checks this cache right
//! after the `downloads` table and before ever asking YouTube, so a hit plays offline too.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use tauri::Manager;

use crate::db::now_secs;
use crate::download::DlError;
use crate::orchestrator::PlaybackData;
use crate::state::AppState;

/// Used when Settings has never set a limit. 1 GiB holds a few hundred average tracks — generous
/// enough to matter on a metered connection, small enough nobody notices it on disk.
const DEFAULT_LIMIT_MB: i64 = 1024;

/// `true` while a track is being fetched into the cache. One at a time, same as `download.rs`'s
/// worker: this is a courtesy copy, not a request anyone is waiting on, so a second track that
/// crosses the threshold while one is already in flight is simply skipped — it gets another
/// chance the next time it's played.
static CACHING: AtomicBool = AtomicBool::new(false);

fn cache_dir(state: &AppState) -> PathBuf {
    let dir = state
        .app
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir())
        .join("audio-longcache");
    std::fs::create_dir_all(&dir).ok();
    dir
}

fn limit_bytes(state: &AppState) -> i64 {
    state
        .db
        .get_setting("audio_cache_limit_mb")
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(DEFAULT_LIMIT_MB)
        .max(0)
        * 1024
        * 1024
}

/// A cached file's `PlaybackData`, same shape as `download::playback_data` — the path is the
/// "stream", mpv opens it directly, nothing here ever expires on its own (eviction is a separate,
/// explicit step, not an `expires_in_seconds` countdown).
pub fn playback_data(video_id: &str, path: &str) -> Result<PlaybackData, ()> {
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
        thumbnail: None,
        stream_client: "longcache".to_owned(),
    })
}

/// Called once a play crosses the real-play threshold. Fire-and-forget: this never blocks
/// playback and never reports failure anywhere but the log — missing the cache just means the
/// next play streams like it always did.
pub fn remember(state: &Arc<AppState>, video_id: &str, duration_secs: i64) {
    if crate::local::is_local_song(video_id) {
        return;
    }
    if state.db.get_download(video_id).is_some_and(|d| d.state == "done") {
        return; // already kept for good, no need for a second copy
    }
    if state.db.get_audio_cache(video_id).is_some() {
        return; // already cached — resolve() touches it, nothing to fetch
    }
    if CACHING.swap(true, Ordering::SeqCst) {
        return;
    }
    let state = state.clone();
    let video_id = video_id.to_owned();
    tauri::async_runtime::spawn(async move {
        let cancel = Arc::new(karaoke::download::Cancel::new());
        let dir = cache_dir(&state);
        let result = crate::download::download_one(&state, &video_id, duration_secs, &cancel, &dir).await;
        CACHING.store(false, Ordering::SeqCst);
        match result {
            Ok((path, bytes)) => {
                state.db.put_audio_cache(&video_id, &path, bytes as i64, now_secs());
                evict(&state);
            }
            Err(DlError::Cancelled) => {} // never cancelled from here, kept for the match's sake
            Err(e) => tracing::debug!(video_id, error = %e, "long-term cache fetch skipped"),
        }
    });
}

/// Drops the oldest-played files until the cache fits the configured limit.
pub fn evict(state: &AppState) {
    for path in state.db.evict_audio_cache_lru(limit_bytes(state)) {
        let _ = std::fs::remove_file(path);
    }
}

/// Settings "Clear caches" + the Storage tab's own clear action.
pub fn clear(state: &AppState) {
    for path in state.db.clear_audio_cache() {
        let _ = std::fs::remove_file(path);
    }
}

/// Re-applies the limit after the user lowers it in Settings — otherwise a shrink only takes
/// effect the next time something is cached.
pub fn apply_new_limit(state: &Arc<AppState>) {
    let state = state.clone();
    tauri::async_runtime::spawn(async move { evict(&state) });
}
