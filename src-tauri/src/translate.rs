//! Lyric translation: Google Translate's public endpoint (`translate.googleapis.com`), one
//! request per line that doesn't already have one — a provider's own bundled translation
//! (Netease's) is left alone. Unofficial, no key, no documented quota or terms; off by default
//! (`lyrics_translate` setting), and the setting's own hint in Settings says what leaves the
//! device when it's on. Ported from liner's `translate/online.ts` (same endpoint, same shape),
//! which treats it the same way.

use std::time::Duration;

use futures_util::stream::{self, StreamExt};

use crate::db::now_secs;
use crate::lyrics::Lyrics;
use crate::state::AppState;

const ENDPOINT: &str = "https://translate.googleapis.com/translate_a/single";

/// How many lines translate at once. A song can run 60-80 lines; firing them all together would
/// read as a burst against an endpoint that publishes no rate limit. `buffered` (not
/// `buffer_unordered`): translations have to land back on the same line they came from.
const CONCURRENCY: usize = 8;

#[derive(Debug, thiserror::Error)]
pub enum TranslateError {
    #[error("no lyrics are loaded for this song yet")]
    NoLyrics,
    #[error("could not read the cached lyrics: {0}")]
    Corrupt(String),
}

/// Translate whatever lines of `video_id`'s cached lyrics don't already have one, to the user's
/// locale, and write the result back to the cache so this runs at most once per song. Returns the
/// lyrics as they stand after — translated afresh, already fully translated, or (silently)
/// unchanged where every request failed.
pub async fn translate_cached_lyrics(
    state: &AppState,
    video_id: &str,
) -> Result<Lyrics, TranslateError> {
    let now = now_secs();
    let json = state.db.get_lyrics(video_id, now, 0).flatten().ok_or(TranslateError::NoLyrics)?;
    let mut lyrics: Lyrics =
        serde_json::from_str(&json).map_err(|e| TranslateError::Corrupt(e.to_string()))?;

    let missing: Vec<usize> = lyrics
        .lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.translation.is_none() && !l.text.trim().is_empty())
        .map(|(i, _)| i)
        .collect();
    if missing.is_empty() {
        return Ok(lyrics);
    }

    let target = google_target(state.db.get_setting("locale").as_deref().unwrap_or("en"));
    let texts: Vec<String> = missing.iter().map(|&i| lyrics.lines[i].text.clone()).collect();
    let translated = translate_lines(&texts, &target).await;
    let mut changed = false;
    for (&i, t) in missing.iter().zip(translated) {
        if let Some(t) = t {
            lyrics.lines[i].translation = Some(t);
            changed = true;
        }
    }
    if changed {
        if let Ok(updated) = serde_json::to_string(&lyrics) {
            state.db.put_lyrics(video_id, Some(&updated), now);
        }
    }
    Ok(lyrics)
}

/// Fills `gloss` on whatever cached lines don't have one yet, to the user's locale. A multi-word
/// line's words go out as one request with the words joined by newlines — Google translates each
/// line of a request independently, so this comes back as one translated word per line — ported
/// from liner's `translate/online.ts` (`glossOnline`/`wordsOf`, same trick). A line's answer is
/// kept only when it split back into exactly as many non-empty words as it was sent with: a
/// gloss a translator folded into fewer words, or expanded into more, would not line up with the
/// originals at all, and the line translation is left to stand alone instead.
pub async fn gloss_cached_lyrics(state: &AppState, video_id: &str) -> Result<Lyrics, TranslateError> {
    let now = now_secs();
    let json = state.db.get_lyrics(video_id, now, 0).flatten().ok_or(TranslateError::NoLyrics)?;
    let mut lyrics: Lyrics =
        serde_json::from_str(&json).map_err(|e| TranslateError::Corrupt(e.to_string()))?;

    let missing: Vec<usize> = lyrics
        .lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.gloss.is_none() && words_of(&l.text).len() > 1)
        .map(|(i, _)| i)
        .collect();
    if missing.is_empty() {
        return Ok(lyrics);
    }

    let target = google_target(state.db.get_setting("locale").as_deref().unwrap_or("en"));
    let sent: Vec<String> =
        missing.iter().map(|&i| words_of(&lyrics.lines[i].text).join("\n")).collect();
    let answers = translate_lines(&sent, &target).await;
    let mut changed = false;
    for (&i, answer) in missing.iter().zip(answers) {
        let want = words_of(&lyrics.lines[i].text).len();
        let Some(gloss) = answer else { continue };
        let words: Vec<&str> = gloss.split('\n').map(str::trim).collect();
        if words.len() == want && words.iter().all(|w| !w.is_empty()) {
            lyrics.lines[i].gloss = Some(words.into_iter().map(str::to_owned).collect());
            changed = true;
        }
    }
    if changed {
        if let Ok(updated) = serde_json::to_string(&lyrics) {
            state.db.put_lyrics(video_id, Some(&updated), now);
        }
    }
    Ok(lyrics)
}

/// Must agree with `wordsOf` in `ui/src/lib/lyricmotion.ts`, which renders the words a gloss
/// aligns with.
fn words_of(line: &str) -> Vec<&str> {
    line.split_whitespace().collect()
}

/// Translate each line, up to `CONCURRENCY` in flight, order preserved. `None` for a request that
/// failed outright (network, a shape Google changed, ...) — never blocks the rest of the song.
async fn translate_lines(lines: &[String], target: &str) -> Vec<Option<String>> {
    stream::iter(lines.to_vec())
        .map(|line| async move { translate_one(&line, target).await })
        .buffered(CONCURRENCY)
        .collect()
        .await
}

async fn translate_one(text: &str, target: &str) -> Option<String> {
    let resp = crate::http::client()
        .get(ENDPOINT)
        .query(&[("client", "gtx"), ("sl", "auto"), ("tl", target), ("dt", "t"), ("q", text)])
        .timeout(Duration::from_secs(8))
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?;
    let json: serde_json::Value = resp.json().await.ok()?;
    // `[[[translated, original, null, null], ...], null, "detected_source_lang"]` — Google splits
    // a long line into several segments, each with its own `[0]`; joined, they're the line.
    let segments = json.get(0)?.as_array()?;
    let translated: String =
        segments.iter().filter_map(|seg| seg.get(0)?.as_str()).collect();
    (!translated.trim().is_empty()).then_some(translated)
}

/// Google Translate's `tl` parameter for one of the app's own locale ids. Most already match
/// (`id`, `fr`, `ja`, ...); the ones that don't are mapped by hand, and an id this doesn't
/// recognise just drops its region subtag rather than failing outright (`pt_BR` -> `pt`).
fn google_target(locale: &str) -> String {
    match locale {
        "zh_Hans" => "zh-CN".to_owned(),
        "zh_Hant" => "zh-TW".to_owned(),
        "fil" => "tl".to_owned(),
        _ => locale.split('_').next().filter(|s| !s.is_empty()).unwrap_or("en").to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_app_locales_to_googles_target_codes() {
        assert_eq!(google_target("id"), "id");
        assert_eq!(google_target("fr"), "fr");
        assert_eq!(google_target("pt_BR"), "pt");
        assert_eq!(google_target("zh_Hans"), "zh-CN");
        assert_eq!(google_target("zh_Hant"), "zh-TW");
        assert_eq!(google_target("fil"), "tl");
    }

    #[test]
    fn splits_a_line_into_words_the_same_way_the_frontend_does() {
        assert_eq!(words_of("hello world"), vec!["hello", "world"]);
        assert_eq!(words_of("  extra   space  "), vec!["extra", "space"]);
        assert_eq!(words_of("alone"), vec!["alone"]);
        assert!(words_of("").is_empty());
    }
}
