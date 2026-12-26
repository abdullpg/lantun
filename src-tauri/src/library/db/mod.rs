//! Local SQLite state. context/11 §state. `rusqlite` (bundled) behind a Mutex — one file, low
//! write volume, no async pool needed (plan decision).

use std::sync::Mutex;

use md5::{Digest, Md5};
use rusqlite::{Connection, OptionalExtension};

mod schema;
use schema::*;
mod accounts;
mod lyrics;
mod settings;
mod streams;
use lyrics::*;
mod files;
mod listens;
mod playlists;

/// Clearing the lyrics cache spares songs whose source was picked by hand in the lyrics footer (or
/// their timing nudged): those are the user's choices, not a cache.
// ponytail: the pin lives in the lyrics JSON rather than a column, it is read nowhere else.
/// Spares a hand-picked source, and the lyrics of songs kept on disk: those must be there offline.
const CLEAR_LYRICS: &str = "DELETE FROM lyrics_cache WHERE lyrics IS NULL
    OR (json_extract(lyrics, '$.pinned') IS NOT 1 AND video_id NOT IN
        (SELECT video_id FROM downloads UNION SELECT video_id FROM audio_cache))";

/// A song playable with no network whose lyrics are not stored.
pub struct WantedLyrics {
    pub video_id: String,
    pub title: String,
    pub artists: String,
    pub album: Option<String>,
    /// A download's length. The long-term cache only has `clock` ("3:05").
    pub duration_secs: Option<i64>,
    pub clock: Option<String>,
}

/// What of the kept songs is ready with no network (Settings ▸ Data & storage).
#[derive(Debug, Default, Clone, PartialEq, serde::Serialize)]
pub struct OfflineReady {
    /// Songs with audio on this machine.
    pub songs: usize,
    pub lyrics: usize,
    /// Asked for, and no source had any.
    pub no_lyrics: usize,
    pub covers: usize,
}

pub struct Db(Mutex<Connection>);

/// One cached lyric line that matched [`Db::search_lyrics`].
#[derive(Debug)]
pub struct LyricMatch {
    pub video_id: String,
    pub line: String,
    pub translation: Option<String>,
    /// Where the line is sung, in seconds, the song's timing nudge included. `None` when unsynced.
    pub start: Option<f64>,
}

/// The stored-account key (multi-account support): a stable per-Google-account identifier derived
/// from the long-lived `SAPISID` cookie value, the one piece of the jar Google does not rotate.
/// Versioned MD5 (the `md-5` crate is already here for the Last.fm signature), hex-encoded,
/// deliberately not `DefaultHasher`, whose output Rust does not guarantee to stay stable across
/// releases: a persisted key must survive toolchain upgrades. Not a security digest, just a stable
/// identifier, and the SAPISID itself never appears in the key the UI gets to see.
///
/// `None` for a jar with no SAPISID, which is not a signed-in session at all: every caller needs
/// to skip such a cookie rather than file it under a key shared with every other broken jar.
pub fn account_key(session_cookie: &str) -> Option<String> {
    let sapisid = innertube::cookie_sapisid(session_cookie)?;
    let mut digest = Md5::new();
    digest.update(b"limusic-google-account-v1");
    digest.update(sapisid.as_bytes());
    Some(format!("ga-{:x}", digest.finalize()))
}

/// One saved Google account. Canonical multi-account state; the `settings` rows `session_cookie`,
/// `selected_identity_json`, `data_sync_id`, `account_json` and `visitor_data` remain as
/// projections of the *active* account, so everything that read them before (startup bootstrap in
/// lib.rs, `account_snapshot`, the channel switcher, legacy fallbacks) keeps working unchanged.
#[derive(Debug, Clone)]
pub struct StoredAccount {
    pub id: String,
    pub session_cookie: String,
    pub data_sync_id: Option<String>,
    pub selected_identity_json: Option<String>,
    pub account_json: Option<String>,
    pub visitor_data: Option<String>,
    pub added_at: i64,
}

/// Unix seconds. Lives here because every wall-clock value in the app is a column in this file
/// (`expires_at`, `played_at`, `fetched_at`) or something stored alongside them.
pub fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// One row of `import_matches`: a Spotify track and what it is on YouTube Music. `video_id` is
/// `None` for a track that wasn't found. The JSON columns are whole `SongItem`s.
pub struct ImportMatch {
    pub video_id: Option<String>,
    pub song_json: Option<String>,
    pub tier: String,
    pub candidates_json: Option<String>,
    pub manual: bool,
    pub updated_at: i64,
}

/// A cached stream URL with its expiry. Never a source of truth — purely a latency cache.
pub struct CachedStream {
    pub url: String,
    pub itag: i64,
    pub expires_at: i64,
    /// Raw `loudnessDb` (main-client metadata) so a cache-hit replay still normalizes loudness.
    pub loudness_db: Option<f64>,
    /// YouTube's `musicVideoType` verdict, cached for the same reason: a hit skips `/player`, and
    /// without it a replay inside the cache window can't tell the player view whether the track
    /// has a music video. `None` on rows written before the column existed.
    pub is_video: Option<bool>,
    /// The same verdict read as "a podcast episode" (#500), so a replay keeps the podcast controls.
    /// `None` on rows written before the column, and the queue row's own flag stands.
    pub is_episode: Option<bool>,
    /// The watch-history ping (`videostatsPlaybackUrl` + the client that was issued it), cached for
    /// the same reason again: a hit skips `/player`, and without it every replay inside the cache
    /// window went unregistered. That included plenty of *first* listens, because the gapless
    /// lookahead caches the next track and a non-gapless advance then re-resolves it. Issue #83.
    pub ping_url: Option<String>,
    pub ping_client: Option<String>,
    /// The watch-time URL from the same tracking block (#764). All three go together: a ping is
    /// good for one play, so [`Db::forget_stream_ping`] clears them once it has been sent.
    pub watchtime_url: Option<String>,
    /// The client whose URL this is ("WEB_REMIX", "VISIONOS", ...), so a replay can rebuild the
    /// headers the URL was validated under (the User-Agent is per client; the wrong one is a 403)
    /// and a failure toast can name it. `ping_client` is not a substitute: the orchestrator prefers
    /// the *main* client's tracking block even when a fallback won the stream.
    pub client: Option<String>,
    /// `videoDetails.author`, cached for the same reason as the verdicts: it repairs a queue row
    /// that arrived with no artist, and a replay inside the cache window left it blank (#779).
    pub artists: Option<String>,
}

/// One row of the `downloads` table — a track downloaded (or being downloaded) for offline
/// playback. `state` is `"queued"`, `"downloading"`, `"done"`, or `"failed"`; `file_path` is only
/// ever set once `state == "done"`.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadRow {
    pub video_id: String,
    pub title: String,
    pub artists: String,
    pub thumbnail: Option<String>,
    pub duration_secs: i64,
    pub state: String,
    pub bytes_done: i64,
    pub bytes_total: Option<i64>,
    pub file_path: Option<String>,
    pub error: Option<String>,
    pub queued_at: i64,
}

impl DownloadRow {
    fn from_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            video_id: r.get(0)?,
            title: r.get(1)?,
            artists: r.get(2)?,
            thumbnail: r.get(3)?,
            duration_secs: r.get(4)?,
            state: r.get(5)?,
            bytes_done: r.get(6)?,
            bytes_total: r.get(7)?,
            file_path: r.get(8)?,
            error: r.get(9)?,
            queued_at: r.get(10)?,
        })
    }
}

/// One row of the automatic long-term `audio_cache` table (`playcache.rs`): a track's file and,
/// once fetched, its local cover.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioCacheRow {
    pub file_path: String,
    pub bytes: i64,
    pub thumbnail: Option<String>,
}

impl Db {
    /// A read-only look at the connection, for `backup`, which queries the tables it knows about
    /// itself rather than growing a method here for each one.
    #[cfg(test)]
    pub fn with_conn<T>(
        &self,
        f: impl FnOnce(&Connection) -> rusqlite::Result<T>,
    ) -> rusqlite::Result<T> {
        let conn = self.0.lock().unwrap();
        f(&conn)
    }

    /// Use one SQLite transaction for a consistent export or an all-or-nothing restore.
    pub fn in_transaction<T>(
        &self,
        f: impl FnOnce(&Connection) -> rusqlite::Result<T>,
    ) -> rusqlite::Result<T> {
        let mut conn = self.0.lock().unwrap();
        let tx = conn.transaction()?;
        let out = f(&tx)?;
        tx.commit()?;
        Ok(out)
    }

    /// `(video_id, duration_secs, thumbnail)`, oldest first.
    pub fn pending_cache(&self) -> Vec<(String, i64, Option<String>)> {
        let conn = self.0.lock().unwrap();
        let sql = "SELECT video_id, duration_secs, thumbnail FROM pending_cache ORDER BY rowid";
        let Ok(mut stmt) = conn.prepare(sql) else { return Vec::new() };
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map(|rows| rows.flatten().collect())
            .unwrap_or_default()
    }
}

/// The raw material of the stats page, as [`Db::listening`] reads it. `stats.rs` shapes it.
#[derive(Debug, Default)]
pub struct Listening {
    /// Where the window starts: a song first played at or after it is new.
    pub since: i64,
    /// Per song played in the window: `(song_json, plays, secs, first play ever)`.
    pub songs: Vec<(String, i64, i64, i64)>,
    /// `song_json` of every song played before the window: whose artists are not new in it.
    pub earlier: Vec<String>,
    /// The window's earliest plays, oldest first: `(song_json, played_at)`.
    pub first: Vec<(String, i64)>,
    /// Seconds per local day (`2026-10-17`), oldest first, days with nothing left out.
    pub days: Vec<(String, i64)>,
    /// `(weekday, hour, secs)`, local, weekday 0 = Sunday. Hours with nothing left out.
    pub hours: Vec<(i64, i64, i64)>,
    /// Seconds heard in the window of the same length just before this one.
    pub prev_secs: i64,
    /// The oldest play on record, `None` with nothing recorded.
    pub first_at: Option<i64>,
    /// Every local day with a play, as day numbers, ascending; and today's.
    pub day_numbers: Vec<i64>,
    pub today: i64,
}

const LOCAL_TRACK_UPSERT: &str =
    "INSERT INTO local_tracks(path, title, artist, album, album_key, album_artist, track_no, duration_secs, cover, mtime, disc_no)
     VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
     ON CONFLICT(path) DO UPDATE SET title = excluded.title, artist = excluded.artist,
        album = excluded.album, album_key = excluded.album_key,
        album_artist = excluded.album_artist, track_no = excluded.track_no,
        duration_secs = excluded.duration_secs, cover = excluded.cover, mtime = excluded.mtime,
        disc_no = excluded.disc_no";

/// One file in the local library. Tag data as read at scan time; `mtime` is the change detector.
#[derive(Debug, Clone)]
pub struct LocalTrack {
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    /// Stable, human-readable album id fragment (`artist--album`, sanitized). See `local.rs`.
    pub album_key: String,
    /// The AlbumArtist tag, when the file has one. What an album is credited to, even when its
    /// tracks name different performers.
    pub album_artist: Option<String>,
    pub track_no: i64,
    /// 0 when the file has no disc tag.
    pub disc_no: i64,
    pub duration_secs: i64,
    /// Absolute path to the cover image (extracted or found next to the files).
    pub cover: Option<String>,
    pub mtime: i64,
}

/// A playlist kept on this machine, as the library grid and the playlist header need it.
#[derive(Debug, Clone, PartialEq)]
pub struct LocalPlaylist {
    pub id: i64,
    pub title: String,
    pub description: String,
    pub count: i64,
    /// The first track's stored `SongItem`, whose artwork stands in for a cover nobody picked.
    pub first_song: Option<String>,
}

#[cfg(test)]
mod tests;

// Queue persistence lives in the `settings` KV as a JSON blob (`queue_json`) + `queue_position`,
// so restore round-trips the full SongItem losslessly via serde (context/11 §state).
