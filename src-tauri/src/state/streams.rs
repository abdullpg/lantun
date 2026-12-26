//! Turning a video id into something mpv or the video surface can open.

use super::*;

pub(super) fn put_url(map: &mut VideoUrls, id: &str, url: String, now: i64) {
    if map.len() >= VIDEO_URL_CAP {
        map.clear();
    }
    map.insert(id.to_owned(), (url, now + VIDEO_URL_TTL_SECS));
}

pub(super) fn get_url(map: &VideoUrls, id: &str, now: i64) -> Option<String> {
    let (url, expires_at) = map.get(id)?;
    (*expires_at > now).then(|| url.clone())
}

impl AppState {
    /// Remember where the loopback video proxy should fetch `id` from.
    pub fn put_video_url(&self, id: &str, url: String) {
        let Ok(mut map) = self.video_urls.lock() else { return };
        put_url(&mut map, id, url, crate::db::now_secs());
    }

    pub fn video_url(&self, id: &str) -> Option<String> {
        let map = self.video_urls.lock().ok()?;
        get_url(&map, id, crate::db::now_secs())
    }

    /// Drop a remembered URL the `<video>` element could not load. A googlevideo link that has
    /// expired early, or been revoked, looks exactly like this from the webview, and without this
    /// the cache would keep handing back the dead one until its TTL ran out.
    pub fn forget_video_url(&self, id: &str) {
        if let Ok(mut map) = self.video_urls.lock() {
            map.remove(id);
        }
    }

    /// Give the player `video_id`'s music video for the audio file it was handed as `audio_url`,
    /// when this window draws videos itself (nativevideo.rs) and the user has music videos on.
    /// Detached: the resolve is a `/player` round trip, and the audio never waits on a picture.
    pub(super) fn attach_video(self: &Arc<Self>, video_id: &str, is_video: bool, audio_url: &str) {
        if !is_video
            || !native_video()
            || crate::local::is_local_song(video_id)
            || self.db.get_setting("music_videos").as_deref() != Some("true")
        {
            return;
        }
        let (st, id, audio) = (self.clone(), video_id.to_owned(), audio_url.to_owned());
        tauri::async_runtime::spawn(async move {
            let url = match st.video_url(&id) {
                Some(u) => u,
                None => {
                    // ponytail: 720p, the ceiling the <video> path settled on for the player view.
                    // mpv scales whatever it gets; raise it if theater mode ever shows the video.
                    let disabled = st.disabled_clients();
                    let Some(u) = st.orchestrator.resolve_video(&id, 720, &disabled).await else {
                        return;
                    };
                    st.put_video_url(&id, u.clone());
                    u
                }
            };
            // Through the same chunked loopback proxy as the audio, for the same reason: mpv's
            // open-ended range request is throttled to ~2x realtime (audioproxy.rs). Direct when
            // the user has a proxy, as `mpv_stream_url` does.
            let proxied = if crate::http::has_proxy() {
                None
            } else {
                crate::audioproxy::register(&url, &std::collections::HashMap::new())
            };
            st.player.set_video_for(&audio, proxied.as_deref().unwrap_or(&url));
            let _ = st.app.emit("video-ready", &id);
        });
    }

    /// mpv could not open the picture it was handed for `audio` (only the playing deck ever opens
    /// one). Drop that URL and try once more, which now goes to VISIONOS first
    /// (`Orchestrator::mark_video_failed`); a second failure within the TTL leaves the artwork.
    ///
    /// Ignored once `audio` is no longer the file playing: the open is a round trip, and a skip or
    /// a crossfade landing during it would otherwise pin the failure on the next track. A crossfade
    /// swaps decks before it sends `TrackEnded`, and events arrive in order, so by the time the
    /// next track's own failure gets here the queue has moved to it too. The old track keeps its
    /// dead URL until it next plays, fails again, and is handled then.
    pub async fn on_video_failed(self: &Arc<Self>, audio: &str) {
        if self.player.current_path().as_deref() != Some(audio) {
            tracing::debug!("video: a failed picture for a track no longer playing, ignored");
            return;
        }
        let Some(item) = self.current_item().await else { return };
        self.forget_video_url(&item.video_id);
        if self.orchestrator.mark_video_failed(&item.video_id) {
            self.attach_current_video().await;
        }
    }

    /// [`Self::attach_video`] for the track already playing, when music videos were just turned on.
    pub async fn attach_current_video(self: &Arc<Self>) {
        if let (Some(item), Some(path)) = (self.current_item().await, self.player.current_path()) {
            self.attach_video(&item.video_id, item.is_video, &path);
        }
    }

    pub(super) fn quality(&self) -> AudioQuality {
        match self.db.get_setting("quality").as_deref() {
            Some("LOW") => AudioQuality::Low,
            Some("AUTO") => AudioQuality::Auto,
            _ => AudioQuality::High,
        }
    }

    /// User-disabled stream clients — comma-separated setting. Also the force-fail lever for the
    /// rustypipe-solo acceptance test; `LIMUSIC_DISABLED_CLIENTS` env overrides for quick testing.
    pub(crate) fn disabled_clients(&self) -> HashSet<String> {
        let raw = std::env::var("LIMUSIC_DISABLED_CLIENTS")
            .ok()
            .or_else(|| self.db.get_setting("disabled_stream_clients"))
            .unwrap_or_default();
        raw.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
    }

    /// `is_upload` comes off the queue row, never off `/player`: the response that has to be
    /// handled here (LOGIN_REQUIRED) carries no `videoDetails` to read it from. Issue #71.
    ///
    /// `pub(crate)`, not private: `download.rs`'s worker resolves a track to download through the
    /// exact same path a play does (cache, orchestrator fallback chain, the cache write), so a
    /// download never re-implements stream resolution.
    pub(crate) async fn resolve(
        &self,
        video_id: &str,
        is_upload: bool,
        duration_secs: i64,
    ) -> Result<PlaybackData, ResolveError> {
        self.resolve_with_quality(video_id, is_upload, duration_secs, None).await
    }

    /// A download, or the automatic long-term cache (`playcache.rs`), wants the best quality
    /// available no matter what the live "quality" setting is set to for ordinary streaming —
    /// Spotify's own split between streaming quality and download quality. Forcing a quality here
    /// also skips the quality-agnostic `stream_url_cache` on both ends: that cache is keyed by
    /// videoId alone, so reading it could hand back whatever itag an earlier *ordinary* play at a
    /// lower quality left there, and writing a forced-High URL into it would silently upgrade that
    /// same user's next ordinary stream past the quality they actually chose.
    pub(crate) async fn resolve_for_keeping(
        &self,
        video_id: &str,
        is_upload: bool,
        duration_secs: i64,
    ) -> Result<PlaybackData, ResolveError> {
        self.resolve_with_quality(video_id, is_upload, duration_secs, Some(AudioQuality::High))
            .await
    }

    pub(super) async fn resolve_with_quality(
        &self,
        video_id: &str,
        is_upload: bool,
        duration_secs: i64,
        forced_quality: Option<AudioQuality>,
    ) -> Result<PlaybackData, ResolveError> {
        // A local file is its own "stream": no network, no cache, no extraction (local.rs).
        if let Some(path) = crate::local::song_path(video_id) {
            return crate::local::playback_data(video_id, path).map_err(|_| {
                // Gone since the last scan. Forget it here rather than at the next scan, and say
                // so — the UI drops the row (and any Shortcuts tile) on the spot instead of
                // leaving something that can only fail again.
                let removed = crate::local::forget_missing(&self.db, path);
                let _ = self.app.emit("local-changed", serde_json::json!({ "removed": removed }));
                ResolveError::LocalMissing(path.to_owned())
            });
        }
        // A downloaded file next: like a local one, no network, and it never expires. Checked
        // before the stream cache below, which a finished download always outranks — the whole
        // point of downloading a track is to stop asking YouTube for it. A row whose file the user
        // deleted by hand is forgotten here (not errored): `downloads` is never touched by "Clear
        // caches" (`AppState::clear_caches`), so the only way a row outlives its file is outside
        // the app, and the honest answer to that is to fall back to streaming, like
        // `local::forget_missing` does for a local file that vanished since the last scan.
        if let Some(row) = self.db.get_download(video_id).filter(|d| d.state == "done") {
            let data = row
                .file_path
                .as_deref()
                .map(|p| crate::download::playback_data(video_id, p, row.thumbnail.clone()));
            match data {
                Some(Ok(data)) => return Ok(data),
                _ => self.db.delete_download(video_id),
            }
        }
        // The automatic long-term cache (`playcache.rs`) next: not the user's own data like a
        // download, but still no network and still works under Offline Mode below — the whole
        // point of keeping it is to not need YouTube for a track already heard once.
        if let Some(cached) = self.db.get_audio_cache(video_id) {
            match crate::playcache::playback_data(
                video_id,
                &cached.file_path,
                cached.bytes,
                cached.thumbnail,
            ) {
                Ok(mut data) => {
                    // `listen_songs` is the durable local metadata snapshot written when a
                    // real listen crosses the threshold. Hydrate the cache hit from it so
                    // offline playback still has title/artist/duration and the UI does not
                    // need to reconstruct the track from a network response.
                    if let Some(json) = self.db.listen_song_json(video_id) {
                        if let Ok(song) = serde_json::from_str::<SongItem>(&json) {
                            data.title = Some(song.title);
                            data.artists = Some(song.artists);
                            data.duration = song.duration;
                            if data.thumbnail.is_none() {
                                data.thumbnail = song.thumbnail;
                            }
                        }
                    }
                    self.db.touch_audio_cache(video_id, now_secs());
                    return Ok(data);
                }
                Err(()) => self.db.delete_audio_cache(video_id),
            }
        }
        // Offline Mode (settings): nothing past this point works without YouTube, so refuse here
        // rather than let mpv open a URL with no network to fetch it from. A local file, a
        // downloaded one, or a long-term cache hit already returned above and never reaches this.
        if self.db.get_setting("offline_mode").as_deref() == Some("true") {
            return Err(ResolveError::Offline);
        }
        // Callers asking for the same id at once take turns, and every turn after the first finds
        // the first one's URL in the cache just below instead of asking YouTube again.
        let turn = resolve_turn(&self.resolving, video_id);
        let _turn = turn.lock().await;
        // Latency cache first (context/11) — honor expiry, never a source of truth.
        //
        // The URL has to outlive the *track*, not just the load. googlevideo keeps serving a
        // response it already started past `expire`, so a stale URL plays happily from the top;
        // but every seek past the demuxer cache is a *new* request, and that one gets a 403. A
        // flat 60s margin is plenty for a three-minute song and useless for an hour-long mix,
        // which is why seeking in long videos died while short ones were fine. Issue #188.
        // The cost of asking for more life than a row has is one resolve.
        let now = now_secs();
        let cached_stream = if forced_quality.is_none() {
            self.db.get_stream(video_id, cache_horizon(now, duration_secs))
        } else {
            None
        };
        if let Some(c) = cached_stream {
            tracing::debug!(video_id, "stream url cache hit");
            // Cached URL carries no fresh metadata; the UI already has it from the queue item.
            //
            // The URL was validated under one client's User-Agent, so the replay sends the same
            // one. An empty map (what this used to return) sent the audio proxy upstream as
            // reqwest's default, and left mpv on the previous track's UA. `is_upload` is false by
            // construction: upload URLs are never cached (see the write below).
            let headers = match c.client.as_deref() {
                Some(k) => self.orchestrator.headers_for(k, false),
                None => Default::default(),
            };
            return Ok(PlaybackData {
                video_id: video_id.to_owned(),
                stream_url: c.url,
                itag: c.itag,
                headers,
                expires_in_seconds: c.expires_at - now,
                loudness_db: c.loudness_db,
                // Cached alongside the URL: a hit skips `/player`, so without it a replay never
                // registered in watch history — and neither did a first listen whose stream the
                // gapless lookahead had already cached (issue #83). `None` on rows written before
                // the column, on a row whose ping an earlier play already sent (#764), and on
                // whatever YouTube declines a stale `ei` for; the ping is best-effort either way.
                playback_ping: c.ping_url.zip(c.ping_client).map(|(url, client)| PlaybackPing {
                    url,
                    client,
                    watchtime_url: c.watchtime_url,
                }),
                title: None,
                // Cached too: it repairs a queue row that came without an artist (#779).
                artists: c.artists,
                duration: None,
                thumbnail: None,
                // Cached alongside the URL: a hit skips `/player`, so without it a replay inside
                // the cache window (hours, and every track you just listened to) would fall back
                // to the queue row's flag, which is exactly the thing that can't be trusted.
                is_video: c.is_video,
                is_episode: c.is_episode,
                live: false, // never written to the cache, see below
                stream_client: c.client.unwrap_or_else(|| "cache".to_owned()),
            });
        }
        let quality = forced_quality.unwrap_or_else(|| self.quality());
        let data = self
            .orchestrator
            .resolve(video_id, is_upload, quality, &self.disabled_clients())
            .await?;
        // Never cache rustypipe URLs: googlevideo serves them only for bounded-Range requests,
        // which mpv doesn't send → LOADING_FAILED(-13). Caching one poisons the videoId for ~6h.
        //
        // Nor upload URLs: they expire in minutes (32 seconds without the MLPT context), and the
        // read above only accepts a row with 60s of life left, so the write is dead on arrival.
        //
        // Nor a live playlist (#424): the broadcast it describes can end and the recording take
        // its videoId within the cache window, and a replay then needs a real `/player` answer.
        //
        // Nor a forced-quality resolve: this cache is quality-agnostic (keyed by videoId alone),
        // so writing a download's forced-High URL into it would have the next ordinary stream at
        // this user's chosen lower quality silently play the wrong itag instead.
        if forced_quality.is_none() && data.stream_client != "rustypipe" && !is_upload && !data.live
        {
            self.db.put_stream(
                video_id,
                &crate::db::CachedStream {
                    url: data.stream_url.clone(),
                    itag: data.itag,
                    expires_at: now + data.expires_in_seconds.max(0),
                    loudness_db: data.loudness_db,
                    is_video: data.is_video,
                    is_episode: data.is_episode,
                    ping_url: data.playback_ping.as_ref().map(|p| p.url.clone()),
                    ping_client: data.playback_ping.as_ref().map(|p| p.client.clone()),
                    watchtime_url: data
                        .playback_ping
                        .as_ref()
                        .and_then(|p| p.watchtime_url.clone()),
                    client: Some(data.stream_client.clone()),
                    artists: data.artists.clone(),
                },
                now,
            );
        }
        Ok(data)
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

/// Whether a row YouTube pairs with its other version should play the music video (#464).
pub(crate) fn wants_video(db: &Db) -> bool {
    db.get_setting("music_videos").as_deref() == Some("true")
        && db.get_setting("videos_first").as_deref() != Some("false")
}

/// Put a row on the version [`wants_video`] picked. False when it is already there or has no other.
pub(crate) fn prefer_version(item: &mut SongItem, video: bool) -> bool {
    item.is_video != video && swap_version(item)
}

/// This window draws music videos with mpv (nativevideo.rs) rather than a `<video>` element.
pub fn native_video() -> bool {
    #[cfg(any(target_os = "linux", windows))]
    return crate::nativevideo::available();
    #[cfg(not(any(target_os = "linux", windows)))]
    false
}

/// The URL to hand mpv for one resolved track: the loopback chunked proxy when it is up, otherwise
/// the googlevideo URL itself. Local files (no scheme) and non-http schemes pass straight through.
///
/// ffmpeg opens a stream with an open-ended `Range: bytes=X-`, which googlevideo throttles to ~2×
/// realtime; the proxy re-issues it as bounded ranges, which are served at full speed, so both the
/// first play and every seek start sooner. audioproxy.rs has the numbers and the kill-switch.
pub(crate) fn mpv_stream_url(data: &PlaybackData) -> String {
    // A user proxy reaches mpv as `http-proxy` (#241), and ffmpeg would send the loopback request
    // through it, and it cannot reach our 127.0.0.1, so audio would go silent. Hand mpv the
    // googlevideo URL instead and let the user's proxy carry it: no chunked proxy, but working
    // playback. Nothing else is lost, because the proxy's own upstream fetch already goes through
    // `http::client()`, which is proxied.
    //
    // A playlist goes direct too, live (#424) or a recording's HLS audio (#802): the chunking proxy
    // serves one byte-range file per registration, and a playlist is text that names other URLs,
    // which mpv has to fetch itself.
    if crate::http::has_proxy() || data.live || player::is_hls(&data.stream_url) {
        return data.stream_url.clone();
    }
    let http = data.stream_url.starts_with("http://") || data.stream_url.starts_with("https://");
    if http {
        if let Some(url) = crate::audioproxy::register(&data.stream_url, &data.headers) {
            return url;
        }
    }
    data.stream_url.clone()
}
