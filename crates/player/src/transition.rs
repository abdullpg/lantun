//! Crossfades, between tracks and on a manual change.

use super::*;

impl Player {
    /// Finish an overlap that is still running, so the deck fading out is free to load the track
    /// the user just picked. The ramp thread owns that teardown, hence the wait: `fading` only
    /// clears after it has stopped the deck.
    pub(super) fn settle_fade(&self) {
        if !self.decks.fading.load(Ordering::Acquire) {
            return;
        }
        self.cancel_fade();
        for _ in 0..40 {
            if !self.decks.fading.load(Ordering::Acquire) {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        tracing::warn!("a fade did not settle in time, switching tracks directly");
    }

    /// How long a manual change should overlap, or `None` for the hard cut.
    ///
    /// The length is clamped to what is left of the outgoing track, as [`fade_due`] does for an
    /// automatic fade, and under [`MIN_MANUAL_FADE`] there is nothing to hear.
    pub(super) fn manual_fade_len(&self) -> Option<f64> {
        if self.decks.crossfade_ms.load(Ordering::Relaxed) == 0
            || self.decks.fading.load(Ordering::Acquire)
            || self.is_idle()
            || self.mpv().get_property::<bool>("pause").unwrap_or(true)
        {
            return None;
        }
        let speed = self.decks.speed();
        let left = match (
            self.mpv().get_property::<f64>("duration"),
            self.mpv().get_property::<f64>("time-pos"),
        ) {
            (Ok(duration), Ok(pos)) if duration.is_finite() && pos.is_finite() => {
                (duration - pos) / speed
            }
            _ => f64::INFINITY,
        };
        let fade = self.decks.crossfade_secs().min(left);
        (fade >= MIN_MANUAL_FADE).then_some(fade)
    }

    /// Start the new track on the idle deck, silent and paused, and arm the overlap for when that
    /// deck reports the file, so the outgoing track plays on through the resolve.
    ///
    /// [`preload`] plus what a track the app is moving to needs and a lookahead doesn't: its own
    /// headers and loudness gain, and its `start=` position.
    pub(super) fn load_overlapping(
        &self,
        url: &str,
        headers: &HashMap<String, String>,
        gain_db: Option<f64>,
        start: Option<f64>,
        fade: f64,
    ) -> Result<(), Error> {
        self.drop_preload(true);
        let deck = self.decks.idle_deck();
        let mpv = self.idle_mpv()?;
        let src = self.decks.active_mpv();
        for key in INHERITED {
            if let Ok(v) = src.get_property::<String>(key) {
                let _ = mpv.set_property(key, v.as_str());
            }
        }
        set_headers(&mpv, headers)?;
        set_deck_gain(&self.decks, deck, gain_db)?;
        skip_lead(&mpv);
        // Repeat-one is a deck property, and the deck taking over has to carry it too.
        set_deck_loop_file(&mpv, self.decks.loop_file.load(Ordering::Relaxed))?;
        mpv.set_property("pause", true)?;
        mpv.set_property("volume", 0.0)?;
        // Off the audio device until the fade starts it, as for a lookahead.
        #[cfg(target_os = "linux")]
        mpv.set_property("ao", "null")?;
        // `deck_swapped` looks the picture up by what the deck has loaded, and the swap follows
        // this file's `FileLoaded` too closely for that read to land first.
        self.decks.videos.lock().unwrap().set_loaded(deck, url);
        // A recording served as an HLS playlist needs its own options here as in `load` (#802).
        let args = loadfile_args(url, start, hls_opts(url), loadfile_has_index(&mpv));
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        // Armed before the command: the fade starts from the event it can raise inside it.
        *self.decks.manual_fade_url.lock().unwrap() = Some(url.to_owned());
        self.decks.manual_fade_rewind.store(start.unwrap_or(0.0).to_bits(), Ordering::Relaxed);
        self.decks.manual_fade_paused.store(false, Ordering::Release);
        self.decks
            .preload_armed
            .store(self.decks.preload_gen.load(Ordering::SeqCst), Ordering::SeqCst);
        self.decks.manual_fade_ms.store((fade * 1000.0) as u64, Ordering::Release);
        mpv.command("loadfile", &refs)?;
        Ok(())
    }

    /// Crossfade length, or `None`/under a second to turn it off. Applies from the next track
    /// change; whatever is already loaded keeps the transition it was primed with.
    ///
    /// Returns true when crossfading itself turned on or off (not for a new length). The next
    /// track then sits in the wrong place: a preload on the idle deck is dropped here when it
    /// turns off, and an mpv append stays where a preload belongs when it turns on, so the caller
    /// has to prime the lookahead again.
    pub fn set_crossfade(&self, secs: Option<f64>) -> bool {
        let ms = secs
            .filter(|s| s.is_finite() && *s >= 1.0)
            .map_or(0, |s| (s.min(10.0) * 1000.0) as u64);
        let was = self.decks.crossfade_ms.swap(ms, Ordering::Relaxed);
        if ms == 0 {
            // Otherwise a track loaded onto the idle deck stays there for the rest of the
            // session, holding a demuxer and a disk cache open on a URL that expires. The fade
            // the user is *hearing* is left to finish: turning the setting off is about the next
            // transition, not this one.
            self.drop_preload(false);
        }
        (was > 0) != (ms > 0)
    }

    /// Cut a fade in progress short. The ramp thread notices within a step and does the teardown
    /// (see [`finish_fade`]): stops the outgoing deck and brings the incoming one, which is what
    /// the user is listening to, up to full level instead of leaving it wherever the ramp was.
    ///
    /// The outgoing deck is paused here rather than left to that thread, so nothing of the old
    /// track is audible past this call.
    pub(super) fn cancel_fade(&self) {
        if !self.decks.fading.load(Ordering::Acquire) {
            return;
        }
        self.decks.fade_gen.fetch_add(1, Ordering::SeqCst);
        if let Some(m) = self.decks.mpv(self.decks.idle_deck()) {
            let _ = m.set_property("pause", true);
        }
    }

    /// Whether two decks are overlapping right now, automatic or manual.
    pub fn is_crossfading(&self) -> bool {
        self.decks.fading.load(Ordering::Acquire)
    }

    /// A pause landed while a manual change's track was still opening: switch decks hard and leave
    /// the new track paused, rather than fading two tracks into silence.
    pub(super) fn note_manual_fade_pause(&self) {
        if self.decks.manual_fade_ms.load(Ordering::Acquire) > 0 {
            let paused = self.mpv().get_property::<bool>("pause").unwrap_or(false);
            self.decks.manual_fade_paused.store(paused, Ordering::Release);
        }
    }
}

/// How often a crossfade retouches both decks' volumes.
pub(super) const FADE_STEP: Duration = Duration::from_millis(50);

/// Shorter than this and a manual change is a cut: there is nothing to ramp.
pub(super) const MIN_MANUAL_FADE: f64 = 0.2;

/// The effective fade length when `pos` is close enough to the end of the track to start one,
/// else `None`. All three arguments are in listening (wall-clock) seconds.
///
/// Two clamps, and both have been wrong at some point. A fade longer than half the track would
/// begin before the previous one had finished, so a 10 s setting fades a 30 s interlude for 10 s
/// and a 12 s one for 6. And a fade can only be as long as what is actually left: a lookahead
/// that resolves slowly arrives with 3 s to go, and a 5 s ramp then has the incoming track still
/// climbing 2 s after the outgoing one hit its own end.
pub(super) fn fade_due(setting: f64, pos: f64, duration: f64) -> Option<f64> {
    if !(setting > 0.0 && pos.is_finite() && duration.is_finite() && duration > 1.0) {
        return None;
    }
    let left = duration - pos;
    let fade = setting.min(duration / 2.0);
    (left <= fade).then(|| fade.min(left).max(0.0))
}

/// Whether a position tick is repeat-one wrapping: the previous tick was in the file's last stretch
/// and this one is back at its start. A seek from the end to the top reads the same, and counting
/// that as another play is right too.
pub(super) fn loop_wrapped(last: f64, pos: f64, duration: f64) -> bool {
    const EDGE: f64 = 1.5;
    duration > 2.0 * EDGE && last >= duration - EDGE && pos < EDGE
}

/// How one overlap came about, beyond the decks themselves.
#[derive(Clone, Copy)]
pub(super) struct Transition {
    /// Length of the overlap, in listening seconds.
    fade: f64,
    /// Send `TrackEnded` when it starts. Only a track that ran out wants that: a manual change has
    /// already moved the app's queue, so a second one would skip the picked track.
    advance: bool,
    /// Linux only: where the incoming track starts, for the switch back from the null output.
    rewind: f64,
}

/// Called on every position tick of the active deck. Everything has to line up: crossfading is on,
/// the next track is already loaded and paused on the other deck, no fade is running, and this
/// track is not looping (repeat-one never ends, so it must never fade into anything).
pub(super) fn maybe_crossfade(decks: &Arc<Decks>, deck: usize, pos: f64, duration: f64) {
    if decks.loop_file.load(Ordering::Relaxed)
        || decks.fading.load(Ordering::Acquire)
        || !decks.preloaded.load(Ordering::Acquire)
    {
        return;
    }
    // mpv positions follow the source clock, whereas the volume worker sleeps in real time.
    let speed = decks.speed();
    let Some(fade) = fade_due(decks.crossfade_secs(), pos / speed, duration / speed) else {
        return;
    };
    start_crossfade(decks, deck, Transition { fade, advance: true, rewind: 0.0 });
}

/// Start the armed overlap, once the deck really holds the file it was armed for. The `path` read
/// runs off the event thread, as in `video::file_loaded`: a synchronous property read there can
/// stall the pump mid-transition.
pub(super) fn start_manual_fade(decks: &Arc<Decks>, deck: usize, armed: u64) {
    let Some(mpv) = decks.mpv(deck).cloned() else { return };
    let wanted = decks.manual_fade_url.lock().unwrap().clone();
    let decks = decks.clone();
    let _ = std::thread::Builder::new().name("mpv-manual-fade".into()).spawn(move || {
        // A `loadfile` the user has since replaced still reports `FileLoaded`. Fading that one in
        // would play the track they skipped past.
        if mpv.get_property::<String>("path").ok() != wanted {
            return;
        }
        // Still armed: a newer skip would have re-armed it or dropped it. `start_crossfade` is
        // what clears it, once `fading` says the swap owns the decks.
        if decks.manual_fade_ms.load(Ordering::Acquire) != armed {
            return;
        }
        start_crossfade(
            &decks,
            decks.active.load(Ordering::SeqCst),
            Transition {
                fade: armed as f64 / 1000.0,
                advance: false,
                rewind: f64::from_bits(decks.manual_fade_rewind.load(Ordering::Relaxed)),
            },
        );
    });
}

/// Begin the overlap: swap which deck the app hears, unpause the preloaded one, and ramp both
/// volumes from a worker thread.
///
/// `TrackEnded` is sent at the *start* of the fade, because that is when the new track becomes the
/// one being heard: the app advances its queue there, so the UI, the media keys and the scrobbler
/// change over with the audio rather than seconds late. The outgoing deck's real end-of-file is
/// dropped by [`event_loop`], which by then is no longer the live deck.
pub(super) fn start_crossfade(decks: &Arc<Decks>, from: usize, t: Transition) {
    let (Some(out), Some(incoming)) = (decks.mpv(from), decks.mpv(1 - from)) else { return };
    let (out, incoming) = (out.clone(), incoming.clone());
    let speed = decks.speed();
    decks.preloaded.store(false, Ordering::Release);
    // Read before `fading` goes up, which is what lets a cancel bump it: taken afterwards, a
    // cancel landing in between would be captured as the current value and never noticed.
    let gen = decks.fade_gen.load(Ordering::SeqCst);
    let play = {
        // Under the lock `enqueue` reads `fading` and the arm under: the arm has to stay up until
        // `fading` is, or a lookahead can preload over the track this swap is about to play.
        // `set_loop_file` writes the same property to the same deck under it, so a toggle landing
        // here is either seen by the read below or lands on the deck that is left playing.
        // `pause`, `play` and `toggle` take it too, through the unpause below: a pause lands
        // either before the swap, on the outgoing deck where `play` reads it, or after it, where
        // it finds the fade running and the incoming deck already unpaused.
        let _swap = decks.pending.lock().unwrap();
        decks.manual_fade_ms.store(0, Ordering::Release);
        // Repeat-one can be switched while the track is still opening, so the deck taking over is
        // told here, just before it is heard, rather than only when it was loaded.
        if let Err(e) = set_deck_loop_file(&incoming, decks.loop_file.load(Ordering::Relaxed)) {
            tracing::warn!(error = %e, "incoming deck refused its loop setting");
        }
        // A manual change leaves the incoming deck paused when the user paused while it was
        // opening. Read here, under the lock `play` and `pause` update it under: read earlier, a
        // play pressed in between was lost and the picked track stayed silent.
        let paused = !t.advance && decks.manual_fade_paused.swap(false, Ordering::AcqRel);
        let play = !paused && !out.get_property::<bool>("pause").unwrap_or(false);
        decks.active.store(1 - from, Ordering::SeqCst);
        // Last, and a release store: whoever sees `fading` set has already seen the swap. The loop
        // write above runs an mpv call, and publishing the fade before it left a window where
        // `is_crossfading()` was true while the old deck was still the live one.
        decks.fading.store(true, Ordering::Release);
        video::deck_swapped(decks);
        // Back on the real device (see `preload`). mpv reopens the output from where the null one
        // had prefilled to, 0.2 s into the track, so seek back to where it starts: a preload never
        // has a `start=`, and a manual change may have one. Measured on mpv 0.41: without the
        // seek the incoming track lost its first 0.2 s.
        //
        // `cfg!`, not `#[cfg]`: the rewind target has no other reader on Windows or macOS.
        if cfg!(target_os = "linux") {
            // Normally empty (device autodetection). Preserve an explicitly selected output too,
            // including the timed null output used by headless transition tests.
            let ao = out.get_property::<String>("ao").unwrap_or_default();
            if let Err(e) = incoming.set_property("ao", ao.as_str()) {
                tracing::warn!(error = %e, "crossfade deck refused its audio device, it will be silent");
            }
            let _ = incoming.command("seek", &[&t.rewind.to_string(), "absolute"]);
        }
        if play {
            let _ = incoming.set_property("pause", false);
        }
        play
    };
    if t.advance {
        let _ = decks.tx.send(PlayerEvent::TrackEnded);
    }
    // mpv reported the incoming track's duration when it was *preloaded*, while this deck was
    // still the inactive one, so that event was dropped and nothing repeats it: a property change
    // is only sent when the property changes. Without this the player bar keeps the outgoing
    // track's length for the whole of the next song. After `TrackEnded`, which resets the app's
    // stored duration on its way through the queue advance.
    //
    // It also bounds the fade: an overlap longer than half the *incoming* track would still be
    // climbing past that track's own end.
    let mut fade = t.fade;
    if let Ok(secs) = incoming.get_property::<f64>("duration") {
        if secs.is_finite() && secs > 0.0 {
            let _ = decks.tx.send(PlayerEvent::Duration(secs));
            fade = fade.min(secs / speed / 2.0);
        }
    }
    if !play {
        // Nothing is being heard, so there is nothing to ramp: get the old track off the output
        // and leave the new one paused at full level, where it was loaded.
        tracing::info!(from, "switching decks to a paused track");
        if let Some(url) = finish_fade(decks, &out, &incoming) {
            preload_pending(decks, url);
        }
        return;
    }
    tracing::info!(from, fade, "crossfading");
    let (ramp, fade_out, fade_in) = (decks.clone(), out.clone(), incoming.clone());
    let spawned = std::thread::Builder::new().name("mpv-crossfade".into()).spawn(move || {
        let (decks, out, incoming) = (ramp, fade_out, fade_in);
        let started = std::time::Instant::now();
        loop {
            std::thread::sleep(FADE_STEP);
            // A pause, a seek or a skip landed. Stop writing volumes: by now one of these decks
            // is holding a track nobody asked for.
            if decks.fade_gen.load(Ordering::SeqCst) != gen {
                break;
            }
            // How far along the fade should be by now, read off the clock rather than counted in
            // steps. A volume write can stall behind the deck's audio thread (400 ms measured,
            // with rubberband and reverb on), and each stall pushed a counted ramp further past
            // the outgoing track's own end: it fell silent while the incoming one was still low.
            let done = ramp_progress(started.elapsed(), fade);
            let turn = done * std::f64::consts::FRAC_PI_2;
            let vol = decks.volume.load(Ordering::Relaxed);
            let _ = out.set_property("volume", fade_volume(vol, turn.cos()));
            let _ = incoming.set_property("volume", fade_volume(vol, turn.sin()));
            if done >= 1.0 {
                break;
            }
        }
        // A lookahead that arrived mid-fade was held back rather than loaded over the track that
        // was still fading out. Now there is a free deck for it.
        if let Some(url) = finish_fade(&decks, &out, &incoming) {
            preload_pending(&decks, url);
        }
    });
    if let Err(e) = spawned {
        // No thread, no ramp. The decks have already swapped, so tearing the fade down here puts the new track straight at full level and stops the old one: it steps
        // over instead of fading, rather than playing the rest of the song at the silence it was
        // preloaded with.
        tracing::warn!(error = %e, "couldn't spawn the crossfade thread");
        if let Some(url) = finish_fade(decks, &out, &incoming) {
            preload_pending(decks, url);
        }
    }
}

/// Load a lookahead held in `pending` onto the deck a finished fade just freed. Skipped when
/// crossfading was switched off while it ran: the next transition is mpv's own gapless one then.
pub(super) fn preload_pending(decks: &Arc<Decks>, url: String) {
    if decks.crossfade_ms.load(Ordering::Relaxed) == 0 {
        return;
    }
    if let Some(m) = decks.mpv(decks.idle_deck()).cloned() {
        if let Err(e) = preload(decks, &m, &url) {
            tracing::warn!(error = %e, "deferred crossfade preload failed");
        }
    }
}

/// End a fade, however it ended. Stops the deck that was going out and puts both volumes where
/// the user has them.
///
/// The *incoming* deck needs it even more: a cancelled fade was cut mid-ramp and it is the one the
/// user is listening to (skipping one second into a five second fade left the new track at a third
/// of its volume, swelling for the next four), and one that ran out may have had the slider moved
/// after its last step.
///
/// Returns a lookahead that arrived mid-fade, if one did. Clearing `fading` and taking `pending`
/// happen under the same lock that [`Player::enqueue`] reads `fading` under, so a URL can't slip
/// between the two and be loaded by nobody.
pub(super) fn finish_fade(decks: &Decks, out: &Arc<Mpv>, incoming: &Arc<Mpv>) -> Option<String> {
    let _ = out.command("stop", &[]);
    let mut pending = decks.pending.lock().unwrap();
    let vol = perceptual_to_mpv(decks.volume.load(Ordering::Relaxed));
    let _ = out.set_property("volume", vol);
    let _ = incoming.set_property("volume", vol);
    decks.fading.store(false, Ordering::Release);
    pending.take()
}

/// How far through a `fade` of that many seconds the ramp is once `elapsed` has gone by, from 0 to
/// 1. A fade with no time left (`fade_due` allows 0) is over at the first step.
pub(super) fn ramp_progress(elapsed: Duration, fade: f64) -> f64 {
    if fade > 0.0 {
        (elapsed.as_secs_f64() / fade).min(1.0)
    } else {
        1.0
    }
}

/// mpv `volume` for one side of a crossfade: the user's own level scaled by the amplitude factor
/// `amp`. mpv's gain is (volume/100)³, so the cube root puts `amp` on the amplitude scale rather
/// than on the property's. The two sides pass cos and sin of the same quarter turn, which keeps
/// cos²+sin²=1: equal power across the overlap, so the middle of a fade doesn't dip.
pub(super) fn fade_volume(percent: i64, amp: f64) -> f64 {
    perceptual_to_mpv(percent) * amp.clamp(0.0, 1.0).cbrt()
}
