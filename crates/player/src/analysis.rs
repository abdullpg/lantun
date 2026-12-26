//! The spectrum and level meters.

use super::*;

impl Player {
    /// The spectrum analyzer's `@viz` filter on both decks, or off both. Rollback-safe like
    /// [`Self::set_equalizer`]: an mpv that refuses the graph keeps the chain it had, so the
    /// music plays on and the analyzer stays off.
    pub fn set_spectrum(&self, on: bool) -> Result<(), Error> {
        self.set_spectrum_bands(on, false)
    }

    /// [`Self::set_spectrum`] at either resolution: [`viz_bands`] of `fine`. The fine one costs
    /// several times the CPU of the coarse one, so it is the user's choice.
    pub fn set_spectrum_bands(&self, on: bool, fine: bool) -> Result<(), Error> {
        self.update_taps(|af| (af.viz, af.viz_fine) = (on, fine))
    }

    /// The level meters before and after the rack, on both decks (see [`Self::meter_levels`]).
    pub fn set_meters(&self, on: bool) -> Result<(), Error> {
        self.update_taps(|af| af.meters = on)
    }

    /// Peak and RMS dBFS of the last frame going into the rack and coming out of it, as
    /// `[peak L, peak R, rms L, rms R]` twice (input first), [`VIZ_FLOOR_DB`]..=0. `None` while
    /// the meters are off. Like [`Self::band_levels`], the values stay put while nothing plays.
    // ponytail: one frame (~20 ms) per read, so a peak between two reads is missed; raise astats'
    // `reset` if the meters need to be true-peak catching.
    pub fn meter_levels(&self) -> Option<[f32; 8]> {
        if !self.decks.af.lock().unwrap().meters {
            return None;
        }
        let mpv = self.mpv();
        let mut out = [VIZ_FLOOR_DB; 8];
        for (side, label) in ["af-metadata/min", "af-metadata/mout"].iter().enumerate() {
            let Some(map) = mpv.get_property::<MpvNode>(label).ok().and_then(MpvNode::map) else {
                continue;
            };
            for (k, v) in map {
                let slot = match k.as_ref() {
                    "lavfi.astats.1.Peak_level" => 0,
                    "lavfi.astats.2.Peak_level" => 1,
                    "lavfi.astats.1.RMS_level" => 2,
                    "lavfi.astats.2.RMS_level" => 3,
                    _ => continue,
                };
                let db = v.str().and_then(|s| s.parse::<f64>().ok());
                out[side * 4 + slot] = levels_from_db(&[db])[0];
            }
        }
        Some(out)
    }

    /// `[momentary, short-term, integrated]` in LUFS, the loudness range in LU, and the left and
    /// right true peak in dBTP; -90 for silence. `None` while the meters are off.
    pub fn loudness(&self) -> Option<[f32; 6]> {
        if !self.decks.af.lock().unwrap().meters {
            return None;
        }
        let map = self.mpv().get_property::<MpvNode>("af-metadata/loud").ok()?.map()?;
        let mut out = [VIZ_FLOOR_DB, VIZ_FLOOR_DB, VIZ_FLOOR_DB, 0.0, VIZ_FLOOR_DB, VIZ_FLOOR_DB];
        for (k, v) in map {
            let Some(v) = v.str().and_then(|s| s.parse::<f32>().ok()).filter(|v| v.is_finite())
            else {
                continue;
            };
            match k.as_ref() {
                "lavfi.r128.M" => out[0] = v.clamp(VIZ_FLOOR_DB, 20.0),
                "lavfi.r128.S" => out[1] = v.clamp(VIZ_FLOOR_DB, 20.0),
                "lavfi.r128.I" => out[2] = v.clamp(VIZ_FLOOR_DB, 20.0),
                "lavfi.r128.LRA" => out[3] = v.clamp(0.0, 90.0),
                // Linear amplitude, unlike the loudness values.
                "lavfi.r128.true_peaks_ch0" => {
                    out[4] = (20.0 * v.log10()).clamp(VIZ_FLOOR_DB, 20.0)
                }
                "lavfi.r128.true_peaks_ch1" => {
                    out[5] = (20.0 * v.log10()).clamp(VIZ_FLOOR_DB, 20.0)
                }
                _ => {}
            }
        }
        Some(out)
    }

    /// Switch a measuring filter, rollback-safe like [`Self::set_rack`].
    pub(super) fn update_taps(&self, change: impl FnOnce(&mut AudioFilters)) -> Result<(), Error> {
        let mut af = self.decks.af.lock().unwrap();
        let previous = af.clone();
        let mut wanted = previous.clone();
        change(&mut wanted);
        for deck in 0..2 {
            if let Err(e) = apply_filters(&self.decks, deck, &wanted) {
                for rollback in 0..2 {
                    let _ = apply_filters(&self.decks, rollback, &previous);
                }
                return Err(e);
            }
        }
        *af = wanted;
        Ok(())
    }

    /// The RMS level of each [`viz_bands`] band in dBFS ([`VIZ_FLOOR_DB`]..=0), from the last
    /// audio frame the active deck filtered. `None` while the analyzer is off. The values stay put while nothing plays
    /// (paused, between files): telling a fresh frame from an old one is the caller's job.
    pub fn band_levels(&self) -> Option<Vec<f32>> {
        let fine = {
            let af = self.decks.af.lock().unwrap();
            if !af.viz {
                return None;
            }
            af.viz_fine
        };
        let bands = viz_bands(fine);
        let mut db = vec![None; bands.len()];
        for (part, label) in viz_labels(fine).iter().enumerate() {
            let property = format!("af-metadata/{label}");
            let Some(map) =
                self.mpv().get_property::<MpvNode>(&property).ok().and_then(MpvNode::map)
            else {
                continue;
            };
            for (k, v) in map {
                // Channels 1 and 2 are the music itself; the bands follow from channel 3.
                let band = k
                    .strip_prefix("lavfi.astats.")
                    .and_then(|k| k.strip_suffix(".RMS_level"))
                    .and_then(|n| n.parse::<usize>().ok())
                    .and_then(|n| n.checked_sub(3))
                    .map(|n| n + part * VIZ_PART);
                if let (Some(i), Some(s)) = (band, v.str()) {
                    if let Some(slot) = db.get_mut(i) {
                        *slot = s.parse::<f64>().ok();
                    }
                }
            }
        }
        // FFmpeg passes a biquad past Nyquist straight through, so on a low-rate source those
        // "bands" would read the whole signal.
        if let Ok(rate) = self.mpv().get_property::<i64>("audio-params/samplerate") {
            for (slot, f) in db.iter_mut().zip(bands) {
                if f >= rate as f64 / 2.0 {
                    *slot = None;
                }
            }
        }
        Some(levels_from_db(&db))
    }
}

/// A pass-through that writes each channel's peak and RMS into the frame's metadata, read back
/// as `af-metadata/<label>`. Forces stereo while on, like the analyzer.
pub(super) fn meter_filter(label: &str) -> String {
    let graph = "aformat=sample_fmts=dblp:channel_layouts=stereo,astats=metadata=1:reset=1:\
                 measure_perchannel=Peak_level+RMS_level:measure_overall=none";
    format!("@{label}:lavfi=graph=%{}%{graph}", graph.len())
}

/// A pass-through that measures EBU R128 loudness and true peak (`af-metadata/loud`).
pub(super) fn loudness_filter() -> String {
    let graph = "ebur128=metadata=1:peak=true:framelog=verbose";
    format!("@loud:lavfi=graph=%{}%{graph}", graph.len())
}

/// Centre frequencies of the spectrum analyzer's bands: ISO 1/3 octave, 20 Hz to 20 kHz (the same
/// list as `ISO_31` in ui/src/lib/audio/eq-curve.ts).
pub const VIZ_BANDS: [f64; 31] = [
    20.0, 25.0, 31.5, 40.0, 50.0, 63.0, 80.0, 100.0, 125.0, 160.0, 200.0, 250.0, 315.0, 400.0,
    500.0, 630.0, 800.0, 1000.0, 1250.0, 1600.0, 2000.0, 2500.0, 3150.0, 4000.0, 5000.0, 6300.0,
    8000.0, 10000.0, 12500.0, 16000.0, 20000.0,
];
/// Bands of the fine analyzer, 20 Hz to 20 kHz by ratio, about a twelfth of an octave apart.
pub const VIZ_FINE: usize = 120;
/// Bands one `@viz` filter measures at most: `amerge` takes 64 inputs, one of them the music.
pub(super) const VIZ_PART: usize = 60;

/// The analyzer's centre frequencies (`bandFreqs` in ui/src/lib/audio/viz.ts).
pub fn viz_bands(fine: bool) -> Vec<f64> {
    if !fine {
        return VIZ_BANDS.to_vec();
    }
    (0..VIZ_FINE).map(|i| 20.0 * 1000f64.powf(i as f64 / (VIZ_FINE - 1) as f64)).collect()
}

/// The labels of the analyzer's filters, in band order.
pub(super) fn viz_labels(fine: bool) -> &'static [&'static str] {
    if fine {
        &["viz", "viz2"]
    } else {
        &["viz"]
    }
}

pub(super) fn viz_chain(fine: bool) -> String {
    // Each band's width in octaves: a third; a little over the fine spacing, so that a tone between
    // two centres is not lost.
    let width = if fine { 0.1 } else { 1.0 / 3.0 };
    let bands = viz_bands(fine);
    let filters: Vec<_> = viz_labels(fine)
        .iter()
        .zip(bands.chunks(VIZ_PART))
        .map(|(label, part)| viz_filter(label, part, width))
        .collect();
    filters.join(",")
}
/// What a silent band reads: the bottom of [`Player::band_levels`]' range, in dBFS.
pub const VIZ_FLOOR_DB: f32 = -90.0;

/// One `@viz` filter. The music passes through untouched while a mono copy is split into one
/// band per `bands` entry, two cascaded `bandpass` each (one 2-pole stage leaks so widely
/// that neighbouring bars move together); each band becomes an extra channel next to the stereo
/// pair, `astats` writes every channel's RMS into the frame's metadata (read back as
/// `af-metadata/viz`), and `pan` drops the extra channels again. Forcing stereo first downmixes a
/// mono or 5.1 source while the analyzer is on; double precision keeps the lowest bands' biquads
/// accurate.
///
///
/// Approach adapted from ergosteur/YTMinamp-limusic (`src-tauri/src/audio/spectrum.rs`, branch `ytminamp`),
/// GPL-3.0-or-later like this project. Bands and widths here are this app's own.
pub(super) fn viz_filter(label: &str, bands: &[f64], width: f64) -> String {
    let n = bands.len();
    let labels: String = (0..n).map(|i| format!("[b{i}]")).collect();
    let mut parts = vec![
        "aformat=sample_fmts=dblp:channel_layouts=stereo,asplit=2[m][x]".to_string(),
        // Metadata from filters ahead would be copied into every band's frames: two analyzer
        // filters in a row cost twice the CPU without the delete (measured, 86% of a core to 40%).
        format!("[x]ametadata=mode=delete,pan=mono|c0=0.5*c0+0.5*c1,asplit={n}{labels}"),
    ];
    for (i, f) in bands.iter().enumerate() {
        let bp = format!("{}=f={f}:t=o:w={width:.4}", viz_bandpass());
        parts.push(format!("[b{i}]{bp},{bp}[o{i}]"));
    }
    let outs: String = (0..n).map(|i| format!("[o{i}]")).collect();
    parts.push(format!(
        "[m]{outs}amerge=inputs={},\
         astats=metadata=1:reset=1:measure_perchannel=RMS_level:measure_overall=none,\
         pan=stereo|c0=c0|c1=c1",
        n + 1
    ));
    let graph = parts.join(";");
    format!("@{label}:lavfi=graph=%{}%{graph}", graph.len())
}

pub(super) fn viz_bandpass() -> &'static str {
    #[cfg(test)]
    if NO_VIZ.get() {
        return "bandpass_this_build_does_not_have";
    }
    "bandpass"
}

/// astats' dBFS (`None` or `-inf` for silence) clamped onto [`VIZ_FLOOR_DB`]..=0. No tilt or
/// scaling: that is the drawing's business.
pub(super) fn levels_from_db(db: &[Option<f64>]) -> Vec<f32> {
    db.iter()
        .map(|d| match d {
            // A `nan` from astats would reach the webview as `null`.
            Some(d) if !d.is_nan() => (*d as f32).clamp(VIZ_FLOOR_DB, 0.0),
            _ => VIZ_FLOOR_DB,
        })
        .collect()
}
