//! Spotify import (#375): match a Spotify library to YouTube Music and build the playlists.
//!
//! [`crate::spotify`] reads the source; this decides what each track is on YouTube Music and does
//! the writing. One import at a time, in the background, in three phases:
//!
//! 1. **Matching.** One `FILTER_SONG` search per distinct track (a song in five playlists is one
//!    search), scored by [`score`], plus a video search when no song is even a plausible guess.
//!    The searches are unrecorded, so a 2,000-track import doesn't bury the user's search
//!    history. Every answer lands in `import_matches`, so a second import, a retry and "Update
//!    from Spotify" only search for what is new.
//! 2. **Review.** The job waits while the user changes any pick. Nothing has been written yet.
//! 3. **Creating.** One playlist per list, on the account or on this machine.
//!
//! A playlist imported from a link can be brought up to date later ("Update from Spotify"), by
//! hand or on its own: see "updating by itself" at the bottom.
//!
//! Every request to YouTube goes through [`before_youtube`] first, which is what keeps an import
//! from getting the user's IP or account flagged. See "staying welcome on YouTube" below.
//!
//! The UI follows along through `import-progress` events, each carrying a [`Snapshot`].
//!
//! Thanks to @Tomjerri1, who asked for this in #375 and wrote the first version of it in #378.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use innertube::{BrowseItem, SongItem};
use serde::{Deserialize, Serialize};
use tauri::Emitter;
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

use crate::db::{now_secs, ImportMatch};
use crate::spotify::{self, LinkKind, ListKind, SavedAlbum, SourceList, SourceTrack};
use crate::state::{is_local_playlist, AppState, LOCAL_PLAYLIST_PREFIX};

mod matching;
pub(crate) use matching::*;
mod pacing;
pub(crate) use pacing::*;
mod search;
pub(crate) use search::*;
mod job;
pub(crate) use job::*;
mod create;
pub(crate) use create::*;
mod update;
pub(crate) use update::*;
/// YouTube Music's playlist cap. A longer list is split into "Name", "Name (2)", ...
const YTM_PLAYLIST_MAX: usize = 5000;

/// The cache key: Spotify's track id, or for a track with none (a local file, a CSV row) its
/// normalized title and first artist.
fn key(t: &SourceTrack) -> String {
    match &t.id {
        Some(id) => id.clone(),
        None => format!(
            "~{}|{}",
            norm(&t.title),
            t.artists.first().map(|a| norm(a)).unwrap_or_default()
        ),
    }
}

fn classify(ranked: Vec<(f64, SongItem)>) -> (Tier, Option<SongItem>, Vec<SongItem>) {
    let best = ranked.first().map_or(0.0, |(s, _)| *s);
    let tier = if best >= MATCHED {
        Tier::Matched
    } else if best >= CHECK {
        Tier::Check
    } else {
        Tier::Missing
    };
    let candidates: Vec<SongItem> = ranked.into_iter().map(|(_, c)| c).collect();
    let pick = (tier != Tier::Missing).then(|| candidates[0].clone());
    (tier, pick, candidates)
}

// --- the job -------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Matching,
    Review,
    Creating,
    Done,
    Failed,
    Cancelled,
}

struct Row {
    key: String,
    track: SourceTrack,
    tier: Tier,
    pick: Option<SongItem>,
    candidates: Vec<SongItem>,
}

/// One list being imported, its tracks as row keys in the source's order.
struct Picked {
    kind: ListKind,
    name: String,
    cover: Option<String>,
    url: Option<String>,
    keys: Vec<String>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListResult {
    kind: ListKind,
    name: String,
    /// The browse id the UI opens: `VL…` on the account, `LOCALPLAYLIST:<n>` on this machine.
    id: String,
    local: bool,
    added: usize,
    missing: usize,
    removed: usize,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Recent {
    title: String,
    artists: String,
    tier: Tier,
    thumbnail: Option<String>,
}

struct Job {
    gen: u64,
    phase: Phase,
    lists: Vec<Picked>,
    /// Each list's index in the read source, in `lists`' order. Empty for an update.
    picked: Vec<usize>,
    /// Those of `picked` whose playlists are all made, so Try again leaves them out.
    made: Vec<usize>,
    /// Which read `picked` and `made` index into ([`Importer::read`]).
    read: u64,
    rows: Vec<Row>,
    index: HashMap<String, usize>,
    /// An "Update from Spotify" of this playlist: no review, and the writes are a diff.
    update_of: Option<String>,
    /// Started by the background check, not by the user: the UI stays quiet unless it changed
    /// something, and Stop doesn't reach it.
    auto: bool,
    step: (usize, usize),
    /// Waiting out the hourly search budget: the unix second it frees up.
    waiting_until: Option<i64>,
    message: Option<String>,
    results: Vec<ListResult>,
    recent: VecDeque<Recent>,
    last_emit: Option<Instant>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListBrief {
    kind: ListKind,
    name: String,
    count: usize,
    cover: Option<String>,
    /// Read off a link, so it can be kept up to date with Spotify.
    linked: bool,
}

/// Everything the UI draws from, small enough to send four times a second.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    /// Which job this is. A command's reply can land after the job's first events, so the UI
    /// keeps whichever it saw last for a generation rather than the reply.
    gen: u64,
    phase: Phase,
    total: usize,
    done: usize,
    matched: usize,
    check: usize,
    missing: usize,
    lists: Vec<ListBrief>,
    recent: Vec<Recent>,
    step: [usize; 2],
    waiting_until: Option<i64>,
    message: Option<String>,
    results: Vec<ListResult>,
    update: Option<String>,
    auto: bool,
}

struct Importer {
    /// The last source read, kept until the next one so a failed import can be started again.
    pending: Option<spotify::Library>,
    /// Counts the reads, so a failed job's `made` is only applied to the read it came from.
    read: u64,
    job: Option<Job>,
    gen: u64,
}

// ponytail: one import per process, in a static rather than an AppState field. There is one
// window and one dialog; a second concurrent import is refused (`busy`), not queued.
static IMPORT: Mutex<Importer> = Mutex::new(Importer { pending: None, read: 0, job: None, gen: 0 });

struct Plan {
    kind: ListKind,
    name: String,
    cover: Option<String>,
    url: Option<String>,
    keys: Vec<String>,
    songs: Vec<SongItem>,
    missing: usize,
    /// The list's index in the read source when this part finishes it (the first part, made
    /// last).
    finishes: Option<usize>,
}

// --- "Update from Spotify" -----------------------------------------------------------------------

/// What a playlist imported from a link remembers: the link, and the Spotify tracks it held, so an
/// update knows what is new and what left.
#[derive(Serialize, Deserialize)]
struct Source {
    url: String,
    keys: Vec<String>,
    /// Updated by itself in the background ("updating by itself" below).
    #[serde(default)]
    auto: bool,
    /// The account it is on (`data_sync_id`), for the background check: signed into another one,
    /// the playlist is left alone. `None` for a playlist on this machine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    account: Option<String>,
    /// Unix second of the last background check.
    #[serde(default)]
    checked: i64,
}

#[cfg(test)]
mod tests;
