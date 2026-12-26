//! Loudness gain, tempo, pitch and the effects rack.

use super::*;

impl Player {
    /// Apply a per-track loudness gain (dB) as an mpv `volume` audio filter. context/14. Kept
    /// YouTube-agnostic: the caller computes the gain from `loudnessDb` (see `state::loudness_gain`);
    /// this just applies whatever dB it's handed.
    ///
    /// `af` is a **global** mpv property, not a per-playlist-entry one, so a gaplessly-advanced
    /// track keeps whatever the last [`Self::load`] set. The orchestrator has to call this itself
    /// on a gapless advance or every track after the first plays at the first track's gain.
    ///
    /// That lands mid-stream, where rebuilding the graph can click, so a graph already carrying
    /// `@gain` is retuned by `af-command` instead. mpv keeps that out of the stored `af` (see
    /// [`playback_restarted`]).
    pub fn set_gain(&self, gain_db: Option<f64>) -> Result<(), Error> {
        let deck = self.decks.active.load(Ordering::SeqCst);
        {
            let mut af = self.decks.af.lock().unwrap();
            if af.gain[deck] == gain_db {
                return Ok(());
            }
            // Refused with nothing playing, or with no `@gain` in the graph: store the chain then.
            if self.decks.mpv(deck).is_some_and(|m| send_gain(m, gain_db).is_ok()) {
                af.gain[deck] = gain_db;
                af.gain_retuned[deck] = true;
                return Ok(());
            }
        }
        set_deck_gain(&self.decks, deck, gain_db)
    }

    /// [`Self::set_gain`] for a load: the new file's graph is built from the stored chain, so that
    /// is where its gain has to be.
    pub(super) fn store_gain(&self, gain_db: Option<f64>) -> Result<(), Error> {
        let deck = self.decks.active.load(Ordering::SeqCst);
        {
            let af = self.decks.af.lock().unwrap();
            // Rebuilding the graph is audible: not for the gain the deck already has.
            if af.gain[deck] == gain_db && !af.gain_retuned[deck] {
                return Ok(());
            }
        }
        set_deck_gain(&self.decks, deck, gain_db)
    }

    /// Tempo, 0.5–2.0. Rubber Band time-stretches without shifting pitch whenever speed != 1.
    pub fn set_speed(&self, speed: f64) -> Result<(), Error> {
        let af = self.decks.af.lock().unwrap().clone();
        self.set_playback_params(speed, af.semitones, af.reverb)
    }

    /// Pitch shift in semitones, −12..=12 (one octave either way), via the rubberband filter.
    /// Independent of [`Self::set_speed`]: the same Rubber Band filter handles both controls.
    pub fn set_pitch(&self, semitones: i32) -> Result<(), Error> {
        let af = self.decks.af.lock().unwrap().clone();
        self.set_playback_params(af.speed, semitones, af.reverb)
    }

    /// The effects rack on both decks, independent of tempo, pitch and reverb.
    ///
    /// A change of parameters only goes to the running graphs by `af-command`, with no rebuild
    /// and so no gap. mpv does not write those back into the `af` property, so [`preload`] must
    /// not trust a copy of it. Anything else is `af set`, rollback-safe like
    /// [`Self::set_playback_params`].
    pub fn set_rack(&self, rack: Rack) -> Result<(), Error> {
        self.update_rack(|_| rack)
    }

    /// Just the first equalizer of the rack.
    pub fn set_eq(&self, eq: EqConfig) -> Result<(), Error> {
        self.set_eq_at(None, eq)
    }

    /// Just the equalizer called `id` ([`Rack::with_eq_at`]).
    pub fn set_eq_at(&self, id: Option<&str>, eq: EqConfig) -> Result<(), Error> {
        self.update_rack(|rack| rack.with_eq_at(id, eq))
    }

    pub(super) fn update_rack(&self, change: impl FnOnce(Rack) -> Rack) -> Result<(), Error> {
        let mut af = self.decks.af.lock().unwrap();
        let previous = af.clone();
        let rack = Arc::new(change((*previous.rack).clone()).sanitized());
        let live = previous.rack.live_diff(&rack);
        let mut wanted = AudioFilters { rack, ..previous.clone() };
        for deck in 0..2 {
            if let (Some(commands), Some(mpv)) = (&live, self.decks.mpv(deck)) {
                // A deck with nothing loaded has no running graph and refuses: store its chain.
                if send_rack_commands(mpv, commands).is_ok() {
                    wanted.retuned[deck] |= !commands.is_empty();
                    continue;
                }
            }
            if let Err(e) = apply_filters(&self.decks, deck, &wanted) {
                for rollback in 0..2 {
                    let _ = apply_filters(&self.decks, rollback, &previous);
                }
                return Err(e);
            }
            wanted.retuned[deck] = false;
        }
        *af = wanted;
        Ok(())
    }

    pub fn rack(&self) -> Arc<Rack> {
        self.decks.af.lock().unwrap().rack.clone()
    }

    pub fn eq(&self) -> EqConfig {
        self.rack().equalizer()
    }

    /// The 10-slider equalizer of the old UI, dB per [`EQ_BANDS`] (−12..=12 each).
    pub fn set_equalizer(&self, bands: [f64; 10]) -> Result<(), Error> {
        if bands.iter().any(|g| !g.is_finite() || !(-12.0..=12.0).contains(g)) {
            return Err(Error::InvalidParams);
        }
        self.set_eq(EqConfig::graphic10(&bands))
    }

    pub fn equalizer(&self) -> [f64; 10] {
        self.eq().gains10()
    }

    /// Turns centred vocals down on both decks, or back up. Does nothing when already so.
    pub fn set_vocal_cut(&self, on: bool) -> Result<(), Error> {
        if self.decks.af.lock().unwrap().vocal_cut == on {
            return Ok(());
        }
        if on {
            validate_lavfi(&vocal_cut_filter())?;
        }
        self.update_taps(|af| af.vocal_cut = on)
    }

    /// One serialized, rollback-safe update on both decks.
    pub fn set_playback_params(
        &self,
        speed: f64,
        semitones: i32,
        reverb: Reverb,
    ) -> Result<(), Error> {
        if !speed.is_finite()
            || !(0.5..=2.0).contains(&speed)
            || !(-12..=12).contains(&semitones)
            || !(1..=6).contains(&reverb.preset)
            || reverb.dry > 100
            || reverb.wet > 100
            || reverb.reflections > 100
            || !reverb.decay.is_finite()
            || !(0.1..=10.0).contains(&reverb.decay)
            || reverb.pre_delay > 200
            || !(500..=20000).contains(&reverb.damping)
        {
            return Err(Error::InvalidParams);
        }
        let mut af = self.decks.af.lock().unwrap();
        if reverb.enabled && reverb.wet != 0 {
            ensure_reverb_asset(&self.decks, reverb.preset)?;
        }
        let previous = af.clone();
        let wanted = AudioFilters { speed, semitones, reverb, ..previous.clone() };
        for deck in 0..2 {
            // Audible Reverb embeds a fixed tempo in lavfi; other speed updates retain stretch state.
            let result = if previous.semitones == semitones
                && previous.reverb == reverb
                && (semitones != 0 || (previous.speed == 1.0) == (speed == 1.0))
                && (!reverb.enabled || reverb.wet == 0 || previous.speed == speed)
            {
                self.decks
                    .mpv(deck)
                    .map_or(Ok(()), |m| m.set_property("speed", speed).map_err(Error::from))
            } else {
                apply_filters(&self.decks, deck, &wanted)
            };
            if let Err(e) = result {
                for rollback in 0..2 {
                    let _ = apply_filters(&self.decks, rollback, &previous);
                }
                return Err(e);
            }
        }
        *af = wanted;
        self.decks.speed_bits.store(speed.to_bits(), Ordering::Relaxed);
        Ok(())
    }

    pub fn playback_params(&self) -> (f64, i32, Reverb) {
        let af = self.decks.af.lock().unwrap();
        (af.speed, af.semitones, af.reverb)
    }
}

/// The loudness gain's filter. The limiter is there for a cut too: [`Player::set_gain`] retunes the
/// same graph to a boost.
pub(super) fn gain_filter(db: f64) -> String {
    format!("@gain:lavfi=[volume={db}dB,{LIMITER}]")
}

/// Retune a running `@gain`; `None` is unity.
pub(super) fn send_gain(mpv: &Mpv, gain_db: Option<f64>) -> Result<(), libmpv2::Error> {
    let db = format!("{}dB", gain_db.unwrap_or(0.0));
    mpv.command("af-command", &["gain", "volume", &db, "volume"])
}

pub(super) fn pitch_filter() -> &'static str {
    #[cfg(test)]
    if NO_RUBBERBAND.get() {
        return "rubberband_this_build_does_not_have";
    }
    "rubberband"
}

pub(super) fn send_rack_commands(
    mpv: &Mpv,
    commands: &[LiveCommand],
) -> Result<(), libmpv2::Error> {
    for c in commands {
        mpv.command("af-command", &["rack", c.command, &c.value, &c.target])?;
    }
    Ok(())
}

/// mpv rebuilds a lavfi graph from its stored `af` string on a seek (and may on a new file),
/// which would undo what `af-command` retuned. Writing the current chain there first costs one
/// rebuild, where a rebuild happens anyway.
pub(super) fn settle_rack(decks: &Decks, deck: usize) {
    let mut af = decks.af.lock().unwrap();
    let rack = std::mem::take(&mut af.retuned[deck]);
    let gain = std::mem::take(&mut af.gain_retuned[deck]);
    if rack || gain {
        if let Err(e) = apply_filters(decks, deck, &af) {
            tracing::warn!("could not store the retuned effects: {e}");
        }
    }
}

/// [`Player::set_gain`] for a named deck, so a fade can set the incoming track's gain while the
/// outgoing one keeps its own.
pub(super) fn set_deck_gain(decks: &Decks, deck: usize, gain_db: Option<f64>) -> Result<(), Error> {
    let mut af = decks.af.lock().unwrap();
    let previous = af.gain[deck];
    af.gain[deck] = gain_db;
    if let Err(e) = apply_filters(decks, deck, &af) {
        af.gain[deck] = previous;
        return Err(e);
    }
    af.gain_retuned[deck] = false;
    Ok(())
}
