//! Moving from one track to the next: ends, failures, stalls, the lookahead.

use super::*;

impl AppState {
    /// Advance the queue after a track ended (EOF) or died (load error). Don't assume mpv
    /// gaplessly transitioned — ask it: if a lookahead was primed mpv is already playing the
    /// next entry (just sync pointer + UI); if mpv went idle (lookahead absent/failed, or the
    /// track errored on a single-entry playlist) load the next track explicitly, otherwise
    /// playback silently stalls while the UI shows a phantom "now playing".
    pub async fn on_track_ended(self: &std::sync::Arc<Self>) {
        if self.lt.is_guest().await {
            return; // the host drives track changes for guests; don't auto-advance locally
        }
        let (has_next, primed) = {
            let mut q = self.queue.lock().await;
            // The file that ended is the one the queue left: advancing would skip the track being
            // loaded, which `start_current` starts when it is ready. mpv has nothing after the old
            // file (`start_current` cleared it), so it sits idle until then.
            if self.current_loading() {
                tracing::info!("track ended while the next one loads, waiting for it");
                return;
            }
            match next_index(q.items.len(), q.current, q.repeat) {
                Some(next) => {
                    let primed = q.lookahead_loaded == Some(next);
                    q.seek_to(next);
                    (true, primed)
                }
                None => (false, false),
            }
        };
        if !has_next {
            // Try autoplay before declaring the queue dead (the early trigger usually already
            // extended it; this is the fallback when that didn't land in time). Off the pump:
            // spawn, and let the task either continue playback or do the pause bookkeeping —
            // pausing here and un-pausing a second later would flicker every consumer (UI,
            // MPRIS, Discord).
            let me = self.clone();
            tauri::async_runtime::spawn(async move {
                let gen = me.generation.fetch_add(1, Ordering::SeqCst) + 1;
                if me.extend_queue_radio(gen).await > 0 {
                    {
                        let mut q = me.queue.lock().await;
                        let next = q.current + 1; // the first appended track
                        q.seek_to(next);
                        q.lookahead_loaded = None; // start_current's loadfile replaces mpv's playlist
                    }
                    if me.start_current(gen).await {
                        me.prime_lookahead(gen).await;
                    }
                } else {
                    tracing::info!("queue exhausted");
                    me.emit_own("playback-state", "paused");
                    // mpv goes idle without flipping its pause flag, so no Paused event will fire
                    // — tell the OS widget + Discord ourselves or they show "playing" forever
                    // past the last song.
                    me.media_set_playing(false);
                    // Same for a Listen Together room: running out isn't a pause press, so no
                    // `Paused` event says it either.
                    me.lt_on_play_state(false).await;
                }
            });
            return;
        }
        if !primed || self.player.is_idle() {
            // No gapless handoff happened. `is_idle` alone is not enough: right at EOF mpv can
            // still report not-idle before it settles, and with nothing primed that would send us
            // into the gapless branch below — a phantom "now playing" over a silent player. If we
            // never primed this index, mpv cannot have advanced into it; load explicitly. Bump the
            // generation so any in-flight lookahead resolve discards itself (double-enqueue).
            let gen = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
            tracing::info!("no primed lookahead at track end — loading next explicitly");
            // start_current's loadfile *replaces* mpv's playlist, so whatever was recorded here is
            // gone either way — clear it like every other load path (play_index, on_track_failed,
            // play_tracks) does. Left stale, the re-prime below can no-op as "already primed"
            // against an entry mpv no longer holds, and the next track end finds nothing to
            // advance into.
            self.queue.lock().await.lookahead_loaded = None;
            if self.start_current(gen).await {
                self.prime_lookahead(gen).await;
            }
            return;
        }
        // mpv already advanced into the primed lookahead. Sync pointer + UI, prime the next.
        let gen = self.generation.load(Ordering::SeqCst);
        {
            let mut q = self.queue.lock().await;
            // A skip since mpv advanced: the queue already points at its track.
            if self.current_loading() {
                return;
            }
            // Until mpv's next tick, "Previous" would read the last track's position.
            self.latest_position.store(0f64.to_bits(), Ordering::SeqCst);
            // `af` is global in mpv and the appended entry couldn't carry its own, so the new track
            // is playing at the *previous* one's gain until this lands.
            if let Some(loudness) = q.lookahead_loudness_db.take() {
                q.current_loudness_db = loudness;
                if let Err(e) = self.player.set_gain(self.track_gain(loudness)) {
                    tracing::warn!(error = %e, "applying lookahead loudness gain failed");
                }
            }
            // The primed entry is what's playing now — nothing is primed beyond it. (Also what
            // lets a single-item repeat-all queue re-prime itself instead of "already primed".)
            q.lookahead_loaded = None;
            q.karaoke_cur = q.karaoke_next.take();
            q.karaoke_next = q.karaoke_next2.take();
            q.karaoke_next2 = None;
            q.current_is_karaoke = q.lookahead_is_karaoke;
            self.karaoke_duck(q.current_is_karaoke);
            q.current_karaoke_model = q.lookahead_karaoke_model.take();
            // What was queued next is playing now: move its cache pin with it.
            if let Some(engine) = self.karaoke_engine() {
                engine.promote_next_pin();
            }
            q.lookahead_is_karaoke = false;
            q.lookahead_karaoke_model = None;
            self.karaoke_push_wants(&q);
            q.current_client = q.lookahead_client.take();
            // New track is now playing → fresh history state (mirrors start_current).
            q.playback_ping = q.lookahead_playback_ping.take();
            self.new_play(&mut q);
            q.duration = 0.0;
            q.live = false;
        }
        if let Some(item) = self.current_item().await {
            self.emit_now_playing(&item, "gapless", false);
            // Same as `start_current`: an autoplay-appended track carries no rating of its own.
            self.refresh_from_next(&item.video_id, gen);
        }
        self.emit_queue().await;
        self.persist_queue().await; // index advanced without an explicit load → persist it
                                    // Listen Together host: announce the gapless advance to the room.
        self.lt_broadcast_current_track(0, true).await;
        tracing::info!("advanced to next track (gapless)");
        // Its instrumental may already be playable, made while the last song played.
        let me = self.clone();
        tauri::async_runtime::spawn(async move { me.karaoke_check_current_stream().await });
        // Prime off the pump, not on it. `prime_lookahead` resolves the next stream over the
        // network, and this fn is awaited by the mpv event pump — blocking here stops mpv's events
        // being drained for the length of a round-trip, which delays the new track's `duration`
        // (its progress bar) and, worse, the *next* track-end. The generation guard inside already
        // makes a superseded resolve discard itself, so it's safe to detach.
        let me = self.clone();
        tauri::async_runtime::spawn(async move {
            me.prime_lookahead(gen).await;
            me.extend_queue_radio(gen).await; // autoplay early trigger (no-op unless tail is near)
            me.top_up_suggestions().await; // dynamic shuffle (no-op unless running low)
        });
    }

    /// Which client's URL the playing track was resolved from ("WEB_REMIX", "VISIONOS", ...).
    /// Names the culprit in a playback-error toast, which on Windows is the only diagnostic a
    /// reporter can actually produce.
    pub async fn current_stream_client(&self) -> Option<String> {
        self.queue.lock().await.current_client.clone()
    }

    /// A track died at the player layer (dead/403 URL). If WEB_REMIX served it, record the failure
    /// so the next resolve for this id bypasses WEB_REMIX (context/06 §2). Then retry the SAME
    /// track once — the re-resolve now runs the direct-URL fallback clients, which is what makes
    /// PoToken-enforced/niche videos playable — before giving up and advancing the queue.
    /// Returns true when the track was retried (so the caller can skip the error toast).
    pub async fn on_track_failed(self: &std::sync::Arc<Self>) -> bool {
        let seen = self.generation.load(Ordering::SeqCst);
        // The file that failed is the one the user moved off, not the track the queue points at
        // and `start_current` is still loading: nothing to evict, mark or retry, and no toast.
        if self.current_loading() {
            tracing::info!("track failed while the next one loads, ignored");
            return true;
        }
        let (video_id, client, already_retried) = {
            let q = self.queue.lock().await;
            let vid = q.items.get(q.current).map(|i| i.video_id.clone());
            let retried = vid.is_some() && vid == q.retried;
            (vid, q.current_client.clone(), retried)
        };
        if let (Some(vid), Some(c)) = (video_id, client) {
            // Whatever served it, the URL is dead — evict so the retry can't replay it from cache.
            self.db.evict_stream(&vid);
            if c == MAIN_CLIENT {
                tracing::warn!(video_id = %vid, "WEB_REMIX stream failed on GET — marking + evicting");
                self.orchestrator.mark_web_remix_failed(&vid).await;
            }
            // Retry once, whatever served it. This used to be WEB_REMIX and cache only, on the
            // reasoning that a fallback client had already had its turn. That holds for a URL
            // that was dead on arrival and not for one that dies an hour in: a direct client's
            // URL can go bad mid-track (expiry, a seek's fresh request refused), and skipping
            // straight to the next song is the "long mixes just drop" report. Issue #188.
            // The `retried` marker is cleared on every queue pointer move, so this is once per
            // play of a track, not once ever.
            if !already_retried && self.lt.is_guest().await {
                // A guest's queue is the host's, so `start_current` is the wrong tool: on a failed
                // resolve it skips ahead to a track the room isn't playing. Reload from the room
                // instead. mpv went idle with the dead file, which is what makes the re-sync reload
                // (fresh URL, the cached one was evicted above) at the live position.
                self.queue.lock().await.retried = Some(vid.clone());
                tracing::info!(video_id = %vid, "guest track failed, reloading from the room");
                self.lt.request_sync().await;
                return true;
            }
            if !already_retried {
                self.queue.lock().await.retried = Some(vid.clone());
                tracing::info!(video_id = %vid, "retrying failed track via fallback clients");
                self.reload_current(&vid, seen).await;
                return true;
            }
        }
        self.on_track_ended().await;
        false
    }

    /// Load the playing track again, where it is. The caller evicted its cached URL first, so the
    /// resolve asks YouTube for a fresh one. Not for a Listen Together guest, whose queue is the
    /// host's (see the callers). `seen` is the generation the caller looked at: a skip since then
    /// owns playback, and its load and offset are not this reload's to replace.
    pub(super) async fn reload_current(self: &std::sync::Arc<Self>, vid: &str, seen: u64) {
        let gen = seen + 1;
        if self.generation.compare_exchange(seen, gen, Ordering::SeqCst, Ordering::SeqCst).is_err()
        {
            return;
        }
        {
            let mut q = self.queue.lock().await;
            // start_current's loadfile replaces mpv's playlist
            q.lookahead_loaded = None;
            // Come back where the user was, not at 0. `q.duration` is mpv's own, reset to 0 on
            // every load, so it is also the proof that mpv really was playing *this* file: on a
            // gapless advance `latest_position` still holds the previous track's until the next
            // tick. `start_current` consumes this.
            let pos = self.current_position();
            if q.duration > 0.0 && pos > 1.0 && pos < q.duration {
                *self.pending_seek.lock().unwrap() = Some((vid.to_owned(), pos));
            }
        }
        if self.start_current(gen).await {
            self.prime_lookahead(gen).await;
        }
    }

    /// The playing stream keeps running dry mid-song: it downloads slower than it plays (#956).
    /// Nothing fails, so `on_track_failed` never runs, and the cached URL brings the same slow link
    /// back after a restart. Drop it and play on from a fresh one. If that one starves too, the
    /// second reload skips WEB_REMIX for this song (context/06 §2). Then stop: a link that slow on
    /// every client is the network, and asking YouTube again would only spend the user's IP.
    pub async fn on_starving(self: &std::sync::Arc<Self>, path: &str) {
        let seen = self.generation.load(Ordering::SeqCst);
        // Only a YouTube stream has another link to try: not a local file, a karaoke instrumental
        // still being written, or an RSS podcast's own host. And only the file playing now: a
        // report that arrives after a skip is about the track before. Not once the user paused
        // either, since the reload ends in `play()`.
        if self.current_loading()
            || !(crate::audioproxy::is_stream(path) || crate::orchestrator::is_youtube_stream(path))
            || self.player.path().as_deref() != Some(path)
            || self.player.is_paused()
        {
            return;
        }
        let (vid, client, reloads) = {
            let mut q = self.queue.lock().await;
            let Some(vid) = q.items.get(q.current).map(|i| i.video_id.clone()) else { return };
            // A broadcast's next segment is not late because of its link.
            if q.live {
                return;
            }
            let Some(reloads) = q.starve_reload(&vid) else {
                tracing::info!(video_id = %vid, "stream still running dry, out of fresh links for this play");
                return;
            };
            (vid, q.current_client.clone(), reloads)
        };
        tracing::warn!(video_id = %vid, client = ?client, reloads, "stream keeps running dry, reloading from a fresh link");
        self.db.evict_stream(&vid);
        if reloads > 1 && client.as_deref() == Some(MAIN_CLIENT) {
            self.orchestrator.mark_web_remix_failed(&vid).await;
        }
        if self.lt.is_guest().await {
            // The re-sync reloads only a player with nothing loaded, at the room's position.
            let _ = self.player.stop();
            self.lt.request_sync().await;
            return;
        }
        self.reload_current(&vid, seen).await;
    }

    /// The audio device went away under a loaded file (a PC waking from sleep re-enumerates its
    /// devices, or one was unplugged). mpv ends the file with an error exactly like a dead URL
    /// does, and routing it through `on_track_failed` is what made a sleeping PC wake up playing
    /// music by itself: the retry evicted a perfectly good stream URL, `start_current` ends with an
    /// unconditional `play()` so the user's pause was thrown away, the device was still missing so
    /// the next track failed the same way, and the app walked the queue (scrobbling each track it
    /// touched) until the device came back and one of those `play()` calls stuck. Issue #267.
    ///
    /// Nothing is wrong with the stream, so stay exactly where we are. mpv is idle now, so the
    /// remembered position is what `resume_or_toggle` reloads at when the user presses play.
    pub async fn on_audio_device_lost(&self) {
        let pos = self.current_position();
        // Read the position first: this empties mpv's playlist, which resets `time-pos`.
        //
        // The file died, the *playlist* didn't. mpv runs with no `keep-open` and with
        // `prefetch-playlist`, so it moves straight on to the appended gapless lookahead and
        // tries it too. If the device came back in between (a PipeWire restart, a Bluetooth
        // blip) that track starts playing, unpaused, while the queue still points at this one:
        // the same "woke up playing music by itself" the retry path used to cause.
        let _ = self.player.stop();
        let mut q = self.queue.lock().await;
        q.lookahead_loaded = None;
        if let Some(item) = q.items.get(q.current) {
            if q.duration > 0.0 && pos > 1.0 && pos < q.duration {
                *self.pending_seek.lock().unwrap() = Some((item.video_id.clone(), pos));
            }
        }
    }

    /// The crossfade lookahead's track failed to open. The current track is unaffected, so the queue
    /// and transport stay put; clearing `lookahead_loaded` makes `on_track_ended` load the next
    /// track explicitly, and evicting its URL stops the cache serving it again (for hours) to fail
    /// in front of the user.
    pub async fn on_lookahead_failed(&self) {
        let video_id = {
            let mut q = self.queue.lock().await;
            let idx = q.lookahead_loaded.take();
            idx.and_then(|i| q.items.get(i)).map(|item| item.video_id.clone())
        };
        let Some(video_id) = video_id else { return };
        tracing::warn!(video_id = %video_id, "lookahead stream died, evicting its cached URL");
        self.db.evict_stream(&video_id);
    }

    /// Whether a `start_current` for the current generation is still resolving or loading
    /// ([`Self::loading`]).
    pub(crate) fn current_loading(&self) -> bool {
        loading_current(self.loading.load(Ordering::SeqCst), self.generation.load(Ordering::SeqCst))
    }

    /// Put the track about to be resolved on the windows now: the resolve takes seconds, and until
    /// then the bar and the lyrics would stay on the previous song. With crossfade off the old audio
    /// stops with it; with it on, the old track plays into the fade and the event pump holds its
    /// ticks back ([`Self::current_loading`]). A pending seek is a resume or a retry of the same
    /// song, which starts where it was, so nothing is stopped for it.
    pub(super) async fn announce_loading(&self, item: &SongItem) {
        let seek = self
            .pending_seek
            .lock()
            .unwrap()
            .as_ref()
            .filter(|(id, _)| *id == item.video_id)
            .map(|(_, pos)| *pos);
        let position = seek.unwrap_or(0.0);
        self.latest_position.store(position.to_bits(), Ordering::SeqCst);
        if seek.is_none() && !self.player.wants_manual_fade() {
            let _ = self.player.stop();
        }
        self.emit_queue().await;
        self.emit_own("now-playing", Self::now_playing_json(item, "loading", false));
        self.emit_own("position", serde_json::json!({ "position": position }));
        self.emit_own("duration", serde_json::json!({ "duration": row_secs(item) }));
    }

    /// Resolve + load the current track into mpv (replace). Returns false if resolve failed or the
    /// request was superseded.
    pub(super) async fn start_current(self: &std::sync::Arc<Self>, gen: u64) -> bool {
        if self.generation.load(Ordering::SeqCst) != gen {
            return false; // user moved on
        }
        let pending = LoadInFlight::new(&self.loading, gen);
        // The old track's next is not the new one's. Dropped now rather than at the load, so that
        // if the old track ends during the resolve mpv goes idle instead of starting it, and with
        // crossfade on no fade into it begins (`playlist-clear` keeps the playing file and
        // `drop_preload(false)` leaves a fade already running alone). The load replaces the
        // playlist anyway.
        let _ = self.player.clear_playlist();
        // Resolve the current track, auto-skipping any that no client can play (dead / region-locked
        // videos — context/06 "no client could resolve") instead of stalling the queue on them.
        // Bounded: each failure advances current by one, so the loop terminates at the queue tail.
        let (mut item, data) = loop {
            if self.generation.load(Ordering::SeqCst) != gen {
                return false; // user moved on
            }
            let Some(item) = self.current_item().await else { return false };
            self.announce_loading(&item).await;
            let resolved = self
                .resolve(
                    &item.video_id,
                    item.is_upload,
                    parse_duration_ms(item.duration.as_deref()) / 1000,
                )
                .await;
            // A resolve takes seconds; a skip during it bumps the generation. Re-check before
            // acting on the result: an abandoned failure would otherwise move `current` under the
            // track that's already playing and leave a stale error banner (nothing clears it, the
            // new track's now-playing fired before the banner appeared).
            if self.generation.load(Ordering::SeqCst) != gen {
                return false;
            }
            match resolved {
                Ok(d) => break (item, d),
                // A deleted local file is gone for good, so it leaves the queue outright rather
                // than being skipped over — a row that can only ever fail again is noise. Every
                // other failure is transient in principle (network, region, a cipher self-heal),
                // so those keep their place.
                Err(ResolveError::LocalMissing(_)) => {
                    let exhausted = {
                        let mut q = self.queue.lock().await;
                        let cur = q.current;
                        if cur < q.items.len() {
                            q.remove_row(cur);
                        }
                        q.lookahead_loaded = None;
                        // `current` now points at what followed it. When it was the tail, step
                        // back onto the last surviving track: an index past the end leaves the
                        // transport pointing at nothing, and Play does nothing at all.
                        let exhausted = q.current >= q.items.len();
                        if exhausted {
                            let last = q.items.len().saturating_sub(1);
                            q.seek_to(last);
                        }
                        exhausted
                    };
                    self.emit_queue().await;
                    self.persist_queue().await;
                    self.lt_broadcast_queue().await;
                    self.emit_local_missing(&item.title);
                    if exhausted {
                        return false;
                    }
                }
                Err(e) if e.affects_every_track() => {
                    // Nothing is wrong with this track: the network is down, or YouTube is
                    // refusing every anonymous client right now. Skipping would walk the whole
                    // queue in a couple of seconds, toast once per track and persist the new
                    // position, so stay exactly where we are and say what happened.
                    self.emit_error(&item.video_id, &e.to_string());
                    return false;
                }
                Err(e) => {
                    let mut q = self.queue.lock().await;
                    // Deliberately ignores repeat-all: wrapping the unplayable-skip would spin
                    // forever on a queue where nothing resolves. Skips stop at the tail.
                    if q.current + 1 >= q.items.len() {
                        drop(q);
                        self.emit_error(&item.video_id, &e.to_string()); // nothing left to skip to
                        return false;
                    }
                    let next = q.current + 1;
                    q.seek_to(next);
                    q.lookahead_loaded = None;
                    drop(q);
                    self.emit_skip(&item.title, skip_reason(&e));
                    self.emit_queue().await;
                }
            }
        };
        // Held across the load, as `enqueue_lookahead` holds it for its enqueue and record.
        let load_guard = self.reload_mutex.lock().await;
        if self.generation.load(Ordering::SeqCst) != gen {
            return false; // user moved on
        }
        // Resume a restored position, but only for the exact track it was saved against (any first
        // play consumes it, so jumping elsewhere doesn't inherit it). This is handed to `loadfile`
        // as `start=`, not issued as a seek afterwards: mpv does *not* queue a seek that arrives
        // before the file is loaded. It fails with MPV_ERROR_COMMAND and playback starts at 0, so
        // a restored position and a failed-track retry both lost their offset (issue #188).
        let seek = self
            .pending_seek
            .lock()
            .unwrap()
            .take()
            .filter(|(vid, _)| *vid == item.video_id)
            .map(|(_, pos)| pos);
        let stream_url = mpv_stream_url(&data);
        let dur_secs = parse_duration_ms(item.duration.as_deref()) / 1000;
        let req = karaoke_prepare_request(
            &item.video_id,
            stream_url.clone(),
            &data.stream_url,
            &data.headers,
            dur_secs,
        );
        let play_u = self.play_url(PinSlot::Current, &item.video_id, &stream_url);
        let is_karaoke = play_u != stream_url;
        self.karaoke_duck(is_karaoke);
        // `load` replaces mpv's playlist: nothing is queued next any more. A marker left behind
        // the old track must not outlive the playlist this load wipes, hence the guard (the one
        // `enqueue_lookahead` records under) and `loaded` right after it.
        self.unpin_karaoke(PinSlot::Next);
        if let Some(engine) = self.karaoke_engine() {
            engine.set_playing_stream(None);
        }
        // Every change of track lands here, so this is where one fades in over the track playing
        // (#488). Not a starving track reloaded where it is (`on_starving`): faded in over itself,
        // the song plays twice, a second apart. Matched in place: a `player::Error` held in a
        // binding makes this future !Send.
        let gain = self.track_gain(data.loudness_db);
        let in_place = seek.is_some()
            && self.queue.lock().await.starved.as_ref().is_some_and(|(id, _)| *id == item.video_id);
        // The reload is the same play: a pause pressed while its link resolved stays a pause.
        let resume = !(in_place && self.player.is_paused());
        // `block_in_place`: a cold deck probes its effect chain first, up to 2 s.
        let faded = match tokio::task::block_in_place(|| {
            if in_place {
                self.player.load(&play_u, &data.headers, gain, seek, data.live).map(|()| false)
            } else {
                self.player.load_fading(&play_u, &data.headers, gain, seek, data.live)
            }
        }) {
            Ok(faded) => faded,
            Err(e) => {
                self.emit_error(&item.video_id, &e.to_string());
                return false;
            }
        };
        self.queue.lock().await.loaded(req);
        drop(pending);
        drop(load_guard);
        // Where mpv starts, from now on: its first tick comes after the unpause, and that pause
        // flag's Play (`lt_on_play_state`) reads this. Left at the last track's position, a Continue
        // here told the device link the music was back where this desktop last stopped, and the
        // phone picked it up there later.
        self.latest_position.store(seek.unwrap_or(0.0).to_bits(), Ordering::SeqCst);
        // Listen Together host: announce the track before `play`, whose pause-flag change is the
        // room's Play. Sent after, a skip while paused reaches guests as "play" on the old track
        // first. At the position mpv starts at, so a retry or a restored context isn't sent as 0.
        self.lt_broadcast_current_track((seek.unwrap_or(0.0) * 1000.0) as i64, resume).await;
        // The load can take long: a skip made meanwhile owns the player and the queue now.
        if self.generation.load(Ordering::SeqCst) != gen {
            return false;
        }
        if resume {
            let _ = self.player.play();
        }
        // Items played from cards/radio can arrive without a duration; the player response knows
        // the exact length of the cut we stream. Backfill before emitting — lyrics matching keys
        // on it (a wrong-cut LRCLIB match plays lyrics seconds off the audio).
        backfill_metadata(
            &mut item,
            data.duration.as_deref(),
            data.artists.as_deref(),
            data.is_video,
            data.is_episode,
            data.thumbnail.as_deref(),
        );
        // A broadcast's picture is segment bases too (#424), so there is no 720p file to pair.
        self.attach_video(&item.video_id, item.is_video && !data.live, &play_u);
        {
            let mut q = self.queue.lock().await;
            q.current_client = Some(data.stream_client.clone());
            q.current_loudness_db = data.loudness_db;
            let engine_model = self.karaoke_engine().map(|e| e.model());
            q.current_is_karaoke = is_karaoke;
            q.current_karaoke_model = if is_karaoke { engine_model } else { None };
            self.karaoke_push_wants(&q);
            if !is_karaoke && self.karaoke_active() {
                // Skipped to a track being prepared ahead: its stream may be far enough along.
                let me = self.clone();
                tauri::async_runtime::spawn(async move { me.karaoke_check_current_stream().await });
            }
            // Fresh play → fresh history state (context/01 §registerPlayback). A starving track's
            // reload is the same play: no second listen, history ping or watch-time session.
            q.playback_ping = data.playback_ping.clone();
            if !in_place {
                self.new_play(&mut q);
            }
            // A fade sends the new track's length when it starts, which can be before this, and
            // mpv reports a duration only when it changes: zeroed here, it would stay 0 all song.
            if !faded {
                q.duration = 0.0;
            }
            // Across a restart too: the restored track is announced before anything resolves it,
            // and a broadcast restored as an ordinary track came back with a seek bar (#424).
            if q.live || data.live {
                let id = if data.live { item.video_id.as_str() } else { "" };
                self.db.set_setting("live_video", id);
            }
            q.live = data.live;
            let cur = q.current;
            if let Some(qi) = q.items.get_mut(cur) {
                // Same repair on the queue's own copy: it's what the queue panel renders, what
                // `persist_queue` saves, and what `record_play` writes into On Repeat.
                if qi.video_id == item.video_id {
                    backfill_metadata(
                        qi,
                        data.duration.as_deref(),
                        data.artists.as_deref(),
                        data.is_video,
                        data.is_episode,
                        data.thumbnail.as_deref(),
                    );
                }
            }
        }
        if data.live {
            if let Err(error) = self.reset_tempo(true).await {
                tracing::warn!(%error, "live: tempo stays as it was");
            }
        }
        self.emit_now_playing(&item, &data.stream_client, data.live);
        // The rating just emitted is whatever the row was parsed with, which for a search result
        // or a radio track is nothing at all (issue #93). Ask.
        self.refresh_from_next(&item.video_id, gen);
        // We just told mpv to play, but its `pause` flag was already `false`, so no property event
        // will announce it (see `Player::is_playing`). Say so ourselves — otherwise MPRIS and
        // Discord never learn the track started. After `emit_now_playing`, so the new track is the
        // current one before anything renders it as playing.
        self.media_set_playing(resume);
        self.emit_queue().await;
        self.persist_queue().await;
        // Autoplay early trigger: extend the queue while the tail still plays, so the gapless
        // lookahead can prime into the continuation. The near-tail guard inside makes this a
        // no-op for almost every track start. Detached, never on the caller's path. Dynamic
        // shuffle's top-up rides along, under the same near-zero cost.
        let me = self.clone();
        tauri::async_runtime::spawn(async move {
            me.extend_queue_radio(gen).await;
            me.top_up_suggestions().await;
        });
        true
    }

    /// Resolve the next queue item and append it to mpv for a gapless transition. context/14.
    ///
    /// An upcoming track no client can resolve is skipped *here*, while the current track is
    /// still playing — deferring it to the track boundary pauses playback while the whole client
    /// waterfall fails again on the event pump (and used to wedge until a manual skip).
    /// ponytail: at most 3 removals per prime so a network outage can't eat the whole queue.
    pub(super) async fn prime_lookahead(self: &std::sync::Arc<Self>, gen: u64) {
        // A guest plays whatever the host announces next, and a primed entry would let mpv move on
        // by itself into a track the room may not be playing.
        if self.lt.is_guest().await {
            return;
        }
        for _ in 0..3 {
            let next_idx = {
                let q = self.queue.lock().await;
                // Repeat-one primes nothing: mpv loops the file itself (next_index → None).
                let Some(next) = next_index(q.items.len(), q.current, q.repeat) else { return };
                if q.lookahead_loaded == Some(next) {
                    return; // already primed
                }
                // `enqueue` appends with the deck's options as they are, and a live load left them
                // at the live set (no reconnect). When the broadcast ends the next track comes in
                // through `start_current`, which sets its own.
                if q.live {
                    return;
                }
                next
            };
            let (next_video, next_title, next_upload, next_secs) = {
                let q = self.queue.lock().await;
                match q.items.get(next_idx) {
                    Some(item) => (
                        item.video_id.clone(),
                        item.title.clone(),
                        item.is_upload,
                        parse_duration_ms(item.duration.as_deref()) / 1000,
                    ),
                    None => return,
                }
            };
            match self.resolve(&next_video, next_upload, next_secs).await {
                Ok(d) => {
                    self.enqueue_lookahead(gen, next_idx, &next_video, d).await;
                    return;
                }
                Err(e) => {
                    // A song whose stream server is silent may be the first of an outage, and a
                    // row dropped here is gone, so the song after it is asked first.
                    let outage = match &e {
                        ResolveError::StreamSilent(_) => {
                            !self.streams_answer_after(next_idx, &next_video).await
                        }
                        e => e.affects_every_track(),
                    };
                    if outage {
                        // The next track is fine; we just cannot reach YouTube. Removing it here
                        // would delete a good row from the persisted queue, and the retry loop
                        // would do it again to the row that moved up. Leave the queue alone and
                        // let the next prime try again.
                        tracing::warn!(video_id = %next_video, error = %e, "lookahead resolve failed, leaving the queue alone");
                        return;
                    }
                    tracing::warn!(video_id = %next_video, error = %e, "lookahead resolve failed, dropping from queue");
                    if self.generation.load(Ordering::SeqCst) != gen {
                        return;
                    }
                    // The queue can shift under a resolve — only remove the slot if it still
                    // holds the track that failed. (Also refuses next_idx == current, i.e. the
                    // single-item repeat-all case, via remove_from_queue's own guard.)
                    let same = {
                        let q = self.queue.lock().await;
                        q.items.get(next_idx).map(|i| i.video_id == next_video).unwrap_or(false)
                    };
                    if !same {
                        return;
                    }
                    // Box::pin: remove_from_queue can itself re-prime (async recursion).
                    Box::pin(self.remove_from_queue_local(next_idx)).await;
                    self.emit_skip(&next_title, skip_reason(&e));
                }
            }
        }
    }

    /// `silent_id`, at `idx`, got no answer from its stream hosts. Do they answer for the song that
    /// plays after it? A song that needs none (a local file, a cached URL) is no answer.
    async fn streams_answer_after(&self, idx: usize, silent_id: &str) -> bool {
        let after = {
            let q = self.queue.lock().await;
            next_index(q.items.len(), idx, q.repeat).and_then(|i| q.items.get(i)).cloned()
        };
        let Some(after) = after else { return false };
        let secs = parse_duration_ms(after.duration.as_deref()) / 1000;
        let _ = self.resolve(&after.video_id, after.is_upload, secs).await;
        !self.orchestrator.still_silent(silent_id)
    }

    /// Second half of [`Self::prime_lookahead`]: hand the resolved stream to mpv and record it.
    pub(super) async fn enqueue_lookahead(
        self: &std::sync::Arc<Self>,
        gen: u64,
        next_idx: usize,
        next_video: &str,
        data: PlaybackData,
    ) {
        if self.generation.load(Ordering::SeqCst) != gen {
            return;
        }

        // Headers are global in mpv; the direct-URL clients need none beyond UA, which the
        // current track already set. Just append the URL.
        let stream_url = mpv_stream_url(&data);
        let karaoke_on = self.karaoke_active();
        let dur_secs = {
            let q = self.queue.lock().await;
            q.items
                .get(next_idx)
                .map(|item| parse_duration_ms(item.duration.as_deref()) / 1000)
                .unwrap_or(0)
        };
        let req = karaoke_prepare_request(
            next_video,
            stream_url.clone(),
            &data.stream_url,
            &data.headers,
            dur_secs,
        );

        let next2_info = {
            let q = self.queue.lock().await;
            next_index(q.items.len(), next_idx, q.repeat).and_then(|idx| {
                q.items.get(idx).map(|item| {
                    (
                        idx,
                        item.video_id.clone(),
                        item.is_upload,
                        parse_duration_ms(item.duration.as_deref()) / 1000,
                    )
                })
            })
        };
        let mut req2 = None;
        match (karaoke_on, next2_info) {
            // On karaoke, N+2's audio has to be pre-separated into `req2` before N+1 is enqueued
            // below (it's pinned alongside it so the join stays instrumental), so this resolve is
            // on the critical path here, same as before this track had a non-karaoke warm path too.
            (true, Some((next2_idx, next2_video, next2_upload, next2_secs))) => {
                match self.resolve(&next2_video, next2_upload, next2_secs).await {
                    Ok(d2) => {
                        tracing::debug!(target: "app_lib::state", video_id = %next2_video, "karaoke: next2 resolved");
                        if self.generation.load(Ordering::SeqCst) == gen {
                            let stream_url2 = mpv_stream_url(&d2);
                            let same2 = {
                                let q = self.queue.lock().await;
                                q.items
                                    .get(next2_idx)
                                    .map(|i| i.video_id == next2_video)
                                    .unwrap_or(false)
                            };
                            if same2 {
                                req2 = Some(karaoke_prepare_request(
                                    &next2_video,
                                    stream_url2,
                                    &d2.stream_url,
                                    &d2.headers,
                                    next2_secs,
                                ));
                            }
                        }
                    }
                    Err(e) => {
                        tracing::debug!(target: "app_lib::state", video_id = %next2_video, error = %e, "karaoke: next2 unavailable");
                    }
                }
            }
            // Off karaoke there's nothing to enqueue N+2 *into* — mpv has room for one queued-ahead
            // file — so the only thing worth doing is warming the same `resolve` cache (context/14's
            // db.put_stream, `Self::resolve` above) the track after this one will hit on arrival.
            // That is pure upside with no deadline, so it runs detached rather than in line: N+1
            // gets appended to mpv the moment it's ready below, whatever YouTube takes for N+2.
            (false, Some((_, next2_video, next2_upload, next2_secs))) => {
                let me = self.clone();
                tokio::spawn(async move {
                    if let Err(e) = me.resolve(&next2_video, next2_upload, next2_secs).await {
                        tracing::debug!(video_id = %next2_video, error = %e, "lookahead: next2 warm failed");
                    }
                });
            }
            (_, None) => {}
        }

        // With reverb or pitch on, a crossfade preload probes its filters first, up to 2 s on the
        // calling thread. Done here, so `enqueue` below holds neither our locks nor the player's
        // (which play and pause wait on) for that long.
        let gain = self.track_gain(data.loudness_db);
        tokio::task::block_in_place(|| self.player.prepare_next(gain));

        let _guard = self.reload_mutex.lock().await;
        if self.generation.load(Ordering::SeqCst) != gen {
            return;
        }
        // The track this would go behind is still loading. mpv holds the old one, and an entry
        // appended or preloaded behind it would start or fade in if the old one ends first. Every
        // `start_current` caller primes again once it returns true.
        if self.current_loading() {
            return;
        }
        let mut q = self.queue.lock().await;
        // The queue can change under a resolve (a guest add inserts at current+1) — enqueueing
        // then would gaplessly play the wrong song. Verify the slot still holds the same track.
        if q.items.get(next_idx).map(|i| i.video_id != next_video).unwrap_or(true) {
            tracing::debug!(index = next_idx, "queue changed during lookahead resolve — dropped");
            return;
        }
        // Another prime already claimed this slot while we resolved. Two run concurrently at the
        // autoplay trigger point — `start_current` spawns `extend_queue_radio` (which primes after
        // extending) and its caller primes right after, both on the same generation, so the
        // pre-resolve "already primed" check in `prime_lookahead` can't see the other one. Appending
        // again leaves a *duplicate* entry in mpv's playlist, and since the queue advances one index
        // per end-file, that offsets mpv from `current` for the rest of the session: the dup replays
        // while the UI shows the track after it.
        if q.lookahead_loaded == Some(next_idx) {
            tracing::debug!(
                index = next_idx,
                "lookahead already primed by a concurrent resolve — dropped"
            );
            return;
        }
        // A broadcast is not appended (#424): the player's `load` is what knows a URL is live, and
        // an appended entry inherits the file options and duration handling of the track before
        // it. Left unprimed, it is reached through `start_current` like a first play.
        if data.live {
            tracing::debug!(index = next_idx, "next track is live, not primed");
            self.unpin_karaoke(PinSlot::Next);
            return;
        }
        let url = self.play_url(PinSlot::Next, next_video, &stream_url);
        // A recording's HLS audio (#802) neither, unless crossfade preloads it
        // (`Player::can_enqueue`). Asked of what will play: a ready instrumental is a file.
        if !self.player.can_enqueue(&url) {
            tracing::debug!(index = next_idx, "next track is a playlist, not primed");
            self.unpin_karaoke(PinSlot::Next);
            return;
        }
        let is_karaoke = url != stream_url;
        if self.player.current_path().as_deref() == Some(&url) {
            return;
        }
        self.player.set_next_gain(self.track_gain(data.loudness_db));
        if let Err(e) = self.player.enqueue(&url) {
            tracing::warn!(error = %e, "enqueue lookahead failed");
            return;
        }
        q.lookahead_loaded = Some(next_idx);
        q.lookahead_client = Some(data.stream_client.clone());
        q.lookahead_loudness_db = Some(data.loudness_db);
        q.lookahead_playback_ping = data.playback_ping.clone();
        q.karaoke_next = Some(req);
        q.karaoke_next2 = req2;
        let engine_model = self.karaoke_engine().map(|e| e.model());
        q.lookahead_is_karaoke = is_karaoke;
        q.lookahead_karaoke_model = if is_karaoke { engine_model } else { None };
        self.karaoke_push_wants(&q);
        // Same backfill as start_current: a gapless advance emits this item straight from the
        // queue, so the repair has to land before it becomes the current track.
        if let Some(qi) = q.items.get_mut(next_idx) {
            backfill_metadata(
                qi,
                data.duration.as_deref(),
                data.artists.as_deref(),
                data.is_video,
                data.is_episode,
                data.thumbnail.as_deref(),
            );
            // Resolved now, minutes early, so the picture is there the moment the track starts.
            self.attach_video(&qi.video_id, qi.is_video, &url);
        }
        tracing::debug!(index = next_idx, "gapless lookahead primed");
    }
}

/// What the skip toast blames. "unavailable" is right for a video YouTube would not serve, and
/// wrong for an upload: the file is still there, the session is what failed. Issue #71.
///
/// `Unreachable` and `SignInRequired` no longer reach here: `ResolveError::affects_every_track`
/// stops both call sites before they skip anything, because neither says anything about the track.
pub(super) fn skip_reason(e: &ResolveError) -> &'static str {
    match e {
        ResolveError::UploadUnavailable(_) | ResolveError::SignInRequired(_) => "sign-in needed",
        ResolveError::StreamSilent(_) => "its server did not answer",
        _ => "unavailable",
    }
}

impl<'a> LoadInFlight<'a> {
    pub(super) fn new(slot: &'a AtomicU64, gen: u64) -> Self {
        slot.fetch_max(gen, Ordering::SeqCst);
        Self { slot, gen }
    }
}

impl Drop for LoadInFlight<'_> {
    fn drop(&mut self) {
        // A newer load owns the slot now: leave it.
        let _ = self.slot.compare_exchange(self.gen, 0, Ordering::SeqCst, Ordering::SeqCst);
    }
}

/// Whether a `start_current` for the queue as it is now is still in flight.
pub(super) fn loading_current(loading: u64, generation: u64) -> bool {
    loading != 0 && loading == generation
}
