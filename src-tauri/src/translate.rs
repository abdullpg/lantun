//! Lyric translation supports Google Translate and the user's Groq Console Cloud key. Google is
//! the no-key default; Groq uses the OpenAI-compatible API with a model selected in Settings. Both
//! skip provider translations already present, persist successful results in the lyric cache, and
//! never expose the credential to the renderer. The batching/strict line-count guard follows
//! Liner's translation ladder so an AI response can never shift text onto another lyric line.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;
use std::time::Duration;

use futures_util::stream::{self, StreamExt};
use regex::Regex;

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
}

/// Translate `video_id`'s cached lyrics to the user's locale and write the result back, so it runs
/// once per song, language and provider. Translations made for another one, or sent by a lyrics
/// provider in a language of its own (Netease's are Chinese), are replaced. Returns the lyrics as
/// `get_lyrics` shows them, unchanged where every request failed.
pub async fn translate_cached_lyrics(
    state: &AppState,
    video_id: &str,
) -> Result<Lyrics, TranslateError> {
    let (row, mut lyrics, segments) =
        crate::lyrics::cached_row(state, video_id).await.ok_or(TranslateError::NoLyrics)?;
    let target = google_target(state.db.get_setting("locale").as_deref().unwrap_or("en"));
    let groq =
        (state.db.get_setting("lyrics_translate_provider").as_deref() == Some("groq")).then(|| {
            state
                .db
                .get_setting("lyrics_translate_model")
                .filter(|m| !m.trim().is_empty())
                .unwrap_or_else(|| "openai/gpt-oss-120b".to_owned())
        });
    let mut want = format!("{target}|{}", groq.as_deref().unwrap_or("google"));
    let stale = lyrics.translated_to.as_deref() != Some(want.as_str());
    let missing: Vec<usize> = lyrics
        .lines
        .iter()
        .enumerate()
        .filter(|(_, l)| (stale || l.translation.is_none()) && !l.text.trim().is_empty())
        .map(|(i, _)| i)
        .collect();
    if missing.is_empty() {
        return Ok(crate::lyrics::as_shown(lyrics, &segments));
    }

    // A song already in the reader's language needs none. Checked against every line: a guess off
    // a handful of untranslated lines is shakier than one off the whole lyric.
    let translated = if already_in(&whole_text(&lyrics), &target) {
        if !stale {
            return Ok(crate::lyrics::as_shown(lyrics, &segments));
        }
        vec![None; missing.len()]
    } else {
        let texts: Vec<String> = missing.iter().map(|&i| lyrics.lines[i].text.clone()).collect();
        let out = match &groq {
            Some(model) => {
                let mut out = translate_lines_groq(state, &texts, &target, model).await;
                // Whatever Groq didn't answer (bad key, rate limit, a malformed batch) still gets
                // a translation rather than none.
                let left: Vec<usize> = (0..out.len()).filter(|&i| out[i].is_none()).collect();
                // Groq answered nothing: stamp what actually translated, so the song is tried
                // with Groq again once the key or the limit is sorted out.
                if left.len() == out.len() {
                    want = format!("{target}|google");
                }
                if !left.is_empty() {
                    let rest: Vec<String> = left.iter().map(|&i| texts[i].clone()).collect();
                    for (i, t) in left.into_iter().zip(translate_lines(&rest, &target).await) {
                        out[i] = t;
                    }
                }
                out
            }
            None => translate_lines(&texts, &target).await,
        };
        if out.iter().all(Option::is_none) {
            return Ok(crate::lyrics::as_shown(lyrics, &segments));
        }
        out
    };

    if stale {
        for line in &mut lyrics.lines {
            line.translation = None;
            line.gloss = None;
        }
    }
    for (&i, t) in missing.iter().zip(translated) {
        lyrics.lines[i].translation = t;
    }
    lyrics.translated_to = Some(want);
    if let Ok(updated) = serde_json::to_string(&lyrics) {
        state.db.put_lyrics(&row, Some(&updated), now_secs());
    }
    Ok(crate::lyrics::as_shown(lyrics, &segments))
}

/// Fills `gloss` on whatever cached lines don't have one yet, to the user's locale. Words go out
/// joined by newlines — Google translates each line of a request independently, so this comes back
/// as one translated word per line — ported from liner's `translate/online.ts`
/// (`glossOnline`/`wordsOf`, same trick). An answer is kept only when it split back into exactly
/// as many non-empty words as were sent: otherwise it would not line up with the originals, and
/// the line translation is left to stand alone. Always Google: the Groq contract is one numbered
/// line per input, which a multi-line input can't satisfy.
pub async fn gloss_cached_lyrics(
    state: &AppState,
    video_id: &str,
) -> Result<Lyrics, TranslateError> {
    let (row, mut lyrics, segments) =
        crate::lyrics::cached_row(state, video_id).await.ok_or(TranslateError::NoLyrics)?;
    let target = google_target(state.db.get_setting("locale").as_deref().unwrap_or("en"));
    let missing: Vec<usize> = lyrics
        .lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.gloss.is_none() && words_of(&l.text).len() > 1)
        .map(|(i, _)| i)
        .collect();
    // Same gate as `translate_cached_lyrics`: a gloss for a song already in the reader's language
    // is just as pointless as the line translation would be.
    if missing.is_empty() || already_in(&whole_text(&lyrics), &target) {
        return Ok(crate::lyrics::as_shown(lyrics, &segments));
    }
    let sent: Vec<String> =
        missing.iter().map(|&i| words_of(&lyrics.lines[i].text).join("\n")).collect();
    let mut changed = false;
    for (&i, gloss) in missing.iter().zip(gloss_lines(&sent, &target).await) {
        changed |= gloss.is_some();
        lyrics.lines[i].gloss = gloss;
    }
    if changed {
        if let Ok(updated) = serde_json::to_string(&lyrics) {
            state.db.put_lyrics(&row, Some(&updated), now_secs());
        }
    }
    Ok(crate::lyrics::as_shown(lyrics, &segments))
}

/// Must agree with `wordsOf` in `ui/src/lib/lyricmotion.ts`, which renders the words a gloss
/// aligns with.
fn words_of(line: &str) -> Vec<&str> {
    line.split_whitespace().collect()
}

fn whole_text(lyrics: &Lyrics) -> String {
    lyrics.lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n")
}

/// Stop-word lists for the language guess below, ported verbatim from liner's `translate/lang.ts`
/// (same words, same languages).
const STOP_WORDS: &[(&str, &str)] = &[
    ("en", "the and you your my that with we but just this are not don't i'm it's is of for what"),
    (
        "id",
        "yang dan aku kamu di ini itu tak tidak ada untuk dengan saat kau ku mu dari pada akan bisa juga apa kita lagi",
    ),
    (
        "es",
        "el la los las de que y en un una por con para mi tu te me lo es no se del al como pero más yo",
    ),
    (
        "pt",
        "o a os as que de em um uma não com para mas eu você meu minha se é por mais ao do da no na",
    ),
    (
        "de",
        "der die das und ich du nicht ist ein eine mit mir mich dich wir es auf zu den dem von für wie aber sie",
    ),
    (
        "fr",
        "le la les des et je tu il elle nous vous est pas un une de du que qui dans pour avec mon ma ton sur mais c'est j'ai",
    ),
    (
        "it",
        "il lo la le gli di che e è un una non per con mi ti io tu sei come ma più del della nel sono",
    ),
    ("pl", "i nie to jest w na się że z do mnie ja ty jak tak co ale czy mi ci już tylko dla"),
    (
        "tr",
        "bir ve bu ben sen de da için ne ama çok gibi var yok mı mi ile kadar her sana beni seni",
    ),
];

fn stop_word_sets() -> &'static HashMap<&'static str, HashSet<&'static str>> {
    static SETS: OnceLock<HashMap<&'static str, HashSet<&'static str>>> = OnceLock::new();
    SETS.get_or_init(|| {
        STOP_WORDS.iter().map(|&(lang, words)| (lang, words.split(' ').collect())).collect()
    })
}

macro_rules! cached_regex {
    ($name:ident, $pattern:expr) => {
        fn $name() -> &'static Regex {
            static RE: OnceLock<Regex> = OnceLock::new();
            RE.get_or_init(|| Regex::new($pattern).unwrap())
        }
    };
}
cached_regex!(cyrillic_re, r"\p{Cyrillic}");
cached_regex!(latin_re, r"\p{Latin}");
cached_regex!(letter_re, r"\p{L}");
cached_regex!(token_re, r"[\p{L}']+");
cached_regex!(ukrainian_hint_re, r"[іїєґ]");
cached_regex!(russian_hint_re, r"[ыэъё]");

/// Cheap "is this song already in the language I want" guess, so a song already in the reader's
/// language is never sent to Google for nothing. Ported from liner's `translate/lang.ts`
/// (`guessLanguage`): a script check plus stop-word frequency, conservative by design — when it
/// isn't confident it returns `None`, which only costs a redundant (and harmless) request.
fn guess_language(text: &str) -> Option<&'static str> {
    let text = text.to_lowercase().replace(['\u{2019}', '`'], "'");
    let letters = letter_re().find_iter(&text).count();
    if letters < 20 {
        return None;
    }
    let cyr = cyrillic_re().find_iter(&text).count();
    if cyr as f64 / letters as f64 >= 0.7 {
        return if ukrainian_hint_re().is_match(&text) {
            Some("uk")
        } else if russian_hint_re().is_match(&text) {
            Some("ru")
        } else {
            None
        };
    }
    let lat = latin_re().find_iter(&text).count();
    if lat as f64 / (letters as f64) < 0.7 {
        return None;
    }
    let tokens: Vec<&str> = token_re().find_iter(&text).map(|m| m.as_str()).collect();
    if tokens.len() < 12 {
        return None;
    }
    let mut scores: Vec<(&str, usize)> = stop_word_sets()
        .iter()
        .map(|(&lang, set)| (lang, tokens.iter().filter(|w| set.contains(*w)).count()))
        .collect();
    scores.sort_by(|a, b| b.1.cmp(&a.1));
    let (best_lang, best) = scores[0];
    let second = scores.get(1).map_or(0, |&(_, n)| n);
    (best >= 3 && best as f64 / tokens.len() as f64 >= 0.18 && best as f64 >= 1.5 * second as f64)
        .then_some(best_lang)
}

/// Whether the lyric already reads as `target`, so the caller can skip the request outright.
fn already_in(text: &str, target: &str) -> bool {
    guess_language(text) == Some(target)
}

/// One request per line, up to `CONCURRENCY` in flight, order preserved. `None` for a request that
/// failed outright (network, a shape Google changed, ...) — never blocks the rest of the song.
async fn translate_each(lines: &[String], target: &str) -> Vec<Option<String>> {
    stream::iter(lines.to_vec())
        .map(|line| async move { translate_one(&line, target).await })
        .buffered(CONCURRENCY)
        .collect()
        .await
}

/// `text`'s lines, only if there are exactly `want` of them and none is empty.
fn split_lines(text: &str, want: usize) -> Option<Vec<String>> {
    let parts: Vec<String> = text.trim().split('\n').map(|p| p.trim().to_owned()).collect();
    (parts.len() == want && parts.iter().all(|p| !p.is_empty())).then_some(parts)
}

/// Each line's words translated one per line, several lines to a request. A request whose answer
/// has the wrong number of words leaves its lines without a gloss.
async fn gloss_lines(lines: &[String], target: &str) -> Vec<Option<Vec<String>>> {
    stream::iter(chunks(lines))
        .map(|chunk| async move {
            let sizes: Vec<usize> = chunk.iter().map(|l| l.split('\n').count()).collect();
            let words = translate_one(&chunk.join("\n"), target)
                .await
                .and_then(|t| split_lines(&t, sizes.iter().sum()));
            let Some(words) = words else { return vec![None; chunk.len()] };
            let mut words = words.into_iter();
            sizes.into_iter().map(|n| Some(words.by_ref().take(n).collect())).collect()
        })
        .buffered(2)
        .collect::<Vec<_>>()
        .await
        .concat()
}

/// A whole song in a few requests: neighbouring lines give Google their context, and one request
/// per line read as a burst that got part of a song refused. A chunk whose answer doesn't come
/// back line for line is asked again line by line, so nothing can land on the wrong line.
async fn translate_lines(lines: &[String], target: &str) -> Vec<Option<String>> {
    stream::iter(chunks(lines))
        .map(|chunk| async move { translate_chunk(chunk, target).await })
        .buffered(2)
        .collect::<Vec<_>>()
        .await
        .concat()
}

/// Consecutive lines up to `CHUNK_BYTES` together: the text travels in the URL.
fn chunks(lines: &[String]) -> Vec<Vec<String>> {
    const CHUNK_BYTES: usize = 1200;
    let mut out: Vec<Vec<String>> = Vec::new();
    let mut size = 0;
    for line in lines {
        match out.last_mut() {
            Some(chunk) if size + line.len() < CHUNK_BYTES => chunk.push(line.clone()),
            _ => {
                out.push(vec![line.clone()]);
                size = 0;
            }
        }
        size += line.len() + 1;
    }
    out
}

async fn translate_chunk(chunk: Vec<String>, target: &str) -> Vec<Option<String>> {
    // A request that failed (offline, refused for too many) is left alone: sending the same
    // lines one by one would only be refused more.
    let Some(joined) = translate_one(&chunk.join("\n"), target).await else {
        return vec![None; chunk.len()];
    };
    let Some(parts) = split_lines(&joined, chunk.len()) else {
        return translate_each(&chunk, target).await;
    };
    // Google detects one source language per request, so in a mixed-language song a line can
    // come back as it went: ask for those alone.
    let same: Vec<usize> = (0..chunk.len())
        .filter(|&i| parts[i].to_lowercase() == chunk[i].trim().to_lowercase())
        .collect();
    let alone: Vec<String> = same.iter().map(|&i| chunk[i].clone()).collect();
    let mut out: Vec<Option<String>> = parts.into_iter().map(Some).collect();
    for (i, t) in same.into_iter().zip(translate_each(&alone, target).await) {
        out[i] = t.or(out[i].take());
    }
    out
}

/// Translate bounded batches with Groq's OpenAI-compatible API. The strict numbered-line contract
/// mirrors Liner's ladder: malformed output is retried once, and a wrong count never gets applied,
/// so a creative answer can never shift translations onto the wrong lyric lines.
async fn translate_lines_groq(
    state: &AppState,
    lines: &[String],
    target: &str,
    model: &str,
) -> Vec<Option<String>> {
    const BATCH: usize = 32;
    let Some(key) = state.db.get_setting("groq_api_key").filter(|v| !v.trim().is_empty()) else {
        return vec![None; lines.len()];
    };
    let mut out = Vec::with_capacity(lines.len());
    for chunk in lines.chunks(BATCH) {
        let mut result = None;
        for attempt in 0..2 {
            let strict = if attempt == 0 {
                ""
            } else {
                "\nThe previous answer was invalid. Retry strictly: output exactly the numbered lines 1 through the requested count, with no preface or commentary."
            };
            let prompt = format!(
                "Translate each lyric line into {target}. Preserve meaning, tone, names, punctuation, and line order. Reply with exactly {} numbered lines, one translation per input line, and no explanations.{strict}\n\nInput lines:\n{}",
                chunk.len(),
                chunk.iter().enumerate().map(|(i, line)| format!("{}: {line}", i + 1)).collect::<Vec<_>>().join("\n")
            );
            let body = serde_json::json!({
                "model": model,
                "temperature": 0,
                "messages": [
                    {"role": "system", "content": "You translate song lyrics faithfully. Keep names, sounds, explicit words and line order. Never merge, split or skip lines."},
                    {"role": "user", "content": prompt}
                ],
                "max_tokens": 4096
            });
            let response = crate::http::client()
                .post("https://api.groq.com/openai/v1/chat/completions")
                .bearer_auth(&key)
                .json(&body)
                .timeout(Duration::from_secs(45))
                .send()
                .await
                .ok();
            result = match response {
                Some(response) => match response.error_for_status() {
                    Ok(response) => response
                        .json::<serde_json::Value>()
                        .await
                        .ok()
                        .and_then(|json| response_text(&json))
                        .and_then(|text| parse_numbered_lines(&text, chunk.len())),
                    Err(_) => None,
                },
                None => None,
            };
            if result.is_some() {
                break;
            }
        }
        match result {
            Some(values) => out.extend(values.into_iter().map(Some)),
            None => out.extend(std::iter::repeat(None).take(chunk.len())),
        }
    }
    out
}

fn response_text(json: &serde_json::Value) -> Option<String> {
    json.get("choices")?
        .as_array()?
        .first()?
        .get("message")?
        .get("content")?
        .as_str()
        .map(str::to_owned)
}

fn parse_numbered_lines(text: &str, expected: usize) -> Option<Vec<String>> {
    let values: Vec<String> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .enumerate()
        .map(|(index, line)| {
            let digits = line.chars().take_while(|c| c.is_ascii_digit()).count();
            let Some(separator) = line[digits..].chars().next() else {
                return None;
            };
            if digits == 0 || !matches!(separator, '.' | ')' | ':') {
                return None;
            }
            let number = line[..digits].parse::<usize>().ok()?;
            if number != index + 1 {
                return None;
            }
            Some(line[digits + 1..].trim().to_owned())
        })
        .collect::<Option<Vec<_>>>()?;
    (values.len() == expected && values.iter().all(|v| !v.trim().is_empty())).then_some(values)
}

/// One Google request, retried once on a blip. A 429 is not retried: that only makes it worse.
async fn translate_one(text: &str, target: &str) -> Option<String> {
    let mut retried = false;
    let resp = loop {
        let answer = crate::http::client()
            .get(ENDPOINT)
            .query(&[("client", "gtx"), ("sl", "auto"), ("tl", target), ("dt", "t"), ("q", text)])
            .timeout(Duration::from_secs(8))
            .send()
            .await;
        match answer {
            Ok(r) if r.status().is_success() => break r,
            Ok(r) if !r.status().is_server_error() => return None,
            _ if retried => return None,
            _ => retried = true,
        }
        tokio::time::sleep(Duration::from_millis(400)).await;
    };
    let json: serde_json::Value = resp.json().await.ok()?;
    // `[[[translated, original, null, null], ...], null, "detected_source_lang"]` — Google splits
    // the text into several segments, each with its own `[0]`; joined, they're the text, line
    // breaks included.
    let segments = json.get(0)?.as_array()?;
    let translated: String = segments.iter().filter_map(|seg| seg.get(0)?.as_str()).collect();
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
    fn chunks_keep_every_line_in_order_under_the_size() {
        let lines: Vec<String> = (0..100).map(|i| format!("line number {i} of the song")).collect();
        let out = chunks(&lines);
        assert!(out.len() > 1 && out.len() < 10);
        assert!(out.iter().all(|c| c.join("\n").len() <= 1200));
        assert_eq!(out.concat(), lines);
        assert!(chunks(&[]).is_empty());
    }

    #[test]
    fn an_answer_with_the_wrong_number_of_lines_is_refused() {
        assert_eq!(split_lines(" a \n b \n", 2), Some(vec!["a".to_owned(), "b".to_owned()]));
        assert_eq!(split_lines("a b", 2), None);
        assert_eq!(split_lines("a\n\nc", 3), None);
    }

    #[test]
    fn splits_a_line_into_words_the_same_way_the_frontend_does() {
        assert_eq!(words_of("hello world"), vec!["hello", "world"]);
        assert_eq!(words_of("  extra   space  "), vec!["extra", "space"]);
        assert_eq!(words_of("alone"), vec!["alone"]);
        assert!(words_of("").is_empty());
    }

    #[test]
    fn guesses_a_lyric_already_in_the_readers_language() {
        let id = "yang ada hanya cinta dan rindu yang tak pernah usai untukmu selamanya dengan segala rasa \
                   kau dan aku kita bisa lagi pada saat ini juga untuk selamanya";
        assert_eq!(guess_language(id), Some("id"));
        assert!(already_in(id, "id"));
        assert!(!already_in(id, "en"));

        let en =
            "just this time with you and me we are not what we used to be but i'm still here for \
                   the one that i love and my heart knows it is not the same for what we had";
        assert_eq!(guess_language(en), Some("en"));
    }

    #[test]
    fn a_short_or_ambiguous_lyric_guesses_nothing() {
        assert_eq!(guess_language("na na na na na na na"), None, "too few real tokens");
        assert_eq!(guess_language(""), None);
        assert_eq!(
            guess_language("오빠 강남스타일"),
            None,
            "not Latin or Cyrillic enough to score"
        );
    }

    #[test]
    fn tells_russian_and_ukrainian_apart_by_their_own_letters() {
        assert_eq!(guess_language("привіт як справи все добре їжак"), Some("uk"));
        assert_eq!(guess_language("привет как дела всё хорошо объявление"), Some("ru"));
    }
}
