//! Asking the providers and choosing the best answer.

use super::*;

/// Down the user's list. Second value: cache the outcome. A hit only when the track's length was
/// known (the fuzzy providers land on wrong *cuts* without it, lyrics seconds off the audio) or the
/// provider matched the video itself; a miss only when some provider answered rather than merely
/// erroring (offline must not poison the cache with a 24h "no lyrics").
pub(super) async fn fetch(state: &AppState, req: LyricsRequest) -> (Option<Lyrics>, Cache) {
    let tidy = tidied(&req);
    let first = walk(state, req).await;
    // Nothing under YouTube's own naming: ask once more the way a lyrics catalogue files it.
    match tidy {
        Some(tidy) if first.0.is_none() => match walk(state, tidy).await {
            (None, again) => (None, if again == Cache::Yes { first.1 } else { again }),
            hit => hit,
        },
        _ => first,
    }
}

/// The request with the title and artist stripped of what YouTube adds and catalogues don't file:
/// "(Official Video)", "feat. X", an "Artist - " prefix, " - Topic", every artist but the first.
/// `None` when there is nothing to strip, or the user typed the search.
pub(super) fn tidied(req: &LyricsRequest) -> Option<LyricsRequest> {
    if req.searched {
        return None;
    }
    let artists = req.artists.trim().trim_end_matches(" - Topic");
    let artist = artists.split([',', '&']).next().unwrap_or_default().trim();
    let mut title = search_title(&req.title);
    if let Some((left, right)) = title.split_once(" - ") {
        // Only a prefix that names the artist: "Song - Remastered" must not become "Remastered".
        let (left, name) = (left.trim().to_lowercase(), artist.to_lowercase());
        if !name.is_empty() && (left.contains(&name) || name.contains(&left)) {
            title = right.trim().to_owned();
        }
    }
    for mark in [" feat. ", " ft. ", " Feat. ", " Ft. "] {
        if let Some(at) = title.find(mark) {
            title.truncate(at);
        }
    }
    (!title.is_empty() && (title != req.title || artist != req.artists)).then(|| LyricsRequest {
        video_id: req.video_id.clone(),
        title,
        artists: artist.to_owned(),
        album: req.album.clone(),
        duration: req.duration,
        searched: false,
    })
}

pub(super) async fn walk(state: &AppState, mut req: LyricsRequest) -> (Option<Lyrics>, Cache) {
    let next = resolve(state, &mut req).await;
    if let Err(e) = &next {
        tracing::debug!(error = %e, "lyrics: next() failed");
        // Not yet noted as down: ask now, and stop here if it is.
        if !crate::http::network_reachable().await {
            return (None, Cache::No);
        }
    }
    let (req, next) = (&req, &next);
    let cacheable =
        |id: &str| req.duration.is_some() || matches!(id, "youtube" | "unison" | "limusic");
    let prefer_words = state.db.get_setting("lyrics_prefer_words").as_deref() != Some("false");

    // Provider i starts at i × STAGGER instead of after provider i-1 answers (#482): a song with no
    // synced lyrics anywhere used to wait on every provider in turn, ~10s. Answers are read as they
    // land, and dropping `answers` once the wait is over cancels whatever is in flight or unsent.
    let started = std::time::Instant::now();
    let mut answers: FuturesUnordered<_> = start_slots(asked_order(state))
        .into_iter()
        .enumerate()
        .map(|(rank, (id, slot))| async move {
            tokio::time::sleep(STAGGER * slot).await;
            let answer = tokio::time::timeout(PROVIDER_BUDGET, ask(id, state, req, next))
                .await
                .unwrap_or_else(|_| Err("timed out".into()));
            (rank, id, answer)
        })
        .collect();

    let mut definitive = false;
    let mut errored = false;
    // Every answer with its provider's place in the user's order, compared once the wait is over.
    let mut hits: Vec<(usize, Lyrics)> = Vec::new();
    // Set by the first answer good enough to stop at: how long the others have to beat it.
    let mut until: Option<tokio::time::Instant> = None;
    loop {
        let (rank, id, answer) = match until {
            Some(by) => match tokio::time::timeout_at(by, answers.next()).await {
                Ok(Some(item)) => item,
                Ok(None) | Err(_) => break,
            },
            None => match answers.next().await {
                Some(item) => item,
                None => break,
            },
        };
        tracing::debug!(
            provider = id,
            ms = started.elapsed().as_millis() as u64,
            "lyrics: answered"
        );
        match answer {
            Ok(hit) => {
                definitive = true;
                let Some(l) = hit else { continue };
                if settles(&l, prefer_words) && !overruns(&l, req.duration) {
                    let wait = if sure(&l) { GRACE } else { COMPARE };
                    let by = tokio::time::Instant::now() + wait;
                    until = Some(until.map_or(by, |u| u.min(by)));
                } else if prefer_words && l.synced && !overruns(&l, req.duration) {
                    // A line-synced answer is in hand: word timing gets this long to show up.
                    let by = tokio::time::Instant::now() + WORDS_WAIT;
                    until = Some(until.map_or(by, |u| u.min(by)));
                }
                hits.push((rank, l));
            }
            Err(e) => {
                errored = true;
                tracing::debug!(provider = id, error = %e, "lyrics: provider failed");
            }
        }
    }
    let keep = |hit: bool| if hit { Cache::Yes } else { Cache::No };
    hits.sort_by_key(|(rank, _)| *rank);
    let (mut timed, rest): (Vec<Lyrics>, Vec<Lyrics>) = hits
        .into_iter()
        .map(|(_, l)| l)
        .partition(|l| (l.synced || l.instrumental) && !overruns(l, req.duration));
    let best = match pick_best(&timed, req.duration, prefer_words) {
        Some(i) => Some(timed.swap_remove(i)),
        // Nothing timed to this cut: plain text before lines timed to another one.
        None => {
            let (misfit, plain): (Vec<Lyrics>, Vec<Lyrics>) =
                rest.into_iter().partition(|l| l.synced);
            plain.into_iter().chain(misfit).next()
        }
    };
    match best {
        Some(l) => {
            send_hint(state, req, &l);
            let cache = cacheable(&l.provider);
            (Some(l), keep(cache))
        }
        None if definitive && errored => (None, Cache::Briefly),
        None => (None, keep(definitive)),
    }
}

/// The user's order, minus the plugin slot when no plugin can fill it: its empty answer would
/// read as "asked, nothing there" and get a miss cached while offline.
fn asked_order(state: &AppState) -> Vec<(&'static str, bool)> {
    let mut order = provider_order(state.db.get_setting("lyrics_providers").as_deref());
    if !crate::plugins::events::has_lyric_source(state) {
        order.retain(|(id, _)| *id != "plugins");
    }
    order
}

/// The best of several synced answers, as an index. They come in the user's order, which only
/// breaks a tie: what decides is measured (`quality`). With `prefer_words`, line-synced answers
/// stand aside whenever a word-timed one is there.
pub(super) fn pick_best(
    answers: &[Lyrics],
    duration: Option<f64>,
    prefer_words: bool,
) -> Option<usize> {
    let words_only = prefer_words && answers.iter().any(word_timed);
    let mut best: Option<(u32, usize)> = None;
    for (i, l) in answers.iter().enumerate() {
        if words_only && !word_timed(l) && !l.instrumental {
            continue;
        }
        let score = quality(l, answers, duration);
        if best.map_or(true, |(top, _)| score > top) {
            best = Some((score, i));
        }
    }
    best.map(|(_, i)| i)
}

/// Why a lyric is a good or a poor one, for the source picker: the measures `quality` scores.
#[derive(Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsFacts {
    /// Of the `compared` other answers sharing lines with it, how many start them when it does.
    pub agreed: usize,
    pub compared: usize,
    /// Its sung lines, and the most any answer has.
    pub lines: usize,
    pub most_lines: usize,
    /// It carries word times, but they are only the line's length cut into equal parts.
    pub even_words: bool,
}

pub(super) fn measure(shown: &Lyrics, others: &[Lyrics]) -> LyricsFacts {
    let sung = |l: &Lyrics| l.lines.iter().filter(|x| !x.text.trim().is_empty()).count();
    let agreed: Vec<bool> = others
        .iter()
        .filter(|o| !std::ptr::eq(*o, shown))
        .filter_map(|o| median_gap(shown, o).map(|gap| gap <= 1.0))
        .collect();
    LyricsFacts {
        agreed: agreed.iter().filter(|a| **a).count(),
        compared: agreed.len(),
        lines: sung(shown),
        most_lines: others.iter().map(sung).chain([sung(shown)]).max().unwrap_or(0),
        even_words: word_timed(shown) && word_share(shown) == 0.0,
    }
}

/// `measure` for the lyrics a song shows now, against every other source saved for it.
pub async fn facts(state: &AppState, video_id: &str) -> Option<LyricsFacts> {
    let (_, shown, segments) = cached_row(state, video_id).await?;
    let shown = if segments.is_empty() { shown } else { onto_video(shown, &segments) };
    let shown = unsync_flat(decode_cached(shown));
    let others: Vec<Lyrics> = state
        .db
        .lyrics_sources(video_id)
        .into_iter()
        .filter(|(provider, _)| *provider != shown.provider)
        .filter_map(|(_, json)| from_saved(&json?))
        .filter(|l| l.synced)
        .collect();
    shown.synced.then(|| measure(&shown, &others))
}

/// What can be measured about one answer against the track and the other answers:
/// real word timing (40), no lines missing next to the fullest answer (30), starting its lines
/// when the others do (30), ending where the track does (20), and being filed under this very
/// upload (15). An instrumental verdict ends the question outright.
pub(super) fn quality(l: &Lyrics, answers: &[Lyrics], duration: Option<f64>) -> u32 {
    if l.instrumental {
        return u32::MAX;
    }
    let facts = measure(l, answers);
    let most = facts.most_lines.max(1);
    let mut score = (40.0 * word_share(l)) as u32 + (30 * facts.lines / most) as u32;
    if facts.compared > 0 {
        score += (30 * facts.agreed / facts.compared) as u32;
    }
    if duration
        .filter(|d| *d > 0.0)
        .zip(last_cue_secs(l))
        .is_some_and(|(d, last)| last >= d * 0.5 && last <= d + 2.0)
    {
        score += 20;
    }
    if filed_by_video(l) {
        score += 15;
    }
    score
}

pub(super) fn filed_by_video(l: &Lyrics) -> bool {
    matches!(l.provider.as_str(), "limusic" | "unison")
}

/// An answer not worth waiting to compare: real word timing, filed under this very upload.
pub(super) fn sure(l: &Lyrics) -> bool {
    l.instrumental || (filed_by_video(l) && word_share(l) > 0.8)
}

/// The share of sung lines timed word by word, 0 when the word timings are made up: some sources
/// cut each line's length into equal parts, which sweeps smoothly and matches nothing sung.
pub(super) fn word_share(l: &Lyrics) -> f64 {
    let sung: Vec<&LyricLine> = l.lines.iter().filter(|x| !x.text.trim().is_empty()).collect();
    let timed: Vec<&[LyricWord]> =
        sung.iter().filter_map(|x| x.words.as_deref()).filter(|w| !w.is_empty()).collect();
    let long: Vec<&&[LyricWord]> = timed.iter().filter(|w| w.len() >= 3).collect();
    let even = long
        .iter()
        .filter(|w| {
            let lengths = w.iter().map(|w| w.end_ms.saturating_sub(w.start_ms));
            lengths.clone().max().unwrap_or(0) - lengths.min().unwrap_or(0) <= 10
        })
        .count();
    if sung.is_empty() || (long.len() >= 3 && even * 5 >= long.len() * 4) {
        return 0.0;
    }
    sung.iter().filter(|x| sound(x)).count() as f64 / sung.len() as f64
}

/// Whether a line's word timings can be followed by eye: they run forward, start with the line,
/// and are not mostly instants.
fn sound(line: &LyricLine) -> bool {
    let Some(words) = line.words.as_deref().filter(|w| !w.is_empty()) else { return false };
    // Background vocals overlap the lead, so they are left out of the order check.
    let lead: Vec<&LyricWord> = words.iter().filter(|w| !w.bg).collect();
    let forward = lead.windows(2).all(|p| p[0].start_ms <= p[1].start_ms);
    let on_time = lead.first().zip(line.time_ms).is_none_or(|(w, at)| w.start_ms + 1500 >= at);
    let instants = lead.iter().filter(|w| w.end_ms <= w.start_ms).count();
    forward && on_time && instants * 2 <= lead.len()
}

/// The typical distance in seconds between where two answers start the same lines. `None` with
/// fewer than three lines in common. A repeated line is matched to its nearest repeat.
pub(super) fn median_gap(a: &Lyrics, b: &Lyrics) -> Option<f64> {
    let key = |t: &str| {
        t.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>()
    };
    let mut starts: std::collections::HashMap<String, Vec<u64>> = Default::default();
    for line in &b.lines {
        if let Some(at) = line.time_ms {
            starts.entry(key(&line.text)).or_default().push(at);
        }
    }
    let mut gaps: Vec<u64> = a
        .lines
        .iter()
        .filter_map(|line| {
            let at = line.time_ms?;
            let k = key(&line.text);
            (k.chars().count() >= 2).then_some(())?;
            starts.get(&k)?.iter().map(|other| other.abs_diff(at)).min()
        })
        .collect();
    gaps.sort_unstable();
    (gaps.len() >= 3).then(|| gaps[gaps.len() / 2] as f64 / 1000.0)
}

/// Whether a synced lyric still has lines to sing well after the track is over, which means it was
/// timed to another cut. Lyrics filed by video id are timed to this upload and are trusted.
pub(super) fn overruns(l: &Lyrics, duration: Option<f64>) -> bool {
    l.synced
        && !matches!(l.provider.as_str(), "limusic" | "unison")
        && duration
            .filter(|d| *d > 0.0)
            .zip(last_cue_secs(l))
            .is_some_and(|(d, last)| last > d + 8.0)
}

/// Lyrics of a longer cut that nobody lined up by hand: shown without a highlight, which would
/// point at the wrong words, until nudged (`set_offset`). The fallback and a hand-picked source
/// both get this far with them.
pub(super) fn off_cut(l: &mut Lyrics, duration: Option<f64>) -> bool {
    let off = l.offset_ms == 0 && overruns(l, duration);
    if off {
        l.synced = false;
        l.unaligned = true;
    }
    off
}

/// A synced lyric's own last cue, in seconds: the cheapest signal for "is this actually the same
/// cut" available once a provider has already done its own matching — a recording even a few
/// seconds longer or shorter than the track drifts audibly by the last line.
pub(super) fn last_cue_secs(l: &Lyrics) -> Option<f64> {
    l.lines.iter().rev().find_map(|line| line.time_ms).map(|ms| ms as f64 / 1000.0)
}

/// The switched-on providers with the `STAGGER` slot each starts in. Limusic takes none: the source
/// after it starts alongside it, or every song Limusic doesn't hold yet would reach the others
/// 300 ms later than it did before Limusic was first in the list.
pub(super) fn start_slots(order: Vec<(&'static str, bool)>) -> Vec<(&'static str, u32)> {
    let mut slot = 0;
    order
        .into_iter()
        .filter(|(_, on)| *on)
        .map(|(id, _)| {
            let at = slot;
            if id != "limusic" {
                slot += 1;
            }
            (id, at)
        })
        .collect()
}

/// An answer `fetch` stops at: nothing a source further down could beat. Synced beats plain, and with
/// `prefer_words` word-timed (the UI's `lyricsKind` "words") beats line-synced too.
pub(super) fn settles(l: &Lyrics, prefer_words: bool) -> bool {
    l.instrumental || (l.synced && (word_timed(l) || !prefer_words))
}

pub(super) fn word_timed(l: &Lyrics) -> bool {
    l.lines.iter().any(|l| l.words.as_ref().is_some_and(|w| !w.is_empty()))
}

/// YouTube Music's own lyrics: the timed ones its mobile app shows, else the plain text under
/// YouTube's attribution ("Source: Musixmatch"). Region-licensed, so often absent.
pub(super) async fn youtube_get(
    state: &AppState,
    next: &Result<Option<NextResult>, String>,
) -> Result<Option<Lyrics>, String> {
    // A next() answer with no lyrics tab IS "YouTube has no lyrics".
    let bid = match next {
        Ok(n) => n.as_ref().and_then(|n| n.lyrics_browse_id.clone()),
        Err(e) => return Err(e.clone()),
    };
    let Some(bid) = bid else { return Ok(None) };
    if let Some(client) = state.clients.get(innertube::LYRICS_TIMED_CLIENT) {
        match state.it.lyrics_timed(client, &bid).await {
            Ok(lines) if !lines.is_empty() => {
                return Ok(Some(Lyrics {
                    source: "YouTube Music".into(),
                    synced: true,
                    lines: lines
                        .into_iter()
                        .map(|l| LyricLine::simple(Some(l.time_ms), l.text))
                        .collect(),
                    ..Default::default()
                }));
            }
            Ok(_) => {}
            Err(e) => tracing::debug!(error = %e, "lyrics: timed browse failed"),
        }
    }
    let client = state.clients.get(innertube::METADATA_CLIENT).ok_or("no metadata client")?;
    let plain = state.it.lyrics_plain(client, &bid).await.map_err(|e| e.to_string())?;
    Ok(plain.and_then(|p| {
        let source = p.footer.unwrap_or_else(|| "YouTube Music".into());
        plain_from_text(Some(&p.text), &source)
    }))
}
