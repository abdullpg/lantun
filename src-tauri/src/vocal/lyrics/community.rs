//! The Limusic community lyrics database.

use super::*;

/// Limusic Lyrics (`lyrics.limusic.app`): our own word-timed lyrics, filed by video id. `origin`
/// says where a lyric came from; the ones mirrored from another provider keep its name in `via`,
/// shown in the source picker, since Unison's licence (ODbL) asks for attribution. Its lines carry
/// the singer (`agent`) and background vocals (`bg`), which the lyrics view draws (`lyricvoices.ts`).
pub(super) const LIMUSIC_URL: &str = "https://lyrics.limusic.app";

/// Answers are read in the user's order, so while Limusic is first a stalled request holds back
/// lyrics another source already has. A hit or a miss comes off Cloudflare's edge in well under a
/// second; past this the walk moves on, which costs nothing but this one answer.
pub(super) const LIMUSIC_TIMEOUT: Duration = Duration::from_secs(2);

/// `LIMUSIC_LYRICS_URL` points a dev build at a local or staging server.
pub(crate) fn limusic_root() -> String {
    std::env::var("LIMUSIC_LYRICS_URL").unwrap_or_else(|_| LIMUSIC_URL.into())
}

#[derive(Debug, Default, Deserialize)]
pub(crate) struct LimusicAnswer {
    /// Kept a string: a value a newer server adds must not fail the parse.
    #[serde(default)]
    pub origin: String,
    #[serde(default)]
    pub revision: Option<i64>,
    /// Handles, for `origin: "community"` only.
    #[serde(default)]
    pub authors: Vec<String>,
    pub lines: Vec<LyricLine>,
    /// The id the lyric is filed under, which is another upload's when the song's own had none.
    #[serde(default)]
    pub video_id: String,
    /// Absent from a lyric that names no singer, and from a server from before names.
    #[serde(default)]
    pub singers: BTreeMap<String, String>,
    /// A contributor marked the song as having no lyrics; `lines` is empty then.
    #[serde(default)]
    pub instrumental: bool,
}

/// What Limusic says about a song.
#[derive(Debug)]
pub(super) enum Fresh {
    /// Still the revision that was named (a 304).
    Same,
    /// No lyric for the song.
    Gone,
    New(Lyrics),
}

/// A song the server can know: not a local file, and an id that can go into the path as it is.
pub(super) fn limusic_has_ids_like(id: &str) -> bool {
    !id.is_empty()
        && id.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c))
        && !crate::local::is_local_song(id)
}

/// The song's name, which lets Limusic answer with another upload's lyric when this id has none:
/// title, artist and length, or nothing while the length is unknown (it could be any version).
/// The length is whole seconds, so every listener's request is the same edge-cached URL.
pub(super) fn limusic_name(req: &LyricsRequest) -> Vec<(&'static str, String)> {
    match req.duration.filter(|d| d.is_finite() && *d > 0.0) {
        Some(d) => vec![
            ("title", req.title.trim().to_owned()),
            ("artist", req.artists.trim().to_owned()),
            ("duration", d.round().to_string()),
        ],
        None => Vec::new(),
    }
}

/// The id Limusic files the song's lyric under (`Lyrics::limusic_id`), from the cached lyric, or the
/// song's own. What votes, reports and the editor send, so they reach the lyric on screen.
pub(crate) fn filed_id(state: &AppState, video_id: &str) -> String {
    state
        .db
        .get_lyrics(video_id, now_secs(), MISS_TTL_SECS)
        .flatten()
        .and_then(|json| serde_json::from_str::<Lyrics>(&json).ok())
        .and_then(|l| l.limusic_id)
        .unwrap_or_else(|| video_id.to_owned())
}

/// By video id, falling back to the song's name: a typed search or a local file has neither that
/// the server knows.
pub(super) async fn limusic_get(req: &LyricsRequest) -> Result<Option<Lyrics>, reqwest::Error> {
    if req.searched || !limusic_has_ids_like(&req.video_id) {
        return Ok(None);
    }
    Ok(match limusic_fetch(&req.video_id, &limusic_name(req), None).await? {
        Fresh::New(l) => Some(l),
        Fresh::Same | Fresh::Gone => None,
    })
}

/// The song's lyric, or with `known` (the revision the cache holds) only whether it moved: the
/// revision is the answer's ETag, so an unchanged lyric costs a 304 off Cloudflare's edge.
pub(super) async fn limusic_fetch(
    id: &str,
    name: &[(&str, String)],
    known: Option<i64>,
) -> Result<Fresh, reqwest::Error> {
    let mut rb = crate::http::client()
        .get(format!("{}/v1/lyrics/{id}", limusic_root().trim_end_matches('/')))
        .query(name)
        .header("User-Agent", LRCLIB_UA)
        .timeout(LIMUSIC_TIMEOUT);
    if let Some(revision) = known {
        rb = rb.header("If-None-Match", format!("\"{revision}\""));
    }
    let resp = rb.send().await?;
    match resp.status() {
        reqwest::StatusCode::NOT_FOUND => Ok(Fresh::Gone),
        reqwest::StatusCode::NOT_MODIFIED => Ok(Fresh::Same),
        _ => {
            let mut answer: LimusicAnswer = resp.error_for_status()?.json().await?;
            // A server from before the fallback doesn't name it: then it is the id asked.
            let filed = match std::mem::take(&mut answer.video_id) {
                v if v.is_empty() => id.to_owned(),
                v => v,
            };
            let lyrics = limusic_to_lyrics(answer).map(|l| Lyrics { limusic_id: Some(filed), ..l });
            Ok(lyrics.map_or(Fresh::Gone, Fresh::New))
        }
    }
}

pub(crate) fn limusic_to_lyrics(a: LimusicAnswer) -> Option<Lyrics> {
    let via = matches!(a.origin.as_str(), "unison" | "boidu" | "lyricsplus")
        .then(|| provider_name(&a.origin).to_string());
    // The service sends five at most; no more than that is ever kept or shown.
    let authors = a.authors.into_iter().filter(|h| !h.trim().is_empty()).take(5).collect();
    let singers = a.singers;
    // Instrumental settles the walk, so the providers below never put another song's words on it.
    let parsed = match a.instrumental {
        true => Lyrics { source: "Limusic".into(), instrumental: true, ..Default::default() },
        false => from_parsed("Limusic", a.lines)?,
    };
    Some(Lyrics { revision: a.revision, authors, via, singers, ..parsed })
}

/// The Limusic source is switched on in Settings.
pub(super) fn limusic_on(state: &AppState) -> bool {
    let order = provider_order(state.db.get_setting("lyrics_providers").as_deref());
    order.iter().any(|(id, on)| *id == "limusic" && *on)
}

/// Whether to tell Limusic about lyrics we just got from a provider it mirrors. Word-timed only,
/// which is all it stores; never for a search (not the video's own lyrics) or a local file; and
/// not when the user has switched the Limusic source off, which is the off switch.
pub(super) fn hint_due(l: &Lyrics, limusic_on: bool, req: &LyricsRequest) -> bool {
    matches!(l.provider.as_str(), "unison" | "lyricsplus")
        && word_timed(l)
        && limusic_on
        && !req.searched
        && !crate::local::is_local_song(&req.video_id)
}

/// Fire and forget: one small POST per song per install (the hit is cached after), the answer is
/// ignored and a failure is only logged. It never holds up the lyrics.
pub(super) fn send_hint(state: &AppState, req: &LyricsRequest, l: &Lyrics) {
    if !hint_due(l, limusic_on(state), req) {
        return;
    }
    let mut body = serde_json::json!({
        "video_id": req.video_id,
        "provider": l.provider,
        "title": req.title,
        "artist": req.artists,
    });
    if let Some(album) = req.album.as_deref().filter(|a| !a.is_empty()) {
        body["album"] = album.into();
    }
    if let Some(d) = req.duration.filter(|d| *d > 0.0) {
        body["duration"] = d.into();
    }
    let url = format!("{}/v1/hints", limusic_root().trim_end_matches('/'));
    tauri::async_runtime::spawn(async move {
        let sent = crate::http::client()
            .post(url)
            .header("User-Agent", LRCLIB_UA)
            .timeout(Duration::from_secs(8))
            .json(&body)
            .send()
            .await;
        if let Err(e) = sent {
            tracing::debug!(error = %e, "lyrics: Limusic hint failed");
        }
    });
}
