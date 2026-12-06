//! The last good answer of each page that needs YouTube (library, playlists, home, albums,
//! artists), kept in SQLite so the app still has something to show offline.
//!
//! The network is always asked first and its answer replaces the copy. The copy is served only
//! when that fails or keeps the page waiting (see [`PATIENCE`]), or without asking at all under
//! Offline Mode; with no network it lists only the songs that play without one. Keys carry the
//! active account, so one account never sees another's library.

use std::collections::HashSet;
use std::future::Future;
use std::time::Duration;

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
pub async fn serve<T: Serialize>(
    db: &Db,
    name: &str,
    fetch: impl Future<Output = Result<T, String>>,
) -> Result<Value, String> {
    serve_preferring(db, None, name, fetch).await
}

/// [`serve`], falling back to the copy named `better` before the one under `name`: a playlist's
/// full copy holds more than the first page a visit stored.
pub async fn serve_preferring<T: Serialize>(
    db: &Db,
    better: Option<&str>,
    name: &str,
    fetch: impl Future<Output = Result<T, String>>,
) -> Result<Value, String> {
    let prefix = prefix(db.get_setting("active_account").as_deref());
    let key = format!("{prefix}{name}");
    let read = |key: &str| db.get_snapshot(key).and_then(|json| serde_json::from_str(&json).ok());
    let stored = || better.and_then(|b| read(&format!("{prefix}{b}"))).or_else(|| read(&key));
    if db.get_setting("offline_mode").as_deref() == Some("true") {
        return stored().map(|page| playable(db, page)).ok_or_else(|| "offline".to_owned());
    }
    let has_copy =
        better.is_some_and(|b| db.has_snapshot(&format!("{prefix}{b}"))) || db.has_snapshot(&key);
    // ponytail: a network slower than PATIENCE reads as down too; the UI's reconnect probe then
    // finds it up and reloads. Keep the fetch running in the background if that ever matters.
    let patience = if network_down() { Some(PATIENCE_DOWN) } else { has_copy.then_some(PATIENCE) };
    match reach(fetch, patience).await {
        Ok(fresh) => {
            let value = serde_json::to_value(fresh).map_err(|e| e.to_string())?;
            db.put_snapshot(&key, &value.to_string(), now_secs());
            Ok(value)
        }
        Err(error) if network_down() => stored().map(|page| playable(db, page)).ok_or(error),
        Err(error) => stored().ok_or(error),
    }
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
        // reqwest words every DNS, connect and timeout failure this way.
        Err(e) if e == UNREACHABLE || e.contains("error sending request") => note_network(false),
        Err(_) => {}
    }
    result
}

/// [`reach`] for a request with no copy to fall back on: quick only once the network is known gone.
pub async fn reach_if_up<T>(fetch: impl Future<Output = Result<T, String>>) -> Result<T, String> {
    reach(fetch, network_down().then_some(PATIENCE_DOWN)).await
}

/// A copy shown without a network lists only the songs that play without one.
fn playable(db: &Db, mut page: Value) -> Value {
    if let Some(items) = page.get_mut("items").and_then(Value::as_array_mut) {
        let ids: HashSet<String> = db.playable_ids().into_iter().collect();
        items.retain(|i| {
            i.get("video_id").and_then(Value::as_str).map_or(true, |id| ids.contains(id))
        });
    }
    page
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
        let db = Db::open(&dir.path().join("t.db")).unwrap();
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
        let db = Db::open(&dir.path().join("t.db")).unwrap();
        db.set_setting("active_account", "a");
        note_network(true);
        let page = serde_json::json!({
            "title": "Liked",
            "items": [{ "video_id": "cached" }, { "video_id": "streamed" }]
        });
        serve(&db, "liked", async { Ok::<_, String>(page.clone()) }).await.unwrap();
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

        // The failures left the stored copy whole, and the network coming back serves it fresh.
        let kept: Value = serde_json::from_str(&db.get_snapshot("a|liked").unwrap()).unwrap();
        assert_eq!(kept, page);
        assert_eq!(serve(&db, "liked", async { Ok::<_, String>(page.clone()) }).await, Ok(page));
        assert!(!network_down());
    }
}
