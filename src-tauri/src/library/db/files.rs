//! Downloads, the long-term audio cache and cover thumbnails.

use super::*;

impl Db {
    /// The covers saved beside kept audio, by videoId: a download's wins over the cache's. A
    /// download whose cover never arrived still holds the web address, left out here.
    pub fn local_covers(&self) -> std::collections::HashMap<String, String> {
        let conn = self.0.lock().unwrap();
        let sql = "SELECT video_id, thumbnail FROM audio_cache WHERE thumbnail IS NOT NULL
                   UNION ALL SELECT video_id, thumbnail FROM downloads
                   WHERE state = 'done' AND thumbnail IS NOT NULL AND thumbnail NOT LIKE 'http%'";
        let Ok(mut stmt) = conn.prepare(sql) else { return Default::default() };
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .map(|rows| rows.flatten().collect())
            .unwrap_or_default()
    }

    // --- web cover copies (thumbcache.rs) -----------------------------------------------------

    /// Every saved web cover, by the address pages carry.
    pub fn thumb_paths(&self) -> std::collections::HashMap<String, String> {
        let conn = self.0.lock().unwrap();
        let Ok(mut stmt) = conn.prepare("SELECT url, path FROM thumb_cache") else {
            return Default::default();
        };
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .map(|rows| rows.flatten().collect())
            .unwrap_or_default()
    }

    /// Marks `url` used now. False when there is no copy of it.
    pub fn thumb_touch(&self, url: &str, now: i64) -> bool {
        let conn = self.0.lock().unwrap();
        conn.execute(
            "UPDATE thumb_cache SET used_at = ?2 WHERE url = ?1",
            rusqlite::params![url, now],
        )
        .is_ok_and(|n| n > 0)
    }

    pub fn put_thumb(&self, url: &str, path: &str, bytes: i64, now: i64) {
        let conn = self.0.lock().unwrap();
        let _ = conn.execute(
            "INSERT INTO thumb_cache(url, path, bytes, used_at) VALUES(?1, ?2, ?3, ?4)
             ON CONFLICT(url) DO UPDATE SET path = excluded.path, bytes = excluded.bytes,
                used_at = excluded.used_at",
            rusqlite::params![url, path, bytes, now],
        );
    }

    /// Forgets the least recently used copies past `max_files` or `max_bytes`; their files, for
    /// the caller to delete.
    pub fn prune_thumbs(&self, max_files: usize, max_bytes: i64) -> Vec<String> {
        let conn = self.0.lock().unwrap();
        let Ok(mut stmt) =
            conn.prepare("SELECT url, path, bytes FROM thumb_cache ORDER BY used_at DESC, url")
        else {
            return Vec::new();
        };
        let rows: Vec<(String, String, i64)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map(|rows| rows.flatten().collect())
            .unwrap_or_default();
        let (mut files, mut total, mut gone) = (0usize, 0i64, Vec::new());
        for (url, path, bytes) in rows {
            files += 1;
            total += bytes;
            if files > max_files || total > max_bytes {
                let _ = conn.execute("DELETE FROM thumb_cache WHERE url = ?1", [&url]);
                gone.push(path);
            }
        }
        gone
    }

    /// Forgets every copy; their files, for the caller to delete.
    pub fn clear_thumbs(&self) -> Vec<String> {
        let conn = self.0.lock().unwrap();
        let paths = conn
            .prepare("SELECT path FROM thumb_cache")
            .and_then(|mut s| s.query_map([], |r| r.get(0)).map(|r| r.flatten().collect()))
            .unwrap_or_default();
        let _ = conn.execute("DELETE FROM thumb_cache", []);
        paths
    }

    pub(super) fn strings(&self, sql: &str) -> Vec<String> {
        let conn = self.0.lock().unwrap();
        let Ok(mut stmt) = conn.prepare(sql) else { return Vec::new() };
        stmt.query_map([], |r| r.get(0)).map(|rows| rows.flatten().collect()).unwrap_or_default()
    }

    /// A song's release year from what this machine already holds: the metadata kept for the song,
    /// else a saved copy of its album's page. `None` when neither says.
    pub fn release_year(&self, video_id: &str, album_id: Option<&str>) -> Option<String> {
        let conn = self.0.lock().unwrap();
        let year = |sql: &str, id: &str| -> Option<String> {
            conn.query_row(sql, [id], |r| r.get(0)).ok().flatten()
        };
        year(
            "SELECT json_extract(song_json, '$.year') FROM song_meta WHERE video_id = ?1",
            video_id,
        )
        .or_else(|| {
            // Snapshot keys are `account|name` (snapshot.rs).
            year(
                "SELECT json_extract(item.value, '$.year')
                     FROM api_snapshot AS page, json_each(page.json, '$.items') AS item
                     WHERE substr(page.key, instr(page.key, '|') + 1) = 'album:' || ?1
                       AND json_extract(item.value, '$.year') IS NOT NULL LIMIT 1",
                album_id?,
            )
        })
    }

    pub fn put_song_meta(&self, video_id: &str, song_json: &str) {
        let conn = self.0.lock().unwrap();
        let _ = conn.execute(
            "INSERT INTO song_meta(video_id, song_json) VALUES(?1, ?2)
             ON CONFLICT(video_id) DO UPDATE SET song_json = excluded.song_json",
            [video_id, song_json],
        );
    }

    // --- songs waiting for the long-term cache (playcache.rs) ---------------------------------

    /// Remembers a song the cache still owes, across restarts. Keeps its attempt count.
    pub fn put_pending_cache(&self, video_id: &str, duration_secs: i64, thumbnail: Option<&str>) {
        let conn = self.0.lock().unwrap();
        let _ = conn.execute(
            "INSERT INTO pending_cache(video_id, duration_secs, thumbnail) VALUES(?1, ?2, ?3)
             ON CONFLICT(video_id) DO NOTHING",
            rusqlite::params![video_id, duration_secs, thumbnail],
        );
    }

    pub fn delete_pending_cache(&self, video_id: &str) {
        let conn = self.0.lock().unwrap();
        let _ = conn.execute("DELETE FROM pending_cache WHERE video_id = ?1", [video_id]);
    }

    pub fn clear_pending_cache(&self) {
        let conn = self.0.lock().unwrap();
        let _ = conn.execute("DELETE FROM pending_cache", []);
    }

    /// Counts a failed fetch, and gives the song up after `limit` of them.
    pub fn failed_pending_cache(&self, video_id: &str, limit: i64) {
        let conn = self.0.lock().unwrap();
        let _ = conn.execute(
            "UPDATE pending_cache SET attempts = attempts + 1 WHERE video_id = ?1",
            [video_id],
        );
        let _ = conn.execute(
            "DELETE FROM pending_cache WHERE video_id = ?1 AND attempts >= ?2",
            rusqlite::params![video_id, limit],
        );
    }

    // --- downloads (offline playback) --------------------------------------------------------

    /// Queue a track for download, unless it already has a row (downloading, done, or already
    /// queued): clicking Download twice must not restart a finished file or duplicate a queue
    /// entry. `true` only when a fresh row was inserted — the caller wakes the worker on that, not
    /// on an existing one that's already running or already has its file.
    pub fn enqueue_download(
        &self,
        video_id: &str,
        title: &str,
        artists: &str,
        thumbnail: Option<&str>,
        duration_secs: i64,
        now: i64,
    ) -> bool {
        let conn = self.0.lock().unwrap();
        conn.execute(
            "INSERT INTO downloads(video_id, title, artists, thumbnail, duration_secs, state, queued_at)
             VALUES(?1, ?2, ?3, ?4, ?5, 'queued', ?6)
             ON CONFLICT(video_id) DO NOTHING",
            rusqlite::params![video_id, title, artists, thumbnail, duration_secs, now],
        )
        .is_ok_and(|changed| changed > 0)
    }

    pub fn get_download(&self, video_id: &str) -> Option<DownloadRow> {
        let conn = self.0.lock().unwrap();
        conn.query_row(
            "SELECT video_id, title, artists, thumbnail, duration_secs, state, bytes_done, bytes_total, file_path, error, queued_at
             FROM downloads WHERE video_id = ?1",
            [video_id],
            DownloadRow::from_row,
        )
        .ok()
    }

    /// Every download, newest-queued first — what the Downloads page shows.
    pub fn list_downloads(&self) -> Vec<DownloadRow> {
        let conn = self.0.lock().unwrap();
        let mut stmt = match conn.prepare(
            "SELECT video_id, title, artists, thumbnail, duration_secs, state, bytes_done, bytes_total, file_path, error, queued_at
             FROM downloads ORDER BY queued_at DESC",
        ) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        stmt.query_map([], DownloadRow::from_row)
            .map(|rows| rows.flatten().collect())
            .unwrap_or_default()
    }

    /// The oldest still-queued row, for the worker to pick up next. One at a time (`AppState`'s
    /// worker loop), so queue order is also download order.
    pub fn next_queued_download(&self) -> Option<DownloadRow> {
        let conn = self.0.lock().unwrap();
        conn.query_row(
            "SELECT video_id, title, artists, thumbnail, duration_secs, state, bytes_done, bytes_total, file_path, error, queued_at
             FROM downloads WHERE state = 'queued' ORDER BY queued_at ASC LIMIT 1",
            [],
            DownloadRow::from_row,
        )
        .ok()
    }

    pub fn set_download_downloading(&self, video_id: &str) {
        let conn = self.0.lock().unwrap();
        let _ = conn.execute(
            "UPDATE downloads SET state = 'downloading', error = NULL WHERE video_id = ?1",
            [video_id],
        );
    }

    /// `bytes_total` only overwrites the stored value once it's actually known (the first response
    /// header): a later call with `None` (there won't be one, but nothing should ever blank it).
    pub fn set_download_progress(&self, video_id: &str, bytes_done: i64, bytes_total: Option<i64>) {
        let conn = self.0.lock().unwrap();
        let _ = conn.execute(
            "UPDATE downloads SET bytes_done = ?1, bytes_total = COALESCE(?2, bytes_total) WHERE video_id = ?3",
            rusqlite::params![bytes_done, bytes_total, video_id],
        );
    }

    pub fn set_download_done(&self, video_id: &str, file_path: &str, bytes_total: i64) {
        let conn = self.0.lock().unwrap();
        let _ = conn.execute(
            "UPDATE downloads SET state = 'done', file_path = ?1, bytes_done = ?2, bytes_total = ?2, error = NULL WHERE video_id = ?3",
            rusqlite::params![file_path, bytes_total, video_id],
        );
    }

    /// Points a finished download's `thumbnail` at the copy `download.rs` saved beside the audio,
    /// so the row (and anything a queue backfills from it) shows art that still opens with no
    /// network — the remote URL it was queued with otherwise stays, which is what offline
    /// playback had instead before this: a broken image the moment it's actually needed.
    pub fn set_download_thumbnail(&self, video_id: &str, path: &str) {
        let conn = self.0.lock().unwrap();
        let _ = conn
            .execute("UPDATE downloads SET thumbnail = ?1 WHERE video_id = ?2", [path, video_id]);
    }

    pub fn set_download_failed(&self, video_id: &str, error: &str) {
        let conn = self.0.lock().unwrap();
        let _ = conn.execute(
            "UPDATE downloads SET state = 'failed', error = ?1 WHERE video_id = ?2",
            [error, video_id],
        );
    }

    /// Remove a download's row. The file on disk is the caller's to delete (`download.rs`) — this
    /// only forgets the bookkeeping, same division as `local::forget_missing`.
    pub fn delete_download(&self, video_id: &str) {
        let conn = self.0.lock().unwrap();
        let _ = conn.execute("DELETE FROM downloads WHERE video_id = ?1", [video_id]);
    }

    /// A row left `downloading` at the last clean read is one the app crashed or was killed
    /// mid-transfer on — never one actually in progress, since nothing resumes until this runs.
    /// Put back in the queue so the worker gives it another try instead of leaving it stuck.
    pub fn requeue_stuck_downloads(&self) {
        let conn = self.0.lock().unwrap();
        let _ =
            conn.execute("UPDATE downloads SET state = 'queued' WHERE state = 'downloading'", []);
    }

    // --- audio cache (automatic, long-term) --------------------------------------------------

    /// A cached track's file and, once `fetch_thumbnail` has saved one, its local cover —
    /// `playcache::playback_data` hands the latter straight to the player so a track from this
    /// cache keeps its art with no network, same as a `downloads` row already does.
    pub fn get_audio_cache(&self, video_id: &str) -> Option<AudioCacheRow> {
        let conn = self.0.lock().unwrap();
        conn.query_row(
            "SELECT file_path, bytes, thumbnail FROM audio_cache WHERE video_id = ?1",
            [video_id],
            |r| Ok(AudioCacheRow { file_path: r.get(0)?, bytes: r.get(1)?, thumbnail: r.get(2)? }),
        )
        .ok()
    }

    /// All long-term cache entries for startup reconciliation. The cache is disposable, so rows
    /// whose files were removed outside the app can be forgotten eagerly instead of lingering
    /// until that exact song is played again.
    pub fn audio_cache_entries(&self) -> Vec<(String, AudioCacheRow)> {
        let conn = self.0.lock().unwrap();
        let Ok(mut stmt) =
            conn.prepare("SELECT video_id, file_path, bytes, thumbnail FROM audio_cache")
        else {
            return Vec::new();
        };
        stmt.query_map([], |r| {
            Ok((
                r.get(0)?,
                AudioCacheRow { file_path: r.get(1)?, bytes: r.get(2)?, thumbnail: r.get(3)? },
            ))
        })
        .map(|rows| rows.flatten().collect())
        .unwrap_or_default()
    }

    /// A cache hit is also a use: bumps the row to the front of the LRU order so a track in
    /// regular rotation never ages out ahead of one played once and forgotten.
    pub fn touch_audio_cache(&self, video_id: &str, now: i64) {
        let conn = self.0.lock().unwrap();
        let _ = conn.execute(
            "UPDATE audio_cache SET last_played_at = ?1 WHERE video_id = ?2",
            rusqlite::params![now, video_id],
        );
    }

    pub fn put_audio_cache(&self, video_id: &str, file_path: &str, bytes: i64, now: i64) {
        let conn = self.0.lock().unwrap();
        let _ = conn.execute(
            "INSERT INTO audio_cache(video_id, file_path, bytes, last_played_at) VALUES(?1, ?2, ?3, ?4)
             ON CONFLICT(video_id) DO UPDATE SET
                file_path = excluded.file_path, bytes = excluded.bytes, last_played_at = excluded.last_played_at",
            rusqlite::params![video_id, file_path, bytes, now],
        );
    }

    /// Points a cached track's `thumbnail` at the local copy `playcache.rs` saved beside the
    /// audio, mirroring `set_download_thumbnail`. Best-effort: the row's remote URL (if the
    /// caller had one) is what the queue already shows either way.
    pub fn set_audio_cache_thumbnail(&self, video_id: &str, path: &str) {
        let conn = self.0.lock().unwrap();
        let _ = conn
            .execute("UPDATE audio_cache SET thumbnail = ?1 WHERE video_id = ?2", [path, video_id]);
    }

    /// The row's file vanished since it was cached (same story as a `downloads` row whose file
    /// the user deleted by hand) — forget it so `resolve` falls back to streaming instead of
    /// erroring on a dead path.
    pub fn delete_audio_cache(&self, video_id: &str) {
        let conn = self.0.lock().unwrap();
        let _ = conn.execute("DELETE FROM audio_cache WHERE video_id = ?1", [video_id]);
    }

    /// Drops the least-recently-played rows until the total fits within `limit_bytes`, returning
    /// the file paths of what it dropped — `playcache` deletes those from disk; this only forgets
    /// the bookkeeping, same division as [`Db::delete_download`].
    pub fn evict_audio_cache_lru(&self, limit_bytes: i64) -> Vec<String> {
        let conn = self.0.lock().unwrap();
        let total: i64 = conn
            .query_row("SELECT COALESCE(SUM(bytes), 0) FROM audio_cache", [], |r| r.get(0))
            .unwrap_or(0);
        if total <= limit_bytes {
            return Vec::new();
        }
        let rows: Vec<(String, String, i64)> = {
            let Ok(mut stmt) = conn.prepare(
                "SELECT video_id, file_path, bytes FROM audio_cache ORDER BY last_played_at ASC",
            ) else {
                return Vec::new();
            };
            stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                .map(|rows| rows.flatten().collect())
                .unwrap_or_default()
        };
        let mut over = total - limit_bytes;
        let mut dropped = Vec::new();
        for (video_id, path, bytes) in rows {
            if over <= 0 {
                break;
            }
            let _ = conn.execute("DELETE FROM audio_cache WHERE video_id = ?1", [&video_id]);
            over -= bytes;
            dropped.push(path);
        }
        dropped
    }

    /// Every cached file's path, and forgets all of them — "Clear caches" and the Storage tab's
    /// own clear action both want the files gone, not just the rows.
    pub fn clear_audio_cache(&self) -> Vec<String> {
        let conn = self.0.lock().unwrap();
        let paths: Vec<String> = {
            let Ok(mut stmt) = conn.prepare("SELECT file_path FROM audio_cache") else {
                return Vec::new();
            };
            stmt.query_map([], |r| r.get(0))
                .map(|rows| rows.flatten().collect())
                .unwrap_or_default()
        };
        let _ = conn.execute("DELETE FROM audio_cache", []);
        paths
    }
}
