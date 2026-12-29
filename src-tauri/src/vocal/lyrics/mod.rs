//! Lyrics fetching.
//!
//! Every provider sits in one list the user orders and switches off in Settings (`lyrics_providers`,
//! read by `provider_order`). A fresh install asks them in `PROVIDERS` order:
//!
//! 0. **Limusic** (`lyrics.limusic.app`, our own): word-timed lyrics filed by video id. It fills
//!    itself from Unison and LyricsPlus (`send_hint`), so it answers for those songs first.
//! 1. **Unison** (Better Lyrics' crowdsourced database, #342): community syncs, mostly word-timed
//!    TTML, filed by video id, so timed to the exact upload playing.
//! 2. **LyricsPlus** (YouLyPlus' backend): Apple Music lyrics as KPOE JSON, word-timed, with
//!    Apple's own romanization. Checked against our length, since its search strays.
//! 3. **Lrc.Red**: Apple's catalogue keyed by ISRC, word-timed for most popular songs, some of
//!    them by a model rather than by Apple. It took Boidu's place (#814): Boidu only answered from
//!    a cache, and refused 7 of 16 less-known songs, 5 of which Lrc.Red has word-timed.
//! 4. **LRCLIB**: `/api/get` (exact), then `/api/search` (fuzzy, ±5s). Free, no key, best coverage.
//! 5. **YouTube Music**: `next(videoId)` → lyrics browseId → mobile-client browse
//!    (`timedLyricsData`), else the plain text with YouTube's attribution.
//! 6. **Netease / QQ / Kugou**: synced LRC, plus translations from Netease. Search hits are matched
//!    on length (`best_by_duration`); these catalogues rank remixes next to originals.
//! 7. **Genius**: unofficial, no key, plain text only — the lyrics page's `data-lyrics-container`
//!    blocks, scraped without a DOM. Last resort, like liner's (`docs/SOURCES.md`): its own page
//!    layout can change without notice, and a failed scrape is just "no lyrics", never an error.
//! 8. **lyrics.ovh**: free, keyless, plain text, community-run. Last resort too, asked after Genius
//!    only because it comes last in `PROVIDERS` — plain sources never outrank a synced one anyway.
//!
//! Synced beats plain: the first synced answer down the list wins, and only when none is synced
//! does the first plain one. Each provider returns its own best (synced if it has it), so the
//! plain pass costs no second request. With `lyrics_prefer_words` on, word-timed beats line-synced
//! the same way, at the cost of waiting on every provider for a song nobody has word-timed.
//! Once something wins the walk, providers already running (not ones still waiting on their
//! `STAGGER` slot) get one short `GRACE` window to outscore it on actual fit — a length that
//! matches the track, or word timing over line timing (`better`) — so two providers that both
//! answer around the same time are picked between on accuracy, not on whoever happened first.
//!
//! Results are cached in SQLite (`lyrics_cache`): hits forever, "no lyrics" verdicts for 24h.
//! A cached hit is shown as it is and brought up to date behind it (`refresh_stale`): Limusic's
//! own lyric is checked for a newer revision once a day, any other one asks Limusic once a week
//! whether it has the song by now.
//! A run where every provider merely *errored* (offline) caches nothing, so lyrics come back
//! when the network does. A song's source picked by hand in the lyrics footer (`choose_source`),
//! or its timing nudged (`set_offset`), is `pinned` and outlives a change to the order. A pinned
//! Limusic lyric still follows its revisions: picking Limusic picks its lyric, not one version of it
//! (#722).
//! Everything is best-effort: a lyrics failure is never a user error.

use std::collections::{BTreeMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use futures_util::stream::{FuturesUnordered, StreamExt};
use innertube::NextResult;
use serde::{Deserialize, Serialize};
use tauri::{Emitter, Manager};

use crate::db::Db;
use crate::state::AppState;

mod align;
mod editor;
pub(crate) use editor::*;
mod cache;
pub(crate) use cache::*;
mod offline;
pub(crate) use offline::*;
mod sources;
use sources::*;
mod picking;
pub(crate) use picking::*;
mod lrclib;
pub(crate) use lrclib::*;
mod community;
pub(crate) use community::*;
mod wordsync;
use wordsync::*;
mod asia;
use asia::*;
mod plain;
use plain::*;
mod formats;
use formats::*;

/// How long a cached "no lyrics found" verdict suppresses refetching.
const MISS_TTL_SECS: i64 = 24 * 3600;

/// How long it does when some provider errored instead of answering: it may well have had it.
const FLAKY_MISS_SECS: i64 = 10 * 60;

/// Whether a `fetch` outcome is kept, and for how long if it is a miss.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Cache {
    No,
    Yes,
    Briefly,
}

/// How old a cached Limusic lyric gets before its revision is looked at again: an edit approved
/// since should reach the people who already have the song.
const RECHECK_LIMUSIC_SECS: i64 = 24 * 3600;

/// How old any other cached lyric gets before Limusic is asked whether it has the song by now.
const RECHECK_OTHER_SECS: i64 = 7 * 24 * 3600;

/// How far apart `fetch` starts the providers. A first answer takes ~0.4-0.7s (timed 2026-10-16),
/// so a hit at the top of the list usually sends one or two requests below it, and a miss
/// everywhere costs about the slowest provider plus 7 × this instead of all of them added up.
const STAGGER: Duration = Duration::from_millis(300);

/// After an answer nothing needs comparing with (`sure`), how long already-running providers get
/// all the same. Under one `STAGGER` slot: long enough to catch one in flight.
const GRACE: Duration = Duration::from_millis(220);

/// After any other answer the walk could stop at (`settles`), how long the rest get to answer
/// before the best one is picked (`pick_best`).
const COMPARE: Duration = Duration::from_millis(1500);

/// With word timing preferred, how long after a line-synced answer the rest get to bring it.
const WORDS_WAIT: Duration = Duration::from_secs(4);

/// The most one provider may take in `fetch`, all of its requests together. Reading in order means
/// a stalled provider holds back every answer below it; LRCLIB alone could sit for 2 × 15s.
const PROVIDER_BUDGET: Duration = Duration::from_secs(10);

const LRCLIB_ROOT: &str = "https://lrclib.net/api";

/// Every provider, in the order a fresh install asks them. The user's order lives in the
/// `lyrics_providers` setting; this is the default and the list of what exists.
pub const PROVIDERS: [&str; 13] = [
    "limusic",
    "unison",
    "lyricsplus",
    "plugins",
    "lrcmux",
    "lrcred",
    "lrclib",
    "youtube",
    "netease",
    "qq",
    "kugou",
    "genius",
    "lyricsovh",
];

/// The attribution a provider's lyrics carry (`Lyrics::source`), also its name in Settings.
pub fn provider_name(id: &str) -> &'static str {
    match id {
        "limusic" => "Limusic",
        // No longer asked, but lyrics Limusic mirrored from it still name it.
        "boidu" => "Boidu",
        "unison" => "Unison",
        "lyricsplus" => "LyricsPlus",
        "lrcred" => "Lrc.Red",
        "lrclib" => "LRCLIB",
        "youtube" => "YouTube Music",
        "netease" => "Netease Cloud Music",
        "qq" => "QQ Music",
        "kugou" => "Kugou",
        "genius" => "Genius",
        "lyricsovh" => "lyrics.ovh",
        "plugins" => "Plugin",
        "lrcmux" => "lrcmux",
        _ => "",
    }
}

/// The `lyrics_providers` setting as `(id, on)` in the user's order: ids top to bottom, `-id` for
/// one switched off. Whatever it doesn't name (all of them on a fresh install, or a provider a
/// later release adds) follows in the default order, switched on, unless every source it names is
/// off: someone who wanted no lyrics doesn't get a new provider asked behind their back. Limusic
/// is the exception to "follows": a saved order that doesn't name it gets it first, where it
/// belongs, since it answers for the songs the sources below it would. Named, it stays put.
pub fn provider_order(setting: Option<&str>) -> Vec<(&'static str, bool)> {
    let mut out: Vec<(&'static str, bool)> = Vec::new();
    for tok in setting.unwrap_or_default().split(',').map(str::trim) {
        let (id, on) = tok.strip_prefix('-').map_or((tok, true), |id| (id, false));
        if let Some(&p) = PROVIDERS.iter().find(|p| **p == id) {
            if !out.iter().any(|(q, _)| *q == p) {
                out.push((p, on));
            }
        }
    }
    let all_off = !out.is_empty() && out.iter().all(|(_, on)| !on);
    for p in PROVIDERS {
        if !out.iter().any(|(q, _)| *q == p) {
            let at = if p == "limusic" { 0 } else { out.len() };
            out.insert(at, (p, !all_off));
        }
    }
    out
}

#[derive(Debug, Clone, Serialize)]
pub struct ProviderInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub on: bool,
}

/// The provider list for Settings and the source picker, in the user's order.
pub fn providers(state: &AppState) -> Vec<ProviderInfo> {
    provider_order(state.db.get_setting("lyrics_providers").as_deref())
        .into_iter()
        .map(|(id, on)| ProviderInfo { id, name: provider_name(id), on })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LyricWord {
    pub text: String,
    pub start_ms: u64,
    pub end_ms: u64,
    /// Background vocals: Limusic's `bg`, Apple's `x-bg` (TTML) and `isBackground` (KPOE). The
    /// lyrics view draws them smaller, under the lead.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bg: bool,
}

/// One display line. `time_ms` present ⇔ the line is synced (a plain-lyrics response has none).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LyricLine {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_time_ms: Option<u64>,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub words: Option<Vec<LyricWord>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub translation: Option<String>,
    /// Latin-script reading of `text` (#202). Apple's arrives with the lyrics and is cached with
    /// them; the local engine's is filled on every answer by `romanize::fill`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub romanized: Option<String>,
    /// The reading, word-timed like the line so it can sweep with it: Apple's arrives timed,
    /// `romanize::fill` times any other on a word-synced line.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub romanized_words: Option<Vec<LyricWord>>,
    /// Which singer the line belongs to: `v1`, `v2`, ... and `v1000` for everyone together. Only
    /// Limusic Lyrics sends it; the lyrics view puts a second singer on the opposite side, and
    /// names them from `Lyrics::singers`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
}

impl LyricLine {
    pub fn simple(time_ms: Option<u64>, text: String) -> Self {
        Self { time_ms, text, ..Default::default() }
    }
}

/// What the UI gets (and what `lyrics_cache` stores as JSON).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Lyrics {
    /// Attribution shown in the panel footer ("LRCLIB", "Source: Musixmatch", …).
    pub source: String,
    /// The `PROVIDERS` id that answered, so the source picker can tick it.
    #[serde(default)]
    pub provider: String,
    pub synced: bool,
    #[serde(default)]
    pub instrumental: bool,
    pub lines: Vec<LyricLine>,
    /// Picked by hand, or its timing nudged: kept when the provider order changes.
    #[serde(default)]
    pub pinned: bool,
    /// Times that are another cut's (the song's on a music video nothing could line them up with): shown without
    /// a highlight until nudged by hand.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unaligned: bool,
    /// Timing nudge for this song in ms, positive = lyrics later.
    #[serde(default)]
    pub offset_ms: i64,
    /// Limusic's revision of the lyric, which is what `refresh_stale` asks about. `None` from any
    /// other source, and in a row cached before it was kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<i64>,
    /// Who synced a community lyric on Limusic, oldest first, for the footer's credit. Empty for
    /// everything else, an anonymous contributor's lyric included.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub authors: Vec<String>,
    /// The provider Limusic mirrored the lyric from ("Boidu"), named in the source picker while
    /// the footer says Limusic alone. `None` from every other source.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via: Option<String>,
    /// The video id Limusic files this lyric under: the song's own, or another upload of the same
    /// song (YouTube Music has one per album, single, compilation). Votes, reports and edits go
    /// there (`filed_id`). `None` from every other source.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limusic_id: Option<String>,
    /// Singers' names by the `agent` their lines carry (`{"v1": "Lady Gaga"}`), from Limusic only
    /// (#768). The lyrics view puts a name above the first line of each of that singer's turns.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub singers: BTreeMap<String, String>,
    /// "language|provider" the lines' translations were made for (`translate.rs`). `None` for
    /// untranslated lyrics, and for a provider's own translations, whose language is unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub translated_to: Option<String>,
}

#[derive(Clone)]
pub struct LyricsRequest {
    pub video_id: String,
    pub title: String,
    pub artists: String,
    pub album: Option<String>,
    /// Track length in seconds (mpv's), tightens LRCLIB matching. `None`/0 when unknown yet.
    pub duration: Option<f64>,
    /// Title and artist typed in the source picker: the video id no longer says what to look up.
    pub searched: bool,
}

/// Entry point for the `get_lyrics` command, romanized. `source: None` is the song's lyrics (cached,
/// or down the provider list). `Some(id)` asks that one provider alone and caches nothing: the
/// source picker's preview, which also works for a provider switched off in Settings.
pub async fn get_lyrics(
    state: &AppState,
    req: LyricsRequest,
    source: Option<String>,
) -> Result<Option<Lyrics>, String> {
    let lyrics = match source {
        Some(id) => preview(state, req, &id).await?,
        None => cached_or_fetched(state, req).await,
    };
    Ok(lyrics.map(|mut l| {
        crate::romanize::fill(&mut l);
        l
    }))
}

/// The source picker's choice for one song. `Some(id)`: that provider's lyrics, kept for the song
/// (a miss leaves what was there). `None`: forget the choice and let the list decide again.
pub async fn choose_source(
    state: &AppState,
    req: LyricsRequest,
    source: Option<String>,
) -> Option<Lyrics> {
    let video_id = req.video_id.clone();
    let mut lyrics = match source {
        Some(id) => {
            let duration = req.duration;
            let mut l = preview(state, req, &id).await.ok().flatten()?;
            l.pinned = true;
            picking::off_cut(&mut l, duration);
            // A walk already under way for this song holds the lock. Writing after it, never
            // before, keeps its answer from replacing the pick.
            let lock = song_lock(&video_id);
            let _one = lock.lock().await;
            if let Ok(json) = serde_json::to_string(&l) {
                state.db.put_lyrics(&video_id, Some(&json), now_secs());
            }
            l
        }
        None => {
            {
                let lock = song_lock(&video_id);
                let _one = lock.lock().await;
                state.db.delete_lyrics(&video_id);
            }
            cached_or_fetched(state, req).await?
        }
    };
    crate::romanize::fill(&mut lyrics);
    Some(lyrics)
}

#[cfg(test)]
mod tests;
