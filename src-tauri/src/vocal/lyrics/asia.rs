//! NetEase, QQ Music and Kugou.

use super::*;

/// How far a search hit's length may sit from the track we're actually playing. Same tolerance the
/// LRCLIB search above uses, for the same reason.
pub(super) const MATCH_TOLERANCE_SECS: f64 = 5.0;

/// Pick the search hit closest in length to what we're playing, rejecting anything further off than
/// `MATCH_TOLERANCE_SECS`.
///
/// The three providers below rank remixes, live cuts and radio edits right next to the original
/// (Kugou's top hit for "Shape of You" is a 263s edit of a 233s song, and Netease ranks a 231s
/// remix second), so taking whatever came back first plays lyrics seconds out of step with the
/// audio. Closest-match rather than first-within-tolerance matters: the remix is often inside the
/// window too, and only the distance separates it from the real cut.
///
/// With no length on our side there is nothing to check, so the first hit stands. A candidate whose
/// own length is missing ranks last but is not dropped — if a provider renames the field we want
/// degraded matching, not a provider that silently returns nothing.
pub(super) fn best_by_duration<T>(
    ours: Option<f64>,
    cands: &[T],
    secs: impl Fn(&T) -> Option<f64>,
) -> Option<&T> {
    let Some(ours) = ours.filter(|d| *d > 0.0) else {
        return cands.first();
    };
    cands
        .iter()
        .map(|c| (secs(c).map_or(f64::INFINITY, |d| (d - ours).abs()), c))
        .filter(|(d, _)| *d <= MATCH_TOLERANCE_SECS || d.is_infinite())
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, c)| c)
}

/// A title down to what two catalogues agree on: no bracketed asides, tags or punctuation.
pub(super) fn bare_title(title: &str) -> String {
    let untagged = title.replace("<em>", "").replace("</em>", "");
    search_title(&untagged).to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Whether a search hit is this song by name. Length alone lets another song of the same length
/// through. A YouTube title often carries the artist too, so containing the other is enough.
pub(super) fn title_fits(ours: &str, theirs: Option<&str>) -> bool {
    let (a, b) = (bare_title(ours), bare_title(theirs.unwrap_or_default()));
    a.is_empty()
        || b.is_empty()
        || a.contains(&b)
        || b.contains(&a)
        || strsim::normalized_levenshtein(&a, &b) >= 0.5
}

/// Whether a hit's artist is one of ours. Lenient on purpose: two catalogues credit a song
/// differently, and names in another script cannot be compared at all.
pub(super) fn artist_fits(ours: &str, theirs: Option<&str>) -> bool {
    let bare =
        |s: &str| -> String { s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect() };
    let (a, b) = (bare(ours), bare(theirs.unwrap_or_default()));
    a.is_empty()
        || b.is_empty()
        || a.is_ascii() != b.is_ascii()
        || a.contains(&b)
        || b.contains(&a)
        || ours.split([',', '&', ';']).map(bare).any(|one| !one.is_empty() && b.contains(&one))
        || strsim::normalized_levenshtein(&a, &b) >= 0.5
}

/// lrcmux.dev: a free aggregator, word-timed from Deezer and Kugou.
pub(super) const LRCMUX_URL: &str = "https://api.lrcmux.dev/get";

#[derive(Debug, Deserialize)]
pub(super) struct Mux {
    #[serde(default)]
    track: MuxTrack,
    #[serde(default)]
    meta: MuxMeta,
    #[serde(default)]
    lines: Vec<MuxLine>,
}

#[derive(Debug, Default, Deserialize)]
struct MuxTrack {
    title: Option<String>,
    artist: Option<String>,
    duration: Option<f64>,
}

#[derive(Debug, Default, Deserialize)]
struct MuxMeta {
    #[serde(default)]
    source: MuxSource,
}

#[derive(Debug, Default, Deserialize)]
struct MuxSource {
    name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct MuxLine {
    #[serde(default)]
    text: String,
    start: u64,
    end: Option<u64>,
    #[serde(default)]
    words: Vec<MuxWord>,
}

#[derive(Debug, Deserialize)]
struct MuxWord {
    text: String,
    start: u64,
    end: u64,
}

pub(super) async fn lrcmux_get(req: &LyricsRequest) -> Result<Option<Lyrics>, reqwest::Error> {
    let resp = crate::http::client()
        .get(LRCMUX_URL)
        .query(&[
            ("title", req.title.as_str()),
            ("artist", req.artists.as_str()),
            ("level", "word"),
            ("format", "json"),
        ])
        .header("User-Agent", LRCLIB_UA)
        .timeout(Duration::from_secs(9))
        .send()
        .await?;
    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    Ok(mux_to_lyrics(resp.error_for_status()?.json().await?, req))
}

/// `None` when the answer is another song: it has to agree on name and length.
pub(super) fn mux_to_lyrics(m: Mux, req: &LyricsRequest) -> Option<Lyrics> {
    let off = req
        .duration
        .filter(|d| *d > 0.0)
        .zip(m.track.duration)
        .is_some_and(|(a, b)| (a - b).abs() > MATCH_TOLERANCE_SECS);
    if off
        || !title_fits(&req.title, m.track.title.as_deref())
        || !artist_fits(&req.artists, m.track.artist.as_deref())
    {
        return None;
    }
    let source = match m.meta.source.name {
        Some(name) => format!("lrcmux ({name})"),
        None => "lrcmux".into(),
    };
    let lines = m
        .lines
        .into_iter()
        .map(|l| LyricLine {
            time_ms: Some(l.start),
            end_time_ms: l.end,
            words: (!l.words.is_empty()).then(|| {
                l.words
                    .into_iter()
                    .map(|w| LyricWord {
                        text: w.text,
                        start_ms: w.start,
                        end_ms: w.end,
                        bg: false,
                    })
                    .collect()
            }),
            text: l.text,
            ..Default::default()
        })
        .collect();
    from_parsed(&source, lines)
}

/// Netease Cloud Music provider (supports LRC, word timestamps, & translations)
pub(super) async fn netease_get(req: &LyricsRequest) -> Result<Option<Lyrics>, reqwest::Error> {
    let query = format!("{} {}", req.title, req.artists);
    // POST `/api/search/get`, not GET `/api/search/get/web`: the latter now answers with an
    // encrypted hex blob instead of JSON, which parsed to "no hit" and left this provider dead.
    let resp = get_json(
        crate::http::client()
            .post("https://music.163.com/api/search/get")
            .form(&[("s", query.as_str()), ("type", "1"), ("limit", "5"), ("offset", "0")])
            .header("User-Agent", LRCLIB_UA)
            .header("Referer", "https://music.163.com/"),
    )
    .await?;

    let songs = resp
        .pointer("/result/songs")
        .and_then(|v| v.as_array())
        .map(|v| v.as_slice())
        .unwrap_or_default();
    let songs: Vec<_> = songs
        .iter()
        .filter(|s| title_fits(&req.title, s.get("name").and_then(|v| v.as_str())))
        .collect();
    // Netease reports track length in milliseconds.
    let hit =
        best_by_duration(req.duration, &songs, |s| Some(s.get("duration")?.as_f64()? / 1000.0));
    let Some(id) = hit.and_then(|s| s.get("id")).and_then(|v| v.as_u64()) else {
        return Ok(None);
    };

    let l_resp = get_json(
        crate::http::client()
            // `/v1` also answers `yrc`, Netease's word-timed lyric.
            .get(format!("https://music.163.com/api/song/lyric/v1?id={id}&lv=0&kv=0&tv=0&yv=0"))
            .header("User-Agent", LRCLIB_UA)
            .header("Referer", "https://music.163.com/"),
    )
    .await?;

    let lrc_str = l_resp.pointer("/lrc/lyric").and_then(|v| v.as_str());
    let klyric_str = l_resp.pointer("/klyric/lyric").and_then(|v| v.as_str());
    let tlyric_str = l_resp.pointer("/tlyric/lyric").and_then(|v| v.as_str());

    let yrc = l_resp.pointer("/yrc/lyric").and_then(|v| v.as_str());
    let mut lines = yrc.map(parse_yrc).unwrap_or_default();
    if lines.is_empty() {
        let Some(lrc) = lrc_str else { return Ok(None) };
        lines = parse_lrc_or_ttml(lrc);
        if let Some(klrc) = klyric_str {
            lines = lrc_mux(lines, parse_lrc_or_ttml(klrc));
        }
    }
    if let Some(tlrc) = tlyric_str {
        translate_near(&mut lines, &parse_lrc(tlrc));
    }
    Ok(from_parsed("Netease Cloud Music", lines))
}

/// Netease's translation is timed like its LRC, which sits a little off the word-timed lines.
pub(super) fn translate_near(lines: &mut [LyricLine], translated: &[LyricLine]) {
    let translated: Vec<_> = translated
        .iter()
        .filter(|t| !t.text.trim().is_empty())
        .filter_map(|t| Some((t.time_ms?, &t.text)))
        .collect();
    // Each lyric line's nearest translation, as (gap, which).
    let near: Vec<_> = lines
        .iter()
        .map(|l| {
            let at = l.time_ms?;
            let gaps = translated.iter().enumerate().map(|(i, t)| (t.0.abs_diff(at), i));
            gaps.min().filter(|(gap, _)| *gap <= 600)
        })
        .collect();
    for (i, l) in lines.iter_mut().enumerate() {
        let Some((gap, which)) = near[i] else { continue };
        // Two lines near one translation (an ad-lib): only the closer one takes it.
        let closest = near
            .iter()
            .enumerate()
            .filter_map(|(k, n)| n.filter(|n| n.1 == which).map(|n| (n.0, k)))
            .min();
        if closest == Some((gap, i)) {
            l.translation = Some(translated[which].1.clone());
        }
    }
}

/// `[start,length](start,length,0)word...`, times absolute. The credit lines on top are JSON and
/// fail the `[` test.
pub(super) fn parse_yrc(yrc: &str) -> Vec<LyricLine> {
    let mut lines = Vec::new();
    for raw in yrc.lines() {
        let Some((head, body)) = raw.trim().strip_prefix('[').and_then(|r| r.split_once(']'))
        else {
            continue;
        };
        let Some(start) = head.split_once(',').and_then(|(s, _)| s.parse::<u64>().ok()) else {
            continue;
        };
        let mut words: Vec<LyricWord> = Vec::new();
        // A `(` in the lyric itself is not a time tag: its text goes back onto the word before.
        for part in body.split('(') {
            let tag = part.split_once(')').and_then(|(times, text)| {
                let mut times = times.split(',').map(str::parse::<u64>);
                let (at, length) = (times.next()?.ok()?, times.next()?.ok()?);
                times.next()?.ok()?;
                Some((at, length, text))
            });
            match (tag, words.last_mut()) {
                (Some((at, length, text)), _) => words.push(LyricWord {
                    text: text.to_owned(),
                    start_ms: at,
                    end_ms: at.saturating_add(length),
                    bg: false,
                }),
                (None, Some(w)) if !part.is_empty() => {
                    w.text.push('(');
                    w.text.push_str(part);
                }
                (None, _) => {}
            }
        }
        let Some(end) = words.last().map(|w| w.end_ms) else { continue };
        let text = words.iter().map(|w| w.text.as_str()).collect::<String>().trim().to_owned();
        lines.push(LyricLine {
            time_ms: Some(start),
            end_time_ms: Some(end),
            words: Some(words),
            text,
            ..Default::default()
        });
    }
    if lines.len() < 4 {
        lines.clear();
    }
    lines
}

/// QQ Music provider. `client_search_cp`, the search this used to call, answers 500 to everything
/// (seen 2026-09-27), and the desktop search now wants a signed request. The search box's
/// suggestions still answer, but carry no lengths, so one batch song-detail call fetches those for
/// the duration match.
pub(super) async fn qqmusic_get(req: &LyricsRequest) -> Result<Option<Lyrics>, reqwest::Error> {
    let qq = |url: String| {
        crate::http::client()
            .get(url)
            .header("User-Agent", LRCLIB_UA)
            .header("Referer", "https://y.qq.com/")
    };
    let query = format!("{} {}", req.title, req.artists);
    let found = get_json(qq(format!(
        "https://c.y.qq.com/splcloud/fcgi-bin/smartbox_new.fcg?format=json&key={}",
        urlencoding::encode(&query)
    )))
    .await?;
    let mids: Vec<&str> = found
        .pointer("/data/song/itemlist")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .filter_map(|s| s.get("mid")?.as_str())
        .collect();
    if mids.is_empty() {
        return Ok(None);
    }
    let detail = get_json(qq(format!(
        "https://c.y.qq.com/v8/fcg-bin/fcg_play_single_song.fcg?format=json&songmid={}",
        mids.join(",")
    )))
    .await?;
    let songs = detail.get("data").and_then(|v| v.as_array()).map(|v| v.as_slice());
    // QQ reports track length in whole seconds, as `interval`.
    let songs: Vec<_> = songs
        .unwrap_or_default()
        .iter()
        .filter(|s| title_fits(&req.title, s.get("name").and_then(|v| v.as_str())))
        .collect();
    let hit = best_by_duration(req.duration, &songs, |s| s.get("interval")?.as_f64());
    let Some(mid) = hit.and_then(|s| s.get("mid")).and_then(|v| v.as_str()) else {
        return Ok(None);
    };

    let l_resp = get_json(qq(format!(
        "https://c.y.qq.com/lyric/fcgi-bin/fcg_query_lyric_new.fcg?songmid={mid}&format=json&nobase64=1"
    )))
    .await?;

    let mut lyric_raw = l_resp.get("lyric").and_then(|v| v.as_str()).unwrap_or("");
    let decoded;
    if let Ok(bytes) = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, lyric_raw)
    {
        if let Ok(s) = String::from_utf8(bytes) {
            decoded = s;
            lyric_raw = &decoded;
        }
    }
    Ok(from_parsed("QQ Music", parse_lrc_or_ttml(lyric_raw)))
}

/// Kugou provider
pub(super) async fn kugou_get(req: &LyricsRequest) -> Result<Option<Lyrics>, reqwest::Error> {
    let query = format!("{} {}", req.title, req.artists);
    // The mobile search, as liner uses: `song_search_v2` now answers with an empty list.
    let resp = get_json(crate::http::client().get(format!(
        "https://mobileservice.kugou.com/api/v3/search/song?format=json&keyword={}&page=1&pagesize=5",
        urlencoding::encode(&query)
    )))
    .await?;

    let songs = resp
        .pointer("/data/info")
        .and_then(|v| v.as_array())
        .map(|v| v.as_slice())
        .unwrap_or_default();
    let songs: Vec<_> = songs
        .iter()
        .filter(|s| title_fits(&req.title, s.get("songname").and_then(|v| v.as_str())))
        .collect();
    // Kugou reports track length in whole seconds, as `duration`.
    let hit = best_by_duration(req.duration, &songs, |s| s.get("duration")?.as_f64());
    let Some(h) = hit.and_then(|s| s.get("hash")).and_then(|v| v.as_str()) else {
        return Ok(None);
    };

    // `hash=`, not `h=`: the latter is not a parameter this endpoint knows, so it answered
    // "paramter_error: empty hash and keyword" for every track and the provider never returned
    // anything at all.
    let krc_resp = get_json(
        crate::http::client()
            .get(format!("https://krcs.kugou.com/search?ver=1&man=yes&client=mobi&hash={h}")),
    )
    .await?;

    let id = krc_resp.pointer("/candidates/0/id").and_then(|v| v.as_str());
    let accesskey = krc_resp.pointer("/candidates/0/accesskey").and_then(|v| v.as_str());
    let (Some(id_str), Some(key_str)) = (id, accesskey) else {
        return Ok(None);
    };

    let download = |fmt: &str| {
        get_json(crate::http::client().get(format!(
            "https://lyrics.kugou.com/download?ver=1&client=pc&id={id_str}&accesskey={key_str}&fmt={fmt}"
        )))
    };
    // KRC first: it times every word. Not every song has one.
    if let Ok(resp) = download("krc").await {
        let words = resp
            .get("content")
            .and_then(|v| v.as_str())
            .and_then(decode_krc)
            .and_then(|krc| from_parsed("Kugou", parse_krc(&krc, &req.title)));
        if words.is_some() {
            return Ok(words);
        }
    }
    let dl_resp = download("lrc").await?;

    let b64_content = dl_resp.get("content").and_then(|v| v.as_str()).unwrap_or("");
    if let Ok(bytes) =
        base64::Engine::decode(&base64::engine::general_purpose::STANDARD, b64_content)
    {
        if let Ok(lrc_str) = String::from_utf8(bytes) {
            return Ok(from_parsed("Kugou", parse_lrc_or_ttml(&lrc_str)));
        }
    }
    Ok(None)
}

/// A KRC download's `content`: base64 of "krc1" and a zlib stream XORed with Kugou's fixed key
/// (ported from liner's `kugou.ts`). Both sizes are capped: the service isn't trusted to be small.
pub(super) fn decode_krc(content: &str) -> Option<String> {
    use std::io::Read;
    const KEY: [u8; 16] = [64, 71, 97, 119, 94, 50, 116, 71, 81, 54, 49, 45, 206, 210, 110, 105];
    const MAX_ENCODED: usize = 512 * 1024;
    const MAX_TEXT: u64 = 1024 * 1024;
    if content.len() > MAX_ENCODED {
        return None;
    }
    let bytes = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, content).ok()?;
    let packed: Vec<u8> =
        bytes.strip_prefix(b"krc1")?.iter().zip(KEY.iter().cycle()).map(|(b, k)| b ^ k).collect();
    let mut text = String::new();
    flate2::read::ZlibDecoder::new(&packed[..]).take(MAX_TEXT).read_to_string(&mut text).ok()?;
    Some(text.trim_start_matches('\u{feff}').to_owned())
}

/// `[start,length]<offset,length,0>word...` into word-timed lines, without the credit lines a file
/// opens with. Empty when too little of it is lyric to be worth using.
pub(super) fn parse_krc(krc: &str, title: &str) -> Vec<LyricLine> {
    const CREDITS: [&str; 12] = [
        "lyrics by",
        "written by",
        "composed by",
        "composer",
        "produced by",
        "arranged by",
        "作词",
        "作曲",
        "词：",
        "曲：",
        "编曲",
        "制作",
    ];
    let title = bare_title(title);
    let mut lines: Vec<LyricLine> = Vec::new();
    for raw in krc.lines() {
        let Some((head, body)) = raw.strip_prefix('[').and_then(|r| r.split_once(']')) else {
            continue;
        };
        let Some(start) = head.split_once(',').and_then(|(s, _)| s.parse::<u64>().ok()) else {
            continue;
        };
        let words: Vec<LyricWord> = body
            .split('<')
            .filter_map(|part| {
                let (times, text) = part.split_once('>')?;
                let mut times = times.split(',').map(str::parse::<u64>);
                let (offset, length) = (times.next()?.ok()?, times.next()?.ok()?);
                let at = start.saturating_add(offset);
                Some(LyricWord {
                    text: text.to_owned(),
                    start_ms: at,
                    end_ms: at.saturating_add(length),
                    bg: false,
                })
            })
            .collect();
        let Some(end) = words.last().map(|w| w.end_ms) else { continue };
        let text = words.iter().map(|w| w.text.as_str()).collect::<String>().trim().to_owned();
        let lower = text.to_lowercase();
        let credit = lines.is_empty()
            && (text.is_empty()
                || CREDITS.iter().any(|c| lower.starts_with(c))
                || (text.contains(" - ")
                    && !title.is_empty()
                    && bare_title(&text).contains(&title)));
        if credit {
            continue;
        }
        lines.push(LyricLine {
            time_ms: Some(start),
            end_time_ms: Some(end),
            words: Some(words),
            text,
            ..Default::default()
        });
    }
    if lines.len() < 4 {
        lines.clear();
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_translation_goes_to_the_closest_line_only() {
        let line = |ms, text: &str| LyricLine::simple(Some(ms), text.into());
        let mut lines = [line(1000, "uh"), line(1300, "la")];
        translate_near(&mut lines, &[line(1200, "arti")]);
        assert_eq!(lines[0].translation, None);
        assert_eq!(lines[1].translation.as_deref(), Some("arti"));
    }

    #[test]
    fn another_artists_song_of_the_same_name_is_refused() {
        assert!(artist_fits("Daughtry", Some("Daughtry")));
        assert!(artist_fits("Post Malone, Swae Lee", Some("Swae Lee")));
        assert!(artist_fits("米津玄師", Some("Kenshi Yonezu")));
        assert!(artist_fits("Daughtry", None));
        assert!(!artist_fits("Daughtry", Some("Phillip Phillips")));
    }
}
