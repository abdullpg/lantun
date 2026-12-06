//! The last good answer of each page that needs YouTube (library, playlists, home, albums,
//! artists), kept in SQLite so the app still has something to show offline.
//!
//! The network is always asked first and its answer replaces the copy. The copy is served only
//! when that fails or keeps the page waiting (see [`PATIENCE`]), or without asking at all under
//! Offline Mode; with no network it lists only the songs that play without one. Keys carry the
//! active account, so one account never sees another's library.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::Value;

use crate::db::{now_secs, Db};
use crate::http::{network_down, note_network};

/// The key prefix every snapshot of `account` starts with.
pub fn prefix(account: Option<&str>) -> String {
    format!("{}|", account.unwrap_or("guest"))
}

/// `fetch`'s answer, or the last one stored under `name` when it fails. `Err` only when there is
/// neither.
pub async fn serve<T: Serialize + Send + 'static>(
    db: &Arc<Db>,
    name: &str,
    fetch: impl Future<Output = Result<T, String>> + Send + 'static,
) -> Result<Value, String> {
    serve_preferring(db, None, name, fetch).await
}

/// [`serve`], falling back to the copy named `better` before the one under `name`: a playlist's
/// full copy holds more than the first page a visit stored.
///
/// A fetch given up on keeps running: an answer that lands late becomes the copy and the windows
/// fetch the page again (`http::note_late_answer`), which then shows that copy (see [`HOLD`]).
pub async fn serve_preferring<T: Serialize + Send + 'static>(
    db: &Arc<Db>,
    better: Option<&str>,
    name: &str,
    fetch: impl Future<Output = Result<T, String>> + Send + 'static,
) -> Result<Value, String> {
    let account = db.get_setting("active_account");
    let prefix = prefix(account.as_deref());
    let key = format!("{prefix}{name}");
    let read = |key: &str| db.get_snapshot(key).and_then(|json| serde_json::from_str(&json).ok());
    let stored = || better.and_then(|b| read(&format!("{prefix}{b}"))).or_else(|| read(&key));
    if db.get_setting("offline_mode").as_deref() == Some("true") {
        return stored().map(|page| playable(db, page)).ok_or_else(|| "offline".to_owned());
    }
    let has_copy =
        better.is_some_and(|b| db.has_snapshot(&format!("{prefix}{b}"))) || db.has_snapshot(&key);
    let copy = |error: String| match stored() {
        Some(page) if network_down() => Ok(playable(db, page)),
        Some(page) => Ok(page),
        None => Err(error),
    };
    if has_copy && !start(&key) {
        return copy(UNREACHABLE.into());
    }
    let (tx, rx) = tokio::sync::oneshot::channel();
    let (db2, key2) = (db.clone(), key.clone());
    tauri::async_runtime::spawn(async move {
        let result = fetch.await.and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()));
        // Filed under the account it was asked for, never another's (as `offline::refresh`).
        if let Ok(value) = &result {
            if db2.get_setting("active_account") == account {
                db2.put_snapshot(&key2, &value.to_string(), now_secs());
                crate::thumbcache::want(&db2, value);
            }
        }
        RUNNING.lock().unwrap().remove(&key2);
        // Nobody waits any more: the page showed its copy.
        if let Err(late) = tx.send(result) {
            match late {
                Ok(_) => {
                    RUNNING.lock().unwrap().insert(key2, (Instant::now(), true));
                    crate::http::note_late_answer();
                }
                Err(e) => note(&e),
            }
        }
    });
    let answer = async { rx.await.unwrap_or_else(|_| Err(UNREACHABLE.into())) };
    let patience = if network_down() { Some(PATIENCE_DOWN) } else { has_copy.then_some(PATIENCE) };
    reach(answer, patience).await.or_else(copy)
}

/// The pages with a fetch running (`false`) or one that landed late (`true`), and since when.
static RUNNING: Mutex<BTreeMap<String, (Instant, bool)>> = Mutex::new(BTreeMap::new());
/// How long either stands in for a new fetch of the same page: a late answer is shown rather than
/// asked for again on the refetch it causes (which would loop on a slow network), and repeated
/// visits do not pile up requests. A fetch hung on DNS fails by itself in about 30s.
const HOLD: Duration = Duration::from_secs(60);
/// Fetches running at once, past which pages with a copy show it without asking.
const MAX_RUNNING: usize = 3;

/// Claims a fetch of `key`. False when one runs or just landed, or too many run.
fn start(key: &str) -> bool {
    let mut running = RUNNING.lock().unwrap();
    running.retain(|_, (at, _)| at.elapsed() < HOLD);
    if running.contains_key(key)
        || running.values().filter(|(_, landed)| !landed).count() >= MAX_RUNNING
    {
        return false;
    }
    running.insert(key.to_owned(), (Instant::now(), false));
    true
}

/// How long a page waits for YouTube while it has a copy to show instead: well past a normal
/// answer, well short of the transport's three tries, which take about 30s when DNS hangs with no
/// network (10.5s a try in the logs).
const PATIENCE: Duration = Duration::from_secs(6);
/// Once a request has found the network gone: long enough to notice it is back.
const PATIENCE_DOWN: Duration = Duration::from_secs(2);
/// What a request given up on reads as. The UI's `neterr.ts` knows the wording.
pub const UNREACHABLE: &str = "could not reach YouTube";

/// `fetch`, given up on after `patience` (`None` waits it out). Notes whether the network answered.
pub async fn reach<T>(
    fetch: impl Future<Output = Result<T, String>>,
    patience: Option<Duration>,
) -> Result<T, String> {
    let result = match patience {
        Some(p) => tokio::time::timeout(p, fetch).await.unwrap_or_else(|_| Err(UNREACHABLE.into())),
        None => fetch.await,
    };
    match &result {
        Ok(_) => note_network(true),
        Err(e) => note(e),
    }
    result
}

/// Notes the network down when `error` says it did not answer.
fn note(error: &str) {
    // reqwest words every DNS, connect and timeout failure this way.
    if error == UNREACHABLE || error.contains("error sending request") {
        note_network(false);
    }
}

/// [`reach`] for a request with no copy to fall back on: quick only once the network is known gone.
pub async fn reach_if_up<T>(fetch: impl Future<Output = Result<T, String>>) -> Result<T, String> {
    reach(fetch, network_down().then_some(PATIENCE_DOWN)).await
}

/// A copy shown without a network lists only the songs that play without one, wherever the page
/// lists them (an album's tracks, Quick picks, an artist's top songs), and drops the shelves that
/// leaves empty. Each shows the cover saved beside its audio when there is one: a web address
/// shows nothing offline.
fn playable(db: &Db, mut page: Value) -> Value {
    let ids: HashSet<String> = db.playable_ids().into_iter().collect();
    offline_view(&mut page, &ids, &db.local_covers());
    crate::thumbcache::localize(db, &mut page);
    page
}

/// The videoId of a song row anywhere in a page: a `SongItem`, or a `BrowseItem` of a song.
pub(crate) fn song_id(item: &Value) -> Option<&str> {
    let browsed = matches!(item.get("kind").and_then(Value::as_str), Some("song" | "video"));
    let id = if browsed { item.get("id") } else { item.get("video_id") };
    id.and_then(Value::as_str)
}

/// [`playable`] for one value. False when the row or shelf should go.
fn offline_view(
    value: &mut Value,
    ids: &HashSet<String>,
    covers: &HashMap<String, String>,
) -> bool {
    if let Some(id) = song_id(value).map(str::to_owned) {
        if !ids.contains(&id) {
            return false;
        }
        if let Some(cover) = covers.get(&id) {
            value["thumbnail"] = cover.clone().into();
        }
    }
    let filled =
        |v: &Value| v.get("items").and_then(Value::as_array).is_some_and(|a| !a.is_empty());
    if let Value::Array(items) = value {
        items.retain_mut(|v| offline_view(v, ids, covers));
        return true;
    }
    let had = filled(value);
    if let Value::Object(fields) = value {
        fields.values_mut().for_each(|v| {
            offline_view(v, ids, covers);
        });
    }
    !had || filled(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The network state is one per process: the tests that move it take turns.
    static NETWORK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

    #[tokio::test]
    async fn a_page_seen_online_is_served_when_the_network_is_gone() {
        let _turn = NETWORK.lock().await;
        let dir = tempfile::tempdir().unwrap();
        let db = Arc::new(Db::open(&dir.path().join("t.db")).unwrap());
        db.set_setting("active_account", "a");
        let down = || async { Err::<Vec<u8>, String>("no network".into()) };

        assert_eq!(serve(&db, "library", down()).await, Err("no network".to_owned()));
        let fresh = serve(&db, "library", async { Ok::<_, String>(vec![1u8, 2]) }).await.unwrap();
        assert_eq!(serve(&db, "library", down()).await, Ok(fresh.clone()));

        db.set_setting("offline_mode", "true");
        let never = async { panic!("Offline Mode must not ask the network") };
        assert_eq!(serve::<Vec<u8>>(&db, "library", never).await, Ok(fresh));

        db.set_setting("active_account", "b");
        assert!(serve(&db, "library", down()).await.is_err(), "another account's copy leaked");
    }

    /// DNS that hangs instead of failing: the transport alone would keep every page on its skeleton
    /// for about 30s before the copy showed.
    #[tokio::test]
    async fn a_hanging_network_shows_the_copy_quickly_and_only_what_plays() {
        use std::time::Instant;
        let _turn = NETWORK.lock().await;
        let dir = tempfile::tempdir().unwrap();
        let db = Arc::new(Db::open(&dir.path().join("t.db")).unwrap());
        db.set_setting("active_account", "a");
        note_network(true);
        let page = serde_json::json!({
            "title": "Liked",
            "items": [{ "video_id": "cached" }, { "video_id": "streamed" }]
        });
        let fresh = page.clone();
        serve(&db, "liked", async move { Ok::<_, String>(fresh) }).await.unwrap();
        db.put_audio_cache("cached", "/nowhere", 1, 1);
        let hang = || std::future::pending::<Result<Value, String>>();

        let at = Instant::now();
        let copy = serve(&db, "liked", hang()).await.unwrap();
        assert!(at.elapsed() < PATIENCE + Duration::from_secs(1));
        assert_eq!(copy["items"], serde_json::json!([{ "video_id": "cached" }]));
        assert!(network_down());

        // Known down: even a page with no copy gives up quickly, in words the UI reads as offline.
        let at = Instant::now();
        assert_eq!(serve(&db, "never_seen", hang()).await, Err(UNREACHABLE.to_owned()));
        assert!(at.elapsed() < PATIENCE_DOWN + Duration::from_secs(1));

        // The failures left the stored copy whole, and the network coming back serves it fresh
        // (once the hung fetch no longer stands in for one: it would fail by itself in ~30s).
        RUNNING.lock().unwrap().clear();
        let kept: Value = serde_json::from_str(&db.get_snapshot("a|liked").unwrap()).unwrap();
        assert_eq!(kept, page);
        let fresh = page.clone();
        assert_eq!(serve(&db, "liked", async move { Ok::<_, String>(fresh) }).await, Ok(page));
        assert!(!network_down());
    }

    /// Offline a web address shows nothing: a song whose cover was saved beside its audio shows
    /// that file instead, wherever the copy lists it; the rest keep theirs (the UI's placeholder).
    #[tokio::test]
    async fn an_offline_copy_shows_the_covers_saved_on_this_machine() {
        let dir = tempfile::tempdir().unwrap();
        let db = Arc::new(Db::open(&dir.path().join("t.db")).unwrap());
        db.set_setting("active_account", "a");
        let web = "https://i.ytimg.com/vi/x/hqdefault.jpg";
        let page = serde_json::json!({
            "thumbnail": web,
            "items": [
                { "video_id": "cached", "thumbnail": web },
                { "video_id": "downloaded", "thumbnail": web },
            ],
            "sections": [{ "items": [
                { "kind": "song", "id": "cached", "thumbnail": web },
                { "kind": "album", "id": "cached", "thumbnail": web },
            ]}],
        });
        let fresh = page.clone();
        serve(&db, "home:", async move { Ok::<_, String>(fresh) }).await.unwrap();
        db.put_audio_cache("cached", "/c/cached.webm", 1, 1);
        db.set_audio_cache_thumbnail("cached", "/c/cached.jpg");
        // Its cover never arrived: the row still holds the web address it was queued with.
        db.enqueue_download("downloaded", "T", "A", Some(web), 1, 1);
        db.set_download_done("downloaded", "/d/downloaded.m4a", 1);

        db.set_setting("offline_mode", "true");
        let never = async { panic!("Offline Mode must not ask the network") };
        let copy = serve::<Value>(&db, "home:", never).await.unwrap();
        assert_eq!(copy["items"][0]["thumbnail"], "/c/cached.jpg");
        assert_eq!(copy["items"][1]["thumbnail"], web);
        assert_eq!(copy["sections"][0]["items"][0]["thumbnail"], "/c/cached.jpg");
        assert_eq!(
            copy["sections"][0]["items"][1]["thumbnail"], web,
            "an album took a song's cover"
        );
        assert_eq!(copy["thumbnail"], web);
    }

    /// Offline, Home's Quick picks and an artist's top songs list only what plays, and a shelf
    /// left with nothing goes.
    #[tokio::test]
    async fn an_offline_copy_drops_shelves_of_songs_that_need_a_network() {
        let dir = tempfile::tempdir().unwrap();
        let db = Arc::new(Db::open(&dir.path().join("t.db")).unwrap());
        db.set_setting("active_account", "a");
        let song = |id: &str| serde_json::json!({ "kind": "song", "id": id, "title": id });
        let home = serde_json::json!({ "sections": [
            { "title": "Quick picks", "items": [song("cached"), song("streamed")] },
            { "title": "Mixed for you", "items": [song("streamed")] },
            { "title": "Albums", "items": [{ "kind": "album", "id": "MPRE1", "title": "A" }] },
        ]});
        let artist = serde_json::json!({ "name": "X", "topSongs": [
            { "video_id": "cached", "title": "c" }, { "video_id": "streamed", "title": "s" },
        ], "sections": [] });
        for (name, page) in [("home:", home), ("artist:X", artist)] {
            serve(&db, name, async move { Ok::<_, String>(page) }).await.unwrap();
        }
        db.put_audio_cache("cached", "/c/cached.webm", 1, 1);
        db.set_setting("offline_mode", "true");

        let never = || async { panic!("Offline Mode must not ask the network") };
        let home = serve::<Value>(&db, "home:", never()).await.unwrap();
        let titles: Vec<&str> = home["sections"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|s| s["title"].as_str())
            .collect();
        assert_eq!(titles, ["Quick picks", "Albums"]);
        assert_eq!(home["sections"][0]["items"], serde_json::json!([song("cached")]));
        let artist = serve::<Value>(&db, "artist:X", never()).await.unwrap();
        assert_eq!(artist["topSongs"], serde_json::json!([{ "video_id": "cached", "title": "c" }]));
    }

    /// A slow network, not a dead one: the copy shows at the patience mark, and the answer still
    /// lands afterwards and becomes the copy. One that fails late writes nothing.
    #[tokio::test]
    async fn a_slow_answer_lands_after_the_copy_and_replaces_it() {
        use std::time::Instant;
        let _turn = NETWORK.lock().await;
        let dir = tempfile::tempdir().unwrap();
        let db = Arc::new(Db::open(&dir.path().join("t.db")).unwrap());
        db.set_setting("active_account", "a");
        note_network(true);
        let old = serde_json::json!({ "title": "old" });
        let page = |v: Value| async move { Ok::<_, String>(v) };
        serve(&db, "album:slow", page(old.clone())).await.unwrap();
        serve(&db, "album:gone", page(old.clone())).await.unwrap();
        let after = |secs: u64, answer: Result<Value, String>| async move {
            tokio::time::sleep(Duration::from_secs(secs)).await;
            answer
        };
        let new = serde_json::json!({ "title": "new" });

        let at = Instant::now();
        let (slow, gone) = tokio::join!(
            serve(&db, "album:slow", after(8, Ok(new.clone()))),
            serve(&db, "album:gone", after(7, Err("error sending request".into()))),
        );
        assert!(at.elapsed() < PATIENCE + Duration::from_secs(1));
        assert_eq!((slow, gone), (Ok(old.clone()), Ok(old.clone())));
        // Visited again while it runs: the copy at once, no second request.
        let again = serve(&db, "album:slow", page(serde_json::json!({ "title": "again" }))).await;
        assert_eq!(again, Ok(old.clone()));

        tokio::time::sleep(Duration::from_secs(3)).await;
        let stored =
            |key: &str| serde_json::from_str::<Value>(&db.get_snapshot(key).unwrap()).unwrap();
        assert_eq!(stored("a|album:slow"), new);
        assert_eq!(stored("a|album:gone"), old, "a failure overwrote the copy");
        assert!(!network_down(), "a slow network still reads as offline");
    }

    #[test]
    fn an_offline_page_shows_saved_covers_and_keeps_the_other_addresses() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open(&dir.path().join("t.db")).unwrap();
        let file = dir.path().join("web-1.jpg");
        std::fs::write(&file, [1u8]).unwrap();
        db.put_thumb("https://a/kept", &file.to_string_lossy(), 1, 1);
        let page = serde_json::json!({ "items": [
            { "kind": "playlist", "id": "VLa", "thumbnail": "https://a/kept" },
            { "kind": "playlist", "id": "VLb", "thumbnail": "https://a/never-seen" },
        ]});
        let shown = playable(&db, page);
        assert_eq!(shown["items"][0]["thumbnail"], file.to_string_lossy().as_ref());
        assert_eq!(shown["items"][1]["thumbnail"], "https://a/never-seen");
    }
}
