//! Equalizer model and its lavfi stages (`rack.rs` assembles the graph). JSON-compatible with `EqState` in `ui/src/lib/audio/eq-curve.ts`.
//! Every band is an RBJ biquad with width given as Q (`t=q`).

use serde::{Deserialize, Serialize};

use crate::EQ_BANDS;

pub const MAX_BANDS: usize = 32;
/// Q of a peak filter one octave wide: the old graphic-10 `t=o:w=1`.
pub const OCTAVE_Q: f64 = std::f64::consts::SQRT_2;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EqType {
    #[default]
    Peak,
    LowShelf,
    HighShelf,
    LowPass,
    HighPass,
    BandPass,
    Notch,
}

impl EqType {
    fn filter(self) -> &'static str {
        match self {
            Self::Peak => "equalizer",
            Self::LowShelf => "lowshelf",
            Self::HighShelf => "highshelf",
            Self::LowPass => "lowpass",
            Self::HighPass => "highpass",
            Self::BandPass => "bandpass",
            Self::Notch => "bandreject",
        }
    }

    fn has_gain(self) -> bool {
        matches!(self, Self::Peak | Self::LowShelf | Self::HighShelf)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EqMode {
    #[default]
    Graphic10,
    Graphic15,
    Graphic31,
    Parametric,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EqBand {
    pub on: bool,
    #[serde(rename = "type")]
    pub kind: EqType,
    pub f: f64,
    pub g: f64,
    pub q: f64,
    /// Cut this band's region out, to hear what is left without it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub mute: bool,
    /// Leave only this band's region. The first one counts.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub solo: bool,
}

impl Default for EqBand {
    fn default() -> Self {
        Self { on: true, kind: EqType::Peak, f: 1000.0, g: 0.0, q: 1.0, mute: false, solo: false }
    }
}

impl EqBand {
    /// The filter instance of band `i` of the equalizer `tag`.
    fn name(&self, i: usize, tag: &str) -> String {
        let sep = if tag.is_empty() { "" } else { "_" };
        format!("{}@b{i}{sep}{tag}", self.kind.filter())
    }

    /// The extra filter of a muted (`m`) or soloed (`s`) band.
    fn extra(filter: &str, kind: char, i: usize, tag: &str) -> String {
        let sep = if tag.is_empty() { "" } else { "_" };
        format!("{filter}@{kind}{i}{sep}{tag}")
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EqConfig {
    pub v: u8,
    pub on: bool,
    /// dB ahead of the bands.
    pub preamp: f64,
    /// dB after the bands, ahead of the limiter.
    pub out: f64,
    /// -1 (left only) to 1 (right only).
    pub balance: f64,
    pub mode: EqMode,
    pub bands: Vec<EqBand>,
    /// `Some` marks a headphone correction and names the profile ("" for none yet). Presets and
    /// the plain equalizer commands leave such a module alone.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub headphone: Option<String>,
}

impl Default for EqConfig {
    /// Flat: adds no filter.
    fn default() -> Self {
        Self::graphic10(&[0.0; 10])
    }
}

/// One `af-command` for the running `@eq` graph.
#[derive(Debug, Clone, PartialEq)]
pub struct LiveCommand {
    pub target: String,
    pub command: &'static str,
    pub value: String,
}

pub(crate) fn clamp(v: f64, lo: f64, hi: f64, or: f64) -> f64 {
    if v.is_finite() {
        // `+ 0.0` turns -0.0 into 0.0.
        v.clamp(lo, hi) + 0.0
    } else {
        or
    }
}

impl EqConfig {
    /// The old 10-number equalizer (dB per [`EQ_BANDS`]) in this model.
    pub fn graphic10(gains: &[f64; 10]) -> Self {
        let bands = EQ_BANDS
            .iter()
            .zip(gains)
            .map(|(&f, &g)| EqBand {
                f,
                g: clamp(g, -24.0, 24.0, 0.0),
                q: OCTAVE_Q,
                ..Default::default()
            })
            .collect();
        Self {
            v: 1,
            on: gains.iter().any(|g| *g != 0.0),
            preamp: 0.0,
            out: 0.0,
            balance: 0.0,
            mode: EqMode::Graphic10,
            headphone: None,
            bands,
        }
    }

    /// The gains of the first 10 bands, for the old 10-slider UI.
    pub fn gains10(&self) -> [f64; 10] {
        std::array::from_fn(|i| {
            self.bands.get(i).filter(|b| self.on && b.on).map_or(0.0, |b| b.g.clamp(-12.0, 12.0))
        })
    }

    /// Every number inside its range, at most [`MAX_BANDS`] bands.
    pub fn sanitized(mut self) -> Self {
        self.v = 1;
        self.preamp = clamp(self.preamp, -48.0, 48.0, 0.0);
        self.out = clamp(self.out, -48.0, 48.0, 0.0);
        self.balance = clamp(self.balance, -1.0, 1.0, 0.0);
        self.bands.truncate(MAX_BANDS);
        if let Some(name) = &mut self.headphone {
            *name = name.chars().take(80).collect();
        }
        for b in &mut self.bands {
            b.f = clamp(b.f, 20.0, 20000.0, 1000.0);
            b.g = clamp(b.g, -24.0, 24.0, 0.0);
            b.q = clamp(b.q, 0.1, 18.0, 1.0);
        }
        self
    }

    fn is_flat(&self) -> bool {
        !self.on
            || (self.preamp == 0.0
                && self.out == 0.0
                && self.balance == 0.0
                && self
                    .bands
                    .iter()
                    .all(|b| !b.mute && !b.solo && (!b.on || (b.kind.has_gain() && b.g == 0.0))))
    }

    /// The equalizer's part of the rack's graph, empty when switched off or flat. Once there,
    /// every band is in it (a bypassed one at `mix=0`), so that moving a control never changes
    /// its shape.
    /// `tag` sets this instance's filter names apart from another equalizer's; empty for the first.
    pub(crate) fn stages(&self, tag: &str) -> Vec<String> {
        if self.is_flat() {
            return Vec::new();
        }
        let mut stages = vec![format!("volume@pre{tag}=volume={}dB:precision=double", self.preamp)];
        for (i, b) in self.bands.iter().enumerate() {
            let mut stage = format!("{}=f={}:t=q:w={}", b.name(i, tag), b.f, b.q);
            if b.kind.has_gain() {
                stage.push_str(&format!(":g={}", b.g));
            }
            if !b.on {
                stage.push_str(":m=0");
            }
            stages.push(stage);
        }
        for (name, b) in self.extras(tag) {
            stages.push(format!("{name}=f={}:t=q:w={}", b.f, b.q));
        }
        stages.push(format!("volume@out{tag}=volume={}dB:precision=double", self.out));
        stages.push(format!("stereotools@bal{tag}=balance_out={}", self.balance));
        stages
    }

    /// The filters after the bands: a notch for each muted one, a bandpass for the first soloed.
    fn extras<'a>(&'a self, tag: &'a str) -> impl Iterator<Item = (String, &'a EqBand)> {
        let muted = self.bands.iter().enumerate().filter(|(_, b)| b.mute);
        let soloed = self.bands.iter().enumerate().find(|(_, b)| b.solo);
        muted
            .map(move |(i, b)| (EqBand::extra("bandreject", 'm', i, tag), b))
            .chain(soloed.map(move |(i, b)| (EqBand::extra("bandpass", 's', i, tag), b)))
    }

    /// The commands that turn the running graph of `self` into that of `next`, or `None` when the
    /// graph itself has to be rebuilt (switched on or off, bands added, removed or retyped).
    pub(crate) fn live_diff(&self, next: &Self, tag: &str) -> Option<Vec<LiveCommand>> {
        let same_shape = !self.is_flat()
            && !next.is_flat()
            && self.bands.len() == next.bands.len()
            && self
                .bands
                .iter()
                .zip(&next.bands)
                .all(|(a, b)| a.kind == b.kind && a.mute == b.mute && a.solo == b.solo);
        if !same_shape {
            return None;
        }
        let mut out = Vec::new();
        let mut push = |target: String, command, value: String| {
            out.push(LiveCommand { target, command, value })
        };
        if self.preamp != next.preamp {
            push(format!("volume@pre{tag}"), "volume", format!("{}dB", next.preamp));
        }
        for (i, (a, b)) in self.bands.iter().zip(&next.bands).enumerate() {
            let target = b.name(i, tag);
            if a.f != b.f {
                push(target.clone(), "frequency", b.f.to_string());
            }
            if a.q != b.q {
                push(target.clone(), "width", b.q.to_string());
            }
            if b.kind.has_gain() && a.g != b.g {
                push(target.clone(), "gain", b.g.to_string());
            }
            if a.on != b.on {
                push(target, "mix", if b.on { "1" } else { "0" }.into());
            }
        }
        for ((_, a), (target, b)) in self.extras(tag).zip(next.extras(tag)) {
            if a.f != b.f {
                push(target.clone(), "frequency", b.f.to_string());
            }
            if a.q != b.q {
                push(target, "width", b.q.to_string());
            }
        }
        if self.out != next.out {
            push(format!("volume@out{tag}"), "volume", format!("{}dB", next.out));
        }
        if self.balance != next.balance {
            push(format!("stereotools@bal{tag}"), "balance_out", next.balance.to_string());
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn band(kind: EqType, f: f64, g: f64, q: f64) -> EqBand {
        EqBand { kind, f, g, q, ..Default::default() }
    }

    fn parametric(bands: Vec<EqBand>) -> EqConfig {
        EqConfig { on: true, mode: EqMode::Parametric, bands, ..Default::default() }
    }

    #[test]
    fn mute_and_solo_add_their_filters() {
        let b = |f, mute, solo| EqBand { f, mute, solo, ..Default::default() };
        let eq = EqConfig {
            on: true,
            mode: EqMode::Parametric,
            bands: vec![b(100.0, true, false), b(1000.0, false, true), b(5000.0, false, true)],
            ..Default::default()
        };
        let stages = eq.stages("").join(",");
        assert!(stages.contains("bandreject@m0=f=100"), "{stages}");
        assert!(
            stages.contains("bandpass@s1=f=1000") && !stages.contains("bandpass@s2"),
            "{stages}"
        );
        // A moved muted band retunes its notch; switching Mute off rebuilds.
        let mut next = eq.clone();
        next.bands[0].f = 120.0;
        let commands = eq.live_diff(&next, "").unwrap();
        assert!(commands.iter().any(|c| c.target == "bandreject@m0" && c.value == "120"));
        next.bands[0].mute = false;
        assert_eq!(eq.live_diff(&next, ""), None);
    }

    #[test]
    fn flat_off_and_empty_add_no_filter() {
        assert!(EqConfig::default().stages("").is_empty());
        assert!(parametric(vec![]).stages("").is_empty());
        let mut boosted = EqConfig::graphic10(&[6.0; 10]);
        boosted.on = false;
        assert!(boosted.stages("").is_empty());
        let off = EqBand { on: false, ..band(EqType::Notch, 50.0, 0.0, 8.0) };
        assert!(parametric(vec![off, band(EqType::Peak, 100.0, 0.0, 1.0)]).stages("").is_empty());
        // A pass filter has no gain to be zero, and a preamp or balance alone is not flat.
        assert!(!parametric(vec![band(EqType::HighPass, 30.0, 0.0, 0.707)]).stages("").is_empty());
        assert!(!EqConfig { preamp: -3.0, ..parametric(vec![]) }.stages("").is_empty());
        assert!(!EqConfig { balance: 0.5, ..parametric(vec![]) }.stages("").is_empty());
    }

    #[test]
    fn stages_name_every_band() {
        let mut cfg = parametric(vec![
            band(EqType::Peak, 1000.0, 6.0, 1.5),
            band(EqType::LowShelf, 100.0, -3.0, 0.707),
            band(EqType::HighShelf, 8000.0, 2.0, 0.707),
            band(EqType::LowPass, 18000.0, 9.0, 0.707),
            band(EqType::HighPass, 30.0, 0.0, 0.707),
            band(EqType::BandPass, 500.0, 0.0, 2.0),
            EqBand { on: false, ..band(EqType::Notch, 50.0, 0.0, 8.0) },
        ]);
        cfg.preamp = -6.0;
        cfg.out = 1.5;
        assert_eq!(
            cfg.stages("").join(","),
            "volume@pre=volume=-6dB:precision=double,\
             equalizer@b0=f=1000:t=q:w=1.5:g=6,lowshelf@b1=f=100:t=q:w=0.707:g=-3,\
             highshelf@b2=f=8000:t=q:w=0.707:g=2,lowpass@b3=f=18000:t=q:w=0.707,\
             highpass@b4=f=30:t=q:w=0.707,bandpass@b5=f=500:t=q:w=2,\
             bandreject@b6=f=50:t=q:w=8:m=0,volume@out=volume=1.5dB:precision=double,\
             stereotools@bal=balance_out=0"
        );
    }

    #[test]
    fn sanitizing_clamps_and_caps() {
        let mut bands = vec![band(EqType::Peak, 5.0, 99.0, 0.0); 40];
        bands[0] = band(EqType::Peak, f64::NAN, f64::INFINITY, 99.0);
        let cfg = EqConfig { v: 9, preamp: -99.0, out: f64::NAN, ..parametric(bands) }.sanitized();
        assert_eq!((cfg.v, cfg.preamp, cfg.out, cfg.bands.len()), (1, -48.0, 0.0, MAX_BANDS));
        assert_eq!(cfg.bands[0], band(EqType::Peak, 1000.0, 0.0, 18.0));
        assert_eq!(cfg.bands[1], band(EqType::Peak, 20.0, 24.0, 0.1));
    }

    #[test]
    fn only_parameter_changes_are_live() {
        let a = EqConfig::graphic10(&[1.0; 10]);
        let mut b = a.clone();
        b.preamp = -3.0;
        b.bands[5].g = 0.0;
        b.bands[5].f = 900.0;
        b.bands[2].on = false;
        let got: Vec<_> = a
            .live_diff(&b, "")
            .unwrap()
            .into_iter()
            .map(|c| format!("{} {} {}", c.target, c.command, c.value))
            .collect();
        assert_eq!(
            got,
            [
                "volume@pre volume -3dB",
                "equalizer@b2 mix 0",
                "equalizer@b5 frequency 900",
                "equalizer@b5 gain 0"
            ]
        );
        let mut retyped = a.clone();
        retyped.bands[0].kind = EqType::LowShelf;
        assert_eq!(a.live_diff(&retyped, ""), None);
        let mut shorter = a.clone();
        shorter.bands.pop();
        assert_eq!(a.live_diff(&shorter, ""), None);
        assert_eq!(a.live_diff(&EqConfig::default(), ""), None);
        assert_eq!(a.live_diff(&EqConfig { on: false, ..a.clone() }, ""), None);
    }
}
