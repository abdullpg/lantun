//! Cached stream URLs, pending history pings, import matches and snapshots.

use super::*;

impl Db {
    // --- stream url cache -------------------------------------------------------------------

    /// Return the cached URL only if still valid (`expires_at` in the future). context/11.
    pub fn get_stream(&self, video_id: &str, now: i64) -> Option<CachedStream> {
        let conn = self.0.lock().unwrap();
        conn.query_row(
            "SELECT url, itag, expires_at, loudness_db, is_video, ping_url, ping_client, client, is_episode, watchtime_url, artists FROM stream_url_cache WHERE video_id = ?1 AND expires_at > ?2",
            rusqlite::params![video_id, now],
            |r| {
                Ok(CachedStream {
                    url: r.get(0)?,
                    itag: r.get(1)?,
                    expires_at: r.get(2)?,
                    loudness_db: r.get(3)?,
                    is_video: r.get(4)?,
                    ping_url: r.get(5)?,
                    ping_client: r.get(6)?,
                    client: r.get(7)?,
                    is_episode: r.get(8)?,
                    watchtime_url: r.get(9)?,
                    artists: r.get(10)?,
                })
            },
        )
        .ok()
    }

    /// The cached tracking block has been used: the next play of this URL fetches its own (#764).
    pub fn forget_stream_ping(&self, video_id: &str) {
        let conn = self.0.lock().unwrap();
        let _ = conn.execute(
            "UPDATE stream_url_cache SET ping_url = NULL, ping_client = NULL, watchtime_url = NULL WHERE video_id = ?1",
            [video_id],
        );
    }

    /// Queue a watch-history ping to send later. Keeps the newest 500.
    pub fn push_pending_history(&self, account: &str, video_id: &str, played_at: i64) {
        let conn = self.0.lock().unwrap();
        if let Err(e) = conn.execute(
            "INSERT INTO pending_history(account, video_id, played_at) VALUES(?1, ?2, ?3)",
            rusqlite::params![account, video_id, played_at],
        ) {
            tracing::warn!(error = %e, "queueing a watch-history ping failed");
        }
        let _ = conn.execute(
            "DELETE FROM pending_history WHERE id NOT IN
                (SELECT id FROM pending_history ORDER BY id DESC LIMIT 500)",
            [],
        );
    }

    /// The next `(id, video_id)` to send for `account`: the least tried, then the oldest, so one
    /// that keeps failing doesn't hold back the rest. Plays before `cutoff` are dropped.
    pub fn next_pending_history(&self, account: &str, cutoff: i64) -> Option<(i64, String)> {
        let conn = self.0.lock().unwrap();
        let _ = conn.execute("DELETE FROM pending_history WHERE played_at < ?1", [cutoff]);
        conn.query_row(
            "SELECT id, video_id FROM pending_history WHERE account = ?1 ORDER BY attempts, id LIMIT 1",
            [account],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .ok()
    }

    pub fn retry_pending_history(&self, id: i64) {
        let conn = self.0.lock().unwrap();
        let _ =
            conn.execute("UPDATE pending_history SET attempts = attempts + 1 WHERE id = ?1", [id]);
    }

    pub fn remove_pending_history(&self, id: i64) {
        let conn = self.0.lock().unwrap();
        let _ = conn.execute("DELETE FROM pending_history WHERE id = ?1", [id]);
    }

    pub fn clear_pending_history(&self) {
        let conn = self.0.lock().unwrap();
        let _ = conn.execute("DELETE FROM pending_history", []);
    }

    /// Drop a cached URL (e.g. it 403'd on the real GET). context/06 §2.
    pub fn evict_stream(&self, video_id: &str) {
        let conn = self.0.lock().unwrap();
        let _ = conn.execute("DELETE FROM stream_url_cache WHERE video_id = ?1", [video_id]);
    }

    /// Cache one resolved URL, and drop every entry that has already expired.
    ///
    /// The prune rides along with the insert (same shape as [`Db::record_play`]) because nothing
    /// else ever deleted a dead row: `get_stream` filters them out but leaves them, so the table
    /// only ever grew. Measured on a real install before this: 1803 rows / 2.5 MB, nearly all of
    /// them URLs that expired hours or weeks ago.
    pub fn put_stream(&self, video_id: &str, row: &CachedStream, now: i64) {
        let conn = self.0.lock().unwrap();
        let _ = conn.execute(
            "INSERT INTO stream_url_cache(video_id, url, itag, expires_at, loudness_db, is_video, ping_url, ping_client, client, is_episode, watchtime_url, artists) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
             ON CONFLICT(video_id) DO UPDATE SET url = excluded.url, itag = excluded.itag, expires_at = excluded.expires_at, loudness_db = excluded.loudness_db, is_video = excluded.is_video, ping_url = excluded.ping_url, ping_client = excluded.ping_client, client = excluded.client, is_episode = excluded.is_episode, watchtime_url = excluded.watchtime_url, artists = excluded.artists",
            rusqlite::params![
                video_id,
                row.url,
                row.itag,
                row.expires_at,
                row.loudness_db,
                row.is_video,
                row.ping_url,
                row.ping_client,
                row.client,
                row.is_episode,
                row.watchtime_url,
                row.artists
            ],
        );
        let _ = conn.execute("DELETE FROM stream_url_cache WHERE expires_at <= ?1", [now]);
    }

    /// Wipe the whole URL cache (settings "Clear caches"). context/11.
    pub fn clear_stream_cache(&self) {
        self.clear_stream_url_cache();
        // Before taking the lock: it takes it itself.
        self.clear_lyrics_cache();
        let conn = self.0.lock().unwrap();
        let _ = conn.execute("DELETE FROM lyrics_sources", []);
        // Spared like a pinned lyrics source: a pick made by hand is the user's, not a cache.
        let _ = conn.execute("DELETE FROM import_matches WHERE manual = 0", []);
    }

    /// Drop only expiring stream URLs. Used when the user changes quality or disabled clients;
    /// lyrics and import caches are unrelated and must survive that setting change.
    pub fn clear_stream_url_cache(&self) {
        let conn = self.0.lock().unwrap();
        let _ = conn.execute("DELETE FROM stream_url_cache", []);
    }

    pub fn get_import_match(&self, key: &str) -> Option<ImportMatch> {
        let conn = self.0.lock().unwrap();
        conn.query_row(
            "SELECT video_id, song_json, tier, candidates_json, manual, updated_at
             FROM import_matches WHERE key = ?1",
            [key],
            |r| {
                Ok(ImportMatch {
                    video_id: r.get(0)?,
                    song_json: r.get(1)?,
                    tier: r.get(2)?,
                    candidates_json: r.get(3)?,
                    manual: r.get::<_, i64>(4)? != 0,
                    updated_at: r.get(5)?,
                })
            },
        )
        .ok()
    }

    pub fn put_import_match(&self, key: &str, m: &ImportMatch) {
        let conn = self.0.lock().unwrap();
        let _ = conn.execute(
            "INSERT INTO import_matches(key, video_id, song_json, tier, candidates_json, manual,
                updated_at) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(key) DO UPDATE SET video_id = excluded.video_id,
                song_json = excluded.song_json, tier = excluded.tier,
                candidates_json = excluded.candidates_json, manual = excluded.manual,
                updated_at = excluded.updated_at",
            rusqlite::params![
                key,
                m.video_id,
                m.song_json,
                m.tier,
                m.candidates_json,
                m.manual as i64,
                m.updated_at
            ],
        );
    }

    pub fn get_snapshot(&self, key: &str) -> Option<String> {
        let conn = self.0.lock().unwrap();
        conn.query_row("SELECT json FROM api_snapshot WHERE key = ?1", [key], |r| r.get(0)).ok()
    }

    pub fn has_snapshot(&self, key: &str) -> bool {
        let conn = self.0.lock().unwrap();
        conn.query_row("SELECT 1 FROM api_snapshot WHERE key = ?1", [key], |_| Ok(())).is_ok()
    }

    pub fn put_snapshot(&self, key: &str, json: &str, now: i64) {
        let conn = self.0.lock().unwrap();
        let _ = conn.execute(
            "INSERT INTO api_snapshot(key, json, fetched_at) VALUES(?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET json = excluded.json, fetched_at = excluded.fetched_at",
            rusqlite::params![key, json, now],
        );
        // Bounded: every album and artist ever opened would otherwise stay for good. "Show more"
        // pages go first: their token is new on every visit, so most are never asked for again.
        let _ = conn.execute(
            "DELETE FROM api_snapshot WHERE key NOT IN
                 (SELECT key FROM api_snapshot
                  ORDER BY instr(key, '|home_more:') > 0 OR instr(key, '|playlist_more:') > 0,
                           fetched_at DESC
                  LIMIT 600)",
            [],
        );
    }

    pub fn snapshot_keys(&self, prefix: &str) -> Vec<String> {
        let conn = self.0.lock().unwrap();
        let sql = "SELECT key FROM api_snapshot WHERE substr(key, 1, length(?1)) = ?1";
        let Ok(mut stmt) = conn.prepare(sql) else { return Vec::new() };
        stmt.query_map([prefix], |r| r.get(0))
            .map(|rows| rows.flatten().collect())
            .unwrap_or_default()
    }

    pub fn delete_snapshot(&self, key: &str) {
        let conn = self.0.lock().unwrap();
        let _ = conn.execute("DELETE FROM api_snapshot WHERE key = ?1", [key]);
    }

    /// Drops every snapshot whose key starts with `prefix` (an account that was removed).
    pub fn delete_snapshots(&self, prefix: &str) {
        let conn = self.0.lock().unwrap();
        let _ = conn
            .execute("DELETE FROM api_snapshot WHERE substr(key, 1, length(?1)) = ?1", [prefix]);
    }
}
