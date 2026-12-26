//! Karaoke and its models.

use super::*;

/// Vocal reduction. Session-only on purpose, never persisted, resets on restart like tempo/pitch.
#[tauri::command]
pub async fn set_karaoke(
    state: St<'_>,
    models: State<'_, Arc<crate::karaoke_model::ModelManager>>,
    engine: State<'_, Arc<crate::karaoke::KaraokeEngine>>,
    enabled: bool,
) -> Result<(), String> {
    // TODO(model-select)
    let selected = engine.model();
    if enabled && !models.is_installed(selected) {
        let _ = state.app.emit(
            "karaoke-status",
            &serde_json::json!({
                "videoId": "",
                "state": "needs-model",
                "model": selected.key()
            }),
        );
        let _ = state.app.emit("karaoke", false);
        return Ok(());
    }
    if let Err(e) = state.set_karaoke_active(enabled).await {
        let _ = state.app.emit("karaoke", false);
        return Err(e);
    }
    let _ = state.app.emit("karaoke", enabled);
    Ok(())
}

// The karaoke commands below are async so they stay off the main thread, and anything that
// touches the disk runs in `spawn_blocking`. The ones whose return type is not a `Result` take an
// owned `AppHandle` instead of `State<'_>`, which an async command may only borrow when it returns
// a `Result`: that keeps every return type, and so the UI, unchanged.

/// Get the status of the karaoke separation model.
#[tauri::command]
pub async fn karaoke_model_status(
    app: tauri::AppHandle,
    model: Option<String>,
) -> Result<crate::karaoke_model::ModelStatus, String> {
    let manager = app.state::<Arc<crate::karaoke_model::ModelManager>>().inner().clone();
    let id = match model {
        Some(ref key) => {
            karaoke::models::ModelId::from_key(key).ok_or_else(|| "unknown model".to_string())?
        }
        None => karaoke::models::ModelId::DEFAULT,
    };
    tauri::async_runtime::spawn_blocking(move || manager.status(id))
        .await
        .map_err(|e| e.to_string())
}

/// Download the karaoke separation model asynchronously.
#[tauri::command]
pub async fn karaoke_model_download(
    state: State<'_, Arc<AppState>>,
    engine: State<'_, Arc<crate::karaoke::KaraokeEngine>>,
    app: tauri::AppHandle,
    manager: State<'_, Arc<crate::karaoke_model::ModelManager>>,
    model: String,
) -> Result<(), String> {
    let id =
        karaoke::models::ModelId::from_key(&model).ok_or_else(|| "unknown model".to_string())?;
    let mgr = manager.inner().clone();
    let engine = engine.inner().clone();
    let state = state.inner().clone();
    tauri::async_runtime::spawn(async move {
        if mgr.download(&app, id).await.is_ok() {
            if engine.is_enabled() && engine.model() == id {
                engine.wake();
                state.karaoke_repush_wants().await;
            }
        }
    });
    Ok(())
}

/// Cancel an ongoing karaoke model download.
#[tauri::command]
pub async fn karaoke_model_cancel(
    manager: State<'_, Arc<crate::karaoke_model::ModelManager>>,
) -> Result<(), String> {
    manager.cancel_download();
    Ok(())
}

/// Delete an installed karaoke model.
#[tauri::command]
pub async fn karaoke_model_delete(
    engine: State<'_, Arc<crate::karaoke::KaraokeEngine>>,
    manager: State<'_, Arc<crate::karaoke_model::ModelManager>>,
    app: tauri::AppHandle,
    model: String,
) -> Result<(), String> {
    let id =
        karaoke::models::ModelId::from_key(&model).ok_or_else(|| "unknown model".to_string())?;
    let engine = engine.inner().clone();
    let manager = manager.inner().clone();

    if engine.is_enabled() && engine.model() == id {
        return Err("in_use".to_string());
    }

    engine.unload_model_if_loaded(id).await;

    tauri::async_runtime::spawn_blocking(move || manager.delete(id))
        .await
        .map_err(|e| karaoke::sanitize_error(&e.to_string()))??;

    let _ = app.emit("karaoke-model", serde_json::json!({ "model": model, "state": "deleted" }));
    Ok(())
}

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KaraokeEngineStatus {
    pub enabled: bool,
    pub model: &'static str,
    pub model_installed: bool,
    pub cache_bytes: u64,
    /// `"ready"`, `"needs-model"` or `"unavailable"`.
    pub availability: &'static str,
    /// With `"unavailable"`: the en.json `karaoke.unavailable.*` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<&'static str>,
    /// `"gpu"` or `"cpu"`, once the model has loaded this session.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub processor: Option<&'static str>,
    pub device: &'static str,
    pub gpu_supported: bool,
    pub auto_supported: bool,
}

/// Get the status of the background karaoke engine. Availability reflects the last attempt to
/// turn karaoke on: nothing is probed or loaded just to answer this.
#[tauri::command]
pub async fn karaoke_engine_status(
    engine: State<'_, Arc<crate::karaoke::KaraokeEngine>>,
    models: State<'_, Arc<crate::karaoke_model::ModelManager>>,
) -> Result<KaraokeEngineStatus, String> {
    let (engine, models) = (engine.inner().clone(), models.inner().clone());
    tauri::async_runtime::spawn_blocking(move || {
        let selected = engine.model();
        let model_installed = models.is_installed(selected);
        let reason =
            if crate::http::has_proxy() { Some("proxy") } else { engine.unavailable_reason() };
        let availability = match (reason, model_installed) {
            (Some(_), _) => "unavailable",
            (None, false) => "needs-model",
            (None, true) => "ready",
        };
        KaraokeEngineStatus {
            enabled: engine.is_enabled(),
            model: selected.key(),
            model_installed,
            cache_bytes: engine.cache_bytes(),
            availability,
            reason,
            processor: engine.processor(),
            device: engine.device().key(),
            gpu_supported: karaoke::device::DevicePref::gpu_supported(),
            auto_supported: karaoke::device::DevicePref::auto_supported(),
        }
    })
    .await
    .map_err(|e| e.to_string())
}

/// Get the selected karaoke model key.
#[tauri::command]
pub async fn karaoke_model_get(
    engine: State<'_, Arc<crate::karaoke::KaraokeEngine>>,
) -> Result<String, String> {
    Ok(engine.model().key().to_string())
}

/// Set the selected karaoke model key.
#[tauri::command]
pub async fn karaoke_model_set(
    state: State<'_, Arc<AppState>>,
    engine: State<'_, Arc<crate::karaoke::KaraokeEngine>>,
    model: String,
) -> Result<String, String> {
    let id =
        karaoke::models::ModelId::from_key(&model).ok_or_else(|| "unknown model".to_string())?;
    crate::state::set_saved_karaoke_model(&state.db, id);
    let engine = engine.inner().clone();
    let model_key = id.key();
    let enabled = engine.is_enabled();
    tracing::trace!(target: "app_lib::karaoke", model_key, enabled, "karaoke model set");
    engine.set_model(id);
    if engine.is_enabled() {
        state.inner().clone().karaoke_repush_wants().await;
        state.inner().clone().karaoke_on_model_switch().await;
    }
    Ok(id.key().to_string())
}

/// Get the selected karaoke device preference key.
#[tauri::command]
pub async fn karaoke_device_get(
    engine: State<'_, Arc<crate::karaoke::KaraokeEngine>>,
) -> Result<String, String> {
    Ok(engine.device().key().to_string())
}

/// Set the selected karaoke device preference key.
#[tauri::command]
pub async fn karaoke_device_set(
    state: State<'_, Arc<AppState>>,
    engine: State<'_, Arc<crate::karaoke::KaraokeEngine>>,
    device: String,
) -> Result<String, String> {
    let pref = karaoke::device::DevicePref::from_key(&device)
        .ok_or_else(|| "unknown device".to_string())?;
    if !pref.supported() {
        return Err(format!("{} not supported here", pref.key()));
    }
    crate::state::set_saved_karaoke_device(&state.db, pref);
    engine.inner().set_device(pref);
    Ok(pref.key().to_string())
}

/// Clear the karaoke instrumental cache.
#[tauri::command]
pub async fn karaoke_clear_cache(
    engine: State<'_, Arc<crate::karaoke::KaraokeEngine>>,
) -> Result<(), String> {
    let engine = engine.inner().clone();
    tauri::async_runtime::spawn_blocking(move || engine.clear_cache())
        .await
        .map_err(|e| e.to_string())
}

/// Retry failed karaoke preparations.
#[tauri::command]
pub async fn karaoke_retry_failed(
    state: St<'_>,
    engine: State<'_, Arc<crate::karaoke::KaraokeEngine>>,
) -> Result<(), String> {
    if !engine.is_enabled() || crate::http::has_proxy() {
        return Ok(());
    }
    state.inner().clone().karaoke_retry_failed().await;
    Ok(())
}

/// Get the karaoke cache limit in megabytes.
#[tauri::command]
pub async fn karaoke_cache_limit_mb(app: tauri::AppHandle) -> u64 {
    crate::state::saved_karaoke_cache_limit_mb(&app.state::<Arc<AppState>>().db)
}

/// Set the karaoke cache limit in megabytes. Eviction deletes files, so it runs off-thread.
#[tauri::command]
pub async fn karaoke_set_cache_limit_mb(
    state: State<'_, Arc<AppState>>,
    engine: State<'_, Arc<crate::karaoke::KaraokeEngine>>,
    mb: u64,
) -> Result<u64, String> {
    let clamped = crate::state::set_saved_karaoke_cache_limit_mb(&state.db, mb);
    let engine = engine.inner().clone();
    tauri::async_runtime::spawn_blocking(move || engine.set_cache_limit_mb(clamped))
        .await
        .map_err(|e| e.to_string())
}
