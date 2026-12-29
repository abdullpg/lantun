//! Cached answers: what is shown, what is re-checked and when.

use super::*;

/// The cache row behind what `video_id` shows: its id, its lyrics as stored, and the segments that
/// retime them. Its own row, or for a music video showing the song's lyrics (`on_video`) the
/// song's. Without a segment map the video is on its own timing and keeps its own row.
pub(crate) async fn cached_row(
    state: &AppState,
    video_id: &str,
) -> Option<(String, Lyrics, Vec<innertube::Segment>)> {
    let row = |id: &str| {
        let json = state.db.get_lyrics(id, now_secs(), MISS_TTL_SECS).flatten()?;
        serde_json::from_str::<Lyrics>(&json).ok()
    };
    let own = row(video_id);
    if !own.as_ref().is_some_and(kept_on_video) {
        let twin = state.video_twin(video_id).await.filter(|(_, segments)| !segments.is_empty());
        if let Some((song, segments)) = twin {
            return row(&song).map(|l| (song, l, segments));
        }
    }
    own.map(|l| (video_id.to_owned(), l, Vec::new()))
}

/// A `cached_row` as `get_lyrics` answers it: retimed, decoded and romanized.
pub(crate) fn as_shown(l: Lyrics, segments: &[innertube::Segment]) -> Lyrics {
    let l = if segments.is_empty() { l } else { onto_video(l, segments) };
    let mut l = unsync_flat(decode_cached(l));
    crate::romanize::fill(&mut l);
    l
}

/// One walk per song at a time: the prefetch at play start and the view asking for the same song
/// would otherwise both go down the provider list. The second one in finds the first's cache row.
pub(crate) fn song_lock(video_id: &str) -> std::sync::Arc<tokio::sync::Mutex<()>> {
    type Locks = std::collections::HashMap<String, std::sync::Arc<tokio::sync::Mutex<()>>>;
    static LOCKS: std::sync::LazyLock<std::sync::Mutex<Locks>> =
        std::sync::LazyLock::new(Default::default);
    let mut locks = LOCKS.lock().unwrap();
    locks.retain(|_, lock| std::sync::Arc::strong_count(lock) > 1);
    locks.entry(video_id.to_owned()).or_default().clone()
}

pub(super) async fn cached_or_fetched(state: &AppState, req: LyricsRequest) -> Option<Lyrics> {
    let lock = song_lock(&req.video_id);
    let _one = lock.lock().await;
    let now = now_secs();
    let video_id = req.video_id.clone();

    // Offline mode must be a real no-network path. Read a valid lyric cache before resolving
    // video twins or asking any provider; those checks can otherwise perform metadata requests
    // even when the requested lyrics are already stored locally.
    if state.db.get_setting("offline_mode").as_deref() == Some("true") {
        // `cached_row` reads the queue and the database only: a music video finds its song's row.
        let (_, l, segments) = cached_row(state, &video_id).await?;
        let l = if segments.is_empty() { l } else { onto_video(l, &segments) };
        return Some(unsync_flat(decode_cached(l)));
    }

    let twin = song_of_video(state, &req).await;
    if let Some((cached, at)) = state.db.get_lyrics_row(&video_id, now, MISS_TTL_SECS) {
        let cached = cached.and_then(|json| serde_json::from_str::<Lyrics>(&json).ok());
        let kept = twin.is_none() || cached.as_ref().is_some_and(kept_on_video);
        // Cached before `ask` caught one-cue lyrics (#539): ask the chain again, unless the
        // source was picked by hand, which stays and reads as plain.
        if kept && !cached.as_ref().is_some_and(|l| is_flat(l) && !l.pinned) {
            // Stored before videos were matched to their captions: match it once, where it is.
            if at < FITTED_SINCE && twin.is_none() && state.is_queued_video(&video_id).await {
                if let Some(l) = cached.clone().filter(may_fit) {
                    let l = super::align::fit_video(state, &req, None, l).await;
                    if let Ok(json) = serde_json::to_string(&l) {
                        state.db.put_lyrics(&video_id, Some(&json), now);
                    }
                    return Some(unsync_flat(decode_cached(l)));
                }
            }
            let mut cached = cached;
            if let Some(l) = &mut cached {
                // Kept in the row: the translation is read from there and must agree.
                if super::picking::off_cut(l, req.duration) {
                    if let Ok(json) = serde_json::to_string(l) {
                        state.db.put_lyrics(&video_id, Some(&json), at);
                    }
                }
                refresh_stale(state, &req, l, now - at);
            }
            return cached.map(decode_cached).map(unsync_flat);
        }
    }
    // Known to be down: one quick probe instead of waiting every provider out. Nothing is cached.
    if crate::http::network_down() && !crate::http::network_reachable().await {
        return None;
    }
    let duration = req.duration;
    let (mut lyrics, cache) = match twin {
        Some((song, segments)) => on_video(state, &req, song, &segments).await,
        None => {
            let video = state.is_queued_video(&video_id).await.then(|| req.clone());
            let (lyrics, cache) = fetch(state, req).await;
            // A video YouTube pairs with no song: whatever was found may be timed to the song.
            // Limusic's own and hand-picked ones are left as they are.
            let lyrics = match (video, lyrics) {
                (Some(video), Some(l)) if may_fit(&l) => {
                    Some(super::align::fit_video(state, &video, None, l).await)
                }
                (_, l) => l,
            };
            (lyrics, cache)
        }
    };
    if let Some(l) = &mut lyrics {
        super::picking::off_cut(l, duration);
    }
    if cache != Cache::No {
        let json = lyrics.as_ref().and_then(|l| serde_json::to_string(l).ok());
        // Stamped as nearly expired, so the row is asked again after `FLAKY_MISS_SECS`.
        let at = if cache == Cache::Briefly { now - MISS_TTL_SECS + FLAKY_MISS_SECS } else { now };
        state.db.put_lyrics(&video_id, json.as_deref(), at);
    }
    lyrics
}

/// 2026-12-27 00:00 UTC: rows written from here on were matched when they were stored.
const FITTED_SINCE: i64 = 1_798_329_600;

/// Timed lyrics nobody vouched for may be moved. Limusic's own and hand-picked ones are left.
fn may_fit(l: &Lyrics) -> bool {
    l.synced && !l.pinned && l.provider != "limusic"
}

/// How long an untimed lyric stands before the sources are asked again for a timed one.
pub(super) const RECHECK_PLAIN_SECS: i64 = 3 * 24 * 3600;

/// A song cached with an untimed lyric is walked again now and then, and takes the answer only if
/// it is timed. Never one picked by hand. ("No lyrics" already expires on its own.)
pub async fn upgrade_plain(state: &AppState, req: LyricsRequest) {
    upgrade(state, req, RECHECK_PLAIN_SECS).await
}

pub(super) async fn upgrade(state: &AppState, req: LyricsRequest, age_secs: i64) {
    if state.db.get_setting("offline_mode").as_deref() == Some("true") {
        return;
    }
    let video_id = req.video_id.clone();
    let lock = song_lock(&video_id);
    let _one = lock.lock().await;
    let now = now_secs();
    let Some((Some(json), at)) = state.db.get_lyrics_row(&video_id, now, MISS_TTL_SECS) else {
        return;
    };
    let Ok(old) = serde_json::from_str::<Lyrics>(&json) else { return };
    if old.synced || old.instrumental || old.pinned || now - at < age_secs {
        return;
    }
    // Stamped first: whatever comes back, the next look is days away.
    state.db.touch_lyrics(&video_id, now);
    let (Some(new), _) = fetch(state, req).await else { return };
    if !new.synced {
        return;
    }
    if let Ok(json) = serde_json::to_string(&new) {
        state.db.put_lyrics(&video_id, Some(&json), now);
        let _ = state.app.emit("lyrics-updated", &video_id);
    }
}

/// What a cached lyric is due.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Recheck {
    /// Limusic's own lyric: has its revision moved?
    Revision,
    /// Another source's lyric: does Limusic have the song by now?
    Ask,
}

/// Whether a cached lyric of this age is due a look at Limusic. Never with the Limusic source
/// switched off, and never a pinned one from another source (picked by hand or nudged: the user's,
/// not a cache). Limusic's own is rechecked pinned or not, since an edit is the same lyric, fixed.
/// Another source's lyric asks only where a fresh walk down the list would pick Limusic's
/// word-timed answer over it: Limusic sits above that source, or the lyric is one `fetch` would
/// not have stopped at.
pub(super) fn recheck_due(
    l: &Lyrics,
    age_secs: i64,
    order: &[(&'static str, bool)],
    prefer_words: bool,
) -> Option<Recheck> {
    let at = |id: &str| order.iter().position(|(p, on)| *p == id && *on);
    let limusic = at("limusic")?;
    if l.provider == "limusic" {
        return (age_secs > RECHECK_LIMUSIC_SECS).then_some(Recheck::Revision);
    }
    if l.pinned {
        return None;
    }
    let wins = !settles(l, prefer_words) || at(&l.provider).map_or(true, |p| limusic < p);
    (wins && age_secs > RECHECK_OTHER_SECS).then_some(Recheck::Ask)
}

/// Bring a cached lyric up to date behind the answer that just went to the screen: one request
/// to Limusic, in the background, and `lyrics-updated` when what it holds differs.
pub(super) fn refresh_stale(state: &AppState, req: &LyricsRequest, cached: &Lyrics, age_secs: i64) {
    if req.searched || !limusic_has_ids_like(&req.video_id) {
        return;
    }
    let order = provider_order(state.db.get_setting("lyrics_providers").as_deref());
    let prefer_words = state.db.get_setting("lyrics_prefer_words").as_deref() != Some("false");
    let Some(kind) = recheck_due(cached, age_secs, &order, prefer_words) else { return };
    // Stamped before the request leaves, not when it answers: every lyrics view asks for the song
    // on its own, and the second one must find nothing due. It also makes this one request per
    // song per day at most, whatever the answer.
    state.db.touch_lyrics(&req.video_id, now_secs());
    // Limusic's own lyric is asked about where it is filed, which needs no name; anything else
    // asks whether Limusic has the song now, under this id or another upload of it.
    let (ask_id, name) = match (kind, &cached.limusic_id) {
        (Recheck::Revision, Some(filed)) => (filed.clone(), Vec::new()),
        _ => (req.video_id.clone(), limusic_name(req)),
    };
    let (app, id, old) = (state.app.clone(), req.video_id.clone(), cached.clone());
    tauri::async_runtime::spawn(async move {
        let known = old.revision.filter(|_| kind == Recheck::Revision);
        let answer = limusic_fetch(&ask_id, &name, known).await.map_err(|e| e.to_string());
        if let Err(e) = &answer {
            tracing::debug!(error = %e, "lyrics: Limusic recheck failed");
        }
        let state = app.state::<Arc<AppState>>();
        if apply_recheck(&state.db, &id, kind, &old, answer, now_secs()) {
            tracing::debug!(video_id = %id, "lyrics: cached lyric replaced");
            let _ = app.emit("lyrics-updated", &id);
        }
    });
}

/// What `refresh_stale`'s request means for the cache. True when the lyrics on screen are no
/// longer what the cache holds, so the views should ask again.
pub(super) fn apply_recheck(
    db: &Db,
    video_id: &str,
    kind: Recheck,
    old: &Lyrics,
    answer: Result<Fresh, String>,
    now: i64,
) -> bool {
    // Pinned, nudged, replaced or cleared while the request was away: not the row that was due.
    let row = db
        .get_lyrics(video_id, now, MISS_TTL_SECS)
        .flatten()
        .and_then(|json| serde_json::from_str::<Lyrics>(&json).ok());
    if !row.is_some_and(|r| {
        (r.pinned, r.offset_ms, &r.provider, r.revision)
            == (old.pinned, old.offset_ms, &old.provider, old.revision)
    }) {
        return false;
    }
    match answer {
        Err(_) => {
            // Offline is not "Limusic doesn't have it": a week is too long to wait on that.
            if kind == Recheck::Ask {
                db.touch_lyrics(video_id, now - RECHECK_OTHER_SECS + RECHECK_LIMUSIC_SECS);
            }
            false
        }
        Ok(Fresh::Same) => false,
        // A reviewer took Limusic's lyric down: the next look walks the list again.
        Ok(Fresh::Gone) if kind == Recheck::Revision => {
            db.delete_lyrics(video_id);
            true
        }
        Ok(Fresh::Gone) => false,
        Ok(Fresh::New(new)) => {
            let mut new =
                Lyrics { provider: "limusic".into(), pinned: old.pinned, ..unsync_flat(new) };
            // A nudge was against the old timing: re-timed lines drop it.
            if new.lines == old.lines {
                new.offset_ms = old.offset_ms;
            }
            // A rename shows too: the credit is read when the service answers.
            let changed =
                new.lines != old.lines || new.source != old.source || new.authors != old.authors;
            if let Ok(json) = serde_json::to_string(&new) {
                db.put_lyrics(video_id, Some(&json), now);
            }
            changed
        }
    }
}

pub(super) fn from_saved(json: &str) -> Option<Lyrics> {
    serde_json::from_str::<Lyrics>(json).ok().map(decode_cached).map(unsync_flat)
}

/// Synced lyrics whose lines all share one cue: plain text dressed as synced (#539). LyricsPlus
/// sends some of Apple's untimed lyrics with every line at 0, and any LRC can stamp each line
/// `[00:00.00]`. Shown as synced the panel never scrolls and the last line stays lit, and `fetch`
/// stops at the first synced answer, so a provider with real timings below it is never asked.
/// Word starts count as cues, so a single word-timed line keeps its sweep.
pub(super) fn is_flat(l: &Lyrics) -> bool {
    let mut cues = l
        .lines
        .iter()
        .flat_map(|l| l.time_ms.into_iter().chain(l.words.iter().flatten().map(|w| w.start_ms)));
    let first = cues.next();
    l.synced && cues.all(|c| Some(c) == first)
}

/// Flat lyrics as plain. Applied in `ask`, where every provider's answer passes: LRCLIB and
/// YouTube declare `synced` themselves rather than going through `from_parsed`.
/// Lyrics cached before TTML entities were decoded (#695) keep `&apos;` forever otherwise.
pub(super) fn decode_cached(mut l: Lyrics) -> Lyrics {
    let fix = |t: &mut String| {
        if t.contains('&') {
            *t = decode_xml_entities(t);
        }
    };
    for line in &mut l.lines {
        fix(&mut line.text);
        if let Some(t) = &mut line.translation {
            *t = crate::translate::unecho(&line.text, t).to_owned();
        }
        line.romanized.as_mut().map(fix);
        for w in line.words.iter_mut().chain(line.romanized_words.iter_mut()).flatten() {
            fix(&mut w.text);
        }
    }
    l
}

pub(super) fn unsync_flat(mut l: Lyrics) -> Lyrics {
    if is_flat(&l) {
        l.synced = false;
        for line in &mut l.lines {
            line.time_ms = None;
            line.end_time_ms = None;
            line.words = None;
            line.romanized_words = None;
        }
    }
    l
}
