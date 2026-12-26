//! Building the libavfilter chain mpv runs.

use super::*;

/// A file name inside a lavfi graph. Two parsers: amovie's option value, then lavfi's graph.
/// Escape both, including Windows drive letters and cache directories containing apostrophes,
/// spaces, or graph delimiters.
pub(super) fn graph_path(path: &std::path::Path) -> String {
    path.to_string_lossy()
        .replace('\\', "/")
        .chars()
        .flat_map(|c| if "\\': ".contains(c) { vec!['\\', c] } else { vec![c] })
        .flat_map(|c| if "\\'[],;".contains(c) { vec!['\\', c] } else { vec![c] })
        .collect()
}

/// Release tags and git builds do not have consistently parseable version strings.
/// Probe the actual `afir` option once without touching either playing deck.
pub(super) fn afir_normalization(decks: &Decks) -> Result<&'static str, Error> {
    if let Some(option) = decks.afir_normalization.get() {
        return Ok(option);
    }
    let option = choose_afir_normalization(|option| {
        let graph = format!(
            "[in]asplit[signal][ir];[ir]atrim=end_sample=1[impulse];\
             [signal][impulse]afir={option}[out]"
        );
        validate_lavfi(&format!("lavfi=graph=%{}%{graph}", graph.len()))
    })
    .map_err(|e| Error::Reverb(e.to_string()))?;
    let _ = decks.afir_normalization.set(option);
    Ok(option)
}

/// The rack's filter. A room's response is computed and written first; responses no room uses any
/// more are removed (mpv reads a file when the graph is built, never later).
pub(super) fn rack_filter(decks: &Decks, rack: &Rack) -> Result<Option<String>, Error> {
    if rack.rooms().next().is_none() {
        return Ok(rack.chain());
    }
    let error = |e: std::io::Error| Error::Reverb(e.to_string());
    let dir = std::path::Path::new(&decks.cache_dir).join("effects");
    std::fs::create_dir_all(&dir).map_err(error)?;
    let rooms = rack::Rooms { dir: &dir, normalization: afir_normalization(decks)? };
    let wanted: Vec<_> = rack.rooms().map(|r| rooms.file(r)).collect();
    for (room, path) in rack.rooms().zip(&wanted) {
        if !path.is_file() {
            let temporary = path.with_extension("wav.tmp");
            std::fs::write(&temporary, room::wav(&room::impulse(room))).map_err(error)?;
            std::fs::rename(&temporary, path).map_err(error)?;
        }
    }
    for entry in std::fs::read_dir(&dir).map_err(error)?.flatten() {
        let name = entry.file_name();
        if name.to_string_lossy().starts_with("room-") && !wanted.contains(&entry.path()) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    Ok(rack.chain_with(Some(&rooms)))
}

pub(super) fn reverb_path(decks: &Decks, preset: u8) -> std::path::PathBuf {
    // clear_caches removes audio files at the cache root; the embedded effect is not a stream.
    let name = REVERB_PRESETS[preset as usize - 1].0;
    std::path::Path::new(&decks.cache_dir).join("effects").join(format!("reverb-{name}-v1.wav"))
}

pub(super) fn ensure_reverb_asset(decks: &Decks, preset: u8) -> Result<std::path::PathBuf, Error> {
    let path = reverb_path(decks, preset);
    let bytes = REVERB_PRESETS[preset as usize - 1].1;
    // Versioned assets need only a size check; valid extra WAV chunks can stay in place.
    if !std::fs::metadata(&path).is_ok_and(|m| m.is_file() && m.len() >= bytes.len() as u64) {
        let error = |e: std::io::Error| Error::Reverb(e.to_string());
        std::fs::create_dir_all(path.parent().unwrap()).map_err(error)?;
        let temporary = path.with_extension("wav.tmp");
        std::fs::write(&temporary, bytes).map_err(error)?;
        std::fs::rename(&temporary, &path).map_err(error)?;
    }
    Ok(path)
}

pub(super) fn apply_filters(decks: &Decks, deck: usize, af: &AudioFilters) -> Result<(), Error> {
    let Some(mpv) = decks.mpv(deck) else { return Ok(()) };
    let chain = filter_chain(decks, deck, af)?;
    set_filter_chain(decks, mpv, &chain, af.gain[deck]).map_err(|e| {
        if af.reverb.enabled {
            Error::Reverb(e.to_string())
        } else if af.semitones != 0 || af.speed != 1.0 {
            Error::NoPitchFilter
        } else {
            Error::Mpv(e)
        }
    })?;
    mpv.set_property("speed", af.speed)?;
    Ok(())
}

/// The `af` chain `af` describes for one deck.
pub(super) fn filter_chain(decks: &Decks, deck: usize, af: &AudioFilters) -> Result<String, Error> {
    // Meters sit right around the rack; the track's gain and everything else follow.
    let mut chain = rack_filter(decks, &af.rack)?.unwrap_or_default();
    if af.meters {
        let rack = if chain.is_empty() { String::new() } else { format!("{chain},") };
        chain = format!("{},{rack}{}", meter_filter("min"), meter_filter("mout"));
        // Loudness of what comes out. Probed once: a build without `ebur128` keeps the meters.
        if *decks.loud_ok.get_or_init(|| validate_lavfi(&loudness_filter()).is_ok()) {
            chain.push(',');
            chain.push_str(&loudness_filter());
        }
    }
    if af.vocal_cut {
        if !chain.is_empty() {
            chain.push(',');
        }
        chain.push_str(&vocal_cut_filter());
    }
    let gain = af_chain(af.gain[deck], 0, 1.0, None);
    if !gain.is_empty() {
        if !chain.is_empty() {
            chain.push(',');
        }
        chain.push_str(&gain);
    }
    if af.reverb.enabled {
        if !chain.is_empty() {
            chain.push(',');
        }
        if af.reverb.wet == 0 {
            // A silent wet path needs no room DSP; retain dry gain and peak protection.
            let graph = format!(
                "volume={},alimiter=limit=1:level=disabled:latency=1",
                f64::from(af.reverb.dry) / 100.0
            );
            chain.push_str(&format!("@reverb:lavfi=graph=%{}%{graph}:o=%9%threads=1", graph.len()));
        } else {
            let path = ensure_reverb_asset(decks, af.reverb.preset)?;
            let normalization = afir_normalization(decks)?;
            chain.push_str(&reverb_filter(&path, af.reverb, normalization, af.speed, af.semitones));
        }
    }
    // The audible room graph already stretches its input; never add a second Rubber Band.
    let stretch = if af.reverb.enabled && af.reverb.wet != 0 {
        String::new()
    } else {
        af_chain(None, af.semitones, af.speed, None)
    };
    if !stretch.is_empty() {
        if !chain.is_empty() {
            chain.push(',');
        }
        chain.push_str(&stretch);
    }
    if af.viz {
        // Last, so it measures what the effects made of the song. Probed once on its own: a cold
        // deck only stores the chain, and a graph refused at the next load would silence it.
        // The coarse graph is the probe for both: the same filters.
        let viz = viz_chain(af.viz_fine);
        if !*decks.viz_ok.get_or_init(|| validate_lavfi(&viz_chain(false)).is_ok()) {
            return Err(Error::Mpv(libmpv2::Error::Raw(libmpv2::mpv_error::Command)));
        }
        if !chain.is_empty() {
            chain.push(',');
        }
        chain.push_str(&viz);
    }
    Ok(chain)
}

/// A stopgap, not a separation: lead vocals sit in the middle of the stereo mix, so above the bass
/// only the difference between the channels is kept. The bass stays centred below it. A mono
/// track has no difference and keeps only its bass.
pub(super) fn vocal_cut_filter() -> String {
    let graph = "aformat=channel_layouts=stereo,asplit[a][b];\
                 [a]lowpass=f=180,pan=stereo|c0=0.5*c0+0.5*c1|c1=0.5*c0+0.5*c1[low];\
                 [b]highpass=f=180,pan=stereo|c0=0.7*c0-0.7*c1|c1=0.7*c1-0.7*c0[side];\
                 [low][side]amix=inputs=2:normalize=0";
    format!("@vocalcut:lavfi=graph=%{}%{graph}", graph.len())
}

pub(super) fn set_filter_chain(
    decks: &Decks,
    mpv: &Mpv,
    chain: &str,
    gain_db: Option<f64>,
) -> Result<(), libmpv2::Error> {
    // `af set` initializes the graph and reports failure; writing the `af` property does not.
    // Cold decks only store the chain; probe effect graphs before accepting them.
    if needs_probe(chain) && mpv.get_property::<MpvNode>("audio-out-params").is_err() {
        probe_once(decks, chain, gain_db)?;
    }
    mpv.command("af", &["set", &quoted(chain)])
}

pub(super) fn needs_probe(chain: &str) -> bool {
    chain.contains("@reverb") || chain.contains(pitch_filter())
}

/// [`validate_lavfi`], once per chain shape. The track's gain is left out of the shape: it differs
/// for nearly every track and cannot make a graph invalid.
pub(super) fn probe_once(
    decks: &Decks,
    chain: &str,
    gain_db: Option<f64>,
) -> Result<(), libmpv2::Error> {
    let shape = match gain_db {
        Some(g) => chain.replace(&gain_filter(g), &gain_filter(0.0)),
        None => chain.to_owned(),
    };
    if !decks.probed.lock().unwrap().contains(&shape) {
        validate_lavfi(chain)?;
        decks.probed.lock().unwrap().insert(shape);
    }
    Ok(())
}

pub(super) fn choose_afir_normalization(
    mut probe: impl FnMut(&str) -> Result<(), libmpv2::Error>,
) -> Result<&'static str, libmpv2::Error> {
    // New FFmpeg still accepts gtype but ignores it, so always try irnorm first.
    if probe("irnorm=-1").is_ok() {
        return Ok("irnorm=-1");
    }
    probe("gtype=none")?;
    Ok("gtype=none")
}

pub(super) fn validate_lavfi(chain: &str) -> Result<(), libmpv2::Error> {
    #[cfg(test)]
    FILTER_PROBES.set(FILTER_PROBES.get() + 1);
    let probe = Mpv::new()?;
    probe.set_property("ao", "null")?;
    probe.set_property("vid", "no")?;
    probe.set_property("pause", true)?;
    probe.command("loadfile", &["av://lavfi:anullsrc=r=48000:cl=stereo", "replace"])?;
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    while probe.get_property::<MpvNode>("audio-out-params").is_err() {
        if std::time::Instant::now() >= deadline {
            return Err(libmpv2::Error::Raw(libmpv2::mpv_error::Command));
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    probe.command("af", &["set", &quoted(chain)])
}

pub(super) fn reverb_filter(
    path: &std::path::Path,
    reverb: Reverb,
    normalization: &str,
    speed: f64,
    semitones: i32,
) -> String {
    let filename = graph_path(path);
    // afir's dry/wet options are input/output gain, NOT a dry/wet blend. Mix explicitly.
    // Keep the song at unity gain and add reflections at an independent wet level.
    // Changing presets, seeking, or skipping rebuilds the room and resets its tail.
    // Stretch the song inside lavfi, before the room, so no native speed metadata enters lavfi.
    let pitch = lavfi_stretch(speed, semitones);
    let stretch = REVERB_DECAYS[reverb.preset as usize - 1] / reverb.decay;
    let rate = (48000.0 * stretch).round() as u32;
    let dry = f64::from(reverb.dry) / 100.0;
    let wet = f64::from(reverb.wet) / 100.0;
    let reflections = f64::from(reverb.reflections) / 100.0;
    let early = 0.08;
    let pre_delay = reverb.pre_delay;
    let energy = stretch.sqrt(); // Stretching the IR must not multiply its energy.
    let timing = if speed != 1.0 {
        format!(",asetpts=(PTS-STARTPTS)*{speed}+STARTPTS")
    } else {
        String::new()
    };
    let graph = format!(
        "amovie=filename={filename},asetrate={rate},aresample=48000,\
         aeval=exprs='val(ch)*if(lt(t,{early}),{reflections},1)':c=same,volume={energy}[ir];\
         [in]{pitch}aformat=sample_rates=48000:channel_layouts=stereo,asplit[dry][src];\
         [src][ir]afir=dry=1:wet=1:irfmt=input:irgain=1:{normalization}:minp=1024:maxp=8192,\
         lowpass=f={},adelay={}:all=1[wet];\
         [dry][wet]amix=inputs=2:weights='{dry} {wet}':normalize=0,\
         alimiter=limit=1:level=disabled:latency=1{timing}[out]",
        reverb.damping, pre_delay
    );
    // Length quoting protects mpv's parser from delimiters inside the lavfi graph.
    // 1024-sample initial blocks (~21 ms at 48 kHz) trade buffering for less CPU work.
    // Larger tail blocks save long-decay work.
    // One worker avoids coordinating channel jobs in this small stereo graph.
    let mut filter = format!("@reverb:lavfi=graph=%{}%{graph}:o=%9%threads=1", graph.len());
    if speed != 1.0 {
        // Consume mpv's speed command and restore source-clock metadata without another stretch.
        // scale*speed=1 with no overlap/search copies the graph's samples unchanged.
        filter.push_str(&format!(",scaletempo=scale={}:overlap=0:search=0", 1.0 / speed));
    }
    filter
}

pub(super) fn lavfi_stretch(speed: f64, semitones: i32) -> String {
    if speed == 1.0 && semitones == 0 {
        return String::new();
    }
    // FFmpeg exposes no engine option; its integer window passes EngineFiner | WindowShort to
    // Rubber Band's C API. These R3 options match the native short/shifted settings.
    // Its real-time wrapper can truncate or pad the EOF block.
    format!(
        "{}=tempo={speed}:pitch={}:window={}:formant=shifted:\
         transients=mixed:pitchq=consistency:channels=together,",
        pitch_filter(),
        2f64.powf(semitones as f64 / 12.0),
        0x20100000
    )
}

/// The peak guard behind anything that can push samples past full scale.
///
/// Its threshold is full scale (`limit=1`), so it only touches what would genuinely clip: a lower
/// ceiling pulls down every peak of every boosted track, which is audible gain-riding on music that
/// was never going to clip (#298, #300). `level=disabled` stops alimiter from re-normalizing the
/// result, which would undo the gain. `latency=1` is essential for gapless playback: alimiter looks
/// 5 ms ahead, and latency compensation trims that initial delay and drains the same number of
/// buffered samples at EOF instead of dropping the outgoing tail when mpv rebuilds the graph for the
/// next playlist entry.
pub(super) const LIMITER: &str = "alimiter=limit=1:level=disabled:latency=1";

/// Loudness gain, then tempo/pitch. Normal speed and zero Pitch bypass Rubber Band.
///
/// Rubber Band raises peaks (a loud master went to +6 dB at +2 semitones), so it is followed by a
/// [`LIMITER`] of its own. mpv logs once that a speed-changing filter ahead of lavfi "can cause
/// desyncs"; the position clock was measured unaffected.
pub(super) fn af_chain(
    gain_db: Option<f64>,
    semitones: i32,
    speed: f64,
    rack: Option<&Rack>,
) -> String {
    let mut chain = Vec::new();
    if let Some(filter) = rack.and_then(Rack::chain) {
        chain.push(filter);
    }
    if let Some(g) = gain_db {
        chain.push(gain_filter(g));
    }
    if semitones != 0 || speed != 1.0 {
        // Semitones → frequency multiplier (equal temperament).
        // Short windows reduce processing latency; shifted formants follow the pitch change.
        chain.push(format!(
            "{}=window=short:formant=shifted:pitch-scale={}",
            pitch_filter(),
            2f64.powf(semitones as f64 / 12.0)
        ));
        chain.push(format!("lavfi=[{LIMITER}]"));
    }
    chain.join(",")
}
