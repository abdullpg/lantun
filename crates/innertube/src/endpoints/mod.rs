//! High-level endpoint facade over the transport. context/03, 08.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use futures_util::future::join_all;
use serde::Serialize;

use crate::blocklist;
use crate::clients::YouTubeClient;
use crate::ctoken;
use crate::models::browse::{
    self, AlbumPage, ArtistPage, BrowseItem, HistoryGroup, HomePage, MoodSection,
    PlaylistContinuation, PlaylistPage, PlaylistSort, PlaylistSuggestions, SearchResults,
    SearchSuggestions,
};
use crate::models::comment_write::WriteCommand;
use crate::models::comments::{self, CommentReplies, CommentsPage};
use crate::models::context::Context;
use crate::models::lyrics::{self, PlainLyrics, TimedLyricLine};
use crate::models::metadata::{
    self, AccountIdentity, AccountInfo, NextResult, Rating, SearchResult, SongItem,
};
use crate::models::player::{
    ContentPlaybackContext, PlaybackContext, PlayerBody, PlayerResponse, ServiceIntegrityDimensions,
};
use crate::transport::{enum_like, Error, InnerTube};

mod search;
pub use search::*;
mod watch;
pub use watch::*;
mod commenting;
pub use commenting::*;
mod account;
mod browsing;
mod playlist_pages;
use playlist_pages::*;
mod playlist_edit;
#[cfg(test)]
use playlist_edit::*;
mod feedback;
use feedback::*;

/// The watch target of a `navigation/resolve_url` answer, when it is not the id asked about.
fn redirect_target(response: &serde_json::Value, video_id: &str) -> Option<String> {
    let id = response.pointer("/endpoint/watchEndpoint/videoId")?.as_str()?;
    (id != video_id).then(|| id.to_owned())
}

/// "Hide music videos" on a `/next` page. The seed always stays: "start radio from this video"
/// opens on that video, and the track already playing is never yanked out from under the user.
///
/// A page seeded on a video that the filter would leave with nothing but the seed is kept whole.
/// YouTube builds a music video's radio entirely out of videos, so filtering it reads as "no
/// radio" for something the user chose to play (#586). Unseeded pages and audio seeds filter as
/// usual.
fn drop_video_rows(items: &mut Vec<SongItem>, seed: Option<&str>) {
    let is_seed = |i: &SongItem| Some(i.video_id.as_str()) == seed;
    let from_video = items.iter().any(|i| is_seed(i) && i.is_video);
    if from_video && items.iter().all(|i| i.is_video) {
        return;
    }
    items.retain(|i| !i.is_video || is_seed(i));
}

/// Appends `page`, built for position `at`, to `out` if it carries on from it. `Ok(false)`: `out`
/// already reached the end, so there is nothing to join. `Err`: it does not line up, and `out` is
/// left as it was.
///
/// The rows `out` holds past `at` come again at the top of `page`, and are dropped there. Anything
/// else `page` repeats means YouTube answered some other position.
fn join_page(
    out: &mut PlaylistContinuation,
    at: u64,
    page: PlaylistContinuation,
) -> Result<bool, String> {
    let Some(next) = out.continuation.as_deref() else { return Ok(false) };
    let end = ctoken::position(next).ok_or("the page before it has no position")?;
    if end < at {
        return Err(format!("the page before it ends at {end}"));
    }
    if page.items.is_empty() {
        return Err("no rows".into());
    }
    // A page of n rows spans at least n positions, so its own token says where it really started.
    if let Some(after) = page.continuation.as_deref() {
        match ctoken::position(after) {
            Some(after) if after >= at + page.items.len() as u64 => {}
            other => return Err(format!("its own token says {other:?}")),
        }
    }
    let key = |s: &SongItem| s.set_video_id.clone().unwrap_or_else(|| s.video_id.clone());
    let overlap = out.items.len().min((end - at) as usize);
    let tail: HashSet<String> = out.items[out.items.len() - overlap..].iter().map(key).collect();
    let fresh = page.items.iter().position(|s| !tail.contains(&key(s))).unwrap_or(page.items.len());
    let seen: HashSet<String> = out.items.iter().map(key).collect();
    if page.items[fresh..].iter().any(|s| seen.contains(&key(s))) {
        return Err("it repeats rows from earlier".into());
    }
    out.items.extend(page.items.into_iter().skip(fresh));
    out.continuation = page.continuation;
    Ok(true)
}

#[cfg(test)]
mod tests;
