//! The playlist membership index, local playlists and local tracks.

use super::*;

impl Db {
    // --- playlist membership index (which of your playlists hold a track) ----------------------
    // Populated by `commands::sync_playlist_index`, which walks the library's owned playlists.
    // Nothing here talks to YouTube; it is the answer, cached, so a track list can draw the
    // "saved" mark on its first row instead of after a round-trip per song.

    /// Replace one playlist's tracks. Delete-then-insert, not an upsert: a removal made on another
    /// device only disappears if the rows the crawl no longer saw go away with it.
    pub fn set_playlist_tracks(&self, playlist_id: &str, video_ids: &[String]) {
        let mut conn = self.0.lock().unwrap();
        let Ok(tx) = conn.transaction() else { return };
        let _ = tx.execute("DELETE FROM playlist_track WHERE playlist_id = ?1", [playlist_id]);
        for video_id in video_ids {
            let _ = tx.execute(
                "INSERT OR IGNORE INTO playlist_track(playlist_id, video_id) VALUES(?1, ?2)",
                [playlist_id, video_id.as_str()],
            );
        }
        let _ = tx.commit();
    }

    /// One track added to one playlist, so an add made here shows its mark without a re-crawl.
    pub fn add_playlist_track(&self, playlist_id: &str, video_id: &str) {
        let conn = self.0.lock().unwrap();
        let _ = conn.execute(
            "INSERT OR IGNORE INTO playlist_track(playlist_id, video_id) VALUES(?1, ?2)",
            [playlist_id, video_id],
        );
    }

    pub fn remove_playlist_track(&self, playlist_id: &str, video_id: &str) {
        let conn = self.0.lock().unwrap();
        let _ = conn.execute(
            "DELETE FROM playlist_track WHERE playlist_id = ?1 AND video_id = ?2",
            [playlist_id, video_id],
        );
    }

    pub fn has_playlist_track(&self, playlist_id: &str, video_id: &str) -> bool {
        let conn = self.0.lock().unwrap();
        conn.query_row(
            "SELECT 1 FROM playlist_track WHERE playlist_id = ?1 AND video_id = ?2",
            [playlist_id, video_id],
            |_| Ok(()),
        )
        .is_ok()
    }

    pub fn forget_playlist(&self, playlist_id: &str) {
        let conn = self.0.lock().unwrap();
        let _ = conn.execute("DELETE FROM playlist_track WHERE playlist_id = ?1", [playlist_id]);
    }

    /// Drop every playlist the crawl no longer saw: deleted, unsaved, or no longer owned. An
    /// empty list means nothing was indexed, which is the same thing as an empty index.
    pub fn retain_playlists(&self, keep: &[String]) {
        let conn = self.0.lock().unwrap();
        if keep.is_empty() {
            let _ = conn.execute("DELETE FROM playlist_track", []);
            return;
        }
        let holes = vec!["?"; keep.len()].join(",");
        let params = rusqlite::params_from_iter(keep.iter());
        let _ = conn.execute(
            &format!("DELETE FROM playlist_track WHERE playlist_id NOT IN ({holes})"),
            params,
        );
    }

    /// videoId → the playlists holding it, the ones on this machine included (as their
    /// `LOCALPLAYLIST:` browseIds), so the saved mark and "Remove from this playlist" treat both
    /// kinds alike. ponytail: the whole table in one go, like `local_tracks`, since an
    /// owned-playlist library is thousands of rows and the UI needs random access to it on every
    /// row it draws.
    pub fn playlist_memberships(&self) -> std::collections::HashMap<String, Vec<String>> {
        let conn = self.0.lock().unwrap();
        let mut out: std::collections::HashMap<String, Vec<String>> =
            std::collections::HashMap::new();
        let sql = format!(
            "SELECT video_id, playlist_id FROM playlist_track UNION ALL \
             SELECT video_id, '{}' || playlist_id FROM local_playlist_tracks",
            crate::state::LOCAL_PLAYLIST_PREFIX
        );
        if let Ok(mut stmt) = conn.prepare(&sql) {
            if let Ok(rows) =
                stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            {
                for (video_id, playlist_id) in rows.flatten() {
                    out.entry(video_id).or_default().push(playlist_id);
                }
            }
        }
        out
    }

    /// The index is per-account, so signing out or switching channel empties it. The playlists on
    /// this machine belong to no account and are not in that table.
    pub fn clear_playlist_index(&self) {
        let conn = self.0.lock().unwrap();
        let _ = conn.execute("DELETE FROM playlist_track", []);
    }

    // --- playlists on this machine (issue #251) -----------------------------------------------
    // The user's own data, so unlike the cache writes above every write here answers whether it
    // happened: a playlist edit that silently did nothing is a lost edit.

    pub fn create_local_playlist(&self, title: &str, now: i64) -> rusqlite::Result<i64> {
        let conn = self.0.lock().unwrap();
        conn.execute(
            "INSERT INTO local_playlists(title, created_at, updated_at) VALUES(?1, ?2, ?2)",
            rusqlite::params![title, now],
        )?;
        Ok(conn.last_insert_rowid())
    }

    /// Every playlist, the most recently changed first (YouTube's own library order).
    pub fn local_playlists(&self) -> Vec<LocalPlaylist> {
        self.query_local_playlists(None)
    }

    pub fn local_playlist(&self, id: i64) -> Option<LocalPlaylist> {
        self.query_local_playlists(Some(id)).pop()
    }

    pub(super) fn query_local_playlists(&self, id: Option<i64>) -> Vec<LocalPlaylist> {
        let conn = self.0.lock().unwrap();
        let sql = format!(
            "SELECT p.id, p.title, p.description,
                    (SELECT COUNT(*) FROM local_playlist_tracks t WHERE t.playlist_id = p.id),
                    (SELECT song_json FROM local_playlist_tracks t WHERE t.playlist_id = p.id
                     ORDER BY t.pos, t.id LIMIT 1)
             FROM local_playlists p {}
             ORDER BY p.updated_at DESC, p.id DESC",
            if id.is_some() { "WHERE p.id = ?1" } else { "" }
        );
        let row = |r: &rusqlite::Row| {
            Ok(LocalPlaylist {
                id: r.get(0)?,
                title: r.get(1)?,
                description: r.get(2)?,
                count: r.get(3)?,
                first_song: r.get(4)?,
            })
        };
        let mut out = Vec::new();
        if let Ok(mut stmt) = conn.prepare(&sql) {
            let rows = match id {
                Some(id) => stmt.query_map([id], row),
                None => stmt.query_map([], row),
            };
            if let Ok(rows) = rows {
                out.extend(rows.flatten());
            }
        }
        out
    }

    /// One playlist's tracks in the order they were added, as `(row id, song_json, added_at)`.
    pub fn local_playlist_tracks(&self, id: i64) -> Vec<(i64, String, i64)> {
        let conn = self.0.lock().unwrap();
        let mut out = Vec::new();
        if let Ok(mut stmt) = conn.prepare(
            "SELECT id, song_json, added_at FROM local_playlist_tracks WHERE playlist_id = ?1 \
             ORDER BY pos, id",
        ) {
            if let Ok(rows) = stmt.query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))) {
                out.extend(rows.flatten());
            }
        }
        out
    }

    /// Row id of `video_id` in a local playlist, if present.
    pub fn local_playlist_row_for_video(&self, id: i64, video_id: &str) -> Option<i64> {
        let conn = self.0.lock().unwrap();
        conn.query_row(
            "SELECT id FROM local_playlist_tracks WHERE playlist_id = ?1 AND video_id = ?2",
            rusqlite::params![id, video_id],
            |r| r.get(0),
        )
        .ok()
    }

    /// Append `(video_id, song_json)` rows, answering per row whether it went in: `false` is a
    /// track the playlist already holds, which is refused the way YouTube refuses one. One
    /// transaction, so a bulk add of a whole album is one fsync and lands all or nothing.
    pub fn add_local_playlist_tracks(
        &self,
        id: i64,
        songs: &[(String, String)],
        now: i64,
    ) -> rusqlite::Result<Vec<bool>> {
        let mut conn = self.0.lock().unwrap();
        let tx = conn.transaction()?;
        let exists: bool =
            tx.query_row("SELECT COUNT(*) FROM local_playlists WHERE id = ?1", [id], |r| {
                r.get::<_, i64>(0).map(|n| n > 0)
            })?;
        if !exists {
            return Err(rusqlite::Error::QueryReturnedNoRows);
        }
        let mut added = Vec::with_capacity(songs.len());
        for (video_id, json) in songs {
            let n = tx.execute(
                "INSERT OR IGNORE INTO local_playlist_tracks(playlist_id, video_id, song_json, \
                 added_at, pos) VALUES(?1, ?2, ?3, ?4, \
                 (SELECT COALESCE(MAX(pos), 0) + 1 FROM local_playlist_tracks WHERE playlist_id = ?1))",
                rusqlite::params![id, video_id, json, now],
            )?;
            added.push(n > 0);
        }
        if added.contains(&true) {
            tx.execute("UPDATE local_playlists SET updated_at = ?1 WHERE id = ?2", [now, id])?;
        }
        tx.commit()?;
        Ok(added)
    }

    /// Reorder a track within the playlist by moving `row` before `before` (or at the end if `None`),
    /// rewriting all positions sequentially and updating the playlist's `updated_at` timestamp.
    pub fn move_local_playlist_track(
        &self,
        id: i64,
        row: i64,
        before: Option<i64>,
        now: i64,
    ) -> rusqlite::Result<()> {
        let mut conn = self.0.lock().unwrap();
        let tx = conn.transaction()?;
        let mut ids = {
            let mut stmt = tx.prepare(
                "SELECT id FROM local_playlist_tracks WHERE playlist_id = ?1 ORDER BY pos, id",
            )?;
            let rows = stmt.query_map([id], |r| r.get(0))?;
            rows.collect::<rusqlite::Result<Vec<i64>>>()?
        };

        let idx = match ids.iter().position(|&x| x == row) {
            Some(i) => i,
            None => return Err(rusqlite::Error::QueryReturnedNoRows),
        };
        ids.remove(idx);

        match before {
            Some(b) => {
                let target_idx = match ids.iter().position(|&x| x == b) {
                    Some(i) => i,
                    None => return Err(rusqlite::Error::QueryReturnedNoRows),
                };
                ids.insert(target_idx, row);
            }
            None => {
                ids.push(row);
            }
        }

        for (pos, track_id) in ids.iter().enumerate() {
            tx.execute(
                "UPDATE local_playlist_tracks SET pos = ?1 WHERE id = ?2",
                rusqlite::params![pos as i64, track_id],
            )?;
        }

        tx.execute(
            "UPDATE local_playlists SET updated_at = ?1 WHERE id = ?2",
            rusqlite::params![now, id],
        )?;

        tx.commit()?;
        Ok(())
    }

    /// Put the playlist's rows in this order (row ids). Scoped to the playlist like the removal.
    pub fn order_local_playlist(&self, id: i64, rows: &[i64], now: i64) -> rusqlite::Result<()> {
        let mut conn = self.0.lock().unwrap();
        let tx = conn.transaction()?;
        for (pos, row) in rows.iter().enumerate() {
            tx.execute(
                "UPDATE local_playlist_tracks SET pos = ?1 WHERE playlist_id = ?2 AND id = ?3",
                [pos as i64, id, *row],
            )?;
        }
        tx.execute("UPDATE local_playlists SET updated_at = ?1 WHERE id = ?2", [now, id])?;
        tx.commit()
    }

    /// Drop rows by their row id. Scoped to the playlist, so a stale id from another list can
    /// never take out someone else's row.
    pub fn remove_local_playlist_tracks(
        &self,
        id: i64,
        rows: &[i64],
        now: i64,
    ) -> rusqlite::Result<()> {
        let mut conn = self.0.lock().unwrap();
        let tx = conn.transaction()?;
        for row in rows {
            tx.execute(
                "DELETE FROM local_playlist_tracks WHERE playlist_id = ?1 AND id = ?2",
                [id, *row],
            )?;
        }
        tx.execute("UPDATE local_playlists SET updated_at = ?1 WHERE id = ?2", [now, id])?;
        tx.commit()
    }

    /// Rename and/or re-describe. `None` leaves that field as it is. Errors when there is no such
    /// playlist, rather than reporting an edit nothing received.
    pub fn edit_local_playlist(
        &self,
        id: i64,
        title: Option<&str>,
        description: Option<&str>,
        now: i64,
    ) -> rusqlite::Result<()> {
        let conn = self.0.lock().unwrap();
        let n = conn.execute(
            "UPDATE local_playlists SET title = COALESCE(?1, title),
                 description = COALESCE(?2, description), updated_at = ?3 WHERE id = ?4",
            rusqlite::params![title, description, now, id],
        )?;
        if n == 0 {
            return Err(rusqlite::Error::QueryReturnedNoRows);
        }
        Ok(())
    }

    pub fn delete_local_playlist(&self, id: i64) -> rusqlite::Result<()> {
        let mut conn = self.0.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM local_playlist_tracks WHERE playlist_id = ?1", [id])?;
        tx.execute("DELETE FROM local_playlists WHERE id = ?1", [id])?;
        tx.commit()
    }

    // --- local music library (local.rs) -------------------------------------------------------

    /// Every known file with its recorded mtime — the scanner re-reads tags only where it differs.
    pub fn local_mtimes(&self) -> std::collections::HashMap<String, i64> {
        let conn = self.0.lock().unwrap();
        let mut out = std::collections::HashMap::new();
        if let Ok(mut stmt) = conn.prepare("SELECT path, mtime FROM local_tracks") {
            if let Ok(rows) = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?))) {
                out.extend(rows.flatten());
            }
        }
        out
    }

    /// Upsert a batch in one transaction. SQLite fsyncs per statement otherwise, which is the
    /// difference between a first scan taking a second and taking minutes.
    pub fn put_local_tracks(&self, tracks: &[LocalTrack]) {
        if tracks.is_empty() {
            return;
        }
        let mut conn = self.0.lock().unwrap();
        let Ok(tx) = conn.transaction() else { return };
        for t in tracks {
            let _ = tx.execute(
                LOCAL_TRACK_UPSERT,
                rusqlite::params![
                    t.path,
                    t.title,
                    t.artist,
                    t.album,
                    t.album_key,
                    t.album_artist,
                    t.track_no,
                    t.duration_secs,
                    t.cover,
                    t.mtime,
                    t.disc_no
                ],
            );
        }
        let _ = tx.commit();
    }

    /// Forget files that are no longer on disk (the user deleted or moved them).
    pub fn delete_local_tracks(&self, paths: &[String]) {
        if paths.is_empty() {
            return;
        }
        let mut conn = self.0.lock().unwrap();
        let Ok(tx) = conn.transaction() else { return };
        for p in paths {
            let _ = tx.execute("DELETE FROM local_tracks WHERE path = ?1", [p]);
        }
        let _ = tx.commit();
    }

    /// All tracks, or one album's, in album order. ponytail: loads the whole table — a personal
    /// collection is thousands of rows, so paging it would buy nothing.
    pub fn local_tracks(&self, album_key: Option<&str>) -> Vec<LocalTrack> {
        let conn = self.0.lock().unwrap();
        let sql =
            "SELECT path, title, artist, album, album_key, album_artist, track_no, duration_secs, cover, mtime, disc_no
                   FROM local_tracks {WHERE}";
        let sql =
            sql.replace("{WHERE}", if album_key.is_some() { "WHERE album_key = ?1" } else { "" });
        let mut out = Vec::new();
        let row = |r: &rusqlite::Row| {
            Ok(LocalTrack {
                path: r.get(0)?,
                title: r.get(1)?,
                artist: r.get(2)?,
                album: r.get(3)?,
                album_key: r.get(4)?,
                album_artist: r.get(5)?,
                track_no: r.get(6)?,
                duration_secs: r.get(7)?,
                cover: r.get(8)?,
                mtime: r.get(9)?,
                disc_no: r.get(10)?,
            })
        };
        if let Ok(mut stmt) = conn.prepare(&sql) {
            let rows = match album_key {
                Some(k) => stmt.query_map([k], row),
                None => stmt.query_map([], row),
            };
            if let Ok(rows) = rows {
                out.extend(rows.flatten());
            }
        }
        // Disc before track, since every disc numbers from 1 (issue #315). The folder sits between
        // them for a rip with no disc tag: CD1/ and CD2/ keep their tracks apart instead of
        // interleaving them. It changes nothing for an album that lives in one folder.
        //
        // The album itself goes right after the title, or two albums sharing one ("Greatest Hits")
        // are dealt out a disc at a time. With no album artist the key is the folder's digest
        // (`local::tagged_album_key`), so the folder stands in for it there: it sorts by name,
        // which keeps an untagged CD1/ ahead of CD2/.
        fn order(
            t: &LocalTrack,
        ) -> (&str, &str, Option<&std::path::Path>, i64, Option<&std::path::Path>, i64, &str)
        {
            let dir = std::path::Path::new(&t.path).parent();
            let (key, key_dir) = match t.album_artist {
                Some(_) => (t.album_key.as_str(), None),
                None => ("", dir),
            };
            (&t.album, key, key_dir, t.disc_no, dir, t.track_no, &t.title)
        }
        out.sort_by(|a, b| order(a).cmp(&order(b)));
        out
    }
}
