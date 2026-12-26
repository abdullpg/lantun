//! Saving the queue and position, and bringing them back at the next start.

use super::*;

impl AppState {
    /// Persist the queue so a restart can restore it losslessly (context/11 §state). Called
    /// whenever the queue changes or advances.
    ///
    /// The blob is 526 bytes per track (measured), so a 5,000-track queue is a ~2.6 MB
    /// synchronous write, and the advance path calls this on every single track. On an advance
    /// the rows are identical and only the pointer moved, so that case writes ~40 bytes to
    /// `queue_index` instead. `queue_index` is written every time, blob or not, and carries the
    /// fingerprint of the rows it was true for, so `restore_queue` can tell a fresher pointer from
    /// one left over from a different item list.
    pub(super) async fn persist_queue(&self) {
        let (index_json, blob) = {
            let q = self.queue.lock().await;
            let fingerprint = queue_fingerprint(&q.items);
            let index_json = serde_json::json!({
                "current": q.current,
                "repeat": q.repeat,
                // Which item list these numbers were true for. `queue_json` and `queue_index` are
                // two separate writes, so a kill between them, or two `persist_queue` calls
                // landing out of order, can pair a pointer with rows it was never valid for.
                // `restore_queue` checks this before trusting any of it.
                "fp": fingerprint.to_string(),
            })
            .to_string();
            let persist_fp = persist_fingerprint(&q);
            let changed =
                self.last_persisted_fingerprint.swap(persist_fp, Ordering::Relaxed) != persist_fp;
            let blob = changed.then(|| {
                serde_json::json!({
                    "items": &q.items,
                    "current": q.current,
                    "repeat": q.repeat,
                    "shuffleOrig": &q.shuffle_orig,
                    "dynamic": q.dynamic,
                    "radioSeed": &q.radio_seed,
                    "sourceName": &q.source_name,
                    "sourceId": &q.source_id,
                    "radio": q.radio,
                })
                .to_string()
            });
            (index_json, blob)
        };
        if let Some(blob) = blob {
            self.db.set_setting("queue_json", &blob);
        }
        self.db.set_setting("queue_index", &index_json);
    }

    /// Restore the last session's queue on startup — paused, not autoplaying (context/11). The
    /// saved position is applied when the user first hits play (see `start_current`). Emits
    /// `queue-changed` + `now-playing` so the UI shows the restored track.
    pub async fn restore_queue(self: &std::sync::Arc<Self>) {
        let Some(json) = self.db.get_setting("queue_json") else { return };
        let Ok(saved) = serde_json::from_str::<serde_json::Value>(&json) else { return };
        let items: Vec<SongItem> = saved
            .get("items")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default();
        if items.is_empty() {
            return;
        }
        let mut current = (saved.get("current").and_then(|v| v.as_u64()).unwrap_or(0) as usize)
            .min(items.len() - 1);
        // Shuffle/repeat ride the same blob; read tolerantly — old blobs lack them.
        let mut repeat: RepeatMode = saved
            .get("repeat")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default();
        let shuffle_orig: Option<Vec<SongItem>> =
            saved.get("shuffleOrig").and_then(|v| serde_json::from_value(v.clone()).ok()).flatten();
        let radio_seed: Option<String> =
            saved.get("radioSeed").and_then(|v| v.as_str()).map(str::to_owned);
        let source_name: Option<String> =
            saved.get("sourceName").and_then(|v| v.as_str()).map(str::to_owned);
        let source_id: Option<String> =
            saved.get("sourceId").and_then(|v| v.as_str()).map(str::to_owned);
        let radio = saved.get("radio").and_then(|v| v.as_bool()).unwrap_or(false);
        let dynamic = shuffle_orig.is_some()
            && saved.get("dynamic").and_then(|v| v.as_bool()).unwrap_or(false);
        // `queue_index` is rewritten on every persist while `queue_json` is only rewritten when
        // the rows change, so on an advance it is the fresher of the two. But the two are separate
        // writes: a kill between them, or two `persist_queue` calls landing out of order (a
        // background playlist fill racing a track advance), can leave a `queue_index` on disk that
        // was computed against a different item list than the one in `queue_json` now. Trusting it
        // blindly would pair a pointer with rows it was never valid for and `.min(items.len() - 1)`
        // would turn that into a plausible-looking wrong track instead of anything visible. The
        // `fp` stamp is what the index was true for; only apply it when it still matches what we
        // just parsed. A mismatch (or a database written before the stamp existed) falls back to
        // the blob's own current/repeat, which is exactly today's behaviour.
        let items_fp = queue_fingerprint(&items).to_string();
        if let Some(idx) = self
            .db
            .get_setting("queue_index")
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
            .filter(|idx| idx.get("fp").and_then(|v| v.as_str()) == Some(items_fp.as_str()))
        {
            if let Some(c) = idx.get("current").and_then(|v| v.as_u64()) {
                current = (c as usize).min(items.len() - 1);
            }
            if let Some(r) = idx.get("repeat").and_then(|v| serde_json::from_value(v.clone()).ok())
            {
                repeat = r;
            }
        }
        let live = self.db.get_setting("live_video").as_deref() == Some(&items[current].video_id);
        let pos = self.db.get_setting("queue_position").and_then(|s| s.parse::<f64>().ok());
        // A broadcast resumes at its live edge, so its saved position means nothing.
        if let Some(p) = pos.filter(|p| *p > 0.0 && !live) {
            *self.pending_seek.lock().unwrap() = Some((items[current].video_id.clone(), p));
            // Also what the seekbar shows, and what an exit before the first play saves back.
            // Left at 0, quitting without pressing play overwrote the saved position (#502).
            self.latest_position.store(p.to_bits(), Ordering::SeqCst);
        }
        {
            let mut q = self.queue.lock().await;
            q.current = current;
            q.items = items;
            q.repeat = repeat;
            q.shuffle_orig = shuffle_orig;
            q.dynamic = dynamic;
            q.radio_seed = radio_seed;
            q.source_name = source_name;
            q.source_id = source_id;
            q.radio = radio;
            q.live = live;
        }
        if repeat == RepeatMode::One {
            let _ = self.player.set_loop_file(true);
        }
        if let Some(item) = self.current_item().await {
            // Restored, not playing — announce the track but leave playback paused. Declare the
            // paused state *first*: mpv reports `pause: false` while idle at boot, so a track
            // announced before this would briefly look like it was playing (and put a presence card
            // up for a song nobody started).
            self.media_set_playing(false);
            self.emit_now_playing(&item, "restored", live);
            // The stored rating is as old as the database: a like made on another device since
            // has never been seen here (issue #93).
            self.refresh_from_next(&item.video_id, self.generation.load(Ordering::SeqCst));
            self.emit_own("playback-state", "paused");
            // mpv has nothing loaded until play, so it reports neither: the bar gets the saved
            // position and the row's own length from here.
            self.emit_own("position", serde_json::json!({ "position": self.current_position() }));
            self.emit_own("duration", serde_json::json!({ "duration": row_secs(&item) }));
        }
        self.emit_queue().await;
    }

    /// Throttled position persistence for resume-on-restart. Records the latest position always
    /// (for a precise flush on pause) and writes it to the DB at most every 5s.
    pub(super) fn record_position(&self, pos: f64) {
        self.latest_position.store(pos.to_bits(), Ordering::SeqCst);
        let now = now_secs() as u64;
        if now.saturating_sub(self.last_pos_persist.load(Ordering::Relaxed)) >= 5 {
            self.last_pos_persist.store(now, Ordering::Relaxed);
            self.db.set_setting("queue_position", &pos.to_string());
        }
        // Update the OS scrubber (~1s), throttled separately from the DB write. Discord rides the
        // same tick — not to redraw its bar (it runs its own clock off the timestamps we pushed)
        // but so it can notice a seek and re-push. A tick is NOT proof of playback (mpv also fires
        // `time-pos` on seeks while paused), so ask mpv for the play state rather than assuming it.
        if now.saturating_sub(self.last_media_push.load(Ordering::Relaxed)) >= 1 {
            self.last_media_push.store(now, Ordering::Relaxed);
            // Never ask mpv anything here — this runs on the event pump, and `mpv_get_property` is
            // synchronous on mpv's core lock. `is_playing` is kept current by `PlayerEvent::Playing`,
            // which mpv now pushes (it derives from `idle-active`, not just `pause`).
            let playing = self.is_playing.load(Ordering::Relaxed);
            let speed = self.player.speed();
            if let Some(m) = &self.media {
                // Push when the play state flipped, or when the position moved further than one
                // tick of ordinary playback explains (a seek, a track change). Not every second:
                // see `last_media_state`. At a 1 s gate this settles into a push every 2-3
                // seconds, which keeps a polled scrubber within a couple of seconds of the truth.
                let mut last = self.last_media_state.lock().unwrap();
                let send = match *last {
                    None => true,
                    Some((p, at)) => p != playing || (pos - at).abs() > 2.0,
                };
                if send {
                    *last = Some((playing, pos));
                    drop(last);
                    m.set_playback(playing, pos, speed);
                }
            }
            if let Some(d) = &self.discord {
                d.set_position(pos, speed);
            }
            self.lastfm.set_position(pos);
        }
    }

    /// Flush the latest known position to the DB immediately (e.g. on pause), and the time heard
    /// of the play it belongs to.
    pub fn flush_position(&self) {
        let pos = f64::from_bits(self.latest_position.load(Ordering::SeqCst));
        self.db.set_setting("queue_position", &pos.to_string());
        self.save_listen(&mut self.listen.lock().unwrap());
        let due = self.watch.lock().unwrap().pause(std::time::Instant::now(), self.player.volume());
        self.send_watchtime(due);
    }
}

/// Fill a missing item duration from the player response's `lengthSeconds` (e.g. "167") — the
/// exact length of the cut we stream. Never overwrites an existing duration.
/// Repair a queue item from the `/player` response, which is the one thing every entry path (search,
/// album, card, radio, a restored queue, a row replayed out of On Repeat) goes through.
///
/// `length_seconds` fills a duration items from cards/radio arrive without. `author` is
/// `videoDetails.author` from the MAIN client, i.e. YouTube's own artist for the track: it repairs
/// an artist string that is missing (album rows ship the artist column empty) or that is a whole
/// display subtitle rather than a name ("Miley Cyrus • Plastic Hearts • 2020"). A "•" never appears
/// in a real artist line, collabs use "&" and ",". Both shapes reach the player bar, the OS widget
/// and Last.fm, and a wrong artist there is worse than a missing one: it scrobbles as another
/// artist entirely. Rows persisted before this existed are healed the next time they play, because
/// the caller writes the repaired item back into the queue.
pub(super) fn backfill_metadata(
    item: &mut SongItem,
    length_seconds: Option<&str>,
    author: Option<&str>,
    is_video: Option<bool>,
    is_episode: Option<bool>,
    thumbnail: Option<&str>,
) {
    if item.duration.is_none() {
        if let Some(secs) = length_seconds.and_then(|s| s.trim().parse::<i64>().ok()) {
            item.duration = Some(format_duration(secs * 1000));
        }
    }
    // YouTube's own `musicVideoType` outranks whatever the row was parsed with: a card played
    // from a shelf never carried the flag, an album row keeps it after being swapped to its audio
    // id, and a mirrored or restored row has no flag at all. Overwrite, don't OR: a stale `true`
    // on an audio track would put the still album-art "video" on screen (plan 031).
    if let Some(is_video) = is_video {
        item.is_video = is_video;
    }
    if let Some(is_episode) = is_episode {
        item.is_episode = is_episode;
    }
    if let Some(author) = author.map(str::trim).filter(|a| !a.is_empty()) {
        if item.artists.trim().is_empty() || item.artists.contains('•') {
            item.artists = author.to_owned();
            // The per-artist links belong to the string we just replaced; the UI renders them in
            // place of `artists` when they're there, so a stale set would put the bad line back.
            item.artist_runs.clear();
        }
    }
    // Outranks whatever the row already had, same as `is_video`/`is_episode` above: a local copy
    // (`download.rs`'s own thumbnail) opens with no network, which the remote URL it replaces
    // cannot promise once there is none.
    if let Some(thumbnail) = thumbnail {
        item.thumbnail = Some(thumbnail.to_owned());
    }
}

/// Fingerprint of a queue's track list: what `emit_queue` compares to decide whether the UI
/// already has these rows. Hashes length, `video_id`, and every field the panel renders
/// differently per row (`set_video_id`, `queued`, `queued_end`, `queued_from`, `queued_by`,
/// `autoplay`): two rows identical in all of those are interchangeable in the panel, so staying
/// quiet about a swap between them is correct. Deliberately excludes `duration`, `artists`,
/// `title`, `thumbnail` and `rating`: those are exactly the fields `backfill_metadata` repairs on
/// the playing row, and that repair rides along on the `queue-index` event's `current` field on
/// purpose. Hashing them would send the whole queue on every track start and undo the point of
/// that split.
pub(super) fn queue_fingerprint(items: &[SongItem]) -> u64 {
    let mut hasher = DefaultHasher::new();
    items.len().hash(&mut hasher);
    for item in items {
        item.video_id.hash(&mut hasher);
        item.set_video_id.hash(&mut hasher);
        item.queued.hash(&mut hasher);
        item.queued_end.hash(&mut hasher);
        item.queued_from.hash(&mut hasher);
        item.queued_by.hash(&mut hasher);
        item.autoplay.hash(&mut hasher);
        // Only when set: `queue_index` stores this hash on disk, and hashing a `false` into every
        // row would turn each queue saved before the flag existed into a mismatch at the first
        // launch after the update, restoring a stale pointer with the position on the wrong track.
        if item.suggested {
            item.suggested.hash(&mut hasher);
        }
    }
    hasher.finish()
}

/// Dirty key for `queue_json`, which stores more than the rows. `queue_index` carries
/// current/repeat, so anything else the blob holds has to force a blob rewrite by
/// itself. `shuffle_upcoming` only touches rows after `current`, so toggling shuffle while the
/// last track plays leaves `items` byte-identical and the row fingerprint alone would skip the
/// write, losing the shuffle state across a restart.
pub(super) fn persist_fingerprint(q: &QueueState) -> u64 {
    let mut hasher = DefaultHasher::new();
    queue_fingerprint(&q.items).hash(&mut hasher);
    q.shuffle_orig.is_some().hash(&mut hasher);
    q.dynamic.hash(&mut hasher);
    q.radio_seed.hash(&mut hasher);
    q.source_name.hash(&mut hasher);
    q.source_id.hash(&mut hasher);
    q.radio.hash(&mut hasher);
    hasher.finish()
}
