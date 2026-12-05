//! What the app can still offer with no network: the songs whose audio is on this machine (for the
//! offline search), and full copies of the account's playlists, taken while online.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use innertube::{PlaylistPage, SongItem};
use serde_json::Value;

use crate::db::{now_secs, Db};
use crate::state::AppState;

/// Every song that plays without a network: downloaded first, then the automatic cache, most
/// recently played first. Details come from wherever the app last saw the song.
pub fn songs(db: &Db) -> Vec<SongItem> {
    let mut known: HashMap<String, SongItem> = HashMap::new();
    let mut learn = |song: SongItem| {
        known.insert(song.video_id.clone(), song);
    };
    for json in db.snapshot_jsons() {
        let Ok(page) = serde_json::from_str::<Value>(&json) else { continue };
        let items = page.get("items").and_then(Value::as_array).into_iter().flatten();
        items.filter_map(|v| serde_json::from_value(v.clone()).ok()).for_each(&mut learn);
    }
    for json in db.song_jsons() {
        if let Ok(song) = serde_json::from_str(&json) {
            learn(song);
        }
    }
    let downloads = db.list_downloads();
    let mut ids: Vec<String> = Vec::new();
    for row in downloads.into_iter().filter(|r| r.state == "done") {
        let secs = row.duration_secs;
        let song = known.entry(row.video_id.clone()).or_insert_with(|| SongItem {
            video_id: row.video_id.clone(),
            title: row.title.clone(),
            artists: row.artists.clone(),
            duration: (secs > 0).then(|| format!("{}:{:02}", secs / 60, secs % 60)),
            ..Default::default()
        });
        // The cover saved with the download shows offline; a web address would not.
        if row.thumbnail.is_some() {
            song.thumbnail = row.thumbnail;
        }
        ids.push(row.video_id);
    }
    for (video_id, row) in db.audio_cache_entries() {
        if let (Some(song), Some(cover)) = (known.get_mut(&video_id), row.thumbnail) {
            song.thumbnail = Some(cover);
        }
        ids.push(video_id);
    }
    let mut seen = HashSet::new();
    ids.into_iter()
        .filter(|id| seen.insert(id.clone()))
        .filter_map(|id| known.get(&id).cloned())
        .collect()
}

/// The offline songs matching every word of `query` in their title, artists or album.
pub fn search(db: &Db, query: &str) -> Vec<SongItem> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return Vec::new();
    }
    songs(db)
        .into_iter()
        .filter(|s| {
            let text =
                format!("{} {} {}", s.title, s.artists, s.album.as_deref().unwrap_or_default())
                    .to_lowercase();
            words.iter().all(|w| text.contains(w.as_str()))
        })
        .collect()
}

/// The snapshot name a playlist's full copy is kept under.
pub fn full_copy(id: &str) -> String {
    format!("full:{id}")
}

/// Pages followed per playlist: about 2000 songs.
const MAX_PAGES: usize = 20;
/// How old the copies may get while there is a network.
const EVERY: Duration = Duration::from_secs(15 * 60);

/// Refreshes the copies for as long as the app runs.
pub fn start(state: Arc<AppState>) {
    tauri::async_runtime::spawn(async move {
        // Shortly after launch, not during it: what the last run left unfetched.
        tokio::time::sleep(Duration::from_secs(30)).await;
        loop {
            crate::playcache::resume(&state);
            tokio::time::sleep(EVERY).await;
            sync(state.clone());
        }
    });
}

/// Brings the full copy of every library playlist (Liked and Library songs included) up to date, so
/// each opens offline without having been visited: compares what YouTube has with what is stored,
/// writes what changed and drops playlists that left the library. Does nothing if that succeeded
/// within the last [`EVERY`]. Quiet: a failure leaves the older copy.
pub fn sync(state: Arc<AppState>) {
    static RUNNING: AtomicBool = AtomicBool::new(false);
    static DONE: Mutex<Option<(Instant, Option<String>)>> = Mutex::new(None);
    if !state.it.is_logged_in() || state.db.get_setting("offline_mode").as_deref() == Some("true") {
        return;
    }
    let account = state.db.get_setting("active_account");
    let fresh = DONE
        .lock()
        .unwrap()
        .as_ref()
        .is_some_and(|(at, who)| *who == account && at.elapsed() < EVERY);
    if fresh || RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        if refresh(&state, account.as_deref()).await {
            *DONE.lock().unwrap() = Some((Instant::now(), account));
        }
        RUNNING.store(false, Ordering::SeqCst);
    });
}

/// One pass. False when it could not be completed, so the next trigger tries again.
async fn refresh(state: &AppState, account: Option<&str>) -> bool {
    let Some(client) = state.clients.get(innertube::METADATA_CLIENT) else { return false };
    let Ok(library) = state.it.library_playlists(client).await else { return false };
    // An empty library is also what an expired session looks like: change nothing.
    if library.is_empty() {
        return false;
    }
    let mut ids = vec!["VLLM".to_owned(), "FEmusic_liked_videos".to_owned()];
    ids.extend(library.into_iter().map(|i| i.id).filter(|id| id.starts_with("VL") && id != "VLLM"));
    let (mut changed, mut complete) = (0, true);
    for id in &ids {
        let Ok(mut page) = state.it.playlist(client, id, None).await else {
            complete = false;
            continue;
        };
        let mut whole = true;
        for _ in 0..MAX_PAGES {
            let Some(token) = page.continuation.take() else { break };
            match state.it.playlist_continuation(client, &token).await {
                Ok(more) if !more.items.is_empty() => {
                    page.items.extend(more.items);
                    page.continuation = more.continuation;
                }
                Ok(_) => break,
                Err(_) => {
                    whole = false;
                    break;
                }
            }
        }
        // The account may have changed under the requests: never file one under another.
        if state.db.get_setting("active_account").as_deref() != account {
            return false;
        }
        complete &= whole;
        if whole && store(&state.db, account, id, &mut page) {
            changed += 1;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    let prefix = format!("{}{}", crate::snapshot::prefix(account), full_copy(""));
    let gone: Vec<String> = state
        .db
        .snapshot_keys(&prefix)
        .into_iter()
        .filter(|key| !ids.iter().any(|id| key[prefix.len()..] == **id))
        .collect();
    gone.iter().for_each(|key| state.db.delete_snapshot(key));
    tracing::info!(changed, removed = gone.len(), of = ids.len(), "offline: playlists compared");
    complete
}

/// Stores `page` when it differs from the copy. True when it did.
fn store(db: &Db, account: Option<&str>, id: &str, page: &mut PlaylistPage) -> bool {
    // An empty answer is also what an expired session looks like: keep what there was.
    if page.items.is_empty() {
        return false;
    }
    page.continuation = None;
    let Ok(json) = serde_json::to_value(page) else { return false };
    let key = format!("{}{}", crate::snapshot::prefix(account), full_copy(id));
    // Compared as values: the artwork lists come back in any order of keys.
    let same = db
        .get_snapshot(&key)
        .is_some_and(|old| serde_json::from_str::<Value>(&old).is_ok_and(|old| old == json));
    // Written either way: the date is what keeps it clear of the oldest-first pruning.
    db.put_snapshot(&key, &json.to_string(), now_secs());
    !same
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_finds_only_what_plays_without_a_network() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open(&dir.path().join("t.db")).unwrap();
        let song = |id: &str, title: &str| SongItem {
            video_id: id.into(),
            title: title.into(),
            artists: "Sheila".into(),
            ..Default::default()
        };
        for s in [song("a", "Sahabat Sejati"), song("b", "Sahabat Lama")] {
            db.put_song_meta(&s.video_id, &serde_json::to_string(&s).unwrap());
        }
        db.put_audio_cache("a", "/nowhere", 1, 1);
        let found = search(&db, "sahabat sheila");
        assert_eq!(found.iter().map(|s| s.video_id.as_str()).collect::<Vec<_>>(), ["a"]);
        assert!(search(&db, "  ").is_empty());
    }
}
