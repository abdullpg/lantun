//! Listen Together: applying the host's state and sending ours.

use super::*;

impl AppState {
    // --- Listen Together (context/19) --------------------------------------------------------

    /// Apply one sync command from the connection (the bridge task drives this). Guest playback +
    /// host seeding. See `crate::listentogether`.
    pub async fn apply_sync(self: &std::sync::Arc<Self>, cmd: SyncCommand) {
        // Membership has already changed. Finish any earlier effect request, restore the shared
        // clock, then seed/apply playback. Later non-1x commands recheck membership under the lock.
        if let Err(error) = self.reset_tempo(false).await {
            let _ = self.player.pause();
            self.emit_error("", &format!("Could not restore shared playback tempo: {error}"));
            return;
        }
        match cmd {
            SyncCommand::HostSeed => {
                self.apply_crossfade().await;
                self.lt_host_seed().await
            }
            // Role already flipped; nothing to undo. Not always a *leave*: a promotion to host
            // sends one too, which is why `apply_crossfade` re-reads the role instead of
            // assuming this means the room is over.
            SyncCommand::Release => {
                let left = !self.lt.in_room().await;
                {
                    let mut q = self.queue.lock().await;
                    q.room_shuffle = false;
                    // A promoted guest keeps the room's repeat, which it plays on with.
                    if let Some(own) = q.own_repeat.take().filter(|_| left) {
                        q.repeat = own;
                        let _ = self.player.set_loop_file(own == RepeatMode::One);
                    }
                }
                self.emit_queue().await;
                // Guests never prime, so whoever stops being one (promoted, or out of the room)
                // has no gapless next track, and a new host's first track change would otherwise
                // be a reload with a gap. A crossfade flip already primes; priming again here
                // would run two at once (`resolve` has no in flight dedupe).
                if !self.apply_crossfade().await {
                    self.prime_lookahead(self.generation.load(Ordering::SeqCst)).await;
                }
                // A new host's shuffle and repeat, which the guests still show as the last one's.
                if self.lt.is_host().await {
                    self.lt_broadcast_queue().await;
                }
            }
            SyncCommand::ApplyState(state) => {
                self.apply_crossfade().await;
                self.lt_apply_state(state).await
            }
            SyncCommand::ChangeTrack { track: Some(track), position_ms, playing, queue } => {
                self.lt_apply_change_track(track, position_ms, playing, queue).await
            }
            // The host moved to something we can't play (a local file). Carrying on with the last
            // song would put us out of step with the room, so wait for the next one.
            SyncCommand::ChangeTrack { track: None, queue, .. } => {
                let _ = self.player.pause();
                self.lt_mirror_queue(queue).await;
            }
            SyncCommand::Play { position_ms } => self.lt_apply_play(position_ms).await,
            SyncCommand::Pause { position_ms } => self.lt_apply_pause(position_ms).await,
            SyncCommand::Seek { position_ms } => {
                let target = position_ms as f64 / 1000.0;
                // Already there when this guest's own seek started it (`user_seek`).
                if (self.current_position() - target).abs() > 0.35 {
                    let _ = self.player.seek(target);
                }
            }
            SyncCommand::SyncQueue { queue } => self.lt_mirror_queue(queue).await,
            SyncCommand::Modes { shuffle, repeat } => self.lt_apply_modes(shuffle, &repeat).await,
            SyncCommand::GuestAdd { track } => self.lt_enqueue_track(track).await,
            SyncCommand::GuestControl(action) => self.lt_guest_control(action).await,
        }
    }

    /// Guest: apply a full room-state snapshot (join / reconnect / re-sync). If the current track is
    /// already loaded, just correct the position + play state (no reload blip); otherwise load it.
    pub(super) async fn lt_apply_state(&self, state: listen_protocol::RoomState) {
        self.lt_apply_modes(state.shuffle, &state.repeat).await;
        let Some(track) = state.current_track else {
            // The host isn't playing anything yet. Whatever the guest had on would otherwise keep
            // going, with every transport control locked while they're in the room.
            let _ = self.player.pause();
            return;
        };
        let already_loaded = {
            let q = self.queue.lock().await;
            q.items.get(q.current).map(|i| i.video_id == track.id).unwrap_or(false)
        };
        if already_loaded && !self.player.is_idle() {
            let target = state.position_ms as f64 / 1000.0;
            if state.is_playing {
                // Only correct meaningful drift — avoid a re-buffer glitch when we're already synced
                // (e.g. the post-join auto re-sync after the initial compensation nailed it).
                if (self.current_position() - target).abs() > 0.35 {
                    let _ = self.player.seek(target);
                }
                let _ = self.player.play();
            } else {
                if target > 0.5 {
                    let _ = self.player.seek(target);
                }
                let _ = self.player.pause();
            }
            // A re-sync/reconnect snapshot also carries the queue — mirror it so guest adds that
            // happened while we were away aren't missing until the next track change.
            self.lt_mirror_queue(state.queue).await;
        } else {
            self.lt_apply_change_track(track, state.position_ms, state.is_playing, state.queue)
                .await;
        }
    }

    /// Guest: load a host-chosen track, seek to its live position, set play/pause, mirror the queue.
    pub(super) async fn lt_apply_change_track(
        &self,
        track: Track,
        position_ms: i64,
        playing: bool,
        upcoming: Vec<Track>,
    ) {
        // Timestamp entry: resolving + loading the stream takes ~1–2s, during which the host keeps
        // playing. We add that elapsed wall-time to the seek target so the guest lands on the host's
        // *live* position, not the stale one captured at join. context/19 §6.5.
        let t0 = std::time::Instant::now();
        // Bump the generation so any in-flight local resolve discards itself.
        let gen = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        {
            let mut q = self.queue.lock().await;
            let mut items = vec![track_to_song(&track)];
            items.extend(upcoming.iter().map(track_to_song));
            q.items = items;
            q.epoch += 1;
            q.current = 0;
            // Previous doesn't reach back past the session into a queue from before joining.
            q.prev_context = None;
            q.lookahead_loaded = None;
            q.shuffle_orig = None; // host rebuilt the queue — local shuffle snapshot is stale
            q.dynamic = false;
            q.radio_seed = None; // guests never autoplay — the host drives
            q.source_name = None; // the host's context isn't known — header falls back
            q.source_id = None;
            // Once per play, like `seek_to`: a new track gets its own retry, the reload that is
            // the retry (same track) doesn't get another.
            if q.retried.as_deref() != Some(track.id.as_str()) {
                q.retried = None;
            }
            if q.starved.as_ref().is_some_and(|(id, _)| *id != track.id) {
                q.starved = None;
            }
        }
        // A Listen Together track is the host's; `Track` carries no upload flag and a guest could
        // not stream someone else's upload anyway.
        let data = match self.resolve(&track.id, false, track.duration_ms / 1000).await {
            Ok(d) => d,
            Err(e) => {
                self.emit_error(&track.id, &e.to_string());
                return;
            }
        };
        if self.generation.load(Ordering::SeqCst) != gen {
            return; // superseded by a newer sync
        }
        // The load lands on the live position directly (`start=`), so there is no blip of audio at
        // 0 and no lost post-load seek (see `Player::load`).
        let target_ms =
            if playing { position_ms + t0.elapsed().as_millis() as i64 } else { position_ms };
        let pos = target_ms as f64 / 1000.0;
        let stream_url = mpv_stream_url(&data);
        if let Err(e) = tokio::task::block_in_place(|| {
            let gain = self.track_gain(data.loudness_db);
            let start = (pos > 0.5).then_some(pos);
            self.player.load(&stream_url, &data.headers, gain, start, data.live)
        }) {
            self.emit_error(&track.id, &e.to_string());
            return;
        }
        let _ = if playing { self.player.play() } else { self.player.pause() };
        {
            let mut q = self.queue.lock().await;
            q.current_loudness_db = data.loudness_db;
            // What `on_track_failed` reads to evict and retry, and what the error toast names.
            q.current_client = Some(data.stream_client.clone());
            // Fresh play → fresh history state, as in `start_current`. Without it a guest's latch
            // stayed set after the first host track, so later ones were never counted and the
            // first one's `listens` row soaked up the whole session (#396), and the watch-history
            // ping went out with the last local track's ping. After the load, not before: the old
            // track plays on through the resolve and that time is still its own.
            q.playback_ping = data.playback_ping.clone();
            self.new_play(&mut q);
            q.duration = 0.0;
            q.live = data.live;
            // The wire row carries neither flag, so this guest's own `/player` reply sets them, as
            // `start_current` does: the music video and the podcast controls (#500).
            let cur = q.current;
            if let Some(qi) = q.items.get_mut(cur).filter(|qi| qi.video_id == track.id) {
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
        if let Some(item) = self.current_item().await {
            self.emit_now_playing(&item, "listen-together", data.live);
            // `&self` here, and the attach outlives it: the managed Arc is the same state.
            let st = tauri::Manager::state::<Arc<AppState>>(&self.app).inner().clone();
            st.attach_video(&item.video_id, item.is_video, &stream_url);
        }
        if !playing {
            self.emit_own("playback-state", "paused");
        }
        self.emit_queue().await;
        // The elapsed-compensation above still can't see mpv's own decode/buffer startup. Fire one
        // delayed re-sync so the guest snaps to the host's live position once audio is actually
        // flowing. Re-sync is seek-only for the loaded track, so there's no reload blip.
        if playing {
            let lt = self.lt.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(1200)).await;
                lt.request_sync().await;
            });
        }
        // A guest may still be the device link's player: what it plays is published there (the
        // Listen Together half of this no-ops for a guest).
        self.lt_broadcast_current_track(target_ms, playing).await;
        // Resolve the host's next track now, into the URL cache, so its ChangeTrack only has to
        // load it. A guest never primes (the host decides what is next), so without this every
        // track change waited on a full resolve, a gap of a second or more the host doesn't have.
        if let Some(next) = upcoming.first() {
            let st = tauri::Manager::state::<Arc<AppState>>(&self.app).inner().clone();
            let (id, secs) = (next.id.clone(), next.duration_ms / 1000);
            tauri::async_runtime::spawn(async move {
                if st.generation.load(Ordering::SeqCst) == gen {
                    let _ = st.resolve(&id, false, secs).await;
                }
            });
        }
    }

    /// Guest: apply a play, correcting position if it drifted past tolerance.
    ///
    /// No latency offset. The server stamps `server_time_ms` for one, but subtracting it from this
    /// machine's clock measures the clock difference between the two machines as much as the
    /// transit, and a guest whose clock ran a few seconds fast landed that far ahead. The transit
    /// itself is tens of ms, far inside the 2s tolerance.
    pub(super) async fn lt_apply_play(&self, position_ms: i64) {
        let cur_ms = (self.current_position() * 1000.0) as i64;
        if (cur_ms - position_ms).abs() > 2000 {
            let _ = self.player.seek(position_ms as f64 / 1000.0);
        }
        let _ = self.player.play();
    }

    /// Guest: apply a pause, correcting position if it drifted past tolerance.
    pub(super) async fn lt_apply_pause(&self, position_ms: i64) {
        let cur_ms = (self.current_position() * 1000.0) as i64;
        if (cur_ms - position_ms).abs() > 2000 {
            let _ = self.player.seek(position_ms as f64 / 1000.0);
        }
        let _ = self.player.pause();
    }

    /// Broadcast the current track + upcoming queue as a ChangeTrack: to the device link (through
    /// its send rule) and, when hosting, to the Listen Together room.
    pub(super) async fn lt_broadcast_current_track(&self, position_ms: i64, playing: bool) {
        let lt_host = self.lt.is_host().await;
        if !lt_host && !self.link.linked() {
            return;
        }
        let Some(mut p) = self.current_change_track(position_ms, playing).await else { return };
        if self.link.publish(p.clone()) == Publish::Sent {
            self.link_publish_volume();
            self.link_publish_status().await;
        }
        if lt_host {
            self.lt_stamp_modes(&mut p).await;
            self.lt.broadcast_playback(p).await;
        }
    }

    /// The current track and up to 50 upcoming ones as a ChangeTrack.
    pub(super) async fn current_change_track(
        &self,
        position_ms: i64,
        playing: bool,
    ) -> Option<Playback> {
        let q = self.queue.lock().await;
        let cur = q.items.get(q.current)?;
        let mut p = Playback::at(PlaybackKind::ChangeTrack, position_ms);
        let mut track = song_to_track(cur);
        // A row from a card or autoplay can lack a length that mpv already knows.
        if track.duration_ms == 0 && q.duration > 0.0 {
            track.duration_ms = (q.duration * 1000.0) as i64;
        }
        p.track = Some(track);
        p.queue = Some(q.items.iter().skip(q.current + 1).take(50).map(song_to_track).collect());
        p.playing = playing;
        Some(p)
    }

    /// Host: seed a freshly-created room with whatever we're currently playing.
    pub(super) async fn lt_host_seed(&self) {
        let position_ms = (self.current_position() * 1000.0) as i64;
        // `is_idle` only says whether a file is loaded — it's still false while paused, so seeding
        // from it would tell guests to play a song the host has paused.
        let playing = self.is_playing.load(Ordering::Relaxed);
        self.lt_broadcast_current_track(position_ms, playing).await;
    }

    /// Broadcast play/pause with the live position. Called on a pause press (the pump's `Paused`
    /// arm) and when the queue runs out, never on a track change. Goes to the device link, and to
    /// the Listen Together room when hosting.
    pub async fn lt_on_play_state(&self, playing: bool) {
        let lt_host = self.lt.is_host().await;
        if !lt_host && !self.link.linked() {
            return;
        }
        let pos_ms = (self.current_position() * 1000.0) as i64;
        let p = if playing {
            let mut p = Playback::at(PlaybackKind::Play, pos_ms);
            p.playing = true;
            p
        } else {
            Playback::at(PlaybackKind::Pause, pos_ms)
        };
        self.link_publish(p.clone()).await;
        if lt_host {
            self.lt.broadcast_playback(p).await;
        }
    }

    /// Host: add a session track to the real queue at the session boundary. Thin wrapper over
    /// `insert_queued` (the `Track` wire shape drops the nav ids solo adds keep).
    pub async fn lt_enqueue_track(self: &std::sync::Arc<Self>, track: Track) {
        self.insert_queued(vec![track_to_song(&track)], true, None).await;
    }

    /// Broadcast the upcoming queue (everything after current) to the device link and, when
    /// hosting, to the Listen Together room.
    pub(super) async fn lt_broadcast_queue(&self) {
        let lt_host = self.lt.is_host().await;
        if !lt_host && !self.link.linked() {
            return;
        }
        let queue: Vec<Track> = {
            let q = self.queue.lock().await;
            q.items.iter().skip(q.current + 1).take(50).map(song_to_track).collect()
        };
        let mut p = Playback::new(PlaybackKind::SyncQueue);
        p.queue = Some(queue);
        self.link.publish(p.clone());
        if lt_host {
            self.lt_stamp_modes(&mut p).await;
            self.lt.broadcast_playback(p).await;
        }
    }

    /// Host: put our shuffle and repeat on a room broadcast, for the guests' buttons (#603). Not
    /// on the device link's copy: its status carries them already.
    pub(super) async fn lt_stamp_modes(&self, p: &mut Playback) {
        let q = self.queue.lock().await;
        p.shuffle = Some(q.shuffle_orig.is_some());
        p.repeat = serde_json::to_value(q.repeat).ok().and_then(|v| v.as_str().map(str::to_string));
    }

    /// Host: run a guest's control (#603) the way the host's own click runs, so the broadcast that
    /// follows is the usual one and the host stays the room's only clock.
    pub(super) async fn lt_guest_control(self: &std::sync::Arc<Self>, action: RemoteAction) {
        let row = |index, id: Option<String>| async move {
            let q = self.queue.lock().await;
            guest_row(&q.items, q.current, index, id.as_deref())
        };
        match action {
            RemoteAction::PlayIndex { index, id } => {
                if let Some(i) = row(index, Some(id)).await {
                    self.play_index(i).await;
                }
            }
            RemoteAction::Remove { index, id } => {
                if let Some(i) = row(index, Some(id)).await {
                    self.remove_from_queue_local(i).await;
                }
            }
            RemoteAction::Move { from, to } => {
                if let (Some(from), Some(to)) = (row(from, None).await, row(to, None).await) {
                    self.move_in_queue(from, to).await;
                }
            }
            other => self.apply_link(LinkCommand::Remote(other)).await,
        }
    }

    /// Guest: a row of this queue as the host counts it ([`guest_row`]), with its track. None for
    /// a row before the playing one.
    pub(super) async fn lt_wire_row(&self, index: usize) -> Option<(usize, String)> {
        let q = self.queue.lock().await;
        Some((index.checked_sub(q.current)?, q.items.get(index)?.video_id.clone()))
    }

    /// Guest: show the host's shuffle and repeat (#603). Repeat one loops here too, as it does on
    /// the host: the host's loop sends the room nothing, so this player would stop at the end.
    pub(super) async fn lt_apply_modes(&self, shuffle: bool, repeat: &str) {
        {
            let mut q = self.queue.lock().await;
            q.room_shuffle = shuffle;
            if q.own_repeat.is_none() {
                q.own_repeat = Some(q.repeat);
            }
            q.repeat = serde_json::from_value(serde_json::Value::String(repeat.into()))
                .unwrap_or(RepeatMode::Off);
            let _ = self.player.set_loop_file(q.repeat == RepeatMode::One);
        }
        self.emit_queue().await;
    }

    /// Guest: mirror the host's upcoming queue into the local one (everything after current), so
    /// the up-next panel reflects adds/removes the moment they happen.
    pub(super) async fn lt_mirror_queue(&self, upcoming: Vec<Track>) {
        {
            let mut q = self.queue.lock().await;
            let keep = q.current + 1;
            q.items.truncate(keep);
            q.items.extend(upcoming.iter().map(track_to_song));
            // The host's queue now: no suggestions of our own go into it (`top_up_suggestions`).
            q.dynamic = false;
        }
        self.emit_queue().await;
    }
}
