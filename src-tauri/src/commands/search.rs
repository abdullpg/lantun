//! Search and the home page.

use super::*;

/// `record_history`: true only for a query the user submitted. A typeahead preview passes false and
/// goes out unauthenticated, so half-typed prefixes never reach the account's search history (#203).
#[tauri::command]
pub async fn search(
    state: St<'_>,
    query: String,
    record_history: bool,
) -> Result<Vec<SongItem>, String> {
    let client = state.clients.get(innertube::METADATA_CLIENT).ok_or("metadata client missing")?;
    let result =
        state.it.search_songs(client, &query, record_history).await.map_err(|e| e.to_string())?;
    Ok(result.items)
}

/// The search box with no network: only songs whose audio is on this machine.
#[tauri::command]
pub async fn search_offline(state: St<'_>, query: String) -> Result<Vec<SongItem>, String> {
    Ok(crate::offline::search(&state.db, &query))
}

/// A song as another catalogue lists it. Nothing is streamed from there: the app plays its own
/// match, and `url` opens the service's page.
#[derive(serde::Serialize, Debug, PartialEq)]
pub struct CatalogHit {
    /// `deezer` or `apple`.
    source: &'static str,
    title: String,
    artists: String,
    duration_secs: Option<u64>,
    cover: Option<String>,
    url: String,
}

fn catalog_hits(source: &'static str, answer: &serde_json::Value) -> Vec<CatalogHit> {
    let (list, title, artist, cover, url, length, per_sec) = match source {
        "deezer" => {
            ("data", "/title", "/artist/name", "/album/cover_small", "/link", "/duration", 1)
        }
        _ => (
            "results",
            "/trackName",
            "/artistName",
            "/artworkUrl100",
            "/trackViewUrl",
            "/trackTimeMillis",
            1000,
        ),
    };
    let text = |row: &serde_json::Value, at: &str| {
        row.pointer(at).and_then(|v| v.as_str()).map(str::to_owned)
    };
    answer[list]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|row| {
            Some(CatalogHit {
                source,
                title: text(row, title)?,
                artists: text(row, artist)?,
                duration_secs: row.pointer(length).and_then(|v| v.as_u64()).map(|d| d / per_sec),
                cover: text(row, cover).filter(|u| u.starts_with("https://")),
                // Only a web page: this is handed to the browser.
                url: text(row, url).filter(|u| u.starts_with("https://"))?,
            })
        })
        .collect()
}

/// Deezer's and Apple's public search, both free and without a key. One that fails is left out.
#[tauri::command]
pub async fn search_catalogs(state: St<'_>, query: String) -> Result<Vec<CatalogHit>, String> {
    if state.db.get_setting("offline_mode").as_deref() == Some("true") {
        return Ok(Vec::new());
    }
    let ask = |source: &'static str, url: &'static str, query: Vec<(&'static str, String)>| async move {
        let answer: Result<serde_json::Value, reqwest::Error> = async {
            crate::http::client()
                .get(url)
                .query(&query)
                .timeout(std::time::Duration::from_secs(6))
                .send()
                .await?
                .error_for_status()?
                .json()
                .await
        }
        .await;
        answer.map(|a| catalog_hits(source, &a)).unwrap_or_default()
    };
    let (deezer, apple) = tokio::join!(
        ask(
            "deezer",
            "https://api.deezer.com/search",
            vec![("q", query.clone()), ("limit", "8".into())]
        ),
        ask(
            "apple",
            "https://itunes.apple.com/search",
            vec![("term", query.clone()), ("entity", "song".into()), ("limit", "8".into())]
        ),
    );
    // The same song listed twice plays the same match: the first listing stays.
    let mut seen = std::collections::HashSet::new();
    Ok(deezer
        .into_iter()
        .chain(apple)
        .filter(|h| seen.insert((h.title.to_lowercase(), h.artists.to_lowercase())))
        .collect())
}

#[cfg(test)]
mod catalog_tests {
    use super::*;

    #[test]
    fn both_catalogues_read_into_one_shape() {
        let deezer = serde_json::json!({"data":[{"title":"A","artist":{"name":"B"},"duration":200,
            "link":"https://www.deezer.com/track/1","album":{"cover_small":"https://x/c.jpg"}}]});
        let apple = serde_json::json!({"results":[{"trackName":"A","artistName":"B",
            "trackTimeMillis":200900,"trackViewUrl":"https://music.apple.com/1"},
            {"trackName":"no link","artistName":"B"}]});
        let d = catalog_hits("deezer", &deezer);
        let a = catalog_hits("apple", &apple);
        assert_eq!((d[0].duration_secs, a[0].duration_secs, a.len()), (Some(200), Some(200), 1));
        assert_eq!(d[0].cover.as_deref(), Some("https://x/c.jpg"));
    }
}

/// Songs whose cached lyrics hold the query. `playable_only` for when there is no network.
#[tauri::command]
pub async fn search_lyrics(
    state: St<'_>,
    query: String,
    playable_only: bool,
) -> Result<Vec<crate::offline::LyricHit>, String> {
    Ok(crate::offline::lyric_hits(&state.db, &query, playable_only))
}

/// Search video uploads only: the Videos shelf and its "Show more" page (#209, #266). Never
/// records history, the page's other searches already did.
#[tauri::command]
pub async fn search_videos(state: St<'_>, query: String) -> Result<Vec<SongItem>, String> {
    let client = metadata_client(&state)?;
    let result = state.it.search_videos(client, &query).await.map_err(|e| e.to_string())?;
    Ok(result.items)
}

/// One song or video by id, for a pasted YouTube link (#441). `/next` is the one call that answers
/// with the id's own title, artists and art; the seed comes back as one of its rows.
#[tauri::command]
pub async fn song(state: St<'_>, video_id: String) -> Result<SongItem, String> {
    let client = metadata_client(&state)?;
    let next = state.it.next(client, Some(&video_id), None).await.map_err(|e| e.to_string())?;
    next.items.into_iter().find(|i| i.video_id == video_id).ok_or_else(|| "not_found".into())
}

/// Unfiltered search → categorized sections for the search page. `record_history` as in [`search`].
#[tauri::command]
pub async fn search_all(
    state: St<'_>,
    query: String,
    record_history: bool,
) -> Result<SearchResults, String> {
    // Offline Mode asks nothing; the page then searches this machine (`search_offline`).
    if state.db.get_setting("offline_mode").as_deref() == Some("true") {
        return Err("offline".into());
    }
    let client = metadata_client(&state)?;
    // Quick to fail once the network is known gone: the page answers from this machine instead.
    crate::snapshot::reach_if_up(async {
        state.it.search_all(client, &query, record_history).await.map_err(|e| e.to_string())
    })
    .await
}

/// Typeahead completions + a few matching rows, signed in (see `InnerTube::search_suggestions`).
#[tauri::command]
pub async fn search_suggestions(state: St<'_>, query: String) -> Result<SearchSuggestions, String> {
    let client = metadata_client(&state)?;
    crate::snapshot::reach_if_up(async {
        state.it.search_suggestions(client, &query).await.map_err(|e| e.to_string())
    })
    .await
}

/// Filtered "Show more" search for one category (albums / artists / playlists).
#[tauri::command]
pub async fn search_cards(
    state: St<'_>,
    query: String,
    category: String,
) -> Result<Vec<BrowseItem>, String> {
    let client = metadata_client(&state)?;
    state.it.search_cards(client, &query, &category).await.map_err(|e| e.to_string())
}

// --- browse / library (context/08) ---------------------------------------------------------

pub(super) fn to_value(v: impl serde::Serialize) -> Result<serde_json::Value, String> {
    serde_json::to_value(v).map_err(|e| e.to_string())
}

pub(super) fn metadata_client(state: &Arc<AppState>) -> Result<&innertube::YouTubeClient, String> {
    state.clients.get(innertube::METADATA_CLIENT).ok_or_else(|| "metadata client missing".into())
}

#[tauri::command]
pub async fn get_home(state: St<'_>, params: Option<String>) -> Result<serde_json::Value, String> {
    let s = state.inner().clone();
    let name = format!("home:{}", params.as_deref().unwrap_or(""));
    crate::snapshot::serve(&state.db, &name, async move {
        s.it.home(metadata_client(&s)?, params.as_deref()).await.map_err(|e| e.to_string())
    })
    .await
}

/// Home's Live section (#424): broadcasts on air from official artist channels, most watched
/// first. YouTube curates no such list (its Live hub is gaming, news and sports, the Music hub
/// only recordings, and YouTube Music's search marks nothing as live), so this is a few music
/// searches with YouTube's Live filter. Only rows with the official-artist badge survive: the rest
/// were mostly re-uploads of the same few streams by unrelated channels. Cached for an hour, so
/// home costs at most three searches an hour however often it is opened.
#[tauri::command]
pub async fn get_live_now(state: St<'_>) -> Result<Vec<BrowseItem>, String> {
    use std::time::{Duration, Instant};
    static CACHE: std::sync::Mutex<Option<(Instant, Vec<BrowseItem>)>> =
        std::sync::Mutex::new(None);
    const TTL: Duration = Duration::from_secs(60 * 60);
    if let Some((at, items)) = CACHE.lock().unwrap().as_ref() {
        if at.elapsed() < TTL {
            return Ok(items.clone());
        }
    }
    let client = state.clients.get("WEB").ok_or("WEB client missing")?;
    let searches = LIVE_QUERIES.iter().map(|q| state.it.live_now(client, q));
    let results = futures_util::future::join_all(searches).await;
    if results.iter().all(Result::is_err) {
        let first = results.into_iter().find_map(Result::err);
        return Err(first.map(|e| e.to_string()).unwrap_or_default());
    }
    let items = pick_live(results.into_iter().flatten().flatten().collect());
    *CACHE.lock().unwrap() = Some((Instant::now(), items.clone()));
    Ok(items)
}

/// What `get_live_now` asks for. Broad on purpose: each brings a different handful of official
/// channels (labels' radio streams, Lofi Girl and its kin, the jazz café channels).
pub(super) const LIVE_QUERIES: [&str; 3] = ["music radio", "lofi", "jazz"];
pub(super) const LIVE_MAX: usize = 12;

/// Official channels only, one card per stream (the same broadcast turns up under two queries, and
/// a label runs one title on several of its channels), at most three per channel (Lofi Girl alone
/// has eight on air at once), most watched first.
pub(super) fn pick_live(mut all: Vec<innertube::LiveVideo>) -> Vec<BrowseItem> {
    const PER_CHANNEL: usize = 3;
    all.retain(|l| l.official);
    all.sort_by_key(|l| std::cmp::Reverse(l.watching));
    let (mut ids, mut titles) =
        (std::collections::HashSet::new(), std::collections::HashSet::new());
    let mut per_channel = std::collections::HashMap::<Option<String>, usize>::new();
    all.into_iter()
        .filter(|l| ids.insert(l.item.id.clone()) && titles.insert(l.item.title.to_lowercase()))
        .filter(|l| {
            let n = per_channel.entry(l.item.subtitle.clone()).or_default();
            *n += 1;
            *n <= PER_CHANNEL
        })
        .map(|l| l.item)
        .take(LIVE_MAX)
        .collect()
}

#[tauri::command]
pub async fn get_home_more(state: St<'_>, token: String) -> Result<serde_json::Value, String> {
    let s = state.inner().clone();
    crate::snapshot::serve(&state.db, &format!("home_more:{token}"), async move {
        s.it.home_continuation(metadata_client(&s)?, &token).await.map_err(|e| e.to_string())
    })
    .await
}

/// Whether YouTube Music answers at all, for the UI's offline retries (#483): it asks this until
/// the answer is yes and only then reloads the page, so a dead connection doesn't flash skeletons
/// on every try. Any status counts, only getting no reply means the network is still down.
#[tauri::command]
pub async fn network_reachable() -> bool {
    crate::http::network_reachable().await
}
