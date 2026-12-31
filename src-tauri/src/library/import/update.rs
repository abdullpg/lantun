//! Remembering where a playlist came from and keeping it current.

use super::*;

pub(super) const SOURCE_PREFIX: &str = "spotify_source:";

pub(super) fn source_key(playlist_id: &str) -> String {
    format!("{SOURCE_PREFIX}{}", playlist_id.strip_prefix("VL").unwrap_or(playlist_id))
}

/// The browse id a `spotify_source:` key is for.
pub(super) fn source_playlist(key: &str) -> Option<String> {
    let rest = key.strip_prefix(SOURCE_PREFIX)?;
    Some(if is_local_playlist(rest) { rest.to_owned() } else { format!("VL{rest}") })
}

pub(super) fn save_source(state: &AppState, playlist_id: &str, src: &Source) {
    if let Ok(json) = serde_json::to_string(src) {
        state.db.set_setting(&source_key(playlist_id), &json);
    }
}

pub(super) fn source(state: &AppState, playlist_id: &str) -> Option<Source> {
    serde_json::from_str(&state.db.get_setting(&source_key(playlist_id))?).ok()
}

/// The playlist was deleted: nothing left to update.
pub fn forget_source(state: &AppState, playlist_id: &str) {
    state.db.delete_setting(&source_key(playlist_id));
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceInfo {
    url: String,
    auto: bool,
}

/// The Spotify link a playlist was imported from, for its "Update from Spotify" chip, and whether
/// it updates by itself.
pub fn source_info(state: &AppState, playlist_id: &str) -> Option<SourceInfo> {
    source(state, playlist_id).map(|s| SourceInfo { url: s.url, auto: s.auto })
}

/// Turn updating by itself on or off. Turned on from the playlist's page, the playlist is the
/// signed-in account's (the page only offers it on one you own), so that is the account noted.
pub fn set_auto(state: &AppState, playlist_id: &str, on: bool) -> Result<(), String> {
    let mut src = source(state, playlist_id).ok_or("gone")?;
    src.auto = on;
    if on && !is_local_playlist(playlist_id) {
        src.account = state.it.data_sync_id();
    }
    save_source(state, playlist_id, &src);
    Ok(())
}

/// A list's row keys the way [`Job::new`] files them: in order, each once.
pub(super) fn list_keys(list: &SourceList) -> Vec<String> {
    let mut seen = HashSet::new();
    list.tracks.iter().map(key).filter(|k| seen.insert(k.clone())).collect()
}

/// Read the playlist's link again. Only the embed's first 100 tracks is no basis for an update:
/// everything past them would read as gone from Spotify.
pub(super) async fn read_source(src: &Source) -> Result<SourceList, String> {
    let (kind, id) = spotify::parse_link(&src.url).ok_or("not_spotify")?;
    let list = spotify::read_link(kind, &id).await?;
    if list.truncated {
        return Err("spotify_changed".into());
    }
    Ok(list)
}

/// Take the import slot for an update of `playlist_id` from `list`. By hand it waits only for a
/// running import or one in review; in the background it never takes the slot from anything but
/// a finished update, so it can't replace the results of the user's own import either.
pub(super) fn begin_update(
    playlist_id: String,
    list: SourceList,
    auto: bool,
) -> Result<(u64, Snapshot), String> {
    let mut g = IMPORT.lock().unwrap();
    let free = match g.job.as_ref() {
        None => true,
        Some(j) if auto => j.update_of.is_some() && !j.running(),
        Some(j) => !j.running() && j.phase != Phase::Review,
    };
    if !free {
        return Err("busy".into());
    }
    g.gen += 1;
    let mut job = Job::new(g.gen, vec![list]);
    job.update_of = Some(playlist_id);
    job.auto = auto;
    let snapshot = job.snapshot();
    g.job = Some(job);
    Ok((g.gen, snapshot))
}

pub async fn update(state: &Arc<AppState>, playlist_id: String) -> Result<Snapshot, String> {
    if let Some(until) = cooldown(state).filter(|_| !is_local_playlist(&playlist_id)) {
        return Err(Halt::Cooldown(until).code());
    }
    if IMPORT.lock().unwrap().job.as_ref().is_some_and(Job::running) {
        return Err("busy".into());
    }
    let src = source(state, &playlist_id).ok_or("gone")?;
    let list = read_source(&src).await?;
    let (gen, snapshot) = begin_update(playlist_id, list, false)?;
    tauri::async_runtime::spawn(run_matching(Arc::clone(state), gen));
    Ok(snapshot)
}

/// A playlist on this machine as `(video id, row id)`, in its order. A row whose song no longer
/// parses keeps its place with no video, so it is never taken for one of Spotify's.
pub(super) fn local_rows(state: &AppState, key: i64) -> Vec<(String, String)> {
    state
        .db
        .local_playlist_tracks(key)
        .into_iter()
        .map(|(row, json, _)| {
            let video = serde_json::from_str::<SongItem>(&json).map(|s| s.video_id);
            (video.unwrap_or_default(), row.to_string())
        })
        .collect()
}

pub(super) fn local_id(playlist_id: &str) -> Option<i64> {
    playlist_id.strip_prefix(LOCAL_PLAYLIST_PREFIX)?.parse().ok()
}

/// What the playlist holds right now: each track's video id and its row handle (the
/// `set_video_id` a removal or a move needs; for a playlist on this machine, the row id).
pub(super) async fn current_rows(
    state: &AppState,
    gen: u64,
    playlist_id: &str,
) -> Result<Vec<(String, String)>, Halt> {
    if is_local_playlist(playlist_id) {
        let key = local_id(playlist_id).ok_or_else(|| Halt::Failed("gone".into()))?;
        return Ok(local_rows(state, key));
    }
    let client = metadata_client(state).map_err(Halt::Failed)?;
    // Reads, so paced like the searches, and the same budget.
    before_youtube(state, Some(gen), Ask::Search).await?;
    let page =
        state.it.playlist(client, playlist_id, None).await.map_err(|e| halt_for(state, e))?;
    let mut out: Vec<(String, String)> = Vec::new();
    let push = |out: &mut Vec<(String, String)>, items: Vec<SongItem>| {
        out.extend(items.into_iter().map(|s| (s.video_id, s.set_video_id.unwrap_or_default())))
    };
    push(&mut out, page.items);
    let mut token = page.continuation;
    while let Some(next) = token.take() {
        before_youtube(state, Some(gen), Ask::Search).await?;
        let more =
            state.it.playlist_continuation(client, &next).await.map_err(|e| halt_for(state, e))?;
        push(&mut out, more.items);
        token = more.continuation;
    }
    Ok(out)
}

/// Apply an update: append what is new on Spotify, take out what left it, then put the songs from
/// Spotify in Spotify's order (#525). Anything the user added here by hand stays where it is.
pub(super) async fn run_update(state: Arc<AppState>, gen: u64, playlist_id: String) {
    let Some(old) = source(&state, &playlist_id) else {
        return finish(&state, gen, Phase::Failed, Some("gone".into()));
    };
    let Some((name, new_keys, songs, missing)) = with_job(gen, |j| {
        let l = &j.lists[0];
        let (songs, missing) = songs_for(j, &l.keys);
        (l.name.clone(), l.keys.clone(), songs, missing)
    }) else {
        return;
    };
    // Same songs in the same order: nothing to ask YouTube.
    if new_keys == old.keys {
        return finish(&state, gen, Phase::Done, None);
    }
    let current = match current_rows(&state, gen, &playlist_id).await {
        Ok(rows) => rows,
        Err(h) => return halt(&state, gen, h),
    };
    let have: HashSet<&str> = current.iter().map(|(v, _)| v.as_str()).collect();
    let old_keys: HashSet<&str> = old.keys.iter().map(String::as_str).collect();
    let kept: HashSet<&str> = new_keys.iter().map(String::as_str).collect();

    // New on Spotify and not here already, in Spotify's order.
    // `None` is a cancelled job: stop here, or the new keys get saved with nothing added.
    let Some(add): Option<Vec<SongItem>> = with_job(gen, |j| {
        let mut seen = HashSet::new();
        new_keys
            .iter()
            .filter(|k| !old_keys.contains(k.as_str()))
            .filter_map(|k| j.index.get(k).map(|&i| &j.rows[i]))
            .filter(|r| matches!(r.tier, Tier::Matched | Tier::Check))
            .filter_map(|r| r.pick.clone())
            .filter(|p| !have.contains(p.video_id.as_str()) && seen.insert(p.video_id.clone()))
            .collect()
    }) else {
        return;
    };

    // Gone from Spotify: their videos, unless a track still there maps to the same one.
    let still: HashSet<&str> = songs.iter().map(|s| s.video_id.as_str()).collect();
    let gone_videos: HashSet<String> = old
        .keys
        .iter()
        .filter(|k| !kept.contains(k.as_str()))
        .filter_map(|k| state.db.get_import_match(k)?.video_id)
        .filter(|v| !still.contains(v.as_str()))
        .collect();
    let remove: Vec<(String, String)> =
        current.iter().filter(|(v, _)| gone_videos.contains(v)).cloned().collect();
    let order: Vec<String> = songs.iter().map(|s| s.video_id.clone()).collect();

    let applied = if is_local_playlist(&playlist_id) {
        local_id(&playlist_id)
            .ok_or_else(|| "gone".to_string())
            .and_then(|key| apply_local(&state, key, &add, &remove, &order))
            .map_err(Halt::Failed)
    } else {
        apply_account(&state, gen, &playlist_id, current, &add, &remove, &order).await
    };
    let added = match applied {
        Ok(n) => n,
        Err(h) => return halt(&state, gen, h),
    };
    // Read again rather than `old`: the user may have flipped `auto` while this ran.
    if let Some(mut src) = source(&state, &playlist_id) {
        src.keys = new_keys;
        save_source(&state, &playlist_id, &src);
    }
    let result = ListResult {
        kind: ListKind::Playlist,
        name,
        id: playlist_id.clone(),
        local: is_local_playlist(&playlist_id),
        added,
        missing,
        removed: remove.len(),
    };
    with_job(gen, |j| j.results.push(result));
    finish(&state, gen, Phase::Done, None);
}

pub(super) fn apply_local(
    state: &AppState,
    key: i64,
    add: &[SongItem],
    remove: &[(String, String)],
    order: &[String],
) -> Result<usize, String> {
    let db_err = |e: rusqlite::Error| e.to_string();
    let rows: Vec<i64> = remove.iter().filter_map(|(_, r)| r.parse().ok()).collect();
    if !rows.is_empty() {
        state.db.remove_local_playlist_tracks(key, &rows, now_secs()).map_err(db_err)?;
    }
    let add = add
        .iter()
        .map(|s| {
            let s = crate::commands::playlist_row(s.clone());
            serde_json::to_string(&s).map(|json| (s.video_id, json))
        })
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    let added = if add.is_empty() {
        0
    } else {
        let went_in = state.db.add_local_playlist_tracks(key, &add, now_secs()).map_err(db_err)?;
        went_in.into_iter().filter(|&b| b).count()
    };
    let rows = local_rows(state, key);
    let sorted = spotify_order(&rows, order);
    if sorted != rows {
        let ids: Vec<i64> = sorted.iter().filter_map(|(_, r)| r.parse().ok()).collect();
        state.db.order_local_playlist(key, &ids, now_secs()).map_err(db_err)?;
    }
    Ok(added)
}

pub(super) async fn apply_account(
    state: &AppState,
    gen: u64,
    playlist_id: &str,
    current: Vec<(String, String)>,
    add: &[SongItem],
    remove: &[(String, String)],
    order: &[String],
) -> Result<usize, Halt> {
    let client = metadata_client(state).map_err(Halt::Failed)?;
    // A row without its handle can't be removed, and one bad entry would sink the whole batch.
    let remove: Vec<(String, String)> =
        remove.iter().filter(|(_, h)| !h.is_empty()).cloned().collect();
    if !remove.is_empty() {
        before_youtube(state, Some(gen), Ask::Write).await?;
        state
            .it
            .playlist_remove_many(client, playlist_id, &remove)
            .await
            .map_err(|e| halt_for(state, e))?;
        for (v, _) in &remove {
            state.db.remove_playlist_track(playlist_id, v);
        }
    }
    let ids: Vec<String> = add.iter().map(|s| s.video_id.clone()).collect();
    let added = add_all(state, Some(gen), playlist_id, &ids).await?;
    for (v, _) in &added {
        state.db.add_playlist_track(playlist_id, v);
    }

    // The playlist as it stands now, in YouTube's order: new rows went in at the end.
    let gone: HashSet<&str> = remove.iter().map(|(_, h)| h.as_str()).collect();
    let rows: Vec<(String, String)> = current
        .into_iter()
        .filter(|(_, h)| !gone.contains(h.as_str()))
        .chain(added.iter().cloned())
        .collect();
    // A row with no handle can't be moved, nor have anything moved in front of it.
    if rows.iter().any(|(_, h)| h.is_empty()) {
        tracing::warn!("import: a row has no handle, playlist left in its order");
        return Ok(added.len());
    }
    let handles =
        |rows: &[(String, String)]| rows.iter().map(|(_, h)| h.clone()).collect::<Vec<_>>();
    let known = &rows[..rows.len() - added.len()];
    let steps = moves(&handles(known), &handles(&spotify_order(&rows, order)));
    if !steps.is_empty() {
        before_youtube(state, Some(gen), Ask::Write).await?;
        match state.it.playlist_move_many(client, playlist_id, &steps).await {
            Ok(()) => {}
            Err(e) if pushed_back(&e) || matches!(e, innertube::Error::SessionExpired) => {
                return Err(halt_for(state, e));
            }
            // The songs are in, only out of order: not worth failing the update over.
            Err(e) => tracing::warn!(error = %e, "import: playlist not reordered"),
        }
    }
    Ok(added.len())
}

/// The playlist's rows `(video, handle)` with the songs from Spotify (`order`, their videos in
/// Spotify's order) sorted into the places songs from Spotify already hold. Anything added here
/// by hand keeps its exact place; a video here twice is Spotify's the first time only.
pub(super) fn spotify_order(rows: &[(String, String)], order: &[String]) -> Vec<(String, String)> {
    let wanted: HashSet<&str> = order.iter().map(String::as_str).collect();
    let mut seen = HashSet::new();
    let ours: Vec<bool> =
        rows.iter().map(|(v, _)| wanted.contains(v.as_str()) && seen.insert(v.as_str())).collect();
    let by_video: HashMap<&str, &(String, String)> =
        rows.iter().zip(&ours).filter(|(_, o)| **o).map(|(r, _)| (r.0.as_str(), r)).collect();
    let mut once = HashSet::new();
    let mut next =
        order.iter().filter(|v| once.insert(v.as_str())).filter_map(|v| by_video.get(v.as_str()));
    rows.iter()
        .zip(&ours)
        .map(|(r, &o)| match o.then(|| next.next()).flatten() {
            Some(theirs) => (*theirs).clone(),
            None => r.clone(),
        })
        .collect()
}

/// The moves that put the handles in the order `to`, applied one after another: `(handle, the
/// handle it goes in front of)`, `None` for the end. `from` is the order the playlist is known to
/// be in; the longest run of it already in order stays put, so a song that went to the top on
/// Spotify is one move, not one per row. A handle in `to` but not in `from` (a row just added,
/// which YouTube may have put at the end or, with "add to top" set, at the top) always moves.
/// Emitted from the end of `to` backwards, each in front of its successor there, which lands
/// right whatever the unkept rows' starting places.
pub(super) fn moves(from: &[String], to: &[String]) -> Vec<(String, Option<String>)> {
    let at: HashMap<&str, usize> = from.iter().enumerate().map(|(i, h)| (h.as_str(), i)).collect();
    let known: Vec<usize> = (0..to.len()).filter(|&i| at.contains_key(to[i].as_str())).collect();
    let seq: Vec<usize> = known.iter().map(|&i| at[to[i].as_str()]).collect();
    let mut keep = vec![false; to.len()];
    for (k, kept) in increasing_run(&seq).into_iter().enumerate() {
        keep[known[k]] = kept;
    }
    (0..to.len())
        .rev()
        .filter(|&i| !keep[i])
        .map(|i| (to[i].clone(), to.get(i + 1).cloned()))
        .collect()
}

/// Which entries of `seq` make up a longest increasing subsequence (patience sorting, n log n).
pub(super) fn increasing_run(seq: &[usize]) -> Vec<bool> {
    // tails[k]: index of the smallest last entry of an increasing run of length k + 1.
    let mut tails: Vec<usize> = Vec::new();
    let mut prev: Vec<Option<usize>> = vec![None; seq.len()];
    for i in 0..seq.len() {
        let k = tails.partition_point(|&t| seq[t] < seq[i]);
        prev[i] = k.checked_sub(1).map(|k| tails[k]);
        if k == tails.len() {
            tails.push(i);
        } else {
            tails[k] = i;
        }
    }
    let mut keep = vec![false; seq.len()];
    let mut i = tails.last().copied();
    while let Some(j) = i {
        keep[j] = true;
        i = prev[j];
    }
    keep
}

// --- updating by itself --------------------------------------------------------------------------
//
// A playlist imported from a link can follow its Spotify playlist on its own (the review step's
// "Keep up to date with Spotify", or the playlist's menu). Checked two minutes after launch and
// every half hour after that, each playlist at most every AUTO_EVERY. A check is a read from
// Spotify only: YouTube hears nothing unless the playlist changed there, and then it is the same
// update as the button's, paced and budgeted like any other import request.

pub(super) const AUTO_EVERY: i64 = 6 * HOUR;

pub fn spawn_auto_updates(state: Arc<AppState>) {
    tauri::async_runtime::spawn(async move {
        // Past startup, and past a network that comes up after the desktop does.
        tokio::time::sleep(Duration::from_secs(120)).await;
        loop {
            auto_pass(&state).await;
            tokio::time::sleep(Duration::from_secs(30 * 60)).await;
        }
    });
}

/// Playlists that update by themselves and are due a check, the longest unchecked first.
pub(super) fn due(state: &AppState, now: i64) -> Vec<(String, Source)> {
    let mut out: Vec<(String, Source)> = state
        .db
        .settings_with_prefix(SOURCE_PREFIX)
        .into_iter()
        .filter_map(|(k, v)| Some((source_playlist(&k)?, serde_json::from_str::<Source>(&v).ok()?)))
        .filter(|(_, s)| s.auto && now - s.checked >= AUTO_EVERY)
        .collect();
    out.sort_by_key(|(_, s)| s.checked);
    out
}

/// No import of the user's in the way: nothing held, or only a finished update.
pub(super) fn slot_free() -> bool {
    IMPORT.lock().unwrap().job.as_ref().map_or(true, |j| j.update_of.is_some() && !j.running())
}

pub(super) async fn auto_pass(state: &Arc<AppState>) {
    for (playlist_id, _) in due(state, now_secs()) {
        // Spotify reads spaced out, not one after another for a long list of playlists.
        tokio::time::sleep(Duration::from_secs(5)).await;
        if cooldown(state).is_some() || !slot_free() {
            return;
        }
        // The record as it is now, not as `due` read it: an update by hand or the switch may
        // have changed it since.
        let Some(mut src) = source(state, &playlist_id).filter(|s| s.auto) else {
            continue;
        };
        if is_local_playlist(&playlist_id) {
            if local_id(&playlist_id).and_then(|k| state.db.local_playlist(k)).is_none() {
                forget_source(state, &playlist_id);
                continue;
            }
        } else if !state.it.is_logged_in() || state.it.data_sync_id() != src.account {
            continue;
        }
        src.checked = now_secs();
        save_source(state, &playlist_id, &src);
        let list = match read_source(&src).await {
            Ok(list) => list,
            Err(e) => {
                tracing::info!(error = %e, "import: background check couldn't read Spotify");
                continue;
            }
        };
        // Switched off, updated by hand or signed into another account while Spotify answered.
        let now = source(state, &playlist_id);
        if !now.as_ref().is_some_and(|s| s.auto && s.keys == src.keys)
            || (!is_local_playlist(&playlist_id) && state.it.data_sync_id() != src.account)
            || list_keys(&list) == src.keys
        {
            continue;
        }
        let Ok((gen, _)) = begin_update(playlist_id, list, true) else {
            return;
        };
        emit(state, gen, true);
        run_matching(Arc::clone(state), gen).await;
        // Put away here: the UI may not be there to do it, and a finished update left in the slot
        // would show as still running after a reload.
        let mut g = IMPORT.lock().unwrap();
        if g.job.as_ref().is_some_and(|j| j.gen == gen && !j.running()) {
            g.job = None;
        }
    }
}
