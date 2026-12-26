//! Library, albums, artists, moods and charts pages.

use super::*;

#[tauri::command]
pub async fn get_library(state: St<'_>) -> Result<Vec<serde_json::Value>, String> {
    // Signed out there is no YouTube library to ask for (the browse would come back as a sign-in
    // shell), but On Repeat is built from this machine's play history and is still real.
    let remote = if state.it.is_logged_in() {
        let s = state.inner().clone();
        let fetched = crate::snapshot::serve(&state.db, "library", async move {
            s.it.library_playlists(metadata_client(&s)?).await.map_err(|e| e.to_string())
        })
        .await?;
        fetched.as_array().cloned().unwrap_or_default()
    } else {
        Vec::new()
    };
    let mut items: Vec<BrowseItem> = Vec::new();
    // On Repeat leads the library once there's anything in it. Hidden while empty rather than
    // shown as a dead tile on a fresh install.
    let songs = on_repeat_songs(&state);
    if !songs.is_empty() {
        items.insert(
            0,
            BrowseItem {
                kind: "playlist",
                id: ON_REPEAT_ID.into(),
                title: "On Repeat".into(),
                subtitle: Some(format!("{} songs", songs.len())),
                thumbnail: None, // the UI draws an icon cover for this one
                duration: None,
                album_id: None,
                artist_runs: Vec::new(),
                play_count: None,
                is_video: false,
                is_upload: false,
                explicit: false,
            },
        );
    }
    // The playlists on this machine next, signed in or not: they belong to no account.
    let at = usize::from(items.first().is_some_and(|i| i.id == ON_REPEAT_ID));
    let local: Vec<BrowseItem> =
        state.db.local_playlists().iter().map(|p| local_playlist_card(&state, p)).collect();
    items.splice(at..at, local);
    // While there is a network, keep every playlist saved in full for when there is none.
    crate::offline::sync(state.inner().clone());
    // Local entries lead, then the account's.
    let mut all = items.into_iter().map(to_value).collect::<Result<Vec<_>, _>>()?;
    all.extend(remote);
    // A card has nowhere to put two images, so a custom cover simply is the artwork here.
    for item in &mut all {
        if let Some(cover) = item["id"].as_str().and_then(|id| custom_cover(&state, id)) {
            item["thumbnail"] = cover.into();
        }
    }
    Ok(all)
}

/// Empty rather than an error when signed out: the Library page merges the user's local saves into
/// these grids, so "nothing of yours on YouTube" is an answer, not a failure.
#[tauri::command]
pub async fn get_library_albums(state: St<'_>) -> Result<serde_json::Value, String> {
    if !state.it.is_logged_in() {
        return Ok(serde_json::json!([]));
    }
    let s = state.inner().clone();
    crate::snapshot::serve(&state.db, "library_albums", async move {
        s.it.library_albums(metadata_client(&s)?).await.map_err(|e| e.to_string())
    })
    .await
}

/// The user's own uploaded albums (Library ▸ Uploads ▸ Albums).
#[tauri::command]
pub async fn get_upload_albums(state: St<'_>) -> Result<serde_json::Value, String> {
    if !state.it.is_logged_in() {
        return Ok(serde_json::json!([]));
    }
    let s = state.inner().clone();
    crate::snapshot::serve(&state.db, "upload_albums", async move {
        s.it.upload_albums(metadata_client(&s)?).await.map_err(|e| e.to_string())
    })
    .await
}

/// The account's YouTube Music play history, grouped by day. Empty when signed out, same as the
/// library grids: history lives on the account, and there is nothing to fail about not having one.
#[tauri::command]
pub async fn get_history(state: St<'_>) -> Result<serde_json::Value, String> {
    if !state.it.is_logged_in() {
        return Ok(serde_json::json!([]));
    }
    let s = state.inner().clone();
    crate::snapshot::serve(&state.db, "history", async move {
        s.it.history(metadata_client(&s)?).await.map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
pub async fn get_library_artists(state: St<'_>) -> Result<serde_json::Value, String> {
    if !state.it.is_logged_in() {
        return Ok(serde_json::json!([]));
    }
    let s = state.inner().clone();
    crate::snapshot::serve(&state.db, "library_artists", async move {
        s.it.library_artists(metadata_client(&s)?).await.map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
pub async fn get_library_subscriptions(state: St<'_>) -> Result<serde_json::Value, String> {
    if !state.it.is_logged_in() {
        return Ok(serde_json::json!([]));
    }
    let s = state.inner().clone();
    crate::snapshot::serve(&state.db, "library_subscriptions", async move {
        s.it.library_subscriptions(metadata_client(&s)?).await.map_err(|e| e.to_string())
    })
    .await
}

/// A playlist or album page. `id` is the browseId (`VL…` / `MPRE…`); Liked Songs is `VLLM`, and
/// `LIMUSIC_ON_REPEAT` is the local auto-playlist rather than anything YouTube knows about.
///
/// `sort` asks YouTube for the tracks in a given order; `None` gets whatever order the account
/// already has the list in, which is what a fresh visit wants (it matches YouTube Music).
#[tauri::command]
pub async fn get_playlist(
    state: St<'_>,
    id: String,
    sort: Option<PlaylistSort>,
    desc: Option<bool>,
) -> Result<serde_json::Value, String> {
    if id == ON_REPEAT_ID {
        let items = on_repeat_songs(&state);
        return to_value(PlaylistPage {
            title: Some("On Repeat".into()),
            subtitle: Some(format!("{} songs you've played most this month", items.len())),
            thumbnail: None,
            description: None,
            privacy: None,
            cover: None,
            items,
            continuation: None,
            owned: false, // nothing to rename or delete; it rebuilds itself from what you play
            collaborative: false,
            contributor: false,
            sort_menu: None, // built from local history, so YouTube has no order to give
            suggestions: None,
        });
    }
    if is_local_playlist(&id) {
        return to_value(local_playlist_page(&state, &id)?);
    }
    let key =
        format!("playlist:{id}:{}:{desc:?}", serde_json::to_string(&sort).unwrap_or_default());
    let full = crate::offline::full_copy(&id);
    let state = state.inner().clone();
    crate::snapshot::serve_preferring(&state.db.clone(), Some(&full), &key, async move {
        let sort = sort.map(|s| (s, desc.unwrap_or(false)));
        let client = metadata_client(&state)?;
        let mut page = state.it.playlist(client, &id, sort).await.map_err(|e| e.to_string())?;
        // Alongside YouTube's own thumbnail, not over it: the dialog offers to drop the custom one.
        page.cover = custom_cover(&state, &id);
        // YouTube's header only calls a playlist collaborative once someone has joined it, so one
        // opened from here reads closed until then. Read only: a private playlist can't take collaborators, so the
        // mark doesn't count there, and only the commands that change it ever write it.
        if !page.collaborative && page.privacy.as_deref() != Some("PRIVATE") {
            page.collaborative = state.db.get_setting(&collab_key(&id)).is_some();
        }
        Ok::<_, String>(page)
    })
    .await
}

/// Store a sort order on a playlist, so YouTube Music and every other client show it the same way.
///
/// Only for a playlist whose `sortMenu.editable` said the options are writes. Everywhere else the
/// order is view-only and this would 400.
#[tauri::command]
pub async fn set_playlist_sort(
    state: St<'_>,
    playlist_id: String,
    sort: PlaylistSort,
) -> Result<(), String> {
    let client = editable_playlist(&state, &playlist_id)?;
    state.it.playlist_set_sort(client, &playlist_id, sort).await.map_err(|e| e.to_string())
}

/// A play record is the whole `SongItem` as it sat in the queue, so it carries that slot's queue
/// metadata: `queued`/`queued_by` when the track was "added to queue" (in a Listen Together session,
/// stamped with who added it), `autoplay` when radio appended it, `suggested` when dynamic shuffle
/// lined it up, `set_video_id` from whatever playlist it was played from. None of that describes the song, so On Repeat sheds it: otherwise
/// the row wears a session member's name forever, and playing On Repeat drops it into "Next in
/// queue" instead of the playlist. Strips on read so rows already stored this way are fixed too.
pub(super) fn shed_queue_context(s: SongItem) -> SongItem {
    SongItem {
        queued: false,
        queued_end: false,
        queued_from: None,
        queued_by: None,
        autoplay: false,
        suggested: false,
        set_video_id: None,
        added_by: None,
        added_by_avatars: Vec::new(),
        added_at: None,
        ..s
    }
}

/// `total` is the playlist's track count, passed by a walk that wants the whole list: it fetches
/// the pages after this one too, several at a time (`InnerTube::playlist_pages`, #536).
#[tauri::command]
pub async fn get_playlist_more(
    state: St<'_>,
    token: String,
    total: Option<usize>,
) -> Result<serde_json::Value, String> {
    let s = state.inner().clone();
    crate::snapshot::serve(&state.db, &format!("playlist_more:{total:?}:{token}"), async move {
        let client = metadata_client(&s)?;
        match total {
            Some(total) => s.it.playlist_pages(client, &token, total).await,
            None => s.it.playlist_continuation(client, &token).await,
        }
        .map_err(|e| e.to_string())
    })
    .await
}

/// A batch of suggestions for a playlist you own (#395). `token` is the page's `suggestions`, the
/// previous batch's `refresh`, or nothing (see `InnerTube::playlist_suggestions`).
#[tauri::command]
pub async fn get_playlist_suggestions(
    state: St<'_>,
    playlist_id: String,
    token: Option<String>,
) -> Result<PlaylistSuggestions, String> {
    let client = metadata_client(&state)?;
    state
        .it
        .playlist_suggestions(client, &playlist_id, token.as_deref())
        .await
        .map_err(|e| e.to_string())
}

/// An album page. `id` is the album browseId (`MPRE…`).
#[tauri::command]
pub async fn get_album(state: St<'_>, id: String) -> Result<serde_json::Value, String> {
    // A local album is built from SQLite, so it opens the same page while offline (local.rs).
    if let Some(key) = id.strip_prefix(crate::local::ALBUM_PREFIX) {
        return to_value(crate::local::album_page(&state.db, key));
    }
    // A local artist rides this route too: same page shape, and none of the artist route's
    // YouTube furniture applies to files on disk (see `local::artist_page`).
    if let Some(name) = id.strip_prefix(crate::local::ARTIST_PREFIX) {
        return to_value(crate::local::artist_page(&state.db, name));
    }
    let name = format!("album:{id}");
    let state = state.inner().clone();
    crate::snapshot::serve(&state.db.clone(), &name, async move {
        let client = metadata_client(&state)?;
        let mut page = state.it.album(client, &id).await.map_err(|e| e.to_string())?;
        // No header and no tracks: YouTube took the album down, which it does when it re-releases one
        // under a new id (#797). The old tracks still play and still link here.
        if page.title.is_none() && page.items.is_empty() {
            if let Some(moved) = relocate_album(&state, client, &id).await {
                page = moved;
            }
        }
        // `album()` hands back the album audio for rows YouTube linked to a music video. With music
        // videos on, those rows play the video, as on YouTube Music, with the song a switch away (#442),
        // unless `videos_first` is off: some videos carry intros and extra scenes the song doesn't (#464).
        let video = crate::state::wants_video(&state.db);
        for item in &mut page.items {
            crate::state::prefer_version(item, video);
        }
        Ok::<_, String>(page)
    })
    .await
}

/// Where a taken-down album went, as `settings` remembers it: old browseId → new.
pub(super) const ALBUM_MOVED_PREFIX: &str = "album_moved:";

/// The release that replaced album `id`, which YouTube took down (#797). Nothing about the album is
/// left on YouTube, so the songs heard off it name it: a search for its title and artist finds the
/// re-release. Their plays move onto its tracks, or the stats would count every song twice and the
/// album twice, the old half stuck on a page that opens empty. The answer is kept for a playlist
/// row that still links the old id once its plays are gone. `None` when nothing was heard off it
/// or no release matches: the empty page stays.
pub(super) async fn relocate_album(
    state: &AppState,
    client: &innertube::YouTubeClient,
    id: &str,
) -> Option<AlbumPage> {
    let heard: Vec<SongItem> =
        state.db.album_listens(id).iter().filter_map(|j| serde_json::from_str(j).ok()).collect();
    let key = format!("{ALBUM_MOVED_PREFIX}{id}");
    let to = match state.db.get_setting(&key) {
        Some(to) => to,
        None => {
            let first = heard.first()?;
            let q = format!("{} {}", first.album.as_deref()?, first.artists);
            let cards = state.it.search_cards(client, q.trim(), "albums").await.ok()?;
            replacement(id, &heard, &cards)?.id.clone()
        }
    };
    let mut page = state.it.album(client, &to).await.ok().filter(|p| !p.items.is_empty())?;
    tracing::info!(from = id, to = %to, "album taken down; opening its re-release");
    state.db.set_setting(&key, &to);
    state.db.move_listens(&pair_tracks(&heard, &page.items));
    page.moved_to = Some(to);
    Some(page)
}

/// The search card that is `heard`'s album re-released: the same title, credited to an artist those
/// songs credit, and explicit if they were, since a clean version has the same title and tracks.
pub(super) fn replacement<'a>(
    id: &str,
    heard: &[SongItem],
    cards: &'a [BrowseItem],
) -> Option<&'a BrowseItem> {
    use crate::import::norm;
    let title = norm(heard.first()?.album.as_deref()?);
    let ids: Vec<&str> = heard.iter().filter_map(|s| s.artist_id.as_deref()).collect();
    let names: Vec<String> = heard
        .iter()
        .filter_map(|s| s.artists.split([',', '&']).next().map(norm))
        .filter(|n| !n.is_empty())
        .collect();
    let by = |c: &BrowseItem| {
        let line = format!(" {} ", norm(c.subtitle.as_deref().unwrap_or_default()));
        c.artist_runs.iter().any(|r| r.id.as_deref().is_some_and(|i| ids.contains(&i)))
            || names.iter().any(|n| line.contains(&format!(" {n} ")))
    };
    let same: Vec<&BrowseItem> =
        cards.iter().filter(|c| c.id != id && norm(&c.title) == title && by(c)).collect();
    let explicit = heard.iter().any(|s| s.explicit);
    same.iter().find(|c| c.explicit == explicit).or(same.first()).copied()
}

/// The plays to move, as [`Db::move_listens`] takes them: each song heard off the old album onto the
/// new album's track of the same title, each track taken once. A music video is left alone (it isn't
/// part of a release, so it keeps its id), and so is a song the re-release dropped.
///
/// [`Db::move_listens`]: crate::db::Db::move_listens
pub(super) fn pair_tracks(
    heard: &[SongItem],
    tracks: &[SongItem],
) -> Vec<(String, String, String)> {
    use crate::import::norm;
    let mut free: Vec<&SongItem> = tracks.iter().collect();
    heard
        .iter()
        .filter(|s| !s.is_video)
        .filter_map(|s| {
            let t = free.remove(free.iter().position(|t| norm(&t.title) == norm(&s.title))?);
            if t.video_id == s.video_id {
                return None;
            }
            Some((s.video_id.clone(), t.video_id.clone(), serde_json::to_string(t).ok()?))
        })
        .collect()
}

/// An artist page. `id` is the channel browseId (`UC…`).
#[tauri::command]
pub async fn get_artist(state: St<'_>, id: String) -> Result<serde_json::Value, String> {
    let s = state.inner().clone();
    crate::snapshot::serve(&state.db, &format!("artist:{id}"), async move {
        s.it.artist(metadata_client(&s)?, &id).await.map_err(|e| e.to_string())
    })
    .await
}

/// The artist page's "Appears on" shelf (#456). `songs_id` is the page's `topSongsId`. Its own
/// call so the page paints without waiting on the second browse it costs.
#[tauri::command]
pub async fn get_artist_appears_on(
    state: St<'_>,
    id: String,
    songs_id: String,
) -> Result<Vec<BrowseItem>, String> {
    let client = metadata_client(&state)?;
    state.it.artist_appears_on(client, &id, &songs_id).await.map_err(|e| e.to_string())
}

/// Moods & Genres, the tiles the search page opens on.
#[tauri::command]
pub async fn get_moods(state: St<'_>) -> Result<Vec<MoodSection>, String> {
    let client = metadata_client(&state)?;
    state.it.moods(client).await.map_err(|e| e.to_string())
}

/// YouTube Music's charts, under the moods on the search page.
#[tauri::command]
pub async fn get_charts(state: St<'_>) -> Result<HomePage, String> {
    let client = metadata_client(&state)?;
    state.it.charts(client).await.map_err(|e| e.to_string())
}

/// A cover for each Moods & Genres tile, which YouTube draws as a coloured button with no art: the
/// first playlist in that tile's category. Six categories at a time. A tile whose category fails
/// or comes back empty is left out, and the page draws it without art. The page keeps what comes
/// back, so this runs once per tile, not once per visit.
#[tauri::command]
pub async fn get_mood_art(
    state: St<'_>,
    params: Vec<String>,
) -> Result<std::collections::HashMap<String, String>, String> {
    use futures_util::StreamExt;
    let client = metadata_client(&state)?;
    let it = &state.it;
    Ok(futures_util::stream::iter(params)
        .map(|p| async move {
            let items = it.browse_grid(client, MOODS_CATEGORY_ID, Some(&p)).await.ok()?;
            Some((p, items.into_iter().find_map(|i| i.thumbnail)?))
        })
        .buffer_unordered(6)
        .filter_map(|art| async move { art })
        .collect()
        .await)
}

/// The browseId every Moods & Genres tile opens with its own `params`.
pub(super) const MOODS_CATEGORY_ID: &str = "FEmusic_moods_and_genres_category";

/// A card grid reached from a carousel's "More" button (e.g. an artist's full albums list).
#[tauri::command]
pub async fn get_browse_grid(
    state: St<'_>,
    id: String,
    params: Option<String>,
) -> Result<Vec<BrowseItem>, String> {
    let client = metadata_client(&state)?;
    state.it.browse_grid(client, &id, params.as_deref()).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn subscribe(state: St<'_>, channel_id: String, subscribed: bool) -> Result<(), String> {
    let client = require_login(&state)?;
    state.it.subscribe(client, &channel_id, subscribed).await.map_err(|e| e.to_string())
}

// --- blocked artists (blocked.rs, plan 046) ----------------------------------------------------

/// The blocked-artist list, for the settings pane.
#[tauri::command]
pub async fn get_blocked_artists(state: St<'_>) -> Result<Vec<BlockedArtist>, String> {
    Ok(crate::blocked::list(&state.db))
}

/// Block an artist: persist, re-arm the fetch filter, and drop them out of the live queue. Returns
/// the new list. `id` is the channel browseId when the caller has one (a track row often does not).
#[tauri::command]
pub async fn block_artist(
    state: St<'_>,
    id: Option<String>,
    name: String,
) -> Result<Vec<BlockedArtist>, String> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err("an artist needs a name to be blocked".into());
    }
    let state = state.inner().clone();
    let list =
        crate::blocked::block(&state.db, BlockedArtist { id: id.filter(|i| !i.is_empty()), name });
    let predicate = crate::blocked::block_list(&state.db);
    state.it.set_blocked(predicate.clone());
    // The fetch filter only covers what is fetched from here on, so the queue already on screen
    // has to be cleaned out separately or the block reads as having done nothing.
    state.purge_blocked(&predicate).await;
    Ok(list)
}

#[tauri::command]
pub async fn unblock_artist(state: St<'_>, key: String) -> Result<Vec<BlockedArtist>, String> {
    let list = crate::blocked::unblock(&state.db, &key);
    state.it.set_blocked(crate::blocked::block_list(&state.db));
    Ok(list)
}
