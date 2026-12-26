//! Unison and LyricsPlus, the word-timed providers.

use super::*;

/// Unison, Better Lyrics' crowdsourced lyrics (#342). Read-only: a vote is a request signed with a
/// per-user key, so the source picker links the song's page on their site instead.
pub(super) const UNISON_URL: &str = "https://unison.betterlyrics.org/lyrics";

#[derive(Debug, Deserialize)]
pub(super) struct UnisonAnswer {
    pub(super) data: UnisonLyrics,
}

#[derive(Debug, Deserialize)]
pub(super) struct UnisonLyrics {
    #[serde(default)]
    pub(super) lyrics: String,
    /// "ttml" (Better Lyrics' composer, Apple's dialect), "lrc" or "plain".
    #[serde(default)]
    pub(super) format: String,
}

/// By video id, like the extension, and by title for a search typed in the source picker or a local
/// file (no video id). A `v` miss is a 404 without trying song + artist (`routes/lyrics.ts`, despite
/// its README), so asking both ways would cost a second request on every miss.
pub(super) async fn unison_get(req: &LyricsRequest) -> Result<Option<Lyrics>, reqwest::Error> {
    let q: Vec<(&str, String)> = if req.searched || crate::local::is_local_song(&req.video_id) {
        let mut q = vec![("song", req.title.clone()), ("artist", req.artists.clone())];
        if let Some(d) = req.duration.filter(|d| *d > 0.0) {
            q.push(("duration", format!("{}", d.round() as i64)));
        }
        q
    } else {
        vec![("v", req.video_id.clone())]
    };
    let resp = crate::http::client()
        .get(UNISON_URL)
        .query(&q)
        .header("User-Agent", LRCLIB_UA)
        .timeout(Duration::from_secs(8))
        .send()
        .await?;
    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    let answer: UnisonAnswer = resp.error_for_status()?.json().await?;
    Ok(unison_to_lyrics(answer.data))
}

pub(super) fn unison_to_lyrics(u: UnisonLyrics) -> Option<Lyrics> {
    match u.format.as_str() {
        "plain" => plain_from_text(Some(&u.lyrics), "Unison"),
        _ => from_parsed("Unison", parse_lrc_or_ttml(&u.lyrics)),
    }
}

/// LyricsPlus, the backend of YouLyPlus (#46): Apple Music's word-timed lyrics as KPOE JSON, for
/// far more songs than Boidu's cache holds.
// ponytail: one mirror. Of the six listed in #46 only this one answered on 2026-09-27 (the rest
// were dead, disabled or rate-limited); when it goes, point this at the next live one.
pub(super) const LYRICSPLUS_URL: &str = "https://lyricsplus.binimum.org/v2/lyrics/get";

#[derive(Debug, Deserialize)]
pub(super) struct Kpoe {
    /// "Word" when the syllables carry their own timings, "Line" when only the lines do.
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    metadata: KpoeMeta,
    #[serde(default)]
    lyrics: Vec<KpoeLine>,
}

#[derive(Debug, Default, Deserialize)]
pub(super) struct KpoeMeta {
    /// "3:53.713": the length of the song it matched.
    #[serde(rename = "totalDuration")]
    total_duration: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(super) struct KpoeLine {
    time: f64,
    duration: f64,
    #[serde(default)]
    text: String,
    #[serde(default)]
    syllabus: Vec<KpoeSyllable>,
    /// Apple's reading, timed like the line (`{"lang": "ko-Latn", "text", "syllabus"}`).
    transliteration: Option<KpoeReading>,
}

#[derive(Debug, Deserialize)]
pub(super) struct KpoeReading {
    #[serde(default)]
    text: String,
    #[serde(default)]
    syllabus: Vec<KpoeSyllable>,
}

#[derive(Debug, Deserialize)]
pub(super) struct KpoeSyllable {
    time: f64,
    duration: f64,
    #[serde(default)]
    text: String,
    #[serde(rename = "isBackground", default)]
    is_background: bool,
}

pub(super) async fn lyricsplus_get(req: &LyricsRequest) -> Result<Option<Lyrics>, reqwest::Error> {
    let title = search_title(&req.title);
    let mut q = vec![
        ("title", if title.is_empty() { req.title.clone() } else { title }),
        ("artist", req.artists.clone()),
    ];
    if let Some(album) = &req.album {
        q.push(("album", album.clone()));
    }
    if let Some(d) = req.duration.filter(|d| *d > 0.0) {
        q.push(("duration", format!("{}", d.round() as i64)));
    }
    let resp = crate::http::client()
        .get(LYRICSPLUS_URL)
        .query(&q)
        .header("User-Agent", LRCLIB_UA)
        .timeout(Duration::from_secs(8))
        .send()
        .await?;
    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    Ok(kpoe_to_lyrics(resp.error_for_status()?.json().await?, req.duration))
}

/// KPOE into our lines, or `None` when it matched some other song. Its search strays: 我的驕傲 by
/// 容祖兒 (188s) came back as 跩跩, a 146s track off the album of that name. So the length has to
/// agree, within the tolerance the other catalogues get; without a length on either side it stands.
pub(super) fn kpoe_to_lyrics(k: Kpoe, ours: Option<f64>) -> Option<Lyrics> {
    let theirs = k.metadata.total_duration.as_deref().and_then(parse_ttml_time);
    if let (Some(a), Some(b)) = (ours.filter(|d| *d > 0.0), theirs) {
        if (a - b as f64 / 1000.0).abs() > MATCH_TOLERANCE_SECS {
            return None;
        }
    }
    let word_timed = k.kind == "Word";
    let words = |s: &[KpoeSyllable]| {
        (word_timed && !s.is_empty()).then(|| {
            s.iter()
                .map(|w| LyricWord {
                    text: w.text.clone(),
                    start_ms: w.time as u64,
                    end_ms: (w.time + w.duration) as u64,
                    bg: w.is_background,
                })
                .collect()
        })
    };
    let lines = k
        .lyrics
        .into_iter()
        .map(|l| {
            // Apple repeats a Latin line verbatim as its own reading.
            let reading = l
                .transliteration
                .filter(|r| !r.text.trim().is_empty() && r.text.trim() != l.text.trim());
            LyricLine {
                time_ms: Some(l.time as u64),
                end_time_ms: Some((l.time + l.duration) as u64),
                words: words(&l.syllabus),
                romanized_words: reading.as_ref().and_then(|r| words(&r.syllabus)),
                romanized: reading.map(|r| r.text),
                text: l.text,
                ..Default::default()
            }
        })
        .collect();
    from_parsed("LyricsPlus", lines)
}
