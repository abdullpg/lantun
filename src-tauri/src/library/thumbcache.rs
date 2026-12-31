//! Small copies of the web covers pages show (playlists, albums, artists), so a page served from
//! its saved copy offline still has its pictures. Songs keep their own covers (`playcache`,
//! `download`); these are everything else.
//!
//! Pages stored online name the covers they hold ([`want`]); one worker fetches them one at a
//! time, only while the network is up. Each is saved once as `covers/web-<hash of url>.jpg`
//! (at most [`MAX_EACH`] bytes), noted in `thumb_cache`, and swapped in for its address when a
//! page is shown from a saved copy ([`localize`]). The oldest-used go past [`MAX_FILES`] or
//! [`MAX_TOTAL`], and "Clear caches" drops them all.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::db::{now_secs, Db};

/// A cover bigger than this is skipped: the small size is 10-30 KB.
const MAX_EACH: usize = 60 * 1024;
const MAX_FILES: usize = 3000;
const MAX_TOTAL: i64 = 150 * 1024 * 1024;
/// Covers taken from one page, so a huge shelf cannot flood the queue.
const MAX_PER_PAGE: usize = 80;
const PAUSE: Duration = Duration::from_millis(400);
/// A cover that failed is not asked for again before this.
const RETRY_AFTER: Duration = Duration::from_secs(10 * 60);

static DIR: OnceLock<PathBuf> = OnceLock::new();
static QUEUE: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());
static WORKING: AtomicBool = AtomicBool::new(false);
static FAILED: Mutex<Vec<(String, Instant)>> = Mutex::new(Vec::new());

/// Where the copies go: the covers directory, which the asset protocol already allows.
pub fn init(dir: PathBuf) {
    let _ = DIR.set(dir);
}

/// The addresses of the covers of everything a page lists except songs.
fn urls_in(page: &Value) -> Vec<String> {
    fn walk(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::Array(a) => a.iter().for_each(|v| walk(v, out)),
            Value::Object(o) => {
                if crate::snapshot::song_id(v).is_none() {
                    if let Some(u) = o.get("thumbnail").and_then(Value::as_str) {
                        if u.starts_with("https://") && !out.iter().any(|x| x == u) {
                            out.push(u.to_owned());
                        }
                    }
                }
                o.values().for_each(|v| walk(v, out));
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(page, &mut out);
    out.truncate(MAX_PER_PAGE);
    out
}

/// The covers of a page just stored: those already saved are marked used, the rest are queued.
pub fn want(db: &Arc<Db>, page: &Value) {
    let Some(dir) = DIR.get() else { return };
    let now = now_secs();
    let missing: Vec<String> =
        urls_in(page).into_iter().filter(|u| !db.thumb_touch(u, now)).collect();
    if missing.is_empty() {
        return;
    }
    {
        let mut queue = QUEUE.lock().unwrap();
        let failed = FAILED.lock().unwrap();
        for url in missing {
            let recent = failed.iter().any(|(u, at)| *u == url && at.elapsed() < RETRY_AFTER);
            if !recent && !queue.contains(&url) {
                queue.push_back(url);
            }
        }
    }
    if !WORKING.swap(true, Ordering::SeqCst) {
        let (db, dir) = (db.clone(), dir.clone());
        tauri::async_runtime::spawn(async move {
            loop {
                drain(&db, &dir).await;
                WORKING.store(false, Ordering::SeqCst);
                // A page stored between the last pop and the store above found a worker running.
                if QUEUE.lock().unwrap().is_empty() || WORKING.swap(true, Ordering::SeqCst) {
                    break;
                }
            }
        });
    }
}

/// One cover at a time until the queue is empty, the network is gone or fetches keep failing.
async fn drain(db: &Db, dir: &Path) {
    let mut strikes = 0;
    while !crate::http::network_down() {
        let Some(url) = QUEUE.lock().unwrap().pop_front() else { return };
        match save(db, dir, &url, fetch(&url).await) {
            Ok(()) => strikes = 0,
            Err(e) => {
                tracing::debug!(error = %e, "web cover skipped");
                let mut failed = FAILED.lock().unwrap();
                failed.retain(|(_, at)| at.elapsed() < RETRY_AFTER);
                failed.push((url, Instant::now()));
                // `want` takes the queue first, so never wait for it while holding this.
                drop(failed);
                strikes += 1;
                if strikes >= 3 {
                    // Probably the network: the next page stored asks again.
                    QUEUE.lock().unwrap().clear();
                    return;
                }
            }
        }
        tokio::time::sleep(PAUSE).await;
    }
    QUEUE.lock().unwrap().clear();
}

/// The cover at row size, read no further than [`MAX_EACH`].
async fn fetch(url: &str) -> Result<Vec<u8>, String> {
    use futures_util::StreamExt;
    if !crate::download::is_youtube_thumb_host(url) {
        return Err("not a YouTube image host".into());
    }
    let resp = crate::http::client()
        .get(crate::playcache::small_cover(url))
        .timeout(Duration::from_secs(10))
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| e.without_url().to_string())?;
    if resp.content_length().is_some_and(|n| n > MAX_EACH as u64) {
        return Err("cover too large".into());
    }
    let mut stream = resp.bytes_stream();
    let mut buf = Vec::new();
    while let Some(chunk) = stream.next().await {
        buf.extend_from_slice(&chunk.map_err(|e| e.without_url().to_string())?);
        if buf.len() > MAX_EACH {
            return Err("cover too large".into());
        }
    }
    Ok(buf)
}

/// Keeps `fetched` as the copy of `url`. A failure, an empty answer or one over [`MAX_EACH`]
/// writes nothing.
fn save(db: &Db, dir: &Path, url: &str, fetched: Result<Vec<u8>, String>) -> Result<(), String> {
    let bytes = fetched?;
    if bytes.is_empty() || bytes.len() > MAX_EACH {
        return Err("cover empty or too large".into());
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let name = format!("web-{:.32x}.jpg", Sha256::digest(url.as_bytes()));
    let path = dir.join(name);
    // Whole or not at all: a cut-off file would be shown as a broken picture.
    let part = path.with_extension("part");
    std::fs::write(&part, &bytes)
        .and_then(|()| std::fs::rename(&part, &path))
        .inspect_err(|_| {
            let _ = std::fs::remove_file(&part);
        })
        .map_err(|e| e.to_string())?;
    db.put_thumb(url, &path.to_string_lossy(), bytes.len() as i64, now_secs());
    prune(db, MAX_FILES, MAX_TOTAL);
    Ok(())
}

fn prune(db: &Db, max_files: usize, max_bytes: i64) {
    for path in db.prune_thumbs(max_files, max_bytes) {
        let _ = std::fs::remove_file(path);
    }
}

/// Settings "Clear caches": every copy and its file.
pub fn clear(db: &Db) {
    QUEUE.lock().unwrap().clear();
    for path in db.clear_thumbs() {
        let _ = std::fs::remove_file(path);
    }
}

/// Swaps each cover address of `page` that has a copy on disk for the copy's path, the form the
/// UI shows through the asset protocol. Others stay addresses (the UI hides what fails to load).
pub fn localize(db: &Db, page: &mut Value) {
    let mut saved = db.thumb_paths();
    saved.retain(|_, path| Path::new(path).is_file());
    if saved.is_empty() {
        return;
    }
    let mut used = HashSet::new();
    swap(page, &saved, &mut used);
    let now = now_secs();
    used.iter().for_each(|u| {
        db.thumb_touch(u, now);
    });
}

fn swap(v: &mut Value, saved: &HashMap<String, String>, used: &mut HashSet<String>) {
    match v {
        Value::Array(a) => a.iter_mut().for_each(|v| swap(v, saved, used)),
        Value::Object(o) => {
            if let Some(Value::String(u)) = o.get("thumbnail") {
                if let Some(path) = saved.get(u) {
                    used.insert(u.clone());
                    o.insert("thumbnail".into(), path.clone().into());
                }
            }
            o.values_mut().for_each(|v| swap(v, saved, used));
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const URL: &str = "https://lh3.googleusercontent.com/abc=w544-h544-l90-rj";

    fn setup() -> (tempfile::TempDir, Db) {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open(&dir.path().join("t.db")).unwrap();
        (dir, db)
    }

    fn files(dir: &Path) -> usize {
        std::fs::read_dir(dir)
            .unwrap()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "jpg"))
            .count()
    }

    #[test]
    fn a_cover_is_saved_once_and_reused() {
        let (dir, db) = setup();
        save(&db, dir.path(), URL, Ok(vec![1; 100])).unwrap();
        save(&db, dir.path(), URL, Ok(vec![1; 100])).unwrap();
        assert_eq!(files(dir.path()), 1);
        assert_eq!(db.thumb_paths().len(), 1);
        assert!(db.thumb_touch(URL, 5), "a page seen again finds the copy and queues nothing");
    }

    #[test]
    fn urls_come_from_everything_but_songs() {
        let page = json!({ "thumbnail": "https://a/1", "items": [
            { "video_id": "v", "thumbnail": "https://a/song" },
            { "kind": "song", "id": "v2", "thumbnail": "https://a/song2" },
            { "kind": "playlist", "id": "VLx", "thumbnail": "https://a/2" },
            { "kind": "album", "id": "MPRE", "thumbnail": "https://a/1" },
            { "kind": "artist", "id": "UC", "thumbnail": "http://a/insecure" },
        ]});
        assert_eq!(urls_in(&page), ["https://a/1", "https://a/2"]);
    }

    #[test]
    fn too_big_or_failed_writes_nothing() {
        let (dir, db) = setup();
        assert!(save(&db, dir.path(), URL, Ok(vec![0; MAX_EACH + 1])).is_err());
        assert!(save(&db, dir.path(), URL, Ok(Vec::new())).is_err());
        assert!(save(&db, dir.path(), URL, Err("no network".into())).is_err());
        assert!(db.thumb_paths().is_empty());
        assert_eq!(
            std::fs::read_dir(dir.path())
                .unwrap()
                .flatten()
                .filter(|e| e.path().extension().is_some_and(|x| x == "jpg" || x == "part"))
                .count(),
            0
        );
        save(&db, dir.path(), URL, Ok(vec![0; MAX_EACH])).unwrap();
    }

    #[test]
    fn saved_covers_replace_their_addresses_and_others_stay() {
        let (dir, db) = setup();
        save(&db, dir.path(), URL, Ok(vec![1; 10])).unwrap();
        let other = "https://lh3.googleusercontent.com/zzz=w544-h544";
        let mut page = json!({ "thumbnail": URL, "items": [
            { "kind": "playlist", "id": "VLx", "thumbnail": other },
            { "kind": "album", "id": "MPRE", "thumbnail": URL },
        ]});
        localize(&db, &mut page);
        let path = db.thumb_paths()[URL].clone();
        assert_eq!(page["thumbnail"], path.as_str());
        assert_eq!(page["items"][1]["thumbnail"], path.as_str());
        assert_eq!(page["items"][0]["thumbnail"], other);
        // A copy whose file is gone is not offered.
        std::fs::remove_file(&path).unwrap();
        let mut page = json!({ "thumbnail": URL });
        localize(&db, &mut page);
        assert_eq!(page["thumbnail"], URL);
    }

    #[test]
    fn the_least_recently_used_go_first() {
        let (dir, db) = setup();
        for (i, at) in [(1, 10), (2, 30), (3, 20)] {
            let url = format!("https://a/{i}");
            save(&db, dir.path(), &url, Ok(vec![1; 10])).unwrap();
            db.thumb_touch(&url, at);
        }
        prune(&db, 2, i64::MAX);
        let left = db.thumb_paths();
        assert!(left.contains_key("https://a/2") && left.contains_key("https://a/3"));
        assert_eq!(files(dir.path()), 2);
        prune(&db, 10, 10); // by bytes: only the newest fits
        assert_eq!(db.thumb_paths().keys().collect::<Vec<_>>(), ["https://a/2"]);
        assert_eq!(files(dir.path()), 1);
    }

    #[test]
    fn clearing_caches_drops_every_copy() {
        let (dir, db) = setup();
        save(&db, dir.path(), URL, Ok(vec![1; 10])).unwrap();
        clear(&db);
        assert!(db.thumb_paths().is_empty());
        assert_eq!(files(dir.path()), 0);
    }
}
