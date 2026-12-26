//! LRCLIB and LrcRed.

use super::*;

// --- LRCLIB (https://lrclib.net/docs) -------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LrclibTrack {
    #[serde(default)]
    instrumental: bool,
    #[serde(default)]
    plain_lyrics: Option<String>,
    #[serde(default)]
    synced_lyrics: Option<String>,
    #[serde(default)]
    duration: Option<f64>,
}

impl LrclibTrack {
    pub(super) fn has_synced(&self) -> bool {
        self.synced_lyrics.as_deref().is_some_and(|s| !s.trim().is_empty())
    }
}

/// LRCLIB asks integrations to identify themselves via User-Agent.
pub(crate) const LRCLIB_UA: &str =
    concat!("Lantun v", env!("CARGO_PKG_VERSION"), " (https://github.com/abdullpg/lantun)");

/// A GET to LRCLIB, carrying the two things this API wants from us: who we are, and a bound on how
/// long we will wait. Both used to be baked into a client of our own.
pub(super) fn get(url: String) -> reqwest::RequestBuilder {
    crate::http::client().get(url).header("User-Agent", LRCLIB_UA).timeout(Duration::from_secs(15))
}

/// LRCLIB as one provider: the exact match, then the fuzzy search for synced lyrics, then whichever
/// plain text either found. Transport trouble only when both requests failed.
pub(super) async fn lrclib(req: &LyricsRequest) -> Result<Option<Lyrics>, reqwest::Error> {
    let exact = lrclib_get(req).await;
    if let Ok(Some(l)) = exact.as_ref().map(|t| t.as_ref().and_then(lrclib_to_lyrics)) {
        if l.synced || l.instrumental {
            return Ok(Some(l));
        }
    }
    let searched = lrclib_search(req).await;
    if let Ok(Some(l)) = searched.as_ref().map(|t| t.as_ref().and_then(lrclib_to_lyrics)) {
        if l.synced {
            return Ok(Some(l));
        }
    }
    let plain = |r: &Result<Option<LrclibTrack>, reqwest::Error>| match r {
        Ok(Some(t)) => lrclib_to_lyrics(t),
        _ => None,
    };
    match (exact, searched) {
        (Err(e), Err(_)) => Err(e),
        (exact, searched) => Ok(plain(&exact).or_else(|| plain(&searched))),
    }
}

/// `/api/get`: exact signature match. `Ok(None)` = definitive "not in LRCLIB" (404);
/// `Err` = transport trouble (don't cache a negative off it).
pub(super) async fn lrclib_get(req: &LyricsRequest) -> Result<Option<LrclibTrack>, reqwest::Error> {
    let mut q: Vec<(&str, String)> =
        vec![("track_name", req.title.clone()), ("artist_name", req.artists.clone())];
    if let Some(album) = &req.album {
        q.push(("album_name", album.clone()));
    }
    if let Some(d) = req.duration.filter(|d| *d > 0.0) {
        q.push(("duration", format!("{}", d.round() as i64)));
    }
    let resp = get(format!("{LRCLIB_ROOT}/get")).query(&q).send().await?;
    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    Ok(Some(resp.error_for_status()?.json().await?))
}

/// `/api/search`: fuzzy fallback. The title and artist fields first, then free text when those find
/// nothing synced (#329): the tidied title with the artist, then without. Free text wants every
/// word to match, so one stray word sinks it, and YouTube supplies plenty. A lyric video arrives as
/// "Bad Apple／ Lizz Robinett (English Cover) | Lyrics/Lyric Video [English]" with the uploading
/// channel ("Lyrics Radio") as the artist; only the bare "Bad Apple／ Lizz Robinett" finds it. An
/// artist in native script (容祖兒) also misses the synced copies filed under the romanized name.
/// Free text only with a known length: it is the looser match, and the ±5s window is what keeps it
/// on the right song.
pub(super) async fn lrclib_search(
    req: &LyricsRequest,
) -> Result<Option<LrclibTrack>, reqwest::Error> {
    let fields = [("track_name", req.title.as_str()), ("artist_name", req.artists.as_str())];
    let mut hit = lrclib_search_by(req, &fields).await?;
    let title = search_title(&req.title);
    if hit.as_ref().is_some_and(LrclibTrack::has_synced)
        || req.duration.is_none_or(|d| d <= 0.0)
        || title.is_empty()
    {
        return Ok(hit);
    }
    for q in [format!("{title} {}", req.artists), title] {
        match lrclib_search_by(req, &[("q", q.as_str())]).await {
            Ok(Some(t)) if t.has_synced() => return Ok(Some(t)),
            Ok(free) => hit = hit.or(free),
            Err(_) => {}
        }
    }
    Ok(hit)
}

/// A YouTube title without what no lyrics catalogue files a song under: everything after a `|`
/// and every bracketed aside, "(Official Video)", "[English]", "【MV】" alike.
pub(super) fn search_title(title: &str) -> String {
    let title = title.split('|').next().unwrap_or_default();
    let mut depth = 0u32;
    let mut out = String::new();
    for c in title.chars() {
        match c {
            '(' | '[' | '【' | '（' => depth += 1,
            ')' | ']' | '】' | '）' => depth = depth.saturating_sub(1),
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// One `/api/search` call. Prefers a synced candidate whose duration is within ±5s of ours (when
/// known); returns the best or `Ok(None)`.
pub(super) async fn lrclib_search_by(
    req: &LyricsRequest,
    q: &[(&str, &str)],
) -> Result<Option<LrclibTrack>, reqwest::Error> {
    let list: Vec<LrclibTrack> = get(format!("{LRCLIB_ROOT}/search"))
        .query(q)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let ours = req.duration.filter(|d| *d > 0.0);
    // Distance from our track's length; unknown-length candidates rank last but aren't excluded.
    let dist = |t: &LrclibTrack| match (ours, t.duration) {
        (Some(a), Some(b)) => (a - b).abs(),
        _ => f64::INFINITY,
    };
    let close = |t: &LrclibTrack| ours.is_none() || dist(t) <= 5.0;
    // Prefer the synced candidate whose duration is CLOSEST to ours — LRCLIB carries multiple
    // cuts of popular tracks, and a 4s-different cut plays lyrics 4s off the audio.
    let mut best_synced: Option<(f64, LrclibTrack)> = None;
    let mut best_plain: Option<LrclibTrack> = None;
    for t in list {
        if !close(&t) {
            continue;
        }
        if t.has_synced() {
            let d = dist(&t);
            if best_synced.as_ref().is_none_or(|(bd, _)| d < *bd) {
                best_synced = Some((d, t));
            }
        } else if best_plain.is_none() {
            best_plain = Some(t);
        }
    }
    Ok(best_synced.map(|(_, t)| t).or(best_plain))
}

/// Best `Lyrics` an LRCLIB track yields: instrumental > synced > plain > nothing.
pub(super) fn lrclib_to_lyrics(t: &LrclibTrack) -> Option<Lyrics> {
    if t.instrumental {
        return Some(Lyrics { source: "LRCLIB".into(), instrumental: true, ..Default::default() });
    }
    if let Some(lrc) = t.synced_lyrics.as_deref().filter(|s| !s.trim().is_empty()) {
        let lines = parse_lrc(lrc);
        if !lines.is_empty() {
            // One cue reads as plain here already, so `lrclib` goes on to the search.
            return Some(unsync_flat(Lyrics {
                source: "LRCLIB".into(),
                synced: true,
                lines,
                ..Default::default()
            }));
        }
    }
    plain_from_text(t.plain_lyrics.as_deref(), "LRCLIB")
}

/// Lrc.Red, keyed by ISRC: `/search.json` matches on names and carries every hit's length, then
/// `/s/<isrc>.lrc` is the lyric itself, word-timed with `<mm:ss.cc>` tags where its timing is word
/// by word, one cue per line where it is not. A track it holds no lyric for 404s that file.
///
/// Its 30M tracks are filed by release, so the closest length is what tells the cut apart, and a
/// YouTube upload's title carries words of its own ("... | Lyrics/Lyric Video"): when the first
/// query lands nothing of our length, the cleaned title is asked again on its own.
pub(super) const LRCRED_ROOT: &str = "https://lrc.red";

/// Lrc.Red's terms want a User-Agent naming the app with a link and a contact email, and a link
/// back wherever its lyrics show (the source picker's row).
// ponytail: the contact is still upstream's address, as the terms want one and Lantun has none
// published; swap it for the owner's own when there is one.
pub(super) const LRCRED_UA: &str = concat!(
    "Lantun v",
    env!("CARGO_PKG_VERSION"),
    " (https://github.com/abdullpg/lantun; contact@limusic.app)"
);

pub(super) fn lrcred(url: String) -> reqwest::RequestBuilder {
    crate::http::client().get(url).header("User-Agent", LRCRED_UA)
}

#[derive(Deserialize)]
pub(super) struct LrcRedHit {
    isrc: String,
    /// Track length in seconds.
    #[serde(default)]
    duration: Option<f64>,
}

pub(super) async fn lrcred_get(req: &LyricsRequest) -> Result<Option<Lyrics>, reqwest::Error> {
    let mut hits = lrcred_search(&format!("{} {}", req.title, req.artists)).await?;
    let mut hit = best_by_duration(req.duration, &hits, |h| h.duration).map(|h| h.isrc.clone());
    // Only with a known length: the title alone finds other artists' songs, and the ±5s window is
    // what keeps it on ours (`lrclib_search` holds back for the same reason).
    if hit.is_none() && req.duration.is_some_and(|d| d > 0.0) {
        let title = search_title(&req.title);
        if !title.is_empty() && title != req.title {
            hits = lrcred_search(&title).await?;
            hit = best_by_duration(req.duration, &hits, |h| h.duration).map(|h| h.isrc.clone());
        }
    }
    let Some(isrc) = hit else {
        return Ok(None);
    };

    let resp = lrcred(format!("{LRCRED_ROOT}/s/{isrc}.lrc"))
        .timeout(Duration::from_secs(8))
        .send()
        .await?;
    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    let lrc = resp.error_for_status()?.text().await?;
    Ok(from_parsed("Lrc.Red", parse_lrc_or_ttml(&lrc)))
}

/// The catalogue's name search: an empty list for a query it knows nothing about.
pub(super) async fn lrcred_search(q: &str) -> Result<Vec<LrcRedHit>, reqwest::Error> {
    let answer =
        get_json(lrcred(format!("{LRCRED_ROOT}/search.json?q={}", urlencoding::encode(q)))).await?;
    Ok(answer.get("hits").and_then(|h| serde_json::from_value(h.clone()).ok()).unwrap_or_default())
}

/// Plain text → un-timed lines (blank lines kept as stanza breaks).
pub(super) fn plain_from_text(text: Option<&str>, source: &str) -> Option<Lyrics> {
    let text = text?.trim();
    if text.is_empty() {
        return None;
    }
    Some(Lyrics {
        source: source.to_owned(),
        lines: text.lines().map(|l| LyricLine::simple(None, l.trim_end().to_owned())).collect(),
        ..Default::default()
    })
}

/// A provider's parsed lines as a result, or `None` when there was nothing to show.
///
/// `synced` is derived from the lines rather than asserted by the caller. TTML without `begin`
/// attributes, and JSON items carrying text but no time, both parse to real lines with no cue.
/// Declaring those synced puts the UI in its synced view, where no line ever highlights (none has
/// a cue to pass) and clicking one to seek does nothing: lyrics that look broken, rather than
/// lyrics that read as plain text.
pub(super) fn from_parsed(source: &str, lines: Vec<LyricLine>) -> Option<Lyrics> {
    if lines.is_empty() {
        return None;
    }
    Some(Lyrics {
        source: source.to_owned(),
        // Any cue at all: an LRC with untimed credit or stanza lines is still a synced lyric.
        synced: lines.iter().any(|l| l.time_ms.is_some()),
        lines,
        ..Default::default()
    })
}

/// `"3:21"` / `"1:02:03"` → seconds.
pub(super) fn duration_str_secs(s: &str) -> Option<f64> {
    let mut total: u64 = 0;
    for part in s.split(':') {
        total = total * 60 + part.trim().parse::<u64>().ok()?;
    }
    (total > 0).then_some(total as f64)
}

// --- Other providers ------------------------------------------------------------------------

/// A provider's JSON answer, bounded at 8s. Transport trouble and an unreadable body are both
/// `Err`: neither is the provider saying it has no lyrics.
pub(super) async fn get_json(
    rb: reqwest::RequestBuilder,
) -> Result<serde_json::Value, reqwest::Error> {
    rb.timeout(Duration::from_secs(8)).send().await?.error_for_status()?.json().await
}
