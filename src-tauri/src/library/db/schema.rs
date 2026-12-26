//! Opening the database, and every table and migration.

use super::*;

impl Db {
    /// [`Db::open`], but a database that cannot be opened is moved aside and a fresh one is
    /// created in its place.
    ///
    /// The file holds a cache plus a little UI state (queue, settings, play counts), and the
    /// playlists kept on this machine. Losing it costs the user their resume position, their On
    /// Repeat history and those playlists (still in the moved-aside copy). Failing to open it costs
    /// them the whole app: `open` is called from Tauri's `setup`, before any window exists, so a
    /// hard failure there is a process that starts and vanishes with nothing on screen. Between
    /// those two, starting is worth more.
    ///
    /// The bad file is kept, never deleted, so a user who cares can be walked through recovering
    /// rows from it. The name carries a timestamp so a repeated failure does not overwrite the
    /// first (and most likely useful) copy.
    ///
    /// Only SQLite's own verdict that the file is damaged (`NotADatabase`, `DatabaseCorrupt`) moves
    /// it. Anything else (locked, permissions, a missing directory) says nothing about the data,
    /// and moving a healthy library aside for it would hand the user an empty one for nothing, so
    /// that error is returned as is.
    ///
    /// Returns the error from the *second* attempt if even a fresh file will not open, because at
    /// that point the problem is the directory or the disk, not the data.
    pub fn open_or_quarantine(
        path: &std::path::Path,
    ) -> rusqlite::Result<(Self, Option<std::path::PathBuf>)> {
        use rusqlite::ErrorCode::{DatabaseCorrupt, NotADatabase};
        match Self::open(path) {
            Ok(db) => Ok((db, None)),
            Err(first)
                if !matches!(first.sqlite_error_code(), Some(NotADatabase | DatabaseCorrupt)) =>
            {
                Err(first)
            }
            Err(first) => {
                let stamp = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                let aside = path.with_extension(format!("corrupt-{stamp}.sqlite"));
                tracing::error!(
                    "cannot open {}: {first}. Moving it to {}",
                    path.display(),
                    aside.display()
                );
                // WAL leaves -wal and -shm beside the database. Move them too, or the fresh file
                // inherits a journal that does not belong to it. Suffixed on the OsStr, not via
                // `display()`, which is lossy on a non-UTF-8 path and would rename nothing.
                for suffix in ["", "-wal", "-shm"] {
                    let with = |p: &std::path::Path| {
                        let mut s = p.as_os_str().to_owned();
                        s.push(suffix);
                        std::path::PathBuf::from(s)
                    };
                    let _ = std::fs::rename(with(path), with(&aside));
                }
                Self::open(path).map(|db| (db, Some(aside)))
            }
        }
    }

    pub fn open(path: &std::path::Path) -> rusqlite::Result<Self> {
        // Before anything below reads or writes `accounts.session_cookie` (the legacy-session
        // migration included): `account_crypto` needs to know where its fallback key would live
        // if the OS keyring turns out to be unreachable.
        crate::account_crypto::init(path);
        let mut conn = Connection::open(path)?;
        // This file is a cache plus a little UI state, and it is written on every volume nudge,
        // pause, track change and queue edit. WAL keeps those off a full rollback journal, and
        // `synchronous=NORMAL` drops the fsync per commit: a power cut can lose the last few
        // seconds of "what was playing", which is the correct trade for a music player, and no
        // crash of ours can corrupt the file either way. `journal_mode` answers with a row, so it
        // is a query rather than a `pragma_update`.
        let _ = conn.query_row("PRAGMA journal_mode=WAL", [], |r| r.get::<_, String>(0));
        let _ = conn.pragma_update(None, "synchronous", "NORMAL");
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS settings (
                key   TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS stream_url_cache (
                video_id    TEXT PRIMARY KEY,
                url         TEXT NOT NULL,
                itag        INTEGER NOT NULL,
                expires_at  INTEGER NOT NULL,
                loudness_db REAL,
                is_video    INTEGER,
                ping_url    TEXT,
                ping_client TEXT
            );
            CREATE TABLE IF NOT EXISTS lyrics_cache (
                video_id   TEXT PRIMARY KEY,
                lyrics     TEXT,
                fetched_at INTEGER NOT NULL
            );
            -- What each provider answered for a song, so the source picker works with no network.
            -- NULL lyrics: that provider has none.
            CREATE TABLE IF NOT EXISTS lyrics_sources (
                video_id   TEXT NOT NULL,
                provider   TEXT NOT NULL,
                lyrics     TEXT,
                fetched_at INTEGER NOT NULL,
                PRIMARY KEY (video_id, provider)
            );
            -- Watch-history pings that could not be sent (offline, YouTube refusing), waiting to be
            -- sent again. `account` is who played it: a play is never sent as anyone else.
            CREATE TABLE IF NOT EXISTS pending_history (
                id        INTEGER PRIMARY KEY,
                account   TEXT NOT NULL,
                video_id  TEXT NOT NULL,
                played_at INTEGER NOT NULL,
                attempts  INTEGER NOT NULL DEFAULT 0
            );
            -- Listening history (#396): one row per play, kept for good. Like `local_playlists`
            -- this is the user's own data, not a cache. `secs` is how long the song was actually
            -- heard (pauses and seeks don't count), and it keeps growing while the song plays on
            -- (see `AppState::hear`). The song itself lives once in `listen_songs`, as the latest
            -- `SongItem` it was played as. Stats and On Repeat are both built from these two.
            CREATE TABLE IF NOT EXISTS listens (
                id        INTEGER PRIMARY KEY,
                video_id  TEXT NOT NULL,
                played_at INTEGER NOT NULL,
                secs      INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS listens_played_at ON listens(played_at);
            CREATE TABLE IF NOT EXISTS listen_songs (
                video_id  TEXT PRIMARY KEY,
                song_json TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS local_tracks (
                path          TEXT PRIMARY KEY,
                title         TEXT NOT NULL,
                artist        TEXT NOT NULL,
                album         TEXT NOT NULL,
                album_key     TEXT NOT NULL,
                album_artist  TEXT,
                track_no      INTEGER NOT NULL,
                duration_secs INTEGER NOT NULL,
                cover         TEXT,
                mtime         INTEGER NOT NULL,
                disc_no       INTEGER NOT NULL DEFAULT 0
            );
            CREATE INDEX IF NOT EXISTS local_tracks_album ON local_tracks(album_key);
            CREATE TABLE IF NOT EXISTS playlist_track (
                playlist_id TEXT NOT NULL,
                video_id    TEXT NOT NULL,
                PRIMARY KEY (playlist_id, video_id)
            ) WITHOUT ROWID;
            CREATE INDEX IF NOT EXISTS playlist_track_video ON playlist_track(video_id);
            CREATE TABLE IF NOT EXISTS accounts (
                id                     TEXT PRIMARY KEY,
                session_cookie         TEXT NOT NULL,
                data_sync_id           TEXT,
                selected_identity_json TEXT,
                account_json           TEXT,
                visitor_data           TEXT,
                added_at               INTEGER NOT NULL
            );
            -- Playlists kept on this machine, no account needed (issue #251). Unlike everything
            -- above except `accounts`, this is the user's own data and not a cache: nothing
            -- rebuilds it. AUTOINCREMENT on both so an id is never handed out twice: a shortcut,
            -- a pin or an open page left pointing at a deleted playlist (or a removed row) must
            -- not quietly land on whatever took its number.
            CREATE TABLE IF NOT EXISTS local_playlists (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                title       TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT '',
                created_at  INTEGER NOT NULL,
                updated_at  INTEGER NOT NULL
            );
            -- One row per track, in the order added (`id`). The row id is the track's
            -- `set_video_id`, the same handle a YouTube playlist row carries for its removal.
            -- `song_json` is the whole `SongItem`, so the playlist opens with no network at all.
            CREATE TABLE IF NOT EXISTS local_playlist_tracks (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                playlist_id INTEGER NOT NULL,
                video_id    TEXT NOT NULL,
                song_json   TEXT NOT NULL,
                added_at    INTEGER NOT NULL,
                UNIQUE (playlist_id, video_id)
            );
            CREATE INDEX IF NOT EXISTS local_playlist_tracks_video
                ON local_playlist_tracks(video_id);
            -- Spotify import (#375): what each Spotify track turned out to be on YouTube Music,
            -- keyed by Spotify's track id. A cache, apart from the `manual` rows: those are the
            -- user's own picks, which every later import and "Update from Spotify" reuses.
            -- `candidates_json` is kept only for rows that still need a look.
            CREATE TABLE IF NOT EXISTS import_matches (
                key             TEXT PRIMARY KEY,
                video_id        TEXT,
                song_json       TEXT,
                tier            TEXT NOT NULL,
                candidates_json TEXT,
                manual          INTEGER NOT NULL DEFAULT 0,
                updated_at      INTEGER NOT NULL
            );
            -- Downloaded tracks (offline playback): the user's own data, not a cache — never
            -- touched by "Clear caches" and never expires on its own. One row per videoId; `state`
            -- walks queued -> downloading -> done, or -> failed (kept so the UI can offer a retry
            -- rather than silently forgetting the request). `file_path` is set only once `state` is
            -- 'done'; `bytes_total` is NULL until the first response answers so a queued-but-not-
            -- started row has something to show besides 0%.
            CREATE TABLE IF NOT EXISTS downloads (
                video_id      TEXT PRIMARY KEY,
                title         TEXT NOT NULL,
                artists       TEXT NOT NULL,
                thumbnail     TEXT,
                duration_secs INTEGER NOT NULL DEFAULT 0,
                state         TEXT NOT NULL,
                bytes_done    INTEGER NOT NULL DEFAULT 0,
                bytes_total   INTEGER,
                file_path     TEXT,
                error         TEXT,
                queued_at     INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS downloads_state ON downloads(state, queued_at);
            -- Automatic long-term audio cache (`playcache.rs`): a background copy of a track's
            -- audio, kept across restarts so a replay — especially on a metered connection —
            -- never re-fetches it. Unlike `downloads` this is a cache, not the user's own data:
            -- capped (`evict_audio_cache_lru`) and wiped by "Clear caches", same tier as
            -- `stream_url_cache`. One row per videoId, written only once the fetch finishes.
            CREATE TABLE IF NOT EXISTS audio_cache (
                video_id       TEXT PRIMARY KEY,
                file_path      TEXT NOT NULL,
                bytes          INTEGER NOT NULL,
                last_played_at INTEGER NOT NULL,
                thumbnail      TEXT
            );
            CREATE INDEX IF NOT EXISTS audio_cache_last_played ON audio_cache(last_played_at);
            -- Small copies of web covers (playlists, albums, artists) for offline pages
            -- (`thumbcache.rs`). A cache: pruned oldest-used first, wiped by "Clear caches".
            CREATE TABLE IF NOT EXISTS thumb_cache (
                url     TEXT PRIMARY KEY,
                path    TEXT NOT NULL,
                bytes   INTEGER NOT NULL,
                used_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS pending_cache (
                video_id      TEXT PRIMARY KEY,
                duration_secs INTEGER NOT NULL,
                thumbnail     TEXT,
                attempts      INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS song_meta (
                video_id  TEXT PRIMARY KEY,
                song_json TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS api_snapshot (
                key        TEXT PRIMARY KEY,
                json       TEXT NOT NULL,
                fetched_at INTEGER NOT NULL
            );
            "#,
        )?;
        // Migrate pre-Phase-4 DBs that predate the loudness_db column. Errors ("duplicate column")
        // on fresh DBs are expected and ignored — the cache is disposable anyway.
        let _ = conn.execute("ALTER TABLE stream_url_cache ADD COLUMN loudness_db REAL", []);
        // Same for the AlbumArtist tag, which older scans read but never stored. The SCAN_VERSION
        // bump in local.rs is what refills it; this only makes the column exist.
        let _ = conn.execute("ALTER TABLE local_tracks ADD COLUMN album_artist TEXT", []);
        // Older rows get pos = id so their relative order remains unchanged after adding position ordering.
        let _ = conn.execute("ALTER TABLE local_playlist_tracks ADD COLUMN pos INTEGER", []);
        let _ = conn.execute("UPDATE local_playlist_tracks SET pos = id WHERE pos IS NULL", []);
        // And the disc number (issue #315), refilled the same way.
        let _ = conn
            .execute("ALTER TABLE local_tracks ADD COLUMN disc_no INTEGER NOT NULL DEFAULT 0", []);
        // `thumbnail` on `audio_cache` (a row from before this column exists just has no local
        // cover; it still plays fine, the queue row's own art stands in).
        let _ = conn.execute("ALTER TABLE audio_cache ADD COLUMN thumbnail TEXT", []);
        // Same one-shot for the music-video verdict, except the rows that predate it have to go:
        // a cache hit skips `/player`, so a NULL there reads as "no music video" for as long as
        // the URL lives (hours). `execute` succeeds only on the launch that adds the column, so
        // this wipes the stale rows once. The cache is disposable; the next play refills it.
        if conn.execute("ALTER TABLE stream_url_cache ADD COLUMN is_video INTEGER", []).is_ok() {
            let _ = conn.execute("DELETE FROM stream_url_cache", []);
        }
        // The watch-history ping, added for the same reason (issue #83). No wipe: a NULL here just
        // means that one replay goes unregistered, which is exactly what every row did before.
        let _ = conn.execute("ALTER TABLE stream_url_cache ADD COLUMN ping_url TEXT", []);
        let _ = conn.execute("ALTER TABLE stream_url_cache ADD COLUMN ping_client TEXT", []);
        // The resolving client, so a replay can rebuild its headers and name itself. Rows that
        // predate it have neither, which is the bug, so wipe them once like `is_video` above.
        if conn.execute("ALTER TABLE stream_url_cache ADD COLUMN client TEXT", []).is_ok() {
            let _ = conn.execute("DELETE FROM stream_url_cache", []);
        }
        // Podcast episode (#500). No wipe: a NULL defers to the queue row, which episode pages flag.
        let _ = conn.execute("ALTER TABLE stream_url_cache ADD COLUMN is_episode INTEGER", []);
        // Watch-time URL (#764). No wipe: a NULL means that one play reports no watch time.
        let _ = conn.execute("ALTER TABLE stream_url_cache ADD COLUMN watchtime_url TEXT", []);
        // The track's artist (#779). No wipe: a NULL leaves the queue row's artist as it was.
        let _ = conn.execute("ALTER TABLE stream_url_cache ADD COLUMN artists TEXT", []);
        // Sweep dead stream URLs here as well as on write. `put_stream` only runs on a cache miss,
        // so a session spent replaying cached tracks never triggers one, and the backlog that
        // built up before anything pruned at all (1803 rows, 1772 of them expired, on a real
        // install) would sit there until it happened to.
        let _ = conn.execute("DELETE FROM stream_url_cache WHERE expires_at <= ?1", [now_secs()]);
        // #329 put LRCLIB's search ahead of Netease, QQ and Kugou, but cached hits never expire, so
        // every track they already answered would keep their lyrics. Drop those once; the next
        // play asks the chain again. `user_version` is the once-marker, unused before this.
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap_or(0);
        if version < 1 {
            let _ = conn.execute(
                "DELETE FROM lyrics_cache WHERE json_extract(lyrics, '$.source')
                    IN ('Netease Cloud Music', 'QQ Music', 'Kugou')",
                [],
            );
            let _ = conn.execute_batch("PRAGMA user_version = 1");
        }
        // v1.0.0: the Boidu switch became one entry in an ordered provider list, and word-timed
        // providers joined the head of it. Boidu turned off carries over as `-boidu`. Cached hits
        // never expire, so without a purge no song already played would ever reach the new ones.
        if version < 2 {
            let _ = conn.execute(
                "INSERT OR IGNORE INTO settings(key, value) SELECT 'lyrics_providers', '-boidu'
                    FROM settings WHERE key = 'lyrics_boidu' AND value = 'false'",
                [],
            );
            let _ = conn.execute("DELETE FROM settings WHERE key = 'lyrics_boidu'", []);
            let _ = conn.execute("DELETE FROM lyrics_cache", []);
            let _ = conn.execute_batch("PRAGMA user_version = 2");
        }
        // Apple's background vocals were read as lead words, timed out of order. Drop the cached
        // lyrics of the sources that send them so they are read again; a hand-picked one stays.
        if version < 3 {
            let _ = conn.execute(
                "DELETE FROM lyrics_cache WHERE json_extract(lyrics, '$.source')
                    IN ('Boidu', 'LyricsPlus', 'Unison') AND json_extract(lyrics, '$.pinned') IS NOT 1",
                [],
            );
            let _ = conn.execute_batch("PRAGMA user_version = 3");
        }
        // A mirrored lyric was cached as "Limusic (Boidu)". The footer says Limusic alone now and
        // the provider moved to `via`; rewritten rather than dropped, so a pin stays.
        if version < 4 {
            let _ = conn.execute(
                "UPDATE lyrics_cache SET lyrics = json_set(lyrics, '$.source', 'Limusic', '$.via',
                    substr(json_extract(lyrics, '$.source'), 10,
                        length(json_extract(lyrics, '$.source')) - 10))
                 WHERE json_extract(lyrics, '$.source') LIKE 'Limusic (%)'",
                [],
            );
            let _ = conn.execute_batch("PRAGMA user_version = 4");
        }
        // #396: On Repeat's `plays` (a trailing month, a full `SongItem` per row) becomes
        // `listens` + `listen_songs`, kept for good. Its rows carry over so the stats page opens on
        // up to a month of history instead of nothing. Checked on every open rather than once per
        // `user_version`: an older release run against the same file (a downgrade, or `cargo tauri
        // dev` beside the installed app) recreates `plays` and fills it, and those plays belong in
        // the history too. One transaction, so a crash halfway retries next launch.
        if let Err(e) = migrate_plays(&mut conn) {
            tracing::warn!(error = %e, "moving plays into listens failed, will retry");
        }
        if let Err(e) = listen_origin(&mut conn) {
            tracing::warn!(error = %e, "adding the play origin failed, will retry");
        }
        if let Err(e) = listen_received_once(&mut conn) {
            tracing::warn!(error = %e, "folding plays synced twice failed, will retry");
        }
        // The lyric editor played through the counted player, so every loop over a line while
        // syncing added to the song's time and the Recap filled up with the songs being synced.
        // One play can't be heard for longer than the song, so cap the rows already written.
        if version < 5 {
            // Marked done only once it worked: it runs in one transaction, so a failure leaves
            // nothing half-capped and the next launch tries again.
            match cap_listen_secs(&conn) {
                Ok(()) => {
                    let _ = conn.execute_batch("PRAGMA user_version = 5");
                }
                Err(e) => tracing::warn!(error = %e, "capping listen times failed, will retry"),
            }
        }
        if let Err(e) = create_lyrics_index(&mut conn) {
            tracing::warn!(error = %e, "indexing lyrics failed, will retry");
        }
        // One-time migration of the pre-multi-account single session into `accounts`. The legacy
        // settings rows stay in place as projections of the active account (see `StoredAccount`).
        let legacy_cookie = conn
            .query_row("SELECT value FROM settings WHERE key = 'session_cookie'", [], |r| {
                r.get::<_, String>(0)
            })
            .ok()
            .and_then(|value| Self::decode_setting("session_cookie", value));
        if let (Some(cookie), Some(id)) =
            (legacy_cookie.as_deref(), legacy_cookie.as_deref().and_then(account_key))
        {
            let existing: i64 =
                conn.query_row("SELECT COUNT(*) FROM accounts", [], |r| r.get(0)).unwrap_or(0);
            if existing == 0 {
                let get = |key: &str| -> Option<String> {
                    conn.query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0))
                        .ok()
                        .and_then(|value| Self::decode_setting(key, value))
                };
                let _ = conn.execute(
                    "INSERT OR IGNORE INTO accounts(id, session_cookie, data_sync_id, \
                     selected_identity_json, account_json, visitor_data, added_at) \
                     VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    rusqlite::params![
                        id,
                        crate::account_crypto::encrypt(cookie),
                        get("data_sync_id").map(|v| crate::account_crypto::encrypt(&v)),
                        get("selected_identity_json").map(|v| crate::account_crypto::encrypt(&v)),
                        get("account_json"),
                        get("visitor_data").map(|v| crate::account_crypto::encrypt(&v)),
                        now_secs()
                    ],
                );
                let _ = conn.execute(
                    "INSERT INTO settings(key, value) VALUES('active_account', ?1) \
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    [id],
                );
            }
        }
        // An account's id is derived from its own cookie, so any change to `account_key` (the
        // pre-release SHA-1 scheme was one) strands rows under keys the app no longer computes and
        // the same Google account turns up twice in the menu. Recompute every row's key from its
        // own cookie and fold the row onto it. Idempotent: once the ids agree this is one scan.
        // The statement must be dropped before the writes (rusqlite borrows the connection).
        let rows: Vec<(String, String, i64)> = {
            let mut found = Vec::new();
            if let Ok(mut stmt) = conn.prepare("SELECT id, session_cookie, added_at FROM accounts")
            {
                if let Ok(rows) = stmt.query_map([], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?))
                }) {
                    found.extend(rows.flatten());
                }
            }
            found
        };
        for (old_id, cookie, added_at) in rows {
            let Some(new_id) =
                crate::account_crypto::decrypt(&cookie).and_then(|c| account_key(&c))
            else {
                continue;
            };
            if new_id == old_id {
                continue;
            }
            // The row's new key and the `active_account` pointer at it have to land together: a
            // crash between them leaves the pointer at an id nothing computes any more, and the
            // next launch sees the ids already agreeing and re-scans nothing.
            // Every statement goes through `tx`, and the commit only happens if all of them
            // succeeded: dropping the transaction rolls the row back, which beats committing a
            // pointer to an id whose row never moved.
            let Ok(tx) = conn.unchecked_transaction() else { continue };
            let taken: i64 = tx
                .query_row("SELECT COUNT(*) FROM accounts WHERE id = ?1", [&new_id], |r| r.get(0))
                .unwrap_or(0);
            let moved = if taken == 0 {
                tx.execute("UPDATE accounts SET id = ?1 WHERE id = ?2", [&new_id, &old_id]).is_ok()
            } else {
                // The canonical row is already there, written by the current build, so its cookie
                // is the fresher one. Keep it, but inherit the older `added_at` so the menu order
                // does not jump, and drop the stale copy.
                tx.execute(
                    "UPDATE accounts SET added_at = MIN(added_at, ?1) WHERE id = ?2",
                    rusqlite::params![added_at, &new_id],
                )
                .is_ok()
                    && tx.execute("DELETE FROM accounts WHERE id = ?1", [&old_id]).is_ok()
            };
            let pointed = tx
                .execute(
                    "UPDATE settings SET value = ?1 WHERE key = 'active_account' AND value = ?2",
                    [&new_id, &old_id],
                )
                .is_ok();
            if moved && pointed {
                let _ = tx.commit();
            }
        }
        Self::encrypt_leftovers(&conn);
        Ok(Db(Mutex::new(conn)))
    }

    /// Encrypts what an older build left in the clear, instead of waiting for its next write
    /// (some of it, `visitor_data` for one, may never be written again).
    pub(super) fn encrypt_leftovers(conn: &Connection) {
        const PLAIN: &str = "value != '' AND value NOT LIKE 'enc1:%'";
        for key in Self::PROTECTED_SETTINGS {
            let sql = format!("SELECT value FROM settings WHERE key = ?1 AND {PLAIN}");
            if let Ok(value) = conn.query_row(&sql, [key], |r| r.get::<_, String>(0)) {
                let _ = conn.execute(
                    "UPDATE settings SET value = ?1 WHERE key = ?2",
                    [crate::account_crypto::encrypt(&value).as_str(), key],
                );
            }
        }
        for column in ["session_cookie", "data_sync_id", "selected_identity_json", "visitor_data"] {
            let sql = format!(
                "SELECT id, {column} FROM accounts WHERE {column} != '' AND {column} NOT LIKE 'enc1:%'"
            );
            let Ok(mut stmt) = conn.prepare(&sql) else { continue };
            let rows: Vec<(String, String)> = stmt
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
                .map(|rows| rows.flatten().collect())
                .unwrap_or_default();
            for (id, value) in rows {
                let _ = conn.execute(
                    &format!("UPDATE accounts SET {column} = ?1 WHERE id = ?2"),
                    [crate::account_crypto::encrypt(&value), id],
                );
            }
        }
    }
}

/// Cut each `listens` row down to its song's length. A song with no known length is left alone.
pub(super) fn cap_listen_secs(conn: &Connection) -> rusqlite::Result<()> {
    let songs: Vec<(String, String)> = {
        let mut stmt = conn.prepare("SELECT video_id, song_json FROM listen_songs")?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    // One UPDATE against a temp table of lengths: `listens` has no index on video_id, so an
    // UPDATE per song scanned the whole table each time (46 s for 10k songs over 100k listens).
    let tx = conn.unchecked_transaction()?;
    tx.execute_batch(
        "CREATE TEMP TABLE listen_caps (video_id TEXT PRIMARY KEY, len INTEGER NOT NULL)",
    )?;
    {
        let mut insert = tx.prepare("INSERT OR REPLACE INTO listen_caps VALUES (?1, ?2)")?;
        for (video_id, json) in songs {
            let duration = serde_json::from_str::<serde_json::Value>(&json)
                .ok()
                .and_then(|v| v.get("duration")?.as_str().map(str::to_owned));
            let len = crate::state::parse_duration_ms(duration.as_deref()) / 1000;
            if len > 0 {
                insert.execute(rusqlite::params![video_id, len])?;
            }
        }
    }
    tx.execute(
        "UPDATE listens SET secs = (SELECT len FROM listen_caps c WHERE c.video_id = listens.video_id)
         WHERE secs > (SELECT len FROM listen_caps c WHERE c.video_id = listens.video_id)",
        [],
    )?;
    tx.execute_batch("DROP TABLE temp.listen_caps")?;
    tx.commit()
}

/// Ecosystem sync: plays from linked devices sit beside ours, `origin` naming the device they came
/// from ('' is this one). A device sends a play again with more seconds heard, so a play is one row
/// per `(origin, video_id, played_at)`. Rows that already repeat a play keep the longest. Checked
/// on every open and done in one transaction, so a failure leaves the table as it was.
pub(super) fn listen_origin(conn: &mut Connection) -> rusqlite::Result<()> {
    let has: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('listens') WHERE name = 'origin')",
        [],
        |r| r.get(0),
    )?;
    if has {
        return Ok(());
    }
    let tx = conn.transaction()?;
    tx.execute_batch(
        "ALTER TABLE listens ADD COLUMN origin TEXT NOT NULL DEFAULT '';
         DELETE FROM listens WHERE EXISTS (
             SELECT 1 FROM listens o
             WHERE o.played_at = listens.played_at AND o.video_id = listens.video_id
               AND (o.secs > listens.secs OR (o.secs = listens.secs AND o.id > listens.id)));
         CREATE UNIQUE INDEX listens_play ON listens(origin, video_id, played_at);",
    )?;
    tx.commit()
}

/// A linked device gets a new id each time the link is made again, and resends its whole history
/// under it, so the same play arrived once per link and the stats counted it that many times.
/// Received plays are one row per `(video_id, played_at)` whatever device id brought them, the
/// longest kept. Own plays stay apart: the same song can start in the same second on two devices.
/// Done once the index exists; one transaction, so a failure leaves the table as it was.
pub(super) fn listen_received_once(conn: &mut Connection) -> rusqlite::Result<()> {
    let has: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'index' AND name = 'listens_received')",
        [],
        |r| r.get(0),
    )?;
    if has {
        return Ok(());
    }
    let tx = conn.transaction()?;
    tx.execute_batch(
        "DELETE FROM listens WHERE origin != '' AND id NOT IN (
             SELECT id FROM (
                 SELECT id, row_number() OVER (
                     PARTITION BY video_id, played_at ORDER BY secs DESC, id DESC) AS n
                 FROM listens WHERE origin != '')
             WHERE n = 1);
         CREATE UNIQUE INDEX listens_received ON listens(video_id, played_at) WHERE origin != '';",
    )?;
    tx.commit()
}

/// #396: fold On Repeat's old `plays` table into `listens` + `listen_songs` and drop it. Nothing to
/// do once it's gone, which is every launch but the first (see the call in `open`).
pub(super) fn migrate_plays(conn: &mut Connection) -> rusqlite::Result<()> {
    let had: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'plays')",
        [],
        |r| r.get(0),
    )?;
    if had {
        let tx = conn.transaction()?;
        let rows: Vec<(String, i64, String)> = {
            let mut stmt =
                tx.prepare("SELECT video_id, played_at, song_json FROM plays ORDER BY played_at")?;
            let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        for (video_id, played_at, json) in rows {
            let duration = serde_json::from_str::<serde_json::Value>(&json)
                .ok()
                .and_then(|v| v.get("duration")?.as_str().map(str::to_owned));
            let secs = crate::state::parse_duration_ms(duration.as_deref()) / 1000;
            // Oldest first, so each song is left carrying its latest metadata.
            tx.execute(
                "INSERT INTO listen_songs(video_id, song_json) VALUES(?1, ?2)
                 ON CONFLICT(video_id) DO UPDATE SET song_json = excluded.song_json",
                [&video_id, &json],
            )?;
            // OR IGNORE: the same play twice in one second is one row since `listen_origin`.
            tx.execute(
                "INSERT OR IGNORE INTO listens(video_id, played_at, secs) VALUES(?1, ?2, ?3)",
                rusqlite::params![video_id, played_at, secs],
            )?;
        }
        tx.execute_batch("DROP TABLE plays")?;
        tx.commit()?;
    }
    Ok(())
}

/// Indexes the lines of `row`'s lyrics: `new` in a trigger, or every cached row with `from`.
pub(super) fn index_lyrics_sql(row: &str, from: &str) -> String {
    // Anything that is not a lyric document yields no rows instead of an error: a trigger that
    // fails takes the save down with it.
    format!(
        "INSERT INTO lyrics_fts
         SELECT {row}.video_id, json_extract(value, '$.time_ms'), json_extract(value, '$.text'),
                json_extract(value, '$.translation'), json_extract(value, '$.romanized')
         FROM {from}json_each(
             CASE WHEN json_valid({row}.lyrics) THEN {row}.lyrics ELSE '{{}}' END, '$.lines')
         WHERE type = 'object';"
    )
}

/// The lyric search index: one FTS5 row per cached lyric line, kept in step by triggers so every
/// write to `lyrics_cache` is covered. Created and filled once, in one transaction.
pub(super) fn create_lyrics_index(conn: &mut Connection) -> rusqlite::Result<()> {
    let had: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name = 'lyrics_fts')",
        [],
        |r| r.get(0),
    )?;
    if had {
        return Ok(());
    }
    let added = index_lyrics_sql("new", "");
    let backfill = index_lyrics_sql("lyrics_cache", "lyrics_cache, ");
    let forget = "DELETE FROM lyrics_fts WHERE video_id = old.video_id;";
    let tx = conn.transaction()?;
    tx.execute_batch(&format!(
        "CREATE VIRTUAL TABLE lyrics_fts USING fts5(
             video_id UNINDEXED, time_ms UNINDEXED, text, translation, romanized,
             tokenize = 'trigram remove_diacritics 1');
         CREATE TRIGGER lyrics_fts_ai AFTER INSERT ON lyrics_cache BEGIN {added} END;
         CREATE TRIGGER lyrics_fts_au AFTER UPDATE OF lyrics ON lyrics_cache BEGIN {forget} {added} END;
         CREATE TRIGGER lyrics_fts_ad AFTER DELETE ON lyrics_cache BEGIN {forget} END;
         {backfill}"
    ))?;
    tx.commit()
}
