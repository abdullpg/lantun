//! Play, queue, seek and volume.

use super::*;

/// Play a track (from a search result). The UI passes the full item so we can seed the queue
/// with its metadata without another round-trip. `start` (seconds) opens it that far in.
#[tauri::command]
pub async fn play(state: St<'_>, item: SongItem, start: Option<f64>) -> Result<(), String> {
    let state = state.inner().clone();
    state.play_song_at(item, start).await;
    Ok(())
}

#[tauri::command]
pub async fn play_index(state: St<'_>, index: usize, start: Option<f64>) -> Result<(), String> {
    let state = state.inner().clone();
    state.play_index_at(index, start).await;
    Ok(())
}

/// The player view's Song/Video switch: the playing track's other version, same position (#442).
#[tauri::command]
pub async fn switch_version(state: St<'_>) -> Result<(), String> {
    let state = state.inner().clone();
    state.switch_version().await;
    Ok(())
}

/// Remove an upcoming track from the queue (not the one playing). Guests are add-only — blocked
/// inside AppState.
#[tauri::command]
pub async fn remove_from_queue(state: St<'_>, index: usize) -> Result<(), String> {
    state.inner().clone().remove_from_queue(index).await;
    Ok(())
}

/// "Play next" from a ⋯ menu: one track or a whole album/playlist, inserted right after the
/// current song (behind any earlier manual adds). `from` is the album/playlist title, which heads
/// the block in the queue panel.
#[tauri::command]
pub async fn play_next(
    state: St<'_>,
    items: Vec<SongItem>,
    from: Option<String>,
) -> Result<(), String> {
    state.inner().clone().play_next(items, from).await;
    Ok(())
}

/// Drag-to-reorder in the queue panel: move the upcoming track at `from` to `to`. Out-of-range or
/// already-played indices are ignored.
#[tauri::command]
pub async fn move_in_queue(state: St<'_>, from: usize, to: usize) -> Result<(), String> {
    state.inner().clone().move_in_queue(from, to).await;
    Ok(())
}

/// "Add to queue": the tracks go at the back of the "Next in queue" block, so they play after
/// everything already queued by hand and ahead of the playing context (and its radio/filler).
/// `from` heads the block in the queue panel; `continuation` is the source page's next-page token —
/// the rest of a long playlist is walked in in the background.
#[tauri::command]
pub async fn add_to_queue(
    state: St<'_>,
    items: Vec<SongItem>,
    from: Option<String>,
    continuation: Option<String>,
) -> Result<(), String> {
    state.inner().clone().add_to_queue(items, from, continuation).await;
    Ok(())
}

/// Clear every upcoming manually-queued track (the queue panel's "Next in queue" section).
#[tauri::command]
pub async fn clear_queued(state: St<'_>) -> Result<(), String> {
    state.inner().clone().clear_queued().await;
    Ok(())
}

#[tauri::command]
pub async fn next_track(state: St<'_>) -> Result<(), String> {
    state.inner().clone().next_in_queue().await;
    Ok(())
}

#[tauri::command]
pub async fn prev_track(state: St<'_>) -> Result<(), String> {
    state.inner().clone().prev_in_queue().await;
    Ok(())
}

/// The queue panel's "Back to …": put back the queue a click replaced, at the track and position
/// it was left at. Previous does this too, but only from the top of a track; this one is the whole
/// point of the line, so it doesn't rewind first.
#[tauri::command]
pub async fn back_to_previous(state: St<'_>) -> Result<(), String> {
    state.inner().clone().restore_prev_context().await;
    Ok(())
}

#[tauri::command]
pub async fn toggle_shuffle(state: St<'_>) -> Result<(), String> {
    state.inner().clone().toggle_shuffle().await;
    Ok(())
}

/// Set shuffle on the playing queue without cycling: `mode` ∈ "off" | "on" | "dynamic". The page
/// shuffle menu's pick when the queue already plays that page.
#[tauri::command]
pub async fn set_shuffle(state: St<'_>, mode: String) -> Result<(), String> {
    let mode = crate::state::Shuffle::parse(&mode).ok_or("unknown shuffle mode")?;
    state.inner().clone().set_shuffle_mode(mode).await;
    Ok(())
}

/// `mode` ∈ "off" | "all" | "one".
#[tauri::command]
pub async fn set_repeat(state: St<'_>, mode: String) -> Result<(), String> {
    let mode = match mode.as_str() {
        "off" => crate::state::RepeatMode::Off,
        "all" => crate::state::RepeatMode::All,
        "one" => crate::state::RepeatMode::One,
        other => return Err(format!("unknown repeat mode: {other}")),
    };
    state.inner().clone().set_repeat(mode).await;
    Ok(())
}

#[tauri::command]
pub async fn toggle_pause(state: St<'_>) -> Result<(), String> {
    let state = state.inner().clone();
    state.resume_or_toggle().await;
    Ok(())
}

#[tauri::command]
pub async fn seek(state: St<'_>, position: f64) -> Result<(), String> {
    // Routed through AppState so a Listen Together host broadcasts the seek and a guest is blocked.
    state.user_seek(position).await
}

#[tauri::command]
pub async fn set_volume(state: St<'_>, volume: i64) -> Result<(), String> {
    state.player.set_volume(volume).map_err(|e| e.to_string())?;
    if volume > 0 {
        crate::hotkeys::LAST_NONZERO_VOLUME.store(volume, std::sync::atomic::Ordering::Relaxed);
    }
    // There is one volume and there can be two windows (the mini player). Without this the one
    // that didn't move the slider keeps showing the old level and lies about what you're hearing.
    let _ = state.app.emit("volume", volume);
    state.media_set_volume(volume);
    Ok(())
}

/// A fresh position and when it was read (`AppState::playback_clock`). Async, so the read of mpv
/// happens off the main thread.
#[tauri::command]
pub async fn playback_clock(state: St<'_>) -> Result<Option<serde_json::Value>, String> {
    Ok(state.playback_clock())
}

/// Session-only tempo (0.5–2.0), pitch (−12..=12 semitones), and reverb controls.
#[tauri::command]
pub async fn set_playback_params(
    state: St<'_>,
    speed: f64,
    semitones: i32,
    reverb: player::Reverb,
) -> Result<(), String> {
    state.set_playback_params(speed, semitones, reverb).await
}

/// Crossfade held off while the lyric editor is open or /review plays its song (#694). Session
/// only: the crossfade setting is untouched.
#[tauri::command]
pub async fn set_crossfade_hold(state: St<'_>, on: bool) -> Result<(), String> {
    state.set_crossfade_hold(on).await;
    Ok(())
}

#[tauri::command]
pub async fn get_queue(state: St<'_>) -> Result<serde_json::Value, String> {
    Ok(state.queue_snapshot().await)
}

/// The current track, play state, position and duration in one shot. Events are the normal
/// channel; this is for a webview that started after them (the mini player, or the main window
/// on a cold start, where the queue is restored before the UI subscribes).
#[tauri::command]
pub async fn get_playback(state: St<'_>) -> Result<serde_json::Value, String> {
    Ok(state.playback_snapshot().await)
}

/// Play a playlist/album: the given items become the queue (no radio). `start` is the clicked
/// track index; `None`/omitted means "just play it" (random opener when shuffle is on).
/// `source_id` (the page's playlist/album playlist id) makes autoplay continue with that
/// context's radio when the queue runs out. `source_name` (the page title) feeds the queue
/// panel's "Next from" header; `shuffle: true` (page Shuffle buttons) turns shuffle on for
/// this queue — pass the items in their real order, the backend shuffles. `continuation` is the
/// page's next-page token when it has one: pass the tracks that are loaded and the backend walks
/// the rest into the queue in the background, so playback starts on page 1. `dynamic` is the page
/// shuffle menu's pick: `true` starts dynamic shuffle (shuffle implied), `false` plain shuffle even
/// when a sticky dynamic shuffle would carry over; omitted leaves it to the sticky rule.
#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn play_playlist(
    state: St<'_>,
    items: Vec<SongItem>,
    start: Option<usize>,
    source_id: Option<String>,
    source_name: Option<String>,
    shuffle: Option<bool>,
    continuation: Option<String>,
    dynamic: Option<bool>,
) -> Result<(), String> {
    let state = state.inner().clone();
    state
        .play_tracks(
            items,
            start,
            source_id,
            source_name,
            shuffle.unwrap_or(false),
            continuation,
            dynamic,
        )
        .await;
    Ok(())
}

/// Start a radio seeded on a song, artist, album or playlist (context/08). `kind` is
/// `song` | `artist` | `album` | `playlist`; `id` is the videoId (song) or browseId/playlistId
/// (everything else) — the backend resolves it to a radio playlist. `name` titles the queue.
///
/// Starting a song radio on the track that's already playing keeps it playing and replaces only
/// what comes after it; every other case replaces the queue.
#[tauri::command]
pub async fn start_radio(
    state: St<'_>,
    kind: String,
    id: String,
    name: Option<String>,
    start: Option<f64>,
) -> Result<(), String> {
    let state = state.inner().clone();
    state.start_radio(&kind, &id, name, start).await
}
