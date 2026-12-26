//! Forwarding the player's events to the app state and the UI.

use super::*;

impl PositionThrottle {
    pub(crate) fn new() -> Self {
        Self {
            last_emit: std::time::Instant::now() - std::time::Duration::from_secs(1),
            last_pos: f64::NAN,
        }
    }
    pub(crate) fn should_emit(&mut self, pos: f64, now: std::time::Instant) -> bool {
        let dt = now.duration_since(self.last_emit);
        // A jump is any move that couldn't be normal playback since the last emit (+0.75s slack).
        let jumped =
            self.last_pos.is_nan() || (pos - self.last_pos).abs() > dt.as_secs_f64() + 0.75;
        if jumped || dt >= std::time::Duration::from_millis(250) {
            self.last_emit = now;
            self.last_pos = pos;
            return true;
        }
        false
    }
}

pub(crate) fn spawn_event_pump(
    state: Arc<AppState>,
    app: tauri::AppHandle,
    mut events: tokio::sync::mpsc::UnboundedReceiver<PlayerEvent>,
) {
    tauri::async_runtime::spawn(async move {
        let mut throttle = PositionThrottle::new();
        while let Some(ev) = events.recv().await {
            match ev {
                // The windows are already on the track being loaded (`announce_loading`): whatever
                // mpv still says is about the one before it.
                PlayerEvent::Position(_)
                | PlayerEvent::Duration(_)
                | PlayerEvent::Playing(false)
                    if state.current_loading() => {}
                PlayerEvent::Position(p) => {
                    // Quiet while the windows show another linked device's playback.
                    if throttle.should_emit(p, std::time::Instant::now()) && !state.showing_remote()
                    {
                        let _ = app.emit("position", serde_json::json!({ "position": p }));
                    }
                    state.on_position(p).await;
                }
                PlayerEvent::Duration(d) => {
                    if !state.showing_remote() {
                        let _ = app.emit("duration", serde_json::json!({ "duration": d }));
                    }
                    state.on_duration(d).await;
                }
                PlayerEvent::Playing(playing) => {
                    let remote = state.showing_remote();
                    if !remote {
                        let _ =
                            app.emit("playback-state", if playing { "playing" } else { "paused" });
                    }
                    if !playing {
                        state.flush_position(); // persist exact resume position on pause
                        if !remote {
                            let _ = app.emit(
                                "position",
                                serde_json::json!({ "position": state.current_position() }),
                            );
                        }
                    }
                    state.media_set_playing(playing);
                    // Playing here ends showing another linked device; pausing may start it.
                    state.link_remote_refresh().await;
                    // Keep the tray's toggle label honest — this arm is the same chokepoint
                    // MPRIS uses, so tray state can't drift from media-key state.
                    tray::set_playing(&app, playing);
                }
                // Listen Together host: broadcast a pause/resume. Not from `Playing`, which also
                // flips when a track runs out, and that arrives here after the next track was
                // announced (`on_track_ended` loads it on this pump), with the old track's end as
                // the position. Guests then seek the new track to it, past the end of a shorter one.
                PlayerEvent::Paused(paused) => state.lt_on_play_state(!paused).await,
                PlayerEvent::TrackEnded => {
                    state.on_track_ended().await;
                }
                PlayerEvent::Looped => state.on_looped().await,
                PlayerEvent::TrackFailed(msg) => {
                    // The track died (dead/403 URL etc). on_track_failed records a WEB_REMIX 403
                    // (context/06 §2), evicts the poisoned cache, and retries the track once via
                    // the fallback clients — only toast the error if it gave up and advanced.
                    //
                    // Read the client before the retry: it advances the queue when it gives up,
                    // and which client served the dead URL is the one fact a bug report has to
                    // carry. Nobody can read the log on Windows (no console, no log file), so it
                    // goes in the message the user can see and copy. Issue #71.
                    let client = state.current_stream_client().await;
                    tracing::warn!(error = %msg, client = ?client, "track failed");
                    if !state.on_track_failed().await {
                        let msg = match client {
                            Some(c) => format!("{msg} ({c})"),
                            None => msg,
                        };
                        let _ = app.emit("playback-error", serde_json::json!({ "message": msg }));
                    }
                }
                PlayerEvent::AudioDeviceLost => {
                    tracing::warn!("audio device unavailable, holding the queue where it is");
                    state.on_audio_device_lost().await;
                    let _ = app.emit(
                        "playback-error",
                        serde_json::json!({
                            "code": "audio_device_lost",
                            "message": "Your audio device is unavailable. Press play once it's back."
                        }),
                    );
                }
                PlayerEvent::LookaheadFailed(msg) => {
                    // No toast: the user is still hearing the current track and nothing they can
                    // see has gone wrong. The only thing owed is the eviction.
                    tracing::warn!(error = %msg, "lookahead preload failed");
                    state.on_lookahead_failed().await;
                }
                PlayerEvent::VideoFailed(audio) => state.on_video_failed(&audio).await,
                PlayerEvent::Starving(path) => state.on_starving(&path).await,
                PlayerEvent::Error(msg) => {
                    tracing::error!(error = %msg, "player error");
                    let _ = app.emit("playback-error", serde_json::json!({ "message": msg }));
                }
            }
        }
    });
}
