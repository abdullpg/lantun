//! App state: transport, player, db, and the queue/playback manager. context/11.

use std::collections::hash_map::DefaultHasher;
use std::collections::HashSet;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use std::sync::Arc;

use innertube::{
    AccountIdentity, AccountInfo, AudioQuality, BlockList, Clients, InnerTube, SongItem,
    MAIN_CLIENT,
};
use karaoke::cache::PinSlot;
use listen_protocol::{Playback, PlaybackKind, RemoteAction, Track};
use player::Player;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::Mutex;

use crate::db::{now_secs, Db, StoredAccount};
use crate::devicelink::{LinkCommand, LinkSession, Publish, RemoteView};
use crate::discord::DiscordHandle;
use crate::listentogether::{LtSession, SyncCommand};
use crate::media::MediaHandle;
use crate::orchestrator::{Orchestrator, PlaybackData, PlaybackPing, ResolveError};
use crate::watchtime::{Target, Watch};

mod account;
pub(crate) use account::*;
mod streams;
pub(crate) use streams::*;
mod start;
pub(crate) use start::*;
mod advance;
#[cfg(test)]
use advance::*;
mod karaoke_mode;
pub(crate) use karaoke_mode::*;
mod nowplaying;
pub(crate) use nowplaying::*;
mod history;
#[cfg(test)]
use history::*;
mod radio;
use radio::*;
mod persist;
use persist::*;
mod queue_state;
use queue_state::*;
mod link;
mod queue_edit;
mod together;
pub(crate) use link::*;

/// Synthetic browseId for the On Repeat playlist. Not a YouTube id: `get_playlist` intercepts it
/// and builds the page from local play counts, so it must never collide with a real browseId
/// (`VL…` / `MPRE…` / `RD…`).
pub const ON_REPEAT_ID: &str = "LIMUSIC_ON_REPEAT";
/// How far back On Repeat looks. A month is long enough to survive a quiet week and short enough
/// that the list still turns over with what you're actually playing.
pub const ON_REPEAT_WINDOW_SECS: i64 = 30 * 24 * 60 * 60;
/// How many songs it holds.
pub const ON_REPEAT_LIMIT: usize = 20;

/// A playlist kept on this machine (issue #251) is the browseId `LOCALPLAYLIST:<row id>`. Like On
/// Repeat, the playlist commands intercept it and answer from SQLite, and YouTube never sees one.
pub const LOCAL_PLAYLIST_PREFIX: &str = "LOCALPLAYLIST:";

pub fn is_local_playlist(id: &str) -> bool {
    id.starts_with(LOCAL_PLAYLIST_PREFIX)
}

/// One play as it is being heard. See `AppState::hear`.
#[derive(Default)]
struct Listen {
    /// Its `listens` row, from the moment it counts as a play (the latch in `on_position`).
    row: Option<i64>,
    /// Seconds actually heard, and how many of them the row has.
    heard: f64,
    saved: f64,
    /// The previous position tick, which the next one is measured against.
    last_pos: Option<f64>,
}

/// How long other media must play before the music pauses, and how long it must stay quiet before
/// the music resumes. The gap absorbs the status blip when another player switches tracks: YouTube
/// waits 8 s before autoplaying the next video and reads "not playing" for all of it, so the resume
/// delay has to outlast that, plus up to a second each way for the watcher's polling.
const AUTO_PAUSE_DELAY: Duration = Duration::from_secs(1);
const AUTO_RESUME_DELAY: Duration = Duration::from_secs(10);

pub struct AppState {
    pub it: InnerTube,
    pub clients: Clients,
    pub player: Player,
    pub db: Arc<Db>,
    pub app: AppHandle,
    pub orchestrator: Arc<Orchestrator>,
    /// Listen Together session (context/19). Drives host broadcasts + guest gating.
    pub lt: Arc<LtSession>,
    // Serialize effect commands with the room's tempo reset, including requests already pending.
    playback_effects: Mutex<()>,
    /// Crossfade held off for this session: the lyric editor (while open) or /review (while its
    /// song plays) needs the song's last seconds, and a fade swaps to the next one before them
    /// (#694). Read by [`Self::apply_crossfade`], and by `hear` so editing time stays out of the
    /// stats. The setting itself is never written.
    crossfade_hold: AtomicBool,
    /// One [`Self::apply_crossfade`] at a time. Each reads its inputs (the hold, the room, the
    /// setting) inside its turn, so the last one to write is also the last one to read.
    crossfade_apply: Mutex<()>,
    /// Device link: the phone as a remote, and Continue here (`crate::devicelink`).
    pub link: Arc<LinkSession>,
    /// mpv's on-disk audio cache dir (context/14) — wiped by the settings "Clear caches" action.
    pub(crate) cache_dir: std::path::PathBuf,
    /// OS media integration (MPRIS/SMTC/NowPlaying). `None` if it failed to init. context/16.
    media: Option<MediaHandle>,
    /// Discord rich presence. Fed the same track/playback changes as `media`; gated on the
    /// `discord_rpc` setting inside its own thread.
    discord: Option<DiscordHandle>,
    /// Last.fm + ListenBrainz scrobbler. Same feed again; each half parks until its own
    /// credential is set (session key via the titlebar button, user token via Scrobbling settings).
    pub lastfm: crate::lastfm::LastfmHandle,
    queue: Mutex<QueueState>,
    /// Bumped on every explicit `play`/jump so superseded async resolves discard their result
    /// (cancellation without JoinHandle bookkeeping). context/06 §6.
    generation: AtomicU64,
    /// Bumped by the `rate` command. [`Self::refresh_from_next`] samples it before its round trip
    /// and throws the answer away if it moved: a like landing in that ~400 ms window is newer
    /// than what YouTube was asked, and applying the stale reply would flip the heart back.
    pub rate_epoch: AtomicU64,
    /// The comments panel's tokens and commands. Cleared by `get_comments` and on every auth
    /// change ([`Self::clear_comments`]). Never held across an `.await`.
    pub comments: std::sync::Mutex<innertube::CommentsSession>,
    /// A one-shot resume position `(videoId, secs)` set by `restore_queue` and consumed by the
    /// next `start_current` — applied only when that track is the one being started, so jumping to
    /// a different track first doesn't inherit the old position (context/11).
    pending_seek: std::sync::Mutex<Option<(String, f64)>>,
    /// Whether the watch-history ping has already fired for the current play (latched, so the
    /// frequent position events fire it exactly once; cleared wherever a fresh play starts).
    /// An atomic rather than a `QueueState` field because `on_position` runs on every raw mpv
    /// tick, well above the 4 Hz the UI emit is throttled to, and the flag is latched true for all
    /// but the first ~30 seconds of each track: taking the app's most contended lock to read it
    /// stalled the event pump behind `emit_queue`, `persist_queue`, `prime_lookahead` and the
    /// Listen Together broadcasts for nothing.
    history_pinged: AtomicBool,
    /// The play being heard right now, for the listening stats (#396). See [`Self::hear`].
    listen: std::sync::Mutex<Listen>,
    /// The current play's watch time (#764). See [`crate::watchtime`].
    watch: std::sync::Mutex<Watch>,
    /// Mirror of mpv's pause flag (set in `media_set_playing`). Position ticks must consult this
    /// instead of assuming "playing" — mpv fires `time-pos` on seeks while paused too.
    is_playing: AtomicBool,
    /// The `auto_pause_other_audio` setting, mirrored so the watcher callback needn't read the db.
    auto_pause_enabled: AtomicBool,
    /// The watcher's last report: is another app playing media right now.
    external_audio: AtomicBool,
    /// True only while we hold the music paused because of other media, so we resume our own
    /// pause and never one the user made.
    auto_paused: AtomicBool,
    /// Bumped on every state change and settings change; a delayed action runs only if it is
    /// still the latest.
    auto_pause_gen: AtomicU64,
    /// The UI shows another linked device's playback (`link_remote_refresh`): its track, position
    /// and queue reach the windows instead of ours, and the playback methods control it.
    remote_on: AtomicBool,
    /// Bumped when `remote_on` turns on, so only the latest position ticker runs.
    remote_gen: AtomicU64,
    /// What the windows were last sent of the other device (track id, queue), so a position
    /// report doesn't resend the queue.
    remote_sent: std::sync::Mutex<(String, String)>,
    /// A seek sent to the other device: its old position isn't ticked over the new one until then.
    remote_hold: std::sync::Mutex<Option<std::time::Instant>>,
    /// Latest mpv position (f64 bits) + wall-clock secs of the last DB write, for throttled
    /// resume-position persistence.
    latest_position: AtomicU64,
    last_pos_persist: AtomicU64,
    /// Wall-clock secs of the last position push to the OS media controls (throttled ~1s).
    last_media_push: AtomicU64,
    /// Last `(playing, position)` actually handed to the OS media controls, so the steady-state
    /// scrubber tick can be dropped. souvlaki emits a D-Bus `PropertiesChanged` broadcast on every
    /// `set_playback` even when nothing changed, waking every MPRIS client on the desktop; and
    /// MPRIS `Position` is read-on-demand, so the signal does not even carry the one value that
    /// moved. It cannot be dropped entirely: souvlaki answers a `Position` read from the progress
    /// of the last push, so the value still has to be refreshed periodically.
    last_media_state: std::sync::Mutex<Option<(bool, f64)>>,
    /// videoId → (the googlevideo URL the loopback proxy streams from, unix seconds it stops being
    /// treated as usable). Written by the `video_stream` command, read by `videoproxy::handle` and
    /// by `video_stream` itself: an entry that is still live answers a reopen with no network at
    /// all, where re-resolving costs up to two `/player` round trips the user waits through.
    /// ponytail: cleared wholesale at 8 entries rather than LRU-evicted. The player view only ever
    /// looks at one track at a time, so a real LRU would be book-keeping for nothing.
    video_urls: std::sync::Mutex<std::collections::HashMap<String, (String, i64)>>,
    /// Fingerprint of the item list the UI was last sent (see `queue_fingerprint`). When it is
    /// unchanged, `emit_queue` sends the small `queue-index` event instead of megabytes of JSON:
    /// a Tauri event inlines its payload into a JavaScript source string, so a 5,000-track queue
    /// costs ~26 ms of parse in the webview every time it crosses.
    last_queue_fingerprint: AtomicU64,
    /// Dirty key (`persist_fingerprint`) last written to `queue_json`. Same trick as
    /// `last_queue_fingerprint`, for the persistence side: an advance rewrites 40 bytes rather
    /// than the whole blob.
    last_persisted_fingerprint: AtomicU64,
    /// One authentication transition at a time: [`Self::sign_in`], [`Self::switch_account`],
    /// [`Self::sign_out`]. Each reads the cookie and identity, awaits YouTube, then writes both to
    /// the transport and the database, so two of them overlapping lets the loser land last and
    /// win: a failed heal restoring its stale snapshot over a fresh login, or a heal completing
    /// after the user signed out and putting them back in. Async because it is held across those
    /// awaits, which a std `Mutex` cannot be.
    auth: tokio::sync::Mutex<()>,
    /// Serializes concurrent source reloads and lookahead priming.
    reload_mutex: tokio::sync::Mutex<()>,
    /// One turn per video id being resolved ([`resolve_turn`]). Several things prime the next
    /// track at the same moment (a track start, the autoplay extension, a playlist fill, the
    /// shuffle top-up), and each used to send its own `/player` for it, two or three per skip.
    resolving: std::sync::Mutex<std::collections::HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
    /// The generation of the `start_current` still resolving or loading its track, 0 when none
    /// ([`LoadInFlight`]). While it equals `generation`, the queue points at a track mpv has not
    /// loaded yet and mpv's file is the one the queue left: its end, its failure and anything
    /// appended behind it are not the queue's.
    loading: AtomicU64,
}

/// Repeat mode for the queue. Serialized lowercase for the UI + `queue_json`.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RepeatMode {
    #[default]
    Off,
    All,
    One,
}

/// Which queue a background playlist walk ([`AppState::fill_playlist`]) is filling: the one that's
/// playing, or an "Add to queue" block (whose pages keep their order and carry the block's label).
enum Fill {
    Playing,
    Queued(Option<String>),
}

/// Canonical persisted account selection. `data_sync_id` drives request delegation; every display
/// field beside it belongs to that same identity. `account_json` and the legacy `data_sync_id`
/// setting are written only as atomic projections of this model.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
struct SelectedIdentity {
    #[serde(default)]
    data_sync_id: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    handle: Option<String>,
    #[serde(default)]
    email: Option<String>,
    #[serde(default)]
    thumbnail: Option<String>,
    #[serde(default)]
    channel_id: Option<String>,
    #[serde(default)]
    has_multiple_identities: bool,
    /// A brand channel's `pageId`, for the watch-history ping (#736). Absent on a channel picked
    /// before this existed, until it is picked again.
    #[serde(default)]
    page_id: Option<String>,
    /// The Google account behind the channel (`Db::upsert_account` finds its older rows by it).
    /// Absent on an account signed in before this existed, until its next keep-alive.
    #[serde(default)]
    google_id: Option<String>,
}

pub enum SignInOutcome {
    Complete,
    SelectionRequired,
}

#[derive(Default)]
struct QueueState {
    items: Vec<SongItem>,
    current: usize,
    /// Pre-shuffle order snapshot. `Some(..)` ⇔ shuffle is ON; restored on shuffle-off.
    shuffle_orig: Option<Vec<SongItem>>,
    /// Dynamic shuffle: shuffle, plus suggestions off the playlist's radio lined up between its
    /// tracks ([`interleave_suggestions`]). Only ever true while `shuffle_orig` is `Some`.
    dynamic: bool,
    /// Listen Together guest: the host's shuffle, for the button only (#603). A guest's own
    /// queue never shuffles.
    room_shuffle: bool,
    /// Listen Together guest: the repeat this user had before the room's replaced it, put back
    /// on leaving.
    own_repeat: Option<RepeatMode>,
    /// The queue (`epoch`) a suggestion fetch is out for, so a track start doesn't send a second.
    suggest_inflight: Option<u64>,
    /// The anchor whose radio page had nothing new for this queue (`epoch`, video id). Asking again
    /// from the same anchor returns the same page, so the next fetch waits for a new one.
    suggest_dry: Option<(u64, String)>,
    repeat: RepeatMode,
    /// Radio playlist id for autoplay continuation: `RDAMPL<plId>` when the queue came from a
    /// playlist/album, `None` otherwise (autoplay then seeds `RDAMVM<last video>`, so long
    /// sessions drift with what's actually playing, like YTM's).
    radio_seed: Option<String>,
    /// Human name of what seeded the queue (playlist/album title, "<song> Radio") — the queue
    /// panel's "Next from: …" header. Pure display metadata.
    source_name: Option<String>,
    /// The playlist this queue was started from, exactly as the page passed it. What the player's
    /// "Remove from this playlist" writes to, so the action only exists while a playlist is what
    /// is actually playing. `None` for radios, single songs and a mirrored guest queue.
    source_id: Option<String>,
    /// This queue is a radio: YouTube generated every upcoming track, so "Add to queue" goes ahead
    /// of them rather than behind a feed the user never asked to finish ([`enqueue_at`]).
    radio: bool,
    /// `play_song` is fetching this queue's radio right now (the generation it did it for). The
    /// autoplay early trigger fires from `start_current` while such a queue is still its single
    /// seed track, so without this hold both paths request the same `RDAMVM…` page at the same
    /// moment and the queue ends up holding it twice (issue #255).
    hydrating: Option<u64>,
    /// The queue index we've already appended to mpv for gapless lookahead (if any).
    lookahead_loaded: Option<usize>,
    karaoke_cur: Option<crate::karaoke::PrepareRequest>,
    karaoke_next: Option<crate::karaoke::PrepareRequest>,
    karaoke_next2: Option<crate::karaoke::PrepareRequest>,
    lookahead_is_karaoke: bool,
    lookahead_karaoke_model: Option<karaoke::models::ModelId>,
    current_is_karaoke: bool,
    current_karaoke_model: Option<karaoke::models::ModelId>,
    /// Which client served the currently-loaded track (for the WEB_REMIX-403 feedback). context/06.
    current_client: Option<String>,
    /// The client that served the primed lookahead track — promoted to `current_client` on a
    /// gapless advance so the failure feedback still knows the client.
    lookahead_client: Option<String>,
    /// Raw `loudnessDb` of the currently-loaded track, kept so toggling normalization can retune
    /// what is already playing instead of waiting for the next one (#298).
    current_loudness_db: Option<f64>,
    /// Raw `loudnessDb` for the primed lookahead. mpv's `af` is global, so the gain can't ride
    /// along with the appended entry: it's computed and applied when the gapless advance is
    /// observed. Outer `Option` is "a lookahead is primed", inner is "YouTube told us a loudness".
    lookahead_loudness_db: Option<Option<f64>>,
    /// Watch-history ping for the current track + the primed lookahead's (promoted on a gapless
    /// advance, mirroring current/lookahead_client). context/01 §registerPlayback.
    playback_ping: Option<PlaybackPing>,
    lookahead_playback_ping: Option<PlaybackPing>,
    /// Content Playback Nonce for the current play. context/01. (The "already pinged" latch that
    /// used to live beside it is `AppState::history_pinged`.)
    cpn: String,
    /// Latest mpv-reported track duration (secs), for the history-ping threshold.
    duration: f64,
    /// The current track is a broadcast on air (#424). Its deck carries the live file options, so
    /// nothing is primed behind it (seeks into it are the player's to refuse, see `Player::seek`).
    /// Only a `load` sets it; a gapless advance can't land on one.
    live: bool,
    /// Last videoId we re-resolved after a playback failure — guards the one-shot retry in
    /// `on_track_failed` against a retry loop when the retried stream dies too.
    retried: Option<String>,
    /// The track `on_starving` reloaded from a fresh URL, and how many times this play. Cleared
    /// with `retried`, so the budget is per play of a track.
    starved: Option<(String, u8)>,
    /// The queue this one replaced, for Previous at the head of a fresh queue.
    prev_context: Option<PrevContext>,
    /// Which queue this is. Bumped only when a different one replaces it (a playlist, a song, a
    /// restored context, a Listen Together rebuild), never by a skip within it, unlike
    /// `AppState::generation`, which moves on every load. `fill_playlist` checks this one: a skip
    /// during the walk used to stop it for good, leaving a shuffled 4,000-track playlist playing
    /// out of its first page or two (issue #316).
    epoch: u64,
    /// The ids a playlist `/next` has already paired in queue `.0`, so a playlist played in order
    /// asks once per window, not once per track (`refresh_playlist_twins`, #542).
    paired: (u64, HashSet<String>),
}

/// What was playing before a click replaced the whole queue, so Previous can go back to it.
///
/// Clicking a song outside the queue (a search result, a card) throws the queue away and starts a
/// one-track one, which left Previous with nothing behind it to reach: it restarted a track the
/// user had been listening to for two seconds. Keeping the outgoing queue means that press goes
/// where they expect, and the restored queue still has its own order, shuffle and radio behind it.
///
/// ponytail: one level deep. Two presses don't walk back two contexts; make it a bounded Vec if
/// anyone asks, the snapshot is already the whole of what a restore needs.
struct PrevContext {
    items: Vec<SongItem>,
    current: usize,
    shuffle_orig: Option<Vec<SongItem>>,
    dynamic: bool,
    radio_seed: Option<String>,
    source_name: Option<String>,
    source_id: Option<String>,
    radio: bool,
    /// Where mpv had got to, so the track resumes instead of starting over.
    position: f64,
}

/// The shuffle button's three states, in the order it cycles through them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shuffle {
    Off,
    On,
    /// Shuffle, plus suggestions off the playlist's radio between its tracks.
    Dynamic,
}

/// How long a resolved googlevideo URL is treated as usable. YouTube's links last about six hours;
/// four is the conservative margin, and the cost of guessing low is one extra resolve.
const VIDEO_URL_TTL_SECS: i64 = 4 * 60 * 60;

/// How many resolved URLs are kept. Small on purpose: the map exists so a reopen and a replay are
/// free, not to be a download cache.
const VIDEO_URL_CAP: usize = 8;

/// How far into a track Previous stops meaning "go back" and starts meaning "start this one over".
const PREV_REWIND_SECS: f64 = 3.0;

/// Fresh links `on_starving` asks for per play of a track: one in the usual client order, then one
/// past WEB_REMIX if that is what starved again. Each costs a `/player` call from the user's IP, so
/// a network too slow for every link stutters on instead of asking again.
const MAX_STARVE_RELOADS: u8 = 2;

type VideoUrls = std::collections::HashMap<String, (String, i64)>;

impl AppState {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        it: InnerTube,
        clients: Clients,
        player: Player,
        db: Arc<Db>,
        app: AppHandle,
        orchestrator: Arc<Orchestrator>,
        lt: Arc<LtSession>,
        link: Arc<LinkSession>,
        cache_dir: std::path::PathBuf,
        media: Option<MediaHandle>,
        discord: Option<DiscordHandle>,
        lastfm: crate::lastfm::LastfmHandle,
    ) -> Self {
        AppState {
            it,
            clients,
            player,
            db,
            app,
            orchestrator,
            lt,
            link,
            cache_dir,
            media,
            discord,
            lastfm,
            queue: Mutex::new(QueueState::default()),
            playback_effects: Mutex::new(()),
            crossfade_hold: AtomicBool::new(false),
            crossfade_apply: Mutex::new(()),
            auth: tokio::sync::Mutex::default(),
            reload_mutex: tokio::sync::Mutex::default(),
            resolving: Default::default(),
            loading: AtomicU64::new(0),
            history_pinged: AtomicBool::new(false),
            listen: std::sync::Mutex::default(),
            watch: std::sync::Mutex::new(Watch::new(String::new(), std::time::Instant::now())),
            is_playing: AtomicBool::new(false),
            auto_pause_enabled: AtomicBool::new(false),
            external_audio: AtomicBool::new(false),
            auto_paused: AtomicBool::new(false),
            auto_pause_gen: AtomicU64::new(0),
            remote_on: AtomicBool::new(false),
            remote_gen: AtomicU64::new(0),
            remote_sent: std::sync::Mutex::default(),
            remote_hold: std::sync::Mutex::default(),
            generation: AtomicU64::new(0),
            rate_epoch: AtomicU64::new(0),
            comments: std::sync::Mutex::new(innertube::CommentsSession::default()),
            pending_seek: std::sync::Mutex::new(None),
            video_urls: std::sync::Mutex::new(std::collections::HashMap::new()),
            latest_position: AtomicU64::new(0),
            last_pos_persist: AtomicU64::new(0),
            last_media_push: AtomicU64::new(0),
            last_media_state: std::sync::Mutex::new(None),
            last_queue_fingerprint: AtomicU64::new(0),
            last_persisted_fingerprint: AtomicU64::new(0),
        }
    }
}

/// Marks a `start_current` in [`AppState::loading`] from its first line until it loads or
/// gives up. `fetch_max`: generations only grow, so a superseded call can't take the slot back.
struct LoadInFlight<'a> {
    slot: &'a AtomicU64,
    gen: u64,
}

#[cfg(test)]
mod tests;
