//! Rating, saving, editing and collaborating on playlists.

use super::*;

/// Like, dislike, or clear a track's rating. One command for all three: YouTube's states are
/// mutually exclusive, so a dislike un-likes in the same call and the UI never has to send two.
#[tauri::command]
pub async fn rate(state: St<'_>, video_id: String, rating: Rating) -> Result<(), String> {
    write_rating(&state, &video_id, rating).await
}

/// The rating write and what moves with it here: the Liked Music index and the queue's copies,
/// which the toggle-playlist hotkey reads to decide between like and unlike.
pub(crate) async fn write_rating(
    state: &Arc<AppState>,
    video_id: &str,
    rating: Rating,
) -> Result<(), String> {
    let client = require_login(state)?;
    // Before the write, not after: a `refresh_from_next` round trip already in flight was asked
    // before this rating existed, so its answer is stale from here on either way (issue #93).
    state.rate_epoch.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    state.it.rate(client, video_id, rating).await.map_err(|e| e.to_string())?;
    if rating == Rating::Like {
        state.db.add_playlist_track(LIKED_MUSIC_ID, video_id);
    } else {
        state.db.remove_playlist_track(LIKED_MUSIC_ID, video_id);
    }
    state.set_queue_rating(video_id, rating).await;
    Ok(())
}

/// Add a song to the library (Library ▸ Songs), or take it out. `token` comes from the row's own
/// menu (`SongItem.library`), which is the only handle YouTube gives on this: it is a feedback
/// action, not a rating, so it leaves Liked Music alone.
#[tauri::command]
pub async fn set_song_saved(state: St<'_>, token: String) -> Result<(), String> {
    let client = require_login(&state)?;
    state.it.feedback(client, &token).await.map_err(|e| e.to_string())
}

/// Save an album to the library, or remove it. `playlist_id` is the album's `OLAK5uy_…`
/// (`AlbumPage.playlistId`).
#[tauri::command]
pub async fn set_album_saved(
    state: St<'_>,
    playlist_id: String,
    saved: bool,
) -> Result<(), String> {
    let client = require_login(&state)?;
    state.it.like_playlist(client, &playlist_id, saved).await.map_err(|e| e.to_string())
}

/// Login, plus the guard every playlist edit needs. Two ids never reach `edit_playlist`: On Repeat
/// has no YouTube playlist behind it, and Liked Music is an auto-playlist YouTube edits through the
/// rating endpoint instead. Both answer 400 there.
pub(crate) fn editable_playlist<'a>(
    state: &'a Arc<AppState>,
    playlist_id: &str,
) -> Result<&'a innertube::YouTubeClient, String> {
    if playlist_id == ON_REPEAT_ID {
        return Err("On Repeat builds itself from what you play.".into());
    }
    if playlist_id == LIKED_MUSIC_ID {
        return Err("Liked Music follows your likes; like the song instead.".into());
    }
    // The commands that edit one dispatch before they get here. This is the net for any that
    // doesn't, so a playlist on this machine can never reach YouTube as an id it has never seen.
    if is_local_playlist(playlist_id) {
        return Err("This playlist is on this device, so that isn't available for it.".into());
    }
    require_login(state)
}

/// Liked Music. It is indexed like the rest, because a search row is the one place YouTube tells
/// us nothing: `search` responses carry no `likeStatus` at all (live-checked 2026-08-28), so
/// membership of this list is the only way a result can draw its heart filled. Not shown in the
/// "saved in" chip, though: the thumbs-up already says it (the UI filters it out there).
pub(crate) const LIKED_MUSIC_ID: &str = "VLLM";
/// When the index was last crawled, as unix seconds. `_v2`: the key changed when Liked Music joined
/// the index, so an install with a fresh stamp re-crawled once instead of showing hearts empty for
/// another six hours.
pub(crate) const PLAYLIST_INDEX_STAMP: &str = "playlist_index_synced_at_v2";
/// The library playlists the last crawl found this account can't edit (saved from someone else),
/// as a JSON array of ids. The add-to-playlist picker leaves them out (#651).
pub(crate) const PLAYLIST_INDEX_READONLY: &str = "playlist_index_readonly";
/// What `add_to_playlist` rejects with when YouTube refuses the add because the playlist belongs
/// to someone else. A code, not a sentence: the UI words it in the user's language.
pub(super) const NOT_EDITABLE: &str = "not_editable";
/// What the collaboration commands reject with, codes like [`NOT_EDITABLE`]: YouTube wouldn't
/// open the playlist; it wouldn't and the playlist is left unlisted (the trip back to private
/// failed too); the invite link no longer works.
pub(super) const COLLAB_REFUSED: &str = "collab_refused";
pub(super) const COLLAB_LEFT_UNLISTED: &str = "collab_left_unlisted";
pub(super) const INVITE_INVALID: &str = "invite_invalid";
/// How long the membership index is trusted before a re-crawl. Adds and removes made in this app
/// patch it as they happen, so this window only ever covers edits made somewhere else.
pub(super) const PLAYLIST_INDEX_TTL_SECS: i64 = 6 * 3600;
/// Continuation pages per playlist. YouTube hands back 100 tracks a page, so this covers 5000 of
/// them. ponytail: a hard stop, not paging state. A playlist past it marks its first 5000 tracks
/// and no more, which beats one pathological list turning a sync into hundreds of requests.
pub(crate) const PLAYLIST_INDEX_MAX_PAGES: usize = 50;

/// videoId → the ids of your playlists holding it, straight from SQLite with no network at all,
/// so a track list can draw the "saved" mark on its first paint. Empty until the first sync.
#[tauri::command]
pub fn playlist_index(state: St<'_>) -> std::collections::HashMap<String, Vec<String>> {
    state.db.playlist_memberships()
}

/// Rebuild that index by walking the playlists you own, then answer with it.
///
/// Nothing else knows playlist membership: the library browse gives cards, a playlist browse gives
/// one list's tracks, and InnerTube's per-video add-to-playlist dialog would be a request per row.
/// So the crawl is the price, and it is paid at most once every `PLAYLIST_INDEX_TTL_SECS`, on a
/// launch or a sign-in. Playlists you merely saved are skipped: they are someone else's, so "you
/// saved this song to it" would be a lie, and their long mixes would double the walk.
#[tauri::command]
pub async fn sync_playlist_index(
    state: St<'_>,
) -> Result<std::collections::HashMap<String, Vec<String>>, String> {
    if !state.it.is_logged_in() {
        // What is left is the playlists on this machine, which no account owns.
        state.db.clear_playlist_index();
        return Ok(state.db.playlist_memberships());
    }
    let fresh_until = state
        .db
        .get_setting(PLAYLIST_INDEX_STAMP)
        // A stamp from before the read-only list existed doesn't cover it: crawl once more.
        .filter(|_| state.db.get_setting(PLAYLIST_INDEX_READONLY).is_some())
        .and_then(|at| at.parse::<i64>().ok())
        .map(|at| at + PLAYLIST_INDEX_TTL_SECS);
    if fresh_until.is_some_and(|until| now_secs() < until) {
        return Ok(state.db.playlist_memberships());
    }
    let client = metadata_client(&state)?;
    let library = state.it.library_playlists(client).await.map_err(|e| e.to_string())?;
    // A degraded response that parses as an empty library would otherwise wipe every mark and
    // then call the wipe fresh for six hours. Nothing to index is nothing to trust: keep what is
    // stored and try again on the next launch.
    if library.is_empty() {
        return Ok(state.db.playlist_memberships());
    }
    let mut indexed: Vec<String> = Vec::new();
    let mut readonly: Vec<String> = Vec::new();
    for item in library {
        if item.id == ON_REPEAT_ID {
            continue;
        }
        // One playlist failing (a deleted id, a hiccup) must not abandon the rest of the crawl,
        // and must not drop what is already indexed for it either: leaving it out of `indexed`
        // would have `retain_playlists` forget the tracks we do know about.
        let Ok(page) = state.it.playlist(client, &item.id, None).await else {
            indexed.push(item.id);
            continue;
        };
        // A collaborative playlist you were invited to reads `owned: false` (YouTube drops the
        // editable header on it) but is one you add to and remove from, so the membership index
        // has to cover it too. One you only saved is collaborative as well, but not yours to add
        // to (#546): `contributor` tells them apart. Liked Music is exempt: YouTube sends it
        // without the editable header, so it reads `owned: false` even though it is yours.
        if item.id != LIKED_MUSIC_ID && !page.owned && !page.contributor {
            readonly.push(item.id);
            continue;
        }
        let mut video_ids: Vec<String> = page.items.into_iter().map(|song| song.video_id).collect();
        let mut token = page.continuation;
        for _ in 0..PLAYLIST_INDEX_MAX_PAGES {
            let Some(next) = token.take() else { break };
            let Ok(more) = state.it.playlist_continuation(client, &next).await else { break };
            video_ids.extend(more.items.into_iter().map(|song| song.video_id));
            token = more.continuation;
        }
        state.db.set_playlist_tracks(&item.id, &video_ids);
        indexed.push(item.id);
    }
    state.db.retain_playlists(&indexed);
    state.db.set_setting(
        PLAYLIST_INDEX_READONLY,
        &serde_json::to_string(&readonly).unwrap_or_default(),
    );
    state.db.set_setting(PLAYLIST_INDEX_STAMP, &now_secs().to_string());
    Ok(state.db.playlist_memberships())
}

/// The library playlists the last index crawl found this account can't edit. Empty until the first
/// crawl, and for a playlist saved since: that one is refused at the add instead.
#[tauri::command]
pub fn readonly_playlists(state: St<'_>) -> Vec<String> {
    state
        .db
        .get_setting(PLAYLIST_INDEX_READONLY)
        .and_then(|ids| serde_json::from_str(&ids).ok())
        .unwrap_or_default()
}

/// `false` means the playlist already had the track and YouTube added nothing — not an error, but
/// the UI must not draw an optimistic row for it (there is no real row to remove later).
/// With `allow_duplicates` set to `true`, `true` is returned for a duplicate that was added on purpose.
#[tauri::command]
pub async fn add_to_playlist(
    state: St<'_>,
    playlist_id: String,
    video_id: String,
    allow_duplicates: Option<bool>,
) -> Result<bool, String> {
    let client = editable_playlist(&state, &playlist_id)?;
    let added = state
        .it
        .playlist_add(client, &playlist_id, &video_id, allow_duplicates.unwrap_or(false))
        .await
        .map_err(|e| match e {
            innertube::Error::PlaylistNotEditable => NOT_EDITABLE.to_owned(),
            e => e.to_string(),
        })?;
    // Also on `false`: YouTube refusing a duplicate means the playlist holds the track, which is
    // exactly what the index should say. A stale index is how it got asked in the first place.
    state.db.add_playlist_track(&playlist_id, &video_id);
    Ok(added)
}

#[tauri::command]
pub async fn remove_from_playlist(
    state: St<'_>,
    playlist_id: String,
    video_id: String,
    set_video_id: String,
) -> Result<(), String> {
    if is_local_playlist(&playlist_id) {
        let row = set_video_id.parse().map_err(|_| GONE.to_string())?;
        return remove_local_rows(&state, &playlist_id, &[row]);
    }
    let client = editable_playlist(&state, &playlist_id)?;
    state
        .it
        .playlist_remove(client, &playlist_id, &video_id, &set_video_id)
        .await
        .map_err(|e| e.to_string())?;
    state.db.remove_playlist_track(&playlist_id, &video_id);
    Ok(())
}

/// Remove several tracks from one playlist in a single request (the bulk bar's Remove).
///
/// All or nothing: YouTube applies the whole action list or rejects it, so the UI can revert its
/// optimistic removal on an error without working out which rows made it.
#[tauri::command]
pub async fn remove_many_from_playlist(
    state: St<'_>,
    playlist_id: String,
    tracks: Vec<(String, String)>,
) -> Result<(), String> {
    if is_local_playlist(&playlist_id) {
        let rows = tracks
            .iter()
            .map(|(_, row)| row.parse().map_err(|_| GONE.to_string()))
            .collect::<Result<Vec<i64>, _>>()?;
        return remove_local_rows(&state, &playlist_id, &rows);
    }
    let client = editable_playlist(&state, &playlist_id)?;
    state
        .it
        .playlist_remove_many(client, &playlist_id, &tracks)
        .await
        .map_err(|e| e.to_string())?;
    for (video_id, _) in &tracks {
        state.db.remove_playlist_track(&playlist_id, video_id);
    }
    Ok(())
}

/// Move a track within a playlist. `before_set_video_id` None = move to the end;
/// local playlists use row ids, while YouTube ones use `setVideoId`.
#[tauri::command]
pub async fn move_in_playlist(
    state: St<'_>,
    playlist_id: String,
    set_video_id: String,
    before_set_video_id: Option<String>,
) -> Result<(), String> {
    if is_local_playlist(&playlist_id) {
        let row = set_video_id.parse().map_err(|_| GONE.to_string())?;
        let before = match before_set_video_id {
            Some(b) => Some(b.parse().map_err(|_| GONE.to_string())?),
            None => None,
        };
        let key = local_key(&playlist_id)?;
        return state
            .db
            .move_local_playlist_track(key, row, before, crate::db::now_secs())
            .map_err(db_err);
    }
    let client = editable_playlist(&state, &playlist_id)?;
    state
        .it
        .playlist_move(client, &playlist_id, &set_video_id, before_set_video_id.as_deref())
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// `local`: keep it on this machine instead of the account (issue #251), which is the only kind
/// there is while signed out. Answers the new playlist's id, a `LOCALPLAYLIST:` browseId for that.
#[tauri::command]
pub async fn create_playlist(
    state: St<'_>,
    title: String,
    local: Option<bool>,
) -> Result<String, String> {
    if local.unwrap_or(false) {
        let title = title.trim();
        if title.is_empty() {
            return Err("Give the playlist a name.".into());
        }
        let id = state.db.create_local_playlist(title, crate::db::now_secs()).map_err(db_err)?;
        return Ok(format!("{LOCAL_PLAYLIST_PREFIX}{id}"));
    }
    let client = require_login(&state)?;
    state.it.create_playlist(client, &title).await.map_err(|e| e.to_string())
}

/// Open a playlist you own to collaborators, or close it again. Opening answers a fresh invite
/// link; closing answers `None`.
///
/// `make_unlisted`: the playlist is private, which takes no collaborators, so it goes unlisted
/// first, and back to private if collaboration still doesn't open.
#[tauri::command]
pub async fn set_playlist_collaboration(
    state: St<'_>,
    playlist_id: String,
    enabled: bool,
    make_unlisted: Option<bool>,
) -> Result<Option<String>, String> {
    let client = editable_playlist(&state, &playlist_id)?;
    if !enabled {
        state
            .it
            .playlist_disable_collaboration(client, &playlist_id)
            .await
            .map_err(|e| e.to_string())?;
        state.db.delete_setting(&collab_key(&playlist_id));
        return Ok(None);
    }
    let unlisted = make_unlisted.unwrap_or(false);
    if unlisted {
        state
            .it
            .playlist_edit_details(client, &playlist_id, None, None, Some("UNLISTED"))
            .await
            .map_err(|e| e.to_string())?;
    }
    match state.it.playlist_enable_collaboration(client, &playlist_id, unlisted).await {
        Ok(link) => {
            state.db.set_setting(&collab_key(&playlist_id), "1");
            Ok(Some(link))
        }
        Err(e) => {
            if unlisted {
                let private = Some("PRIVATE");
                if let Err(err) =
                    state.it.playlist_edit_details(client, &playlist_id, None, None, private).await
                {
                    tracing::warn!(error = %err, "playlist left unlisted after collaboration failed");
                    return Err(COLLAB_LEFT_UNLISTED.to_owned());
                }
            }
            Err(match e {
                innertube::Error::CollaborationRefused => COLLAB_REFUSED.to_owned(),
                e => e.to_string(),
            })
        }
    }
}

/// Another invite link for a playlist already open to collaborators. Never closes it, so a reply
/// without a link leaves everyone who joined where they are.
#[tauri::command]
pub async fn playlist_invite_link(state: St<'_>, playlist_id: String) -> Result<String, String> {
    let client = editable_playlist(&state, &playlist_id)?;
    state.it.playlist_invite_link(client, &playlist_id).await.map_err(|e| match e {
        innertube::Error::CollaborationRefused => COLLAB_REFUSED.to_owned(),
        e => e.to_string(),
    })
}

/// Join a collaborative playlist with the `jct` token from its invite link. `false`: YouTube
/// refused it in the way it refuses a collaborator already in (see
/// `InnerTube::playlist_join_collaboration`), which the UI checks against the library.
#[tauri::command]
pub async fn join_playlist_collaboration(
    state: St<'_>,
    playlist_id: String,
    token: String,
) -> Result<bool, String> {
    let client = editable_playlist(&state, &playlist_id)?;
    let joined = match state.it.playlist_join_collaboration(client, &playlist_id, &token).await {
        Ok(joined) => joined,
        Err(innertube::Error::InviteInvalid) => return Err(INVITE_INVALID.to_owned()),
        Err(e) => return Err(e.to_string()),
    };
    if !joined {
        return Ok(false);
    }
    // Saved before as someone else's, the last crawl filed it as one the picker leaves out (#651).
    // It takes songs from this account now, so take it off that list rather than wait on a crawl.
    let bare = playlist_id.strip_prefix("VL").unwrap_or(&playlist_id);
    let readonly: Option<Vec<String>> = state
        .db
        .get_setting(PLAYLIST_INDEX_READONLY)
        .and_then(|raw| serde_json::from_str(&raw).ok());
    if let Some(mut readonly) = readonly {
        let before = readonly.len();
        readonly.retain(|id| id.strip_prefix("VL").unwrap_or(id) != bare);
        if readonly.len() != before {
            state.db.set_setting(
                PLAYLIST_INDEX_READONLY,
                &serde_json::to_string(&readonly).unwrap_or_default(),
            );
        }
    }
    Ok(true)
}

/// Edit a playlist you own, from the "Edit playlist" dialog: name, description, visibility.
///
/// Each field is `None` when the user left it alone, and only what changed is sent: an edit of
/// the name must not blank a description we failed to read back off the page. `privacy` is
/// YouTube's own word: `PUBLIC`, `UNLISTED` or `PRIVATE`.
#[tauri::command]
pub async fn edit_playlist_details(
    state: St<'_>,
    playlist_id: String,
    name: Option<String>,
    description: Option<String>,
    privacy: Option<String>,
) -> Result<(), String> {
    // Nobody else can see a playlist on this machine, so there is no visibility to set.
    if is_local_playlist(&playlist_id) {
        let name = name.as_deref().map(str::trim);
        if name == Some("") {
            return Err("Give the playlist a name.".into());
        }
        let key = local_key(&playlist_id)?;
        return state
            .db
            .edit_local_playlist(key, name, description.as_deref(), crate::db::now_secs())
            .map_err(db_err);
    }
    if privacy.as_deref().is_some_and(|p| !matches!(p, "PUBLIC" | "UNLISTED" | "PRIVATE")) {
        return Err(format!("Unknown playlist privacy {privacy:?}."));
    }
    let client = editable_playlist(&state, &playlist_id)?;
    state
        .it
        .playlist_edit_details(
            client,
            &playlist_id,
            name.as_deref(),
            description.as_deref(),
            privacy.as_deref(),
        )
        .await
        .map_err(|e| e.to_string())?;
    // A private playlist takes no collaborators.
    if privacy.as_deref() == Some("PRIVATE") {
        state.db.delete_setting(&collab_key(&playlist_id));
    }
    Ok(())
}

/// Set while a playlist was opened to collaborators from here. See `get_playlist`.
pub(super) fn collab_key(playlist_id: &str) -> String {
    format!("playlist_collab:{}", playlist_id.strip_prefix("VL").unwrap_or(playlist_id))
}

#[tauri::command]
pub async fn delete_playlist(state: St<'_>, playlist_id: String) -> Result<(), String> {
    if is_local_playlist(&playlist_id) {
        state.db.delete_local_playlist(local_key(&playlist_id)?).map_err(db_err)?;
        // Its artwork was a copy made for it, so it goes too.
        if let Some(cover) = state.db.get_setting(&cover_key(&playlist_id)) {
            let _ = std::fs::remove_file(cover);
            state.db.delete_setting(&cover_key(&playlist_id));
        }
        crate::import::forget_source(&state, &playlist_id);
        return Ok(());
    }
    let client = editable_playlist(&state, &playlist_id)?;
    state.it.delete_playlist(client, &playlist_id).await.map_err(|e| e.to_string())?;
    state.db.forget_playlist(&playlist_id);
    state.db.delete_setting(&collab_key(&playlist_id));
    crate::import::forget_source(&state, &playlist_id);
    Ok(())
}

// --- playlists on this machine (issue #251) --------------------------------------------------
// A `LOCALPLAYLIST:<n>` id reaches the same commands a YouTube playlist does (get, add, remove,
// edit, cover, delete), and each one answers it from SQLite before any of the YouTube path runs.
// That is what lets every playlist surface in the UI take both kinds without branching.

pub(crate) const GONE: &str = "This playlist is no longer on this device.";

/// What a track keeps once it is in a playlist: the song, none of the context it was added from
/// (`shed_queue_context`), and no snapshot of account state that would go stale behind it. The
/// rating is read live (the override map, the saved-in index), and Library ▸ Songs tokens are
/// minted per row for one account while these playlists belong to none.
pub(crate) fn playlist_row(s: SongItem) -> SongItem {
    SongItem { rating: None, library: None, ..shed_queue_context(s) }
}
