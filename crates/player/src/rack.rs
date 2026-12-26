//! The effects rack: an ordered list of modules (any kind any number of times), all in one `@rack`
//! lavfi graph that ends in a full-scale limiter unless the user turned it off.

use serde::{Deserialize, Serialize};

use crate::eq::clamp;
use crate::{EqConfig, LiveCommand};

const MAX_MODULES: usize = 24;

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

/// A module's numbers, each with its default and range.
macro_rules! params {
    ($($(#[$doc:meta])* $name:ident { $($field:ident = $def:literal in $lo:literal..=$hi:literal,)* })*) => {$(
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
        #[serde(default)]
        pub struct $name { $(pub $field: f64,)* }

        impl Default for $name {
            fn default() -> Self {
                Self { $($field: $def,)* }
            }
        }

        impl $name {
            fn sanitize(&mut self) {
                $(self.$field = clamp(self.$field, $lo, $hi, $def);)*
            }
        }
    )*};
}

// The UI's copy of these ranges is `PARAMS` in `ui/src/lib/audio/rack.ts`. Frequencies in Hz, times in ms.
params! {
    Highpass { freq = 30.0 in 10.0..=2000.0, q = 0.707 in 0.1..=4.0, }
    Lowpass { freq = 16000.0 in 200.0..=20000.0, q = 0.707 in 0.1..=4.0, }
    /// `threshold` in dBFS, `range` the most it turns a quiet part down, in dB.
    Gate {
        threshold = -50.0 in -80.0..=0.0,
        ratio = 4.0 in 1.0..=20.0,
        range = -24.0 in -60.0..=0.0,
        attack = 5.0 in 0.01..=2000.0,
        release = 150.0 in 0.01..=9000.0,
    }
    Deesser { intensity = 0.4 in 0.0..=1.0, max = 0.5 in 0.0..=1.0, freq = 0.5 in 0.0..=1.0, }
    Exciter {
        amount = 1.0 in 0.0..=10.0,
        drive = 8.5 in 0.1..=10.0,
        blend = 0.0 in -10.0..=10.0,
        freq = 7500.0 in 2000.0..=12000.0,
    }
    BassEnhancer { boost = 2.0 in 1.0..=12.0, cutoff = 100.0 in 50.0..=900.0, mix = 0.5 in 0.0..=1.0, }
    Crystalizer { intensity = 2.0 in 0.0..=10.0, }
    /// `maxgain` in dB, `peak` in dBFS.
    AutoGain { maxgain = 12.0 in 0.0..=30.0, peak = -1.0 in -12.0..=0.0, compress = 0.0 in 0.0..=30.0, }
    Crossfeed { strength = 0.3 in 0.0..=1.0, range = 0.5 in 0.0..=1.0, }
    /// `repeats` echoes, `delay` apart, each `level` times the one before.
    Echo { delay = 250.0 in 10.0..=1000.0, level = 0.35 in 0.01..=0.9, repeats = 2.0 in 1.0..=4.0, }
    /// Room reverb (`room.rs`). Levels are linear, `size` in metres, `decay` the RT60 in seconds.
    Room {
        dry = 0.8 in 0.0..=1.0,
        early = 0.1 in 0.0..=1.0,
        send = 0.2 in 0.0..=1.0,
        late = 0.2 in 0.0..=1.0,
        size = 12.0 in 4.0..=60.0,
        width = 1.0 in 0.0..=1.5,
        predelay = 8.0 in 0.0..=100.0,
        decay = 0.6 in 0.1..=8.0,
        diffuse = 0.7 in 0.0..=1.0,
        high_cut = 16000.0 in 1000.0..=16000.0,
        early_damp = 10000.0 in 1000.0..=16000.0,
        late_damp = 9400.0 in 1000.0..=16000.0,
        low_cut = 4.0 in 0.0..=200.0,
        low_boost = 0.5 in 0.0..=1.0,
        boost_freq = 600.0 in 100.0..=1500.0,
    }
    /// One band of the multiband compressor: it reaches from the band below up to `upto` Hz (the
    /// last one to the top). Thresholds, knees and gains in dB, times in ms, `mix` of the compressed
    /// sound against the dry one. `upward`, `solo`, `mute` and `bypass` are switches, 0 or 1.
    CompBand {
        upto = 20000.0 in 20.0..=20000.0,
        threshold = -18.0 in -60.0..=0.0,
        ratio = 2.0 in 1.0..=10.0,
        knee = 9.0 in 0.0..=18.0,
        attack = 20.0 in 0.01..=2000.0,
        release = 250.0 in 0.01..=9000.0,
        gain = 0.0 in 0.0..=24.0,
        mix = 1.0 in 0.0..=1.0,
        upward = 0.0 in 0.0..=1.0,
        solo = 0.0 in 0.0..=1.0,
        mute = 0.0 in 0.0..=1.0,
        bypass = 0.0 in 0.0..=1.0,
    }
    /// Three bands, each with its own soft clipper.
    MultiClipper {
        split_low = 150.0 in 40.0..=800.0,
        split_high = 2500.0 in 1000.0..=12000.0,
        low_threshold = -3.0 in -24.0..=0.0, mid_threshold = -3.0 in -24.0..=0.0, high_threshold = -3.0 in -24.0..=0.0,
        low_gain = 0.0 in -12.0..=12.0, mid_gain = 0.0 in -12.0..=12.0, high_gain = 0.0 in -12.0..=12.0,
        low_solo = 0.0 in 0.0..=1.0, mid_solo = 0.0 in 0.0..=1.0, high_solo = 0.0 in 0.0..=1.0,
        low_mute = 0.0 in 0.0..=1.0, mid_mute = 0.0 in 0.0..=1.0, high_mute = 0.0 in 0.0..=1.0,
        low_bypass = 0.0 in 0.0..=1.0, mid_bypass = 0.0 in 0.0..=1.0, high_bypass = 0.0 in 0.0..=1.0,
    }
    /// Soft clipper: `threshold` in dBFS where it flattens, `output` the level after, in dB.
    Clipper { threshold = -3.0 in -24.0..=0.0, output = 0.0 in -12.0..=12.0, }
}

pub const MIN_COMP_BANDS: usize = 2;
pub const MAX_COMP_BANDS: usize = 8;

/// A compressor of its own for each of 2 to 8 bands.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Multiband {
    #[serde(default)]
    pub bands: Vec<CompBand>,
    /// The three-band form's numbers (`low_threshold`, `split_high`, …), read once from a rack
    /// saved before the bands could be counted.
    #[serde(flatten, skip_serializing)]
    old: std::collections::BTreeMap<String, f64>,
}

impl Default for Multiband {
    fn default() -> Self {
        Self::three(&Default::default())
    }
}

impl Multiband {
    fn three(old: &std::collections::BTreeMap<String, f64>) -> Self {
        let get = |key: &str, or: f64| old.get(key).copied().unwrap_or(or);
        let band = |name: &str, upto: f64, attack: f64, release: f64| {
            let n = |key: &str, or: f64| get(&format!("{name}_{key}"), or);
            let d = CompBand::default();
            CompBand {
                upto,
                threshold: n("threshold", d.threshold),
                ratio: n("ratio", d.ratio),
                knee: n("knee", d.knee),
                attack: n("attack", attack),
                release: n("release", release),
                gain: n("gain", d.gain),
                solo: n("solo", 0.0),
                mute: n("mute", 0.0),
                ..d
            }
        };
        let bands = vec![
            band("low", get("split_low", 150.0), 20.0, 250.0),
            band("mid", get("split_high", 2500.0), 10.0, 150.0),
            band("high", 20000.0, 5.0, 100.0),
        ];
        Self { bands, old: Default::default() }
    }

    /// 2 to [`MAX_COMP_BANDS`] bands, each ending above the one below.
    fn sanitize(&mut self) {
        if self.bands.len() < MIN_COMP_BANDS {
            *self = Self::three(&self.old);
        }
        self.old.clear();
        self.bands.truncate(MAX_COMP_BANDS);
        let count = self.bands.len();
        let mut below = 20.0;
        for (i, b) in self.bands.iter_mut().enumerate() {
            b.sanitize();
            // Room is left above for the bands still to come.
            let ceiling = 18000.0 / 1.1f64.powi((count - 1 - i) as i32);
            b.upto = if i + 1 == count { 20000.0 } else { b.upto.clamp(below * 1.1, ceiling) };
            below = b.upto;
        }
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
    Highpass(Highpass),
    Lowpass(Lowpass),
    Gate(Gate),
    Deesser(Deesser),
    Exciter(Exciter),
    BassEnhancer(BassEnhancer),
    Crystalizer(Crystalizer),
    AutoGain(AutoGain),
    Crossfeed(Crossfeed),
    Echo(Echo),
    Room(Room),
    Multiband(Multiband),
    Clipper(Clipper),
    MultiClipper(MultiClipper),
}

/// Where the room reverb's responses are written, and how this mpv's `afir` is told not to
/// rescale them. Without it a room passes the sound through.
pub(crate) struct Rooms<'a> {
    pub dir: &'a std::path::Path,
    pub normalization: &'a str,
}

impl Rooms<'_> {
    /// Named by the settings, so a changed room is a new file and an unchanged one is reused.
    pub fn file(&self, room: &Room) -> std::path::PathBuf {
        use std::hash::{Hash, Hasher};
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        format!("{room:?}").hash(&mut hash);
        self.dir.join(format!("room-{:016x}.wav", hash.finish()))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Module {
    /// Unique in the rack: the kind's name, then `<kind>-2`, `<kind>-3`, … (see [`number`]).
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

/// Which instance of `kind` the id names: 1 for `kind`, n for `kind-n`. Only the canonical spelling,
/// since the number goes into the filters' names.
fn number(id: &str, kind: &str) -> Option<u32> {
    if id == kind {
        return Some(1);
    }
    let digits = id.strip_prefix(kind)?.strip_prefix('-')?;
    digits.parse().ok().filter(|n: &u32| *n >= 2 && n.to_string() == digits)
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
            Self::Highpass(_) => "highpass",
            Self::Lowpass(_) => "lowpass",
            Self::Gate(_) => "gate",
            Self::Deesser(_) => "deesser",
            Self::Exciter(_) => "exciter",
            Self::BassEnhancer(_) => "bassenhancer",
            Self::Crystalizer(_) => "crystalizer",
            Self::AutoGain(_) => "autogain",
            Self::Crossfeed(_) => "crossfeed",
            Self::Echo(_) => "echo",
            Self::Room(_) => "room",
            Self::Multiband(_) => "multiband",
            Self::Clipper(_) => "clipper",
            Self::MultiClipper(_) => "multiclipper",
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
            Self::Highpass(p) => p.sanitize(),
            Self::Lowpass(p) => p.sanitize(),
            Self::Gate(p) => p.sanitize(),
            Self::Deesser(p) => p.sanitize(),
            Self::Exciter(p) => p.sanitize(),
            Self::BassEnhancer(p) => p.sanitize(),
            Self::Crystalizer(p) => p.sanitize(),
            Self::AutoGain(p) => p.sanitize(),
            Self::Crossfeed(p) => p.sanitize(),
            Self::Echo(p) => {
                p.sanitize();
                p.repeats = p.repeats.round();
            }
            Self::Room(p) => p.sanitize(),
            Self::Multiband(p) => p.sanitize(),
            Self::Clipper(p) => p.sanitize(),
            Self::MultiClipper(p) => p.sanitize(),
        }
    }

    /// The filter, its instance name and `(option, value)` pairs, for the single-filter modules:
    /// one list for both building the graph and retuning it.
    fn options(&self) -> (&'static str, &'static str, Vec<(&'static str, String)>) {
        let same = |pairs: &[(&'static str, f64)]| -> Vec<(&'static str, String)> {
            pairs.iter().map(|&(key, v)| (key, v.to_string())).collect()
        };
        match self {
            Self::Equalizer(_) => unreachable!("built by EqConfig::stages"),
            Self::Bass(s) => (
                "lowshelf",
                "bass",
                same(&[("frequency", s.freq), ("width", s.q), ("gain", s.gain)]),
            ),
            Self::Treble(s) => (
                "highshelf",
                "treble",
                same(&[("frequency", s.freq), ("width", s.q), ("gain", s.gain)]),
            ),
            Self::Compressor(c) => (
                "acompressor",
                "comp",
                same(&[
                    // The filter's own floor is a hair above -60.206 dB.
                    ("threshold", linear(c.threshold).max(0.000977)),
                    ("ratio", c.ratio),
                    ("attack", c.attack),
                    ("release", c.release),
                    ("makeup", linear(c.makeup).min(64.0)),
                ]),
            ),
            Self::Limiter(l) => (
                "alimiter",
                "lim",
                same(&[("limit", linear(l.ceiling).max(0.0625)), ("release", l.release)]),
            ),
            Self::Stereo(s) => {
                ("stereotools", "st", same(&[("slev", s.width), ("balance_out", s.balance)]))
            }
            Self::Highpass(p) => ("highpass", "hp", same(&[("frequency", p.freq), ("width", p.q)])),
            Self::Lowpass(p) => ("lowpass", "lp", same(&[("frequency", p.freq), ("width", p.q)])),
            Self::Gate(g) => (
                "agate",
                "gate",
                same(&[
                    ("threshold", linear(g.threshold)),
                    ("ratio", g.ratio),
                    ("range", linear(g.range)),
                    ("attack", g.attack),
                    ("release", g.release),
                ]),
            ),
            Self::Deesser(d) => {
                ("deesser", "ess", same(&[("i", d.intensity), ("m", d.max), ("f", d.freq)]))
            }
            Self::Exciter(e) => (
                "aexciter",
                "exc",
                same(&[
                    ("amount", e.amount),
                    ("drive", e.drive),
                    ("blend", e.blend),
                    ("freq", e.freq),
                ]),
            ),
            Self::BassEnhancer(b) => (
                "asubboost",
                "sub",
                same(&[("boost", b.boost), ("cutoff", b.cutoff), ("wet", b.mix)]),
            ),
            Self::Crystalizer(c) => ("crystalizer", "crys", same(&[("i", c.intensity)])),
            Self::AutoGain(a) => (
                "dynaudnorm",
                "auto",
                same(&[
                    ("maxgain", linear(a.maxgain)),
                    ("peak", linear(a.peak)),
                    ("compress", a.compress),
                ]),
            ),
            Self::Crossfeed(c) => {
                ("crossfeed", "cf", same(&[("strength", c.strength), ("range", c.range)]))
            }
            Self::Echo(e) => {
                let taps = 1..=e.repeats as i32;
                let delays: Vec<_> =
                    taps.clone().map(|n| (e.delay * f64::from(n)).to_string()).collect();
                // aecho refuses a decay of 0.
                let decays: Vec<_> = taps.map(|n| e.level.powi(n).max(0.001).to_string()).collect();
                ("aecho", "echo", vec![("delays", delays.join("|")), ("decays", decays.join("|"))])
            }
            // Several filters each (`stages`); here only so a change is seen and rebuilds.
            Self::Room(r) => ("room", "room", vec![("all", format!("{r:?}"))]),
            Self::Multiband(m) => ("multiband", "mb", vec![("all", format!("{m:?}"))]),
            Self::MultiClipper(m) => ("multiclipper", "mc", vec![("all", format!("{m:?}"))]),
            Self::Clipper(c) => (
                "asoftclip",
                "clip",
                same(&[("threshold", linear(c.threshold)), ("output", linear(c.output))]),
            ),
        }
    }

    /// Options no control moves.
    fn fixed(&self) -> &'static str {
        match self {
            Self::Limiter(_) => ":level=disabled:latency=1",
            // Spelled out: older FFmpeg defaults to a feedback echo and a quieter dry signal.
            Self::BassEnhancer(_) => ":dry=1:decay=0:feedback=0.9",
            // Its own clipper would cut boosts before the safety limiter sees them.
            Self::Crystalizer(_) => ":c=0",
            // Short frames: about a second of look-ahead instead of fifteen.
            Self::AutoGain(_) => ":framelen=200:gausssize=11",
            Self::Echo(_) => ":in_gain=1:out_gain=1",
            Self::Clipper(_) => ":type=tanh:oversample=4",
            _ => "",
        }
    }

    /// Whether the filter takes `af-command`; the others are retuned by rebuilding the graph.
    fn tunable(&self) -> bool {
        !matches!(
            self,
            Self::Deesser(_)
                | Self::Echo(_)
                | Self::Room(_)
                | Self::Multiband(_)
                | Self::Clipper(_)
                | Self::MultiClipper(_)
        )
    }

    /// `tag` tells the instances of a kind apart in the filters' names; empty for the first.
    fn stages(&self, tag: &str) -> Vec<String> {
        match self {
            Self::Equalizer(e) => return e.stages(tag),
            // A stand-in until `chain_with` knows where the response file is.
            Self::Room(_) => return vec!["anull".into()],
            Self::Multiband(m) => return vec![multiband_stage(m, tag)],
            Self::MultiClipper(m) => return vec![multiclipper_stage(m, tag)],
            _ => {}
        }
        let (filter, name, options) = self.options();
        let mut stage = String::new();
        for (key, value) in options {
            // A width is a Q only with `t=q`, which has to come first.
            if key == "width" {
                stage.push_str(":t=q");
            }
            stage.push_str(&format!(":{key}={value}"));
        }
        stage.push_str(self.fixed());
        vec![format!("{filter}@{name}{tag}={}", &stage[1..])]
    }
}

impl Module {
    fn tag(&self) -> String {
        match number(&self.id, self.effect.id()) {
            Some(n) if n > 1 => n.to_string(),
            _ => String::new(),
        }
    }

    fn stages(&self) -> Vec<String> {
        self.effect.stages(&self.tag())
    }
}

impl Rack {
    pub fn from_eq(eq: EqConfig) -> Self {
        Self::default().with_eq(eq)
    }

    /// The rack with its equalizer replaced, in place, or put first.
    pub fn with_eq(self, eq: EqConfig) -> Self {
        self.with_eq_at(None, eq)
    }

    /// [`Self::with_eq`] for the equalizer called `id`; the first one if none is.
    pub fn with_eq_at(mut self, id: Option<&str>, mut eq: EqConfig) -> Self {
        let index = self.equalizer_index(id);
        // New bands for a headphone module (an imported file) keep it one.
        if let Some(Effect::Equalizer(old)) = index.map(|i| &self.modules[i].effect) {
            eq.headphone = eq.headphone.or_else(|| old.headphone.clone());
        }
        let (on, effect) = (eq.on, Effect::Equalizer(eq));
        match index {
            Some(i) => (self.modules[i].on, self.modules[i].effect) = (on, effect),
            None => self.modules.insert(0, Module { id: "equalizer".into(), on, effect }),
        }
        self.v = 2;
        self
    }

    fn equalizer_index(&self, id: Option<&str>) -> Option<usize> {
        let is_eq = |m: &Module| matches!(m.effect, Effect::Equalizer(_));
        let plain = |m: &Module| matches!(&m.effect, Effect::Equalizer(e) if e.headphone.is_none());
        id.and_then(|id| self.modules.iter().position(|m| is_eq(m) && m.id == id))
            .or_else(|| self.modules.iter().position(plain))
    }

    /// The first equalizer's settings; flat and off when there is none.
    pub fn equalizer(&self) -> EqConfig {
        self.equalizer_at(None)
    }

    pub fn equalizer_at(&self, id: Option<&str>) -> EqConfig {
        let Some(m) = self.equalizer_index(id).map(|i| &self.modules[i]) else {
            return EqConfig::default();
        };
        match &m.effect {
            Effect::Equalizer(e) => EqConfig { on: m.on, ..e.clone() },
            _ => EqConfig::default(),
        }
    }

    /// At most [`MAX_MODULES`], each with its own id, every number in range.
    pub fn sanitized(mut self) -> Self {
        self.v = 2;
        self.modules.truncate(MAX_MODULES);
        let mut seen: Vec<String> = Vec::new();
        for m in &mut self.modules {
            let kind = m.effect.id();
            if number(&m.id, kind).is_none() || seen.contains(&m.id) {
                let mut id = kind.to_owned();
                let mut n = 1;
                while seen.contains(&id) {
                    n += 1;
                    id = format!("{kind}-{n}");
                }
                m.id = id;
            }
            seen.push(m.id.clone());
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
        self.modules.iter().filter(|m| m.on && !m.stages().is_empty())
    }

    /// The `@rack` filter, or `None` when nothing in it does anything.
    pub fn chain(&self) -> Option<String> {
        self.chain_with(None)
    }

    /// The rooms in the graph: each needs its response file written before the graph is set.
    pub(crate) fn rooms(&self) -> impl Iterator<Item = &Room> {
        self.active().filter_map(|m| match &m.effect {
            Effect::Room(r) => Some(r),
            _ => None,
        })
    }

    pub(crate) fn chain_with(&self, rooms: Option<&Rooms>) -> Option<String> {
        let stages: Vec<String> = self
            .active()
            .flat_map(|m| match (&m.effect, rooms) {
                (Effect::Room(r), Some(rooms)) => vec![room_stage(r, rooms, &m.tag())],
                _ => m.stages(),
            })
            .collect();
        let safety = if self.loud { String::new() } else { format!(",{SAFETY}") };
        if stages.is_empty() {
            return None;
        }
        let graph = format!("aformat=sample_fmts=dblp,{}{safety}", stages.join(","));
        // mpv's [brackets] do not nest, and a branching graph has its own: quote it by length.
        Some(if graph.contains('[') {
            format!("@rack:lavfi=graph=%{}%{graph}", graph.len())
        } else {
            format!("@rack:lavfi=[{graph}]")
        })
    }

    /// The commands that turn the running graph of `self` into that of `next`, or `None` when
    /// the graph has to be rebuilt (a module added, removed, switched or moved, or the
    /// equalizer's own shape changed).
    pub fn live_diff(&self, next: &Self) -> Option<Vec<LiveCommand>> {
        let shape =
            |r: &Self| r.active().map(|m| (m.effect.id(), m.id.clone())).collect::<Vec<_>>();
        let before = shape(self);
        if before.is_empty() || before != shape(next) || self.loud != next.loud {
            return None;
        }
        let mut out = Vec::new();
        for (a, b) in self.active().zip(next.active()) {
            let tag = a.tag();
            if let (Effect::Equalizer(a), Effect::Equalizer(b)) = (&a.effect, &b.effect) {
                out.extend(a.live_diff(b, &tag)?);
                continue;
            }
            let ((filter, name, old), (.., new)) = (a.effect.options(), b.effect.options());
            for ((command, was), (_, value)) in old.into_iter().zip(new) {
                if was != value {
                    if !a.effect.tunable() {
                        return None;
                    }
                    let target = format!("{filter}@{name}{tag}");
                    out.push(LiveCommand { target, command, value });
                }
            }
        }
        Some(out)
    }
}

/// Bands through their own filters and summed again, as one stage of the chain: `splits` in Hz,
/// one `(solo, mute, filter)` a band. With a band soloed only the soloed ones sound; a muted or
/// unsoloed band is turned to nothing.
fn split_stage(name: &str, t: &str, splits: &[f64], bands: Vec<(f64, f64, String)>) -> String {
    let soloing = bands.iter().any(|&(solo, ..)| solo >= 0.5);
    let pad = |i: usize, end: &str| format!("[{name}{i}{end}_{t}]");
    let inputs: String = (0..bands.len()).map(|i| pad(i, "")).collect();
    let outputs: String = (0..bands.len()).map(|i| pad(i, "c")).collect();
    let count = bands.len();
    let chains: Vec<String> = bands
        .into_iter()
        .enumerate()
        .map(|(i, (solo, mute, filter))| {
            let heard = if soloing { solo >= 0.5 } else { mute < 0.5 };
            let filter = if heard { filter } else { "volume=0".into() };
            format!("{}{filter}{}", pad(i, ""), pad(i, "c"))
        })
        .collect();
    let splits: Vec<String> = splits.iter().map(f64::to_string).collect();
    format!(
        "acrossover=split={}:order=4th{inputs};{};{outputs}amix=inputs={count}:normalize=0",
        splits.join("|"),
        chains.join(";"),
    )
}

fn multiband_stage(m: &Multiband, t: &str) -> String {
    let mut m = m.clone();
    m.sanitize();
    let splits: Vec<f64> = m.bands[..m.bands.len() - 1].iter().map(|b| b.upto).collect();
    let bands = m
        .bands
        .iter()
        .map(|b| {
            let mut filter = format!(
                "acompressor=threshold={}:ratio={}:knee={}:attack={}:release={}:makeup={}",
                linear(b.threshold).max(0.000977),
                b.ratio,
                // The filter takes a factor of 1 to 8.
                linear(b.knee).min(8.0),
                b.attack,
                b.release,
                linear(b.gain).min(64.0),
            );
            if b.upward >= 0.5 {
                filter.push_str(":mode=upward");
            }
            if b.mix < 1.0 {
                filter.push_str(&format!(":mix={}", b.mix));
            }
            if b.bypass >= 0.5 {
                filter = "anull".into();
            }
            (b.solo, b.mute, filter)
        })
        .collect();
    split_stage("mb", t, &splits, bands)
}

fn multiclipper_stage(m: &MultiClipper, t: &str) -> String {
    let clip = |solo: f64, mute: f64, bypass: f64, threshold: f64, gain: f64| {
        let filter = if bypass >= 0.5 {
            "anull".into()
        } else {
            format!(
                "asoftclip=type=tanh:threshold={}:output={}:oversample=4",
                linear(threshold),
                linear(gain),
            )
        };
        (solo, mute, filter)
    };
    split_stage(
        "mc",
        t,
        &[m.split_low, m.split_high],
        vec![
            clip(m.low_solo, m.low_mute, m.low_bypass, m.low_threshold, m.low_gain),
            clip(m.mid_solo, m.mid_mute, m.mid_bypass, m.mid_threshold, m.mid_gain),
            clip(m.high_solo, m.high_mute, m.high_bypass, m.high_threshold, m.high_gain),
        ],
    )
}

/// Dry signal beside the convolved one. The response already carries the early and late levels.
fn room_stage(r: &Room, rooms: &Rooms, t: &str) -> String {
    format!(
        "aformat=sample_rates=48000:sample_fmts=fltp:channel_layouts=stereo,asplit[rvd{t}][rvs{t}];\
         amovie=filename={},aformat=sample_fmts=fltp[rvi{t}];\
         [rvs{t}][rvi{t}]afir=dry=1:wet=1:irfmt=input:irgain=1:{}:minp=1024:maxp=8192[rvw{t}];\
         [rvd{t}][rvw{t}]amix=inputs=2:weights='{} 1':normalize=0,aformat=sample_fmts=dblp",
        crate::graph_path(&rooms.file(r)),
        rooms.normalization,
        r.dry,
    )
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
    fn multiband_counts_its_bands_and_reads_the_old_form() {
        let old: Rack = serde_json::from_str(
            r#"{"v":2,"modules":[{"id":"multiband","on":true,"kind":"multiband",
                "params":{"split_low":200,"split_high":3000,"mid_ratio":4,"high_mute":1}}]}"#,
        )
        .unwrap();
        let old = old.sanitized();
        let Effect::Multiband(m) = &old.modules[0].effect else { panic!() };
        let upto: Vec<f64> = m.bands.iter().map(|b| b.upto).collect();
        assert_eq!(upto, [200.0, 3000.0, 20000.0]);
        assert_eq!((m.bands[1].ratio, m.bands[2].mute), (4.0, 1.0));

        // Eight bands out of order still make rising splits, and a bypassed one compresses nothing.
        let mut eight = Multiband {
            bands: vec![CompBand { upto: 100.0, ..Default::default() }; 9],
            ..Default::default()
        };
        eight.bands[3].bypass = 1.0;
        eight.sanitize();
        assert_eq!(eight.bands.len(), MAX_COMP_BANDS);
        assert!(eight.bands.windows(2).all(|w| w[1].upto > w[0].upto));
        let graph = multiband_stage(&eight, "");
        assert!(
            graph.contains("amix=inputs=8") && graph.matches("acompressor").count() == 7,
            "{graph}"
        );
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
    fn sanitizing_names_every_instance_and_clamps() {
        let named = |id: &str, effect| Module { id: id.into(), on: true, effect };
        let r = rack(vec![
            named(
                "compressor",
                Effect::Compressor(Compressor { ratio: 50.0, ..Default::default() }),
            ),
            named("compressor", Effect::Compressor(Compressor::default())),
            named("treble-02", Effect::Treble(Shelf { gain: f64::NAN, ..Default::default() })),
            named("echo-7", Effect::Echo(Echo { level: 9.0, repeats: 2.6, ..Default::default() })),
        ]);
        let ids: Vec<_> = r.modules.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["compressor", "compressor-2", "treble", "echo-7"]);
        assert!(matches!(&r.modules[0].effect, Effect::Compressor(c) if c.ratio == 10.0));
        assert!(
            matches!(&r.modules[2].effect, Effect::Treble(s) if s.gain == 0.0 && s.freq == 8000.0)
        );
        assert!(
            matches!(&r.modules[3].effect, Effect::Echo(e) if e.level == 0.9 && e.repeats == 3.0)
        );
        let many = vec![module(Effect::Gate(Gate::default())); 40];
        assert_eq!(rack(many).modules.len(), MAX_MODULES);
    }

    /// Two equalizers in one graph: every filter has its own name, and a change reaches only its own.
    #[test]
    fn equalizers_stack() {
        let eq = |g| module(Effect::Equalizer(EqConfig::graphic10(&[g; 10])));
        let echo = module(Effect::Echo(Echo::default()));
        let a = rack(vec![eq(1.0), eq(2.0), echo]);
        let chain = a.chain().unwrap();
        for name in ["equalizer@b0=", "equalizer@b0_2=", "volume@pre=", "volume@pre2="] {
            assert_eq!(chain.matches(name).count(), 1, "{name} in {chain}");
        }
        assert!(
            chain.contains("aecho@echo=delays=250|500:decays=0.35|0.12249999999999998:"),
            "{chain}"
        );
        let b = a.clone().with_eq_at(Some("equalizer-2"), EqConfig::graphic10(&[3.0; 10]));
        let got = a.live_diff(&b).unwrap();
        assert_eq!(got.len(), 10);
        assert_eq!(got[0].target, "equalizer@b0_2");
        // aecho takes no commands: the graph is rebuilt.
        let mut c = a.clone();
        c.modules[2].effect = Effect::Echo(Echo { level: 0.5, ..Default::default() });
        assert_eq!(a.live_diff(&c), None);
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

    #[test]
    fn plain_equalizer_commands_leave_a_headphone_correction_alone() {
        let phones = EqConfig { on: true, headphone: Some("HD 600".into()), ..Default::default() };
        let rack = Rack { modules: vec![module(Effect::Equalizer(phones))], ..Default::default() };
        let rack = rack.with_eq(EqConfig::graphic10(&[3.0; 10]));
        assert_eq!(rack.modules.len(), 2);
        assert_eq!(rack.equalizer().headphone, None);
        // Importing into it by id keeps the mark.
        let rack = rack.sanitized();
        let id = rack.modules[1].id.clone();
        let rack = rack.with_eq_at(Some(&id), EqConfig::default());
        assert_eq!(rack.equalizer_at(Some(&id)).headphone.as_deref(), Some("HD 600"));
    }
}
