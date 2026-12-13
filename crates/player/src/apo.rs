//! Equalizer APO text, both shapes AutoEq publishes: `ParametricEQ.txt` (`Preamp:` and `Filter:`
//! lines) and `GraphicEQ.txt` (one line of `frequency gain` points).

use crate::{EqBand, EqConfig, EqMode, EqType, MAX_BANDS, VIZ_BANDS};

/// A larger file is not an equalizer.
pub const APO_MAX_BYTES: usize = 256 * 1024;
/// Q of a peak filter a third of an octave wide.
const THIRD_Q: f64 = 4.318;

const TYPES: [(EqType, &[&str], f64); 7] = [
    // The first token is the one written; the Q is for a line that gives none.
    (EqType::Peak, &["PK", "PEQ"], 1.0),
    (EqType::LowShelf, &["LSC", "LS", "LSQ"], std::f64::consts::FRAC_1_SQRT_2),
    (EqType::HighShelf, &["HSC", "HS", "HSQ"], std::f64::consts::FRAC_1_SQRT_2),
    (EqType::LowPass, &["LPQ", "LP"], std::f64::consts::FRAC_1_SQRT_2),
    (EqType::HighPass, &["HPQ", "HP"], std::f64::consts::FRAC_1_SQRT_2),
    (EqType::BandPass, &["BP"], 1.0),
    (EqType::Notch, &["NO"], 30.0),
];

/// Unknown lines are skipped; only the first [`MAX_BANDS`] filters are kept.
pub fn parse_apo(text: &str) -> Result<EqConfig, String> {
    if text.len() > APO_MAX_BYTES {
        return Err("The file is larger than 256 KB".into());
    }
    let mut preamp = None;
    let mut bands = Vec::new();
    let mut points = Vec::new();
    for line in text.trim_start_matches('\u{feff}').lines() {
        let Some((key, rest)) = line.split_once(':') else { continue };
        let key = key.trim();
        let words: Vec<&str> = rest.split_whitespace().collect();
        if key.eq_ignore_ascii_case("preamp") {
            preamp = words.first().and_then(|w| number(w)).or(preamp);
        } else if key.eq_ignore_ascii_case("graphiceq") {
            points = rest
                .split(';')
                .filter_map(|p| {
                    let mut p = p.split_whitespace();
                    Some((number(p.next()?)?, number(p.next()?)?))
                })
                .filter(|(f, _)| *f > 0.0)
                .collect();
        } else if key.split_whitespace().next().is_some_and(|k| k.eq_ignore_ascii_case("filter"))
            && bands.len() < MAX_BANDS
        {
            bands.extend(filter(&words));
        }
    }
    let mut eq = EqConfig { on: true, mode: EqMode::Parametric, bands, ..EqConfig::default() };
    eq.preamp = preamp.unwrap_or(0.0);
    if eq.bands.is_empty() && !points.is_empty() {
        points.sort_by(|a, b| a.0.total_cmp(&b.0));
        fit_graphic(&mut eq, &points);
    } else if eq.bands.is_empty() && preamp.is_none() {
        return Err("No equalizer settings in this file".into());
    }
    Ok(eq.sanitized())
}

fn number(word: &str) -> Option<f64> {
    word.parse().ok().filter(|v: &f64| v.is_finite())
}

/// `ON PK Fc 105 Hz Gain -3.4 dB Q 0.70`
fn filter(words: &[&str]) -> Option<EqBand> {
    let on = match words.first()?.to_ascii_uppercase().as_str() {
        "ON" => true,
        "OFF" => false,
        _ => return None,
    };
    let token = words.get(1)?.to_ascii_uppercase();
    let (kind, _, default_q) = TYPES.iter().find(|(_, names, _)| names.contains(&&*token))?;
    let after = |key: &str| {
        let at = words.iter().position(|w| w.eq_ignore_ascii_case(key))?;
        words.get(at + 1).and_then(|w| number(w))
    };
    // `BW Oct 0.5` instead of a Q.
    let width = || {
        let at = words.iter().position(|w| w.eq_ignore_ascii_case("oct"))?;
        let octaves = words.get(at + 1).and_then(|w| number(w)).filter(|b| *b > 0.0)?;
        Some(2f64.powf(octaves).sqrt() / (2f64.powf(octaves) - 1.0))
    };
    Some(EqBand {
        on,
        kind: *kind,
        f: after("fc")?,
        g: after("gain").unwrap_or(0.0),
        q: after("q").or_else(width).unwrap_or(*default_q),
        ..Default::default()
    })
}

/// A curve of any number of points as 31 third-octave peaks: their mean level goes to the preamp,
/// and the gains are corrected for what neighbouring bands add to each other.
fn fit_graphic(eq: &mut EqConfig, points: &[(f64, f64)]) {
    let at = |f: f64| {
        let i = points.partition_point(|p| p.0 < f);
        match (i.checked_sub(1).map(|i| points[i]), points.get(i)) {
            (Some(a), Some(&b)) => a.1 + (b.1 - a.1) * (f / a.0).ln() / (b.0 / a.0).ln(),
            (Some(p), None) | (None, Some(&p)) => p.1,
            (None, None) => 0.0,
        }
    };
    let target: Vec<f64> = VIZ_BANDS.iter().map(|&f| at(f)).collect();
    let mean = target.iter().sum::<f64>() / target.len() as f64;
    eq.mode = EqMode::Graphic31;
    eq.preamp += mean;
    eq.bands = VIZ_BANDS
        .iter()
        .zip(&target)
        .map(|(&f, t)| EqBand { f, g: t - mean, q: THIRD_Q, ..Default::default() })
        .collect();
    for _ in 0..20 {
        let error: Vec<f64> = VIZ_BANDS
            .iter()
            .zip(&target)
            .map(|(&f, t)| t - mean - response_db(&eq.bands, f))
            .collect();
        for (band, e) in eq.bands.iter_mut().zip(error) {
            band.g = (band.g + 0.7 * e).clamp(-24.0, 24.0);
        }
    }
}

/// The magnitude of the bands at `f`, RBJ cookbook at 48 kHz (what FFmpeg's biquads do).
fn response_db(bands: &[EqBand], f: f64) -> f64 {
    let w = std::f64::consts::TAU * f / 48000.0;
    bands
        .iter()
        .filter(|b| b.on)
        .map(|band| {
            let w0 = std::f64::consts::TAU * band.f / 48000.0;
            let (c, alpha) = (w0.cos(), w0.sin() / (2.0 * band.q));
            let a = 10f64.powf(band.g / 40.0);
            let beta = 2.0 * a.sqrt() * alpha;
            let poles = [1.0 + alpha, -2.0 * c, 1.0 - alpha];
            let shelf = |s: f64| {
                // `s` is 1 for the low shelf and -1 for the high one.
                (
                    [
                        a * ((a + 1.0) - s * (a - 1.0) * c + beta),
                        s * 2.0 * a * ((a - 1.0) - s * (a + 1.0) * c),
                        a * ((a + 1.0) - s * (a - 1.0) * c - beta),
                    ],
                    [
                        (a + 1.0) + s * (a - 1.0) * c + beta,
                        s * -2.0 * ((a - 1.0) + s * (a + 1.0) * c),
                        (a + 1.0) + s * (a - 1.0) * c - beta,
                    ],
                )
            };
            let (num, den) = match band.kind {
                EqType::Peak => (
                    [1.0 + alpha * a, -2.0 * c, 1.0 - alpha * a],
                    [1.0 + alpha / a, -2.0 * c, 1.0 - alpha / a],
                ),
                EqType::LowShelf => shelf(1.0),
                EqType::HighShelf => shelf(-1.0),
                EqType::LowPass => ([(1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0], poles),
                EqType::HighPass => ([(1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0], poles),
                EqType::BandPass => ([alpha, 0.0, -alpha], poles),
                EqType::Notch => ([1.0, -2.0 * c, 1.0], poles),
            };
            let power = |k: [f64; 3]| {
                let re = k[0] + k[1] * w.cos() + k[2] * (2.0 * w).cos();
                let im = k[1] * w.sin() + k[2] * (2.0 * w).sin();
                re * re + im * im
            };
            10.0 * (power(num) / power(den)).max(1e-20).log10()
        })
        .sum()
}

/// `ParametricEQ.txt`. The output gain joins the preamp; balance has no APO line here.
pub fn to_apo_parametric(eq: &EqConfig) -> String {
    let mut text = format!("Preamp: {:.2} dB\n", if eq.on { eq.preamp + eq.out } else { 0.0 });
    for (i, b) in eq.bands.iter().enumerate() {
        let (_, names, _) = TYPES.iter().find(|(k, ..)| *k == b.kind).expect("every type listed");
        let state = if eq.on && b.on { "ON" } else { "OFF" };
        let gain = match b.kind {
            EqType::Peak | EqType::LowShelf | EqType::HighShelf => format!(" Gain {:.2} dB", b.g),
            _ => String::new(),
        };
        text.push_str(&format!(
            "Filter {}: {state} {} Fc {:.2} Hz{gain} Q {:.3}\n",
            i + 1,
            names[0],
            b.f,
            b.q
        ));
    }
    text
}

/// `GraphicEQ.txt`: the whole equalizer's response at 127 points from 20 Hz to 20 kHz.
pub fn to_apo_graphic(eq: &EqConfig) -> String {
    let points: Vec<String> = (0..127)
        .map(|i| {
            let f = 20.0 * 1000f64.powf(f64::from(i) / 126.0);
            let g = if eq.on { eq.preamp + eq.out + response_db(&eq.bands, f) } else { 0.0 };
            format!("{f:.1} {:.2}", g.max(-90.0))
        })
        .collect();
    format!("GraphicEQ: {}\n", points.join("; "))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PARAMETRIC: &str = "\u{feff}# AutoEq\r\nPreamp: -6.2 dB\r\n\
        Filter 1: ON PK Fc 105 Hz Gain -3.4 dB Q 0.70\r\n\
        Filter 2: ON LSC Fc 105.0 Hz Gain 5.5 dB Q 0.71\r\n\
        Filter 3: OFF HSC Fc 10000 Hz Gain 2 dB\r\n\
        Filter: ON HP Fc 30 Hz\r\n\
        Filter 5: ON PK Fc 1000 Hz Gain 1 dB BW Oct 1\r\n\
        Filter 6: ON None\r\n\
        Filter 7: ON PK Gain 3 dB\r\n\
        Channel: L\r\nnonsense\r\n";

    #[test]
    fn reads_parametric_and_writes_it_back() {
        let eq = parse_apo(PARAMETRIC).unwrap();
        assert_eq!((eq.preamp, eq.bands.len(), eq.mode), (-6.2, 5, EqMode::Parametric));
        let b = eq.bands[1];
        assert_eq!((b.kind, b.f, b.g, b.q, b.on), (EqType::LowShelf, 105.0, 5.5, 0.71, true));
        assert!(!eq.bands[2].on);
        assert_eq!(eq.bands[3].kind, EqType::HighPass);
        assert!((eq.bands[4].q - std::f64::consts::SQRT_2).abs() < 1e-9);
        let again = parse_apo(&to_apo_parametric(&eq)).unwrap();
        for (a, b) in eq.bands.iter().zip(&again.bands) {
            assert_eq!((a.kind, a.on), (b.kind, b.on));
            assert!((a.f - b.f).abs() < 0.01 && (a.g - b.g).abs() < 0.01);
            assert!((a.q - b.q).abs() < 0.001);
        }
    }

    #[test]
    fn limits_and_rejects() {
        let many = "Filter: ON PK Fc 100 Hz Gain 1 dB Q 1\n".repeat(50);
        assert_eq!(parse_apo(&many).unwrap().bands.len(), MAX_BANDS);
        assert!(parse_apo(&"#".repeat(APO_MAX_BYTES + 1)).is_err());
        assert!(parse_apo("hello: world\nGraphicEQ: x y; 0 1").is_err());
        let wild = parse_apo("Preamp: nan dB\nFilter: ON PK Fc 1e9 Hz Gain 999 dB Q 0").unwrap();
        assert_eq!((wild.preamp, wild.bands[0].f, wild.bands[0].g), (0.0, 20000.0, 24.0));
    }

    #[test]
    fn a_graphic_curve_is_fitted_and_round_trips() {
        // A 6 dB step at 1 kHz, sitting 4 dB below zero.
        let eq = parse_apo("GraphicEQ: 20 -1; 700 -1; 1400 -7; 20000 -7").unwrap();
        assert_eq!((eq.mode, eq.bands.len()), (EqMode::Graphic31, 31));
        let at = |eq: &EqConfig, f| eq.preamp + response_db(&eq.bands, f);
        for (f, want) in [(100.0, -1.0), (315.0, -1.0), (3150.0, -7.0), (10000.0, -7.0)] {
            assert!((at(&eq, f) - want).abs() < 0.6, "{f}: {}", at(&eq, f));
        }
        let again = parse_apo(&to_apo_graphic(&eq)).unwrap();
        for f in VIZ_BANDS.iter().skip(1).take(29) {
            assert!((at(&eq, *f) - at(&again, *f)).abs() < 1.0, "{f}");
        }
    }
}
