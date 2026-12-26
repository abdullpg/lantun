//! Importing from Spotify.

use super::*;

// --- Spotify import (spotify.rs, import.rs, #375) ----------------------------------------------
//
// Errors from these are short codes (`private`, `busy`, `rate_limited`, ...) that the UI words in
// the user's language; anything else is a network error passed through as text.

/// Read a pasted Spotify link, or a file picked from disk (the data export zip, one of its JSON
/// files, or a CSV). Answers what it holds; the tracks stay here until `import_start`.
#[tauri::command]
pub async fn import_read(
    link: Option<String>,
    path: Option<String>,
) -> Result<crate::import::Preview, String> {
    if let Some(link) = link {
        return crate::import::read_link(&link).await;
    }
    let path = path.ok_or("nothing_read")?;
    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    crate::import::read_file(&bytes, &path)
}

/// A file dropped on the window. A webview drop has the bytes but no path, so they come over as
/// the raw request body, with the name in `x-file-name` (percent-encoded: headers are ASCII).
#[tauri::command]
pub async fn import_read_file(
    request: tauri::ipc::Request<'_>,
) -> Result<crate::import::Preview, String> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err("unreadable".into());
    };
    let name = request
        .headers()
        .get("x-file-name")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| urlencoding::decode(v).ok())
        .map(|v| v.into_owned())
        .unwrap_or_default();
    crate::import::read_file(bytes, &name)
}

/// Start matching the lists picked out of the last read (their indices in its preview).
#[tauri::command]
pub async fn import_start(
    state: St<'_>,
    lists: Vec<usize>,
) -> Result<crate::import::Snapshot, String> {
    crate::import::start(&state, lists)
}

#[tauri::command]
pub async fn import_status() -> Result<Option<crate::import::Snapshot>, String> {
    Ok(crate::import::status())
}

/// The rows of one tier, for the review step.
#[tauri::command]
pub async fn import_rows(
    tier: crate::import::Tier,
) -> Result<Vec<crate::import::ReviewRow>, String> {
    Ok(crate::import::rows(tier))
}

/// The user's pick for one row; `None` leaves the track out.
#[tauri::command]
pub async fn import_pick(
    state: St<'_>,
    key: String,
    song: Option<SongItem>,
) -> Result<crate::import::Snapshot, String> {
    crate::import::pick(&state, &key, song)
}

#[tauri::command]
pub async fn import_create(
    state: St<'_>,
    options: crate::import::CreateOptions,
) -> Result<(), String> {
    crate::import::create(&state, options)
}

/// Stop a running import, or put away a finished one.
#[tauri::command]
pub async fn import_cancel(state: St<'_>) -> Result<(), String> {
    crate::import::cancel(&state);
    Ok(())
}

/// The Spotify link a playlist was imported from, when it was imported from one, and whether it
/// updates by itself.
#[tauri::command]
pub async fn import_source(
    state: St<'_>,
    playlist_id: String,
) -> Result<Option<crate::import::SourceInfo>, String> {
    Ok(crate::import::source_info(&state, &playlist_id))
}

/// Keep a playlist imported from a link up to date with Spotify on its own, or stop.
#[tauri::command]
pub async fn import_set_auto(state: St<'_>, playlist_id: String, on: bool) -> Result<(), String> {
    crate::import::set_auto(&state, &playlist_id, on)
}

/// "Update from Spotify": re-read the playlist's link and apply what changed.
#[tauri::command]
pub async fn import_update(
    state: St<'_>,
    playlist_id: String,
) -> Result<crate::import::Snapshot, String> {
    crate::import::update(&state, playlist_id).await
}

/// What a Spotify track, album or artist link is on YouTube Music.
#[tauri::command]
pub async fn import_resolve(
    state: St<'_>,
    link: String,
) -> Result<crate::import::Resolved, String> {
    crate::import::resolve(&state, &link).await
}
