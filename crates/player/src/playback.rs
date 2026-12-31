//! Loading, queueing the next file, play, pause, seek and volume.

use super::*;

impl Player {
    /// Create a player with a disk audio cache under `cache_dir` (the audio-bytes tier, context/14).
    pub fn new(cache_dir: &str) -> Result<Self, Error> {
        // libmpv requires LC_NUMERIC=="C" to parse internal option values; Tauri/GTK's init
        // resets the process locale from the system locale first, which makes mpv_create()
        // return null (ponytail: locale reset only, revisit if other LC_* categories start
        // tripping mpv too).
        //
        // Here and not in `new_mpv`: the crossfade deck is built lazily, on whatever thread a
        // lookahead happened to land on, and `setlocale` is not thread-safe. By then this has
        // already run, on the thread that builds the player. Once per process: a second player
        // (the Recap's preview) is built on a worker thread while the first one's mpv is running.
        static LOCALE: std::sync::Once = std::sync::Once::new();
        LOCALE.call_once(|| unsafe {
            libc::setlocale(libc::LC_NUMERIC, c"C".as_ptr());
        });
        let a = Arc::new(new_mpv(cache_dir)?);
        let (tx, rx) = unbounded_channel();
        let decks = Arc::new(Decks {
            af: Mutex::new(AudioFilters {
                gain: [None; 2],
                speed: 1.0,
                semitones: 0,
                reverb: Reverb::default(),
                rack: Arc::default(),
                retuned: [false; 2],
                gain_retuned: [false; 2],
                meters: false,
                viz: false,
                viz_fine: false,
                vocal_cut: false,
            }),
            speed_bits: AtomicU64::new(1.0_f64.to_bits()),
            a: a.clone(),
            b: OnceLock::new(),
            active: AtomicUsize::new(0),
            crossfade_ms: AtomicU64::new(0),
            manual_fade_ms: AtomicU64::new(0),
            manual_fade_rewind: AtomicU64::new(0f64.to_bits()),
            manual_fade_paused: AtomicBool::new(false),
            manual_fade_url: Mutex::new(None),
            volume: AtomicI64::new(100),
            preloaded: AtomicBool::new(false),
            preload_gen: AtomicU64::new(0),
            preload_armed: AtomicU64::new(0),
            next_gain: Mutex::new(None),
            fading: AtomicBool::new(false),
            fade_gen: AtomicU64::new(0),
            pending: Mutex::new(None),
            loop_file: AtomicBool::new(false),
            live_url: Mutex::new(None),
            cache_dir: cache_dir.to_owned(),
            afir_normalization: OnceLock::new(),
            viz_ok: OnceLock::new(),
            loud_ok: OnceLock::new(),
            probed: Mutex::default(),
            tx,
            videos: Mutex::new(video::Videos::default()),
            video_visible: AtomicBool::new(false),
            on_new_deck: OnceLock::new(),
            wid: AtomicI64::new(0),
        });
        spawn_deck_events(&a, 0, decks.clone())?;
        Ok(Player { decks, events: Some(rx) })
    }

    /// The deck the app is hearing. Every command below acts on this one.
    pub(super) fn mpv(&self) -> &Arc<Mpv> {
        self.decks.active_mpv()
    }

    /// The other deck, built on first use (crossfade is off for most people, and an unused mpv
    /// instance is still an mpv instance).
    pub(super) fn idle_mpv(&self) -> Result<Arc<Mpv>, Error> {
        let deck = self.decks.idle_deck();
        if let Some(m) = self.decks.mpv(deck) {
            return Ok(m.clone());
        }
        let m = Arc::new(new_mpv(&self.decks.cache_dir)?);
        let wid = self.decks.wid.load(Ordering::SeqCst);
        if wid != 0 {
            // Safe to carry on without it: a refused `wid` leaves the render API output, which
            // has no context here and so shows nothing, rather than a window of mpv's own.
            if let Err(e) = video::embed(&m, wid) {
                tracing::warn!(error = %e, "video: the crossfade deck refused the video window");
            }
        }
        spawn_deck_events(&m, deck, self.decks.clone())?;
        let _ = self.decks.b.set(m);
        if let Some(wake) = self.decks.on_new_deck.get() {
            wake();
        }
        Ok(self.decks.b.get().expect("deck b just set").clone())
    }

    /// Take the event receiver (once).
    pub fn take_events(&mut self) -> Option<UnboundedReceiver<PlayerEvent>> {
        self.events.take()
    }

    /// Load and play a fresh URL, replacing the playlist. context/14.
    ///
    /// `start` lands playback at that position in seconds from the first sample, via `loadfile`'s
    /// `start=` option. It exists because a `seek` issued right after `loadfile` is *not* queued by
    /// mpv: the file isn't loaded yet, the command fails with `MPV_ERROR_COMMAND`, and a caller that
    /// ignores the error (as `state::start_current` did) silently plays from 0 instead of the
    /// requested position, so every resume and every failed-track retry restarted at the top
    /// (issue #188). `start=` is applied as part of the load, so there is no window to lose it.
    ///
    /// `live` is an HLS playlist of a broadcast on air (#424): it starts at the live edge, and
    /// it gets the playlist options ([`HLS_FILE_OPTS`]) whatever its URL looks like. A recording's
    /// playlist gets them from [`is_hls`].
    pub fn load(
        &self,
        url: &str,
        headers: &HashMap<String, String>,
        gain_db: Option<f64>,
        start: Option<f64>,
        live: bool,
    ) -> Result<(), Error> {
        self.load_with(url, headers, gain_db, start, live, &[])
    }

    /// [`Self::load`] for a WAV served over HTTP while it is still being written (karaoke's
    /// instrumental of the song that is playing). The header says everything ffmpeg needs, so
    /// its stream probe is skipped: that probe reads seconds of audio from the start of the file
    /// before mpv seeks to `start`, and the start of such a file may be the last part written.
    /// No seekable cache either: what mpv read before the seek may be silence standing in for a
    /// part not written yet, and a later seek back must ask the server again rather than replay it.
    pub fn load_wav_stream(
        &self,
        url: &str,
        gain_db: Option<f64>,
        start: Option<f64>,
    ) -> Result<(), Error> {
        let opts = ["demuxer-lavf-probe-info=no", "demuxer-seekable-cache=no"];
        self.load_with(url, &HashMap::new(), gain_db, start, false, &opts)
    }

    /// [`Self::load`] for a track the user chose, which fades in over the one playing when
    /// crossfade is on instead of cutting it. Returns whether it is fading: the overlap starts
    /// once the new file is open, and until then the old track plays on.
    ///
    /// Only for a change to another track. A reload of the same song (karaoke on or off, the
    /// song/video switch) would overlap the song with itself, a fraction of a second behind, so
    /// those call [`Self::load`]. A broadcast (`live`, #424) has no track position to fade at and
    /// always takes the plain load. A skip that lands mid-fade ends that fade first, so it still
    /// fades from whatever is playing.
    pub fn load_fading(
        &self,
        url: &str,
        headers: &HashMap<String, String>,
        gain_db: Option<f64>,
        start: Option<f64>,
        live: bool,
    ) -> Result<bool, Error> {
        if live {
            return self.load(url, headers, gain_db, start, true).map(|()| false);
        }
        if self.wants_manual_fade() {
            self.settle_fade();
        }
        if let Some(fade) = self.manual_fade_len() {
            match self.load_overlapping(url, headers, gain_db, start, fade) {
                Ok(()) => return Ok(true),
                Err(e) => {
                    tracing::warn!(error = %e, "manual crossfade failed, switching tracks directly")
                }
            }
        }
        self.load(url, headers, gain_db, start, false).map(|()| false)
    }

    pub(super) fn load_with(
        &self,
        url: &str,
        headers: &HashMap<String, String>,
        gain_db: Option<f64>,
        start: Option<f64>,
        live: bool,
        file_opts: &[&str],
    ) -> Result<(), Error> {
        // Whatever was queued up on the other deck is not what the user asked for. Cut a fade
        // in progress too: a skip during the last seconds of a track should not leave the old one
        // still fading under the new one.
        self.drop_preload(true);
        // A paused outgoing file blips if the caller's play() unpauses it before mpv has unloaded
        // it (issue #306). `loadfile replace` and `stop` only set a flag: mpv's core thread tears
        // the file down later, and calls made back to back all run before it gets the chance, so
        // `pause=false` used to land on the old file every time. Stop it and wait until mpv has
        // really let go: `path` goes unavailable only after the teardown, which flushes the audio
        // output. (`idle-active` can't say this, it flips the moment `stop` is issued.) Playing
        // track changes are left alone, the old track is audible there anyway.
        // ponytail: a bounded poll, a few ms in practice. The bound is generous on purpose: 50 ms
        // ran out on a loaded CI runner, which is the blip back on a slow machine. Wait on the
        // deck's EndFile event if even this turns out too short.
        if self.mpv().get_property::<bool>("pause").unwrap_or(false) {
            self.mpv().command("stop", &[])?;
            let deadline = std::time::Instant::now() + Duration::from_millis(500);
            while self.mpv().get_property::<String>("path").is_ok()
                && std::time::Instant::now() < deadline
            {
                std::thread::sleep(Duration::from_millis(1));
            }
        }
        self.apply_headers(headers)?;
        self.store_gain(gain_db)?;
        *self.decks.live_url.lock().unwrap() = live.then(|| url.to_owned());
        // A broadcast always starts at its live edge: a resume point or a host's position is a
        // track position, and as an offset into the DVR window it lands hours behind (#424).
        let start = start.filter(|_| !live);
        let hls = if live { &HLS_FILE_OPTS[..] } else { hls_opts(url) };
        let opts: Vec<&str> = file_opts.iter().chain(hls).copied().collect();
        let args = loadfile_args(url, start, &opts, loadfile_has_index(self.mpv()));
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        self.mpv().command("loadfile", &refs)?;
        Ok(())
    }

    /// Whether this change should overlap at all: crossfade is on, and there is a track playing
    /// to fade out of. Asked under the swap lock: a fade that is just starting has already moved to
    /// the incoming deck but not unpaused it yet, and a skip landing there took it for a paused
    /// player and cut.
    pub fn wants_manual_fade(&self) -> bool {
        let _swap = self.decks.pending.lock().unwrap();
        self.decks.crossfade_ms.load(Ordering::Relaxed) > 0
            && !self.is_idle()
            && !self.mpv().get_property::<bool>("pause").unwrap_or(true)
    }

    /// Whether [`Self::enqueue`] can take `url`. Not an HLS playlist while crossfade is off: the
    /// appended entry is opened early by `prefetch-playlist`, with the options of the file playing
    /// then, so a playlist would get [`LAVF_FILE_OPTS`] whatever its own say, and on an mpv that
    /// reads HTTP through ffmpeg (the AppImage's 0.37) every segment end logged "Will reconnect"
    /// (#802). Loaded on its own turn instead, it keeps [`HLS_FILE_OPTS`]. A crossfade preload is
    /// such a load, on the other deck. The reverse, a file appended behind a playlist, opens with
    /// the playlist's options, which only drops ffmpeg's reconnects, and a file reaches mpv through
    /// the chunking proxy, which does its own.
    pub fn can_enqueue(&self, url: &str) -> bool {
        self.decks.crossfade_ms.load(Ordering::Relaxed) > 0 || !is_hls(url)
    }

    /// Append the next track for a gapless transition (the 1-track lookahead). context/14.
    ///
    /// Note: mpv's `http-header-fields`/`user-agent` are global properties, so appended tracks
    /// inherit the currently-set headers. Phase 1 direct-URL clients need no per-track cookies,
    /// so this is fine; per-track header divergence is a Phase 2+ concern (WEB_REMIX `&pot=`).
    pub fn enqueue(&self, url: &str) -> Result<(), Error> {
        if self.decks.crossfade_ms.load(Ordering::Relaxed) == 0 {
            self.mpv().command("loadfile", &[&quoted(url), "append"])?;
            return Ok(());
        }
        // Crossfading needs the next track on the *other* deck: an appended playlist entry can
        // only ever start once this one has stopped, which is the opposite of an overlap.
        //
        // Under the lock, because the end of a fade clears `fading` and takes `pending` under the
        // same one. Either this hands the URL over and the ramp thread picks it up, or the fade
        // has already finished and it is preloaded here; never neither. `start_crossfade` raises
        // `fading` and drops the arm under it too, so the handoff from an armed change to a running
        // fade has no moment where neither flag holds a lookahead back.
        let mut pending = self.decks.pending.lock().unwrap();
        if self.decks.fading.load(Ordering::Acquire) {
            *pending = Some(url.to_owned());
            return Ok(());
        }
        // A manual change's own track is opening on the idle deck. Loading over it would play
        // the song after the one the user asked for; the ramp thread takes this instead.
        if self.decks.manual_fade_ms.load(Ordering::Acquire) > 0 {
            *pending = Some(url.to_owned());
            return Ok(());
        }
        let idle = self.idle_mpv()?;
        preload(&self.decks, &idle, url)
    }

    /// Forget the track waiting on the idle deck. A no-op without crossfading, where the lookahead
    /// lives in mpv's own playlist and `playlist-clear` is what drops it.
    ///
    /// `cut_fade` also stops a fade-out in progress. Off for a queue edit (the transition the user
    /// is hearing is not what changed), on for an explicit load. Off leaves a manual change that is
    /// still opening alone too: the app has already moved its queue to that track.
    pub(super) fn drop_preload(&self, cut_fade: bool) {
        *self.decks.pending.lock().unwrap() = None;
        // Dropping the arm here would leave the track the user picked silent on the idle deck while
        // the app plays something else, and the generation has to survive as well or the
        // `FileLoaded` the arm waits on is no longer recognised as an armed load.
        if !cut_fade && self.decks.manual_fade_ms.load(Ordering::Acquire) > 0 {
            return;
        }
        // Before anything else: a `loadfile` still in flight must not publish itself after this.
        self.decks.preload_gen.fetch_add(1, Ordering::SeqCst);
        // A manual change's track waiting here goes with it: whoever dropped this is moving on.
        let armed = self.decks.manual_fade_ms.swap(0, Ordering::AcqRel) > 0;
        *self.decks.manual_fade_url.lock().unwrap() = None;
        self.decks.manual_fade_paused.store(false, Ordering::Release);
        if cut_fade {
            self.cancel_fade();
        }
        // `armed` covers the window before `preloaded` is set, when a file is already on its way.
        if self.decks.preloaded.swap(false, Ordering::AcqRel) || armed {
            if let Some(m) = self.decks.mpv(self.decks.idle_deck()) {
                let _ = m.command("stop", &[]);
            }
        }
    }

    /// Clear the mpv playlist (e.g. when the user jumps to a new track).
    pub fn clear_playlist(&self) -> Result<(), Error> {
        self.mpv().command("playlist-clear", &[])?;
        self.drop_preload(false);
        Ok(())
    }

    /// Stop playback outright and empty the playlist: mpv goes idle and stays there.
    ///
    /// Not [`Self::clear_playlist`], which keeps the entry mpv is on. This exists for the audio
    /// device disappearing under a loaded file: mpv ends that file with an error and, with no
    /// `keep-open` and `prefetch-playlist` on, walks straight into the appended gapless lookahead
    /// (already open) and tries it too. By the time the app hears about the failure that next
    /// entry is the current one, so `playlist-clear` would leave it playing, which is a track the
    /// user never asked for starting by itself. Issue #267.
    pub fn stop(&self) -> Result<(), Error> {
        self.drop_preload(true);
        self.mpv().command("stop", &[])?;
        Ok(())
    }

    /// True when mpv has nothing loaded (playlist exhausted or the last load failed). The
    /// orchestrator uses this after a track ends/fails to tell "gaplessly advanced into the
    /// lookahead" apart from "stalled — load the next track explicitly".
    pub fn is_idle(&self) -> bool {
        self.mpv().get_property::<bool>("idle-active").unwrap_or(true)
    }

    /// The file the deck being heard is playing, exactly as it was handed to mpv.
    pub fn path(&self) -> Option<String> {
        self.mpv().get_property::<String>("path").ok()
    }

    /// True when mpv is currently paused.
    pub fn is_paused(&self) -> bool {
        self.mpv().get_property::<bool>("pause").unwrap_or(false)
    }

    pub fn play(&self) -> Result<(), Error> {
        // Under the swap lock, like `pause` and `toggle`: see `start_crossfade`.
        let _swap = self.decks.pending.lock().unwrap();
        self.mpv().set_property("pause", false)?;
        self.note_manual_fade_pause();
        Ok(())
    }

    /// Pause. Cancels a fade first: `active` swaps to the incoming deck the moment an overlap
    /// starts, so pausing only that one would leave the previous track playing out underneath the
    /// silence for the rest of the fade. Every pause in the app comes through here, media keys and
    /// MPRIS included.
    pub fn pause(&self) -> Result<(), Error> {
        let _swap = self.decks.pending.lock().unwrap();
        self.cancel_fade();
        self.mpv().set_property("pause", true)?;
        self.note_manual_fade_pause();
        Ok(())
    }

    /// Play/pause. Same reason as [`Self::pause`]: only one deck would answer the cycle. (A fade
    /// can't be running while paused, so this is a no-op on the way back up.)
    pub fn toggle(&self) -> Result<(), Error> {
        let _swap = self.decks.pending.lock().unwrap();
        self.cancel_fade();
        self.mpv().command("cycle", &["pause"])?;
        self.note_manual_fade_pause();
        Ok(())
    }

    /// Loop the current file seamlessly (repeat-one). mpv restarts the file at EOF *without*
    /// emitting end-file, so the queue logic upstream never advances while this is on — by design.
    pub fn set_loop_file(&self, on: bool) -> Result<(), Error> {
        // Under the swap lock, which `start_crossfade` flips the active deck and writes this same
        // property under: without it a toggle landing mid-swap was applied to the deck being faded
        // out and lost.
        let _swap = self.decks.pending.lock().unwrap();
        self.decks.loop_file.store(on, Ordering::Relaxed);
        set_deck_loop_file(self.mpv(), on)
    }

    /// Absolute seek in seconds.
    ///
    /// Logged, with the end of mpv's cached range, because that one number splits the two kinds of
    /// seek: inside the cache it is instant and never touches the network, past it mpv has to open
    /// a *fresh* HTTP request for the new offset. A report that says "seeking hangs" is answered by
    /// which of those it was, and nothing used to record it. Issue #188.
    /// The file playing is the broadcast `load` was told about (#424). By `path`, like the event
    /// thread's `on_air`: the lookahead that follows a track is never live.
    pub(super) fn on_air(&self) -> bool {
        let live = self.decks.live_url.lock().unwrap();
        live.is_some() && self.mpv().get_property::<String>("path").ok() == *live
    }

    pub fn seek(&self, position_secs: f64) -> Result<(), Error> {
        // A broadcast's timeline is its DVR window, not a track (#424): a position from the UI,
        // a media key or a Listen Together host means nothing in it.
        if self.on_air() {
            return Ok(());
        }
        // Scrubbing is aimed at the track that is playing, which during an overlap is the
        // incoming deck. The outgoing one has nothing to do with the new position.
        self.cancel_fade();
        // `demuxer-cache-time` is the *end* of the cached range, so this only catches a forward
        // seek past it. A backward seek can need the network too (mpv prunes behind the reader);
        // the mpv log is what says which, when `LIMUSIC_MPV_LOG` is on.
        let cached_to = self.mpv().get_property::<f64>("demuxer-cache-time").ok();
        let past_cache_end = cached_to.map_or(true, |c| position_secs > c);
        tracing::info!(to = position_secs, cached_to, past_cache_end, "seek");
        settle_rack(&self.decks, self.decks.active.load(Ordering::SeqCst));
        // A track that faded in still carries [`skip_lead`], which a seek would arm again: aimed at
        // a quiet passage, it dropped everything up to the next sound.
        if self.mpv().get_property::<String>("af").is_ok_and(|af| af.contains("@lead")) {
            let _ = self.mpv().command("af", &["remove", "@lead"]);
        }
        self.mpv().command("seek", &[&position_secs.to_string(), "absolute"])?;
        Ok(())
    }

    /// Set output volume (0–100). The slider percent is perceptual, not mpv's raw scale:
    /// mpv cubes its `volume` property (gain = (v/100)³), which makes a 10-step drag near
    /// the bottom jump ~18 dB while the same drag near the top moves ~3 dB. Map the percent
    /// onto a 60 dB loudness range instead (see [`perceptual_to_mpv`]), so steps stay roughly
    /// the same size and the bottom of the slider is actually quiet rather than just near-floor.
    pub fn set_volume(&self, volume: i64) -> Result<(), Error> {
        // Under the swap lock, which `start_crossfade` raises `fading` under and `finish_fade`
        // reads the volume and clears it under.
        let _swap = self.decks.pending.lock().unwrap();
        // Mid-fade the decks' levels are the ramp's: the incoming one is live but still quiet, and
        // writing the full level to it was heard as a jump. The ramp picks the new value up within a
        // step, and `finish_fade` leaves it on the deck.
        if !self.decks.fading.load(Ordering::Acquire) {
            self.mpv().set_property("volume", perceptual_to_mpv(volume))?;
        }
        // Remembered because a crossfade scales it on both decks, and because the deck that
        // fades in is not the one this was last set on.
        self.decks.volume.store(volume, Ordering::Relaxed);
        Ok(())
    }

    /// Current volume level (0-100).
    pub fn volume(&self) -> i64 {
        self.decks.volume.load(Ordering::Relaxed)
    }

    /// Route the audio bytes through a proxy (the app's `proxy` setting). Call before the first
    /// [`Self::load`].
    ///
    /// The setting used to reach the InnerTube client only, so in a region that needs a proxy the
    /// orchestrator resolved a stream URL and mpv then sat at 0:00 while ffmpeg retried a
    /// googlevideo connection it could not open (#241).
    ///
    /// ffmpeg only speaks `http://` proxies (it CONNECTs through them for https URLs too), so
    /// anything else is refused here rather than handed over: mpv would accept the string and
    /// ffmpeg would silently stream direct. That includes `https://`, which looks supported and is
    /// not: `libavformat` gates proxying on a literal `http://` prefix (`av_strstart` in http.c and
    /// tls.c), so an https proxy is dropped without a word.
    ///
    /// Only the scheme is logged: a proxy URI can carry credentials in its userinfo and the warning
    /// lands in `limusic.log`, which is what users attach to bug reports.
    pub fn set_http_proxy(&self, proxy: Option<&str>) -> Result<(), Error> {
        let p = proxy.unwrap_or("").trim();
        let usable = p.is_empty() || p.starts_with("http://");
        if !usable {
            let scheme = p.split_once("://").map_or("(none)", |(s, _)| s);
            tracing::warn!(scheme, "mpv only speaks http:// proxies, audio will stream direct");
            return Ok(());
        }
        self.mpv().set_property("http-proxy", p)?;
        Ok(())
    }

    pub(super) fn apply_headers(&self, headers: &HashMap<String, String>) -> Result<(), Error> {
        set_headers(self.mpv(), headers)
    }

    /// Probe the effect chain the next crossfade preload will need, ahead of [`Self::enqueue`].
    ///
    /// The probe starts an mpv of its own and can take 2 s, and `enqueue` holds the lock `play`
    /// and `pause` wait on. Passing it here first leaves `enqueue` nothing to wait for. Holds no
    /// lock while probing; blocks the calling thread.
    pub fn prepare_next(&self, gain_db: Option<f64>) {
        if self.decks.crossfade_ms.load(Ordering::Relaxed) == 0 {
            return;
        }
        let deck = self.decks.idle_deck();
        // Built under the lock: it writes the rack's room files and removes the ones not in use.
        let chain = {
            let af = self.decks.af.lock().unwrap();
            let mut next = af.clone();
            next.gain[deck] = gain_db;
            filter_chain(&self.decks, deck, &next)
        };
        if let Ok(chain) = chain {
            if needs_probe(&chain) {
                let _ = probe_once(&self.decks, &chain, gain_db);
            }
        }
    }

    /// The gain of the track the next [`Self::enqueue`] is about.
    pub fn set_next_gain(&self, gain_db: Option<f64>) {
        *self.decks.next_gain.lock().unwrap() = Some(gain_db);
    }

    pub fn speed(&self) -> f64 {
        self.decks.speed()
    }

    /// Where the audio being heard is right now, in seconds, for a caller that has to stamp an
    /// instant (the lyric editor's taps). `None` with nothing loaded.
    ///
    /// `audio-pts`, not `time-pos`: mpv works `audio-pts` out from the output's buffer on every
    /// read, while `time-pos` is whatever the last pass of its play loop left, up to a buffer
    /// behind. Read every ~17 ms against the wall clock over a local tone (mpv 0.41, PipeWire and
    /// the null output alike), `audio-pts` strayed 0.1-0.2 ms from a straight line at 1x, 0.75x
    /// and 0.5x, and `time-pos` 85-98 ms at 1x. A read costs about 20 microseconds.
    pub fn clock(&self) -> Option<f64> {
        let mpv = self.mpv();
        mpv.get_property::<f64>("audio-pts").or_else(|_| mpv.get_property::<f64>("time-pos")).ok()
    }
}

/// Properties a fresh deck has to inherit from the one playing. mpv keeps these per instance, so
/// a preload that skipped them would stream past the user's proxy, without their headers, at 1x,
/// with no loudness gain and no pitch shift.
pub(super) const INHERITED: [&str; 5] =
    ["user-agent", "http-header-fields", "http-proxy", "speed", "af"];

/// The per-track headers, on `mpv`. A manual change sets them on the deck it is fading into.
pub(super) fn set_headers(mpv: &Mpv, headers: &HashMap<String, String>) -> Result<(), Error> {
    // User-Agent has its own mpv property; everything else joins http-header-fields.
    if let Some(ua) = headers.get("User-Agent").or_else(|| headers.get("user-agent")) {
        mpv.set_property("user-agent", ua.as_str())?;
    }
    let fields: String = headers
        .iter()
        .filter(|(k, _)| !k.eq_ignore_ascii_case("user-agent"))
        .map(|(k, v)| format!("{k}: {v}"))
        .collect::<Vec<_>>()
        .join(",");
    mpv.set_property("http-header-fields", fields.as_str())?;
    Ok(())
}

/// Repeat-one on a deck. mpv keeps `loop-file` per instance, so a deck that takes over after a
/// fade has to be told; the one fading out keeps what it had.
pub(super) fn set_deck_loop_file(mpv: &Mpv, on: bool) -> Result<(), Error> {
    mpv.set_property("loop-file", if on { "inf" } else { "no" })?;
    Ok(())
}

/// Drop the silence a track opens with, on a deck about to be faded in. A fade is timed by the
/// files' lengths: a silent intro meeting a silent tail left seconds of nothing. The next rebuild
/// of this deck's filters drops it again. `timestamp=copy` keeps the position true.
///
/// ponytail: the outgoing track's silent tail stays, so the new one still rises from nothing over
/// about half a second. Starting the fade early on a quiet tail needs a level probe per deck.
/// First in the chain: mpv refuses a lavfi filter behind one that changes the speed.
pub(super) fn skip_lead(mpv: &Mpv) {
    let filter = "@lead:lavfi=[silenceremove=start_periods=1:start_threshold=-60dB:timestamp=copy]";
    if let Err(e) = mpv.command("af", &["pre", filter]) {
        tracing::warn!(error = %e, "the silent start of the next track stays");
    }
}

/// Load `url` on the idle deck, paused and silent, ready for [`start_crossfade`] to bring it up.
pub(super) fn preload(decks: &Decks, mpv: &Arc<Mpv>, url: &str) -> Result<(), Error> {
    let mut af = decks.af.lock().unwrap();
    let active = decks.active.load(Ordering::SeqCst);
    let playing = af.gain[active];
    let gain = decks.next_gain.lock().unwrap().take().unwrap_or(playing);
    af.gain[decks.idle_deck()] = gain;
    af.gain_retuned[decks.idle_deck()] = false;
    let src = decks.active_mpv();
    for key in INHERITED {
        if let Ok(v) = src.get_property::<String>(key) {
            let _ = mpv.set_property(key, v.as_str());
        }
    }
    // The copied `af` is behind the playing graph if the rack or the gain was retuned by
    // `af-command`.
    if af.rack.chain().is_some() || gain != playing || af.gain_retuned[active] {
        let _ = apply_filters(decks, decks.idle_deck(), &af);
    }
    skip_lead(mpv);
    mpv.set_property("pause", true)?;
    mpv.set_property("volume", 0.0)?;
    // A deck keeps `loop-file` from whatever it last carried, so repeat-one is set either way.
    set_deck_loop_file(mpv, decks.loop_file.load(Ordering::Relaxed))?;
    // Off the audio device until its fade starts (`start_crossfade` puts it back). A paused deck
    // with a file loaded still holds an output stream, so Linux mixers listed this one for the
    // whole track as a second app next to the one playing, with a volume slider of its own that
    // the user's changes never reached (issue #409). Linux only: Windows groups a process's
    // streams under one mixer entry and macOS has no per-app mixer.
    #[cfg(target_os = "linux")]
    mpv.set_property("ao", "null")?;
    // Not `preloaded = true`: that waits for this deck's `FileLoaded` (see the field). Armed
    // before the load, so a `drop_preload` landing during it invalidates this generation.
    decks.preload_armed.store(decks.preload_gen.load(Ordering::SeqCst), Ordering::SeqCst);
    let args = loadfile_args(url, None, hls_opts(url), loadfile_has_index(mpv));
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    mpv.command("loadfile", &refs)?;
    Ok(())
}

/// Quote a filename/URL for mpv's command parser.
///
/// libmpv2's `command` builds one space-joined string and hands it to `mpv_command_string`, which
/// splits it back apart on whitespace. So `loadfile /music/My music/a, b.mp3 replace` reaches mpv
/// as six arguments and fails with INVALID_PARAMETER (-4) — which is every local file whose path
/// has a space in it. Inside double quotes mpv only treats `\` specially, so escaping those two
/// characters is the whole job (verified against libmpv: quotes, commas, `$` and backslashes all
/// round-trip byte for byte through `playlist/0/filename`).
pub(super) fn quoted(arg: &str) -> String {
    format!("\"{}\"", arg.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The `loadfile` argument list for [`Player::load`], with an optional start position passed
/// through the file-local `start=` option. Split out from the FFI call so the argument list is
/// testable without libmpv, the same way `quoted` is. On mpv 0.38+ `loadfile`'s third positional
/// (`index`) must be supplied before the options string, so `-1` (auto) rides along whenever
/// `start` is present; older mpv reads the options as argument 3 (see [`loadfile_has_index`]).
/// A non-finite or non-positive start is dropped: `start=0` is the default anyway, and a NaN would
/// poison the load.
pub(super) fn loadfile_args(
    url: &str,
    start: Option<f64>,
    file_opts: &[&str],
    has_index: bool,
) -> Vec<String> {
    let mut opts: Vec<String> = Vec::new();
    if let Some(pos) = start.filter(|p| p.is_finite() && *p > 0.0) {
        opts.push(format!("start={pos}"));
    }
    opts.extend(file_opts.iter().map(|o| o.to_string()));
    let mut args = vec![quoted(url), "replace".to_owned()];
    if !opts.is_empty() {
        if has_index {
            args.push("-1".to_owned());
        }
        args.push(quoted(&opts.join(",")));
    }
    args
}

/// Whether this libmpv's `loadfile` has the `index` positional that mpv 0.38 put in front of the
/// options. The AppImage bundles Ubuntu 24.04's libmpv 0.37, where a `-1` there is parsed as the
/// options string and fails the whole load with INVALID_PARAMETER, so every resume and retry
/// failed on the first press (issue #384). Asked of mpv's own `command-list` rather than parsed
/// out of `mpv-version`, which a git build (the Windows one) doesn't keep to a release number.
pub(super) fn loadfile_has_index(mpv: &Mpv) -> bool {
    static HAS: OnceLock<bool> = OnceLock::new();
    *HAS.get_or_init(|| {
        let Some(cmds) = mpv.get_property::<MpvNode>("command-list").ok().and_then(MpvNode::array)
        else {
            return true; // what every current mpv speaks
        };
        let is_named = |node: MpvNode, name: &str| {
            node.map().is_some_and(|mut m| m.any(|(k, v)| k == "name" && v.str() == Some(name)))
        };
        cmds.filter(|c| is_named(c.clone(), "loadfile")).any(|c| {
            let args = c.map().and_then(|mut m| m.find(|(k, _)| k == "args"));
            args.and_then(|(_, a)| a.array()).is_some_and(|mut a| a.any(|a| is_named(a, "index")))
        })
    })
}

/// Slider percent → mpv `volume` value, over a 60 dB range. mpv applies gain = (v/100)³,
/// i.e. 60·log10(v/100) dB, so v = 100·10^(−(1−s/100)^1.5) yields −60·(1−s/100)^1.5 dB:
/// 50% is −21 dB, 25% is −39 dB, 1% is −59 dB. 0 stays a hard mute.
///
/// The 1.5 exponent buys the low end its range without moving anyone's saved setting much
/// (the old linear-in-dB curve put 50% at −20 dB, this one at −21). Steps are 0.9 dB at the
/// quiet end and 0.3 dB near the top, which is the right way round: fine control is wanted
/// where a dB is loud, and the bottom of the slider needs to reach somewhere quiet.
pub(super) fn perceptual_to_mpv(percent: i64) -> f64 {
    if percent <= 0 {
        return 0.0;
    }
    100.0 * 10f64.powf(-(1.0 - percent.min(100) as f64 / 100.0).powf(1.5))
}
