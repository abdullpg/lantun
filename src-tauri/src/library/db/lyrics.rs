//! Stored lyrics and the search over them.

use super::*;

impl Db {
    /// Drop cached lyrics only, leaving stream URLs alone. Changing which providers are allowed
    /// has to invalidate what earlier ones already answered, or the setting appears to do nothing
    /// on every track whose lyrics were already fetched (cache hits never expire).
    pub fn clear_lyrics_cache(&self) {
        let mut conn = self.0.lock().unwrap();
        // The index is emptied first and rebuilt from what survives: otherwise the delete trigger
        // scans all of it once per row (`video_id` is unindexed there).
        let reindexed = conn.transaction().and_then(|tx| {
            tx.execute("DELETE FROM lyrics_fts", [])?;
            tx.execute(CLEAR_LYRICS, [])?;
            tx.execute(&index_lyrics_sql("lyrics_cache", "lyrics_cache, "), [])?;
            tx.commit()
        });
        // No index (it could not be created): the cache is cleared all the same.
        if reindexed.is_err() {
            let _ = conn.execute(CLEAR_LYRICS, []);
        }
    }

    // --- offline page snapshots (snapshot.rs) -------------------------------------------------

    /// The song rows of every stored page, oldest page first, for their details (offline.rs).
    /// SQLite picks them out, rather than every page being parsed whole on each offline search.
    pub fn snapshot_songs(&self) -> Vec<String> {
        self.strings(
            "SELECT item.value FROM api_snapshot AS page, json_each(page.json, '$.items') AS item
             WHERE json_valid(page.json) AND json_type(item.value, '$.video_id') = 'text'
             ORDER BY page.fetched_at",
        )
    }

    /// The song details seen while listening and while caching, the latter last so it wins.
    pub fn song_jsons(&self) -> Vec<String> {
        self.strings("SELECT song_json FROM listen_songs UNION ALL SELECT song_json FROM song_meta")
    }

    /// The songs whose audio is on this machine: finished downloads and the automatic cache.
    pub fn playable_ids(&self) -> Vec<String> {
        self.strings(
            "SELECT video_id FROM downloads WHERE state = 'done' UNION SELECT video_id FROM audio_cache",
        )
    }

    /// The kept songs ([`Db::playable_ids`]) with no lyrics row, or a "no lyrics" one older than
    /// `miss_ttl`. Shuffled, so songs that never get an answer can't hold the rest back.
    pub fn missing_offline_lyrics(&self, now: i64, miss_ttl: i64) -> Vec<WantedLyrics> {
        self.offline_lyrics(now, miss_ttl, false)
    }

    /// [`Db::missing_offline_lyrics`], or with `everything` every song the app knows, its lyrics
    /// stored or not.
    pub fn offline_lyrics(&self, now: i64, miss_ttl: i64, everything: bool) -> Vec<WantedLyrics> {
        let conn = self.0.lock().unwrap();
        let sql = "SELECT p.video_id,
                       COALESCE(d.title, json_extract(m.song_json, '$.title')),
                       COALESCE(d.artists, json_extract(m.song_json, '$.artists'), ''),
                       json_extract(m.song_json, '$.album'),
                       NULLIF(d.duration_secs, 0),
                       json_extract(m.song_json, '$.duration')
                   FROM (SELECT video_id FROM downloads WHERE state = 'done'
                         UNION SELECT video_id FROM audio_cache
                         UNION SELECT video_id FROM song_meta WHERE ?3
                         UNION SELECT video_id FROM listen_songs WHERE ?3) p
                   LEFT JOIN downloads d USING (video_id)
                   LEFT JOIN (SELECT video_id, song_json FROM song_meta
                       UNION ALL SELECT video_id, song_json FROM listen_songs
                       WHERE video_id NOT IN (SELECT video_id FROM song_meta)) m USING (video_id)
                   LEFT JOIN lyrics_cache l USING (video_id)
                   WHERE (?3 OR l.video_id IS NULL OR (l.lyrics IS NULL AND ?1 - l.fetched_at > ?2))
                       AND COALESCE(json_extract(m.song_json, '$.is_episode'), 0) = 0
                   ORDER BY RANDOM()";
        let Ok(mut stmt) = conn.prepare(sql) else { return Vec::new() };
        stmt.query_map([now, miss_ttl, everything as i64], |r| {
            Ok(WantedLyrics {
                video_id: r.get(0)?,
                title: r.get(1)?,
                artists: r.get(2)?,
                album: r.get(3)?,
                duration_secs: r.get(4)?,
                clock: r.get(5)?,
            })
        })
        // A cache row with no title anywhere fails `r.get(1)` and is left out.
        .map(|rows| rows.flatten().collect())
        .unwrap_or_default()
    }

    pub fn offline_ready(&self) -> OfflineReady {
        let covers = self.local_covers();
        let ids = self.playable_ids();
        let mut ready = OfflineReady {
            songs: ids.len(),
            covers: ids.iter().filter(|id| covers.contains_key(*id)).count(),
            ..Default::default()
        };
        let conn = self.0.lock().unwrap();
        let Ok(mut stmt) =
            conn.prepare("SELECT lyrics IS NOT NULL FROM lyrics_cache WHERE video_id = ?1")
        else {
            return ready;
        };
        for id in &ids {
            match stmt.query_row([id], |r| r.get::<_, bool>(0)) {
                Ok(true) => ready.lyrics += 1,
                Ok(false) => ready.no_lyrics += 1,
                Err(_) => {}
            }
        }
        ready
    }

    /// Forget one song's lyrics, a hand-picked source included.
    pub fn delete_lyrics(&self, video_id: &str) {
        let conn = self.0.lock().unwrap();
        let _ = conn.execute("DELETE FROM lyrics_cache WHERE video_id = ?1", [video_id]);
    }

    // --- lyrics cache -----------------------------------------------------------------------

    /// Cached lyrics JSON for a track. `Some(None)` = a cached "no lyrics" verdict (NULL row),
    /// still valid; misses expire after `miss_ttl` secs while hits live forever.
    pub fn get_lyrics(&self, video_id: &str, now: i64, miss_ttl: i64) -> Option<Option<String>> {
        self.get_lyrics_row(video_id, now, miss_ttl).map(|(lyrics, _)| lyrics)
    }

    /// `get_lyrics` with the row's stamp: when it was written, or last checked against its source
    /// (`touch_lyrics`).
    pub fn get_lyrics_row(
        &self,
        video_id: &str,
        now: i64,
        miss_ttl: i64,
    ) -> Option<(Option<String>, i64)> {
        let conn = self.0.lock().unwrap();
        let (lyrics, fetched_at): (Option<String>, i64) = conn
            .query_row(
                "SELECT lyrics, fetched_at FROM lyrics_cache WHERE video_id = ?1",
                [video_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .ok()?;
        if lyrics.is_none() && now - fetched_at > miss_ttl {
            return None; // stale negative result → refetch
        }
        Some((lyrics, fetched_at))
    }

    /// Restamp a cached lyric without rewriting it. A "no lyrics" verdict keeps its own clock.
    pub fn touch_lyrics(&self, video_id: &str, at: i64) {
        let conn = self.0.lock().unwrap();
        let _ = conn.execute(
            "UPDATE lyrics_cache SET fetched_at = ?2 WHERE video_id = ?1 AND lyrics IS NOT NULL",
            rusqlite::params![video_id, at],
        );
    }

    /// One provider's own answer for a song. `lyrics = None`: it has none.
    pub fn put_lyrics_source(
        &self,
        video_id: &str,
        provider: &str,
        lyrics: Option<&str>,
        now: i64,
    ) {
        let conn = self.0.lock().unwrap();
        let _ = conn.execute(
            "INSERT INTO lyrics_sources(video_id, provider, lyrics, fetched_at) VALUES(?1, ?2, ?3, ?4)
             ON CONFLICT(video_id, provider) DO UPDATE SET lyrics = excluded.lyrics, fetched_at = excluded.fetched_at",
            rusqlite::params![video_id, provider, lyrics, now],
        );
    }

    /// Every saved answer for a song, as `(provider, lyrics)`.
    pub fn lyrics_sources(&self, video_id: &str) -> Vec<(String, Option<String>)> {
        let conn = self.0.lock().unwrap();
        let Ok(mut stmt) =
            conn.prepare("SELECT provider, lyrics FROM lyrics_sources WHERE video_id = ?1")
        else {
            return Vec::new();
        };
        stmt.query_map([video_id], |r| Ok((r.get(0)?, r.get(1)?)))
            .map(|rows| rows.flatten().collect())
            .unwrap_or_default()
    }

    /// `lyrics = None` records a "no lyrics found" verdict.
    pub fn put_lyrics(&self, video_id: &str, lyrics: Option<&str>, now: i64) {
        let conn = self.0.lock().unwrap();
        let _ = conn.execute(
            "INSERT INTO lyrics_cache(video_id, lyrics, fetched_at) VALUES(?1, ?2, ?3)
             ON CONFLICT(video_id) DO UPDATE SET lyrics = excluded.lyrics, fetched_at = excluded.fetched_at",
            rusqlite::params![video_id, lyrics, now],
        );
    }

    /// Cached lyric lines holding every word of `query` (words under 3 characters are ignored, the
    /// trigram index cannot match them). Best first; one song can appear more than once.
    pub fn search_lyrics(&self, query: &str) -> Vec<LyricMatch> {
        // Each word quoted, so what was typed is never read as FTS5 query syntax.
        let words: Vec<String> = query
            .split_whitespace()
            .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
            .filter(|w| w.chars().count() >= 3)
            .map(|w| format!("\"{}\"", w.replace('"', "\"\"")))
            .collect();
        if words.is_empty() {
            return Vec::new();
        }
        let conn = self.0.lock().unwrap();
        all(
            &conn,
            "SELECT f.video_id, ifnull(f.text, ''), f.translation,
                    max(0.0, (f.time_ms + ifnull(json_extract(c.lyrics, '$.offset_ms'), 0)) / 1000.0)
             FROM lyrics_fts f JOIN lyrics_cache c ON c.video_id = f.video_id
             WHERE lyrics_fts MATCH ?1 ORDER BY f.rank LIMIT 500",
            [words.join(" AND ")],
            |r| {
                Ok(LyricMatch {
                    video_id: r.get(0)?,
                    line: r.get(1)?,
                    translation: r.get(2)?,
                    start: r.get(3)?,
                })
            },
        )
    }
}

/// See [`Listening::songs`].
pub(super) fn songs(conn: &Connection, since: i64, now: i64) -> Vec<(String, i64, i64, i64)> {
    all(
        conn,
        "WITH firsts AS (SELECT video_id, MIN(played_at) AS first FROM listens GROUP BY video_id)
         SELECT s.song_json, COUNT(*), SUM(l.secs), f.first
         FROM listens l
         JOIN listen_songs s ON s.video_id = l.video_id
         JOIN firsts f ON f.video_id = l.video_id
         WHERE l.played_at >= ?1 AND l.played_at < ?2
         GROUP BY l.video_id",
        [since, now],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    )
}

/// Every row of a query, mapped; empty when it fails. The stats read best-effort, like the rest.
pub(super) fn all<T>(
    conn: &Connection,
    sql: &str,
    args: impl rusqlite::Params,
    map: impl FnMut(&rusqlite::Row) -> rusqlite::Result<T>,
) -> Vec<T> {
    let Ok(mut stmt) = conn.prepare(sql) else { return Vec::new() };
    let out = stmt.query_map(args, map).map(|rows| rows.flatten().collect()).unwrap_or_default();
    out
}
