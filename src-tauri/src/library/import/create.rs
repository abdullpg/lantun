//! Building the YouTube Music playlists from the matched rows.

use super::*;

// --- creating ------------------------------------------------------------------------------------

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CreateOptions {
    /// A new name per list (its index in the job), when the user changed one. The UI also sends
    /// one for Liked Songs, whose name Rust doesn't know in the user's language.
    names: HashMap<usize, String>,
    /// On this machine rather than the account. Forced when signed out.
    local: bool,
    /// Keep the lists read off a link up to date with Spotify on their own.
    auto: bool,
}

pub fn create(state: &Arc<AppState>, opts: CreateOptions) -> Result<(), String> {
    let local = opts.local || !state.it.is_logged_in();
    // On this machine nothing goes to YouTube, so only the account needs to wait.
    if let Some(until) = cooldown(state).filter(|_| !local) {
        return Err(Halt::Cooldown(until).code());
    }
    let gen = {
        let mut g = IMPORT.lock().unwrap();
        let j = g.job.as_mut().filter(|j| j.phase == Phase::Review).ok_or("gone")?;
        j.phase = Phase::Creating;
        j.gen
    };
    tauri::async_runtime::spawn(run_create(Arc::clone(state), gen, opts.names, local, opts.auto));
    Ok(())
}

/// The songs a list becomes, in order, without a video twice (two Spotify versions of one song
/// can land on the same upload), and how many of its tracks have none.
pub(super) fn songs_for(j: &Job, keys: &[String]) -> (Vec<SongItem>, usize) {
    let mut seen = HashSet::new();
    let mut songs = Vec::new();
    let mut missing = 0;
    for k in keys {
        match j.index.get(k).map(|&i| &j.rows[i]) {
            Some(Row { tier: Tier::Matched | Tier::Check, pick: Some(p), .. }) => {
                if seen.insert(p.video_id.clone()) {
                    songs.push(p.clone());
                }
            }
            _ => missing += 1,
        }
    }
    (songs, missing)
}

/// What `create` makes, in the lists' order: a list over YouTube's cap becomes several parts.
pub(super) fn plan(j: &Job, names: &HashMap<usize, String>, local: bool) -> Vec<Plan> {
    let mut plan = Vec::new();
    for (i, l) in j.lists.iter().enumerate() {
        let (songs, missing) = songs_for(j, &l.keys);
        let whole = missing + songs.len();
        let name =
            names.get(&i).map(|n| n.trim()).filter(|n| !n.is_empty()).unwrap_or(&l.name).to_owned();
        let parts: Vec<Vec<SongItem>> = if local || songs.len() <= YTM_PLAYLIST_MAX {
            vec![songs]
        } else {
            songs.chunks(YTM_PLAYLIST_MAX).map(<[SongItem]>::to_vec).collect()
        };
        for (n, songs) in parts.into_iter().enumerate() {
            plan.push(Plan {
                kind: l.kind,
                name: if n == 0 { name.clone() } else { format!("{name} ({})", n + 1) },
                cover: l.cover.clone(),
                // A split list can't be updated as one, so it isn't offered.
                url: l.url.clone().filter(|_| n == 0 && whole <= YTM_PLAYLIST_MAX),
                keys: l.keys.clone(),
                songs,
                missing: if n == 0 { missing } else { 0 },
                finishes: j.picked.get(i).copied().filter(|_| n == 0),
            });
        }
    }
    plan
}

pub(super) async fn run_create(
    state: Arc<AppState>,
    gen: u64,
    names: HashMap<usize, String>,
    local: bool,
    auto: bool,
) {
    let plan = with_job(gen, |j| {
        let plan = plan(j, &names, local);
        j.step = (0, plan.len());
        plan
    });
    let Some(plan) = plan else {
        return;
    };
    emit(&state, gen, true);
    // Read once, up front: what the playlists are made on, whatever the user switches to meanwhile.
    let account = (!local).then(|| state.it.data_sync_id()).flatten();

    // Last list first: the library shows the newest playlist on top, so this is what puts them
    // there in Spotify's order. The results go back the right way round for the done screen.
    for p in plan.into_iter().rev() {
        // Stopped: nothing more is made (on this machine no request is there to notice it).
        if !alive(gen) {
            return;
        }
        if !p.songs.is_empty() {
            match make_playlist(&state, gen, &p.name, &p.songs, local).await {
                Ok((id, added)) => {
                    // On the account the cover is three more requests to YouTube (the upload),
                    // so it waits its turn like any write, and is skipped rather than pushed
                    // through a cooldown.
                    if let Some(url) = &p.cover {
                        if local || before_youtube(&state, Some(gen), Ask::Write).await.is_ok() {
                            set_cover(&state, &id, url).await;
                        }
                    }
                    if let Some(url) = &p.url {
                        let src = Source {
                            url: url.clone(),
                            keys: p.keys.clone(),
                            auto,
                            account: account.clone(),
                            checked: now_secs(),
                        };
                        save_source(&state, &id, &src);
                    }
                    let result = ListResult {
                        kind: p.kind,
                        name: p.name,
                        id,
                        local,
                        added,
                        missing: p.missing + p.songs.len() - added,
                        removed: 0,
                    };
                    with_job(gen, |j| j.results.insert(0, result));
                }
                Err(h) => return halt(&state, gen, h),
            }
        }
        with_job(gen, |j| {
            j.made.extend(p.finishes);
            j.step.0 += 1;
        });
        emit(&state, gen, true);
    }
    finish(&state, gen, Phase::Done, None);
}

/// Add `ids` to an account playlist, answering the ones that went in. YouTube applies a batch
/// whole or not at all, so a refused one is halved until the track it won't take (taken down,
/// blocked in the region) is alone: a few requests to find it, not one per track. Anything else
/// ([`stops_adding`]) stops it at once. Each added video comes back with its row's handle.
pub(super) async fn add_all(
    state: &AppState,
    gen: Option<u64>,
    playlist_id: &str,
    ids: &[String],
) -> Result<Vec<(String, String)>, Halt> {
    let client = metadata_client(state).map_err(Halt::Failed)?;
    let mut added = Vec::new();
    let mut todo: VecDeque<&[String]> = ids.chunks(100).collect();
    while let Some(piece) = todo.pop_front() {
        before_youtube(state, gen, Ask::Write).await?;
        match state.it.playlist_add_many(client, playlist_id, piece).await {
            Ok(rows) => added.extend(rows),
            Err(e) if stops_adding(&e) => return Err(halt_for(state, e)),
            Err(e) if piece.len() == 1 => {
                tracing::warn!(error = %e, video_id = %piece[0], "import: YouTube won't take this track")
            }
            Err(_) => {
                let (a, b) = piece.split_at(piece.len() / 2);
                todo.push_front(b);
                todo.push_front(a);
            }
        }
    }
    Ok(added)
}

/// An add failure that isn't a refused track: pushback, an expired session, a server error or a
/// lost connection. Halving the batch on one would only spend writes on it.
pub(super) fn stops_adding(e: &innertube::Error) -> bool {
    match e {
        innertube::Error::SessionExpired | innertube::Error::Refused => true,
        innertube::Error::Http(h) => {
            pushed_back(e) || h.status().map_or(true, |s| s.is_server_error())
        }
        _ => false,
    }
}

/// Create the playlist and fill it. Answers the browse id the UI opens and how many went in.
pub(super) async fn make_playlist(
    state: &Arc<AppState>,
    gen: u64,
    name: &str,
    songs: &[SongItem],
    local: bool,
) -> Result<(String, usize), Halt> {
    if local {
        let failed = |e: &dyn std::fmt::Display| Halt::Failed(e.to_string());
        let id = state.db.create_local_playlist(name, now_secs()).map_err(|e| failed(&e))?;
        let rows = songs
            .iter()
            .map(|s| {
                let s = crate::commands::playlist_row(s.clone());
                serde_json::to_string(&s).map(|json| (s.video_id, json))
            })
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| failed(&e))?;
        state.db.add_local_playlist_tracks(id, &rows, now_secs()).map_err(|e| failed(&e))?;
        return Ok((format!("{LOCAL_PLAYLIST_PREFIX}{id}"), rows.len()));
    }
    let client = metadata_client(state).map_err(Halt::Failed)?;
    before_youtube(state, Some(gen), Ask::Write).await?;
    let id = state.it.create_playlist(client, name).await.map_err(|e| halt_for(state, e))?;
    let browse_id = format!("VL{id}");
    let ids: Vec<String> = songs.iter().map(|s| s.video_id.clone()).collect();
    let added: Vec<String> =
        add_all(state, Some(gen), &browse_id, &ids).await?.into_iter().map(|(v, _)| v).collect();
    state.db.set_playlist_tracks(&browse_id, &added);
    Ok((browse_id, added.len()))
}

/// Carry the Spotify cover over. Best effort: a playlist without it is still the playlist.
pub(super) async fn set_cover(state: &Arc<AppState>, playlist_id: &str, url: &str) {
    let resp = crate::http::client().get(url).timeout(Duration::from_secs(20)).send().await;
    let Ok(bytes) = (match resp {
        Ok(r) => r.bytes().await,
        Err(e) => Err(e),
    }) else {
        return;
    };
    // Spotify's image CDN serves JPEG; anything else YouTube's uploader would refuse anyway.
    let ext = if bytes.starts_with(&[0xFF, 0xD8]) {
        "jpg"
    } else if bytes.starts_with(b"\x89PNG") {
        "png"
    } else {
        return;
    };
    let tmp = std::env::temp_dir().join(format!("limusic-cover-{}.{ext}", rand::random::<u32>()));
    if std::fs::write(&tmp, &bytes).is_ok() {
        if let Err(e) = crate::commands::store_cover(&state.app, state, playlist_id, &tmp) {
            tracing::warn!(error = %e, "import: cover not set");
        }
    }
    let _ = std::fs::remove_file(&tmp);
}
