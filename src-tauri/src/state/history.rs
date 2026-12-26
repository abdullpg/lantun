//! Position ticks, play history, watch time and listening stats.

use super::*;

impl AppState {
    /// A position tick from mpv. Once the current track passes the play threshold (context/01
    /// §registerPlayback) this counts the play locally (the On Repeat playlist) and fires the
    /// watch-history ping, latched to happen exactly once per play. The ping is additionally
    /// gated on the `enable_history` setting + being logged in. Best-effort (errors logged).
    /// Every tick also feeds the play's watch time, reported once the ping is out (#764).
    pub async fn on_position(&self, pos: f64) {
        self.record_position(pos);
        self.hear(pos);
        let playing = self.is_playing.load(Ordering::Relaxed);
        let due = self.watch.lock().unwrap().tick(
            pos,
            playing,
            std::time::Instant::now(),
            self.player.volume(),
        );
        self.send_watchtime(due);
        // On a karaoke stream, the playhead must stay where it is written. Every seek lands here
        // (the bar, media keys, hotkeys, Listen Together), so this is the one check for all of them.
        if let Some(engine) = self.karaoke_engine() {
            if let Some(vid) = engine.playing_stream() {
                if !engine.stream_complete(&vid)
                    && engine.stream_ready_secs(&vid, pos) < 0.5
                    && engine.take_playing_stream(&vid)
                {
                    if let Some(me) = self.app.try_state::<std::sync::Arc<AppState>>() {
                        let me = me.inner().clone();
                        tauri::async_runtime::spawn(async move {
                            me.karaoke_stream_fallback(&vid).await;
                        });
                    }
                }
            }
        }
        // Latched: nothing below can fire again for this play, so don't queue up behind the
        // queue mutex on every tick just to be told so. See `AppState::history_pinged`.
        if self.history_pinged.load(Ordering::Relaxed) {
            return;
        }
        let crossed = {
            let mut q = self.queue.lock().await;
            // `swap` and not a store: the early-return above reads the flag outside the lock,
            // so the latch has to be the thing that decides, not the read. Latches even if the
            // ping below is missing or fails, so it is never retried.
            if pos >= history_threshold(q.duration)
                && !self.history_pinged.swap(true, Ordering::Relaxed)
            {
                // Taken, not cloned: a tracking block is good for one play, so a Repeat One loop
                // finds none here and fetches its own (#764).
                Some((q.playback_ping.take(), q.cpn.clone(), q.items.get(q.current).cloned()))
            } else {
                None
            }
        };
        let Some((ping, cpn, played)) = crossed else { return };
        let video_id = played.as_ref().map(|i| i.video_id.clone());

        // Local play count (On Repeat, the stats page), on the same threshold. Deliberately not
        // gated on `enable_history` or sign-in: that setting is about registering plays with
        // YouTube, while this never leaves the machine and has to work signed out. Local files
        // count too; On Repeat leaves them out when it reads.
        // ponytail: resuming a restored track from past the threshold counts it a second time (the
        // watch-history ping has always done the same). One extra count per launch, for one song.
        // If it ever skews the stats, pass the `pending_seek` offset into the latch and skip the
        // record when the play didn't start near zero.
        // Not while a lyrics page holds the player (see `hear`).
        if let Some(item) = played.filter(|_| !self.crossfade_hold.load(Ordering::Relaxed)) {
            if let Ok(json) = serde_json::to_string(&item) {
                {
                    let mut l = self.listen.lock().unwrap();
                    l.row =
                        self.db.record_listen(&item.video_id, &json, now_secs(), l.heard as i64);
                    l.saved = l.heard;
                }
                // Linked devices that share history get it, and the play before it, now final.
                if self.link.linked() {
                    self.link.sync_play_counted();
                }
            }
        }

        if !self.history_enabled() || !self.it.is_logged_in() {
            return;
        }
        let Some(video_id) = video_id.filter(|v| !crate::local::is_local_song(v)) else { return };
        let Some(me) = self.app.try_state::<Arc<AppState>>().map(|s| s.inner().clone()) else {
            return;
        };
        tauri::async_runtime::spawn(async move { me.register_play(&video_id, ping, &cpn).await });
    }

    /// Register a play in watch history, then report its watch time from here on (#764).
    ///
    /// A tracking block is good for one play. The one that came with the stream is used once and
    /// dropped from the stream cache; a play with none (a Repeat One loop, a replay off the cache)
    /// fetches its own, as music.youtube.com does for every loop, so each replay gets its own
    /// `ei`/`plid` instead of folding into the first.
    // ponytail: the same video primed as its own lookahead (a one-song queue on repeat-all) is
    // resolved before this play's ping is spent, so it inherits the same block. Forget the ping at
    // resolve time instead if that ever matters.
    pub(super) async fn register_play(
        &self,
        video_id: &str,
        ping: Option<PlaybackPing>,
        cpn: &str,
    ) {
        // Read now: by the time a send fails, another account may be signed in.
        let account = self.history_account();
        let played_at = now_secs();
        if !self.send_history_ping(video_id, ping, cpn, true).await {
            if let Some(account) = account {
                self.db.push_pending_history(&account, video_id, played_at);
            }
        }
    }

    /// Who a watch-history ping would be recorded for: the Google account and its channel.
    pub(super) fn history_account(&self) -> Option<String> {
        let account = self.db.get_setting("active_account")?;
        Some(format!("{account}|{}", self.it.data_sync_id().unwrap_or_default()))
    }

    /// Send the plays whose ping failed, until one fails again (most likely still offline). Called
    /// on a timer. YouTube has no way to date a play, so they land in the history at the time they
    /// are sent; ones older than a week are dropped rather than sent that late.
    pub async fn flush_pending_history(&self) {
        const KEEP_SECS: i64 = 7 * 24 * 3600;
        loop {
            if !self.history_enabled() {
                self.db.clear_pending_history(); // turned off: they are not to be sent
                return;
            }
            if !self.it.is_logged_in() {
                return;
            }
            let Some(account) = self.history_account() else { return };
            let Some((id, video_id)) =
                self.db.next_pending_history(&account, now_secs() - KEEP_SECS)
            else {
                return;
            };
            let cpn = innertube::generate_cpn();
            let ping = self.orchestrator.fresh_ping(&video_id, &self.disabled_clients()).await;
            // Looking the ping up takes a while: the switch or the account may have changed.
            if !self.history_enabled() || self.history_account().as_ref() != Some(&account) {
                return;
            }
            let sent = match ping {
                Some(p) => self.send_history_ping(&video_id, Some(p), &cpn, false).await,
                None => false,
            };
            if !sent {
                self.db.retry_pending_history(id);
                return;
            }
            self.db.remove_pending_history(id);
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        }
    }

    /// One watch-history ping. False if it is worth sending again later. `live` is the play now
    /// playing, whose watch time is then reported.
    pub(super) async fn send_history_ping(
        &self,
        video_id: &str,
        ping: Option<PlaybackPing>,
        cpn: &str,
        live: bool,
    ) -> bool {
        let ping = match ping {
            Some(p) => {
                self.db.forget_stream_ping(video_id);
                Some(p)
            }
            None => self.orchestrator.fresh_ping(video_id, &self.disabled_clients()).await,
        };
        // Say so when there's nothing to ping. This used to be a silent `return`, which is why
        // issue #83 could only be diagnosed by reading the source: the play was dropped with no
        // trace anywhere. Anything above `debug` is noise on a working install, but the line
        // exists now.
        let Some(ping) = ping else {
            tracing::info!(
                "no watch-history ping for this play (no client returned a tracking URL)"
            );
            return false;
        };
        // Ping as the client that was issued the URL, not always the metadata one.
        let Some(client) = self.clients.get(&ping.client).cloned() else {
            tracing::warn!(client = %ping.client, "watch-history ping: unknown client");
            return false;
        };
        if let Err(e) = self.it.register_playback(&client, &ping.url, cpn, None).await {
            tracing::warn!(error = %e, "watch-history ping failed");
            return false;
        }
        tracing::debug!(client = %ping.client, "watch-history ping sent");
        if let Some(url) = ping.watchtime_url.filter(|_| live) {
            let mut w = self.watch.lock().unwrap();
            // Still this play: the ping can take long enough for the next one to have started.
            if w.cpn == cpn {
                w.arm(Target { url, client: ping.client }, std::time::Instant::now());
            }
        }
        true
    }

    /// Send a watch-time report (#764), best-effort, as the client the URL was issued to.
    pub(super) fn send_watchtime(&self, due: Option<crate::watchtime::Due>) {
        let Some(due) = due else { return };
        let Some(client) = self.clients.get(&due.target.client).cloned() else { return };
        let it = self.it.clone();
        tauri::async_runtime::spawn(async move {
            let r = &due.report;
            match it.report_watchtime(&client, &due.target.url, &due.cpn, r).await {
                Ok(()) => tracing::debug!(
                    stretches = ?r.stretches,
                    playing = r.next_in.is_some(),
                    last = r.last,
                    "watch time reported"
                ),
                Err(e) => tracing::debug!(error = %e, "watch-time report failed"),
            }
        });
    }

    /// Latest mpv-reported track duration (secs), feeding the history-ping threshold + OS scrubber.
    pub async fn on_duration(&self, secs: f64) {
        if secs.is_finite() && secs > 0.0 {
            self.queue.lock().await.duration = secs;
            let speed = self.player.speed();
            if let Some(m) = &self.media {
                m.set_duration(secs, speed);
            }
            if let Some(d) = &self.discord {
                d.set_duration(secs, speed);
            }
            self.lastfm.set_duration(secs);
        }
    }

    /// Watch-history ping enabled? Default on; only an explicit `"false"` disables it.
    pub(super) fn history_enabled(&self) -> bool {
        self.db.get_setting("enable_history").map(|v| v != "false").unwrap_or(true)
    }

    /// Repeat-one started the track over (#518): a new play, so the local play count, the
    /// watch-history ping and the scrobble each fire again. mpv's `loop-file` sends no end-file,
    /// so nothing else resets them, and the whole loop used to count once. The duration is kept:
    /// it is the same file, and mpv won't report it again.
    pub async fn on_looped(&self) {
        let duration = {
            let mut q = self.queue.lock().await;
            self.new_play(&mut q);
            q.duration
        };
        if let Some(item) = self.current_item().await {
            self.lastfm.set_track(&item);
            self.lastfm.set_duration(duration);
        }
    }

    /// Credit the time since the last position tick to the play being heard (#396). mpv ticks
    /// several times a second while audio plays, so any other move is not listening: a jump back
    /// (a seek, the next file starting), a jump forward of seconds (a seek), or a tick while paused
    /// (a seek while paused). Written to the play's row every 30 s heard, so a crash loses at most
    /// that; pause and exit write it at once (`flush_position`).
    pub(super) fn hear(&self, pos: f64) {
        let mut l = self.listen.lock().unwrap();
        if let Some(last) = l.last_pos {
            let step = pos - last;
            // The lyric editor and /review loop lines over and over: that is work, not listening.
            if step > 0.0
                && step < 2.0
                && self.is_playing.load(Ordering::Relaxed)
                && !self.crossfade_hold.load(Ordering::Relaxed)
            {
                l.heard += step;
            }
        }
        l.last_pos = Some(pos);
        if l.heard - l.saved >= 30.0 {
            self.save_listen(&mut l);
        }
    }

    pub(super) fn save_listen(&self, l: &mut Listen) {
        if let Some(row) = l.row.filter(|_| l.heard > l.saved) {
            self.db.set_listen_secs(row, l.heard as i64);
            l.saved = l.heard;
        }
    }

    /// A fresh play starts (a new track, or Repeat One starting this one over): a new `cpn`, the
    /// history latch and the listen count reset, and the play before it closes its watch time.
    pub(super) fn new_play(&self, q: &mut QueueState) {
        q.cpn = innertube::generate_cpn();
        self.history_pinged.store(false, Ordering::Relaxed);
        self.end_listen();
        let now = std::time::Instant::now();
        let old =
            std::mem::replace(&mut *self.watch.lock().unwrap(), Watch::new(q.cpn.clone(), now));
        self.send_watchtime(old.close(now, self.player.volume()));
    }

    /// A new track starts: settle the play before it and count this one from zero.
    pub(super) fn end_listen(&self) {
        let mut l = self.listen.lock().unwrap();
        self.save_listen(&mut l);
        *l = Listen::default();
    }

    /// Clear the streaming caches (settings "Clear cache"): the SQLite URL cache, lyrics of songs not
    /// kept, page covers, + mpv's on-disk audio bytes. Best-effort on the files — the current
    /// track may re-buffer. context/14. Never touches `downloads` or the long-term audio cache:
    /// those play offline, and the latter has its own button (`clear_audio_long_cache`).
    pub fn clear_caches(&self) {
        self.db.clear_stream_cache();
        crate::thumbcache::clear(&self.db);
        // The stored PoToken is a cache too, and "clear caches" is where someone goes when
        // playback has started behaving oddly. Dropping it costs one BotGuard bootstrap.
        self.db.delete_setting("potoken_session");
        if let Ok(entries) = std::fs::read_dir(&self.cache_dir) {
            for e in entries.flatten() {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

/// How far into a track a play counts (context/01 §registerPlayback): halfway, capped at 30s.
/// `duration` is mpv's, which is 0.0 until it reports one, so an unknown length means the full 30s.
pub(super) fn history_threshold(duration: f64) -> f64 {
    if duration > 1.0 {
        (duration / 2.0).min(30.0)
    } else {
        30.0
    }
}
