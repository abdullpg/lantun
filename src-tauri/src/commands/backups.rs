//! Backup and restore, diagnostics and the UI log.

use super::*;

// --- Backup and restore (backup.rs) ----------------------------------------------------------

/// SPA's to translate.
#[tauri::command]
pub async fn backup_export(
    app: tauri::AppHandle,
    window: tauri::Window,
    state: St<'_>,
    kinds: Vec<String>,
    web: String,
    name: String,
    filter: String,
) -> Result<bool, String> {
    use tauri_plugin_dialog::DialogExt;

    let web: std::collections::BTreeMap<String, String> =
        serde_json::from_str(&web).map_err(|_| "unreadable".to_owned())?;
    // On the window, like `save_synced_lyrics`: on Windows a dialog with no owner opens behind.
    let dialog =
        app.dialog().file().set_parent(&window).add_filter(&filter, &["json"]).set_file_name(&name);
    let Some(file) = dialog.blocking_save_file() else {
        return Ok(false);
    };
    let path = file.into_path().map_err(|e| e.to_string())?;
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let backup = crate::backup::export(&db, &kinds, web)?;
        crate::backup::write_file(&path, &backup, true)
    })
    .await
    .map_err(|e| e.to_string())??;
    Ok(true)
}

/// What the export picker offers: every section with the count it would carry right now.
#[tauri::command]
pub async fn backup_live(state: St<'_>, web: String) -> Result<crate::backup::Manifest, String> {
    let web: std::collections::BTreeMap<String, String> =
        serde_json::from_str(&web).map_err(|_| "unreadable".to_owned())?;
    crate::backup::manifest(&state.db, web)
}

/// What a chosen file holds, and nothing else: no write happens until `backup_restore`.
#[tauri::command]
pub async fn backup_manifest(path: String) -> Result<crate::backup::Manifest, String> {
    let text = std::fs::read_to_string(&path).map_err(|_| "unreadable".to_owned())?;
    crate::backup::read_manifest(&text)
}

/// Put the ticked sections back, and answer the webview preferences to write when Settings was one
/// of them. Most of what a restore lands is read once, at startup: the cookie and identity, the
/// scrobbler's key, the Discord card, the scrobble rules, the Shortcuts, autostart, the Listen
/// Together options and the proxy. The dialog starts Limusic again afterwards, so all of them read
/// the restored rows instead of this session trying to re-read each one in place.
#[tauri::command]
pub async fn backup_restore(
    state: St<'_>,
    automatic: State<'_, Arc<crate::auto_backup::AutoBackup>>,
    path: String,
    kinds: Vec<String>,
) -> Result<crate::backup::Restored, String> {
    let db = state.db.clone();
    let automatic = automatic.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let text = std::fs::read_to_string(&path).map_err(|_| "unreadable".to_owned())?;
        let backup = crate::backup::parse(&text)?;
        automatic.restore(&db, &backup, &kinds)
    })
    .await
    .map_err(|e| e.to_string())?
}

// --- Diagnostics ----------------------------------------------------------------------------

/// The bug-report blob for Settings ▸ About: environment header plus the redacted tail of
/// `limusic.log`. See `crate::diagnostics`.
#[tauri::command]
pub fn diagnostics(app: tauri::AppHandle, state: St<'_>) -> String {
    crate::diagnostics::report(&app, &state.db)
}

/// The environment block on its own, for prefilling the bug form's `system` field. GitHub's query
/// parameters only reach `input` and `textarea` fields, so this is how the app tells us what it is
/// running on without the user typing it.
#[tauri::command]
pub fn diagnostics_summary(app: tauri::AppHandle, state: St<'_>) -> String {
    crate::diagnostics::summary(&app, &state.db)
}

/// The same text written to a path the user picked in a save dialog, for attaching to an issue
/// when it is too long to paste comfortably.
#[tauri::command]
pub fn save_diagnostics(app: tauri::AppHandle, state: St<'_>, path: String) -> Result<(), String> {
    std::fs::write(&path, crate::diagnostics::report(&app, &state.db)).map_err(|e| e.to_string())
}

/// The webview's own errors, into the same log file as everything else. Without this a blank
/// screen or a rejected `invoke` leaves no trace at all in the log a user hands over.
#[tauri::command]
pub fn log_ui(level: String, message: String) {
    // Bounded: a throwing `$effect` re-fires every frame, and the file has no size cap.
    let message: String = message.chars().take(2000).collect();
    match level.as_str() {
        "info" => tracing::info!(target: "ui", "{message}"),
        "warn" => tracing::warn!(target: "ui", "{message}"),
        _ => tracing::error!(target: "ui", "{message}"),
    }
}
