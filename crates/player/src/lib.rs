//! libmpv wrapper. context/14. YouTube-agnostic: takes a fully-resolved URL + headers, never
//! a videoId. The orchestrator feeds it a 1-track lookahead, which goes into mpv's own playlist
//! for a gapless transition, or onto a second mpv instance when crossfading is on: one file at a
//! time per instance, so an overlap needs a second deck (see [`Decks`]).
//!
//! The spectrum analyzer's `@viz` filter ([`viz_filter`]) adapts the approach of
//! ergosteur/YTMinamp-limusic (branch `ytminamp`), GPL-3.0-or-later like this project.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use libmpv2::events::{Event, EventContext, PropertyData};
use libmpv2::mpv_node::MpvNode;
use libmpv2::{Format, Mpv};
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};

mod video;
pub use video::{GlDisplay, Thumbnail, VideoRenderer};

mod decode;
pub use decode::decode_to_wav;

mod apo;
pub use apo::{parse_apo, to_apo_graphic, to_apo_parametric, APO_MAX_BYTES};
mod eq;
mod rack;
mod room;
pub use eq::{EqBand, EqConfig, EqMode, EqType, LiveCommand, MAX_BANDS, OCTAVE_Q};
pub use rack::{
    AutoGain, BassEnhancer, Clipper, CompBand, Compressor, Crossfeed, Crystalizer, Deesser, Echo,
    Effect, Exciter, Gate, Highpass, Limiter, Lowpass, Module, MultiClipper, Multiband, Rack, Room,
    Shelf, Stereo,
};
mod starve;

mod mpv;
pub use mpv::*;
mod playback;
use playback::*;
mod transition;
use transition::*;
mod controls;
use controls::*;
mod analysis;
pub use analysis::*;
mod filters;
use filters::*;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("mpv: {0}")]
    Mpv(#[from] libmpv2::Error),
    /// mpv refused a chain carrying the tempo/pitch filter, which means this libmpv was built without
    /// librubberband. Its own answer is `Raw(-9)`, so it needs saying in words: this one reaches
    /// the user as a toast.
    #[error("Tempo and pitch adjustment aren't available in this build")]
    NoPitchFilter,
    #[error("Reverb isn't available: {0}")]
    Reverb(String),
    #[error("Invalid playback effect values")]
    InvalidParams,
}

/// Events pumped from mpv's event thread. context/14 §player surface.
#[derive(Debug, Clone)]
pub enum PlayerEvent {
    Position(f64),
    Duration(f64),
    /// Playback started or stopped, emitted only on a real change.
    ///
    /// Derived from mpv's `pause` **and** `idle-active`, because `pause` alone is a trap: it starts
    /// out `false` and a `loadfile` doesn't touch it, so starting a track sets `false` → `false`
    /// and fires **no** property event at all. `idle-active` is the one that actually flips when a
    /// file starts (and when the playlist runs dry). Anything reading playback state off `pause`
    /// alone never hears that a track began, and only recovers on a manual pause/unpause.
    Playing(bool),
    /// mpv's `pause` flag changed: someone pressed pause or play. Unlike [`PlayerEvent::Playing`]
    /// this says nothing when the playlist runs dry or a new file starts, which is what a Listen
    /// Together host has to broadcast: a track change is announced on its own, and a "stopped"
    /// from the gap between two tracks reaches the room after the next one has started.
    Paused(bool),
    /// One track finished normally (EOF) — orchestrator advances the queue.
    TrackEnded,
    /// Repeat-one started the file over. `loop-file` sends no end-file, so this is the only sign
    /// a new pass began; the app counts it as a new play (#518).
    Looped,
    /// One track died (end-file with error, e.g. its URL 403'd). mpv may have auto-advanced
    /// into the next playlist entry or gone idle — the orchestrator asks [`Player::is_idle`].
    TrackFailed(String),
    /// mpv could not open the audio device, so the file ended with an error that has nothing to do
    /// with the stream: the device went away under it (sleep/resume, unplugged, a driver restart).
    /// Kept apart from [`PlayerEvent::TrackFailed`] because the two want opposite handling, see
    /// `AppState::on_audio_device_lost`.
    AudioDeviceLost,
    /// The crossfade preload deck failed to open the *next* track (dead or 403 URL). Kept apart
    /// from [`PlayerEvent::TrackFailed`] because reporting it as that would skip the track the
    /// user is hearing; what is owed is evicting the next track's cached URL, see
    /// `AppState::on_lookahead_failed`.
    LookaheadFailed(String),
    /// mpv could not open the music video for the audio file it names (exactly as mpv was handed
    /// it). The sound is unaffected; the app decides whether another stream for the picture is
    /// worth trying. The open is a network round trip, so a skip or a crossfade can land first,
    /// and the file named is then no longer the one playing.
    VideoFailed(String),
    /// The file named (exactly as mpv was handed it) keeps running dry mid-song: it downloads
    /// slower than it plays (#956). Sent once per stretch of playback, never for the buffering a
    /// load or a seek causes (`starve.rs`). Whether another copy of the stream is worth asking for
    /// is the app's call.
    Starving(String),
    Error(String),
}

/// The player. Wraps `Arc<Mpv>` (Send+Sync); an event loop runs on a dedicated OS thread per deck
/// and pumps [`PlayerEvent`]s into a channel taken once via [`Player::take_events`].
pub struct Player {
    decks: Arc<Decks>,
    events: Option<UnboundedReceiver<PlayerEvent>>,
}

#[derive(Clone)]
struct AudioFilters {
    // Gain belongs to each track; effects belong to the listening session.
    gain: [Option<f64>; 2],
    speed: f64,
    semitones: i32,
    reverb: Reverb,
    /// Shared, not copied: see [`Rack::chain`]. A rack that does nothing adds no filter at all.
    rack: Arc<Rack>,
    /// This deck's running graph was retuned by `af-command`, so mpv's stored `af` is behind it
    /// (see [`settle_rack`]).
    retuned: [bool; 2],
    /// The same for this deck's `@gain` filter (see [`Player::set_gain`]). Kept apart because a
    /// new file only needs the command sent again, not a rebuild.
    gain_retuned: [bool; 2],
    /// The `@min` and `@mout` level meters around the rack (see [`meter_filter`]).
    meters: bool,
    /// The spectrum analyzer's `@viz` filter sits last in the chain (see [`viz_filter`]).
    viz: bool,
    /// The analyzer's [`VIZ_FINE`] bands instead of [`VIZ_BANDS`].
    viz_fine: bool,
    /// Vocals turned down while karaoke waits for its instrumental (see [`vocal_cut_filter`]).
    vocal_cut: bool,
}

/// Centre frequencies of the 10 bands, the standard octave-spaced graphic-EQ layout (ISO,
/// doubling each band: 31 Hz to 16 kHz) rather than Winamp's older, bass-skewed set — the one
/// most equalizers settled on since, Poweramp included.
pub const EQ_BANDS: [f64; 10] =
    [31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0];

/// Named gain curves over [`EQ_BANDS`], one app's own: shaped by hand to be musically sensible
/// for what each name suggests, not lifted from any other app's (unpublished) preset table. A
/// user's own custom curve is just 10 numbers kept in settings, never one of these.
pub const EQ_PRESETS: [(&str, [f64; 10]); 13] = [
    ("flat", [0.0; 10]),
    ("bass_boost", [6.0, 5.0, 4.0, 2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
    ("treble_boost", [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 2.0, 4.0, 5.0, 6.0]),
    ("vocal", [-2.0, -2.0, -1.0, 1.0, 3.0, 3.0, 2.0, 1.0, 0.0, -1.0]),
    ("rock", [4.0, 3.0, 2.0, 0.0, -1.0, 0.0, 1.0, 3.0, 4.0, 4.0]),
    ("pop", [-1.0, 0.0, 2.0, 3.0, 3.0, 1.0, 0.0, -1.0, -1.0, -1.0]),
    ("jazz", [3.0, 2.0, 1.0, 2.0, -1.0, -1.0, 0.0, 1.0, 2.0, 3.0]),
    ("classical", [3.0, 2.0, 1.0, 1.0, -1.0, -1.0, -1.0, 0.0, 2.0, 3.0]),
    ("dance", [5.0, 4.0, 1.0, 0.0, -2.0, -3.0, -2.0, 0.0, 1.0, 1.0]),
    ("acoustic", [3.0, 2.0, 1.0, 0.0, 0.0, 1.0, 2.0, 2.0, 1.0, 1.0]),
    ("loudness", [5.0, 3.0, 0.0, -1.0, -1.0, 0.0, 0.0, 1.0, 3.0, 5.0]),
    ("electronic", [4.0, 4.0, 1.0, 0.0, -2.0, 1.0, 0.0, 1.0, 3.0, 4.0]),
    ("night", [-4.0, -3.0, -1.0, 0.0, 1.0, 2.0, 2.0, 1.0, -1.0, -3.0]),
];

/// Session reverb controls. Dry and wet are independent signal levels, not a crossfade.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reverb {
    pub enabled: bool,
    pub preset: u8, // 1..=6: small/medium/large room, medium/large hall, plate.
    pub dry: u8,
    pub wet: u8,
    pub decay: f64,      // Nominal RT60, seconds.
    pub pre_delay: u16,  // Additional delay of the wet signal, milliseconds.
    pub damping: u16,    // Wet high-cut frequency, Hz.
    pub reflections: u8, // Level of the IR's first 80 ms, relative to its later tail.
}

impl Default for Reverb {
    fn default() -> Self {
        Self {
            enabled: false,
            preset: 3,
            dry: 100,
            wet: 25,
            decay: 1.1,
            pre_delay: 0,
            damping: 8000,
            reflections: 100,
        }
    }
}

const REVERB_DECAYS: [f64; 6] = [0.4, 0.7, 1.1, 1.8, 3.2, 1.8];

const REVERB_PRESETS: [(&str, &[u8]); 6] = [
    ("small-room", include_bytes!("../assets/small-room.wav")),
    ("medium-room", include_bytes!("../assets/medium-room.wav")),
    ("large-room", include_bytes!("../assets/large-room.wav")),
    ("medium-hall", include_bytes!("../assets/medium-hall.wav")),
    ("large-hall", include_bytes!("../assets/large-hall.wav")),
    ("plate", include_bytes!("../assets/plate.wav")),
];

/// One mpv instance plays one file at a time, so an *overlap* needs a second decoder and a second
/// audio output. Crossfading keeps two: the active deck is what the app hears, the idle one holds
/// the next track loaded and paused, and the fade swaps them.
///
/// The second deck is built on the first preload and never before, so nobody who leaves crossfade
/// off pays for it. With the setting off, `b` stays empty and every path below is the single-mpv
/// one it always was (the lookahead goes into mpv's own playlist, gaplessly).
struct Decks {
    af: Mutex<AudioFilters>,
    /// Last committed tempo as f64 bits; the event pump must not wait on effect updates.
    speed_bits: AtomicU64,
    a: Arc<Mpv>,
    b: OnceLock<Arc<Mpv>>,
    /// Which deck the app is listening to. Events from the other one are dropped.
    active: AtomicUsize,
    /// Crossfade length in milliseconds; 0 is off.
    crossfade_ms: AtomicU64,
    /// A manual change's fade length in ms while its track opens on the idle deck, 0 when nothing
    /// is armed. Written before the `loadfile`, whose `FileLoaded` can beat the call back.
    manual_fade_ms: AtomicU64,
    /// Where a manual change's track starts, for the Linux output switch in [`start_crossfade`].
    manual_fade_rewind: AtomicU64,
    /// A pause landed while that track was still opening: switch decks, don't fade into silence.
    manual_fade_paused: AtomicBool,
    /// The URL that arm is for. A `loadfile` replaced by a newer skip still reports
    /// `FileLoaded`, and its file is not the one to fade in.
    manual_fade_url: Mutex<Option<String>>,
    /// The volume slider's percent, so a fade can scale the user's own level instead of
    /// overwriting it.
    volume: AtomicI64,
    /// A track is loaded and paused on the idle deck, waiting to be faded in. Published by the
    /// idle deck's own `FileLoaded`, never by `preload`: `loadfile` returns long before mpv has
    /// the stream open, and a fade into a deck that is still opening plays silence over the
    /// track going out.
    preloaded: AtomicBool,
    /// Bumped whenever the preload is cancelled. A `loadfile` already in flight when that happens
    /// still reaches `FileLoaded` a moment later; comparing this against `preload_armed` is how
    /// that late event knows it is loading a track nobody wants any more, which used to hand the
    /// next crossfade whatever the user had just skipped away from.
    preload_gen: AtomicU64,
    /// The generation the track currently loading on the idle deck was started under.
    preload_armed: AtomicU64,
    /// The volume-normalisation gain of the track about to be preloaded, so its filters are built
    /// once, before its fade, and not again while it is being heard.
    next_gain: Mutex<Option<Option<f64>>>,
    /// Written only under the `pending` lock, so an `enqueue` racing the end of a fade cannot
    /// read "still fading", stash its URL, and have the ramp thread take `pending` a moment
    /// earlier: that leaves the URL stranded, loaded by nobody, while the app has already
    /// recorded a lookahead. Read without the lock on the event thread, where it is a hint.
    fading: AtomicBool,
    /// Bumped to cancel a fade in progress. The ramp thread captures it when it starts and stops
    /// as soon as the value no longer matches, so a pause, a seek or a skip mid-fade doesn't keep
    /// writing volumes to decks that have moved on.
    fade_gen: AtomicU64,
    /// A preload that arrived mid-fade. The idle deck is the one still fading *out*, so loading
    /// over it would cut the fade short: the ramp thread picks this up when it is done.
    pending: Mutex<Option<String>>,
    /// repeat-one. mpv restarts the file instead of ending it, so such a track must never fade
    /// into the one behind it. Mirrored here because the trigger runs on the event thread, where
    /// asking mpv for a property can stall the pump.
    loop_file: AtomicBool,
    /// The URL `load` was told is a live broadcast (#424), so the event thread can tell which
    /// file is on air by its `path`. By path, not a flag: a gapless advance into the lookahead
    /// changes the file without a `load`, and the next track must not inherit "live".
    live_url: Mutex<Option<String>>,
    cache_dir: String,
    afir_normalization: OnceLock<&'static str>,
    /// Whether this libmpv accepts the `@viz` graph, probed once: no deck needs it probed again,
    /// and a refusal fails at once instead of starting another probe mpv on every switch-on.
    viz_ok: OnceLock<bool>,
    loud_ok: OnceLock<bool>,
    /// Effect chains that have passed [`validate_lavfi`], by shape (see [`probe_once`]).
    probed: Mutex<HashSet<String>>,
    tx: UnboundedSender<PlayerEvent>,
    /// Music videos waiting for (or attached to) the audio file they belong to. See `video.rs`.
    videos: Mutex<video::Videos>,
    /// Someone can see the picture, so the deck being heard decodes it.
    video_visible: AtomicBool,
    /// Set by the video renderer: deck b needs a render context of its own before it can show a
    /// picture, and only the GL thread can make one.
    on_new_deck: OnceLock<Box<dyn Fn() + Send + Sync>>,
    /// The native window mpv draws the picture into, 0 for none (the render API). See
    /// [`Player::set_video_window`].
    wid: AtomicI64,
}

#[cfg(test)]
std::thread_local! {
    /// Test seam: force a missing filter so [`Player::set_pitch`] exercises chain rollback.
    /// Thread-local so parallel playback tests keep their real filters. Absent from the app.
    static NO_RUBBERBAND: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Test seam: make mpv refuse the spectrum analyzer's graph.
    static NO_VIZ: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Count validation players independently of parallel playback tests.
    static FILTER_PROBES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
mod transition_tests;

#[cfg(test)]
mod tests;
