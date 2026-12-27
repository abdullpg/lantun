//! The lyrics editor: source text, LRC files, saving and offsets.

use super::*;

/// What the lyric editor opens with.
#[derive(Debug, Default, Serialize)]
pub struct EditorStart {
    /// The song's lyrics as their provider sent them, or `None` when nothing has any.
    pub lyrics: Option<Lyrics>,
    /// The revision the service has live for the song, which a submission must name as its base.
    /// `None` when it has none, or couldn't be asked.
    pub base_revision: Option<i64>,
}

/// The song's lyrics for the lyric editor, without `romanize::fill`: a reading this app worked
/// out is not the source's, and the editor's lines are what get submitted. When the service has a
/// live lyric for the song, those are its own lines (a cached copy from before singers and
/// background vocals were kept lacks them) and its revision; otherwise the same lyrics the panel
/// shows (cached, or down the provider list).
pub async fn editor_start(state: &AppState, req: LyricsRequest) -> EditorStart {
    let id = req.video_id.clone();
    let mut live = crate::limusic::live(&filed_id(state, &id)).await;
    let mut lyrics = live.as_mut().and_then(|l| l.lyrics.take());
    if lyrics.is_none() {
        lyrics = cached_or_fetched(state, req).await;
        // That walk can find the lyric on another upload of the song: an edit is to that one.
        if live.is_none() && filed_id(state, &id) != id {
            live = crate::limusic::live(&filed_id(state, &id)).await;
            lyrics = live.as_mut().and_then(|l| l.lyrics.take()).or(lyrics);
        }
    }
    EditorStart {
        lyrics: lyrics.filter(|l| !l.instrumental),
        base_revision: live.map(|l| l.revision),
    }
}

/// One provider's lyrics for the lyric editor's source chooser: the source picker's preview minus
/// `romanize::fill`, for the reason `editor_start` gives. An instrumental answer is no lyrics here.
pub async fn editor_source(
    state: &AppState,
    req: LyricsRequest,
    id: &str,
) -> Result<Option<Lyrics>, String> {
    Ok(preview(state, req, id).await?.filter(|l| !l.instrumental))
}

/// The most text `parse_file` reads. A long song word by word as TTML is about 100 KB.
pub(super) const FILE_MAX_BYTES: usize = 1024 * 1024;

pub(super) fn lrc_time(ms: u64) -> String {
    let cs = ms / 10 + u64::from(ms % 10 >= 5);
    format!("{:02}:{:02}.{:02}", cs / 6000, cs / 100 % 60, cs % 100)
}

/// The words' text with the spaces put back where the line's own text has them between a word and
/// the next one found in it. Some sources send bare words ("Hello", "world"), and a lyric improved
/// from one keeps them in the lines nobody touched, which would read as one run-together word.
/// Text the words don't have (a comma) has no timing and stays out, as in the editor's `wordsOf`.
pub(super) fn spaced_words(line: &LyricLine, words: &[LyricWord]) -> Vec<String> {
    let collapse = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let joined: String = words.iter().map(|w| w.text.as_str()).collect();
    if collapse(&joined) == collapse(&line.text) {
        return words.iter().map(|w| w.text.clone()).collect();
    }
    // Where each word is in the line, in order: a start and an end, `None` when it isn't there.
    let mut at = 0;
    let found: Vec<Option<(usize, usize)>> = words
        .iter()
        .map(|w| {
            let bare = w.text.trim();
            let start = at + line.text[at..].find(bare).filter(|_| !bare.is_empty())?;
            at = start + bare.len();
            Some((start, at))
        })
        .collect();
    words
        .iter()
        .enumerate()
        .map(|(i, w)| {
            let Some((_, end)) = found[i] else { return w.text.clone() };
            let next = found[i + 1..].iter().flatten().next().map_or(line.text.len(), |f| f.0);
            let bare = w.text.trim();
            if i + 1 < words.len() && line.text[end..next].contains(char::is_whitespace) {
                format!("{bare} ")
            } else {
                bare.to_owned()
            }
        })
        .collect()
}

/// Word-synced lines as Enhanced LRC: a `[mm:ss.cc]` row per line and a `<mm:ss.cc>` tag at each
/// word, with a closing tag where a pause follows. Untimed lines are left out.
pub fn to_elrc(lines: &[LyricLine]) -> String {
    let mut rows = Vec::new();
    for line in lines {
        let Some(start) = line.time_ms else { continue };
        let words = line.words.as_deref().unwrap_or_default();
        if words.is_empty() {
            rows.push((start, line.text.replace(['\r', '\n'], " ")));
            continue;
        }
        let texts = spaced_words(line, words);
        // LRC has one timing stream per row. Put overlapping backing vocals on their own row.
        for bg in [false, true] {
            let mut voice = words.iter().zip(&texts).filter(|(w, _)| w.bg == bg).peekable();
            let Some((first, _)) = voice.peek() else { continue };
            let cue = if bg { first.start_ms } else { start };
            let mut body = String::new();
            while let Some((word, text)) = voice.next() {
                body.push_str(&format!("<{}>", lrc_time(word.start_ms)));
                body.push_str(&text.replace(['\r', '\n'], " "));
                // Without a closing tag a reader holds the word until the next word starts.
                if voice.peek().map(|(w, _)| w.start_ms) != Some(word.end_ms) {
                    body.push_str(&format!("<{}>", lrc_time(word.end_ms)));
                }
            }
            rows.push((cue, body));
        }
    }
    rows.sort_by_key(|(cue, _)| *cue);
    rows.into_iter().map(|(cue, text)| format!("[{}]{}\n", lrc_time(cue), text)).collect()
}

/// "Artist - Title.lrc", the name players look for beside the audio file. Only what a file name
/// can't hold is taken out (`<>:"/\|?*` and control characters), and it stays well under the 255
/// bytes Linux allows, cut at a whole character.
pub fn lrc_file_name(title: &str, artists: &str) -> String {
    let clean = |s: &str| {
        let s: String = s
            .chars()
            .map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { ' ' } else { c })
            .collect();
        s.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    let name =
        [clean(artists), clean(title)].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>();
    let mut out = String::new();
    for c in name.join(" - ").chars() {
        if out.len() + c.len_utf8() > 200 {
            break;
        }
        out.push(c);
    }
    let out = out.trim_end();
    format!("{}.lrc", if out.is_empty() { "lyrics" } else { out })
}

/// A lyric file's lines for the editor, by the same parsers the providers go through. Empty for
/// plain text, which has nothing to parse: the editor takes it line by line as it is.
pub fn parse_file(text: &str) -> Result<Vec<LyricLine>, String> {
    if text.len() > FILE_MAX_BYTES {
        return Err("too_large".into());
    }
    Ok(parse_lrc_or_ttml(text))
}

/// Nudge a song's timing. Pins what it applies to, so the nudge isn't lost to a reorder that would
/// fetch lyrics timed differently. Only a cached song can keep one; the view still applies it. The
/// song's lyrics on its music video (`on_video`) are nudged where they are cached, the song's row.
pub async fn set_offset(state: &AppState, video_id: &str, offset_ms: i64) {
    let Some((id, mut l, _)) = cached_row(state, video_id).await else { return };
    l.offset_ms = offset_ms;
    l.pinned = true;
    // Lined up by hand: the highlight comes on.
    if std::mem::take(&mut l.unaligned) {
        l.synced = true;
    }
    if let Ok(json) = serde_json::to_string(&l) {
        state.db.put_lyrics(&id, Some(&json), now_secs());
    }
}
