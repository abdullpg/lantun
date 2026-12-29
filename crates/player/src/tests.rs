fn reverb(preset: u8) -> super::Reverb {
    if preset == 0 {
        return super::Reverb::default();
    }
    super::Reverb {
        enabled: true,
        preset,
        decay: super::REVERB_DECAYS.get(preset as usize - 1).copied().unwrap_or(1.1),
        ..super::Reverb::default()
    }
}
use super::{af_chain, is_ao_init_failed, loadfile_args, loop_wrapped, perceptual_to_mpv, quoted};

#[test]
fn repeat_one_wrap_is_end_to_start_only() {
    assert!(loop_wrapped(199.9, 0.02, 200.0));
    assert!(!loop_wrapped(f64::NAN, 0.0, 200.0), "the first tick of a file");
    assert!(!loop_wrapped(120.0, 0.0, 200.0), "a seek back from the middle");
    assert!(!loop_wrapped(199.9, 30.0, 200.0), "a seek back from the end, not to the top");
    assert!(!loop_wrapped(199.9, 0.0, 0.0), "no duration yet");
    assert!(!loop_wrapped(2.0, 0.0, 2.5), "too short to tell the end from the start");
}

#[test]
fn afir_normalization_probes_options_in_compatibility_order() {
    use super::choose_afir_normalization;
    use libmpv2::{mpv_error, Error};
    let mut probes = Vec::new();
    assert_eq!(
        choose_afir_normalization(|option| {
            probes.push(option.to_owned());
            Ok(())
        })
        .unwrap(),
        "irnorm=-1"
    );
    assert_eq!(probes, ["irnorm=-1"]);

    probes.clear();
    assert_eq!(
        choose_afir_normalization(|option| {
            probes.push(option.to_owned());
            if option == "gtype=none" {
                Ok(())
            } else {
                Err(Error::Raw(mpv_error::Command))
            }
        })
        .unwrap(),
        "gtype=none"
    );
    assert_eq!(probes, ["irnorm=-1", "gtype=none"]);
    assert!(choose_afir_normalization(|_| Err(Error::Raw(mpv_error::Command))).is_err());
}

#[test]
fn gain_and_pitch_share_one_chain() {
    // The bug this exists for: either setter clobbering the other's filter.
    assert_eq!(af_chain(None, 0, 1.0, None), "");
    assert_eq!(
        af_chain(Some(-3.5), 0, 1.0, None),
        "@gain:lavfi=[volume=-3.5dB,alimiter=limit=1:level=disabled:latency=1]"
    );
    assert_eq!(
        af_chain(Some(4.0), 0, 1.0, None),
        "@gain:lavfi=[volume=4dB,alimiter=limit=1:level=disabled:latency=1]"
    );
    assert!(af_chain(None, 12, 1.0, None).contains("pitch-scale=2,lavfi=[alimiter"));
    let chain = af_chain(Some(-6.0), -12, 1.0, None);
    assert!(chain.starts_with("@gain:lavfi=[volume=-6dB,"));
    assert!(chain.contains("pitch-scale=0.5,lavfi=[alimiter"));
    // One semitone up is the twelfth root of two.
    assert!(af_chain(None, 1, 1.0, None).contains("1.0594630943592953,"));
}

#[test]
fn equalizer_bypasses_at_flat_and_leads_the_gain() {
    use super::EqConfig;
    assert_eq!(af_chain(None, 0, 1.0, Some(&super::Rack::from_eq(EqConfig::default()))), "");
    let eq = EqConfig::graphic10(&[6.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -3.0]);
    let chain = af_chain(Some(-2.0), 0, 1.0, Some(&super::Rack::from_eq(eq.clone())));
    assert!(chain.starts_with("@rack:lavfi=[aformat=sample_fmts=dblp,"), "{chain}");
    assert!(
        chain.ends_with("@gain:lavfi=[volume=-2dB,alimiter=limit=1:level=disabled:latency=1]"),
        "{chain}"
    );
    assert_eq!(chain.matches("equalizer@b").count(), 10);
    assert_eq!(eq.gains10()[0], 6.0);
}

/// A 1 kHz tone on `ao=null`, its level read from the analyzer's `astats` behind the EQ.
fn tone() -> (tempfile::TempDir, super::Player) {
    let dir = tempfile::tempdir().unwrap();
    let p = super::Player::new(dir.path().to_str().unwrap()).unwrap();
    p.mpv().set_property("ao", "null").unwrap();
    p.load("av://lavfi:sine=frequency=1000", &Default::default(), None, None, false).unwrap();
    let _ = p.play();
    p.set_spectrum(true).unwrap();
    (dir, p)
}

/// A song with a silent intro must be heard as soon as its fade starts, not seconds later:
/// by then the outgoing one has ended and nothing sounds at all.
#[test]
fn a_preloaded_track_skips_its_silent_start() {
    let (dir, p) = tone();
    // 3 s of nothing, then 3 s of a tone, mono 16-bit at 8 kHz.
    let (rate, secs) = (8000u32, 6u32);
    let data: Vec<u8> = (0..rate * secs)
        .flat_map(|i| {
            (if i < 3 * rate { 0i16 } else { 8000 - 16000 * (i / 8 % 2) as i16 }).to_le_bytes()
        })
        .collect();
    let mut wav = b"RIFF".to_vec();
    wav.extend((36 + data.len() as u32).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    for v in [16, 0x0001_0001, rate, rate * 2, 0x0010_0002] {
        wav.extend(u32::to_le_bytes(v));
    }
    wav.extend(b"data");
    wav.extend((data.len() as u32).to_le_bytes());
    wav.extend(data);
    let path = dir.path().join("intro.wav");
    std::fs::write(&path, wav).unwrap();

    p.set_crossfade(Some(2.0));
    p.enqueue(path.to_str().unwrap()).unwrap();
    let next = p.idle_mpv().unwrap();
    next.set_property("ao-null-untimed", false).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(500));
    next.set_property("pause", false).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(600));
    let at = next.get_property::<f64>("time-pos").unwrap();
    assert!(at > 3.0, "still in the silent intro at {at:.2} s");
}

/// RMS dBFS of the left channel, once what was buffered before the last change has gone.
fn rms(p: &super::Player) -> f64 {
    std::thread::sleep(std::time::Duration::from_millis(500));
    // A reopened graph or output can be later than that on a loaded machine.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    let node = loop {
        match p.mpv().get_property::<super::MpvNode>("af-metadata/viz") {
            Ok(node) => break node,
            Err(e) => assert!(std::time::Instant::now() < deadline, "no af-metadata/viz: {e}"),
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    let map = node.map().unwrap();
    map.into_iter()
        .find(|(k, _)| *k == "lavfi.astats.1.RMS_level")
        .and_then(|(_, v)| v.str().and_then(|s| s.parse().ok()))
        .expect("no RMS in af-metadata/viz")
}

fn one_band(kind: super::EqType, f: f64, g: f64, q: f64) -> super::EqConfig {
    super::EqConfig {
        on: true,
        mode: super::EqMode::Parametric,
        bands: vec![super::EqBand { kind, f, g, q, ..Default::default() }],
        ..Default::default()
    }
}

/// `af-command` reaches the running graph and moves the level, with `af` left as it was
/// and the deck built
/// later still gets the retuned graph.
#[test]
fn eq_parameters_retune_live() {
    let (_dir, p) = tone();
    let base = rms(&p);
    let mut eq = one_band(super::EqType::Peak, 1000.0, 0.0, 1.0);
    eq.preamp = -6.0;
    p.set_eq(eq.clone()).unwrap();
    let af = || p.mpv().get_property::<String>("af").unwrap();
    let stored = af();
    let mut step = |what: &str, change: &dyn Fn(&mut super::EqConfig), want: f64| {
        change(&mut eq);
        p.set_eq(eq.clone()).unwrap();
        let got = rms(&p) - base;
        eprintln!("live {what}: {got:+.2} dB (want {want:+})");
        assert!((got - want).abs() < 0.3, "{what}: {got} dB, want {want}");
    };
    step("start", &|_| {}, -6.0);
    step("gain", &|e| e.bands[0].g = 12.0, 6.0);
    assert_eq!(af(), stored, "a parameter change rebuilt the graph");
    step("frequency", &|e| e.bands[0].f = 20.0, -6.0);
    step("frequency back", &|e| e.bands[0].f = 1000.0, 6.0);
    step("bypass", &|e| e.bands[0].on = false, -6.0);
    step("bypass off", &|e| e.bands[0].on = true, 6.0);
    step("preamp", &|e| e.preamp = -9.0, 3.0);
    step("out", &|e| e.out = 2.0, 5.0);
    assert_eq!(af(), stored);

    // The deck built later takes the same graph.
    let b = p.idle_mpv().unwrap();
    super::preload(&p.decks, &b, "av://lavfi:sine=frequency=440").unwrap();
    let b_af = b.get_property::<String>("af").unwrap();
    assert!(b_af.contains(":g=12") && b_af.contains("volume=2dB"), "{b_af}");

    p.set_eq(super::EqConfig::default()).unwrap();
    assert!(!af().contains("@rack") && !b.get_property::<String>("af").unwrap().contains("@rack"));
}

/// The linked FFmpeg accepts a graph with every effect (and two equalizers), and every command
/// of a retune.
#[test]
fn every_effect_builds_and_retunes() {
    use super::{Effect, Module, Rack};
    let (_dir, p) = tone();
    let eq = || Effect::Equalizer(one_band(super::EqType::Peak, 1000.0, 3.0, 1.0));
    let modules = [
        eq(),
        eq(),
        Effect::Bass(Default::default()),
        Effect::Treble(Default::default()),
        Effect::Compressor(Default::default()),
        Effect::Limiter(Default::default()),
        Effect::Stereo(Default::default()),
        Effect::Highpass(Default::default()),
        Effect::Lowpass(Default::default()),
        Effect::Gate(Default::default()),
        Effect::Deesser(Default::default()),
        Effect::Exciter(Default::default()),
        Effect::BassEnhancer(Default::default()),
        Effect::Crystalizer(Default::default()),
        Effect::AutoGain(Default::default()),
        Effect::Crossfeed(Default::default()),
        Effect::Echo(Default::default()),
        Effect::Room(Default::default()),
        Effect::Multiband(Default::default()),
        Effect::Clipper(Default::default()),
        Effect::MultiClipper(Default::default()),
        // A soloed band and a muted one: the silenced branches must still build.
        Effect::Multiband({
            let mut m = super::Multiband::default();
            m.bands[0].solo = 1.0;
            m.bands[2].mute = 1.0;
            m.bands[1].upward = 1.0;
            m.bands[1].mix = 0.5;
            m
        }),
    ]
    .map(|effect| Module { id: String::new(), on: true, effect })
    .into();
    let rack = Rack { v: 2, modules, loud: false }.sanitized();
    let chain = rack.chain().unwrap();
    eprintln!("{chain}");
    super::validate_lavfi(&chain).unwrap();
    p.set_rack(rack.clone()).unwrap();
    let mut next = rack.clone();
    for m in &mut next.modules {
        match &mut m.effect {
            Effect::Equalizer(e) => e.bands[0].g = -3.0,
            Effect::Bass(s) | Effect::Treble(s) => s.gain = 2.0,
            Effect::Compressor(c) => c.ratio = 3.0,
            Effect::Limiter(l) => l.ceiling = -3.0,
            Effect::Stereo(s) => s.width = 1.5,
            Effect::Highpass(h) => h.freq = 80.0,
            Effect::Lowpass(l) => l.freq = 9000.0,
            Effect::Gate(g) => g.range = -12.0,
            Effect::Exciter(e) => e.amount = 2.0,
            Effect::BassEnhancer(b) => b.cutoff = 150.0,
            Effect::Crystalizer(c) => c.intensity = 3.0,
            Effect::AutoGain(a) => a.maxgain = 6.0,
            Effect::Crossfeed(c) => c.strength = 0.6,
            Effect::Deesser(_)
            | Effect::Echo(_)
            | Effect::Room(_)
            | Effect::Multiband(_)
            | Effect::Clipper(_)
            | Effect::MultiClipper(_) => {}
        }
    }
    let commands = rack.live_diff(&next).expect("tunable");
    assert!(commands.len() >= 14, "{commands:?}");
    // mpv builds the graph on its own thread: a command sent before it stands is refused.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while let Err(e) = super::send_rack_commands(p.mpv(), &commands) {
        assert!(std::time::Instant::now() < deadline, "af-command refused: {e:?}");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// Every single-filter module takes `af-command`: the level moves as predicted while `af`
/// stays as it was, and a seek and a new file keep the retuned value.
#[test]
fn rack_modules_retune_live() {
    use super::{Compressor, Effect, Limiter, Module, Rack, Shelf, Stereo};
    let (_dir, p) = tone();
    let load = |url: &str| {
        p.set_rack(Rack::default()).unwrap();
        p.load(url, &Default::default(), None, None, false).unwrap();
        let _ = p.play();
    };
    let set = |effect: Effect| {
        p.set_rack(Rack {
            v: 2,
            modules: vec![Module { id: String::new(), on: true, effect }],
            loud: false,
        })
        .unwrap()
    };
    let af = || p.mpv().get_property::<String>("af").unwrap();
    // `steps` are (parameters, expected dB against the dry source); the first one is built
    // with `af set`, the rest must arrive by command.
    let run = |url: &str, steps: &[(Effect, f64)]| {
        load(url);
        let base = rms(&p);
        let mut stored = String::new();
        for (i, (effect, want)) in steps.iter().enumerate() {
            set(effect.clone());
            let got = rms(&p) - base;
            eprintln!("{} step {i}: {got:+.2} dB (want {want:+.2})", effect.id());
            // The compressor's envelope sits above the RMS (fast attack, slow release), and a
            // 40 Hz tone's per-frame RMS wobbles.
            let slack = if effect.id() == "compressor" { 2.5 } else { 0.9 };
            assert!((got - want).abs() < slack, "{} step {i}: {got}, want {want}", effect.id());
            if i == 0 {
                stored = af();
            } else {
                assert_eq!(af(), stored, "{} rebuilt the graph", effect.id());
            }
        }
    };
    // 1 kHz, -18 dBFS peak.
    let mid = "av://lavfi:sine=frequency=1000";
    let low = "av://lavfi:sine=frequency=40";
    let high = "av://lavfi:sine=frequency=15000:sample_rate=48000";
    let side = "av://lavfi:aevalsrc=0.1*sin(2*PI*1000*t)|-0.1*sin(2*PI*1000*t)";
    let shelf = |gain, freq| Shelf { gain, freq, ..Default::default() };
    let bass = |g, f| Effect::Bass(shelf(g, f));
    run(low, &[(bass(0.0, 200.0), 0.0), (bass(12.0, 200.0), 12.0), (bass(-6.0, 200.0), -6.0)]);
    let treble = |g| Effect::Treble(shelf(g, 5000.0));
    run(high, &[(treble(0.0), 0.0), (treble(12.0), 12.0), (treble(-6.0), -6.0)]);
    let comp = |threshold, ratio, makeup| {
        Effect::Compressor(Compressor { threshold, ratio, makeup, ..Default::default() })
    };
    // The level over the threshold is divided by the ratio. lavfi's sine is 1/8 of full
    // scale: -21.07 dBFS RMS, which is what the default RMS detector sees.
    let over = |t: f64| -21.07 - t;
    run(
        mid,
        &[
            (comp(0.0, 2.0, 0.0), 0.0),
            (comp(-41.07, 2.0, 0.0), -over(-41.07) / 2.0),
            (comp(-41.07, 10.0, 0.0), -over(-41.07) * 0.9),
            (comp(-41.07, 10.0, 6.0), -over(-41.07) * 0.9 + 6.0),
        ],
    );
    let lim = |ceiling| Effect::Limiter(Limiter { ceiling, release: 50.0 });
    run(mid, &[(lim(0.0), 0.0), (lim(-24.0), -24.0 + 18.06), (lim(0.0), 0.0)]);
    let st = |width, balance| Effect::Stereo(Stereo { width, balance });
    run(side, &[(st(1.0, 0.0), 0.0), (st(0.5, 0.0), -6.02), (st(1.0, 0.5), -6.02)]);
    let bal =
        |balance| Effect::Equalizer(super::EqConfig { on: true, balance, ..Default::default() });
    run(mid, &[(bal(0.1), -0.92), (bal(0.5), -6.02)]);

    // Retuned by command, then a seek and a new file: still the retuned value.
    load(mid);
    let base = rms(&p);
    set(lim(0.0));
    let _ = rms(&p);
    set(lim(-24.0));
    p.seek(0.0).unwrap();
    let seeked = rms(&p) - base;
    p.load(mid, &Default::default(), None, None, false).unwrap();
    let _ = p.play();
    let reloaded = rms(&p) - base;
    eprintln!("after seek {seeked:+.2} dB, after load {reloaded:+.2} dB (want -5.94)");
    assert!((seeked + 5.94).abs() < 0.8 && (reloaded + 5.94).abs() < 0.8);
    // A seek that does not go through `Player::seek`, like repeat-one's.
    set(lim(0.0));
    p.mpv().command("seek", &["0", "absolute"]).unwrap();
    let own = rms(&p) - base;
    assert!(own.abs() < 0.8, "after mpv's own seek: {own}");
}

/// The magnitude `eq-curve.ts` draws (RBJ cookbook, alpha = sin w0 / 2Q for every type)
/// is what FFmpeg's filters do.
#[test]
fn mpv_accepts_the_vocal_cut() {
    super::validate_lavfi(&super::vocal_cut_filter()).unwrap();
}

#[test]
fn filters_match_the_rbj_curve() {
    use super::EqType::{self, *};

    fn expected(kind: EqType, f0: f64, g: f64, q: f64) -> f64 {
        let (fs, f) = (44100.0, 1000.0);
        let w0 = std::f64::consts::TAU * f0 / fs;
        let (c, alpha, a) = (w0.cos(), w0.sin() / (2.0 * q), 10f64.powf(g / 40.0));
        let beta = 2.0 * a.sqrt() * alpha;
        let poles = [1.0 + alpha, -2.0 * c, 1.0 - alpha];
        let (b, d) = match kind {
            Peak => (
                [1.0 + alpha * a, -2.0 * c, 1.0 - alpha * a],
                [1.0 + alpha / a, -2.0 * c, 1.0 - alpha / a],
            ),
            LowShelf => (
                [
                    a * ((a + 1.0) - (a - 1.0) * c + beta),
                    2.0 * a * ((a - 1.0) - (a + 1.0) * c),
                    a * ((a + 1.0) - (a - 1.0) * c - beta),
                ],
                [
                    (a + 1.0) + (a - 1.0) * c + beta,
                    -2.0 * ((a - 1.0) + (a + 1.0) * c),
                    (a + 1.0) + (a - 1.0) * c - beta,
                ],
            ),
            HighShelf => (
                [
                    a * ((a + 1.0) + (a - 1.0) * c + beta),
                    -2.0 * a * ((a - 1.0) + (a + 1.0) * c),
                    a * ((a + 1.0) + (a - 1.0) * c - beta),
                ],
                [
                    (a + 1.0) - (a - 1.0) * c + beta,
                    2.0 * ((a - 1.0) - (a + 1.0) * c),
                    (a + 1.0) - (a - 1.0) * c - beta,
                ],
            ),
            LowPass => ([(1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0], poles),
            HighPass => ([(1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0], poles),
            BandPass => ([alpha, 0.0, -alpha], poles),
            Notch => ([1.0, -2.0 * c, 1.0], poles),
        };
        let w = std::f64::consts::TAU * f / fs;
        let power = |k: [f64; 3]| {
            let re = k[0] + k[1] * w.cos() + k[2] * (2.0 * w).cos();
            let im = k[1] * w.sin() + k[2] * (2.0 * w).sin();
            re * re + im * im
        };
        10.0 * (power(b) / power(d)).log10()
    }

    let (_dir, p) = tone();
    let base = rms(&p);
    for (kind, f0, q) in [
        (LowShelf, 1000.0, 0.707),
        (LowShelf, 600.0, 2.0),
        (HighShelf, 1000.0, 0.707),
        (HighShelf, 1600.0, 2.0),
        (Peak, 1400.0, 1.41),
        (LowPass, 700.0, 0.707),
        (HighPass, 1400.0, 0.707),
        (BandPass, 700.0, 2.0),
        (Notch, 800.0, 1.0),
    ] {
        p.set_eq(one_band(kind, f0, 12.0, q)).unwrap();
        let got = rms(&p) - base;
        let want = expected(kind, f0, 12.0, q);
        eprintln!("{kind:?} f0={f0} q={q}: measured {got:+.2} dB, RBJ {want:+.2} dB");
        assert!((got - want).abs() < 0.3, "{kind:?} {f0} {q}: {got} vs {want}");
    }
}

#[test]
fn cold_gain_updates_skip_filter_probes() {
    use super::{Player, Reverb, FILTER_PROBES};

    let dir = tempfile::tempdir().unwrap();
    let p = Player::new(dir.path().to_str().unwrap()).unwrap();
    assert!(p.mpv().get_property::<super::MpvNode>("audio-out-params").is_err());
    let before = FILTER_PROBES.get();
    for gain in [Some(-7.7), Some(6.0), None] {
        p.set_gain(gain).unwrap();
    }
    assert_eq!(FILTER_PROBES.get(), before, "gain-only updates started a temporary mpv");

    // Cold effect chains still need validation even though no track is decoded yet.
    p.set_pitch(1).unwrap();
    assert_eq!(FILTER_PROBES.get(), before + 1, "Rubber Band was not probed");
    let reverb = Reverb { enabled: true, wet: 0, ..Reverb::default() };
    p.set_playback_params(1.0, 0, reverb).unwrap();
    assert_eq!(FILTER_PROBES.get(), before + 2, "reverb was not probed");
}

#[test]
fn reverb_assets_are_reused_and_recreated_when_missing() {
    let dir = tempfile::tempdir().unwrap();
    let p = super::Player::new(dir.path().to_str().unwrap()).unwrap();
    p.set_playback_params(1.0, 0, reverb(3)).unwrap();
    let asset = super::reverb_path(&p.decks, 3);
    let embedded = super::REVERB_PRESETS[2].1;
    assert!(std::fs::read(&asset).unwrap() == embedded);
    p.set_playback_params(1.0, 0, reverb(0)).unwrap();

    // Valid extra WAV padding must not trigger a content comparison and rewrite.
    let mut cached = embedded.to_vec();
    cached.extend_from_slice(b"JUNK\0\0\0\0");
    let size = (cached.len() as u32 - 8).to_le_bytes();
    cached[4..8].copy_from_slice(&size);
    std::fs::write(&asset, &cached).unwrap();
    p.set_playback_params(0.8, 0, reverb(3)).unwrap();
    assert!(std::fs::read(&asset).unwrap() == cached, "existing IR was rewritten");
    p.set_playback_params(1.0, 0, reverb(0)).unwrap();

    std::fs::remove_file(&asset).unwrap();
    p.set_playback_params(1.0, 0, reverb(3)).unwrap();
    assert!(std::fs::read(&asset).unwrap() == embedded, "missing IR was not restored");

    std::fs::remove_file(&asset).unwrap();
    p.set_gain(Some(-3.0)).unwrap();
    assert!(std::fs::read(&asset).unwrap() == embedded, "gain update did not restore the IR");

    std::fs::write(&asset, &embedded[..44]).unwrap();
    p.set_playback_params(0.8, 0, reverb(3)).unwrap();
    assert!(std::fs::read(&asset).unwrap() == embedded, "truncated IR was not repaired");
}

/// Everything above is string-building; this drives a real libmpv and reads `af` back out of
/// it, because the questions that matter ("is the gain still in the chain", "what does mpv keep
/// when it rejects a chain") are answered by mpv, not by us. Nothing is played, so no audio
/// device is opened. Exercise changes and rollback on the same player instance.
#[test]
fn mpv_keeps_the_gain_through_pitch_changes_and_failures() {
    use super::{Error, Player, NO_RUBBERBAND};

    let dir = std::env::temp_dir().join("limusic-af-test");
    std::fs::create_dir_all(&dir).unwrap();
    let p = Player::new(dir.to_str().unwrap()).expect("libmpv");
    let af = || p.mpv().get_property::<String>("af").unwrap();
    assert_eq!(p.decks.speed(), 1.0);

    // `stream-lavf-o` is the one option here mpv could reject outright (it isn't a plain
    // flag), and `new` is infallible-by-expect at the call site, so a rejection would be a
    // panic on launch. Read it back: the reconnect settings are what keeps a seek in a long
    // stream from killing the track.
    let lavf = p.mpv().get_property::<String>("stream-lavf-o").unwrap();
    assert!(lavf.contains("reconnect=1"), "reconnect options missing: {lavf}");
    assert!(lavf.contains("reconnect_on_network_error=1"), "{lavf}");
    // Without this ffmpeg soft-seeks (drains the response body) instead of opening a new
    // connection, which stalls a deep seek in a long stream (issue #188).
    assert!(lavf.contains("short_seek_size=1"), "soft-seek guard missing: {lavf}");
    // What bounds the retries on every FFmpeg, the AppImage's 6.1 included (issue #188):
    // see `new_mpv` and `a_connection_dying_at_the_same_byte_ends_the_track`.
    assert!(lavf.contains("reconnect_delay_max=2"), "retry bound missing: {lavf}");

    // The proxy has to reach the audio bytes, not just the API calls (#241), and a proxy mpv
    // takes but ffmpeg ignores is worse than none: it looks applied and streams direct.
    p.set_http_proxy(Some("http://127.0.0.1:8080")).unwrap();
    assert_eq!(p.mpv().get_property::<String>("http-proxy").unwrap(), "http://127.0.0.1:8080");
    p.set_http_proxy(Some("socks5://127.0.0.1:1080")).unwrap();
    assert_eq!(
        p.mpv().get_property::<String>("http-proxy").unwrap(),
        "http://127.0.0.1:8080",
        "a socks proxy must not replace a usable one"
    );
    p.set_http_proxy(Some("https://127.0.0.1:8443")).unwrap();
    assert_eq!(
        p.mpv().get_property::<String>("http-proxy").unwrap(),
        "http://127.0.0.1:8080",
        "ffmpeg gates proxying on a literal http:// prefix, so https must be refused too"
    );
    p.set_http_proxy(None).unwrap();
    assert_eq!(p.mpv().get_property::<String>("http-proxy").unwrap(), "");

    // Gapless audio only keeps the output device open. The appended remote file also has to
    // be opened before the current track reaches EOF, or its HTTP/demux startup becomes an
    // audible pause at the boundary.
    assert!(
        p.mpv().get_property::<bool>("prefetch-playlist").unwrap(),
        "gapless lookahead prefetch is disabled"
    );
    assert_eq!(
        p.mpv().get_property::<String>("demuxer").unwrap(),
        "lavf",
        "native Matroska demuxing reintroduces a boundary sample"
    );

    // Seek latency. A 12 MiB back buffer was pruned well before a long mix ended, so a backward
    // seek hit the network and stalled; the default 1 s buffering gate is most of the rest of
    // the post-seek wait. Read both back so a silently-rejected value fails here.
    assert_eq!(
        p.mpv().get_property::<i64>("demuxer-max-back-bytes").unwrap(),
        64 * 1024 * 1024,
        "back buffer reverted to mpv's default"
    );
    // mpv stores this as a float, so the read-back is 0.30000001..., not 0.3 exactly.
    let cpw: f64 = p.mpv().get_property("cache-pause-wait").unwrap_or(-1.0);
    assert!((cpw - 0.3).abs() < 1e-6, "buffering gate reverted to mpv's default, got {cpw}");

    // The mpv log request is a raw FFI call libmpv2 doesn't wrap, and the whole point of it is
    // that someone reproducing a bug gets lines out of a shipped build. Check mpv takes the
    // level a reproduction run would ask for, and that a wrong one is reported rather than
    // silently doing nothing.
    use super::request_mpv_log_at;
    assert!(request_mpv_log_at(p.mpv(), "v"), "mpv refused the verbose log level");
    assert!(request_mpv_log_at(p.mpv(), "warn"), "mpv refused the default log level");
    assert!(!request_mpv_log_at(p.mpv(), "louder"), "a bogus level must not report success");

    // 1. Loudness normalization, then a pitch round trip. The gain has to survive both steps.
    p.set_gain(Some(-7.7)).unwrap();
    assert!(af().contains("volume=-7.7dB"), "gain missing: {}", af());
    p.set_pitch(2).unwrap();
    assert!(af().contains("volume=-7.7dB"), "pitch dropped the gain: {}", af());
    assert!(af().contains("rubberband"), "pitch missing: {}", af());
    p.set_pitch(0).unwrap();
    assert!(af().contains("volume=-7.7dB"), "reset dropped the gain: {}", af());
    assert!(!af().contains("rubberband"), "pitch 0 left a filter behind: {}", af());

    // 2. Gapless advance: the orchestrator retunes the gain for the next track (state.rs, the
    // `lookahead_gain` take). A pitch the user set must not fall out of the chain when it does.
    p.set_pitch(-5).unwrap();
    p.set_gain(Some(-2.5)).unwrap();
    assert!(af().contains("volume=-2.5dB"), "retune missed: {}", af());
    assert!(af().contains("rubberband"), "retune dropped the pitch: {}", af());
    p.set_pitch(0).unwrap();

    // 3. A libmpv without librubberband. mpv rejects the chain wholesale, so this is also the
    // case where loudness normalization could silently disappear.
    let before = af();
    NO_RUBBERBAND.set(true);
    let err = p.set_pitch(3).unwrap_err();
    NO_RUBBERBAND.set(false);
    // The user is told, in words. mpv's own answer is `Raw(-9)`, which says nothing.
    assert!(matches!(err, Error::NoPitchFilter), "rejection must surface: {err}");
    assert_eq!(err.to_string(), "Tempo and pitch adjustment aren't available in this build");
    // mpv never applied the bad chain, and the rollback re-applied the good one either way.
    assert_eq!(af(), before, "a rejected pitch changed the live chain");
    assert!(af().contains("volume=-2.5dB"), "normalization lost: {}", af());
    // And the rolled-back state is clean: the next per-track retune is gain-only, not a
    // permanently poisoned chain that fails from here on.
    p.set_gain(Some(-4.0)).unwrap();
    let after = af(); // mpv hands the chain back in its own escaped form, hence `contains`
    assert!(after.contains("volume=-4dB"), "retune after a rejection failed: {after}");
    assert!(!after.contains("rubberband"), "stored pitch survived the rollback: {after}");

    // A refused tempo update must leave the live settings and filter chain intact.
    let before = af();
    NO_RUBBERBAND.set(true);
    let err = p.set_speed(0.8).unwrap_err();
    NO_RUBBERBAND.set(false);
    assert!(matches!(err, Error::NoPitchFilter));
    assert_eq!(p.playback_params(), (1.0, 0, reverb(0)));
    assert_eq!(p.decks.speed(), 1.0, "rejected tempo changed crossfade timing");
    assert_eq!(p.mpv().get_property::<f64>("speed").unwrap(), 1.0);
    assert_eq!(af(), before, "rejected tempo changed the live chain");

    // 4. A boosted track: mpv (and its ffmpeg) must accept the limiter, or the gain is lost.
    p.set_gain(Some(6.0)).unwrap();
    assert!(af().contains("alimiter"), "boost went in without its limiter: {}", af());

    // Reverb joins the same chain; retuning a track must preserve both session effects.
    p.set_playback_params(0.8, -3, reverb(3)).unwrap();
    assert_eq!(p.decks.speed(), 0.8);
    p.set_gain(Some(-3.0)).unwrap();
    assert!(af().contains("afir") && af().contains("rubberband") && af().contains("volume=-3dB"));
    let before = af();
    NO_RUBBERBAND.set(true);
    let rejected = p.set_playback_params(1.2, 4, reverb(5));
    NO_RUBBERBAND.set(false);
    assert!(rejected.is_err());
    assert_eq!(p.playback_params(), (0.8, -3, reverb(3)));
    assert_eq!(p.decks.speed(), 0.8, "rejected effects changed crossfade timing");
    assert_eq!(af(), before, "a refused effect changed the existing chain");
    assert_eq!(p.mpv().get_property::<f64>("speed").unwrap(), 0.8);
    for bad in [f64::NAN, f64::INFINITY, 0.0, 0.49, 3.0] {
        assert!(p.set_playback_params(bad, 0, reverb(0)).is_err());
    }
    p.set_playback_params(0.5, 0, reverb(0)).unwrap();
    assert_eq!(p.playback_params().0, 0.5);
    p.set_playback_params(0.8, -3, reverb(3)).unwrap();
    assert!(p.set_playback_params(1.0, 13, reverb(0)).is_err());
    assert!(p.set_playback_params(1.0, 0, reverb(7)).is_err());
    for bad in [
        super::Reverb { preset: 0, ..reverb(3) },
        super::Reverb { dry: 101, ..reverb(3) },
        super::Reverb { wet: 101, ..reverb(3) },
        super::Reverb { decay: f64::NAN, ..reverb(3) },
        super::Reverb { decay: 0.0, ..reverb(3) },
        super::Reverb { decay: 10.1, ..reverb(3) },
        super::Reverb { pre_delay: 201, ..reverb(3) },
        super::Reverb { damping: 499, ..reverb(3) },
        super::Reverb { damping: 20001, ..reverb(3) },
        super::Reverb { reflections: 101, ..reverb(3) },
    ] {
        assert!(p.set_playback_params(1.0, 0, bad).is_err());
        assert_eq!(p.playback_params(), (0.8, -3, reverb(3)));
    }
    p.set_playback_params(1.0, 0, reverb(0)).unwrap();
    assert!(!af().contains("afir") && !af().contains("rubberband"));
}

#[test]
fn reverb_playback_clock_survives_seeks_and_live_controls() {
    use super::Player;
    use std::time::{Duration, Instant};

    let dir = std::env::temp_dir().join("limusic-reverb-clock-test");
    std::fs::create_dir_all(&dir).unwrap();
    let track = dir.join("tone.wav");
    // A seekable stereo/48 kHz fixture; the lavfi source demuxer cannot seek.
    let size = 60_u32 * 48000 * 4;
    let mut wav = Vec::with_capacity(size as usize + 44);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(size + 36).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt \x10\0\0\0\x01\0\x02\0");
    wav.extend_from_slice(&48000_u32.to_le_bytes());
    wav.extend_from_slice(&192000_u32.to_le_bytes());
    wav.extend_from_slice(b"\x04\0\x10\0data");
    wav.extend_from_slice(&size.to_le_bytes());
    for i in 0..60 * 48000 {
        let sample = (2000.0 * (i as f64 * 440.0 * std::f64::consts::TAU / 48000.0).sin()) as i16;
        wav.extend_from_slice(&sample.to_le_bytes());
        wav.extend_from_slice(&sample.to_le_bytes());
    }
    std::fs::write(&track, wav).unwrap();
    let p = Player::new(dir.to_str().unwrap()).unwrap();
    p.mpv().set_property("ao", "null").unwrap();
    p.mpv().set_property("ao-null-untimed", false).unwrap();
    p.set_playback_params(0.8, -1, reverb(3)).unwrap();
    p.load(track.to_str().unwrap(), &Default::default(), None, None, false).unwrap();
    p.play().unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while p.mpv().get_property::<f64>("time-pos").unwrap_or(0.0) < 0.1 {
        assert!(Instant::now() < deadline, "playback never started");
        std::thread::sleep(Duration::from_millis(20));
    }
    // Cover a slow-tempo seek, then a live tempo/pitch change with reverb still active.
    for (speed, pitch, room, seek) in [(0.8, -1, reverb(3), Some(10.0)), (1.2, 0, reverb(3), None)]
    {
        p.set_playback_params(speed, pitch, room).unwrap();
        if let Some(position) = seek {
            p.seek(position).unwrap();
        }
        // Settle the output buffer before measuring over two seconds, not a single chunk.
        std::thread::sleep(Duration::from_secs(1));
        let start = p.mpv().get_property::<f64>("time-pos").unwrap();
        if let Some(position) = seek {
            assert!((start - position - speed).abs() < 0.3, "seek landed at {start}");
        }
        // The slope through a hundred reads, not the two at either end: one read can be off by
        // a whole output chunk, and on a loaded CI runner two of them put a correct 1.2x at
        // 1.25.
        let wall = Instant::now();
        let reads: Vec<(f64, f64)> = (0..100)
            .map(|_| {
                std::thread::sleep(Duration::from_millis(20));
                let pos = p.mpv().get_property::<f64>("time-pos").unwrap();
                (wall.elapsed().as_secs_f64(), pos)
            })
            .collect();
        let n = reads.len() as f64;
        let (mt, mp) = reads.iter().fold((0.0, 0.0), |(t, q), (a, b)| (t + a / n, q + b / n));
        let rate = reads.iter().map(|(t, q)| (t - mt) * (q - mp)).sum::<f64>()
            / reads.iter().map(|(t, _)| (t - mt) * (t - mt)).sum::<f64>();
        eprintln!("tempo {speed}, pitch {pitch}, room {room:?}: clock rate {rate:.4}");
        assert!((rate - speed).abs() < 0.05, "wrong playback rate {rate}, expected {speed}");
        assert_eq!(p.mpv().get_property::<f64>("speed").unwrap(), speed);
    }
    p.mpv().command("stop", &[]).unwrap();
}

#[test]
fn reverb_renders_a_tail_and_updates_both_decks() {
    use super::Player;
    use std::collections::HashMap;
    use std::time::{Duration, Instant};
    // Logged mpv errors do not become PlayerEvent failures; capture this regression explicitly.
    use tracing_subscriber::fmt::MakeWriter;
    static LOG: std::sync::Mutex<Vec<u8>> = std::sync::Mutex::new(Vec::new());
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::WARN)
        .with_ansi(false)
        .with_thread_ids(true)
        .with_writer(|| LOG.make_writer())
        .finish();
    tracing::subscriber::set_global_default(subscriber).unwrap();
    // Exercise BOTH escaping levels and mpv's byte-length quoting, including non-ASCII.
    let dir = std::env::temp_dir().join("limusic-reverb é ' [room],; test");
    std::fs::create_dir_all(&dir).unwrap();
    let p = Player::new(dir.to_str().unwrap()).unwrap();
    p.mpv().set_property("ao", "pcm").unwrap();
    p.mpv().set_property("ao-pcm-waveheader", false).unwrap();
    p.mpv().set_property("audio-format", "s16").unwrap();
    p.mpv().set_property("audio-samplerate", 48000_i64).unwrap();
    p.mpv().set_property("audio-channels", "stereo").unwrap();
    p.mpv().set_property("gapless-audio", "no").unwrap();
    p.mpv().set_property("keep-open", true).unwrap();
    let mut render_index = 0;
    let tempo = std::cell::Cell::new(1.0);
    let padding = std::cell::Cell::new(4.0);
    let mut render = |controls: super::Reverb| {
        let output = dir.join(format!("render-{render_index}.pcm"));
        render_index += 1;
        p.mpv().set_property("ao-pcm-file", output.to_str().unwrap()).unwrap();
        p.set_playback_params(tempo.get(), 0, controls).unwrap();
        // Seeded broadband audio followed by silence checks actual level AND decay.
        p.pause().unwrap();
        p.load(
            &format!(
                "av://lavfi:anoisesrc=color=pink:amplitude=0.05:seed=42:d=0.4,apad=pad_dur={}",
                padding.get()
            ),
            &HashMap::new(),
            None,
            None,
            false,
        )
        .unwrap();
        p.play().unwrap(); // keep-open pauses at EOF; every render starts playing.
        let deadline = Instant::now() + Duration::from_secs(5);
        while !p.mpv().get_property::<bool>("eof-reached").unwrap_or(false) {
            assert!(
                Instant::now() < deadline,
                "{controls:?} never reached EOF (position={:?}, idle={:?})",
                p.mpv().get_property::<f64>("time-pos"),
                p.mpv().get_property::<bool>("idle-active")
            );
            std::thread::sleep(Duration::from_millis(10));
        }
        p.mpv().command("stop", &[]).unwrap();
        while p.mpv().get_property::<String>("path").is_ok() {
            assert!(Instant::now() < deadline, "render did not close");
            std::thread::sleep(Duration::from_millis(10));
        }
        let bytes = std::fs::read(&output).unwrap();
        let samples: Vec<i16> =
            bytes.chunks_exact(2).map(|s| i16::from_le_bytes([s[0], s[1]])).collect();
        assert!(
            samples.len() >= (48000.0 * 4.0 / tempo.get()) as usize,
            "render produced too little audio"
        );
        assert!(samples.iter().all(|s| s.unsigned_abs() < 32767), "render clipped");
        samples
    };
    let rms = |samples: &[i16], start: f64, end: f64| {
        let window = &samples[(start * 48000.0) as usize * 2..(end * 48000.0) as usize * 2];
        (window.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>() / window.len() as f64).sqrt()
    };
    let dry = render(reverb(0));
    let mut late = Vec::new();
    for preset in 1..=6 {
        let samples = render(reverb(preset));
        let ratio = rms(&samples, 0.1, 0.4) / rms(&dry, 0.1, 0.4);
        assert!(ratio >= 0.95, "preset {preset} changed song level: {ratio}");
        let tail = rms(&samples, 0.45, 0.6);
        assert!(tail > 1.0, "preset {preset} has no tail: {tail}");
        late.push(rms(&samples, 1.0, 1.3));
        eprintln!(
            "preset {preset}: song RMS ratio={ratio:.3}, tail={tail:.1}, late={:.1}",
            late.last().unwrap()
        );
    }
    assert!(late[4] > late[0] * 10.0, "large hall must linger longer than small room");

    // Controls must change their own signal path, without requiring a listening judgment.
    let half_dry = render(super::Reverb { dry: 50, wet: 0, ..reverb(3) });
    assert!((rms(&half_dry, 0.1, 0.4) / rms(&dry, 0.1, 0.4) - 0.5).abs() < 0.01);
    let muted = render(super::Reverb { dry: 0, wet: 0, ..reverb(3) });
    assert!(muted.iter().all(|s| *s == 0), "zero dry/wet must mute both paths");
    let wet_controls = super::Reverb { dry: 0, wet: 100, ..reverb(3) };
    let wet = render(wet_controls);
    assert!(rms(&wet, 0.01, 0.05) > 1.0, "wet-only output lost its reflections");
    let delayed = render(super::Reverb { pre_delay: 100, ..wet_controls });
    assert_eq!(rms(&delayed, 0.0, 0.1), 0.0, "pre-delay must delay only the wet path");
    assert!(rms(&delayed, 0.11, 0.15) > 1.0);
    let no_reflections = render(super::Reverb { reflections: 0, ..wet_controls });
    assert_eq!(
        rms(&no_reflections, 0.0, 0.07),
        0.0,
        "early reflection control did not silence the early IR"
    );
    assert!(rms(&no_reflections, 0.45, 0.6) > 1.0, "early control removed the late tail");
    let short = render(super::Reverb { decay: 0.3, ..wet_controls });
    let long = render(super::Reverb { decay: 3.0, ..wet_controls });
    assert!(rms(&long, 1.0, 1.3) > rms(&short, 1.0, 1.3) + 1.0, "decay did not extend the tail");
    let dark = render(super::Reverb { damping: 500, ..wet_controls });
    let bright = render(super::Reverb { damping: 20000, ..wet_controls });
    let high_energy = |samples: &[i16]| {
        samples[9600..38400]
            .windows(3)
            .map(|s| (f64::from(s[2]) - f64::from(s[0])).powi(2))
            .sum::<f64>()
    };
    assert!(
        high_energy(&dark) < high_energy(&bright) * 0.5,
        "damping did not reduce high frequencies"
    );

    // Reverb follows stretching: its envelope and pre-delay use listening seconds.
    let tail_drop = |samples: &[i16], end: f64| {
        20.0 * (rms(samples, end + 0.6, end + 0.75) / rms(samples, end + 0.1, end + 0.25)).log10()
    };
    let reference_drop = tail_drop(&wet, 0.4);
    for speed in [0.5, 0.8, 1.2, 2.0] {
        tempo.set(speed);
        let samples = render(wet_controls);
        let duration = samples.len() as f64 / 48000.0 / 2.0;
        // Rubber Band rounds its real-time EOF flush to processing blocks:
        // https://breakfastquay.com/rubberband/integration.html
        // Ubuntu 24.04 renders 2.246667 s at 2x: 46.667 ms extra output (93.333 ms
        // in source time). Only that upper bound grows; other speeds and truncation
        // retain the original 80 ms source-time limit. The isolated stage comparison
        // checks that reverb and the speed adapter add no samples of their own.
        let error = duration * speed - 4.4;
        let max_extra = if speed == 2.0 { 0.10 } else { 0.08 };
        assert!(error > -0.08 && error < max_extra, "tempo {speed}: wrong duration {duration}");
        if speed == 2.0 {
            // A fixed EOF allowance must not hide an incorrect stretching rate.
            // Extra source silence should add exactly its scaled duration, apart
            // from block rounding, even if the graph has a fixed buffered tail.
            padding.set(8.0);
            let longer = render(wet_controls);
            padding.set(4.0);
            let added = (longer.len() as f64 - samples.len() as f64) / 48000.0 / 2.0;
            assert!((added - 4.0 / speed).abs() < 0.04, "tempo {speed}: added duration {added}");
        }
        let drop = tail_drop(&samples, 0.4 / speed);
        eprintln!("tempo {speed}: tail drop {drop:.2} dB, reference {reference_drop:.2} dB");
        assert!((drop - reference_drop).abs() < 5.0, "tempo {speed} changed room decay");
        let delayed = render(super::Reverb { pre_delay: 100, ..wet_controls });
        let added = (delayed.len() as f64 - samples.len() as f64) / 48000.0 / 2.0;
        assert!((added - 0.1).abs() < 0.01, "tempo {speed} changed pre-delay: {added}");
    }
    tempo.set(1.0);

    let other = p.idle_mpv().unwrap();
    other.set_property("ao", "null").unwrap();
    super::preload(&p.decks, &other, "av://lavfi:sine=f=440:d=3").unwrap();
    // During an overlap, the outgoing and incoming tracks keep their own normalization.
    p.set_gain(Some(-6.0)).unwrap();
    p.decks.active.store(1, std::sync::atomic::Ordering::SeqCst);
    p.set_gain(Some(-2.5)).unwrap();
    p.set_playback_params(0.8, -1, reverb(2)).unwrap();
    for deck in 0..2 {
        let m = p.decks.mpv(deck).unwrap();
        let chain = m.get_property::<String>("af").unwrap();
        assert!(chain.contains("afir"));
        assert!(chain.contains("rubberband"));
        assert!(chain.contains(if deck == 0 { "volume=-6dB" } else { "volume=-2.5dB" }));
        assert_eq!(m.get_property::<f64>("speed").unwrap(), 0.8);
    }
    p.set_pitch(0).unwrap();
    p.set_speed(1.2).unwrap();
    for deck in 0..2 {
        let m = p.decks.mpv(deck).unwrap();
        let chain = m.get_property::<String>("af").unwrap();
        assert!(chain.contains("afir") && chain.contains("rubberband"));
        assert!(chain.contains(if deck == 0 { "volume=-6dB" } else { "volume=-2.5dB" }));
        assert_eq!(m.get_property::<f64>("speed").unwrap(), 1.2);
    }
    p.set_speed(1.0).unwrap();
    for deck in 0..2 {
        let chain = p.decks.mpv(deck).unwrap().get_property::<String>("af").unwrap();
        assert!(chain.contains("afir"));
        assert!(!chain.contains("rubberband") && !chain.contains("scaletempo"));
    }
    p.set_playback_params(1.0, 0, reverb(0)).unwrap();
    for deck in 0..2 {
        assert!(!p.decks.mpv(deck).unwrap().get_property::<String>("af").unwrap().contains("afir"));
    }

    // An unwritable asset must not change the controls or poison the next filter update.
    let asset = super::reverb_path(&p.decks, 3);
    std::fs::remove_file(&asset).unwrap();
    std::fs::create_dir(&asset).unwrap();
    assert!(p.set_playback_params(0.8, 0, reverb(3)).is_err());
    assert_eq!(p.playback_params(), (1.0, 0, reverb(0)));
    std::fs::remove_dir(&asset).unwrap();
    p.set_playback_params(1.0, 0, reverb(3)).unwrap();
    // The subscriber is process-wide, and mpv says the first of these about any test that
    // changes the tempo of a dry track (Rubber Band, then its limiter). Keep what this player's
    // two event threads logged: each one is told apart by a file only this test fails to open.
    for deck in 0..2 {
        p.decks.mpv(deck).unwrap().command("loadfile", &["reverb-log-marker"]).unwrap();
    }
    let deadline = Instant::now() + Duration::from_secs(5);
    let log = loop {
        let log = String::from_utf8(LOG.lock().unwrap().clone()).unwrap();
        let threads: std::collections::HashSet<&str> = log
            .lines()
            .filter(|line| line.contains("reverb-log-marker"))
            .filter_map(|line| line.split_whitespace().find(|w| w.starts_with("ThreadId(")))
            .collect();
        if threads.len() == 2 {
            let mine = |line: &&str| threads.iter().any(|id| line.contains(id));
            break log.lines().filter(mine).collect::<Vec<_>>().join("\n");
        }
        assert!(Instant::now() < deadline, "no log from both decks: {log}");
        std::thread::sleep(Duration::from_millis(10));
    };
    assert!(!log.contains("speed changing filters before libavfilter"), "{log}");
    assert!(!log.contains("Channel layout is not set"), "{log}");
}

/// Issue #306: loading over a paused track must not return while that track is still loaded,
/// because the caller's play() comes next and would unpause it for a moment. Without the wait
/// in `load` this failed on every run here: mpv applies back-to-back calls before its core
/// thread gets to unload anything.
#[test]
fn load_over_a_paused_track_unloads_it_first() {
    use super::Player;
    use std::collections::HashMap;
    use std::time::{Duration, Instant};

    let dir = std::env::temp_dir().join("limusic-load-test");
    std::fs::create_dir_all(&dir).unwrap();
    let p = Player::new(dir.to_str().unwrap()).expect("libmpv");
    p.mpv().set_property("ao", "null").unwrap(); // no audio device needed
    let path = || p.mpv().get_property::<String>("path").ok();
    let old = "av://lavfi:sine=f=440:d=30";

    p.load(old, &HashMap::new(), None, None, false).unwrap();
    p.play().unwrap();
    let t = Instant::now();
    while path().as_deref() != Some(old) && t.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(path().as_deref(), Some(old), "the first track never loaded");
    p.pause().unwrap();

    for _ in 0..10 {
        p.load("av://lavfi:sine=f=1000:d=30", &HashMap::new(), Some(-3.0), None, false).unwrap();
        assert_ne!(path().as_deref(), Some(old), "load returned with the paused track loaded");
        p.load(old, &HashMap::new(), None, None, false).unwrap();
        let t = Instant::now();
        while path().as_deref() != Some(old) && t.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

#[test]
fn loadfile_start_is_a_file_local_option() {
    // No start: the plain 2-argument loadfile, unchanged.
    assert_eq!(loadfile_args("u", None, &[], true), vec!["\"u\"", "replace"]);
    // Anything at or below 0 is the default position, so it is not worth the option, and a
    // NaN or infinity must never reach mpv.
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(
            loadfile_args("u", Some(bad), &[], true),
            vec!["\"u\"", "replace"],
            "start={bad}"
        );
    }
    // On mpv 0.38+ the `index` positional has to be present for `options` to be read, and
    // before 0.38 it doesn't exist (issue #384).
    assert_eq!(
        loadfile_args("u", Some(605.0), &[], true),
        vec!["\"u\"", "replace", "-1", "\"start=605\""]
    );
    assert_eq!(
        loadfile_args("u", Some(605.0), &[], false),
        vec!["\"u\"", "replace", "\"start=605\""]
    );
    // Fractional resume positions are what `state::pending_seek` actually carries.
    assert_eq!(
        loadfile_args("u", Some(8.6155624669999), &[], true),
        vec!["\"u\"", "replace", "-1", "\"start=8.6155624669999\""]
    );
    // Per-file options ride in the same string, with or without a start.
    assert_eq!(
        loadfile_args("u", Some(60.5), &["demuxer-lavf-probe-info=no"], true),
        vec!["\"u\"", "replace", "-1", "\"start=60.5,demuxer-lavf-probe-info=no\""]
    );
    assert_eq!(
        loadfile_args("u", None, &["demuxer-lavf-probe-info=no"], false),
        vec!["\"u\"", "replace", "\"demuxer-lavf-probe-info=no\""]
    );
}

/// A playlist brings its own options to a load (#802); a file brings none and keeps the deck's.
#[test]
fn a_playlist_brings_its_options_a_file_none() {
    let hls =
        "https://manifest.googlevideo.com/api/manifest/hls_playlist/itag/234/playlist/index.m3u8";
    assert!(super::is_hls(hls));
    assert!(super::is_hls("https://x/live/index.m3u8?a=1"));
    assert!(!super::is_hls(
        "https://rr1---sn-x.googlevideo.com/videoplayback?mime=audio%2Fwebm&a=.m3u8"
    ));
    assert!(!super::is_hls("http://127.0.0.1:4000/token/a/dQw4w9WgXcQ"));
    assert!(!super::is_hls("/music/a.flac"));
    assert_eq!(
        loadfile_args(hls, Some(30.0), super::hls_opts(hls), true)[1..],
        ["replace", "-1", "\"start=30,stream-lavf-o=,demuxer-lavf-o=http_persistent=0\""]
    );
    assert_eq!(
        loadfile_args(hls, None, super::hls_opts(hls), false)[1..],
        ["replace", "\"stream-lavf-o=,demuxer-lavf-o=http_persistent=0\""]
    );
    assert_eq!(loadfile_args("u", None, super::hls_opts("u"), true), ["\"u\"", "replace"]);
}

#[test]
fn paths_survive_mpvs_command_parser() {
    // The bug this exists for: a space used to end the argument.
    assert_eq!(quoted("/music/My music/a, b.mp3"), "\"/music/My music/a, b.mp3\"");
    // Only backslash and double quote mean anything inside the quotes.
    assert_eq!(quoted(r#"/m/say "hi".mp3"#), r#""/m/say \"hi\".mp3""#);
    assert_eq!(quoted(r"C:\Music\x.mp3"), r#""C:\\Music\\x.mp3""#);
    // A stream URL is unchanged apart from the wrapper.
    assert_eq!(quoted("https://x/y?a=1&b=2"), "\"https://x/y?a=1&b=2\"");
}

/// The two halves of the crossfade decision: when it starts, and how loud each deck is
/// while it runs. Both are pure, and both have a failure mode you can hear.
#[test]
fn crossfade_timing_and_equal_power() {
    use super::{fade_due, fade_volume, ramp_progress};

    // A 5 s fade on a 3 minute track starts with 5 s to go, not before.
    assert_eq!(fade_due(5.0, 174.9, 180.0), None);
    assert_eq!(fade_due(5.0, 175.0, 180.0), Some(5.0));
    // Started late (a preload that only just landed): fade for what's left, not the setting.
    assert_eq!(fade_due(5.0, 179.5, 180.0), Some(0.5));
    // Off.
    assert_eq!(fade_due(0.0, 179.0, 180.0), None);
    // A fade longer than half the track is clamped, so it can't start before the previous
    // one has finished (a 10 s setting on a 12 s interlude).
    assert_eq!(fade_due(10.0, 5.0, 12.0), None);
    assert_eq!(fade_due(10.0, 6.0, 12.0), Some(6.0));
    // And it can only be as long as what's left. A lookahead that resolved slowly arrives
    // with 3 s to go: fade for 3, not 5, or the incoming track is still climbing 2 s after
    // the outgoing one has hit its own end.
    assert_eq!(fade_due(5.0, 177.0, 180.0), Some(3.0));
    // Right at (or past) the end there is nothing left to fade, and a negative length would
    // be worse than a cut.
    assert_eq!(fade_due(5.0, 180.0, 180.0), Some(0.0));
    assert_eq!(fade_due(5.0, 181.0, 180.0), Some(0.0));
    // Nothing mpv hasn't reported a real duration for: a live stream is 0, and `time-pos`
    // is NaN between files. Neither may trigger a fade.
    assert_eq!(fade_due(5.0, 10.0, 0.0), None);
    assert_eq!(fade_due(5.0, f64::NAN, 180.0), None);
    assert_eq!(fade_due(5.0, 10.0, f64::INFINITY), None);

    // The ramp goes by the clock: a step that comes late lands where the fade should be by
    // then, and the fade is over when its time is, however many steps it took to get there.
    let ms = std::time::Duration::from_millis;
    assert_eq!(ramp_progress(ms(750), 1.5), 0.5);
    assert_eq!(ramp_progress(ms(1500), 1.5), 1.0);
    assert_eq!(ramp_progress(ms(1950), 1.5), 1.0, "a stall must not overshoot");
    assert_eq!(ramp_progress(ms(50), 0.0), 1.0, "nothing left to fade is a cut");

    // Equal power: the two sides sum to the same power all the way through, so the middle of
    // an overlap is as loud as either end. (A linear-in-dB fade dips ~21 dB there.)
    let power = |t: f64| {
        let turn = t * std::f64::consts::FRAC_PI_2;
        let amp = |v: f64| (v / 100.0).powi(3); // mpv's own curve: volume → amplitude
        amp(fade_volume(100, turn.cos())).powi(2) + amp(fade_volume(100, turn.sin())).powi(2)
    };
    for step in 0..=10 {
        let p = power(step as f64 / 10.0);
        assert!((p - 1.0).abs() < 1e-9, "power dipped to {p} at {step}/10");
    }
    // It scales the user's own volume rather than jumping to full.
    assert_eq!(fade_volume(40, 1.0), perceptual_to_mpv(40));
    assert_eq!(fade_volume(40, 0.0), 0.0);
}

#[test]
fn crossfade_does_not_wait_for_effect_updates() {
    use super::{maybe_crossfade, Ordering, Player};
    use std::sync::mpsc;

    let dir = tempfile::tempdir().unwrap();
    let p = Player::new(dir.path().to_str().unwrap()).unwrap();
    p.mpv().set_property("ao", "null").unwrap();
    let incoming = p.idle_mpv().unwrap();
    incoming.set_property("ao", "null").unwrap();
    p.set_speed(0.8).unwrap();
    p.set_crossfade(Some(1.5));
    // An effects update may have reached the incoming deck before it commits its tempo.
    incoming.set_property("speed", 1.2).unwrap();
    for (position, active) in [(0.0, 0), (9.0, 1)] {
        p.decks.preloaded.store(true, Ordering::Release);
        let effects = p.decks.af.lock().unwrap();
        let decks = p.decks.clone();
        let (tx, rx) = mpsc::channel();
        let worker = std::thread::spawn(move || {
            maybe_crossfade(&decks, 0, position, 10.0);
            tx.send(()).unwrap();
        });
        let finished = rx.recv_timeout(std::time::Duration::from_secs(1));
        // Release before joining so a regression fails instead of hanging the test suite.
        drop(effects);
        worker.join().unwrap();
        assert!(finished.is_ok(), "crossfade blocked on effects at position {position}");
        assert_eq!(p.decks.active.load(Ordering::SeqCst), active);
        assert_eq!(incoming.get_property::<f64>("speed").unwrap(), 1.2);
    }
    p.stop().unwrap();
}

#[test]
fn volume_curve() {
    let db = |s| 60.0 * (perceptual_to_mpv(s) / 100.0).log10();
    assert_eq!(perceptual_to_mpv(0), 0.0); // hard mute, not just very quiet
    assert_eq!(perceptual_to_mpv(100), 100.0);
    assert!((db(50) + 21.21).abs() < 0.01);
    // The point of the curve: 1% has somewhere to go. The old 40 dB range bottomed out
    // here, which left anyone listening quietly pinned to the floor.
    assert!((db(1) + 59.10).abs() < 0.01);
    // Monotonic, and finer steps at the loud end than the quiet one.
    assert!((1..=100).all(|s| perceptual_to_mpv(s) > perceptual_to_mpv(s - 1)));
    assert!(db(100) - db(99) < db(2) - db(1));
}

#[test]
fn audio_device_errors_are_not_dead_streams() {
    use libmpv2::{mpv_error, Error};
    // The branch that decides whether a PC waking from sleep holds its place or walks the
    // whole queue playing every track it touches (issue #267).
    assert!(is_ao_init_failed(&Error::Raw(mpv_error::AoInitFailed)));
    assert!(is_ao_init_failed(&Error::Loadfile {
        error: std::rc::Rc::new(Error::Raw(mpv_error::AoInitFailed))
    }));
    // A dead or expired stream URL still has to reach the fallback clients.
    assert!(!is_ao_init_failed(&Error::Raw(mpv_error::LoadingFailed)));
    assert!(!is_ao_init_failed(&Error::Raw(mpv_error::NothingToPlay)));
}

/// A Listen Together host broadcasts `Paused`, so a track running out must not produce one:
/// it reached the room after the next track had started, with the old track's end as the
/// position, and guests seeked the new track past its own end.
#[test]
fn running_out_is_not_a_pause() {
    use super::{Player, PlayerEvent};
    use std::time::{Duration, Instant};

    let dir = std::env::temp_dir().join("limusic-pause-test");
    std::fs::create_dir_all(&dir).unwrap();
    let mut p = Player::new(dir.to_str().unwrap()).expect("libmpv");
    p.mpv().set_property("ao", "null").unwrap();
    let mut rx = p.take_events().unwrap();
    let mut until = |done: fn(&PlayerEvent) -> bool| {
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut seen = Vec::new();
        while Instant::now() < deadline {
            match rx.try_recv() {
                Ok(e) => {
                    let stop = done(&e);
                    seen.push(e);
                    if stop {
                        return seen;
                    }
                }
                Err(_) => std::thread::sleep(Duration::from_millis(10)),
            }
        }
        panic!("timed out, saw {seen:?}");
    };

    p.load("av://lavfi:sine=duration=0.3", &Default::default(), None, None, false).unwrap();
    let _ = p.play();
    // Through the end of the file and mpv going idle, which is the `Playing(false)` that used
    // to be broadcast as a pause.
    let seen = until(|e| matches!(e, PlayerEvent::Playing(false)));
    assert!(seen.iter().any(|e| matches!(e, PlayerEvent::TrackEnded)), "{seen:?}");
    assert!(!seen.iter().any(|e| matches!(e, PlayerEvent::Paused(_))), "{seen:?}");

    p.pause().unwrap();
    until(|e| matches!(e, PlayerEvent::Paused(true)));
}

/// A connection that dies at the same byte every time must end the track, not reconnect
/// forever (#188). The AppImage's FFmpeg 6.1 has no `reconnect_max_retries`, so run this
/// against its libs too: `LD_LIBRARY_PATH=<extracted AppImage>/usr/lib cargo test -p player
/// a_connection_dying`.
#[test]
fn a_connection_dying_at_the_same_byte_ends_the_track() {
    use super::{Player, PlayerEvent};
    use std::io::{Read, Write};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    // Ten seconds of 8 kHz silence, cut after about one. Like the audio proxy: a length, byte
    // ranges, and every connection (the first and each reconnect) closed at `DROP`.
    const DROP: usize = 16_000;
    let mut wav = std::io::Cursor::new(Vec::new());
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 8000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::new(&mut wav, spec).unwrap();
    (0..80_000).for_each(|_| w.write_sample(0i16).unwrap());
    w.finalize().unwrap();
    let wav = Arc::new(wav.into_inner());

    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/a.wav", server.local_addr().unwrap());
    let requests = Arc::new(AtomicUsize::new(0));
    let counted = requests.clone();
    std::thread::spawn(move || {
        for mut conn in server.incoming().flatten() {
            counted.fetch_add(1, Ordering::SeqCst);
            let mut head = Vec::new();
            let mut byte = [0u8];
            while !head.ends_with(b"\r\n\r\n") && conn.read(&mut byte).unwrap_or(0) == 1 {
                head.push(byte[0]);
            }
            let head = String::from_utf8_lossy(&head).to_ascii_lowercase();
            let start = head
                .split("range: bytes=")
                .nth(1)
                .and_then(|r| r.split('-').next()?.parse::<usize>().ok());
            let from = start.unwrap_or(0);
            let total = wav.len();
            let status = if start.is_some() { "206 Partial Content" } else { "200 OK" };
            let _ = write!(
                conn,
                "HTTP/1.1 {status}\r\nContent-Type: audio/wav\r\nAccept-Ranges: bytes\r\n\
                 Content-Length: {}\r\nContent-Range: bytes {from}-{}/{total}\r\n\r\n",
                total - from,
                total - 1,
            );
            let _ = conn.write_all(wav.get(from..DROP).unwrap_or_default());
        }
    });

    let dir = tempfile::tempdir().unwrap();
    let mut p = Player::new(dir.path().to_str().unwrap()).expect("libmpv");
    p.mpv().set_property("ao", "null").unwrap();
    let mut rx = p.take_events().unwrap();
    p.load(&url, &Default::default(), None, None, false).unwrap();
    let _ = p.play();

    let deadline = Instant::now() + Duration::from_secs(20);
    let ended = loop {
        match rx.try_recv() {
            Ok(e @ (PlayerEvent::TrackEnded | PlayerEvent::TrackFailed(_))) => break e,
            Ok(_) => {}
            Err(_) => std::thread::sleep(Duration::from_millis(20)),
        }
        assert!(
            Instant::now() < deadline,
            "still reconnecting after 20 s, {} requests",
            requests.load(Ordering::SeqCst)
        );
    };
    // Three through ffmpeg's reader (the first, then reconnects after 0 and 1 s; the next wait,
    // 3 s, is past `reconnect_delay_max=2`), six through an mpv built with libcurl.
    let n = requests.load(Ordering::SeqCst);
    assert!(n <= 8, "{n} requests before {ended:?}");
}

/// A resume rides `loadfile`'s `start=`, whose position in the argument list moved in mpv
/// 0.38. The AppImage bundles 0.37, so run this against that library too (issue #384):
/// `LD_LIBRARY_PATH=<extracted AppImage>/usr/lib cargo test -p player start_lands`.
#[test]
fn start_lands_on_this_libmpv() {
    use super::Player;
    use std::time::{Duration, Instant};

    let dir = std::env::temp_dir().join("limusic-start-test");
    std::fs::create_dir_all(&dir).unwrap();
    let p = Player::new(dir.to_str().unwrap()).expect("libmpv");
    p.mpv().set_property("ao", "null").unwrap();
    // time-pos can precede mpv's initial start seek. Pausing makes this wait meaningful:
    // an ignored start option cannot accidentally pass by playing from zero to two seconds.
    p.mpv().set_property("pause", true).unwrap();
    p.load("av://lavfi:sine=duration=5", &Default::default(), None, Some(2.0), false).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    let pos = loop {
        if let Ok(pos) = p.mpv().get_property::<f64>("time-pos") {
            if (1.9..3.0).contains(&pos) {
                break pos;
            }
        }
        assert!(Instant::now() < deadline, "file never loaded");
        std::thread::sleep(Duration::from_millis(10));
    };
    assert!((1.9..3.0).contains(&pos), "started at {pos}");
}

/// A broadcast ignores a start position and every seek, whoever sends them (#424), and the next
/// ordinary file honours both again: the guard follows `path`, not a flag the live load left.
#[test]
fn a_live_file_ignores_start_and_seeks_the_next_one_does_not() {
    use super::Player;
    use std::time::{Duration, Instant};

    let dir = std::env::temp_dir().join("limusic-live-seek-test");
    std::fs::create_dir_all(&dir).unwrap();
    let p = Player::new(dir.to_str().unwrap()).expect("libmpv");
    p.mpv().set_property("ao", "null").unwrap();
    p.mpv().set_property("pause", true).unwrap();
    let pos_after_seek = |url: &str, live: bool| {
        p.load(url, &Default::default(), None, Some(10.0), live).unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while p.mpv().get_property::<f64>("time-pos").is_err() {
            assert!(Instant::now() < deadline, "file never loaded");
            std::thread::sleep(Duration::from_millis(10));
        }
        p.seek(20.0).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        p.mpv().get_property::<f64>("time-pos").unwrap()
    };
    let live = pos_after_seek("av://lavfi:sine=f=440:d=30", true);
    assert!(live < 1.0, "a live file got to {live}");
    let file = pos_after_seek("av://lavfi:sine=f=880:d=30", false);
    assert!(file > 19.0, "an ordinary file after it stayed at {file}");
}

/// The app primes the lookahead again only when crossfading turns on or off (#694), so a
/// new length must not report a flip, and anything under a second counts as off.
#[test]
fn set_crossfade_reports_only_an_on_off_flip() {
    let dir = tempfile::tempdir().unwrap();
    let p = super::Player::new(dir.path().to_str().unwrap()).unwrap();
    assert!(p.set_crossfade(Some(5.0)), "off to 5 s");
    assert!(!p.set_crossfade(Some(7.0)), "5 s to 7 s");
    assert!(p.set_crossfade(None), "7 s to off");
    assert!(!p.set_crossfade(None), "off to off");
    assert!(!p.set_crossfade(Some(0.5)), "0.5 s is off");
    assert!(p.set_crossfade(Some(3.0)), "off to 3 s");
    assert!(p.set_crossfade(Some(0.5)), "3 s to 0.5 s turns it off");
}

/// The analyzer measures the audio itself: a tone peaks in its own band (which also proves
/// the 31 channels keep their order), both decks carry the filter, and off means no levels
/// and no `@viz` left in either chain.
#[test]
fn spectrum_peaks_at_the_tone_and_is_none_when_off() {
    use super::{Player, VIZ_BANDS};
    use std::time::{Duration, Instant};

    let dir = tempfile::tempdir().unwrap();
    let p = Player::new(dir.path().to_str().unwrap()).unwrap();
    p.mpv().set_property("ao", "null").unwrap();
    for (hz, rate) in [(1000.0, 44100), (63.0, 48000), (8000.0, 48000)] {
        let url = format!("av://lavfi:sine=frequency={hz}:sample_rate={rate}");
        p.set_spectrum(false).unwrap();
        p.load(&url, &Default::default(), None, None, false).unwrap();
        let _ = p.play();
        assert!(p.band_levels().is_none(), "off reports nothing");
        p.set_spectrum(true).unwrap();
        let want = VIZ_BANDS.iter().position(|f| *f == hz).unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        // The previous tone can still be in flight for a moment after a load.
        let levels = loop {
            let l = p.band_levels().unwrap();
            assert_eq!(l.len(), 31);
            assert!(l.iter().all(|v| (-90.0..=0.0).contains(v)), "{l:?}");
            let peak = (0..31).max_by(|a, b| l[*a].total_cmp(&l[*b])).unwrap();
            if peak == want && l[peak] > -40.0 {
                break l;
            }
            assert!(Instant::now() < deadline, "{hz} Hz at {rate}: {l:?}");
            std::thread::sleep(Duration::from_millis(20));
        };
        eprintln!("{hz} Hz at {rate}: {levels:?}");
    }

    // The fine resolution: two filters, and a tone lands on its own band of the 120.
    let fine = super::viz_bands(true);
    assert_eq!((fine.len(), fine[0], fine[119].round()), (120, 20.0, 20000.0));
    for hz in [63.0_f64, 8000.0] {
        let url = format!("av://lavfi:sine=frequency={hz}:sample_rate=48000");
        p.load(&url, &Default::default(), None, None, false).unwrap();
        let _ = p.play();
        p.set_spectrum_bands(true, true).unwrap();
        let from_hz = |i: usize| (fine[i] / hz).log2().abs();
        let want = (0..120).min_by(|a, b| from_hz(*a).total_cmp(&from_hz(*b))).unwrap();
        let deadline = Instant::now() + Duration::from_secs(8);
        loop {
            let l = p.band_levels().unwrap();
            assert_eq!(l.len(), 120);
            let peak = (0..120).max_by(|a, b| l[*a].total_cmp(&l[*b])).unwrap();
            if peak.abs_diff(want) <= 1 && l[peak] > -40.0 {
                break;
            }
            assert!(Instant::now() < deadline, "{hz} Hz: band {peak}, want {want}: {l:?}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    p.set_spectrum(true).unwrap();

    // A low-rate source: the bands past its Nyquist read silent, not the whole signal.
    let url = "av://lavfi:sine=frequency=1000:sample_rate=22050";
    p.load(url, &Default::default(), None, None, false).unwrap();
    let _ = p.play();
    let deadline = Instant::now() + Duration::from_secs(5);
    while {
        let rate = p.mpv().get_property::<i64>("audio-params/samplerate");
        let l = p.band_levels().unwrap();
        rate != Ok(22050) || l[17] < -40.0 || l[28..].iter().any(|v| *v != -90.0)
    } {
        assert!(Instant::now() < deadline, "22050 Hz: {:?}", p.band_levels());
        std::thread::sleep(Duration::from_millis(20));
    }

    // The crossfade deck: built later, it takes the chain over at its preload.
    let b = p.idle_mpv().unwrap();
    super::preload(&p.decks, &b, "av://lavfi:sine=frequency=440").unwrap();
    let af = |m: &libmpv2::Mpv| m.get_property::<String>("af").unwrap();
    assert!(af(&b).contains("@viz"), "deck b: {}", af(&b));

    p.set_spectrum(false).unwrap();
    assert!(p.band_levels().is_none(), "off again reports nothing");
    assert!(!af(p.mpv()).contains("@viz") && !af(&b).contains("@viz"));
}

/// An mpv that refuses the graph keeps playing on the chain it had, reports the refusal
/// once, and leaves the analyzer off rather than half on.
#[test]
fn a_refused_spectrum_leaves_playback_alone() {
    use super::{Player, FILTER_PROBES, NO_VIZ};
    use std::time::{Duration, Instant};

    NO_VIZ.set(true);
    let dir = tempfile::tempdir().unwrap();
    let p = Player::new(dir.path().to_str().unwrap()).unwrap();
    p.mpv().set_property("ao", "null").unwrap();
    p.load("av://lavfi:sine=frequency=1000", &Default::default(), None, None, false).unwrap();
    let _ = p.play();
    let pos = || p.mpv().get_property::<f64>("time-pos").ok();
    let deadline = Instant::now() + Duration::from_secs(5);
    while pos().is_none() {
        assert!(Instant::now() < deadline, "file never loaded");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(p.set_spectrum(true).is_err());
    // The refusal is remembered: asking again fails at once, with no second probe mpv.
    let probes = FILTER_PROBES.get();
    let asked = Instant::now();
    assert!(p.set_spectrum(true).is_err());
    assert_eq!(FILTER_PROBES.get(), probes, "a refused graph was probed again");
    assert!(asked.elapsed() < Duration::from_millis(50), "{:?}", asked.elapsed());
    assert!(p.band_levels().is_none());
    assert!(!p.mpv().get_property::<String>("af").unwrap().contains("@viz"));
    let before = pos().unwrap();
    std::thread::sleep(Duration::from_millis(300));
    assert!(pos().unwrap() > before + 0.1, "playback stalled");
    // Other effects still work with the analyzer refused.
    p.set_equalizer([3.0; 10]).unwrap();
}

/// Input reads the source, output reads what the rack made of it, on `ao=null`.
#[test]
fn meters_read_both_sides_of_the_rack() {
    let (_dir, p) = tone();
    p.set_spectrum(false).unwrap();
    assert!(p.meter_levels().is_none());
    p.set_meters(true).unwrap();
    let mut eq = super::EqConfig { on: true, preamp: -6.0, ..Default::default() };
    eq.balance = 0.5;
    p.set_eq(eq).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(600));
    let m = p.meter_levels().unwrap();
    eprintln!("meters {m:?}");
    // lavfi's sine is mono at -18.06 dBFS peak; forcing stereo puts it 3 dB down on each side.
    let want = [-21.07, -21.07, -24.11, -24.11, -33.09, -27.07, -36.13, -30.11];
    for (got, want) in m.iter().zip(want) {
        assert!((got - want).abs() < 0.5, "{m:?}");
    }
    let af = p.mpv().get_property::<String>("af").unwrap();
    assert!(af.find("@min") < af.find("@rack") && af.find("@rack") < af.find("@mout"), "{af}");
    p.set_meters(false).unwrap();
    assert!(p.meter_levels().is_none());
    assert!(!p.mpv().get_property::<String>("af").unwrap().contains("@m"));
}

/// `cargo test -p player filter_cpu -- --ignored --nocapture`: CPU seconds of this process per
/// second of playback, with each tap. Run alone.
// getrusage is Unix only: without this the whole crate's tests failed to build on Windows.
#[cfg(unix)]
#[test]
#[ignore]
fn filter_cpu() {
    fn cpu() -> f64 {
        // SAFETY: getrusage fills the struct it is given.
        let u = unsafe {
            let mut u: libc::rusage = std::mem::zeroed();
            libc::getrusage(libc::RUSAGE_SELF, &mut u);
            u
        };
        let t = |v: libc::timeval| v.tv_sec as f64 + v.tv_usec as f64 / 1e6;
        t(u.ru_utime) + t(u.ru_stime)
    }
    use super::{Compressor, Effect, Limiter, Module, Rack, Shelf, Stereo};
    let (_dir, p) = tone();
    p.set_spectrum(false).unwrap();
    p.mpv().set_property("ao-null-untimed", false).unwrap();
    let measure = |what: &str| {
        std::thread::sleep(std::time::Duration::from_secs(1));
        let from = cpu();
        for _ in 0..180 {
            std::thread::sleep(std::time::Duration::from_millis(55));
            let _ = p.meter_levels();
        }
        eprintln!("{what}: {:.2}% of one core", (cpu() - from) / 9.9 * 100.0);
    };
    measure("warm-up");
    measure("dry");
    p.set_meters(true).unwrap();
    measure("meters");
    p.set_meters(false).unwrap();
    let modules = [
        Effect::Equalizer(super::EqConfig::graphic10(&[3.0; 10])),
        Effect::Bass(Shelf::default()),
        Effect::Treble(Shelf::default()),
        Effect::Compressor(Compressor::default()),
        Effect::Limiter(Limiter::default()),
        Effect::Stereo(Stereo::default()),
    ]
    .map(|effect| Module { id: String::new(), on: true, effect });
    p.set_rack(Rack { v: 2, modules: modules.into(), loud: false }).unwrap();
    measure("full rack");
    p.set_meters(true).unwrap();
    measure("full rack + meters");
}

#[test]
fn band_levels_map_astats_decibels() {
    use super::levels_from_db;
    let db = [None, Some(f64::NEG_INFINITY), Some(-120.0), Some(-35.5), Some(3.0)];
    assert_eq!(levels_from_db(&db), [-90.0, -90.0, -90.0, -35.5, 0.0]);
}

#[test]
fn a_dropped_sound_stream_is_told_from_other_mpv_errors() {
    use super::mpv::output_dropped;
    assert!(output_dropped("ao/pulse", "pa_stream_cork() failed: No such entity"));
    // A stream that has only just started has no timing yet either.
    assert!(!output_dropped("ao/pulse", "pa_stream_get_timing_info() failed: No data"));
    assert!(!output_dropped("ffmpeg", "pa_stream_cork() failed: No such entity"));
}

#[test]
fn a_paused_position_only_moves_when_it_is_moved() {
    use super::mpv::pause_drift;
    assert!(pause_drift(30.068, 30.171), "the card's buffer running out");
    assert!(!pause_drift(30.0, 95.0), "a seek whose event came before the pause");
    assert!(!pause_drift(f64::NAN, 42.0), "a track restored paused");
}
