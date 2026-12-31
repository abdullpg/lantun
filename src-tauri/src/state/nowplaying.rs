//! What the UI, the OS media controls and Discord are told is playing.

use super::*;

impl AppState {
    pub(super) async fn current_item(&self) -> Option<SongItem> {
        let q = self.queue.lock().await;
        q.items.get(q.current).cloned()
    }

    /// Write a rating onto every copy of the track in the queue, the pre-shuffle order included:
    /// `remove_row` finds a row's copy there by equality, so a copy left stale would come back when
    /// shuffle turns off. Answers whether a live row changed.
    pub(crate) async fn set_queue_rating(&self, video_id: &str, rating: innertube::Rating) -> bool {
        let mut q = self.queue.lock().await;
        let q = &mut *q;
        let mut changed = false;
        for item in q.items.iter_mut().filter(|i| i.video_id == video_id) {
            changed |= item.rating != Some(rating);
            item.rating = Some(rating);
        }
        for item in q.shuffle_orig.iter_mut().flatten().filter(|i| i.video_id == video_id) {
            item.rating = Some(rating);
        }
        changed
    }

    /// The track the windows show: another device's while they follow it, else the queue's.
    pub(crate) async fn shown_item(&self) -> Option<SongItem> {
        match self.link.remote_view().filter(|_| self.showing_remote()) {
            Some(v) => Some(track_to_song(&v.track)),
            None => self.current_item().await,
        }
    }

    /// [`loudness_gain`] for one track, honouring the `normalize_volume` setting. Off means mpv
    /// gets no `af` at all, so the master plays exactly as mastered: no attenuation, no boost and
    /// no limiter (#298). Every load path routes through here, so the switch cannot half-apply.
    pub(crate) fn track_gain(&self, loudness_db: Option<f64>) -> Option<f64> {
        (self.db.get_setting("normalize_volume").as_deref() != Some("false"))
            .then(|| loudness_gain(loudness_db))
            .flatten()
    }

    /// Retune what is already playing after the `normalize_volume` switch moved. The point of the
    /// setting is hearing the same track both ways, so it cannot wait for the next track change.
    pub(crate) async fn reapply_gain(&self) {
        let loudness = self.queue.lock().await.current_loudness_db;
        if let Err(e) = self.player.set_gain(self.track_gain(loudness)) {
            tracing::warn!(error = %e, "reapplying loudness gain failed");
        }
    }

    // --- events (context/11 UI contract) ----------------------------------------------------

    /// Everything the `now-playing` event carries. Shared with [`Self::playback_snapshot`] so a
    /// window that asks for the current track can't be told a different shape than one that
    /// listened for it.
    pub(super) fn now_playing_json(
        item: &SongItem,
        stream_client: &str,
        live: bool,
    ) -> serde_json::Value {
        serde_json::json!({
            "videoId": item.video_id,
            "title": item.title,
            "artists": item.artists,
            "artistId": item.artist_id,
            // Per-artist links, so a collab in the player bar navigates like it does in a row.
            "artistRuns": item.artist_runs,
            "thumbnail": item.thumbnail,
            "duration": item.duration,
            // The lyrics fetch needs it on a gapless advance, where the queue event that would
            // carry it lands after this one.
            "album": item.album,
            "streamClient": stream_client,
            "rating": item.rating,
            // YouTube's own `musicVideoType` says this track is a video upload, not the generated
            // audio track, which is what the player view's music-video mode gates on (plan 031).
            "isVideo": item.is_video,
            // Podcast controls in the transport (#500).
            "isEpisode": item.is_episode,
            // A broadcast on air: no length, nothing to seek, a Live badge for the bar (#424).
            "live": live,
        })
    }

    /// What a window that opened mid-playback missed. Events are fire-and-forget, so the mini
    /// player (a second webview, created long after the track started) and the main window on a
    /// cold start both have to ask once instead of guessing.
    pub async fn playback_snapshot(&self) -> serde_json::Value {
        let (speed, semitones, reverb) = self.player.playback_params();
        if let Some(v) = self.link.remote_view().filter(|_| self.showing_remote()) {
            return serde_json::json!({
                "now": Self::now_playing_json(&track_to_song(&v.track), "remote", false),
                "paused": !v.playing,
                "position": v.position_ms as f64 / 1000.0,
                "duration": remote_duration_ms(&v) as f64 / 1000.0,
                "volume": saved_volume(&self.db),
                "speed": speed,
                "semitones": semitones,
                "reverb": reverb,
                "live": false,
            });
        }
        let (duration, item, live) = {
            let q = self.queue.lock().await;
            (q.duration, q.items.get(q.current).cloned(), q.live)
        };
        serde_json::json!({
            "now": item.as_ref().map(|i| Self::now_playing_json(i, "current", live)),
            "paused": !self.is_playing.load(Ordering::Relaxed),
            "position": self.current_position(),
            // 0 until mpv loads the file, which a restored track waits for until play (#502).
            "duration": if duration > 0.0 { duration } else { item.as_ref().map_or(0.0, row_secs) },
            "volume": saved_volume(&self.db),
            "speed": speed,
            "semitones": semitones,
            "reverb": reverb,
        })
    }

    /// Ask YouTube what the current track's rating actually is, and tell every window if it
    /// differs from the snapshot they were just handed. Issue #93.
    ///
    /// A `SongItem`'s `rating` is only ever a snapshot of the response that produced the row, and
    /// most rows state nothing at all: search rows carry no `likeStatus` (0 of 29) and `/next`
    /// panel rows carry none either (0 of 50), both live-checked 2026-08-24, so a liked song
    /// played from search or reached by autoplay renders exactly like an unrated one. A restored
    /// queue's rating is worse than absent: it is however old the database is, so a like made on
    /// the phone since never shows up. The authority is a bare `next(videoId)`'s
    /// `playerOverlays…likeButtonRenderer` (~4 KB gzipped), which is what YouTube Music's own
    /// player bar draws from.
    ///
    /// Detached and doubly guarded: nothing waits on it, a skip during the round trip discards the
    /// answer (`generation`), and so does a rating the user set meanwhile (`rate_epoch`).
    ///
    /// The same reply carries the track's Song/Video twin on accounts YouTube pairs them for, so
    /// it fills that in too, at no extra request (#520). A queue played from a playlist also asks
    /// the playlist, which can pair the track differently ([`Self::refresh_playlist_twins`]).
    pub(super) fn refresh_from_next(self: &std::sync::Arc<Self>, video_id: &str, gen: u64) {
        // Signed out there is no rating to be wrong about and no twin to learn (signed-out `/next`
        // never wraps a row), and a local file is not a videoId YouTube has ever heard of.
        if !self.it.is_logged_in() || crate::local::is_local_song(video_id) {
            return;
        }
        self.refresh_playlist_twins(video_id);
        let me = self.clone();
        let video_id = video_id.to_owned();
        tauri::async_runtime::spawn(async move {
            let Some(client) = me.clients.get(innertube::METADATA_CLIENT) else { return };
            let epoch = me.rate_epoch.load(Ordering::SeqCst);
            // No playlist id: the bare form is ~25x smaller than the radio one (4 KB vs 100 KB
            // gzipped), and it is the request the web client sends for the track itself.
            let next = match me.it.next(client, Some(&video_id), None).await {
                Ok(next) => next,
                Err(e) => {
                    tracing::debug!(error = %e, "next refresh failed; keeping the snapshot");
                    return;
                }
            };
            // The track's other version, on accounts YouTube pairs them for (#520). The radio
            // started from a music video wraps nothing, so this is the only place a video played
            // on its own learns its song. A fact about the id, so no generation check.
            if let Some(seed) = next.items.iter().find(|i| i.video_id == video_id) {
                let learned = {
                    let mut q = me.queue.lock().await;
                    let q = &mut *q;
                    let mut learned = false;
                    let rows = q.items.iter_mut().chain(q.shuffle_orig.iter_mut().flatten());
                    for item in rows.filter(|i| i.video_id == video_id) {
                        learned |= adopt_twin(item, seed);
                        learned |= adopt_year(item, seed);
                    }
                    learned
                };
                if learned {
                    me.emit_queue().await;
                }
            }
            let Some(rating) = next.rating else { return };
            if me.generation.load(Ordering::SeqCst) != gen
                || me.rate_epoch.load(Ordering::SeqCst) != epoch
            {
                return;
            }
            // Write it back to every copy in the queue as well: that is what the queue panel
            // renders, what `persist_queue` saves, and what the next `now-playing` emits.
            if !me.set_queue_rating(&video_id, rating).await {
                return;
            }
            // Not persisted on purpose: `persist_fingerprint` excludes `rating`, and this runs on
            // every track start anyway, so a stored copy would only ever be the stale one again.
            let _ =
                me.app.emit("rating", serde_json::json!({ "videoId": video_id, "rating": rating }));
        });
    }

    /// The Song/Video twins the queue's own playlist gives the playing track and the rows after it
    /// (#542). On its own, `/next` pairs a song with its main video or with nothing, so a playlist
    /// holding another video of the song, or a video of a song with no main one, lost that video:
    /// only a request naming the playlist pairs each entry with what the playlist holds. Those
    /// pairs win over the bare reply's ([`adopt_playlist_twins`]).
    ///
    /// One reply covers the playlist from the top to ~49 rows past the track asked about
    /// (live-checked 2026-11-07: 50 rows for the first, 99 for the 50th), so a playlist played in
    /// order asks once per window. Detached like the rating: nothing waits on it.
    pub(super) fn refresh_playlist_twins(self: &std::sync::Arc<Self>, video_id: &str) {
        let me = self.clone();
        let video_id = video_id.to_owned();
        tauri::async_runtime::spawn(async move {
            let (playlist, epoch) = {
                let mut q = me.queue.lock().await;
                let q = &mut *q;
                let Some(playlist) = playlist_context(q.source_id.as_deref()) else { return };
                // A manual add or an autoplay track isn't in the playlist to ask about.
                let from_playlist = q.items.get(q.current).is_some_and(|i| {
                    i.video_id == video_id && !i.queued && !i.queued_end && !i.autoplay
                });
                if !from_playlist {
                    return;
                }
                if q.paired.0 != q.epoch {
                    q.paired = (q.epoch, HashSet::new());
                }
                // Marked before the request, so a failed one isn't retried on every replay.
                if !q.paired.1.insert(video_id.clone()) {
                    return;
                }
                (playlist, q.epoch)
            };
            let Some(client) = me.clients.get(innertube::METADATA_CLIENT) else { return };
            let next = match me.it.next(client, Some(&video_id), Some(&playlist)).await {
                Ok(next) => next,
                Err(e) => {
                    tracing::debug!(error = %e, "playlist next failed; keeping the twins we have");
                    return;
                }
            };
            let learned = {
                let mut q = me.queue.lock().await;
                let q = &mut *q;
                if q.epoch != epoch {
                    return; // another queue now
                }
                for item in &next.items {
                    q.paired.1.insert(item.video_id.clone());
                    q.paired.1.extend(item.counterpart.clone());
                }
                let rows = q.items.iter_mut().chain(q.shuffle_orig.iter_mut().flatten());
                let twins = adopt_playlist_twins(rows, &next.items);
                // Playlist rows carry no year; this reply's rows do, for the window it covers (#664).
                // A row holding the video twin takes its song's year; its own id still wins.
                let mut by_id: std::collections::HashMap<&str, &SongItem> =
                    next.items.iter().map(|i| (i.video_id.as_str(), i)).collect();
                for i in &next.items {
                    if let Some(twin) = &i.counterpart {
                        by_id.entry(twin.as_str()).or_insert(i);
                    }
                }
                let mut years = false;
                for row in q.items.iter_mut().chain(q.shuffle_orig.iter_mut().flatten()) {
                    if let Some(from) = by_id.get(row.video_id.as_str()) {
                        years |= adopt_year(row, from);
                    }
                }
                (twins, years)
            };
            let (learned, years) = learned;
            if !learned && !years {
                return;
            }
            // Rows still to come take the version "Play the video first" picks, as album rows do.
            // Only with music videos on: off, a video the user put in a playlist stays what it was.
            let moved = learned
                && me.db.get_setting("music_videos").as_deref() == Some("true")
                && me.apply_version_preference().await;
            if !moved {
                me.emit_queue().await;
            }
        });
    }

    /// Every track that starts playing is kept, skipped or not: its audio in the long-term cache
    /// and its lyrics in the lyric cache, so both are there offline. A broadcast has no end to keep.
    pub(super) fn keep_for_later(&self, item: &SongItem, live: bool) {
        if live {
            return;
        }
        let Some(me) = self.app.try_state::<Arc<AppState>>().map(|s| s.inner().clone()) else {
            return;
        };
        let secs = parse_duration_ms(item.duration.as_deref()) / 1000;
        // A cached file alone has no title: keep it, so the song is findable offline.
        if let Ok(json) = serde_json::to_string(item) {
            me.db.put_song_meta(&item.video_id, &json);
        }
        crate::playcache::remember(&me, &item.video_id, secs, item.thumbnail.clone());
        if item.is_episode {
            return;
        }
        let req = crate::lyrics::LyricsRequest {
            video_id: item.video_id.clone(),
            title: item.title.clone(),
            artists: item.artists.clone(),
            album: item.album.clone(),
            duration: (secs > 0).then_some(secs as f64),
            searched: false,
        };
        let song = crate::translate::SongInfo::new(
            &req.title,
            &req.artists,
            req.album.as_deref(),
            item.album_id.as_deref(),
        );
        tauri::async_runtime::spawn(async move {
            let video_id = req.video_id.clone();
            let again = req.clone();
            let _ = crate::lyrics::get_lyrics(&me, req, None).await;
            crate::lyrics::upgrade_plain(&me, again).await;
            // Translated now, not when a view first shows it, so it is there offline too.
            if me.db.get_setting("lyrics_translate").as_deref() == Some("true") {
                let _ = crate::translate::translate_cached_lyrics(&me, &video_id, Some(song)).await;
            }
        });
    }

    pub(super) fn emit_now_playing(&self, item: &SongItem, stream_client: &str, live: bool) {
        self.keep_for_later(item, live);
        self.emit_own("now-playing", Self::now_playing_json(item, stream_client, live));
        self.emit_own("playback-state", "playing");
        // Push the same metadata to the OS media widget (context/16) and Discord. The widget keeps
        // showing a linked device's song while the windows do.
        if !self.showing_remote() {
            self.media_show(item);
            crate::windowtitle::apply(&self.app, Some(item));
        }
        if let Some(d) = &self.discord {
            d.set_track(item);
        }
        // A restored queue is paused at launch: nothing started, so nothing to announce.
        if stream_client != "restored"
            && self.db.get_setting("track_notifications").as_deref() == Some("true")
        {
            // A gapless advance or a Listen Together host's change started on its own, so with the
            // opt-in it notifies even with Limusic in front (#94). Ceiling: the rare non-primed
            // advance at track end comes through `start_current` like a user's pick, and stays
            // background-only.
            let even_focused = matches!(stream_client, "gapless" | "listen-together")
                && self.db.get_setting("track_notifications_focused").as_deref() == Some("true");
            crate::notify::track_changed(&self.app, &item.title, &item.artists, even_focused);
        }
        self.lastfm.set_track(item);
        // New track ⇒ let the next position tick through immediately instead of waiting out the
        // ~1s throttle, so a restored seek position (and the play-state self-heal) lands at once.
        self.last_media_push.store(0, Ordering::Relaxed);
    }

    /// The OS media widget's track (context/16).
    pub(super) fn media_show(&self, item: &SongItem) {
        if let Some(m) = &self.media {
            // MPRIS/SMTC want a URL; a local track's artwork is a path, so hand it a file:// one.
            // Scheme, not leading slash: a Windows cover path is `C:\...`, and SMTC drops the whole
            // metadata update (cover included) when the thumbnail URI won't parse.
            let cover = item.thumbnail.as_ref().map(|t| {
                if t.contains("://") {
                    crate::media::cover_url(t)
                } else {
                    format!("file://{t}")
                }
            });
            m.set_metadata(&item.title, &item.artists, item.album.as_deref(), cover.as_deref());
        }
    }

    /// Push the volume to MPRIS (#220). Called after every change, wherever it came from.
    pub fn media_set_volume(&self, volume: i64) {
        if let Some(m) = &self.media {
            m.set_volume(volume);
        }
        // Every volume change lands here (slider, hotkeys, MPRIS, a remote): the link's player
        // reports it, so the phone's slider follows.
        let mut v = Playback::new(PlaybackKind::SetVolume);
        v.volume = volume as f64 / 100.0;
        self.link.publish(v);
    }

    pub async fn set_playback_params(
        &self,
        speed: f64,
        semitones: i32,
        reverb: player::Reverb,
    ) -> Result<(), String> {
        let _effects = self.playback_effects.lock().await;
        if self.lt.in_room().await && speed != 1.0 {
            return Err("Tempo cannot be changed during shared listening".into());
        }
        self.apply_playback_params(speed, semitones, reverb).await
    }

    // Caller holds playback_effects through the update and notification so two windows cannot
    // emit confirmations out of order. The room reset uses this same path before shared playback.
    pub(super) async fn apply_playback_params(
        &self,
        speed: f64,
        semitones: i32,
        reverb: player::Reverb,
    ) -> Result<(), String> {
        tokio::task::block_in_place(|| self.player.set_playback_params(speed, semitones, reverb))
            .map_err(|e| e.to_string())?;
        self.media_refresh_timing().await;
        let _ = self.app.emit(
            "playback-params",
            serde_json::json!({ "speed": speed, "semitones": semitones, "reverb": reverb }),
        );
        Ok(())
    }

    /// Back to 1x in a listening room, or for a broadcast (`live`, #424): played faster, a live
    /// stream catches up with its own live edge within seconds and stalls on every segment.
    pub(super) async fn reset_tempo(&self, live: bool) -> Result<(), String> {
        let _effects = self.playback_effects.lock().await;
        let (speed, semitones, reverb) = self.player.playback_params();
        if speed != 1.0 && (live || self.lt.in_room().await) {
            self.apply_playback_params(1.0, semitones, reverb).await?;
        }
        Ok(())
    }

    /// Tempo changes do not emit a new mpv duration; refresh OS and Discord timelines immediately.
    pub async fn media_refresh_timing(&self) {
        let secs = self.queue.lock().await.duration;
        let speed = self.player.speed();
        if let Some(m) = &self.media {
            if secs > 0.0 {
                m.set_duration(secs, speed);
            }
            self.media_set_playing(self.is_playing.load(Ordering::Relaxed));
        }
        if let Some(d) = &self.discord {
            if secs > 0.0 {
                d.set_duration(secs, speed);
            }
            d.set_position(self.current_position(), speed);
        }
    }

    /// Push play/pause state + the current position to the OS media controls (context/16) and
    /// Discord. The single choke point for play/pause, so both stay in step with mpv. Discord gets
    /// the flag only — its position flows exclusively through the ticks, so a stale
    /// `current_position()` here (the last tick can predate a track change) can't poison its
    /// timeline.
    pub fn media_set_playing(&self, playing: bool) {
        // Any play, the user's or ours, ends our claim on the pause, so a manual resume followed
        // by a manual pause is never undone by the watcher.
        if playing {
            self.auto_paused.store(false, Ordering::Relaxed);
        }
        self.is_playing.store(playing, Ordering::Relaxed);
        if let Some(m) = &self.media {
            let pos = self.current_position();
            // Record what the controls now hold, or the next tick would repeat this very push.
            *self.last_media_state.lock().unwrap() = Some((playing, pos));
            m.set_playback(playing, pos, self.player.speed());
        }
        #[cfg(target_os = "windows")]
        crate::taskbar::set_playing(&self.app, playing);
        #[cfg(any(target_os = "linux", windows))]
        crate::inhibit::set_playing(playing);
        if let Some(d) = &self.discord {
            d.set_playing(playing);
        }
    }

    /// Toggle Discord presence at runtime (the `discord_rpc` setting). Turning it off clears the
    /// presence and closes the socket; turning it on re-pushes the current track.
    pub fn set_discord_enabled(&self, on: bool) {
        if let Some(d) = &self.discord {
            d.set_enabled(on);
        }
    }

    /// Turn auto-pause on or off at runtime (the `auto_pause_other_audio` setting). Turning it on
    /// acts at once if other media is already playing; turning it off drops our claim on any pause
    /// we made and leaves playback as it is.
    pub fn set_auto_pause_enabled(self: &Arc<Self>, on: bool) {
        self.auto_pause_enabled.store(on, Ordering::Relaxed);
        self.auto_pause_gen.fetch_add(1, Ordering::SeqCst); // cancels anything pending
        if on {
            if self.external_audio.load(Ordering::Relaxed) {
                self.schedule_auto_pause(true);
            }
        } else {
            self.auto_paused.store(false, Ordering::Relaxed);
            // The watcher reports nothing while the setting is off, so a stale "something is playing"
            // must not survive until the next time it is turned on.
            self.external_audio.store(false, Ordering::Relaxed);
        }
    }

    /// Whether the `auto_pause_other_audio` setting is on. The watcher thread only polls the OS
    /// while it is.
    #[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
    pub fn auto_pause_enabled(&self) -> bool {
        self.auto_pause_enabled.load(Ordering::Relaxed)
    }

    /// Called by the platform watcher whenever it learns whether another app is playing media.
    /// Repeats of the same answer are ignored, so a chatty watcher can't keep restarting the delay.
    #[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
    pub fn on_external_audio(self: &Arc<Self>, active: bool) {
        if self.external_audio.swap(active, Ordering::Relaxed) == active {
            return;
        }
        self.schedule_auto_pause(active);
    }

    pub(super) fn schedule_auto_pause(self: &Arc<Self>, active: bool) {
        let generation = self.auto_pause_gen.fetch_add(1, Ordering::SeqCst) + 1;
        if !self.auto_pause_enabled.load(Ordering::Relaxed) {
            return;
        }
        let me = self.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(if active { AUTO_PAUSE_DELAY } else { AUTO_RESUME_DELAY }).await;
            if me.auto_pause_gen.load(Ordering::SeqCst) != generation
                || !me.auto_pause_enabled.load(Ordering::Relaxed)
            {
                return;
            }
            me.apply_external_audio(active).await;
        });
    }

    pub(super) async fn apply_external_audio(self: &Arc<Self>, active: bool) {
        // A host's pause would stop the whole Listen Together room, and while the bar shows another
        // device this desktop's player is not what the user is controlling.
        if self.lt.in_room().await || self.showing_remote() {
            return;
        }
        if active {
            if self.player.is_idle() || self.player.is_paused() {
                return;
            }
            self.auto_paused.store(true, Ordering::Relaxed);
            let _ = self.player.pause();
        } else if self.auto_paused.swap(false, Ordering::Relaxed) && self.player.is_paused() {
            let _ = self.player.play();
        }
    }

    /// Apply the card layout from the settings tab (the `discord_rpc_config` blob). The presence
    /// thread re-pushes at once, so the tab's preview and the real card stay in step.
    pub fn set_discord_config(&self, json: &str) {
        if let Some(d) = &self.discord {
            d.set_config(crate::discord::RpcConfig::parse(Some(json)));
        }
    }

    /// The position of the audio being heard, read from mpv this instant, with the wall-clock time
    /// of the read (Unix ms): what the lyric editor stamps a tap with. The UI holds a position
    /// that is up to 250 ms old and arrived an unknown time ago; with this pair it works out where
    /// the song was at the keypress, `position - (atMs - keypress) × speed`, however long the
    /// command took to get here. `None` with nothing loaded, or while the bar shows another device.
    pub fn playback_clock(&self) -> Option<serde_json::Value> {
        if self.showing_remote() {
            return None;
        }
        let before = std::time::SystemTime::now();
        let position = self.player.clock()?;
        // The middle of the read, which takes microseconds unless mpv's core is busy.
        let at = before + before.elapsed().unwrap_or_default() / 2;
        let at_ms = at.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs_f64() * 1000.0;
        Some(serde_json::json!({
            "position": position,
            "atMs": at_ms,
            "speed": self.player.speed(),
            "paused": !self.is_playing.load(Ordering::Relaxed),
        }))
    }

    /// Latest mpv position (secs) — for OS scrubber updates + relative media-key seeks.
    pub fn current_position(&self) -> f64 {
        f64::from_bits(self.latest_position.load(Ordering::SeqCst))
    }

    /// Tell the UI the queue changed.
    ///
    /// A Tauri event is delivered by inlining its JSON into a JavaScript source string and
    /// `eval`ing it in every listening webview, so the payload is *parsed as source*: 2.6 MB and
    /// ~26 ms for a 5,000-track queue, twice over with the mini player open. The play pointer
    /// moving is by far the most common reason this is called and it does not need the rows at
    /// all, so when the track list is unchanged this sends a few hundred bytes instead. The UI
    /// keeps the array it already holds (`player.svelte.ts`, `onQueueIndex`).
    pub(super) async fn emit_queue(&self) {
        let q = self.queue.lock().await;
        let fingerprint = queue_fingerprint(&q.items);
        let unchanged =
            self.last_queue_fingerprint.swap(fingerprint, Ordering::Relaxed) == fingerprint;
        let payload = if unchanged {
            serde_json::json!({
                "currentIndex": q.current,
                "shuffle": q.shows_shuffle(),
                "dynamic": q.dynamic,
                "repeat": q.repeat,
                "sourceName": &q.source_name,
                "sourceId": &q.source_id,
                "prevTrack": prev_track_title(&q),
                // The playing row, so `start_current`'s duration/artists backfill still reaches
                // the panel without shipping the other 4,999 rows to carry it.
                "current": q.items.get(q.current),
                "autoplay": self.autoplay_enabled(),
            })
        } else {
            serde_json::json!({
                "items": &q.items,
                "currentIndex": q.current,
                "shuffle": q.shows_shuffle(),
                "dynamic": q.dynamic,
                "repeat": q.repeat,
                "sourceName": &q.source_name,
                "sourceId": &q.source_id,
                "prevTrack": prev_track_title(&q),
                "autoplay": self.autoplay_enabled(),
            })
        };
        self.emit_own(if unchanged { "queue-index" } else { "queue-changed" }, payload);
        if self.link.linked() {
            self.link.publish_status(link_status(&q, self.autoplay_enabled()));
        }
    }

    /// A pure tail append: ship the added rows, not the whole list.
    ///
    /// `emit_queue` sends every row whenever the fingerprint changed, and an autoplay top-up
    /// changes it every time. Since the list only grew at the end, the panel can push the new rows
    /// onto the array it already holds. `len` is what the queue is now, so a UI that missed an
    /// event can tell (its own length will not match) and re-sync with `get_queue` instead of
    /// drifting silently.
    pub(super) async fn emit_queue_appended(&self, added: usize) {
        let q = self.queue.lock().await;
        let start = q.items.len().saturating_sub(added);
        let payload = serde_json::json!({
            "items": &q.items[start..],
            "len": q.items.len(),
            "currentIndex": q.current,
        });
        // Load-bearing: without it the next `emit_queue` thinks the rows are unchanged and sends a
        // `queue-index` for a list that grew, leaving the panel stale.
        self.last_queue_fingerprint.store(queue_fingerprint(&q.items), Ordering::Relaxed);
        self.emit_own("queue-appended", payload);
        if self.link.linked() {
            self.link.publish_status(link_status(&q, self.autoplay_enabled()));
        }
    }

    pub(super) fn emit_error(&self, video_id: &str, message: &str) {
        tracing::error!(video_id, message, "playback error");
        let _ = self
            .app
            .emit("playback-error", serde_json::json!({ "videoId": video_id, "message": message }));
    }

    /// Guest tried a host-only playback action — explain instead of silently ignoring.
    pub(super) fn emit_guest_hint(&self) {
        let _ = self.app.emit(
            "playback-notice",
            serde_json::json!({
                "code": "lt_host_controls",
                "message": "The host controls playback — click a song to add it to the session queue",
            }),
        );
    }

    /// A deleted local file left the queue. `title` goes along for the UI's own wording.
    pub(super) fn emit_local_missing(&self, title: &str) {
        let message = format!("{title} is no longer on your disk");
        tracing::info!(message, "playback notice");
        let _ = self.app.emit(
            "playback-notice",
            serde_json::json!({ "code": "local_missing", "title": title, "message": message }),
        );
    }

    /// A track was auto-skipped because no client could resolve it — a transient toast, not the
    /// persistent error banner: the queue keeps playing, so this shouldn't read as a failure.
    /// `reason` is the parenthetical the toast shows. "unavailable" for anything YouTube simply
    /// would not serve; an upload gets its own, because the song is not gone, the session is.
    pub(super) fn emit_skip(&self, title: &str, reason: &str) {
        tracing::warn!(title, reason, "skipping unplayable track");
        let _ = self.app.emit(
            "playback-notice",
            serde_json::json!({ "message": format!("Skipped ({reason}): {title}") }),
        );
    }

    pub async fn queue_snapshot(&self) -> serde_json::Value {
        if let Some(v) = self.link.remote_view().filter(|_| self.showing_remote()) {
            return remote_queue_json(&v);
        }
        let q = self.queue.lock().await;
        serde_json::json!({
            "items": &q.items,
            "currentIndex": q.current,
            "shuffle": q.shows_shuffle(),
            "dynamic": q.dynamic,
            "repeat": q.repeat,
            "sourceName": &q.source_name,
            "sourceId": &q.source_id,
            "prevTrack": prev_track_title(&q),
            "autoplay": self.autoplay_enabled(),
        })
    }

    /// Put the user's crossfade setting on the player, unless we are in a Listen Together room or
    /// a lyrics page holds it off.
    ///
    /// Crossfading is two decks overlapping; the sync protocol carries one track and one position,
    /// so there is no way to tell a guest that a transition is under way. A host who fades sends
    /// its `ChangeTrack` when the *overlap* starts (`crates/player`'s `start_crossfade`), which is
    /// up to ten seconds before that track stops being audible here, so everyone else's song
    /// changes while the host is still hearing the last one. Suspend it for the length of the room
    /// and put the setting back on the way out; nothing in the database is touched.
    ///
    /// The lyric editor and /review suspend it the same way, through [`Self::crossfade_hold`]
    /// (#694): a fade starts the next song in the last seconds, where the last lines are.
    ///
    /// Every writer of the player's crossfade routes through here (startup is the exception: no
    /// room or page can exist yet), or turning the setting on from Settings mid-room would put the
    /// fade straight back. Per `Player::set_crossfade`, this takes effect from the next transition.
    ///
    /// One apply at a time ([`Self::crossfade_apply`]), with the inputs read inside that turn, so
    /// a hold, a release and a room change landing together cannot leave a stale value last. The
    /// mode itself only changes under the queue lock, together with forgetting the primed track:
    /// `on_track_ended` and `enqueue_lookahead` read it under that lock, so neither ever sees the
    /// new mode with a lookahead primed for the old one. Never call this with the queue lock held.
    /// Lock order: `crossfade_apply`, then `lt.inner` (released again), then `queue`.
    ///
    /// Returns true when crossfading turned on or off, in which case a re-prime is already on its
    /// way (spawned: callers don't wait on a resolve).
    pub async fn apply_crossfade(self: &Arc<Self>) -> bool {
        let _turn = self.crossfade_apply.lock().await;
        let held = self.crossfade_hold.load(Ordering::SeqCst) || self.lt.in_room().await;
        let secs = if held { None } else { saved_crossfade(&self.db) };
        // On a flip, the next track was primed (or refused) for the other mode. Turning it off
        // drops the idle deck's preload while `lookahead_loaded` still names that track, so at
        // EOF `on_track_ended` takes it as primed and trusts `is_idle()`, which can still read
        // false right at EOF: nothing loads, and the new title sits over a silent player. Turning
        // it on leaves an mpv append where a preload belongs (no fade), or nothing at all where
        // `can_enqueue` refused the append (#802). Forget it and prime again in the new mode, the
        // way the karaoke model switch does.
        let gen = {
            let mut q = self.queue.lock().await;
            if !self.player.set_crossfade(secs) {
                return false;
            }
            if q.forget_lookahead() {
                let _ = self.player.clear_playlist();
            }
            self.generation.load(Ordering::SeqCst)
        };
        let me = self.clone();
        tauri::async_runtime::spawn(async move { me.prime_lookahead(gen).await });
        true
    }

    /// The lyric editor's or /review's hold on crossfade (#694). Session only.
    pub async fn set_crossfade_hold(self: &Arc<Self>, on: bool) {
        self.crossfade_hold.store(on, Ordering::SeqCst);
        self.apply_crossfade().await;
    }

    /// Drop the hold when the main webview starts a new document. A full reload (devtools, a Vite
    /// full reload) runs none of the page's Svelte cleanup, so its release never comes. The store
    /// is synchronous, so a hold the new document sends later wins.
    pub fn drop_crossfade_hold(self: &Arc<Self>) {
        if self.crossfade_hold.swap(false, Ordering::SeqCst) {
            let me = self.clone();
            tauri::async_runtime::spawn(async move { me.apply_crossfade().await });
        }
    }

    /// User seek from the UI. Broadcast for the host; a guest's goes to the host when the room
    /// lets guests control it, and is dropped otherwise.
    pub async fn user_seek(&self, position: f64) -> Result<(), String> {
        let position_ms = (position.max(0.0) * 1000.0) as i64;
        if self.link_route(|_| Some(RemoteAction::Seek { position_ms })) {
            *self.remote_hold.lock().unwrap() =
                Some(std::time::Instant::now() + std::time::Duration::from_millis(1500));
            let _ = self.app.emit("position", serde_json::json!({ "position": position.max(0.0) }));
            return Ok(());
        }
        if self.lt.is_guest().await {
            // The host controls the timeline. A room that lets guests seek gets it at once here
            // too, so the bar doesn't jump back while the host's broadcast is on its way; that
            // broadcast then finds this player already there (`SyncCommand::Seek`).
            if self.lt.guest_control(RemoteAction::Seek { position_ms }).await
                && !self.player.is_idle()
            {
                self.player.seek(position).map_err(|e| e.to_string())?;
                self.latest_position.store(position.to_bits(), Ordering::SeqCst);
            }
            return Ok(());
        }
        if self.player.is_idle() {
            // Nothing loaded to seek, as with a track restored at launch: move where it will
            // start instead, which an exit before play also saves (#502).
            if let Some(item) = self.current_item().await {
                *self.pending_seek.lock().unwrap() = Some((item.video_id, position));
                self.latest_position.store(position.to_bits(), Ordering::SeqCst);
            }
            return Ok(());
        }
        self.player.seek(position).map_err(|e| e.to_string())?;
        self.latest_position.store(position.to_bits(), Ordering::SeqCst);
        let p = Playback::at(PlaybackKind::Seek, (position * 1000.0) as i64);
        self.link.publish(p.clone());
        if self.lt.is_host().await {
            self.lt.broadcast_playback(p).await;
        }
        Ok(())
    }
}

/// The level to come up at: what the user left the slider on last run. Written by the UI on
/// commit rather than by `set_volume`, which a drag calls every frame (and every settings write
/// is an fsync). mpv would start at 100 otherwise.
pub fn saved_volume(db: &Db) -> i64 {
    let v = db.get_setting("volume").and_then(|s| s.parse().ok());
    v.filter(|v| (0..=100).contains(v)).unwrap_or(100)
}

/// Crossfade length in seconds, or `None` when it's off. Experimental, so off unless asked for,
/// and clamped to the range the settings slider offers in case the stored value predates it.
pub fn saved_crossfade(db: &Db) -> Option<f64> {
    if db.get_setting("crossfade").as_deref() != Some("true") {
        return None;
    }
    let secs = db.get_setting("crossfade_secs").and_then(|s| s.parse::<f64>().ok());
    Some(secs.filter(|s| s.is_finite()).unwrap_or(5.0).clamp(1.0, 10.0))
}

/// Per-track loudness gain (dB) from YouTube's `loudnessDb` (context/03, context/14), toward the
/// -7 LUFS target: loud masters get pulled down, quiet ones get lifted (#237). The player adds a
/// limiter whenever the gain is positive, so a lifted track can't clip.
///
/// `loudnessDb` is measured against **-14 LUFS** (YouTube's own response proves it:
/// `perceptualLoudnessDb == loudnessDb - 14`, i.e. the track's absolute LUFS). Applying it raw
/// normalizes to -14 like the *video* site, but YouTube **Music** only pulls down what exceeds
/// **-7 LUFS**, so raw made us ~6 dB quieter than YTM web on a typical modern master. Normalize to
/// the same -7 target.
///
/// YTM itself never boosts, which left older, quieter masters ~6 dB under their neighbours. Here
/// they are lifted by at most [`MAX_BOOST_DB`].
///
/// `None` means "no filter": on target (or no metadata), mpv gets its `af` cleared rather than a
/// `volume=0dB` no-op in the chain. Callers go through [`AppState::track_gain`], which is where
/// the user's `normalize_volume` switch turns the whole thing off.
// ponytail: no peak data from YouTube, so the boost cap is a guess at how much limiting a dynamic
// master tolerates. Lower MAX_BOOST_DB if classical/jazz sounds squashed.
pub(super) fn loudness_gain(loudness_db: Option<f64>) -> Option<f64> {
    let gain = (TARGET_LUFS - (loudness_db? - 14.0)).clamp(-24.0, MAX_BOOST_DB);
    (gain.abs() >= 0.05).then_some(gain)
}

/// Loudness target, matching YouTube Music's own player rather than the video site's -14.
pub(super) const TARGET_LUFS: f64 = -7.0;

/// Most a quiet track is lifted toward [`TARGET_LUFS`]. Every dB of boost is a dB the limiter may
/// have to take back off the peaks, so this is a dynamics budget, not a loudness one: +6 flattened
/// dynamic masters audibly (#298, #300), while +3 still closes most of the gap #237 reported.
pub(super) const MAX_BOOST_DB: f64 = 3.0;
