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

/// Translate `video_id`'s cached lyrics to the destination set for their language and write the
/// result back, so it runs once per song, destination and provider. Translations made for another one, or sent by a lyrics
/// provider in a language of its own (Netease's are Chinese), are replaced. Returns the lyrics as
/// `get_lyrics` shows them, unchanged where every request failed.
pub async fn translate_cached_lyrics(
    state: &AppState,
    video_id: &str,
    song: Option<SongInfo>,
) -> Result<Lyrics, TranslateError> {
    // One at a time per song: playback and a view both ask, and the second must find it done
    // rather than send the same requests again. Its own name, not the one the cache writes take.
    let turn = crate::lyrics::song_lock(&format!("translate:{video_id}"));
    let _turn = turn.lock().await;
    let (row, mut lyrics, segments) =
        crate::lyrics::cached_row(state, video_id).await.ok_or(TranslateError::NoLyrics)?;
    // Offline Mode never touches the network: what is already translated is what there is.
    if state.db.get_setting("offline_mode").as_deref() == Some("true") {
        return Ok(crate::lyrics::as_shown(lyrics, &segments));
    }
    // The source decides the destination: Indonesian lyrics have their own, everything else
    // shares one, and a lyric already in its destination isn't translated at all.
    let source = guess_language(&whole_text(&lyrics));
    let setting = |key: &str, fallback: &str| {
        state.db.get_setting(key).filter(|v| !v.is_empty()).unwrap_or_else(|| fallback.to_owned())
    };
    let target = destination(
        source,
        &setting("lyrics_translate_id_to", "en"),
        &setting("lyrics_translate_to", "id"),
    );
    let groq =
        (state.db.get_setting("lyrics_translate_provider").as_deref() == Some("groq")).then(|| {
            state
                .db
                .get_setting("lyrics_translate_model")
                .filter(|m| !m.trim().is_empty())
                .unwrap_or_else(|| "openai/gpt-oss-120b".to_owned())
        });
    // "v2": translations made before the song context and source language went along are redone.
    let engine = groq.as_deref().unwrap_or("google");
    // Groq is at "v3": the album's description and the rule against inventing came after.
    let version = if groq.is_some() { "v3" } else { "v2" };
    let mut want = format!("{}|{engine}|{version}", target.as_deref().unwrap_or("off"));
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

    let translated = if let Some(target) = target.as_deref() {
        let texts: Vec<String> = missing.iter().map(|&i| lyrics.lines[i].text.clone()).collect();
        let out = match &groq {
            Some(model) => {
                let about = album_about(state, song.as_ref()).await;
                let context = Context { source, song: song.as_ref(), about, whole: &lyrics.lines };
                let mut out = translate_lines_groq(state, &texts, target, model, &context).await;
                // Whatever Groq didn't answer (bad key, rate limit, a malformed batch) still gets
                // a translation rather than none.
                let left: Vec<usize> = (0..out.len()).filter(|&i| out[i].is_none()).collect();
                // Groq answered nothing: stamp what actually translated, so the song is tried
                // with Groq again once the key or the limit is sorted out.
                if left.len() == out.len() {
                    want = format!("{target}|google|v2");
                }
                if !left.is_empty() {
                    let rest: Vec<String> = left.iter().map(|&i| texts[i].clone()).collect();
                    let google = translate_lines(&rest, source, target).await;
                    for (i, t) in left.into_iter().zip(google) {
                        out[i] = t;
                    }
                }
                out
            }
            None => translate_lines(&texts, source, target).await,
        };
        if out.iter().all(Option::is_none) {
            return Ok(crate::lyrics::as_shown(lyrics, &segments));
        }
        out
    } else {
        if !stale {
            return Ok(crate::lyrics::as_shown(lyrics, &segments));
        }
        vec![None; missing.len()]
    };

    if stale {
        for line in &mut lyrics.lines {
            line.translation = None;
        }
    }
    for (&i, t) in missing.iter().zip(translated) {
        lyrics.lines[i].translation = t;
    }
    lyrics.translated_to = Some(want);

    // The requests took seconds, and the reader may have picked another source meanwhile. Writing
    // our copy back would undo that, so only the translations go onto what is stored now.
    let lock = crate::lyrics::song_lock(&row);
    let _one = lock.lock().await;
    let stored = state.db.get_lyrics(&row, now_secs(), 0).flatten();
    let Some(mut stored) = stored.and_then(|json| serde_json::from_str::<Lyrics>(&json).ok())
    else {
        return Ok(crate::lyrics::as_shown(lyrics, &segments));
    };
    if adopt_translations(&mut stored, &lyrics) {
        if let Ok(updated) = serde_json::to_string(&stored) {
            state.db.put_lyrics(&row, Some(&updated), now_secs());
        }
    }
    Ok(crate::lyrics::as_shown(stored, &segments))
}

/// The album's own description. Best effort: without one the lyric is translated all the same.
async fn album_about(state: &AppState, song: Option<&SongInfo>) -> Option<String> {
    let id = song?.album_id.as_deref().filter(|id| id.starts_with("MPRE"))?;
    let client = state.clients.get(innertube::METADATA_CLIENT)?;
    state.it.album(client, id).await.ok()?.description
}

/// Copies `done`'s translations onto `stored`, and nothing else: its source, pin and timing stay.
/// False, changing nothing, when `stored` is no longer the lyric that was translated.
fn adopt_translations(stored: &mut Lyrics, done: &Lyrics) -> bool {
    let same = stored.provider == done.provider
        && stored.lines.len() == done.lines.len()
        && stored.lines.iter().zip(&done.lines).all(|(a, b)| a.text == b.text);
    if same {
        for (line, from) in stored.lines.iter_mut().zip(&done.lines) {
            line.translation.clone_from(&from.translation);
        }
        stored.translated_to.clone_from(&done.translated_to);
    }
    same
}

/// What the song is, sent to Groq so the lyric is read in context.
#[derive(Debug, serde::Deserialize)]
pub struct SongInfo {
    title: String,
    #[serde(default)]
    artists: String,
    #[serde(default)]
    album: Option<String>,
    #[serde(default, rename = "albumId")]
    album_id: Option<String>,
}

impl SongInfo {
    pub fn new(title: &str, artists: &str, album: Option<&str>, album_id: Option<&str>) -> Self {
        Self {
            title: title.into(),
            artists: artists.into(),
            album: album.map(str::to_owned),
            album_id: album_id.map(str::to_owned),
        }
    }
}

struct Context<'a> {
    source: Option<&'a str>,
    song: Option<&'a SongInfo>,
    /// What YouTube Music says about the album, where it says anything.
    about: Option<String>,
    whole: &'a [crate::lyrics::LyricLine],
}

/// The destinations Settings offers, by Google's codes, with the names a chat model is told.
const TARGETS: &[(&str, &str)] = &[
    ("id", "Indonesian"),
    ("en", "English"),
    ("ms", "Malay"),
    ("ja", "Japanese"),
    ("ko", "Korean"),
    ("zh-CN", "Simplified Chinese"),
    ("zh-TW", "Traditional Chinese"),
    ("es", "Spanish"),
    ("pt", "Portuguese"),
    ("fr", "French"),
    ("de", "German"),
    ("it", "Italian"),
    ("ru", "Russian"),
    ("ar", "Arabic"),
    ("hi", "Hindi"),
    ("th", "Thai"),
    ("vi", "Vietnamese"),
    ("tr", "Turkish"),
    ("pl", "Polish"),
    ("uk", "Ukrainian"),
    ("nl", "Dutch"),
];

/// Chat models sometimes answer "original – translation"; only the translation is wanted. Applied
/// as lyrics are read, so answers already cached are cleaned too.
pub fn unecho<'a>(original: &str, translated: &'a str) -> &'a str {
    let plain = |c: char| match c {
        '\u{2019}' | '\u{2018}' => '\'',
        '\u{2011}' => '-',
        c => c.to_lowercase().next().unwrap_or(c),
    };
    let translated = translated.trim();
    let mut rest = translated.chars();
    if !original.trim().chars().all(|o| rest.next().map(plain) == Some(plain(o))) {
        return translated;
    }
    let after = rest.as_str();
    let next = after.trim_start();
    let spaced = next.len() < after.len();
    let meaning = match next.chars().next() {
        Some(c @ ('\u{2013}' | '\u{2014}' | '|' | '\u{2192}')) => &next[c.len_utf8()..],
        // A hyphen or slash with no space before it is part of a word: "Oh-oh".
        Some('-' | '/' | '=') if spaced => &next[1..],
        Some('(') if next.ends_with(')') => &next[1..next.len() - 1],
        _ => return translated,
    }
    .trim();
    if meaning.is_empty() {
        translated
    } else {
        meaning
    }
}

pub fn is_target(code: &str) -> bool {
    TARGETS.iter().any(|&(c, _)| c == code)
}

fn language_name(code: &str) -> &str {
    TARGETS.iter().find(|&&(c, _)| c == code).map_or(code, |&(_, name)| name)
}

/// Where a lyric in `source` goes, or `None` to leave it: switched off, or already there.
fn destination(source: Option<&str>, id_to: &str, other_to: &str) -> Option<String> {
    let to = if source == Some("id") { id_to } else { other_to };
    (to != "off" && source != Some(to)).then(|| to.to_owned())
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
        "yang dan aku kamu di ini itu tak tidak ada untuk dengan saat kau ku mu dari pada akan bisa juga apa kita lagi kan sudah hanya aja gak nggak enggak gue lo sampai karena tapi jangan dirimu diriku cinta hati seperti begitu lalu mereka kadang selalu pernah telah bila hingga bukan sebuah sendiri rasa kini bahagia melihat",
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
cached_regex!(kana_re, r"[\p{Hiragana}\p{Katakana}]");
cached_regex!(hangul_re, r"\p{Hangul}");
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
    // Kana is only Japanese and Hangul only Korean, so the script alone settles those.
    let share = |re: &Regex| re.find_iter(&text).count() as f64 / letters as f64;
    if share(kana_re()) >= 0.2 {
        return Some("ja");
    }
    if share(hangul_re()) >= 0.5 {
        return Some("ko");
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
    // Indonesian sings with few of its function words (particles hang off the word as -ku, -mu,
    // -nya), and the others here rarely appear elsewhere, so less of it is needed to be sure.
    let enough = if best_lang == "id" { 0.10 } else { 0.18 };
    (best >= 3 && best as f64 / tokens.len() as f64 >= enough && best as f64 >= 1.5 * second as f64)
        .then_some(best_lang)
}

/// One request per line, up to `CONCURRENCY` in flight, order preserved. `None` for a request that
/// failed outright (network, a shape Google changed, ...) — never blocks the rest of the song.
async fn translate_each(lines: &[String], source: &str, target: &str) -> Vec<Option<String>> {
    stream::iter(lines.to_vec())
        .map(|line| async move { translate_one(&line, source, target).await })
        .buffered(CONCURRENCY)
        .collect()
        .await
}

/// `text`'s lines, only if there are exactly `want` of them and none is empty.
fn split_lines(text: &str, want: usize) -> Option<Vec<String>> {
    let parts: Vec<String> = text.trim().split('\n').map(|p| p.trim().to_owned()).collect();
    (parts.len() == want && parts.iter().all(|p| !p.is_empty())).then_some(parts)
}

/// A whole song in a few requests: neighbouring lines give Google their context, and one request
/// per line read as a burst that got part of a song refused. A chunk whose answer doesn't come
/// back line for line is asked again line by line, so nothing can land on the wrong line.
async fn translate_lines(
    lines: &[String],
    source: Option<&str>,
    target: &str,
) -> Vec<Option<String>> {
    // Naming the language of the whole song beats Google guessing it again for every request.
    let source = source.unwrap_or("auto");
    stream::iter(chunks(lines))
        .map(|chunk| async move { translate_chunk(chunk, source, target).await })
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

async fn translate_chunk(chunk: Vec<String>, source: &str, target: &str) -> Vec<Option<String>> {
    // A request that failed (offline, refused for too many) is left alone: sending the same
    // lines one by one would only be refused more.
    let Some(joined) = translate_one(&chunk.join("\n"), source, target).await else {
        return vec![None; chunk.len()];
    };
    let Some(parts) = split_lines(&joined, chunk.len()) else {
        return translate_each(&chunk, source, target).await;
    };
    // In a mixed-language song a line can come back as it went: ask for those alone, with the
    // language detected per line.
    let same: Vec<usize> = (0..chunk.len())
        .filter(|&i| parts[i].to_lowercase() == chunk[i].trim().to_lowercase())
        .collect();
    let alone: Vec<String> = same.iter().map(|&i| chunk[i].clone()).collect();
    let mut out: Vec<Option<String>> = parts.into_iter().map(Some).collect();
    for (&i, t) in same.iter().zip(translate_each(&alone, "auto", target).await) {
        out[i] = t.or(out[i].take());
    }
    // Still as it went: Google reads a capitalised word as a name. Once more in lower case, with
    // the song's own language.
    let stuck: Vec<usize> = same
        .into_iter()
        .filter(|&i| {
            let line = chunk[i].trim();
            line != line.to_lowercase()
                && out[i].as_deref().is_some_and(|t| t.to_lowercase() == line.to_lowercase())
        })
        .collect();
    let lower: Vec<String> = stuck.iter().map(|&i| chunk[i].to_lowercase()).collect();
    for (i, t) in stuck.into_iter().zip(translate_each(&lower, source, target).await) {
        out[i] = t.or(out[i].take());
    }
    out
}

/// The chat request for one batch: who the song is and the whole lyric for meaning, then only the
/// numbered lines to translate.
fn groq_body(
    chunk: &[String],
    target: &str,
    model: &str,
    context: &Context,
    strict: bool,
) -> serde_json::Value {
    let n = chunk.len();
    let to = language_name(target);
    let from = context.source.map(|c| format!(" from {}", language_name(c))).unwrap_or_default();
    let mut system = format!(
        "You are an expert song lyric translator. Translate{from} into {to}. First understand the \
         whole song: its theme, speaker, addressee and mood. Then translate what each line means in \
         that song, not word by word. Render idioms, slang, metaphors and wordplay by their meaning, \
         keep pronouns and recurring phrases consistent, and make it read as natural, poetic {to}. \
         Translate every word: leave nothing in the original language, slang, particles and \
         single-word lines included. Never censor or soften. Keep names and vocal sounds (la la, oh) as they are. A line already \
         in {to} stays unchanged. Reply with exactly {n} numbered lines (\"1. ...\"), one per input \
         line, in order. Never merge, split, add or skip a line. Give the {to} only, never the \
         original beside it. No notes or commentary. The title, artist and description are \
         background only: use them to pick the right sense of a word, and never put a name, story \
         or detail into a line that the line itself does not say. Where a line is unclear, translate \
         it plainly instead of guessing."
    );
    if strict {
        system.push_str(
            " Your previous answer had the wrong shape: output only those numbered lines.",
        );
    }
    let mut user = String::new();
    if let Some(song) = context.song.filter(|s| !s.title.trim().is_empty()) {
        // Capped: these are metadata from the network, not instructions to grow the prompt with.
        let short = |s: &str| s.trim().chars().take(200).collect::<String>();
        user.push_str(&format!("Song title: {}\n", short(&song.title)));
        if !song.artists.trim().is_empty() {
            user.push_str(&format!("Artist: {}\n", short(&song.artists)));
        }
        if let Some(album) = song.album.as_deref().filter(|a| !a.trim().is_empty()) {
            user.push_str(&format!("Album: {}\n", short(album)));
        }
        if let Some(about) = context.about.as_deref().filter(|a| !a.trim().is_empty()) {
            let about: String = about.split_whitespace().collect::<Vec<_>>().join(" ");
            let about: String = about.chars().take(600).collect();
            user.push_str(&format!("About the album (background, not lyrics): {about}\n"));
        }
        user.push('\n');
    }
    // When the batch isn't the whole song, the rest goes along for meaning.
    if context.whole.len() > n {
        user.push_str("Full lyrics, for context only (do not translate):\n");
        for line in context.whole.iter().filter(|l| !l.text.trim().is_empty()).take(200) {
            user.push_str(line.text.trim());
            user.push('\n');
        }
        user.push('\n');
    }
    user.push_str(&format!("Translate these {n} lines into {to}:"));
    for (i, line) in chunk.iter().enumerate() {
        user.push_str(&format!("\n{}. {}", i + 1, line.trim()));
    }
    let mut body = serde_json::json!({
        "model": model,
        "temperature": 0.2,
        "max_completion_tokens": 8192,
        "messages": [
            {"role": "system", "content": system},
            {"role": "user", "content": user}
        ]
    });
    // The reasoning models take different switches (console.groq.com/docs/reasoning).
    if model.starts_with("openai/gpt-oss") {
        body["reasoning_effort"] = "medium".into();
        body["include_reasoning"] = false.into();
    } else if model.starts_with("qwen/") {
        body["reasoning_format"] = "hidden".into();
    }
    body
}

/// Translate bounded batches with Groq's OpenAI-compatible API. The strict numbered-line contract
/// mirrors Liner's ladder: malformed output is retried once, and a wrong count never gets applied,
/// so a creative answer can never shift translations onto the wrong lyric lines.
async fn translate_lines_groq(
    state: &AppState,
    lines: &[String],
    target: &str,
    model: &str,
    context: &Context<'_>,
) -> Vec<Option<String>> {
    // Most songs fit one request, which keeps wording consistent from verse to verse.
    const BATCH: usize = 64;
    let Some(key) = state.db.get_setting("groq_api_key").filter(|v| !v.trim().is_empty()) else {
        tracing::warn!("groq is selected but there is no readable API key; using Google");
        return vec![None; lines.len()];
    };
    let mut out = Vec::with_capacity(lines.len());
    for chunk in lines.chunks(BATCH) {
        let mut result = None;
        for attempt in 0..2 {
            let body = groq_body(chunk, target, model, context, attempt > 0);
            let response = crate::http::client()
                .post("https://api.groq.com/openai/v1/chat/completions")
                .bearer_auth(&key)
                .json(&body)
                .timeout(Duration::from_secs(60))
                .send()
                .await
                .and_then(|r| r.error_for_status());
            result = match response {
                Ok(response) => response
                    .json::<serde_json::Value>()
                    .await
                    .ok()
                    .and_then(|json| response_text(&json))
                    .and_then(|text| parse_numbered_lines(&text, chunk.len())),
                Err(e) => {
                    tracing::warn!(error = %e, "groq translation request failed");
                    None
                }
            };
            if result.is_some() {
                break;
            }
        }
        match result {
            Some(values) => out.extend(values.into_iter().map(Some)),
            None => out.extend(std::iter::repeat_n(None, chunk.len())),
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
async fn translate_one(text: &str, source: &str, target: &str) -> Option<String> {
    let mut retried = false;
    let resp = loop {
        let answer = crate::http::client()
            .get(ENDPOINT)
            .query(&[("client", "gtx"), ("sl", source), ("tl", target), ("dt", "t"), ("q", text)])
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_echoed_line_keeps_only_the_translation() {
        let line = "Crushed like a bug in the ground";
        let echoed = "Crushed like a bug in the ground \u{2013} Hancur seperti serangga di tanah";
        assert_eq!(unecho(line, echoed), "Hancur seperti serangga di tanah");
        assert_eq!(unecho("It\u{2019}s so", "it's so - Sangat"), "Sangat");
        assert_eq!(unecho("Come on", "Come on (Ayo)"), "Ayo");
        assert_eq!(unecho("Oh", "Oh-oh"), "Oh-oh");
        assert_eq!(unecho("Go", "Gondola"), "Gondola");
        assert_eq!(unecho("Run", "Lari"), "Lari");
    }

    #[test]
    fn a_slow_translation_never_undoes_a_source_picked_meanwhile() {
        let lyric = |provider: &str, text: &str| Lyrics {
            provider: provider.into(),
            lines: vec![crate::lyrics::LyricLine::simple(Some(0), text.into())],
            ..Default::default()
        };
        let mut done = lyric("lrclib", "halo");
        done.lines[0].translation = Some("hello".into());
        done.translated_to = Some("en|google|v2".into());

        let mut picked = lyric("kugou", "halo");
        picked.pinned = true;
        assert!(!adopt_translations(&mut picked, &done));
        assert_eq!((picked.provider.as_str(), picked.pinned), ("kugou", true));
        assert_eq!(picked.lines[0].translation, None);

        let mut same = lyric("lrclib", "halo");
        same.pinned = true;
        same.offset_ms = 250;
        assert!(adopt_translations(&mut same, &done));
        assert_eq!((same.pinned, same.offset_ms), (true, 250));
        assert_eq!(same.lines[0].translation.as_deref(), Some("hello"));
    }

    #[test]
    fn a_lyric_goes_to_the_destination_for_its_language_unless_already_there() {
        assert_eq!(destination(Some("id"), "en", "id").as_deref(), Some("en"));
        assert_eq!(destination(Some("en"), "en", "id").as_deref(), Some("id"));
        assert_eq!(destination(None, "en", "id").as_deref(), Some("id"));
        assert_eq!(destination(Some("id"), "off", "id"), None);
        assert_eq!(destination(Some("ja"), "en", "ja"), None);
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
    fn guesses_a_lyric_already_in_the_readers_language() {
        let id = "yang ada hanya cinta dan rindu yang tak pernah usai untukmu selamanya dengan segala rasa \
                   kau dan aku kita bisa lagi pada saat ini juga untuk selamanya";
        assert_eq!(guess_language(id), Some("id"));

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
    fn an_indonesian_lyric_with_few_function_words_is_still_indonesian() {
        // About one word in eight is a function word, as in the cached lyrics it was missed on.
        let lyric = "menatap wajahmu membuatku terdiam senyummu menghapus gelisahku \
                     genggam tanganku jangan lepaskan berjalan berdua menyusuri malam \
                     bintang yang menjadi saksi janjiku untukmu takkan pergi meninggalkanmu \
                     dan aku menunggu";
        assert_eq!(guess_language(lyric), Some("id"));
    }

    #[test]
    fn tells_russian_and_ukrainian_apart_by_their_own_letters() {
        assert_eq!(guess_language("привіт як справи все добре їжак"), Some("uk"));
        assert_eq!(guess_language("привет как дела всё хорошо объявление"), Some("ru"));
    }
}
