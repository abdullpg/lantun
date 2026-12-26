//! Local playlists and music on this machine.

use super::*;

/// `LOCALPLAYLIST:<n>` → n. An id with the prefix and no number is still not YouTube's, so it is
/// an error rather than a fall-through to a browse YouTube would 400.
pub(crate) fn local_key(id: &str) -> Result<i64, String> {
    id.strip_prefix(LOCAL_PLAYLIST_PREFIX).and_then(|n| n.parse().ok()).ok_or_else(|| GONE.into())
}

pub(crate) fn db_err(e: rusqlite::Error) -> String {
    match e {
        rusqlite::Error::QueryReturnedNoRows => GONE.into(),
        e => e.to_string(),
    }
}

/// The library card. The subtitle is English on purpose: Rust never learns the UI language, so
/// `api.ts` rewords it on the way in, the same as On Repeat's.
pub(super) fn local_playlist_card(
    state: &Arc<AppState>,
    p: &crate::db::LocalPlaylist,
) -> BrowseItem {
    let id = format!("{LOCAL_PLAYLIST_PREFIX}{}", p.id);
    // A cover the user picked, else the first track's art, which is what YouTube shows for a
    // playlist too short for its four-track collage.
    let thumbnail = custom_cover(state, &id).or_else(|| {
        let first = p.first_song.as_deref()?;
        serde_json::from_str::<SongItem>(first).ok()?.thumbnail
    });
    BrowseItem {
        kind: "playlist",
        id,
        title: p.title.clone(),
        subtitle: Some(format!("{} songs", p.count)),
        thumbnail,
        duration: None,
        album_id: None,
        artist_runs: Vec::new(),
        play_count: None,
        is_video: false,
        is_upload: false,
        explicit: false,
    }
}

pub(super) fn local_playlist_page(state: &Arc<AppState>, id: &str) -> Result<PlaylistPage, String> {
    let key = local_key(id)?;
    let p = state.db.local_playlist(key).ok_or(GONE)?;
    // The row id rides as the `set_video_id`, the handle every removal path already sends back.
    // A row whose JSON no longer parses (a `SongItem` shape change) is skipped, not fatal.
    let items: Vec<SongItem> = state
        .db
        .local_playlist_tracks(key)
        .into_iter()
        .filter_map(|(row, json, added_at)| {
            let song: SongItem = serde_json::from_str(&json).ok()?;
            Some(SongItem { set_video_id: Some(row.to_string()), added_at: Some(added_at), ..song })
        })
        .collect();
    Ok(PlaylistPage {
        title: Some(p.title),
        subtitle: Some(format!("{} songs", items.len())), // the page words its own count
        thumbnail: items.first().and_then(|s| s.thumbnail.clone()),
        description: (!p.description.is_empty()).then_some(p.description),
        privacy: None,
        cover: custom_cover(state, id),
        items,
        continuation: None, // it is all here: nothing to page through
        owned: true,
        collaborative: false,
        contributor: false,
        sort_menu: None, // no server to keep an order, so every sort is done on the page
        suggestions: None, // YouTube suggests only for its own playlists
    })
}

pub(super) fn remove_local_rows(
    state: &Arc<AppState>,
    playlist_id: &str,
    rows: &[i64],
) -> Result<(), String> {
    let key = local_key(playlist_id)?;
    state.db.remove_local_playlist_tracks(key, rows, crate::db::now_secs()).map_err(db_err)
}

/// Just the playlists on this machine, as library cards. The UI re-reads these after every edit
/// (the count and the artwork follow the tracks), and falls back on them when the account's
/// library can't be fetched, since these need no network.
#[tauri::command]
pub async fn local_playlists(state: St<'_>) -> Result<Vec<BrowseItem>, String> {
    Ok(state.db.local_playlists().iter().map(|p| local_playlist_card(&state, p)).collect())
}

/// Add tracks to a playlist on this machine, answering per track whether it went in (`false`: it
/// was there already, refused the way YouTube refuses one). Whole `SongItem`s rather than the
/// videoIds `add_to_playlist` takes, because nothing will ever fill in a title or artwork later:
/// there is no YouTube playlist to re-read. Files on disk are welcome, unlike in a YouTube one.
#[tauri::command]
pub async fn add_to_local_playlist(
    state: St<'_>,
    playlist_id: String,
    items: Vec<SongItem>,
) -> Result<Vec<bool>, String> {
    let key = local_key(&playlist_id)?;
    let rows = items
        .into_iter()
        .map(|song| {
            let song = playlist_row(song);
            let json = serde_json::to_string(&song).map_err(|e| e.to_string())?;
            Ok((song.video_id, json))
        })
        .collect::<Result<Vec<_>, String>>()?;
    state.db.add_local_playlist_tracks(key, &rows, crate::db::now_secs()).map_err(db_err)
}

// --- local music (local.rs) ------------------------------------------------------------------

/// Rescan the watched folders and return the library. The scan is the deletion check too: its
/// `removed` list is every id that was on screen but is gone from disk, so the UI can drop those
/// tiles without waiting for anyone to click a dead one.
#[tauri::command]
pub async fn get_local_library(state: St<'_>) -> Result<crate::local::LocalLibrary, String> {
    scan_local(&state).await
}

#[tauri::command]
pub async fn add_local_folder(
    state: St<'_>,
    path: String,
) -> Result<crate::local::LocalLibrary, String> {
    crate::local::add_folder(&state.db, path);
    scan_local(&state).await
}

/// Stop watching a folder. Its tracks disappear from the library on the rescan that follows (they
/// come back untouched if the folder is added again — nothing on disk is modified).
#[tauri::command]
pub async fn remove_local_folder(
    state: St<'_>,
    path: String,
) -> Result<crate::local::LocalLibrary, String> {
    crate::local::remove_folder(&state.db, &path);
    scan_local(&state).await
}

/// Disk IO + tag parsing off the async runtime's worker threads.
pub(super) async fn scan_local(
    state: &Arc<AppState>,
) -> Result<crate::local::LocalLibrary, String> {
    let app = state.app.clone();
    let state = state.clone();
    let covers = crate::local::covers_dir(&state.app);
    let lib = tauri::async_runtime::spawn_blocking(move || crate::local::scan(&state.db, &covers))
        .await
        .map_err(|e| e.to_string())?;
    // Artwork reaches the page over the asset protocol, which starts out allowing nothing.
    crate::local::allow_covers(&app, &lib.songs);
    Ok(lib)
}
