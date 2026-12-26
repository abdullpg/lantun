//! Listening stats and the recap.

use super::*;

/// videoId → how many times it was ever played. Feeds the "Your plays" track column and the
/// playlist page's "Most played" sort, which share it so the sort and the numbers beside it agree;
/// a track the map doesn't mention has never been played.
#[tauri::command]
pub fn play_counts(state: St<'_>) -> std::collections::HashMap<String, i64> {
    state.db.play_counts(0).into_iter().collect()
}

/// The stats page (#396): everything heard since `since` (unix secs, 0 for all time), up to `until`
/// or now. The page picks the window, because the calendar it is drawn against is the webview's.
/// The Recap passes `until`, since in January it looks back at a year that has ended, and asks for
/// more top songs (`top`, at most 100) to save as a playlist.
#[tauri::command]
pub fn listening_stats(
    state: St<'_>,
    since: i64,
    until: Option<i64>,
    top: Option<usize>,
) -> crate::stats::Stats {
    let now = until.map_or(now_secs(), |u| u.clamp(0, now_secs()));
    let since = since.clamp(0, now);
    let raw = state.db.listening(since, now);
    let all_time = !matches!(raw.first_at, Some(first) if since > first);
    let top = top.unwrap_or(crate::stats::TOP_SONGS).min(100);
    let mut stats = crate::stats::shape(raw, all_time, top);
    for t in &mut stats.top_songs {
        t.song = shed_queue_context(std::mem::take(&mut t.song));
        if t.song.year.is_none() {
            t.song.year = state.db.release_year(&t.song.video_id, t.song.album_id.as_deref());
        }
    }
    if let Some(f) = &mut stats.first_song {
        f.song = shed_queue_context(std::mem::take(&mut f.song));
    }
    stats
}

/// The Recap's listening clock: the three songs played most in `[since, until)` at a local hour
/// from `from` up to `to` (round past midnight when `from` is the larger).
#[tauri::command]
pub fn recap_hour_songs(
    state: St<'_>,
    since: i64,
    until: i64,
    from: i64,
    to: i64,
) -> Vec<crate::stats::TopSong> {
    let rows = state.db.hour_songs(since, until.min(now_secs()), from, to);
    let mut songs = crate::stats::hour_songs(rows, 3);
    for t in &mut songs {
        t.song = shed_queue_context(std::mem::take(&mut t.song));
    }
    songs
}

/// Home's "Around this time": see `Db::songs_for_hour`.
#[tauri::command]
pub fn songs_for_hour(state: St<'_>) -> Vec<SongItem> {
    state
        .db
        .songs_for_hour(now_secs(), 12)
        .iter()
        .filter_map(|json| serde_json::from_str::<SongItem>(json).ok())
        .map(shed_queue_context)
        .collect()
}

#[derive(serde::Serialize)]
pub struct ArtistListens {
    plays: i64,
    secs: i64,
    top: Vec<(SongItem, i64)>,
}

/// "You and this artist" on the artist page: see `Db::artist_listens`.
#[tauri::command]
pub fn artist_listens(state: St<'_>, artist_id: String) -> ArtistListens {
    let (plays, secs, rows) = state.db.artist_listens(&artist_id, 3);
    let top = rows
        .into_iter()
        .filter_map(|(json, n)| Some((shed_queue_context(serde_json::from_str(&json).ok()?), n)))
        .collect();
    ArtistListens { plays, secs, top }
}

/// The Recap's day-by-day grid for its song of the year: plays of `video_id` per local day in
/// `[since, until)`.
#[tauri::command]
pub fn recap_song_days(
    state: St<'_>,
    video_id: String,
    since: i64,
    until: i64,
) -> Vec<(String, i64)> {
    state.db.song_days(&video_id, since, until.min(now_secs()))
}

/// Home's Familiar Artists and the community shelf's seed (#497): the `limit` most played artists
/// of all time, on the stats page's counts.
#[tauri::command]
pub fn top_artists(state: St<'_>, limit: usize) -> Vec<crate::stats::TopArtist> {
    crate::stats::top_artists(state.db.listened_songs(0, now_secs()), limit)
}

/// "Clear listening history" on the stats page. On Repeat empties too: it is built from the same
/// plays.
#[tauri::command]
pub fn clear_listening_history(state: St<'_>) {
    state.db.clear_listens();
}

/// The On Repeat track list: most-played first, over the trailing window. Rows whose stored JSON
/// no longer parses (a `SongItem` shape change) are dropped rather than failing the whole page.
pub(super) fn on_repeat_songs(state: &Arc<AppState>) -> Vec<SongItem> {
    let since = now_secs() - ON_REPEAT_WINDOW_SECS;
    state
        .db
        .top_plays(since, ON_REPEAT_LIMIT)
        .into_iter()
        .filter_map(|(json, _plays)| serde_json::from_str(&json).ok())
        .map(shed_queue_context)
        .collect()
}

pub(super) fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// The Recap's share card: a PNG the page drew, sent as the raw request body. Only a PNG: this
/// writes wherever the user points the dialog, so it never writes anything else.
pub(super) fn recap_png(request: &tauri::ipc::Request<'_>) -> Result<Vec<u8>, String> {
    match request.body() {
        tauri::ipc::InvokeBody::Raw(bytes) if bytes.starts_with(b"\x89PNG\r\n\x1a\n") => {
            Ok(bytes.clone())
        }
        _ => Err("not a png".into()),
    }
}

/// Save the Recap's share card wherever the user picks, named by `x-file-name`. `false` when the
/// dialog was cancelled. The dialog opens here, as for `save_synced_lyrics`, so the page never
/// hands over a path to write to.
#[tauri::command]
pub async fn save_recap_card(
    app: tauri::AppHandle,
    window: tauri::Window,
    request: tauri::ipc::Request<'_>,
) -> Result<bool, String> {
    use tauri_plugin_dialog::DialogExt;

    let png = recap_png(&request)?;
    let name = request
        .headers()
        .get("x-file-name")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| urlencoding::decode(v).ok())
        .map_or_else(|| "limusic-recap.png".to_owned(), |v| v.into_owned());
    let dialog =
        app.dialog().file().set_parent(&window).add_filter("PNG", &["png"]).set_file_name(name);
    let Some(file) = dialog.blocking_save_file() else { return Ok(false) };
    let path = file.into_path().map_err(|e| e.to_string())?;
    std::fs::write(path, png).map_err(|e| e.to_string())?;
    Ok(true)
}

/// The Recap's share card onto the clipboard as an image, for pasting into a chat.
#[tauri::command]
pub async fn copy_recap_card(
    app: tauri::AppHandle,
    request: tauri::ipc::Request<'_>,
) -> Result<(), String> {
    use tauri_plugin_clipboard_manager::ClipboardExt;

    let png = recap_png(&request)?;
    let image = tauri::image::Image::from_bytes(&png).map_err(|e| e.to_string())?;
    app.clipboard().write_image(&image).map_err(|e| e.to_string())
}
