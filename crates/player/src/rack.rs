//! The effects rack: an ordered list of modules, at most one per kind, all in one `@rack` lavfi
//! graph that always ends in a full-scale limiter.

use serde::{Deserialize, Serialize};

use crate::eq::clamp;
use crate::{EqConfig, LiveCommand};

/// Every limiter here: `latency=1` keeps gapless playback whole (see `af_chain`), and
/// `level=disabled` stops alimiter from re-normalizing.
const SAFETY: &str = "alimiter=limit=1:level=disabled:latency=1";

/// Bass and treble: one RBJ shelf. Not `asubboost`, which synthesises level-dependent content
/// through a feedback delay; a shelf is predictable and drawable.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shelf {
    /// dB.
    pub gain: f64,
    /// Hz. 0 means the module's own default.
    pub freq: f64,
    pub q: f64,
}

impl Default for Shelf {
    fn default() -> Self {
        Self { gain: 0.0, freq: 0.0, q: std::f64::consts::FRAC_1_SQRT_2 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Compressor {
    /// dBFS.
    pub threshold: f64,
    pub ratio: f64,
    /// ms.
    pub attack: f64,
    /// ms.
    pub release: f64,
    /// dB.
    pub makeup: f64,
}

impl Default for Compressor {
    fn default() -> Self {
        Self { threshold: -18.0, ratio: 2.0, attack: 20.0, release: 250.0, makeup: 0.0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Limiter {
    /// dBFS.
    pub ceiling: f64,
    /// ms.
    pub release: f64,
}

impl Default for Limiter {
    fn default() -> Self {
        Self { ceiling: -1.0, release: 50.0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stereo {
    /// Side level: 0 mono, 1 as recorded.
    pub width: f64,
    /// -1 (left only) to 1 (right only).
    pub balance: f64,
}

impl Default for Stereo {
    fn default() -> Self {
        Self { width: 1.0, balance: 0.0 }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "params", rename_all = "lowercase")]
pub enum Effect {
    Equalizer(EqConfig),
    Bass(Shelf),
    Treble(Shelf),
    Compressor(Compressor),
    Limiter(Limiter),
    Stereo(Stereo),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Module {
    /// The kind's name: there is one module of a kind at most.
    #[serde(default)]
    pub id: String,
    pub on: bool,
    #[serde(flatten)]
    pub effect: Effect,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Rack {
    #[serde(default)]
    pub v: u8,
    /// In the order the audio goes through them.
    pub modules: Vec<Module>,
    /// Leave out the safety limiter: boosts keep their full strength, loud peaks may clip.
    #[serde(default)]
    pub loud: bool,
}

fn linear(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

impl Effect {
    pub fn id(&self) -> &'static str {
        match self {
            Self::Equalizer(_) => "equalizer",
            Self::Bass(_) => "bass",
            Self::Treble(_) => "treble",
            Self::Compressor(_) => "compressor",
            Self::Limiter(_) => "limiter",
            Self::Stereo(_) => "stereo",
        }
    }

    fn sanitize(&mut self) {
        fn shelf(s: &mut Shelf, lo: f64, hi: f64, freq: f64) {
            s.gain = clamp(s.gain, -24.0, 24.0, 0.0);
            s.freq = if s.freq == 0.0 { freq } else { clamp(s.freq, lo, hi, freq) };
            s.q = clamp(s.q, 0.1, 4.0, std::f64::consts::FRAC_1_SQRT_2);
        }
        match self {
            Self::Equalizer(e) => *e = std::mem::take(e).sanitized(),
            Self::Bass(s) => shelf(s, 20.0, 500.0, 100.0),
            Self::Treble(s) => shelf(s, 1000.0, 20000.0, 8000.0),
            Self::Compressor(c) => {
                c.threshold = clamp(c.threshold, -60.0, 0.0, -18.0);
                c.ratio = clamp(c.ratio, 1.0, 10.0, 2.0);
                c.attack = clamp(c.attack, 0.01, 2000.0, 20.0);
                c.release = clamp(c.release, 0.01, 9000.0, 250.0);
                c.makeup = clamp(c.makeup, 0.0, 36.0, 0.0);
            }
            Self::Limiter(l) => {
                l.ceiling = clamp(l.ceiling, -24.0, 0.0, -1.0);
                l.release = clamp(l.release, 1.0, 8000.0, 50.0);
            }
            Self::Stereo(s) => {
                // stereotools' lowest side level is -36 dB, which is mono to the ear.
                s.width = clamp(s.width, 0.015625, 3.0, 1.0);
                s.balance = clamp(s.balance, -1.0, 1.0, 0.0);
            }
        }
    }

    /// The filter instance and its `(option, value)` pairs, for the single-filter modules: one
    /// list for both building the graph and retuning it.
    fn options(&self) -> (&'static str, Vec<(&'static str, String)>) {
        match self {
            Self::Equalizer(_) => unreachable!("built by EqConfig::stages"),
            Self::Bass(s) | Self::Treble(s) => (
                if matches!(self, Self::Bass(_)) { "lowshelf@bass" } else { "highshelf@treble" },
                vec![
                    ("frequency", s.freq.to_string()),
                    ("width", s.q.to_string()),
                    ("gain", s.gain.to_string()),
                ],
            ),
            Self::Compressor(c) => (
                "acompressor@comp",
                vec![
                    // The filter's own floor is a hair above -60.206 dB.
                    ("threshold", linear(c.threshold).max(0.000977).to_string()),
                    ("ratio", c.ratio.to_string()),
                    ("attack", c.attack.to_string()),
                    ("release", c.release.to_string()),
                    ("makeup", linear(c.makeup).min(64.0).to_string()),
                ],
            ),
            Self::Limiter(l) => (
                "alimiter@lim",
                vec![
                    ("limit", linear(l.ceiling).max(0.0625).to_string()),
                    ("release", l.release.to_string()),
                ],
            ),
            Self::Stereo(s) => (
                "stereotools@st",
                vec![("slev", s.width.to_string()), ("balance_out", s.balance.to_string())],
            ),
        }
    }

    fn stages(&self) -> Vec<String> {
        if let Self::Equalizer(e) = self {
            return e.stages();
        }
        let (name, options) = self.options();
        let mut stage = String::new();
        for (key, value) in options {
            // The shelves' width is a Q only with `t=q`, which has to come first.
            if key == "width" {
                stage.push_str(":t=q");
            }
            stage.push_str(&format!(":{key}={value}"));
        }
        if matches!(self, Self::Limiter(_)) {
            stage.push_str(":level=disabled:latency=1");
        }
        vec![format!("{name}={}", &stage[1..])]
    }
}

impl Rack {
    pub fn from_eq(eq: EqConfig) -> Self {
        Self::default().with_eq(eq)
    }

    /// The rack with its equalizer replaced, in place, or put first.
    pub fn with_eq(mut self, eq: EqConfig) -> Self {
        let module = Module { id: "equalizer".into(), on: eq.on, effect: Effect::Equalizer(eq) };
        match self.modules.iter_mut().find(|m| m.effect.id() == "equalizer") {
            Some(m) => *m = module,
            None => self.modules.insert(0, module),
        }
        self.v = 2;
        self
    }

    /// The equalizer's settings; flat and off when there is none.
    pub fn equalizer(&self) -> EqConfig {
        self.modules
            .iter()
            .find_map(|m| match &m.effect {
                Effect::Equalizer(e) => Some(EqConfig { on: m.on, ..e.clone() }),
                _ => None,
            })
            .unwrap_or_default()
    }

    /// One module per kind (the first wins), every number in range.
    pub fn sanitized(mut self) -> Self {
        self.v = 2;
        let mut seen = Vec::new();
        self.modules.retain(|m| {
            let new = !seen.contains(&m.effect.id());
            seen.push(m.effect.id());
            new
        });
        for m in &mut self.modules {
            m.id = m.effect.id().into();
            // The module's switch is the one that counts.
            if let Effect::Equalizer(e) = &mut m.effect {
                e.on = m.on;
            }
            m.effect.sanitize();
        }
        self
    }

    /// The modules that are in the graph.
    fn active(&self) -> impl Iterator<Item = &Module> {
        self.modules.iter().filter(|m| m.on && !m.effect.stages().is_empty())
    }

    /// The `@rack` filter, or `None` when nothing in it does anything.
    pub fn chain(&self) -> Option<String> {
        let stages: Vec<String> = self.active().flat_map(|m| m.effect.stages()).collect();
        let safety = if self.loud { String::new() } else { format!(",{SAFETY}") };
        (!stages.is_empty())
            .then(|| format!("@rack:lavfi=[aformat=sample_fmts=dblp,{}{safety}]", stages.join(",")))
    }

    /// The commands that turn the running graph of `self` into that of `next`, or `None` when
    /// the graph has to be rebuilt (a module added, removed, switched or moved, or the
    /// equalizer's own shape changed).
    pub fn live_diff(&self, next: &Self) -> Option<Vec<LiveCommand>> {
        let kinds = |r: &Self| r.active().map(|m| m.effect.id()).collect::<Vec<_>>();
        let before = kinds(self);
        if before.is_empty() || before != kinds(next) || self.loud != next.loud {
            return None;
        }
        let mut out = Vec::new();
        for (a, b) in self.active().zip(next.active()) {
            if let (Effect::Equalizer(a), Effect::Equalizer(b)) = (&a.effect, &b.effect) {
                out.extend(a.live_diff(b)?);
                continue;
            }
            let ((target, old), (_, new)) = (a.effect.options(), b.effect.options());
            for ((command, was), (_, value)) in old.into_iter().zip(new) {
                if was != value {
                    out.push(LiveCommand { target: target.into(), command, value });
                }
            }
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn module(effect: Effect) -> Module {
        Module { id: String::new(), on: true, effect }
    }

    fn rack(modules: Vec<Module>) -> Rack {
        Rack { v: 2, modules, ..Default::default() }.sanitized()
    }

    #[test]
    fn loud_drops_the_safety_limiter_and_rebuilds_the_graph() {
        let safe = rack(vec![module(Effect::Bass(Shelf { gain: 6.0, ..Default::default() }))]);
        let loud = Rack { loud: true, ..safe.clone() };
        assert!(safe.chain().unwrap().contains(SAFETY));
        assert!(!loud.chain().unwrap().contains("alimiter"));
        assert!(safe.live_diff(&loud).is_none());
    }

    #[test]
    fn chain_follows_the_order_and_ends_in_the_safety_limiter() {
        let mut r = rack(vec![
            module(Effect::Limiter(Limiter { ceiling: 0.0, release: 50.0 })),
            module(Effect::Bass(Shelf { gain: 6.0, ..Default::default() })),
            module(Effect::Stereo(Stereo::default())),
        ]);
        assert_eq!(
            r.chain().unwrap(),
            "@rack:lavfi=[aformat=sample_fmts=dblp,\
             alimiter@lim=limit=1:release=50:level=disabled:latency=1,\
             lowshelf@bass=frequency=100:t=q:width=0.7071067811865476:gain=6,\
             stereotools@st=slev=1:balance_out=0,alimiter=limit=1:level=disabled:latency=1]"
        );
        r.modules.iter_mut().for_each(|m| m.on = false);
        assert_eq!(r.chain(), None);
        assert_eq!(Rack::default().chain(), None);
        assert_eq!(Rack::from_eq(EqConfig::default()).chain(), None);
    }

    #[test]
    fn sanitizing_keeps_one_of_a_kind_and_clamps() {
        let r = rack(vec![
            module(Effect::Compressor(Compressor { ratio: 50.0, ..Default::default() })),
            module(Effect::Compressor(Compressor::default())),
            module(Effect::Treble(Shelf { gain: f64::NAN, ..Default::default() })),
        ]);
        assert_eq!(r.modules.len(), 2);
        assert_eq!(r.modules[0].id, "compressor");
        assert!(matches!(&r.modules[0].effect, Effect::Compressor(c) if c.ratio == 10.0));
        assert!(
            matches!(&r.modules[1].effect, Effect::Treble(s) if s.gain == 0.0 && s.freq == 8000.0)
        );
    }

    #[test]
    fn parameters_are_live_and_structure_is_not() {
        let a = rack(vec![
            module(Effect::Bass(Shelf::default())),
            module(Effect::Compressor(Compressor::default())),
        ]);
        let mut b = a.clone();
        b.modules[1].effect = Effect::Compressor(Compressor { ratio: 4.0, ..Default::default() });
        let got = a.live_diff(&b).unwrap();
        assert_eq!(got.len(), 1);
        assert_eq!((got[0].target.as_str(), got[0].command), ("acompressor@comp", "ratio"));
        let mut moved = a.clone();
        moved.modules.swap(0, 1);
        assert_eq!(a.live_diff(&moved), None);
        let mut off = a.clone();
        off.modules[0].on = false;
        assert_eq!(a.live_diff(&off), None);
        assert_eq!(Rack::default().live_diff(&Rack::default()), None);
    }
}
