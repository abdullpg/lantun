//! Creating mpv instances and reading what they report.

use super::*;

/// mpv end-file reasons (from `mpv_end_file_reason`).
pub(super) const EOF: i32 = 0;

/// User-facing message for a failed track — raw mpv codes ("Raw(-13)") mean nothing to users.
pub(super) fn friendly_error(e: &libmpv2::Error) -> String {
    use libmpv2::mpv_error;
    match e {
        libmpv2::Error::Loadfile { error } => friendly_error(error),
        libmpv2::Error::Raw(code) => match *code {
            // Not necessarily YouTube: mpv reads from the loopback audio proxy, so this also
            // covers the proxy failing to reach googlevideo. Say only what is known.
            mpv_error::LoadingFailed => {
                "Couldn't load this track. The stream link was refused.".to_owned()
            }
            mpv_error::NothingToPlay => "This stream contains no playable audio".to_owned(),
            mpv_error::UnknownFormat => "Unrecognized audio format".to_owned(),
            mpv_error::AoInitFailed => "Couldn't start audio output".to_owned(),
            other => format!("Playback failed (mpv error {other})"),
        },
        other => format!("Playback failed ({other})"),
    }
}

/// Did this end-file error come from the audio output rather than the stream? Windows reports it
/// after a sleep/resume (WASAPI re-enumerates and the old device is gone), Linux and macOS after a
/// device is unplugged or the sound server restarts.
pub(super) fn is_ao_init_failed(e: &libmpv2::Error) -> bool {
    use libmpv2::mpv_error;
    match e {
        libmpv2::Error::Loadfile { error } => is_ao_init_failed(error),
        libmpv2::Error::Raw(code) => *code == mpv_error::AoInitFailed,
        _ => false,
    }
}

impl Decks {
    pub(super) fn mpv(&self, deck: usize) -> Option<&Arc<Mpv>> {
        if deck == 0 {
            Some(&self.a)
        } else {
            self.b.get()
        }
    }

    pub(super) fn active_mpv(&self) -> &Arc<Mpv> {
        self.mpv(self.active.load(Ordering::SeqCst)).unwrap_or(&self.a)
    }

    pub(super) fn idle_deck(&self) -> usize {
        1 - self.active.load(Ordering::SeqCst)
    }

    pub(super) fn crossfade_secs(&self) -> f64 {
        self.crossfade_ms.load(Ordering::Relaxed) as f64 / 1000.0
    }

    pub(super) fn speed(&self) -> f64 {
        f64::from_bits(self.speed_bits.load(Ordering::Relaxed))
    }
}

/// `gapless-audio` while a file opens: the output is reopened only if this track's format differs.
/// With `yes` throughout, a queue starting on a mono 22 kHz file played everything after it that
/// way. Tracks of one format still join without a gap.
///
/// Except on Windows, where shared-mode WASAPI runs at the device's own format whatever the track
/// is, so reopening would only put a gap between tracks of different formats. Tests take the other
/// platforms' value everywhere.
pub(super) const GAPLESS_OPENING: &str = if cfg!(all(windows, not(test))) { "yes" } else { "weak" };
/// And while it plays: the format is held, because `weak` also reopens the output whenever an
/// effect switched mid-track changes what the chain puts out (the analyzer and the rack go to
/// stereo doubles), which is a gap in the music.
pub(super) const GAPLESS_PLAYING: &str = "yes";

/// Build one mpv instance, configured. Both decks go through here, so a crossfade deck is not a
/// lesser player: same cache, same reconnect options, same log level.
pub(super) fn new_mpv(cache_dir: &str) -> Result<Mpv, Error> {
    // Mirror the Phase-0 spike: create, then set_property (setting some options during the
    // pre-init phase returns PROPERTY_NOT_FOUND on this mpv build).
    let mpv = Mpv::new()?;
    // No picture until the app asks for one (`set_video_visible`). When it does, it goes through
    // the render API to the app's own GL surface: pinned, because left to probe mpv opens a window
    // of its own. `video-timing-offset=0` because otherwise each render call blocks until its
    // frame's display time, and it is made on the app's UI thread. See video.rs.
    mpv.set_property("vid", "no")?;
    // The OSD off: the app has its own seek bar, and mpv otherwise draws its own into the picture
    // on every seek.
    // Best-effort, unlike everything around them: an mpv that refused one of these would otherwise
    // fail the whole player, and the music must never depend on the picture.
    for (key, value) in [
        ("vo", "libmpv"),
        ("hwdec", "auto-safe"),
        ("video-timing-offset", "0"),
        ("osd-level", "0"),
        ("osd-bar", "no"),
    ] {
        if let Err(e) = mpv.set_property(key, value) {
            tracing::warn!(key, error = %e, "mpv refused a video option");
        }
    }
    // The app resolves every URL itself; mpv shelling out to youtube-dl is never right and buries
    // the real failure. A stream that 403s went "Stream ends prematurely" -> ytdl_hook ->
    // "youtube-dl failed: not found" -> "Failed to recognize file format", so the user was told
    // their audio format was wrong when the download had been refused (issue #292).
    mpv.set_property("ytdl", "no")?;
    // What the system mixer calls the stream. mpv's own names are "mpv" and `<media title> - mpv`,
    // and the media title of a proxied stream is the last segment of its loopback URL, so KDE's
    // mixer listed "e09087d13ce71f6d - mpv" (issue #409).
    mpv.set_property("audio-client-name", "Lantun")?;
    mpv.set_property("title", "Lantun")?;
    // As a file opens, then `yes` once it plays ([`GAPLESS_OPENING`], [`GAPLESS_PLAYING`]).
    mpv.set_property("gapless-audio", GAPLESS_OPENING)?;
    // mpv's native Matroska demuxer floors WebM DiscardPadding nanoseconds to Opus samples. For
    // values one nanosecond below a sample boundary (YouTube emits 6,833,333 ns), that leaves one
    // unwanted sample at EOF and an audible pop between otherwise-continuous tracks. FFmpeg's
    // demuxer rounds the padding correctly without altering the stream bytes.
    mpv.set_property("demuxer", "lavf")?;
    // A live broadcast (#424) normally arrives as the one rendition the app picked from its HLS
    // master playlist. When the app hands over the master instead, mpv's default takes the
    // largest rendition, 1080p muxed picture at ~4.5 Mbit/s for a picture that is never decoded.
    mpv.set_property("hls-bitrate", "min")?;
    // Open the appended remote entry while the current track is still playing. `gapless-audio`
    // keeps the output device alive, but on its own does not guarantee that the next HTTP stream
    // and demuxer are ready before the buffered tail reaches the playlist boundary.
    mpv.set_property("prefetch-playlist", "yes")?;
    mpv.set_property("cache", "yes")?;
    mpv.set_property("cache-on-disk", "yes")?;
    // `cache-dir` before mpv 0.36 (Debian 12 ships 0.35.1). Without the fallback an mpv that old
    // has no player at all.
    if mpv.set_property("demuxer-cache-dir", cache_dir).is_err() {
        mpv.set_property("cache-dir", cache_dir)?;
    }
    // The demuxer runs at mpv's browser-sized defaults otherwise: 150 MiB forward and 50 MiB
    // back, per open file, and the gapless lookahead keeps two open across every transition.
    //
    // Note what these bound. `cache-on-disk` is on above, and mpv's manual is explicit that in
    // that mode the payload lives in the cache file and these limits apply to *packet
    // metadata* only, "typically 50 MB per hour of media". So 64 MiB is not "several tracks of
    // audio bytes", it is roughly 80 minutes of media before mpv starts pruning metadata. Big
    // enough that a seek anywhere inside an hour-long mix lands in the cached range once the
    // demuxer has had a head start, which turns those seeks into instant offline ones rather
    // than ones that have to open a fresh HTTP request (issue #188).
    //
    // The *back* buffer is the same size, not mpv's skimpy default. It is what makes a
    // backward seek instant: at the old 8 MiB mpv had long since pruned a position the user
    // had already heard, so scrubbing back forced a fresh network read and an audible stall
    // (the log showed `Enter buffering ... waited 0.76 secs` after a seek into an
    // already-played range). 64 MiB keeps roughly an entire mix, so backward seeks stay
    // offline. It is packet metadata, so the memory cost is the same order as the forward cap.
    mpv.set_property("demuxer-max-bytes", 64 * 1024 * 1024_i64)?;
    mpv.set_property("demuxer-max-back-bytes", 64 * 1024 * 1024_i64)?;
    // mpv enters "buffering" whenever a seek needs the network, and by default resumes only
    // once a full second of audio is buffered (`cache-pause-wait`, default 1). That second is
    // most of the "wait for it to start" after a seek; the connection answers in a fraction of
    // it. Resume on a shorter buffer and let the demuxer keep filling behind playback. mpv
    // still buffers (it pauses if the cache empties and the device underruns), so this shrinks
    // the safety margin to start sooner, it does not remove the guard.
    mpv.set_property("cache-pause-wait", 0.3)?;
    // ffmpeg's HTTP reader retries nothing by default: one dropped connection, one transient
    // error, and the track dies outright (mpv reports end-file with an error, which the app
    // turns into a skip). Seeking in a long stream is where that bites, because a seek past
    // the cached range opens a *fresh* request and gets no second chance. Issue #188.
    //
    // The retries are bounded by `reconnect_delay_max=2`: ffmpeg waits 0 s, 1 s, 3 s... between
    // attempts and gives up once the next wait would pass the max, so a connection that dies at
    // the same byte gets two reconnects and then an error instead of "Will reconnect at ..."
    // forever (issue #188 followup). `reconnect_max_retries` and `reconnect_delay_total_max` only
    // matter if that max is ever raised. They are FFmpeg 7.1+, so the AppImage's 6.1 logs "Could
    // not set AVOption" for both (and for `tls_verify`, which mpv adds itself and which goes
    // unused on the proxy's plain HTTP) and is bounded all the same. An mpv built with libcurl
    // (0.42+) reads HTTP itself, ignores all of these, and gives up after five quick retries.
    // Either way mpv ends the file as a normal EOF, so the app gets TrackEnded, not TrackFailed.
    // `a_connection_dying_at_the_same_byte_ends_the_track` checks this.
    //
    // `short_seek_size=1` disables ffmpeg's "soft-seek" optimization. When a seek lands within
    // `short_seek` bytes of the end of the current response range, the HTTP reader drains the
    // rest of the body instead of issuing a new Range request ("Soft-seeking to offset ... by
    // draining N remaining byte(s)"). `short_seek` is the TLS/TCP stack's `SO_RCVBUF`, and on
    // Windows that reports a huge auto-tuned window, so a past-cache seek into a long
    // googlevideo response - whose initial `Range: bytes=0-` puts the range end at EOF - is
    // classified as "short" and ffmpeg tries to drain the remaining ~120 MB at dial-up speed.
    // Playback then pins at the seek target forever (issue #188). A threshold of 1 forces every
    // real seek to close the connection and open a fresh Range request, which googlevideo
    // answers with a 206.
    mpv.set_property("stream-lavf-o", LAVF_FILE_OPTS)?;
    request_mpv_log(&mpv);
    Ok(mpv)
}

/// ffmpeg's HTTP reader options for one googlevideo file: the reconnect set `new_mpv` explains.
pub(super) const LAVF_FILE_OPTS: &str = "reconnect=1,reconnect_streamed=1,reconnect_on_network_error=1,reconnect_delay_max=2,reconnect_max_retries=6,reconnect_delay_total_max=30,short_seek_size=1";

/// The file-local options of an HLS playlist, a broadcast's (#424) or a recording's (#802).
///
/// `stream-lavf-o` is emptied: googlevideo sends each segment chunked, with no length, so
/// `reconnect_streamed` reads its end as "ends prematurely", re-opens it from byte 0 and plays the
/// tail twice, which the position bar shows as a step back every segment. The hls demuxer retries
/// a failed segment on its own. (An mpv built with libcurl, 0.42 here, fetches over curl and never
/// reads these at all; the AppImage's 0.37 uses ffmpeg's reader, where they bite.)
///
/// `http_persistent=0`: googlevideo answers a segment request on a reused connection with 400, so
/// with ffmpeg's default every segment cost a refused request and a warning in the log before the
/// retry on a new connection got it.
///
/// Per file rather than set on the deck, because a playlist is also reached as a crossfade
/// preload, and the file after it must get the deck's [`LAVF_FILE_OPTS`] back. mpv restores those
/// when the entry ends. Never as a gapless append: see [`Player::can_enqueue`].
pub(super) const HLS_FILE_OPTS: [&str; 2] = ["stream-lavf-o=", "demuxer-lavf-o=http_persistent=0"];

/// Whether `url` is an HLS playlist rather than a file: its path ends in `.m3u8`, which is how
/// googlevideo names every playlist it serves.
pub fn is_hls(url: &str) -> bool {
    url.split(['?', '#']).next().is_some_and(|path| path.ends_with(".m3u8"))
}

/// [`HLS_FILE_OPTS`] for a playlist, nothing for a file.
pub(super) fn hls_opts(url: &str) -> &'static [&'static str] {
    if is_hls(url) {
        &HLS_FILE_OPTS
    } else {
        &[]
    }
}

/// Observe the properties the event loop derives everything from, and run it on its own thread.
pub(super) fn spawn_deck_events(
    mpv: &Arc<Mpv>,
    deck: usize,
    decks: Arc<Decks>,
) -> Result<(), Error> {
    let ev = EventContext::new(mpv.ctx);
    ev.disable_deprecated_events().ok();
    ev.observe_property("time-pos", Format::Double, 0)?;
    ev.observe_property("duration", Format::Double, 1)?;
    ev.observe_property("pause", Format::Flag, 2)?;
    ev.observe_property("idle-active", Format::Flag, 3)?;
    ev.observe_property("path", Format::String, 4)?;
    ev.observe_property("paused-for-cache", Format::Flag, 5)?;
    std::thread::Builder::new()
        .name(format!("mpv-events-{deck}"))
        .spawn(move || event_loop(ev, deck, decks))
        .expect("spawn mpv event thread");
    Ok(())
}

/// The env var that turns mpv's own log on, and the level it is given. mpv's names, so: `no`,
/// `fatal`, `error`, `warn`, `info`, `v`, `debug`, `trace`.
pub(super) const MPV_LOG_ENV: &str = "LIMUSIC_MPV_LOG";

/// Ask mpv for its own log messages, which arrive as [`Event::LogMessage`] and are forwarded into
/// `tracing` by [`event_loop`].
///
/// Deliberately not mpv's `log-file` option. The app's log is the one the diagnostics button
/// collects *and redacts*, and an mpv log holds the full signed googlevideo URL; and a separate
/// file cannot be read against the app's own lines, which is the whole question when a report says
/// "it hung when I seeked". Interleaved and redacted beats complete and unpasteable.
///
/// `warn` by default: the levels that would answer a question like that (`v` shows demuxer seeks,
/// HTTP opens and cache state) run to thousands of lines a minute and have no business in a
/// shipped user's log file. Set [`MPV_LOG_ENV`] for a reproduction run.
///
/// Best-effort: a machine that can't turn the log on still plays music.
pub(super) fn request_mpv_log(mpv: &Mpv) -> bool {
    let level = std::env::var(MPV_LOG_ENV).unwrap_or_else(|_| "warn".to_owned());
    request_mpv_log_at(mpv, &level)
}

/// The half of [`request_mpv_log`] that doesn't read the environment, so a test can name a level.
pub(super) fn request_mpv_log_at(mpv: &Mpv, level: &str) -> bool {
    let Ok(level_c) = std::ffi::CString::new(level) else { return false };
    // SAFETY: `mpv.ctx` is the live handle, and mpv copies the level string during the call.
    let rc = unsafe { libmpv2_sys::mpv_request_log_messages(mpv.ctx.as_ptr(), level_c.as_ptr()) };
    if rc < 0 {
        tracing::warn!(rc, level, "mpv refused this log level ({MPV_LOG_ENV})");
    }
    rc >= 0
}

/// mpv's log line for a PulseAudio stream that is no longer there. When WirePlumber restarts and
/// finds no output yet, PipeWire's PulseAudio server drops the paused stream and tells nobody: mpv
/// believes it is playing, the position never moves, and no error reaches the app.
// shortcut: matches mpv's wording; watch for a frozen position if a new mpv changes it.
pub(super) fn output_dropped(prefix: &str, text: &str) -> bool {
    prefix == "ao/pulse"
        && (text.starts_with("pa_stream_cork() failed")
            || text.starts_with("pa_stream_update_timing_info() failed"))
}

/// Whether a position reported while paused is the sound card's buffer running out, not a move.
/// `time-pos` is what was decoded less what the card still holds, so up to half a second after a
/// pause it steps ahead by that buffer, and playing again takes it back.
pub(super) fn pause_drift(last: f64, pos: f64) -> bool {
    (pos - last).abs() < 1.0
}

pub(super) fn event_loop(mut ev: EventContext, deck: usize, decks: Arc<Decks>) {
    let tx = decks.tx.clone();
    // Only the deck the app is listening to gets to speak. The other one is either silent or
    // fading out under the new track, and its position, duration and end-of-file are not what
    // the app is playing.
    let live = || decks.active.load(Ordering::SeqCst) == deck;
    let mut duration = 0.0f64;
    // The previous `time-pos`, to spot repeat-one going back to the top (`loop_wrapped`).
    let mut last_pos = f64::NAN;
    // A seek since the last tick heard while playing: what is reported next is meant (`pause_drift`).
    let mut sought = false;
    // The file playing is a broadcast (#424). mpv's `duration` for one is the DVR window, which
    // grows a segment at a time, so it is neither a length for the app nor an end to fade at.
    let mut on_air = false;
    // The file playing, for a `Starving` report to name.
    let mut path = String::new();
    let mut starve = starve::Starve::default();
    // Playback state is derived from two properties, never polled: mpv answers `mpv_get_property`
    // synchronously on its core lock, so asking it from the app's async event pump can stall that
    // pump exactly when mpv is busiest (a gapless transition opening the next stream) — and a
    // stalled pump stops draining mpv's events, so track-end is never handled and playback wedges.
    // These arrive as events; nothing has to ask.
    //
    // mpv reports the initial value of an observed property immediately, so both are seeded here
    // before anything is loaded: `pause: false`, `idle-active: true` ⇒ not playing.
    let mut paused = false;
    let mut idle = true;
    let mut playing = false;
    // The last `ao-reload` for a stream the sound server had dropped ([`output_dropped`]).
    let mut reloaded: Option<std::time::Instant> = None;
    loop {
        match ev.wait_event(1.0) {
            Some(Ok(event)) => {
                let out = match event {
                    Event::PropertyChange {
                        name: "time-pos",
                        change: PropertyData::Double(p),
                        ..
                    } => {
                        // The outgoing deck while a manual change's track opens. Its position
                        // belongs to a track the app has already left, and would land in the new
                        // one's progress, resume position and play-count threshold.
                        let leaving = live() && decks.manual_fade_ms.load(Ordering::Acquire) > 0;
                        // Not while paused: mpv reports `time-pos` on a seek too, and a seek
                        // into the last seconds of a paused track must not start the next one.
                        if live() && !paused && !idle && !leaving && !on_air {
                            maybe_crossfade(&decks, deck, p, duration);
                        }
                        if live()
                            && !leaving
                            && decks.loop_file.load(Ordering::Relaxed)
                            && loop_wrapped(last_pos, p, duration)
                        {
                            let _ = tx.send(PlayerEvent::Looped);
                        }
                        let drift = paused && !sought && pause_drift(last_pos, p);
                        if !paused {
                            sought = false;
                        }
                        if !drift {
                            last_pos = p;
                        }
                        (!leaving && !drift).then_some(PlayerEvent::Position(p))
                    }
                    Event::Seek => {
                        sought = true;
                        None
                    }
                    Event::PropertyChange {
                        name: "duration",
                        change: PropertyData::Double(d),
                        ..
                    } if !on_air => {
                        duration = d;
                        Some(PlayerEvent::Duration(d))
                    }
                    Event::PropertyChange {
                        name: "path", change: PropertyData::Str(p), ..
                    } => {
                        on_air = decks.live_url.lock().unwrap().as_deref() == Some(p);
                        p.clone_into(&mut path);
                        None
                    }
                    // A load, a seek, or a gapless start: the buffering that follows is expected.
                    // Also where a seek mpv did on its own (repeat-one) and the next file of the
                    // playlist show up, after which the retuned effects have to be stored again.
                    // Ahead of the new file's first audio, which is when mpv decides whether the
                    // output can stay as it is.
                    Event::StartFile => {
                        set_gapless(&decks, deck, GAPLESS_OPENING);
                        // Also ahead of the new file's graph: store what was retuned live, so
                        // that graph is built right and nothing running has to be rebuilt.
                        settle_rack(&decks, deck);
                        None
                    }
                    Event::PlaybackRestart => {
                        set_gapless(&decks, deck, GAPLESS_PLAYING);
                        starve.restart(std::time::Instant::now());
                        playback_restarted(&decks, deck);
                        None
                    }
                    Event::PropertyChange {
                        name: "paused-for-cache",
                        change: PropertyData::Flag(true),
                        ..
                    } if starve.dry(std::time::Instant::now()) && !on_air => {
                        Some(PlayerEvent::Starving(path.clone()))
                    }
                    Event::PropertyChange {
                        name: "pause", change: PropertyData::Flag(p), ..
                    } => {
                        let changed = p != paused;
                        paused = p;
                        changed.then_some(PlayerEvent::Paused(p))
                    }
                    Event::PropertyChange {
                        name: "idle-active",
                        change: PropertyData::Flag(i),
                        ..
                    } => {
                        idle = i;
                        None
                    }
                    // mpv's own log, at whatever level `request_mpv_log` asked for. Its `prefix`
                    // is the subsystem ("mkv", "ffmpeg/demuxer", "cplayer"), which is the part
                    // that says where a stall is.
                    Event::LogMessage { prefix, level, text, .. } => {
                        let text = text.trim_end();
                        // Asked of mpv, not read from `paused`: this message comes before the
                        // unpause it belongs to. Only while playing, so nothing opens an output
                        // the user has paused. The gap is for a server that drops the new one too.
                        if output_dropped(prefix, text)
                            && reloaded.is_none_or(|t| t.elapsed() > Duration::from_secs(2))
                        {
                            if let Some(mpv) = decks.mpv(deck) {
                                if !mpv.get_property::<bool>("pause").unwrap_or(true) {
                                    tracing::warn!(deck, "sound stream gone, opening a new one");
                                    let _ = mpv.command("ao-reload", &[]);
                                    reloaded = Some(std::time::Instant::now());
                                }
                            }
                        }
                        // Everything below `warn` lands at `info`, not `debug`: the app's default
                        // filter is `info`, so a `debug!` here would be silently dropped and
                        // setting `LIMUSIC_MPV_LOG` would appear to do nothing. mpv only sends
                        // these levels when that variable asked for them, so they are never noise.
                        match level {
                            "fatal" | "error" => {
                                tracing::error!(target: "mpv", "[{prefix}] {text}")
                            }
                            "warn" => tracing::warn!(target: "mpv", "[{prefix}] {text}"),
                            _ => tracing::info!(target: "mpv", "[{prefix}] {text}"),
                        }
                        None
                    }
                    // The idle deck has its file open, so the fade has something to bring up.
                    // A cancelled preload gets here too (mpv delivers the event before the
                    // `stop`), which is what the generation check is for.
                    Event::FileLoaded => {
                        // A new file, so the old one's end is not this one's: a skip from a
                        // track's last seconds under repeat-one is not a wrap. Looping is a seek
                        // inside mpv and never loads the file again.
                        last_pos = f64::NAN;
                        let preload_due = !live()
                            && decks.preload_armed.load(Ordering::SeqCst)
                                == decks.preload_gen.load(Ordering::SeqCst);
                        // A manual change is armed: the file the user asked for is open, so the
                        // overlap starts now. `preloaded` stays unset so `maybe_crossfade`, on
                        // another thread, cannot start a second fade of the same pair, and
                        // `video::file_loaded` is skipped because `load_overlapping` already
                        // recorded this deck's file and the swap adds its picture.
                        let armed = if preload_due {
                            decks.manual_fade_ms.load(Ordering::Acquire)
                        } else {
                            0
                        };
                        if armed > 0 {
                            start_manual_fade(&decks, deck, armed);
                        } else {
                            video::file_loaded(&decks, deck);
                            if preload_due {
                                decks.preloaded.store(true, Ordering::Release);
                            }
                        }
                        None
                    }
                    Event::EndFile(reason) => match reason as i32 {
                        // A manual change is under way and the app already moved on: advancing
                        // here would skip the track the user picked.
                        EOF if live() && decks.manual_fade_ms.load(Ordering::Acquire) > 0 => None,
                        EOF => Some(PlayerEvent::TrackEnded),
                        // STOP/QUIT/REDIRECT are deliberate (loadfile replace, shutdown) — ignore.
                        // ERROR never reaches this arm: libmpv2 surfaces end-file-with-error as
                        // Err from wait_event (see below).
                        _ => None,
                    },
                    _ => None,
                };
                if let Some(e) = out {
                    // Receiver dropped ⇒ player gone ⇒ stop the thread. A crossfade sends its own
                    // `TrackEnded` when the overlap *starts*, so the outgoing deck's real one a few
                    // seconds later is dropped here rather than advancing the queue twice.
                    if live() && tx.send(e).is_err() {
                        break;
                    }
                }
                // A gapless advance never touches either property, so no spurious stop/start is
                // emitted between tracks.
                let now = !paused && !idle;
                if now != playing {
                    playing = now;
                    if live() && tx.send(PlayerEvent::Playing(now)).is_err() {
                        break;
                    }
                }
            }
            Some(Err(e)) => {
                // libmpv2 routes MPV_EVENT_END_FILE with an error (dead URL, 403, bad format)
                // through here instead of Event::EndFile — in our usage (no async get/set/command
                // replies) an Err from wait_event *is* a failed track.
                if !live() {
                    // Not every silent deck is a preload: `start_crossfade` flips `active` to the
                    // incoming deck the moment an overlap starts, so for the length of the fade
                    // the deck going *out* is the one that isn't live. Its stream dying there is
                    // the end of a track the user already heard, and reporting it as a lookahead
                    // failure would clear the *next* track's preload and evict its cached URL.
                    // A preload can't be the one erroring here: one arriving mid-fade is held in
                    // `pending` until `finish_fade`, which clears `fading` before it is loaded.
                    if decks.fading.load(Ordering::Acquire) {
                        tracing::warn!(deck, error = %friendly_error(&e), "outgoing track died mid-fade");
                        continue;
                    }
                    // A manual change's track died before it was heard. Not a lookahead failure:
                    // the app has already moved to it, so report it as the failed track it is.
                    if decks.manual_fade_ms.swap(0, Ordering::AcqRel) > 0 {
                        tracing::warn!(deck, error = %friendly_error(&e), "manual crossfade track failed");
                        decks.preloaded.store(false, Ordering::Release);
                        let _ = tx.send(PlayerEvent::TrackFailed(friendly_error(&e)));
                        continue;
                    }
                    // The preload died before anyone heard it. Reporting it would skip the track
                    // that is actually playing; dropping the preload instead means this track
                    // reaches its own end normally and the app loads the next one explicitly
                    // (`state::on_track_ended` asks `is_idle` for exactly this case). It is still
                    // reported, as its own event, so the dead URL is evicted from the cache. `let _`,
                    // not `break`: this loop is what the playing track depends on.
                    tracing::warn!(deck, error = %friendly_error(&e), "crossfade preload failed");
                    decks.preloaded.store(false, Ordering::Release);
                    let _ = tx.send(PlayerEvent::LookaheadFailed(friendly_error(&e)));
                    continue;
                }
                let ev = if is_ao_init_failed(&e) {
                    PlayerEvent::AudioDeviceLost
                } else {
                    PlayerEvent::TrackFailed(friendly_error(&e))
                };
                if tx.send(ev).is_err() {
                    break;
                }
            }
            None => {}
        }
    }
}

pub(super) fn set_gapless(decks: &Decks, deck: usize, value: &str) {
    let Some(mpv) = decks.mpv(deck) else { return };
    // `no` was asked for (a render that wants a fresh output per file): not ours to overwrite.
    if mpv.get_property::<String>("gapless-audio").is_ok_and(|v| v == "no") {
        return;
    }
    if let Err(e) = mpv.set_property("gapless-audio", value) {
        tracing::warn!(error = %e, value, "mpv refused gapless-audio");
    }
}

/// A file started or a seek landed, either of which can have rebuilt the graph from the stored
/// `af`. A retuned gain alone is just sent again, which costs no rebuild; under repeat-one it is
/// stored, or every pass would open at the old level.
pub(super) fn playback_restarted(decks: &Decks, deck: usize) {
    {
        let af = decks.af.lock().unwrap();
        if !af.retuned[deck] && af.gain_retuned[deck] && !decks.loop_file.load(Ordering::Relaxed) {
            if let Some(mpv) = decks.mpv(deck) {
                let _ = send_gain(mpv, af.gain[deck]);
            }
            return;
        }
    }
    settle_rack(decks, deck);
}
