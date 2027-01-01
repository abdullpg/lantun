//! Previewing and picking a source by hand, and songs that live on a video.

use super::*;

/// What the source picker reads as "nothing saved for this source", with no network to ask.
pub(super) const NOT_SAVED: &str = "not_saved";

/// One provider on its own. Its answer is saved beside the song's lyrics, and read back when the
/// network can't be asked. A typed search is about another name, and is neither.
pub(super) async fn preview(
    state: &AppState,
    req: LyricsRequest,
    id: &str,
) -> Result<Option<Lyrics>, String> {
    let (video_id, keep) = (req.video_id.clone(), !req.searched);
    let saved = || {
        let rows = keep.then(|| state.db.lyrics_sources(&video_id)).unwrap_or_default();
        let (_, json) = rows.into_iter().find(|(p, _)| p == id)?;
        Some(json.and_then(|j| from_saved(&j)))
    };
    let offline = state.db.get_setting("offline_mode").as_deref() == Some("true")
        || (crate::http::network_down() && !crate::http::network_reachable().await);
    if offline {
        return saved().ok_or_else(|| NOT_SAVED.into());
    }
    match preview_live(state, req, id).await {
        Ok(hit) => {
            if keep {
                save_source(&state.db, &video_id, id, hit.as_ref());
            }
            Ok(hit)
        }
        // A failed ask is often the first sign the connection dropped: then nothing is wrong with
        // the source, there is just nothing saved from it.
        Err(e) => match saved() {
            Some(hit) => Ok(hit),
            None if !crate::http::network_reachable().await => Err(NOT_SAVED.into()),
            None => Err(e),
        },
    }
}

pub(super) fn save_source(db: &Db, video_id: &str, provider: &str, lyrics: Option<&Lyrics>) {
    let json = lyrics.and_then(|l| serde_json::to_string(l).ok());
    db.put_lyrics_source(video_id, provider, json.as_deref(), now_secs());
}

/// Whatever an installed plugin found, read by the app's own parsers.
pub(super) async fn plugins_get(
    state: &AppState,
    req: &LyricsRequest,
) -> Result<Option<Lyrics>, String> {
    let track = lantun_plugin_api::Track {
        id: req.video_id.clone(),
        title: req.title.clone(),
        artist: req.artists.clone(),
        album: req.album.clone(),
    };
    let found = crate::plugins::events::find_lyrics(state, track, req.duration).await?;
    Ok(found.into_iter().filter_map(plugin_lyrics).max_by_key(word_timed))
}

pub(super) fn plugin_lyrics(found: lantun_plugin_api::FoundLyrics) -> Option<Lyrics> {
    let source = if found.source.trim().is_empty() { "Plugin" } else { found.source.trim() };
    match found.format.as_str() {
        "plain" => plain_from_text(Some(&found.text), source),
        "yrc" => from_parsed(source, parse_yrc(&found.text)),
        _ => from_parsed(source, parse_lrc_or_ttml(&found.text)),
    }
}

/// `next()` only when that provider needs it (YouTube's browseId) or the length is unknown: the
/// picker previews every provider at once, and they'd all ask.
pub(super) async fn preview_live(
    state: &AppState,
    req: LyricsRequest,
    id: &str,
) -> Result<Option<Lyrics>, String> {
    let Some((song, segments)) = song_of_video(state, &req).await else {
        return preview_as(state, req, id).await;
    };
    // What `on_video` shows from this source, or the video's own when the song has none.
    if id == "limusic" {
        if let Some(own) = video_own(&req).await {
            return Ok(Some(own));
        }
    }
    match preview_as(state, song, id).await? {
        Some(l) => Ok(Some(onto_video(l, &segments))),
        None => preview_as(state, req, id).await,
    }
}

pub(super) async fn preview_as(
    state: &AppState,
    mut req: LyricsRequest,
    id: &str,
) -> Result<Option<Lyrics>, String> {
    let next = if id == "youtube" || req.duration.is_none() {
        resolve(state, &mut req).await
    } else {
        Ok(None)
    };
    ask(id, state, &req, &next).await
}

/// `next()` for the track, filling in what the request lacks. It carries the lyrics browseId AND,
/// via its seed item, the exact length of the cut this videoId plays. The queue item often has no
/// duration (card plays; stream-cache replays skip /player entirely), and duration is what keeps
/// the fuzzy providers from matching a differently-timed cut, so resolve it here where it's always
/// available. Same for the album: a play from search has none, and LRCLIB's exact match keys on it.
///
/// `Ok(None)` for a local file: its duration came off the file itself, and YouTube has nothing for
/// it. `Err` when `next()` failed, which is not the same as YouTube having no lyrics.
pub(super) async fn resolve(
    state: &AppState,
    req: &mut LyricsRequest,
) -> Result<Option<NextResult>, String> {
    if crate::local::is_local_song(&req.video_id) {
        return Ok(None);
    }
    let client = state.clients.get(innertube::METADATA_CLIENT).ok_or("no metadata client")?;
    let next = state.it.next(client, Some(&req.video_id), None).await.map_err(|e| e.to_string())?;
    let seed = next.items.iter().find(|i| i.video_id == req.video_id);
    if req.duration.is_none() {
        req.duration = seed.and_then(|i| duration_str_secs(i.duration.as_deref()?));
    }
    if req.album.is_none() {
        req.album = seed.and_then(|i| i.album.clone());
    }
    Ok(Some(next))
}

/// Ask one provider. Its lyrics come back tagged with its id. `Err` is transport trouble (or an
/// answer we couldn't read), never "no lyrics", so it can't cache a miss.
pub(super) async fn ask(
    id: &str,
    state: &AppState,
    req: &LyricsRequest,
    next: &Result<Option<NextResult>, String>,
) -> Result<Option<Lyrics>, String> {
    let e = |e: reqwest::Error| e.to_string();
    let hit = match id {
        "limusic" => limusic_get(req).await.map_err(e),
        "unison" => unison_get(req).await.map_err(e),
        "lyricsplus" => lyricsplus_get(req).await.map_err(e),
        "lrcred" => lrcred_get(req).await.map_err(e),
        "lrclib" => lrclib(req).await.map_err(e),
        "youtube" => youtube_get(state, next).await,
        "netease" => netease_get(req).await.map_err(e),
        "qq" => qqmusic_get(req).await.map_err(e),
        "kugou" => kugou_get(req).await.map_err(e),
        "genius" => genius_get(req).await.map_err(e),
        "lyricsovh" => lyricsovh_get(req).await.map_err(e),
        "plugins" => plugins_get(state, req).await,
        "lrcmux" => lrcmux_get(req).await.map_err(e),
        _ => Ok(None),
    }?;
    Ok(hit.map(|l| Lyrics { provider: id.to_owned(), ..unsync_flat(l) }))
}

/// A music video paired with a song (#767): a Limusic lyric synced on the video itself, else the
/// song's lyrics moved onto the video's timing. Limusic can't match the two by name, their lengths
/// differ, and any other source's lines are the song's, early by the video's intro. Only the
/// video's own lyric is kept under it: the song's is moved again every time, so it follows the
/// song's cache, its daily check, picks and nudges.
pub(super) async fn on_video(
    state: &AppState,
    req: &LyricsRequest,
    song: LyricsRequest,
    segments: &[innertube::Segment],
) -> (Option<Lyrics>, Cache) {
    if limusic_on(state) {
        if let Some(own) = video_own(req).await {
            return (Some(own), Cache::Yes);
        }
    }
    let asked = song.clone();
    let song = Box::pin(cached_or_fetched(state, song)).await;
    // Without a segment map (YouTube pairs some only on the album page) the copy keeps the song's
    // timing. It is cached under the video so a nudge there has a row of its own (`set_offset`).
    let cache = if song.is_some() && segments.is_empty() { Cache::Yes } else { Cache::No };
    let song = match song {
        Some(l) if segments.is_empty() && l.synced => {
            Some(super::align::fit_video(state, req, Some(asked), l).await)
        }
        other => other.map(|l| onto_video(l, segments)),
    };
    (song, cache)
}

/// A Limusic lyric synced on this video itself, asked for by id alone: by name the service could
/// answer with the song, which is timed to the song.
pub(super) async fn video_own(req: &LyricsRequest) -> Option<Lyrics> {
    match limusic_fetch(&req.video_id, &[], None).await {
        Ok(Fresh::New(l)) => Some(Lyrics { provider: "limusic".into(), ..unsync_flat(l) }),
        _ => None,
    }
}

/// What a music video's cache row may hold and still be shown: its own Limusic lyric, or a source
/// picked or nudged for it. Anything else was found for the video alone, before its song was known.
pub(super) fn kept_on_video(l: &Lyrics) -> bool {
    l.pinned || l.limusic_id.is_some()
}

/// The song a queued music video is the other version of, asked for by the video's name with its
/// own length left to `resolve`, and the segments onto the video's timing. `None` for anything else.
pub(super) async fn song_of_video(
    state: &AppState,
    req: &LyricsRequest,
) -> Option<(LyricsRequest, Vec<innertube::Segment>)> {
    if req.searched {
        return None;
    }
    let (video_id, segments) = state.video_twin(&req.video_id).await?;
    let song = LyricsRequest {
        video_id,
        title: req.title.clone(),
        artists: req.artists.clone(),
        album: req.album.clone(),
        duration: None,
        searched: false,
    };
    Some((song, segments))
}

/// The song's lyrics on its music video: every time moved through YouTube's segment map, the one
/// the Song/Video switch lands by. No longer the service's lyric as filed, so votes, reports and
/// edits on the video are the video's own (`filed_id`).
pub(super) fn onto_video(l: Lyrics, segments: &[innertube::Segment]) -> Lyrics {
    retime(l, |ms| {
        (crate::state::twin_position(ms as f64 / 1000.0, segments) * 1000.0).round() as u64
    })
}

/// Every time in the lyrics moved through `at`.
pub(super) fn retime(mut l: Lyrics, at: impl Fn(u64) -> u64) -> Lyrics {
    for line in &mut l.lines {
        line.time_ms = line.time_ms.map(&at);
        line.end_time_ms = line.end_time_ms.map(&at);
        for w in line.words.iter_mut().chain(line.romanized_words.iter_mut()).flatten() {
            (w.start_ms, w.end_ms) = (at(w.start_ms), at(w.end_ms));
        }
    }
    Lyrics { limusic_id: None, revision: None, ..l }
}
