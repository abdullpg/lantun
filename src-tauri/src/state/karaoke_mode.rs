//! Karaoke on the current and next track.

use super::*;

impl AppState {
    pub(super) fn karaoke_engine(&self) -> Option<Arc<crate::karaoke::KaraokeEngine>> {
        self.app.try_state::<Arc<crate::karaoke::KaraokeEngine>>().map(|s| s.inner().clone())
    }

    /// While karaoke is on and what plays still has its vocals, turn them down until the
    /// instrumental takes over.
    pub(super) fn karaoke_duck(&self, instrumental: bool) {
        let on = self.karaoke_active() && !instrumental;
        if let Err(e) = self.player.set_vocal_cut(on) {
            tracing::warn!(target: "app_lib::karaoke", error = %e, on, "vocal cut unavailable");
        }
    }

    pub(super) fn karaoke_active(&self) -> bool {
        self.karaoke_engine().map_or(false, |e| e.is_enabled()) && !crate::http::has_proxy()
    }

    /// What mpv is handed for `video_id` in `slot`: the prepared instrumental when karaoke has
    /// one, pinned so eviction and "Clear cache" cannot delete it while mpv uses it; else
    /// `stream_url`, the caller's one `mpv_stream_url` result (and the slot's pin is dropped).
    /// Never registers a second loopback URL: `attach_video` keys the picture by the exact string
    /// mpv plays.
    pub(super) fn play_url(&self, slot: PinSlot, video_id: &str, stream_url: &str) -> String {
        if self.karaoke_active() {
            if let Some(engine) = self.karaoke_engine() {
                if let Some(p) = engine.pin(slot, video_id) {
                    return p.to_string_lossy().into_owned();
                }
            }
        }
        self.unpin_karaoke(slot);
        stream_url.to_owned()
    }

    /// `slot` holds no instrumental any more (an original stream, or nothing).
    pub(super) fn unpin_karaoke(&self, slot: PinSlot) {
        if let Some(engine) = self.karaoke_engine() {
            engine.unpin(slot);
        }
    }

    pub(super) fn karaoke_push_wants(&self, q: &QueueState) {
        if self.karaoke_active() {
            if let Some(engine) = self.karaoke_engine() {
                let mut reqs = Vec::new();
                if let Some(ref cur) = q.karaoke_cur {
                    reqs.push(cur.clone());
                }
                if let Some(ref next) = q.karaoke_next {
                    reqs.push(next.clone());
                }
                if let Some(ref next2) = q.karaoke_next2 {
                    reqs.push(next2.clone());
                }
                // The current slot is the track playing: its job streams.
                engine.want(reqs, q.karaoke_cur.as_ref().map(|r| r.video_id.clone()));
            }
        }
    }

    pub(crate) async fn karaoke_repush_wants(self: &std::sync::Arc<Self>) {
        let q = self.queue.lock().await;
        self.karaoke_push_wants(&q);
    }

    pub async fn reload_current_source(self: &std::sync::Arc<Self>) {
        let gen = self.generation.load(Ordering::SeqCst);
        let Some(item) = self.current_item().await else { return };
        let resolved = self
            .resolve(
                &item.video_id,
                item.is_upload,
                parse_duration_ms(item.duration.as_deref()) / 1000,
            )
            .await;
        if self.generation.load(Ordering::SeqCst) != gen {
            return;
        }
        let data = match resolved {
            Ok(d) => d,
            Err(e) => {
                tracing::warn!(error = %e, "reload_current_source resolve failed");
                return;
            }
        };
        let was_paused = self.player.is_paused();
        let was_playing = !was_paused && !self.player.is_idle();
        let pos = self.current_position();
        let stream_url = mpv_stream_url(&data);
        let dur_secs = parse_duration_ms(item.duration.as_deref()) / 1000;
        let req = karaoke_prepare_request(
            &item.video_id,
            stream_url.clone(),
            &data.stream_url,
            &data.headers,
            dur_secs,
        );
        let engine_model = self.karaoke_engine().map(|e| e.model());
        let play_u = self.play_url(PinSlot::Current, &item.video_id, &stream_url);
        let is_karaoke = play_u != stream_url;

        let _guard = self.reload_mutex.lock().await;
        if self.generation.load(Ordering::SeqCst) != gen {
            return;
        }
        let already_loaded = {
            let q = self.queue.lock().await;
            self.player.current_path().as_deref() == Some(&play_u)
                || (q.current_is_karaoke
                    && q.current_karaoke_model == engine_model
                    && q.items.get(q.current).map_or(false, |i| i.video_id == item.video_id))
        };
        if already_loaded {
            let mut q = self.queue.lock().await;
            q.lookahead_loaded = None;
            q.karaoke_cur = Some(req);
            q.current_is_karaoke = is_karaoke;
            q.current_karaoke_model = if is_karaoke { engine_model } else { None };
            self.karaoke_duck(is_karaoke);
            self.karaoke_push_wants(&q);
            drop(_guard);
            return;
        }
        if self.player.current_path().as_deref() == Some(&play_u) {
            let mut q = self.queue.lock().await;
            q.lookahead_loaded = None;
            q.lookahead_is_karaoke = false;
            q.lookahead_karaoke_model = None;
            q.karaoke_cur = Some(req);
            q.current_is_karaoke = is_karaoke;
            q.current_karaoke_model = if is_karaoke { engine_model } else { None };
            self.karaoke_duck(is_karaoke);
            self.karaoke_push_wants(&q);
            drop(_guard);
            return;
        }
        // `load` replaces mpv's playlist; `prime_lookahead` below queues (and pins) the next again.
        self.unpin_karaoke(PinSlot::Next);
        self.karaoke_duck(is_karaoke);
        if let Err(e) = tokio::task::block_in_place(|| {
            let gain = self.track_gain(data.loudness_db);
            self.player.load(&play_u, &data.headers, gain, Some(pos), data.live)
        }) {
            self.emit_error(&item.video_id, &e.to_string());
            return;
        }
        // The picture is keyed by the file mpv plays, and that just changed.
        self.attach_video(&item.video_id, item.is_video && !data.live, &play_u);
        // A cached instrumental or the original: not a stream any more.
        if let Some(engine) = self.karaoke_engine() {
            engine.set_playing_stream(None);
        }
        if was_paused {
            let _ = self.player.pause();
        } else if was_playing {
            let _ = self.player.play();
        }
        {
            let mut q = self.queue.lock().await;
            q.lookahead_loaded = None;
            q.lookahead_is_karaoke = false;
            q.lookahead_karaoke_model = None;
            q.karaoke_cur = Some(req);
            q.current_is_karaoke = is_karaoke;
            q.current_karaoke_model = if is_karaoke { engine_model } else { None };
            self.karaoke_push_wants(&q);
        }
        tracing::debug!(target: "app_lib::state", video_id = %item.video_id, karaoke = is_karaoke, position_s = pos, paused = was_paused, "karaoke: current source swapped");
        drop(_guard);
        self.prime_lookahead(gen).await;
    }

    pub async fn set_karaoke_active(self: &std::sync::Arc<Self>, on: bool) -> Result<(), String> {
        let prev = self.karaoke_engine().map_or(false, |e| e.is_enabled());
        let requested = on;
        tracing::trace!(target: "app_lib::karaoke", requested, prev, "karaoke active set");
        if on && crate::http::has_proxy() {
            return Err("proxy".to_string());
        }
        let Some(engine) = self.karaoke_engine() else {
            return Err("load_failed".to_string());
        };
        if on {
            // The first enable loads (and on Windows hashes) the runtime: off the async runtime.
            let preparing = engine.clone();
            tauri::async_runtime::spawn_blocking(move || preparing.prepare())
                .await
                .map_err(|e| e.to_string())??;
            engine.set_enabled(true)?;
            let instrumental = self.queue.lock().await.current_is_karaoke;
            self.karaoke_duck(instrumental);
            self.karaoke_refresh_slots(true).await;
            let should_reload = {
                let q = self.queue.lock().await;
                self.karaoke_push_wants(&q);
                q.items.get(q.current).map_or(false, |item| {
                    (!q.current_is_karaoke || q.current_karaoke_model != Some(engine.model()))
                        && engine.ready_path(&item.video_id).is_some()
                })
            };
            if should_reload {
                self.reload_current_source().await;
            }
        } else {
            engine.set_enabled(false)?;
            self.karaoke_duck(false);
            let (current_was, next_was) = {
                let mut q = self.queue.lock().await;
                q.karaoke_cur = None;
                q.karaoke_next = None;
                q.karaoke_next2 = None;
                let next_was = q.lookahead_is_karaoke;
                q.lookahead_is_karaoke = false;
                q.lookahead_karaoke_model = None;
                let current_was = q.current_is_karaoke;
                q.current_is_karaoke = false;
                q.current_karaoke_model = None;
                (current_was, next_was)
            };
            if current_was {
                // Reloads the original stream and re-primes the next track from scratch.
                self.reload_current_source().await;
            } else if next_was {
                // Only the queued next track is an instrumental (in mpv's playlist, or on the
                // crossfade deck): swap it for the original stream before it starts playing.
                let gen = self.generation.load(Ordering::SeqCst);
                {
                    let mut q = self.queue.lock().await;
                    q.lookahead_loaded = None;
                    let _ = self.player.clear_playlist();
                }
                self.unpin_karaoke(PinSlot::Next);
                self.prime_lookahead(gen).await;
            }
        }
        Ok(())
    }

    pub async fn karaoke_retry_failed(self: &std::sync::Arc<Self>) {
        if !self.karaoke_active() {
            return;
        }
        let Some(engine) = self.karaoke_engine() else {
            return;
        };
        if !engine.is_enabled() {
            return;
        }
        let count = engine.clear_failed();
        tracing::debug!(target: "app_lib::karaoke", count, "karaoke retry requested");

        self.karaoke_refresh_slots(false).await;

        let q = self.queue.lock().await;
        self.karaoke_push_wants(&q);
    }

    pub(super) async fn karaoke_refresh_slots(self: &std::sync::Arc<Self>, only_missing: bool) {
        let (cur_info, next_info, next2_info, next_idx) = {
            let q = self.queue.lock().await;
            let cur = if only_missing && q.karaoke_cur.is_some() {
                None
            } else {
                karaoke_slot_info(&q, q.current)
            };
            let next_idx = next_index(q.items.len(), q.current, q.repeat);
            let next = if only_missing && q.karaoke_next.is_some() {
                None
            } else {
                next_idx.and_then(|n_idx| karaoke_slot_info(&q, n_idx))
            };
            let next2 = if only_missing && q.karaoke_next2.is_some() {
                None
            } else {
                next_idx
                    .and_then(|n_idx| next_index(q.items.len(), n_idx, q.repeat))
                    .and_then(|n2_idx| karaoke_slot_info(&q, n2_idx))
            };
            (cur, next, next2, next_idx)
        };

        if let Some(info) = cur_info {
            if let Some(req) = self.karaoke_request_for(info).await {
                let mut q = self.queue.lock().await;
                if !only_missing || q.karaoke_cur.is_none() {
                    q.karaoke_cur = Some(req);
                }
            }
        }

        if let Some(info) = next_info {
            let vid = info.0.clone();
            if let Some(req) = self.karaoke_request_for(info).await {
                let mut q = self.queue.lock().await;
                if !only_missing || q.karaoke_next.is_none() {
                    if let Some(n_idx) = next_idx {
                        if q.items.get(n_idx).map_or(false, |i| i.video_id == vid) {
                            q.karaoke_next = Some(req);
                        }
                    }
                }
            }
        }

        if let Some(info) = next2_info {
            if let Some(req) = self.karaoke_request_for(info).await {
                let mut q = self.queue.lock().await;
                if !only_missing || q.karaoke_next2.is_none() {
                    q.karaoke_next2 = Some(req);
                }
            }
        }
    }

    pub(super) async fn karaoke_request_for(
        self: &std::sync::Arc<Self>,
        info: (String, bool, u64),
    ) -> Option<crate::karaoke::PrepareRequest> {
        let (vid, upload, secs) = info;
        if let Ok(data) = self.resolve(&vid, upload, secs as i64).await {
            let stream_url = mpv_stream_url(&data);
            Some(karaoke_prepare_request(
                &vid,
                stream_url,
                &data.stream_url,
                &data.headers,
                secs as i64,
            ))
        } else {
            None
        }
    }

    /// Called right after the engine is managed (lib.rs). Without one there is nothing to listen
    /// to: karaoke is simply unavailable, so log it and return instead of polling for it.
    pub fn spawn_karaoke_listener(self: &std::sync::Arc<Self>) {
        let Some(engine) = self.karaoke_engine() else {
            tracing::warn!(target: "app_lib::karaoke", "karaoke engine missing; ready events off");
            return;
        };
        let me = self.clone();
        let mut streams = engine.subscribe_stream();
        tauri::async_runtime::spawn(async move {
            loop {
                match streams.recv().await {
                    Ok(crate::karaoke::StreamEvent::Progress { video_id, url, rate }) => {
                        me.karaoke_stream_progress(&video_id, &url, rate).await;
                    }
                    Ok(crate::karaoke::StreamEvent::Abandoned { video_id }) => {
                        if me.karaoke_engine().is_some_and(|e| e.take_playing_stream(&video_id)) {
                            me.karaoke_stream_fallback(&video_id).await;
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
        });
        let me = self.clone();
        tauri::async_runtime::spawn(async move {
            let mut rx = engine.subscribe_ready();
            loop {
                match rx.recv().await {
                    Ok(video_id) => {
                        me.on_karaoke_ready(&video_id).await;
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                        continue;
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => {
                        break;
                    }
                }
            }
        });
    }

    /// More of the playing track's instrumental can be played (`karaoke::KaraokeStream`). Switch
    /// to it once it is outrunning playback and far enough ahead that playback won't catch up:
    /// that is seconds after turning karaoke on, instead of after the whole song.
    pub(super) async fn karaoke_stream_progress(
        self: &std::sync::Arc<Self>,
        video_id: &str,
        url: &str,
        rate: f64,
    ) {
        /// Seconds the stream must be ahead of playback at the switch. It only grows after.
        const LEAD: f64 = 5.0;
        /// The stream must be made at least this much faster than it plays, or playback would
        /// catch up before the song ends (Best on a processor): those wait for the whole song.
        const MIN_RATE: f64 = 1.2;
        if rate < MIN_RATE || !self.karaoke_active() {
            return;
        }
        let Some(engine) = self.karaoke_engine() else { return };
        if engine.stream_ready_secs(video_id, self.current_position()) < LEAD {
            return;
        }
        let gen = self.generation.load(Ordering::SeqCst);
        let _guard = self.reload_mutex.lock().await;
        if self.generation.load(Ordering::SeqCst) != gen {
            return;
        }
        let (is_video, loudness) = {
            let q = self.queue.lock().await;
            let Some(item) = q.items.get(q.current) else { return };
            if item.video_id != video_id || q.current_is_karaoke {
                return;
            }
            (item.is_video, q.current_loudness_db)
        };
        let pos = self.current_position();
        if engine.stream_ready_secs(video_id, pos) < LEAD {
            return;
        }
        let was_paused = self.player.is_paused();
        // `load` replaces mpv's playlist; `prime_lookahead` below queues the next again.
        self.unpin_karaoke(PinSlot::Next);
        self.karaoke_duck(true);
        if let Err(e) = self.player.load_wav_stream(url, self.track_gain(loudness), Some(pos)) {
            tracing::warn!(target: "app_lib::karaoke", error = %e, "karaoke stream load failed");
            self.karaoke_duck(false);
            return;
        }
        self.attach_video(video_id, is_video, url);
        if was_paused {
            let _ = self.player.pause();
        }
        engine.set_playing_stream(Some(video_id.to_string()));
        {
            let mut q = self.queue.lock().await;
            q.lookahead_loaded = None;
            q.lookahead_is_karaoke = false;
            q.lookahead_karaoke_model = None;
            q.current_is_karaoke = true;
            q.current_karaoke_model = Some(engine.model());
        }
        let _ = self
            .app
            .emit("karaoke-streaming", serde_json::json!({ "videoId": video_id, "on": true }));
        tracing::debug!(target: "app_lib::karaoke", video_id, position_s = pos, rate, "karaoke: playing the stream");
        drop(_guard);
        self.prime_lookahead(gen).await;
    }

    /// A track just started: switch to its stream now if it already has one far enough along,
    /// rather than at its job's next chunk.
    pub(super) async fn karaoke_check_current_stream(self: &std::sync::Arc<Self>) {
        let Some(engine) = self.karaoke_engine() else { return };
        let Some(item) = self.current_item().await else { return };
        if let Some((url, rate)) = engine.stream_for(&item.video_id) {
            self.karaoke_stream_progress(&item.video_id, &url, rate).await;
        }
    }

    /// Playback was on `video_id`'s stream and can't stay there: the job stopped, or a seek went
    /// where nothing is written yet. Back to the cached instrumental if it is done, else the
    /// original; the stream's progress switches over again once it covers the new spot. The
    /// caller has taken the playing stream (`take_playing_stream`), so this runs once.
    pub(super) async fn karaoke_stream_fallback(self: &std::sync::Arc<Self>, video_id: &str) {
        let was_current = {
            let mut q = self.queue.lock().await;
            let current = q.items.get(q.current).is_some_and(|i| i.video_id == video_id);
            if current && q.current_is_karaoke {
                q.current_is_karaoke = false;
                q.current_karaoke_model = None;
                self.karaoke_duck(false);
            }
            current
        };
        let _ = self
            .app
            .emit("karaoke-streaming", serde_json::json!({ "videoId": video_id, "on": false }));
        if was_current {
            tracing::debug!(target: "app_lib::karaoke", video_id, "karaoke: off the stream");
            self.reload_current_source().await;
        }
    }

    pub(super) async fn on_karaoke_ready(self: &std::sync::Arc<Self>, video_id: &str) {
        if !self.karaoke_active() {
            return;
        }
        let engine_model = self.karaoke_engine().map(|e| e.model());
        let already_loaded =
            self.karaoke_engine().and_then(|e| e.ready_path(video_id)).map_or(false, |p| {
                self.player.current_path().as_deref() == Some(p.to_str().unwrap_or(""))
            });
        if already_loaded {
            return;
        }
        let (is_current, is_next, primed, lookahead_karaoke, lookahead_model_matches) = {
            let q = self.queue.lock().await;
            let current_id = q.items.get(q.current).map(|i| i.video_id.as_str());
            let next_id =
                q.lookahead_loaded.and_then(|idx| q.items.get(idx)).map(|i| i.video_id.as_str());
            let primed = q.lookahead_loaded.is_some();
            let current_matches = current_id == Some(video_id)
                && (!q.current_is_karaoke || q.current_karaoke_model != engine_model);
            let _next_matches = next_id == Some(video_id)
                && primed
                && (!q.lookahead_is_karaoke || q.lookahead_karaoke_model != engine_model);
            (
                current_matches,
                next_id == Some(video_id),
                primed,
                q.lookahead_is_karaoke,
                q.lookahead_karaoke_model == engine_model,
            )
        };
        if is_current {
            self.reload_current_source().await;
        } else if is_next && primed && (!lookahead_karaoke || !lookahead_model_matches) {
            let gen = self.generation.load(Ordering::SeqCst);
            {
                let mut q = self.queue.lock().await;
                q.lookahead_loaded = None;
                q.lookahead_is_karaoke = false;
                q.lookahead_karaoke_model = None;
                let _ = self.player.clear_playlist();
            }
            self.prime_lookahead(gen).await;
        }
    }

    pub(crate) async fn karaoke_on_model_switch(self: &std::sync::Arc<Self>) {
        if !self.karaoke_active() {
            return;
        }
        let Some(engine) = self.karaoke_engine() else {
            return;
        };
        let cur_id = {
            let q = self.queue.lock().await;
            q.items.get(q.current).map(|i| i.video_id.clone())
        };
        if let Some(vid) = cur_id {
            if engine.ready_path(&vid).is_some() {
                self.reload_current_source().await;
            }
        }
        let next_info = {
            let q = self.queue.lock().await;
            q.lookahead_loaded.and_then(|idx| q.items.get(idx).map(|i| (idx, i.video_id.clone())))
        };
        if let Some((_idx, next_vid)) = next_info {
            if engine.ready_path(&next_vid).is_some() {
                let gen = self.generation.load(Ordering::SeqCst);
                {
                    let mut q = self.queue.lock().await;
                    q.lookahead_loaded = None;
                    q.lookahead_is_karaoke = false;
                    q.lookahead_karaoke_model = None;
                    let _ = self.player.clear_playlist();
                }
                self.prime_lookahead(gen).await;
            }
        }
    }
}

/// Karaoke cache size limit in megabytes (default 2048, valid range 512..=20480).
pub fn saved_karaoke_cache_limit_mb(db: &Db) -> u64 {
    let mb = db
        .get_setting("karaoke_cache_limit_mb")
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(2048);
    mb.clamp(512, 20480)
}

pub fn set_saved_karaoke_cache_limit_mb(db: &Db, mb: u64) -> u64 {
    let clamped = mb.clamp(512, 20480);
    db.set_setting("karaoke_cache_limit_mb", &clamped.to_string());
    clamped
}

/// The karaoke quality tier (`light`, the default, `balanced` or `best`). Anything else, such as a
/// model key from before the tiers were named, falls back to the default.
pub fn saved_karaoke_model(db: &Db) -> karaoke::models::ModelId {
    db.get_setting("karaoke_model")
        .as_deref()
        .and_then(karaoke::models::ModelId::from_key)
        .unwrap_or(karaoke::models::ModelId::DEFAULT)
}

pub fn set_saved_karaoke_model(db: &Db, id: karaoke::models::ModelId) -> karaoke::models::ModelId {
    db.set_setting("karaoke_model", id.key());
    id
}

/// Karaoke separation device preference (Auto, Cpu, Gpu).
pub fn saved_karaoke_device(db: &Db) -> karaoke::device::DevicePref {
    db.get_setting("karaoke_device")
        .as_deref()
        .and_then(karaoke::device::DevicePref::from_key)
        .filter(|p| p.supported())
        .unwrap_or_else(karaoke::device::DevicePref::platform_default)
}

pub fn set_saved_karaoke_device(
    db: &Db,
    pref: karaoke::device::DevicePref,
) -> karaoke::device::DevicePref {
    db.set_setting("karaoke_device", pref.key());
    pref
}

pub(super) fn karaoke_slot_info(q: &QueueState, idx: usize) -> Option<(String, bool, u64)> {
    q.items.get(idx).map(|item| {
        (
            item.video_id.clone(),
            item.is_upload,
            (parse_duration_ms(item.duration.as_deref()) / 1000) as u64,
        )
    })
}

pub(super) fn karaoke_prepare_request(
    video_id: &str,
    stream_url: String,
    upstream_url: &str,
    headers: &std::collections::HashMap<String, String>,
    dur_secs: i64,
) -> crate::karaoke::PrepareRequest {
    crate::karaoke::PrepareRequest {
        video_id: video_id.to_string(),
        url: stream_url,
        upstream_url: upstream_url.to_string(),
        headers: headers.clone(),
        expected_secs: if dur_secs > 0 { Some(dur_secs as f64) } else { None },
    }
}
