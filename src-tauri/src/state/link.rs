//! Device link: showing the phone what plays here, and controlling what plays there.

use super::*;

impl AppState {
    /// Device link: publish through the send rule. A resume on a device that isn't the player
    /// becomes a takeover, a ChangeTrack built from what we are playing.
    pub(super) async fn link_publish(&self, p: Playback) {
        if self.link.publish(p.clone()) == Publish::Takeover {
            if let Some(ct) = self.current_change_track(p.position_ms, true).await {
                self.link.publish(ct);
                self.link_publish_volume();
                self.link_publish_status().await;
            }
        }
    }

    /// Our queue for the other devices' player views. The session sends it only while we are the
    /// player, and only when it changed.
    pub(super) async fn link_publish_status(&self) {
        if self.link.linked() {
            self.link
                .publish_status(link_status(&*self.queue.lock().await, self.autoplay_enabled()));
        }
    }

    /// A row named by a remote: `index` in our whole queue, unless the queue moved since the
    /// remote looked and another row holds `id` now. Then the nearest row with `id`, if any.
    pub(super) async fn link_row(&self, index: usize, id: &str) -> Option<usize> {
        let q = self.queue.lock().await;
        let at = |i: usize| q.items.get(i).map(|s| s.video_id.as_str());
        // A local file crosses the wire without its id: only its place names it.
        if at(index).is_some_and(|v| v == id || (id.is_empty() && crate::local::is_local_song(v))) {
            return Some(index);
        }
        (!id.is_empty()).then(|| q.items.iter().position(|s| s.video_id == id)).flatten()
    }

    /// The remote's volume slider starts from what the player last said.
    pub(super) fn link_publish_volume(&self) {
        let mut v = Playback::new(PlaybackKind::SetVolume);
        v.volume = self.player.volume() as f64 / 100.0;
        self.link.publish(v);
    }

    // --- Device link (crate::devicelink) ------------------------------------------------------

    /// Apply what the link asks of the player. Remote actions take the same paths as the OS media
    /// keys (`media::handle_event`), so a Listen Together guest's locks still hold.
    pub async fn apply_link(self: &std::sync::Arc<Self>, cmd: LinkCommand) {
        match cmd {
            LinkCommand::Remote(action) => match action {
                // Resume, not toggle: a play that crossed a pause on the wire must not pause.
                RemoteAction::Play => {
                    if !self.is_playing.load(Ordering::Relaxed) {
                        self.resume_or_toggle().await;
                    }
                }
                RemoteAction::Pause => {
                    let _ = self.player.pause();
                }
                RemoteAction::Next => self.next_in_queue_local().await,
                RemoteAction::Previous => self.prev_in_queue().await,
                RemoteAction::Seek { position_ms } => {
                    let _ = self.user_seek(position_ms.max(0) as f64 / 1000.0).await;
                }
                RemoteAction::SetVolume { volume } => {
                    let v = (volume.clamp(0.0, 1.0) * 100.0).round() as i64;
                    crate::hotkeys::change_volume(self, &self.app, |_| v);
                }
                RemoteAction::PlayTrack { track } => {
                    if crate::listentogether::shareable(&track) {
                        self.play_song(track_to_song(&track)).await;
                    }
                }
                RemoteAction::PlayTracks { tracks, start, source_id, source_name, shuffle } => {
                    let (items, start) = linkable_songs(&tracks, start);
                    self.play_tracks(items, start, source_id, source_name, shuffle, None, None)
                        .await;
                }
                RemoteAction::PlayIndex { index, id } => {
                    if let Some(i) = self.link_row(index, &id).await {
                        self.play_index(i).await;
                    }
                }
                RemoteAction::Remove { index, id } => {
                    if let Some(i) = self.link_row(index, &id).await {
                        self.remove_from_queue_local(i).await;
                    }
                }
                RemoteAction::Move { from, to } => self.move_in_queue(from, to).await,
                RemoteAction::PlayNext { tracks, from } => {
                    self.play_next(linkable_songs(&tracks, None).0, from).await
                }
                RemoteAction::AddToQueue { tracks, from } => {
                    self.add_to_queue(linkable_songs(&tracks, None).0, from, None).await
                }
                RemoteAction::ClearQueued => self.clear_queued().await,
                // The phone's button has two states: on leaves dynamic as it is, off ends both.
                RemoteAction::SetShuffle { on } => {
                    self.change_shuffle(|cur, _| match (on, cur) {
                        (false, _) => Shuffle::Off,
                        (true, Shuffle::Off) => Shuffle::On,
                        (true, cur) => cur,
                    })
                    .await
                }
                RemoteAction::SetRepeat { mode } => {
                    if let Ok(mode) = serde_json::from_value(serde_json::Value::String(mode)) {
                        self.set_repeat(mode).await;
                    }
                }
                RemoteAction::SetAutoplay { on } => {
                    self.db.set_setting("autoplay", if on { "true" } else { "false" });
                    self.autoplay_changed(on).await;
                }
                // The session only hands this over when we aren't the player.
                RemoteAction::TakeOver => {}
            },
            LinkCommand::TakeOver => self.link_continue_here().await,
            LinkCommand::Changed => self.link_remote_refresh().await,
            LinkCommand::HostLost => {
                if self.is_playing.load(Ordering::Relaxed) {
                    let _ = self.player.pause();
                }
            }
            LinkCommand::Republish => {
                if self.is_playing.load(Ordering::Relaxed) {
                    let pos_ms = (self.current_position() * 1000.0) as i64;
                    if let Some(p) = self.current_change_track(pos_ms, true).await {
                        self.link.publish(p);
                        self.link_publish_volume();
                        self.link_publish_status().await;
                    }
                }
            }
        }
    }

    // --- Showing another device (Spotify Connect style) ---------------------------------------

    /// Show another linked device's playback in the windows, or stop. It is shown while that device
    /// is the player, online and recent (`LinkSession::remote_view`) and nothing plays here. Runs on
    /// every link change and every play/pause here.
    pub async fn link_remote_refresh(self: &std::sync::Arc<Self>) {
        let view =
            if self.is_playing.load(Ordering::Relaxed) { None } else { self.link.remote_view() };
        match view {
            Some(v) => {
                let first = !self.remote_on.swap(true, Ordering::SeqCst);
                if first {
                    self.link.set_showing_remote(true);
                    self.spawn_remote_ticker();
                }
                self.emit_remote(&v, first);
            }
            None => {
                if self.remote_on.swap(false, Ordering::SeqCst) {
                    self.link.set_showing_remote(false);
                    self.emit_own_playback().await;
                }
            }
        }
    }

    pub(crate) fn showing_remote(&self) -> bool {
        self.remote_on.load(Ordering::SeqCst)
    }

    /// The windows' playback events from this desktop's own player. Quiet while they show another
    /// device's, which `emit_remote` sends instead.
    pub(super) fn emit_own<S: serde::Serialize + Clone>(&self, event: &str, payload: S) {
        if !self.showing_remote() {
            let _ = self.app.emit(event, payload);
        }
    }

    /// The other device's position four times a second while it plays, as mpv's ticks would be.
    pub(super) fn spawn_remote_ticker(self: &std::sync::Arc<Self>) {
        let gen = self.remote_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let me = self.clone();
        tauri::async_runtime::spawn(async move {
            while me.showing_remote() && me.remote_gen.load(Ordering::SeqCst) == gen {
                let now = std::time::Instant::now();
                let held = me.remote_hold.lock().unwrap().is_some_and(|t| t > now);
                if let Some(v) = me.link.remote_view().filter(|v| v.playing && !held) {
                    let position = v.position_ms as f64 / 1000.0;
                    let _ = me.app.emit("position", serde_json::json!({ "position": position }));
                }
                tokio::time::sleep(std::time::Duration::from_millis(250)).await;
            }
        });
    }

    /// The other device's playback, through the events the windows already follow. `all` sends
    /// everything; otherwise the track and queue only when they changed.
    pub(super) fn emit_remote(&self, v: &RemoteView, all: bool) {
        let queue = remote_queue_json(v);
        let sig = queue.to_string();
        let duration_ms = remote_duration_ms(v);
        let key = format!("{}:{duration_ms}", v.track.id);
        let mut sent = self.remote_sent.lock().unwrap();
        if all || sent.0 != key {
            let mut song = track_to_song(&v.track);
            if duration_ms > 0 {
                song.duration = Some(format_duration(duration_ms));
            }
            let now = Self::now_playing_json(&song, "remote", false);
            let _ = self.app.emit("now-playing", now);
            crate::windowtitle::apply(&self.app, Some(&song));
            let duration = duration_ms as f64 / 1000.0;
            let _ = self.app.emit("duration", serde_json::json!({ "duration": duration }));
            // The OS widget too: its keys already reach the other device (`link_route`).
            self.media_show(&song);
            if let Some(m) = &self.media {
                m.set_duration(duration, 1.0);
            }
            sent.0 = key;
        }
        if all || sent.1 != sig {
            let _ = self.app.emit("queue-changed", queue);
            sent.1 = sig;
        }
        let _ = self.app.emit("playback-state", if v.playing { "playing" } else { "paused" });
        let position = v.position_ms as f64 / 1000.0;
        let _ = self.app.emit("position", serde_json::json!({ "position": position }));
        if let Some(m) = &self.media {
            m.set_playback(v.playing, position, 1.0);
        }
    }

    /// Back from showing another device: the windows get this desktop's own playback again.
    pub(super) async fn emit_own_playback(&self) {
        *self.remote_sent.lock().unwrap() = Default::default();
        let snap = self.playback_snapshot().await;
        let paused = snap["paused"].as_bool().unwrap_or(true);
        let _ = self.app.emit("now-playing", &snap["now"]);
        let _ = self.app.emit("playback-state", if paused { "paused" } else { "playing" });
        let _ = self.app.emit("position", serde_json::json!({ "position": snap["position"] }));
        let _ = self.app.emit("duration", serde_json::json!({ "duration": snap["duration"] }));
        // The windows hold the other device's rows: send ours whole, not just the index.
        self.last_queue_fingerprint.store(0, Ordering::Relaxed);
        self.emit_queue().await;
        // And the OS widget its own track back.
        let current = self.current_item().await;
        crate::windowtitle::apply(&self.app, current.as_ref());
        if let Some(item) = &current {
            self.media_show(item);
        }
        if let Some(m) = &self.media {
            let speed = self.player.speed();
            m.set_duration(snap["duration"].as_f64().unwrap_or(0.0), speed);
            m.set_playback(!paused, self.current_position(), speed);
        }
    }

    /// While the windows show another device, playback goes there: `action` picks what to send
    /// (nothing, for what it can't do). True when the call was the other device's.
    pub(super) fn link_route(
        &self,
        action: impl FnOnce(&RemoteView) -> Option<RemoteAction>,
    ) -> bool {
        if !self.showing_remote() {
            return false;
        }
        let Some(v) = self.link.remote_view() else { return false };
        if let Some(a) = action(&v) {
            self.link.remote(a, None);
        }
        true
    }

    /// The device picker: play on `device_id`, or on this desktop when it is empty.
    pub async fn link_play_on(self: &std::sync::Arc<Self>, device_id: String) {
        if device_id.is_empty() {
            self.link_continue_here().await;
        } else if self.link.player_id().as_deref() == Some(device_id.as_str()) {
            // It played last: it picks its own song up again.
            self.link.remote(RemoteAction::Play, None);
        } else {
            // What plays here moves there, where it is.
            self.link.remote(RemoteAction::TakeOver, Some(device_id));
        }
    }

    /// Continue here: play what another linked device is playing, from where it is now, with its
    /// upcoming queue. A normal queue from then on (autoplay, history, Previous's context), unlike
    /// a Listen Together guest's. Starting it is the takeover that pauses the other device.
    pub async fn link_continue_here(self: &std::sync::Arc<Self>) {
        if self.lt.is_guest().await {
            self.emit_guest_hint();
            return;
        }
        let Some((track, _, _)) = self.link.handoff() else { return };
        // Resolve first, into the URL cache, while the other device keeps playing: the load below
        // is then quick, and the position read after it is where the music is now.
        if let Err(e) = self.resolve(&track.id, false, track.duration_ms / 1000).await {
            self.emit_error(&track.id, &e.to_string());
            return;
        }
        let Some((track, upcoming, position_ms)) = self.link.handoff() else { return };
        let gen = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let position = self.current_position();
        {
            let mut q = self.queue.lock().await;
            q.keep_context(position);
            q.items = std::iter::once(&track).chain(&upcoming).map(track_to_song).collect();
            q.epoch += 1;
            q.current = 0;
            q.lookahead_loaded = None;
            q.radio_seed = None; // autoplay carries on from the last track, as after play_song
            q.source_id = None;
            q.source_name = None;
            q.radio = false;
            q.hydrating = None;
            q.shuffle_orig = None;
            q.dynamic = false;
        }
        *self.pending_seek.lock().unwrap() = Some((track.id.clone(), position_ms as f64 / 1000.0));
        if self.start_current(gen).await {
            self.prime_lookahead(gen).await;
        }
    }
}

/// Host: the queue index of a row a guest names (#603). A guest's queue is the one it was sent
/// (`current_change_track`): the playing track at 0, then the rows after it that may cross the
/// wire, so a local file here is not counted. With `id` the row must hold that track; a queue that
/// moved meanwhile is searched for it.
pub(super) fn guest_row(
    items: &[SongItem],
    current: usize,
    index: usize,
    id: Option<&str>,
) -> Option<usize> {
    let at = match index {
        0 => Some(current).filter(|&i| i < items.len()),
        n => (current + 1..items.len())
            .filter(|&i| crate::listentogether::shareable_id(&items[i].video_id))
            .nth(n - 1),
    };
    let Some(id) = id else { return at };
    at.filter(|&i| items[i].video_id == id)
        .or_else(|| (current + 1..items.len()).find(|&i| items[i].video_id == id))
}

pub(crate) fn song_to_track(s: &SongItem) -> Track {
    Track {
        id: s.video_id.clone(),
        title: s.title.clone(),
        artist: s.artists.clone(),
        thumbnail: s.thumbnail.clone(),
        duration_ms: parse_duration_ms(s.duration.as_deref()),
        queued_by: s.queued_by.clone(),
    }
}

/// Rows of history and of what's coming that a linked device's queue view gets. ponytail: a
/// window, not the queue; a 5,000-track queue would blow the server's status cap. A remote that
/// scrolls past the window sees where it ends.
pub(super) const LINK_HISTORY: usize = 20;
pub(super) const LINK_UPCOMING: usize = 100;

/// The queue around the playing track, for the linked devices (`devicelink::publish_status`).
pub(super) fn link_status(q: &QueueState, autoplay: bool) -> listen_protocol::LinkStatus {
    let start = q.current.saturating_sub(LINK_HISTORY).min(q.items.len());
    let end = (q.current + 1 + LINK_UPCOMING).min(q.items.len());
    listen_protocol::LinkStatus {
        items: q.items[start..end]
            .iter()
            .map(|s| listen_protocol::LinkItem {
                track: song_to_track(s),
                queued: s.queued,
                queued_end: s.queued_end,
                queued_from: s.queued_from.clone(),
                autoplay: s.autoplay,
                suggested: s.suggested,
            })
            .collect(),
        offset: start,
        current: q.current.saturating_sub(start),
        shuffle: q.shuffle_orig.is_some(),
        dynamic: q.dynamic,
        repeat: serde_json::to_value(q.repeat)
            .ok()
            .and_then(|v| v.as_str().map(String::from))
            .unwrap_or_default(),
        source: q.source_name.clone(),
        autoplay: Some(autoplay),
    }
}

/// Another device's queue as the queue panel takes it (`emit_queue`'s shape): its own, or until it
/// sends one, its track and the room's upcoming ones.
pub(super) fn remote_queue_json(v: &RemoteView) -> serde_json::Value {
    let (items, current, shuffle, repeat, source): (
        Vec<SongItem>,
        usize,
        bool,
        &str,
        Option<&str>,
    ) = match &v.status {
        Some(s) if !s.items.is_empty() => (
            s.items
                .iter()
                .map(|i| SongItem {
                    queued: i.queued,
                    queued_end: i.queued_end,
                    queued_from: i.queued_from.clone(),
                    autoplay: i.autoplay,
                    suggested: i.suggested,
                    ..track_to_song(&i.track)
                })
                .collect(),
            s.current.min(s.items.len() - 1),
            s.shuffle,
            s.repeat.as_str(),
            s.source.as_deref(),
        ),
        _ => (
            std::iter::once(&v.track).chain(&v.upcoming).map(track_to_song).collect(),
            0,
            false,
            "off",
            None,
        ),
    };
    serde_json::json!({
        "items": items,
        "currentIndex": current,
        "shuffle": shuffle,
        // Only with the device's own rows: the fallback shows no shuffle.
        "dynamic": shuffle && v.status.as_ref().is_some_and(|s| s.dynamic),
        "repeat": repeat,
        "sourceName": source,
        "sourceId": null,
        "prevTrack": null,
        "autoplay": v.status.as_ref().and_then(|s| s.autoplay),
    })
}

/// The other device's track length: what it announced, or when it announced none (the track had
/// only just started there), the playing row of the queue it sent since.
pub(super) fn remote_duration_ms(v: &RemoteView) -> i64 {
    if v.track.duration_ms > 0 {
        return v.track.duration_ms;
    }
    v.status
        .as_ref()
        .and_then(|s| s.items.get(s.current))
        .filter(|i| i.track.id == v.track.id)
        .map_or(0, |i| i.track.duration_ms)
}

/// Queue row `index` of what the windows show of another device: its place in that device's
/// queue, and its id. None until the device has sent where its rows are.
pub(super) fn remote_row(v: &RemoteView, index: usize) -> Option<(usize, String)> {
    let s = v.status.as_ref()?;
    Some((s.offset + index, s.items.get(index)?.track.id.clone()))
}

/// A list for another device: its YouTube rows (local files can't play there), at most
/// `REMOTE_LIST` around the tapped one, which keeps its place. ponytail: the window, not a huge
/// playlist; the server's message cap is 256 KiB.
pub(super) fn remote_list(items: &[SongItem], start: Option<usize>) -> (Vec<Track>, Option<usize>) {
    const REMOTE_LIST: usize = 500;
    let mut tracks = Vec::new();
    let mut at = None;
    for (i, s) in items.iter().enumerate() {
        let t = song_to_track(s);
        if !crate::listentogether::shareable(&t) {
            continue;
        }
        if start == Some(i) {
            at = Some(tracks.len());
        }
        tracks.push(t);
    }
    let from = at
        .unwrap_or(0)
        .saturating_sub(REMOTE_LIST / 2)
        .min(tracks.len().saturating_sub(REMOTE_LIST));
    let end = (from + REMOTE_LIST).min(tracks.len());
    (tracks[from..end].to_vec(), at.map(|a| a - from))
}

/// A remote's list as queue rows, with its tapped row's index kept on the same track. Only
/// YouTube ids can be played here; anything else is dropped on the way.
pub(super) fn linkable_songs(
    tracks: &[Track],
    start: Option<usize>,
) -> (Vec<SongItem>, Option<usize>) {
    let mut out = Vec::with_capacity(tracks.len());
    let mut at = None;
    for (i, t) in tracks.iter().enumerate() {
        if !crate::listentogether::shareable(t) {
            continue;
        }
        if start == Some(i) {
            at = Some(out.len());
        }
        out.push(track_to_song(t));
    }
    (out, at)
}

pub(super) fn track_to_song(t: &Track) -> SongItem {
    SongItem {
        video_id: t.id.clone(),
        title: t.title.clone(),
        artists: t.artist.clone(),
        artist_id: None,
        artist_runs: Vec::new(),
        album: None,
        album_id: None,
        year: None,
        duration: if t.duration_ms > 0 { Some(format_duration(t.duration_ms)) } else { None },
        play_count: None,
        thumbnail: t.thumbnail.clone(),
        set_video_id: None,
        added_by: None,
        added_by_avatars: Vec::new(),
        added_at: None,
        rating: None,
        queued_by: t.queued_by.clone(),
        queued: false,
        queued_end: false,
        queued_from: None,
        autoplay: false,
        suggested: false,
        is_video: false,
        // Not on the wire either; `lt_apply_change_track` backfills it from the guest's `/player`.
        is_episode: false,
        // Only the host switches versions (`switch_version`), so a guest's row needs no twin.
        counterpart: None,
        counterpart_thumbnail: None,
        counterpart_segments: Vec::new(),
        // The Listen Together wire shape carries no upload flag either; a guest could not stream
        // the host's upload anyway, so false is the right answer, not a lossy one.
        is_upload: false,
        // The Listen Together wire shape carries no badge, so a mirrored guest queue shows none.
        explicit: false,
        // Same: no menu came with a mirrored row, so there is no library token to offer.
        library: None,
    }
}
