//! The contract between Lantun and a plugin. A plugin's code is a WebAssembly module: the app hands
//! it one [`Event`] and what the plugin kept last time, and reads one [`Reply`] back. The module
//! itself has no files, no network and no clock; all it can do is answer, and only what its
//! `plugin.json` asks permission for is carried out. The web, a file or a link is something it asks
//! the app to do, which the app does under its own rules and writes down. It can never run a
//! program. How it looks is CSS and pictures shipped beside the module, never script.
//!
//! A plugin in Rust is a `cdylib` with a type that implements [`Plugin`]:
//!
//! ```ignore
//! use lantun_plugin_api::{export_plugin, Event, Plugin, Reply};
//! struct Hello;
//! impl Plugin for Hello {
//!     fn handle(event: Event, state: &str) -> Reply { Reply::default() }
//! }
//! export_plugin!(Hello);
//! ```
//!
//! Each event gets a fresh instance. What has to outlive it goes in [`Reply::state`].

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// The `api` a `plugin.json` names.
pub const API: u32 = 2;

/// What a `plugin.json` may ask for.
pub const PERMISSIONS: [&str; 11] = [
    "toast", "copy", "skip", "player", "audio", "lyrics", "style", "panel", "network", "files",
    "links",
];

/// The ones that reach outside the app. Agreeing to them takes a second, explicit yes.
pub const RISKY: [&str; 3] = ["network", "files", "links"];

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    /// The plugin was loaded: answer with palette commands and style variables.
    Load,
    /// One of those commands was chosen; `track` is what is playing, if anything.
    Run { command: String, track: Option<Track> },
    /// Another song started.
    TrackChanged { track: Track },
    /// The plugin's panel in Settings was opened: answer with `panel`.
    Panel { track: Option<Track> },
    /// A control in the panel was used. `value` is `"true"`/`"false"` for a toggle, the number for
    /// a slider, the chosen value for a choice, and empty for a button.
    Input { id: String, value: String, track: Option<Track> },
    /// Lyrics are about to be shown: answer with `notes`. Only sent with permission `lyrics`.
    Lyrics { track: Track, lines: Vec<String> },
    /// The app is looking for this song's lyrics: ask your sites with [`Action::Fetch`], then
    /// answer with `lyrics`. `duration` is in seconds. Only sent with permissions `lyrics` and
    /// `network`.
    FindLyrics { track: Track, duration: Option<f64> },
    /// The answer to [`Action::Fetch`]. `status` is 0 when nothing came back, and `body` then says
    /// why.
    Fetched { id: String, status: u16, body: String },
    /// The file the listener chose for [`Action::PickFile`]: its name, never its path.
    File { id: String, name: String, content: String },
}

impl Event {
    /// Whether the listener did this just now, which is what writing to the clipboard takes.
    pub fn by_hand(&self) -> bool {
        matches!(self, Event::Run { .. } | Event::Input { .. })
    }
}

/// What the app writes into the module: the event and the plugin's own saved text.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Request {
    pub event: Event,
    #[serde(default)]
    pub state: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Command {
    pub id: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    /// A short message on screen, shown under the plugin's name. Permission `toast`.
    Toast { message: String },
    /// Put text on the clipboard, only in answer to [`Event::by_hand`]. Permission `copy`.
    Copy { text: String },
    /// Go to the next song. Permission `skip`.
    Skip,
    /// Pause, or play again, only in answer to [`Event::by_hand`]. Permission `player`.
    TogglePause,
    /// Go back to the previous song, only in answer to [`Event::by_hand`]. Permission `player`.
    Previous,
    /// Set the app's sound effects, only in answer to [`Event::by_hand`]. The value is a rack as
    /// the app saves it: `{"modules":[{"on":true,"kind":"bass","params":{"gain":3}}]}`. The app
    /// clamps every number, keeps its safety limiter and keeps the listener's headphone
    /// correction. Permission `audio`.
    Audio { rack: serde_json::Value },
    /// Show the plugin's own panel in a window, only in answer to [`Event::by_hand`].
    /// Permission `panel`.
    OpenPanel,
    /// Ask a site named in `plugin.json`'s `hosts`, over HTTPS. `method` is `GET` (or empty) or
    /// `POST`. The answer comes back as [`Event::Fetched`]. Permission `network`.
    Fetch {
        id: String,
        url: String,
        #[serde(default)]
        method: String,
        #[serde(default)]
        body: Option<String>,
        #[serde(default)]
        content_type: Option<String>,
    },
    /// Let the listener choose a text file (512 KB at most), only in answer to
    /// [`Event::by_hand`]. It comes back as [`Event::File`]. Permission `files`.
    PickFile { id: String },
    /// Offer to save text; the listener says where. Only `.txt`, `.json`, `.csv`, `.md`, `.lrc`,
    /// `.srt`, `.m3u` and `.m3u8`, and only in answer to [`Event::by_hand`]. Permission `files`.
    SaveFile { name: String, content: String },
    /// Ask to open an `https` page in the browser. The listener is shown the whole address and
    /// says yes or no, every time. Only in answer to [`Event::by_hand`]. Permission `links`.
    OpenLink { url: String },
}

impl Action {
    /// The permission a plugin must declare for this to be carried out.
    pub fn permission(&self) -> &'static str {
        match self {
            Action::Toast { .. } => "toast",
            Action::Copy { .. } => "copy",
            Action::Skip => "skip",
            Action::TogglePause | Action::Previous => "player",
            Action::Audio { .. } => "audio",
            Action::OpenPanel => "panel",
            Action::Fetch { .. } => "network",
            Action::PickFile { .. } | Action::SaveFile { .. } => "files",
            Action::OpenLink { .. } => "links",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Choice {
    pub value: String,
    pub label: String,
}

/// One row of a plugin's panel. The app draws it with its own controls; text is only ever text.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Widget {
    Heading { text: String },
    Text { text: String },
    Button { id: String, label: String },
    Toggle { id: String, label: String, on: bool },
    Slider { id: String, label: String, min: f32, max: f32, step: f32, value: f32 },
    Choice { id: String, label: String, value: String, options: Vec<Choice> },
    Divider,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reply {
    pub commands: Vec<Command>,
    pub actions: Vec<Action>,
    /// The panel as it should look now. Permission `panel`.
    pub panel: Option<Vec<Widget>>,
    /// CSS variables to set on the app (`--primary`: `#e8a15b`). They replace the ones this plugin
    /// set before. Permission `style`.
    pub vars: Option<BTreeMap<String, String>>,
    /// A second line for each lyric line, in order; an empty one leaves that line as it is.
    /// Permission `lyrics`.
    pub notes: Option<Vec<String>>,
    /// The answer to [`Event::FindLyrics`], once found. Permission `lyrics`.
    pub lyrics: Option<FoundLyrics>,
    /// What to hand back with the next event. `None` keeps what is already kept.
    pub state: Option<String>,
}

/// Lyrics a plugin found. The app parses `text` itself.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FoundLyrics {
    /// `"ttml"`, `"lrc"` (word tags allowed), `"yrc"` (Netease) or `"plain"`.
    pub format: String,
    pub text: String,
    /// Shown under the lyrics as their source.
    pub source: String,
}

pub trait Plugin {
    fn handle(event: Event, state: &str) -> Reply;
}

/// The two functions the app calls. `lantun_alloc` gives it room to write the request into;
/// `lantun_handle` answers with where the reply lies, as `address << 32 | length`.
#[macro_export]
macro_rules! export_plugin {
    ($plugin:ty) => {
        #[cfg(target_arch = "wasm32")]
        #[no_mangle]
        pub extern "C" fn lantun_alloc(len: u32) -> u32 {
            ::std::vec![0u8; len as usize].leak().as_mut_ptr() as u32
        }

        /// # Safety
        /// `ptr` and `len` must be what `lantun_alloc` gave out, filled with one request.
        #[cfg(target_arch = "wasm32")]
        #[no_mangle]
        pub unsafe extern "C" fn lantun_handle(ptr: u32, len: u32) -> u64 {
            let request = ::std::slice::from_raw_parts(ptr as *const u8, len as usize);
            $crate::answer::<$plugin>(request)
        }
    };
}

#[doc(hidden)]
pub fn answer<P: Plugin>(request: &[u8]) -> u64 {
    // An event this build does not know (a newer app) is answered with nothing.
    let reply = serde_json::from_slice::<Request>(request)
        .map(|r| P::handle(r.event, &r.state))
        .unwrap_or_default();
    let out: &[u8] = serde_json::to_vec(&reply).unwrap_or_default().leak();
    ((out.as_ptr() as u64) << 32) | out.len() as u64
}
