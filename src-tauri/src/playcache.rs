//! Automatic long-term audio cache: a background copy of a track's audio, kept across restarts so
//! a replay never re-fetches it — the thing `downloads.rs` does on purpose, done quietly for every
//! track the user actually listens to, within a capped, evictable budget (default 1 GiB, Settings
//! "audio_cache_limit_mb").
//!
//! Triggered from `AppState::keep_for_later` as soon as a track starts playing, so a skipped one
//! is kept too. A track already
//! downloaded, already cached, or local needs none of this; `resolve` checks this cache right
//! after the `downloads` table and before ever asking YouTube, so a hit plays offline too.

use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use tauri::{Emitter, Manager};

use crate::db::now_secs;
use crate::download::DlError;
use crate::orchestrator::PlaybackData;
use crate::state::AppState;

/// Used when Settings has never set a limit. 1 GiB holds a few hundred average tracks — generous
/// enough to matter on a metered connection, small enough nobody notices it on disk.
const DEFAULT_LIMIT_MB: i64 = 1024;
/// Bound background work retained in memory during a very large listening burst. The cache is
/// opportunistic; if this fills, the oldest pending item is discarded and can be earned again on
/// a future real listen rather than allowing an unbounded VecDeque to grow.
const MAX_PENDING: usize = 256;

struct Pending {
    video_id: String,
    duration_secs: i64,
    /// The track's remote art, so the fetch below can save a local copy beside the audio
    /// (`fetch_thumbnail`) — without this a track played fully offline has audio but no cover.
    thumbnail: Option<String>,
}

/// One track fetches at a time, same as `download.rs`'s worker — but unlike an early version of
/// this module, a track that crosses the threshold while one is already in flight *queues*
/// rather than being dropped. Dropping it meant a real listening session (several real plays in
/// a row, each starting its own fetch window) left the cache holding only the first or second
/// track of the lot, which is most of why it ever looked emptier than a session's worth of
/// listening should.
static QUEUE: Mutex<VecDeque<Pending>> = Mutex::new(VecDeque::new());
static CACHING: AtomicBool = AtomicBool::new(false);

fn cache_dir(state: &AppState) -> PathBuf {
    let dir = state
        .app
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir())
        .join("audio-longcache");
    std::fs::create_dir_all(&dir).ok();
    cleanup_stale_parts(&dir);
    dir
}

/// A failed process can leave a partial cache file behind. Keep recent parts resumable, but do
/// not let abandoned parts consume the long-term cache forever.
fn cleanup_stale_parts(dir: &Path) {
    const MAX_AGE: std::time::Duration = std::time::Duration::from_secs(7 * 24 * 60 * 60);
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

fn limit_bytes(state: &AppState) -> i64 {
    state
        .db
        .get_setting("audio_cache_limit_mb")
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(DEFAULT_LIMIT_MB)
        .max(0)
        .saturating_mul(1024)
        .saturating_mul(1024)
}

/// A cached file's `PlaybackData`, same shape as `download::playback_data` — the path is the
/// "stream", mpv opens it directly, nothing here ever expires on its own (eviction is a separate,
/// explicit step, not an `expires_in_seconds` countdown). `thumbnail` is the row's own local copy
/// (`fetch_thumbnail`), once it has one — without it a track replayed fully offline would have
/// audio but no art, the same gap a `downloads` row closed for itself.
pub fn playback_data(
    video_id: &str,
    path: &str,
    expected_bytes: i64,
    thumbnail: Option<String>,
) -> Result<PlaybackData, ()> {
    let meta = std::fs::metadata(path).map_err(|_| ())?;
    if !meta.is_file() || expected_bytes <= 0 || meta.len() != expected_bytes as u64 {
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
        stream_client: "longcache".to_owned(),
    })
}

/// Called as a track starts playing. Fire-and-forget: this never blocks
/// playback and never reports failure anywhere but the log — missing the cache just means the
/// next play streams like it always did.
pub fn remember(
    state: &Arc<AppState>,
    video_id: &str,
    duration_secs: i64,
    thumbnail: Option<String>,
) {
    if crate::local::is_local_song(video_id) {
        return;
    }
    if state.db.get_download(video_id).is_some_and(|d| d.state == "done") {
        return; // already kept for good, no need for a second copy
    }
    if state.db.get_audio_cache(video_id).is_some() {
        return; // already cached — resolve() touches it, nothing to fetch
    }
    // Written down first, so a fetch that fails or is cut off by quitting is taken up again.
    state.db.put_pending_cache(video_id, duration_secs, thumbnail.as_deref());
    enqueue(state, video_id, duration_secs, thumbnail);
}

/// How many failed fetches, with the network up, before a song is given up on.
const MAX_ATTEMPTS: i64 = 5;

/// Takes up what is still owed from earlier failures and earlier runs.
pub fn resume(state: &Arc<AppState>) {
    if state.db.get_setting("offline_mode").as_deref() == Some("true") {
        return;
    }
    for (video_id, duration_secs, thumbnail) in state.db.pending_cache() {
        if state.db.get_audio_cache(&video_id).is_some()
            || state.db.get_download(&video_id).is_some_and(|d| d.state == "done")
        {
            state.db.delete_pending_cache(&video_id);
        } else {
            enqueue(state, &video_id, duration_secs, thumbnail);
        }
    }
}

fn enqueue(state: &Arc<AppState>, video_id: &str, duration_secs: i64, thumbnail: Option<String>) {
    {
        let mut q = QUEUE.lock().unwrap();
        if q.iter().any(|p| p.video_id == video_id) {
            return; // already queued, not yet its turn
        }
        if q.len() >= MAX_PENDING {
            let dropped = q.pop_front();
            tracing::debug!(
                video_id,
                dropped = dropped.as_ref().map(|p| p.video_id.as_str()).unwrap_or("unknown"),
                "long-term cache queue full; dropping oldest opportunistic item"
            );
        }
        q.push_back(Pending { video_id: video_id.to_owned(), duration_secs, thumbnail });
    }
    spawn_worker_if_idle(state);
}

fn spawn_worker_if_idle(state: &Arc<AppState>) {
    if CACHING.swap(true, Ordering::SeqCst) {
        return;
    }
    let state = state.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            let Some(item) = QUEUE.lock().unwrap().pop_front() else {
                // Close the small race between the final queue check and a new listener
                // crossing the cache threshold. If an item arrived after the check, take
                // ownership of the worker again instead of leaving the queue dormant until
                // another unrelated trigger happens.
                CACHING.store(false, Ordering::SeqCst);
                if !QUEUE.lock().unwrap().is_empty() && !CACHING.swap(true, Ordering::SeqCst) {
                    continue;
                }
                break;
            };
            fetch_one(&state, item).await;
        }
    });
}

async fn fetch_one(state: &Arc<AppState>, item: Pending) {
    // Announced again while its first fetch was in flight.
    if state.db.get_audio_cache(&item.video_id).is_some() {
        state.db.delete_pending_cache(&item.video_id);
        return;
    }
    // Left owed: `resume` takes it up when the network may be used again.
    if state.db.get_setting("offline_mode").as_deref() == Some("true") {
        return;
    }
    let cancel = Arc::new(karaoke::download::Cancel::new());
    let dir = cache_dir(state);
    let mut result =
        crate::download::download_one(state, &item.video_id, item.duration_secs, &cancel, &dir)
            .await;
    if result.is_err() {
        // One more go: it resumes from the `.part` the first attempt left.
        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
        result =
            crate::download::download_one(state, &item.video_id, item.duration_secs, &cancel, &dir)
                .await;
    }
    match result {
        Ok((path, bytes)) => {
            state.db.put_audio_cache(&item.video_id, &path, bytes as i64, now_secs());
            state.db.delete_pending_cache(&item.video_id);
            // Best-effort and separate from the audio's own success, same division as the
            // explicit Downloads queue: a thumbnail that fails to fetch just leaves the track
            // without a local cover, never why the audio itself is dropped from the cache.
            if let Some(url) = item.thumbnail.as_deref() {
                match crate::download::fetch_thumbnail(&item.video_id, &small_cover(url), &dir)
                    .await
                {
                    Ok(local) => state.db.set_audio_cache_thumbnail(&item.video_id, &local),
                    Err(e) => {
                        tracing::debug!(video_id = %item.video_id, error = %e, "long-term cache: thumbnail fetch failed")
                    }
                }
            }
            evict(state);
            // The rows' "plays offline" marks are read again.
            let _ = state.app.emit("downloads-changed", ());
        }
        Err(DlError::Cancelled) => {} // never cancelled from here, kept for the match's sake
        Err(e) => {
            tracing::debug!(video_id = %item.video_id, error = %e, "long-term cache fetch skipped");
            // A dead network says nothing about the song.
            if crate::http::network_reachable().await {
                state.db.failed_pending_cache(&item.video_id, MAX_ATTEMPTS);
            }
        }
    }
}

/// The cover at row size, 10-30 KB rather than the 50-150 KB of the largest one a page lists: a
/// cache holds hundreds. Only Google's image hosts carry the size in the URL (`=w544-h544…`); a
/// video's i.ytimg frame comes in fixed files, of which `mqdefault` is 320x180 with no bars.
pub(crate) fn small_cover(url: &str) -> String {
    if let Some((id, _)) =
        url.strip_prefix("https://i.ytimg.com/vi/").and_then(|r| r.split_once('/'))
    {
        return format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg");
    }
    let sized = url.contains(".googleusercontent.com/") || url.contains(".ggpht.com/");
    match url.rsplit_once('=') {
        Some((base, _)) if sized => format!("{base}=w300-h300-l90-rj"),
        _ => url.to_owned(),
    }
}

/// Drops the oldest-played files until the cache fits the configured limit.
pub fn evict(state: &AppState) {
    for path in state.db.evict_audio_cache_lru(limit_bytes(state)) {
        remove_cached_file_and_cover(&path);
    }
}

/// Settings "Clear caches" + the Storage tab's own clear action.
pub fn clear(state: &AppState) {
    state.db.clear_pending_cache();
    QUEUE.lock().unwrap().clear();
    for path in state.db.clear_audio_cache() {
        remove_cached_file_and_cover(&path);
    }
}

/// Reconcile disposable cache bookkeeping on startup. A cache file can disappear because the user
/// cleared storage outside the app, a filesystem was unplugged, or a prior run was interrupted;
/// do not leave such rows counted toward the limit until that exact track happens to be played.
pub fn reconcile(state: &AppState) {
    let dir = cache_dir(state);
    let mut kept = HashSet::new();
    for (video_id, row) in state.db.audio_cache_entries() {
        let valid = std::fs::metadata(&row.file_path)
            .ok()
            .is_some_and(|m| m.is_file() && row.bytes > 0 && m.len() == row.bytes as u64);
        if !valid {
            state.db.delete_audio_cache(&video_id);
            tracing::debug!(
                video_id,
                "removed invalid long-term cache entry during startup reconciliation"
            );
        } else {
            kept.insert(std::path::PathBuf::from(&row.file_path));
            if let Some(cover) = row.thumbnail {
                kept.insert(std::path::PathBuf::from(cover));
            }
        }
    }
    // This directory belongs exclusively to the disposable long-term cache. Anything final in
    // it that no surviving row references is an orphan from a failed promotion/eviction or a
    // previous version; keep `.part` files for their separate age-based resume cleanup.
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("part") || kept.contains(&path) {
                continue;
            }
            if entry.metadata().ok().is_some_and(|m| m.is_file()) {
                let _ = std::fs::remove_file(path);
            }
        }
    }
    evict(state);
}

/// Audio and its local cover are one cache entry. Older cache rows only have the audio path,
/// while newer rows store the cover beside it as `<video-id>.jpg`; removing the sidecar here
/// keeps eviction and "clear cache" from slowly accumulating orphaned artwork.
fn remove_cached_file_and_cover(path: &str) {
    let audio = Path::new(path);
    let _ = std::fs::remove_file(audio);
    let Some(stem) = audio.file_stem() else { return };
    let Some(parent) = audio.parent() else { return };
    let cover = parent.join(stem).with_extension("jpg");
    let _ = std::fs::remove_file(cover);
}

/// Re-applies the limit after the user lowers it in Settings — otherwise a shrink only takes
/// effect the next time something is cached.
pub fn apply_new_limit(state: &Arc<AppState>) {
    let state = state.clone();
    tauri::async_runtime::spawn(async move { evict(&state) });
}

#[cfg(test)]
mod tests {
    use super::small_cover;

    #[test]
    fn a_cached_cover_is_asked_for_small() {
        let lh3 = "https://lh3.googleusercontent.com/abc_DEF-1=w544-h544-l90-rj";
        assert_eq!(
            small_cover(lh3),
            "https://lh3.googleusercontent.com/abc_DEF-1=w300-h300-l90-rj"
        );
        let video = "https://i.ytimg.com/vi/dQw4w9WgXcQ/hq720.jpg?sqp=-oaymwEXCNAF&rs=AOn4CLB";
        assert_eq!(small_cover(video), "https://i.ytimg.com/vi/dQw4w9WgXcQ/mqdefault.jpg");
        let other = "https://yt3.ggpht.com/no-size-here";
        assert_eq!(small_cover(other), other);
    }
}
