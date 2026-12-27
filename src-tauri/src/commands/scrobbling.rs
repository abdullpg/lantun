//! Last.fm and ListenBrainz.

use super::*;

// --- Last.fm scrobbling ---------------------------------------------------------------------

/// Start the browser auth flow. Returns once the authorize page is open; the outcome (session
/// stored, or an error) arrives via the `lastfm-state` event.
#[tauri::command]
pub async fn lastfm_connect(state: St<'_>) -> Result<(), String> {
    crate::lastfm::connect(state.inner().clone()).await
}

/// The API key and secret typed in the Scrobbling tab. `Err("bad-keys")` when they are not 32 hex
/// digits each.
#[tauri::command]
pub async fn lastfm_set_keys(key: String, secret: String) -> Result<(), String> {
    crate::lastfm::set_keys(&key, &secret)
}

#[tauri::command]
pub async fn lastfm_disconnect(state: St<'_>) -> Result<(), String> {
    crate::lastfm::disconnect(&state);
    Ok(())
}

/// `{ connected, username }` from the persisted session — seeds the titlebar button on mount.
#[tauri::command]
pub async fn lastfm_status(state: St<'_>) -> Result<serde_json::Value, String> {
    Ok(crate::lastfm::status(&state))
}

/// Avatar and counts for the Scrobbling tab's account card. One Last.fm call per tab open.
#[tauri::command]
pub async fn lastfm_profile(state: St<'_>) -> Result<Option<crate::lastfm::Profile>, String> {
    Ok(crate::lastfm::profile(&state).await)
}

/// What `track` would scrobble as under `config` (the Scrobbling tab's unsaved state, as JSON).
/// The tab's preview, computed by the same function the scrobbler sends from, so a pattern the
/// Rust regex engine reads differently from JavaScript's can't make the preview lie.
#[tauri::command]
pub async fn lastfm_preview(
    config: String,
    track: crate::lastfm::Track,
) -> crate::lastfm::Resolved {
    crate::lastfm::resolve(&track, &crate::lastfm::ScrobbleConfig::parse(&config))
}

// --- ListenBrainz scrobbling ------------------------------------------------------------------

// Same scrobbling settings as Last.fm (the shared `lastfm_config` blob); only the account
// differs: a user token pasted from ListenBrainz settings, validated before it is stored.

/// Validate `token` against ListenBrainz and store it. Returns the error rather than emitting
/// it: a pasted token is validated synchronously, unlike Last.fm's browser round-trip.
#[tauri::command]
pub async fn listenbrainz_connect(
    state: St<'_>,
    token: String,
    url: Option<String>,
) -> Result<(), String> {
    crate::listenbrainz::connect(state.inner().clone(), token, url.unwrap_or_default()).await
}

#[tauri::command]
pub async fn listenbrainz_disconnect(state: St<'_>) -> Result<(), String> {
    crate::listenbrainz::disconnect(&state);
    Ok(())
}

/// `{ connected, username }` from the persisted token — seeds the Scrobbling tab on mount.
#[tauri::command]
pub async fn listenbrainz_status(state: St<'_>) -> Result<serde_json::Value, String> {
    Ok(crate::listenbrainz::status(&state))
}

/// Listen count for the Scrobbling tab's account card. One ListenBrainz call per tab open.
#[tauri::command]
pub async fn listenbrainz_profile(
    state: St<'_>,
) -> Result<Option<crate::listenbrainz::Profile>, String> {
    Ok(crate::listenbrainz::profile(&state).await)
}
