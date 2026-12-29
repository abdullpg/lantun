//! Keeping lyrics for songs stored on this machine.

use super::*;

/// Songs in a row that got no answer before a pass gives up: the network is down.
pub(super) const GIVE_UP_AFTER: u32 = 5;

pub(super) static KEEPING: AtomicBool = AtomicBool::new(false);

/// Set by "save everything for offline": the running pass, or the next, takes every song the app
/// knows and looks again for timed lyrics where only untimed ones are stored.
pub(super) static EVERYTHING: AtomicBool = AtomicBool::new(false);

pub fn keep_everything(state: &Arc<AppState>) {
    EVERYTHING.store(true, Ordering::SeqCst);
    keep_offline(state);
}

/// Whether a `keep_offline` pass is running.
pub fn keeping() -> bool {
    KEEPING.load(Ordering::SeqCst)
}

/// Stores the lyrics of every song kept on disk (downloads and the long-term cache), one at a time
/// in the background, so they are there with no network. Safe to call at any time: a second call
/// while a pass runs does nothing, and the running one picks up songs kept since it started.
pub fn keep_offline(state: &Arc<AppState>) {
    let offline = |s: &AppState| s.db.get_setting("offline_mode").as_deref() == Some("true");
    if offline(state) || KEEPING.swap(true, Ordering::SeqCst) {
        return;
    }
    let state = state.clone();
    tauri::async_runtime::spawn(async move {
        let mut tried = HashSet::new();
        let mut sourced = HashSet::new();
        let mut unanswered = 0;
        while !offline(&state) && unanswered < GIVE_UP_AFTER {
            let everything = EVERYTHING.load(Ordering::SeqCst);
            let wanted = state.db.offline_lyrics(now_secs(), MISS_TTL_SECS, everything);
            let Some(w) = wanted.into_iter().find(|w| !tried.contains(&w.video_id)) else {
                // Every kept song has its lyrics: now each download gets every source's answer.
                match save_next_download(&state, &mut sourced).await {
                    Some(answered) => {
                        unanswered = if answered { 0 } else { unanswered + 1 };
                        continue;
                    }
                    None => break,
                }
            };
            tried.insert(w.video_id.clone());
            let req = offline_request(w);
            let video_id = req.video_id.clone();
            let song = crate::translate::SongInfo::new(
                &req.title,
                &req.artists,
                req.album.as_deref(),
                None,
            );
            let again = everything.then(|| req.clone());
            let found = cached_or_fetched(&state, req).await.is_some();
            if let Some(again) = again {
                upgrade(&state, again, 0).await;
            }
            // No row written: every provider errored.
            let stored = state.db.get_lyrics_row(&video_id, now_secs(), MISS_TTL_SECS).is_some();
            unanswered = if stored || found { 0 } else { unanswered + 1 };
            if found {
                if state.db.get_setting("lyrics_translate").as_deref() == Some("true") {
                    let _ =
                        crate::translate::translate_cached_lyrics(&state, &video_id, Some(song))
                            .await;
                }
                let _ = state.app.emit("lyrics-updated", &video_id);
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        EVERYTHING.store(false, Ordering::SeqCst);
        KEEPING.store(false, Ordering::SeqCst);
    });
}

pub(super) fn offline_request(w: crate::db::WantedLyrics) -> LyricsRequest {
    LyricsRequest {
        video_id: w.video_id,
        duration: w
            .duration_secs
            .map(|s| s as f64)
            .or_else(|| duration_str_secs(w.clock.as_deref()?)),
        title: w.title,
        artists: w.artists,
        album: w.album,
        searched: false,
    }
}

/// Asks every switched-on source not saved yet about the next download, so the source picker can
/// switch between them with no network, then moves the song to the best of them. `None` when no
/// download is left, else whether any source answered.
// ponytail: downloads only. Every known song times every source is thousands of requests to free
// services; widen it if the long-term cache turns out to need it too.
pub(super) async fn save_next_download(
    state: &AppState,
    sourced: &mut HashSet<String>,
) -> Option<bool> {
    let downloaded: HashSet<String> = state
        .db
        .list_downloads()
        .into_iter()
        .filter(|d| d.state == "done")
        .map(|d| d.video_id)
        .collect();
    let order: Vec<&str> = provider_order(state.db.get_setting("lyrics_providers").as_deref())
        .into_iter()
        .filter_map(|(id, on)| on.then_some(id))
        .collect();
    let missing = |video_id: &str| {
        let saved = state.db.lyrics_sources(video_id);
        order.iter().copied().filter(|id| !saved.iter().any(|(p, _)| p == id)).collect::<Vec<_>>()
    };
    // Songs a source failed on: asked again after a restart, not on every pass.
    static FLAKY: std::sync::LazyLock<std::sync::Mutex<HashSet<String>>> =
        std::sync::LazyLock::new(Default::default);
    let w = state.db.offline_lyrics(now_secs(), MISS_TTL_SECS, true).into_iter().find(|w| {
        downloaded.contains(&w.video_id)
            && !sourced.contains(&w.video_id)
            && !FLAKY.lock().unwrap().contains(&w.video_id)
            && !missing(&w.video_id).is_empty()
    })?;
    sourced.insert(w.video_id.clone());
    let req = offline_request(w);
    let mut answered = false;
    for id in missing(&req.video_id) {
        let asked = tokio::time::timeout(PROVIDER_BUDGET, preview(state, req.clone(), id)).await;
        answered |= matches!(asked, Ok(Ok(_)));
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    if answered && !missing(&req.video_id).is_empty() {
        FLAKY.lock().unwrap().insert(req.video_id.clone());
    }
    best_saved(state, &req, &order).await;
    Some(answered)
}

/// Moves a song to the best of its saved sources. Never a pick made by hand.
pub(super) async fn best_saved(state: &AppState, req: &LyricsRequest, order: &[&str]) {
    let lock = song_lock(&req.video_id);
    let _one = lock.lock().await;
    let current = state
        .db
        .get_lyrics(&req.video_id, now_secs(), MISS_TTL_SECS)
        .flatten()
        .and_then(|json| from_saved(&json));
    if current.as_ref().is_some_and(|l| l.pinned) {
        return;
    }
    let mut saved = state.db.lyrics_sources(&req.video_id);
    saved.sort_by_key(|(p, _)| order.iter().position(|id| id == p).unwrap_or(order.len()));
    let answers: Vec<Lyrics> = saved
        .into_iter()
        .filter_map(|(_, json)| from_saved(&json?))
        .filter(|l| (l.synced || l.instrumental) && !overruns(l, req.duration))
        .collect();
    let prefer_words = state.db.get_setting("lyrics_prefer_words").as_deref() != Some("false");
    let Some(best) = pick_best(&answers, req.duration, prefer_words) else { return };
    let best = &answers[best];
    if current.as_ref().is_some_and(|c| c.provider == best.provider) {
        return;
    }
    if let Ok(json) = serde_json::to_string(best) {
        state.db.put_lyrics(&req.video_id, Some(&json), now_secs());
        let _ = state.app.emit("lyrics-updated", &req.video_id);
    }
}
