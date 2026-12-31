//! Tauri commands — the ONLY API the UI calls. context/11 UI contract. No YouTube shapes leak
//! past here; the UI never sees a stream URL.

use std::sync::Arc;

use innertube::{
    ActionError, AlbumPage, BrowseItem, Comment, CommentAction, CommentReplies, CommentThread,
    CommentWrite, CommentsPage, HomePage, MoodSection, PlaylistPage, PlaylistSort,
    PlaylistSuggestions, Provenance, Rating, SearchResults, SearchSuggestions, SongItem, VoteState,
};
use tauri::{Emitter, Manager, State};

use crate::blocked::BlockedArtist;
use crate::state::{
    is_local_playlist, AppState, LOCAL_PLAYLIST_PREFIX, ON_REPEAT_ID, ON_REPEAT_LIMIT,
    ON_REPEAT_WINDOW_SECS,
};

mod search;
pub(crate) use search::*;
mod transport;
pub(crate) use transport::*;
mod sound;
pub(crate) use sound::*;
mod video;
pub(crate) use video::*;
mod settings;
pub(crate) use settings::*;
mod storage;
pub(crate) use storage::*;
mod account;
pub(crate) use account::*;
mod app_windows;
pub(crate) use app_windows::*;
mod comments;
pub(crate) use comments::*;
mod catalog;
pub(crate) use catalog::*;
mod stats;
pub(crate) use stats::*;
mod playlists;
pub(crate) use playlists::*;
mod covers;
pub(crate) use covers::*;
mod local_files;
pub(crate) use local_files::*;
mod importing;
pub(crate) use importing::*;
mod linking;
pub(crate) use linking::*;
mod words;
pub(crate) use words::*;
mod lyrics_account;
pub(crate) use lyrics_account::*;
mod backups;
pub(crate) use backups::*;
mod scrobbling;
pub(crate) use scrobbling::*;
mod karaoke_cmds;
pub(crate) use karaoke_cmds::*;
mod theme;
pub(crate) use theme::*;
mod updates;
pub(crate) use updates::*;

type St<'a> = State<'a, Arc<AppState>>;

#[cfg(test)]
mod tests;
