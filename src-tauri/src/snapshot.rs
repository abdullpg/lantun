//! The last good answer of each page that needs YouTube (library, playlists, home, albums,
//! artists), kept in SQLite so the app still has something to show offline.
//!
//! The network is always asked first and its answer replaces the copy. The copy is served only
//! when that fails, or without asking at all under Offline Mode. Keys carry the active account, so
//! one account never sees another's library.

use std::future::Future;

use serde::Serialize;
use serde_json::Value;

use crate::db::{now_secs, Db};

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
        return stored().ok_or_else(|| "offline".to_owned());
    }
    match fetch.await {
        Ok(fresh) => {
            let value = serde_json::to_value(fresh).map_err(|e| e.to_string())?;
            db.put_snapshot(&key, &value.to_string(), now_secs());
            Ok(value)
        }
        Err(error) => stored().ok_or(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_page_seen_online_is_served_when_the_network_is_gone() {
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
}
