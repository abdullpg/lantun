//! Listening history and the numbers the stats pages read.

use super::*;

impl Db {
    // --- listening history (the stats page, #396, and the On Repeat playlist) -----------------

    /// Count a play: the song's latest metadata into `listen_songs` and a `listens` row holding the
    /// `secs` heard so far. Returns the row, which [`Db::set_listen_secs`] keeps up to date while
    /// the song plays on. `song_json` is the serialized `SongItem`, so the stats and On Repeat are
    /// built without asking YouTube for metadata it already gave us.
    pub fn record_listen(
        &self,
        video_id: &str,
        song_json: &str,
        now: i64,
        secs: i64,
    ) -> Option<i64> {
        let conn = self.0.lock().unwrap();
        let _ = conn.execute(
            "INSERT INTO listen_songs(video_id, song_json) VALUES(?1, ?2)
             ON CONFLICT(video_id) DO UPDATE SET song_json = excluded.song_json",
            [video_id, song_json],
        );
        conn.execute(
            "INSERT INTO listens(video_id, played_at, secs) VALUES(?1, ?2, ?3)",
            rusqlite::params![video_id, now, secs],
        )
        .ok()
        .map(|_| conn.last_insert_rowid())
    }

    /// Songs usually played around `now`'s local hour (an hour either side): heard for at least
    /// half a minute on two or more days of the last 120, the most days first. The last hour is
    /// left out, so what was just on isn't offered back.
    pub fn songs_for_hour(&self, now: i64, limit: i64) -> Vec<String> {
        let conn = self.0.lock().unwrap();
        let sql = "SELECT s.song_json FROM listens l JOIN listen_songs s ON s.video_id = l.video_id
             WHERE l.secs >= 30 AND l.played_at >= ?1 - 10368000 AND l.played_at < ?1 - 3600
               AND (CAST(strftime('%H', l.played_at, 'unixepoch', 'localtime') AS INTEGER)
                  - CAST(strftime('%H', ?1, 'unixepoch', 'localtime') AS INTEGER) + 25) % 24 <= 2
             GROUP BY l.video_id
             HAVING COUNT(DISTINCT date(l.played_at, 'unixepoch', 'localtime')) >= 2
             ORDER BY COUNT(DISTINCT date(l.played_at, 'unixepoch', 'localtime')) DESC, COUNT(*) DESC
             LIMIT ?2";
        let Ok(mut stmt) = conn.prepare(sql) else { return Vec::new() };
        stmt.query_map([now, limit], |r| r.get(0))
            .map(|rows| rows.flatten().collect())
            .unwrap_or_default()
    }

    /// What was heard of one artist (a play is half a minute or more): plays, seconds, and the
    /// most played songs. Matched on the id inside the stored song, so a feature counts too.
    pub fn artist_listens(&self, artist_id: &str, top: i64) -> (i64, i64, Vec<(String, i64)>) {
        let none = (0, 0, Vec::new());
        // Quoted, so one id is never found inside a longer one.
        if artist_id.is_empty() || artist_id.contains('"') {
            return none;
        }
        let quoted = format!("\"{artist_id}\"");
        let conn = self.0.lock().unwrap();
        let from = "FROM listens l JOIN listen_songs s ON s.video_id = l.video_id
             WHERE l.secs >= 30 AND instr(s.song_json, ?1) > 0";
        let Ok((plays, secs)) = conn.query_row(
            &format!("SELECT COUNT(*), COALESCE(SUM(l.secs), 0) {from}"),
            [&quoted],
            |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)),
        ) else {
            return none;
        };
        let sql = format!(
            "SELECT s.song_json, COUNT(*) {from} GROUP BY l.video_id
             ORDER BY COUNT(*) DESC, MAX(l.played_at) DESC LIMIT ?2"
        );
        let Ok(mut stmt) = conn.prepare(&sql) else { return none };
        let songs = stmt
            .query_map(rusqlite::params![quoted, top], |r| Ok((r.get(0)?, r.get(1)?)))
            .map(|rows| rows.flatten().collect())
            .unwrap_or_default();
        (plays, secs, songs)
    }

    pub fn set_listen_secs(&self, id: i64, secs: i64) {
        let conn = self.0.lock().unwrap();
        let _ = conn.execute("UPDATE listens SET secs = ?2 WHERE id = ?1", [id, secs]);
    }

    /// Latest metadata captured for a played track. Long-term audio cache can use this while
    /// offline, so a cached file does not lose its identity just because YouTube is unavailable.
    pub fn listen_song_json(&self, video_id: &str) -> Option<String> {
        let conn = self.0.lock().unwrap();
        conn.query_row("SELECT song_json FROM listen_songs WHERE video_id = ?1", [video_id], |r| {
            r.get(0)
        })
        .ok()
    }

    /// "Clear listening history" on the stats page. On Repeat empties with it: same rows.
    pub fn clear_listens(&self) {
        let conn = self.0.lock().unwrap();
        let _ = conn.execute_batch("DELETE FROM listens; DELETE FROM listen_songs;");
    }

    /// This device's own plays from `since` (unix secs, inclusive), oldest first, as `(played_at,
    /// secs, song_json)`: what a linked device is sent. Local files play only here, so they stay.
    pub fn own_listens_since(&self, since: i64, limit: usize) -> Vec<(i64, i64, String)> {
        all(
            &self.0.lock().unwrap(),
            "SELECT l.played_at, l.secs, s.song_json FROM listens l
             JOIN listen_songs s ON s.video_id = l.video_id
             WHERE l.origin = '' AND l.played_at >= ?1
               AND l.video_id != '' AND l.video_id NOT LIKE 'LOCAL:%'
             ORDER BY l.played_at, l.id LIMIT ?2",
            rusqlite::params![since, limit as i64],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
    }

    /// Plays a linked device sent, as `(video_id, played_at, secs, song_json)`. A play already
    /// received, from this device id or an older one (`listen_received_once`), keeps its longest
    /// time, and a song this device knows keeps its own metadata. False when nothing was saved, so
    /// the caller doesn't move its cursor past the batch.
    pub fn save_received_listens(
        &self,
        origin: &str,
        plays: &[(String, i64, i64, String)],
    ) -> bool {
        // '' is this device's own plays.
        if origin.is_empty() {
            return false;
        }
        let mut conn = self.0.lock().unwrap();
        let Ok(tx) = conn.transaction() else { return false };
        let saved = plays.iter().try_for_each(|(video_id, played_at, secs, json)| {
            tx.execute(
                "INSERT OR IGNORE INTO listen_songs(video_id, song_json) VALUES(?1, ?2)",
                [video_id, json],
            )?;
            tx.execute(
                "INSERT INTO listens(origin, video_id, played_at, secs) VALUES(?1, ?2, ?3, ?4)
                 ON CONFLICT DO UPDATE SET secs = max(secs, excluded.secs)",
                rusqlite::params![origin, video_id, played_at, secs],
            )
            .map(drop)
        });
        match saved.and_then(|()| tx.commit()) {
            Ok(()) => true,
            Err(e) => {
                tracing::warn!(error = %e, "saving a linked device's plays failed");
                false
            }
        }
    }

    /// The most-played songs since `since`, as `(song_json, play_count)` ranked by plays and then
    /// by recency. Local files are left out: this is On Repeat, a YouTube Music playlist, and a row
    /// pointing at a path on this disk doesn't belong in it.
    pub fn top_plays(&self, since: i64, limit: usize) -> Vec<(String, i64)> {
        let conn = self.0.lock().unwrap();
        let mut out = Vec::new();
        if let Ok(mut stmt) = conn.prepare(
            "SELECT s.song_json, COUNT(*) AS plays, MAX(l.played_at) AS last
             FROM listens l JOIN listen_songs s ON s.video_id = l.video_id
             WHERE l.played_at >= ?1 AND l.video_id NOT LIKE 'LOCAL:%'
             GROUP BY l.video_id
             ORDER BY plays DESC, last DESC
             LIMIT ?2",
        ) {
            if let Ok(rows) = stmt
                .query_map(rusqlite::params![since, limit as i64], |r| Ok((r.get(0)?, r.get(1)?)))
            {
                out.extend(rows.flatten());
            }
        }
        out
    }

    /// Play count per videoId since `since`. [`Db::top_plays`] answers "what are my 20 most played
    /// songs"; this answers "how many times have I played each of these", which is what sorting an
    /// arbitrary playlist by plays needs.
    pub fn play_counts(&self, since: i64) -> Vec<(String, i64)> {
        let conn = self.0.lock().unwrap();
        let mut out = Vec::new();
        if let Ok(mut stmt) = conn.prepare(
            "SELECT video_id, COUNT(*) FROM listens WHERE played_at >= ?1 GROUP BY video_id",
        ) {
            if let Ok(rows) = stmt.query_map([since], |r| Ok((r.get(0)?, r.get(1)?))) {
                out.extend(rows.flatten());
            }
        }
        out
    }

    /// When each song heard since `since` was last heard. Radio pages put these behind the songs
    /// you haven't heard (`AppState::freshen_radio`).
    pub fn last_played(&self, since: i64) -> Vec<(String, i64)> {
        all(
            &self.0.lock().unwrap(),
            "SELECT video_id, MAX(played_at) FROM listens WHERE played_at >= ?1 GROUP BY video_id",
            [since],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
    }

    /// Everything the stats page draws for `[since, now)`, in one lock. Grouping by the local
    /// calendar (`'localtime'`) is SQLite's, which reads the same zone the webview does.
    pub fn listening(&self, since: i64, now: i64) -> Listening {
        let conn = self.0.lock().unwrap();
        let sum = |sql: &str, a: i64, b: i64| -> i64 {
            conn.query_row(sql, [a, b], |r| r.get::<_, Option<i64>>(0)).ok().flatten().unwrap_or(0)
        };
        Listening {
            since,
            songs: songs(&conn, since, now),
            earlier: all(
                &conn,
                "SELECT song_json FROM listen_songs WHERE video_id IN
                     (SELECT video_id FROM listens WHERE played_at < ?1)",
                [since],
                |r| r.get(0),
            ),
            // The window's earliest plays, for the Recap's first song. A few, not one: the first may
            // be a stream or a podcast, which `stats.rs` passes over.
            // shortcut: 200 non-songs in a row leave no first song; filter in SQL if that happens.
            first: all(
                &conn,
                "SELECT s.song_json, l.played_at FROM listens l
                 JOIN listen_songs s ON s.video_id = l.video_id
                 WHERE l.played_at >= ?1 AND l.played_at < ?2 ORDER BY l.played_at LIMIT 200",
                [since, now],
                |r| Ok((r.get(0)?, r.get(1)?)),
            ),
            days: all(
                &conn,
                "SELECT date(played_at, 'unixepoch', 'localtime') AS d, SUM(secs)
                 FROM listens WHERE played_at >= ?1 AND played_at < ?2 GROUP BY d ORDER BY d",
                [since, now],
                |r| Ok((r.get(0)?, r.get(1)?)),
            ),
            hours: all(
                &conn,
                "SELECT CAST(strftime('%w', played_at, 'unixepoch', 'localtime') AS INTEGER) AS w,
                        CAST(strftime('%H', played_at, 'unixepoch', 'localtime') AS INTEGER) AS h,
                        SUM(secs)
                 FROM listens WHERE played_at >= ?1 AND played_at < ?2 GROUP BY w, h",
                [since, now],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            ),
            prev_secs: sum(
                "SELECT SUM(secs) FROM listens WHERE played_at >= ?1 AND played_at < ?2",
                since - (now - since),
                since,
            ),
            first_at: conn
                .query_row("SELECT MIN(played_at) FROM listens", [], |r| r.get(0))
                .ok()
                .flatten(),
            // A day's number counts local midnights: julianday turns at noon, hence the +0.5.
            day_numbers: all(
                &conn,
                "SELECT DISTINCT CAST(julianday(played_at, 'unixepoch', 'localtime') + 0.5 AS INTEGER)
                 AS n FROM listens ORDER BY n",
                [],
                |r| r.get(0),
            ),
            today: conn
                .query_row(
                    "SELECT CAST(julianday(?1, 'unixepoch', 'localtime') + 0.5 AS INTEGER)",
                    [now],
                    |r| r.get(0),
                )
                .unwrap_or(0),
        }
    }

    /// Every song heard off the album `album_id`, as the `SongItem` JSON it was last played as. All
    /// that is left of an album YouTube took down is what we kept of it (#797).
    pub fn album_listens(&self, album_id: &str) -> Vec<String> {
        all(
            &self.0.lock().unwrap(),
            "SELECT song_json FROM listen_songs WHERE json_extract(song_json, '$.album_id') = ?1",
            [album_id],
            |r| r.get(0),
        )
    }

    /// Move every play of one song onto another, as `(from, to, to_json)` (#797): a re-released
    /// album has new videoIds, and the old ones still play. `to_json` is only kept when `to` has
    /// never been played here, because a play of it holds newer metadata than that. One
    /// transaction, so the history is never left half moved.
    pub fn move_listens(&self, moves: &[(String, String, String)]) {
        let mut conn = self.0.lock().unwrap();
        let Ok(tx) = conn.transaction() else { return };
        // Two rows are one play when they start in the same second and are both ours or both
        // received (`listens_play`, `listens_received`): fold those into the `to` row first.
        let same = "o.played_at = listens.played_at
            AND (o.origin = listens.origin OR (o.origin != '' AND listens.origin != ''))";
        let moved =
            moves.iter().filter(|(from, to, _)| from != to).try_for_each(|(from, to, json)| {
                tx.execute(
                    &format!(
                        "UPDATE listens SET secs = max(secs, (SELECT max(o.secs) FROM listens o
                         WHERE o.video_id = ?1 AND {same}))
                     WHERE video_id = ?2 AND EXISTS (SELECT 1 FROM listens o
                         WHERE o.video_id = ?1 AND {same})"
                    ),
                    [from, to],
                )?;
                tx.execute(
                    &format!(
                    "DELETE FROM listens WHERE video_id = ?1 AND EXISTS (SELECT 1 FROM listens o
                         WHERE o.video_id = ?2 AND {same})"
                ),
                    [from, to],
                )?;
                tx.execute("UPDATE listens SET video_id = ?2 WHERE video_id = ?1", [from, to])?;
                tx.execute(
                    "INSERT OR IGNORE INTO listen_songs(video_id, song_json) VALUES(?1, ?2)",
                    [to, json],
                )?;
                tx.execute("DELETE FROM listen_songs WHERE video_id = ?1", [from]).map(drop)
            });
        // A failure drops `tx`, which rolls the whole move back.
        if moved.is_ok() {
            let _ = tx.commit();
        }
    }

    /// Per song played in `[since, now)`: what [`Listening::songs`] holds, without the rest of the
    /// stats page. Home's Familiar Artists (#497).
    pub fn listened_songs(&self, since: i64, now: i64) -> Vec<(String, i64, i64, i64)> {
        songs(&self.0.lock().unwrap(), since, now)
    }

    /// The Recap's soundtrack for a part of the day: per song heard in `[since, now)` at a local
    /// hour from `from` up to `to` (round past midnight when `from > to`), `(song_json, plays,
    /// secs)`, most played first.
    pub fn hour_songs(&self, since: i64, now: i64, from: i64, to: i64) -> Vec<(String, i64, i64)> {
        all(
            &self.0.lock().unwrap(),
            // An hour is in the part when it is fewer hours past `from` than `to` is.
            // shortcut: 100 rows, then `stats::hour_songs` keeps the songs among them; a part of
            // the day made of 100 streams first would come back empty.
            "SELECT s.song_json, COUNT(*) AS n, SUM(l.secs) AS t FROM listens l
             JOIN listen_songs s ON s.video_id = l.video_id
             WHERE l.played_at >= ?1 AND l.played_at < ?2
               AND (CAST(strftime('%H', l.played_at, 'unixepoch', 'localtime') AS INTEGER) + 24 - ?3)
                   % 24 < (?4 + 24 - ?3) % 24
             GROUP BY l.video_id ORDER BY n DESC, t DESC LIMIT 100",
            [since, now, from, to],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
    }

    /// The Recap's song of the year, day by day: plays of `video_id` per local day (`2026-10-17`)
    /// in `[since, now)`, oldest first, days without one left out.
    pub fn song_days(&self, video_id: &str, since: i64, now: i64) -> Vec<(String, i64)> {
        all(
            &self.0.lock().unwrap(),
            "SELECT date(played_at, 'unixepoch', 'localtime') AS d, COUNT(*) FROM listens
             WHERE video_id = ?1 AND played_at >= ?2 AND played_at < ?3 GROUP BY d ORDER BY d",
            rusqlite::params![video_id, since, now],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
    }
}
