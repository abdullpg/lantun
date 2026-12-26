//! Device link and Listen Together.

use super::*;

// --- Device link (crate::devicelink) -------------------------------------------------------

#[tauri::command]
pub async fn link_state(state: St<'_>) -> Result<serde_json::Value, String> {
    Ok(state.link.snapshot())
}

/// "Link a phone" / "New code": make the link if there is none and ask the server for a code.
#[tauri::command]
pub async fn link_start_pairing(state: St<'_>) -> Result<(), String> {
    state.link.start_pairing();
    Ok(())
}

#[tauri::command]
pub async fn link_cancel_pairing(state: St<'_>) -> Result<(), String> {
    state.link.cancel_pairing();
    Ok(())
}

#[tauri::command]
pub async fn link_unlink(state: St<'_>, device_id: String) -> Result<(), String> {
    state.link.unlink(&device_id);
    Ok(())
}

#[tauri::command]
pub async fn link_forget(state: St<'_>) -> Result<(), String> {
    state.link.forget();
    Ok(())
}

/// "Share history and searches" with a linked device: the prompt's answer or its switch.
#[tauri::command]
pub async fn link_set_sharing(state: St<'_>, device_id: String, on: bool) -> Result<(), String> {
    state.link.sync_set_sharing(&device_id, on);
    Ok(())
}

/// Appearance's "Match my other devices".
#[tauri::command]
pub async fn link_set_match_theme(state: St<'_>, on: bool) -> Result<(), String> {
    state.link.sync_set_match_theme(on);
    Ok(())
}

/// Recent searches as the UI holds them (`{items, removed, cleared_at_ms}`), on every change.
#[tauri::command]
pub async fn link_sync_searches(state: St<'_>, searches: serde_json::Value) -> Result<(), String> {
    state.link.sync_searches_changed(searches);
    Ok(())
}

/// The look as the UI shows it; `user` when the user changed it here.
#[tauri::command]
pub async fn link_sync_look(
    state: St<'_>,
    look: serde_json::Value,
    user: bool,
) -> Result<(), String> {
    state.link.sync_look_changed(look, user);
    Ok(())
}

#[tauri::command]
pub async fn link_continue_here(state: St<'_>) -> Result<(), String> {
    state.inner().clone().link_continue_here().await;
    Ok(())
}

/// The device picker: play on a linked device, or on this desktop when `device_id` is empty.
#[tauri::command]
pub async fn link_play_on(state: St<'_>, device_id: String) -> Result<(), String> {
    state.inner().clone().link_play_on(device_id).await;
    Ok(())
}

// --- Listen Together (context/19) ----------------------------------------------------------

/// Current client-side LT state (status, role, room, participants, pending joins, suggestions).
#[tauri::command]
pub async fn lt_get_state(state: St<'_>) -> Result<serde_json::Value, String> {
    Ok(state.lt.snapshot().await)
}

/// Set + persist the sync server URL (e.g. the Tailscale Funnel `wss://…` address).
#[tauri::command]
pub async fn lt_set_server_url(state: St<'_>, url: String) -> Result<(), String> {
    let url = url.trim().to_string();
    state.db.set_setting("lt_server_url", &url);
    state.lt.set_server_url(url).await;
    Ok(())
}

/// Host: let people in without asking. Persisted, so it holds for every room this user hosts.
#[tauri::command]
pub async fn lt_set_auto_admit(state: St<'_>, on: bool) -> Result<(), String> {
    state.db.set_setting("lt_auto_admit", if on { "1" } else { "0" });
    state.lt.set_auto_admit(on).await;
    Ok(())
}

/// Host: let guests play, pause, skip, seek and edit the queue (#603). Persisted like auto-admit.
#[tauri::command]
pub async fn lt_set_allow_guests(state: St<'_>, on: bool) -> Result<(), String> {
    state.db.set_setting("lt_guest_control", if on { "1" } else { "0" });
    state.lt.set_allow_guests(on).await;
    Ok(())
}

#[tauri::command]
pub async fn lt_create_room(state: St<'_>, username: String) -> Result<(), String> {
    state.lt.create_room(username).await;
    Ok(())
}

#[tauri::command]
pub async fn lt_join_room(state: St<'_>, code: String, username: String) -> Result<(), String> {
    state.lt.join_room(code, username).await;
    Ok(())
}

#[tauri::command]
pub async fn lt_leave(state: St<'_>) -> Result<(), String> {
    state.lt.leave().await;
    Ok(())
}

#[tauri::command]
pub async fn lt_approve_join(state: St<'_>, user_id: String) -> Result<(), String> {
    state.lt.approve_join(user_id).await;
    Ok(())
}

#[tauri::command]
pub async fn lt_reject_join(state: St<'_>, user_id: String) -> Result<(), String> {
    state.lt.reject_join(user_id).await;
    Ok(())
}

#[tauri::command]
pub async fn lt_kick(state: St<'_>, user_id: String) -> Result<(), String> {
    state.lt.kick(user_id).await;
    Ok(())
}

#[tauri::command]
pub async fn lt_transfer_host(state: St<'_>, user_id: String) -> Result<(), String> {
    state.lt.transfer_host(user_id).await;
    Ok(())
}

/// Guest: send a track to the session queue (auto-approved by the host client, which stamps
/// who added it).
#[tauri::command]
pub async fn lt_suggest(state: St<'_>, item: SongItem) -> Result<(), String> {
    state.lt.suggest(crate::state::song_to_track(&item)).await;
    Ok(())
}

/// Host: approve a suggestion — add it to the real queue and notify the suggester. (Unused since
/// guest adds auto-approve, kept for a future "require approval" setting.)
#[tauri::command]
pub async fn lt_approve_suggestion(state: St<'_>, id: String) -> Result<(), String> {
    if let Some(track) = state.lt.approve_suggestion(id).await {
        state.inner().clone().lt_enqueue_track(track).await;
    }
    Ok(())
}

#[tauri::command]
pub async fn lt_reject_suggestion(state: St<'_>, id: String) -> Result<(), String> {
    state.lt.reject_suggestion(id).await;
    Ok(())
}

/// Guest: force a re-sync with the room (drift correction).
#[tauri::command]
pub async fn lt_request_sync(state: St<'_>) -> Result<(), String> {
    state.lt.request_sync().await;
    Ok(())
}
