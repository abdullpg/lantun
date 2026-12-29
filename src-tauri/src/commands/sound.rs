//! The effects rack, headphone correction, meters and the spectrum.

use super::*;

/// The equalizer as it stands now.
#[tauri::command]
pub async fn get_eq_state(state: St<'_>) -> Result<player::EqConfig, String> {
    Ok(state.player.eq())
}

/// Apply an equalizer state (safe to call on every step of a drag) and save it once the calls
/// stop. Returns it as applied, numbers clamped to their ranges. Named `eq`, not `state`,
/// which is the app state's argument.
#[tauri::command]
pub async fn set_eq_state(state: St<'_>, eq: player::EqConfig) -> Result<player::EqConfig, String> {
    state.player.set_eq(eq).map_err(|e| e.to_string())?;
    save_eq_later(state.inner());
    Ok(state.player.eq())
}

pub(super) fn save_eq_later(state: &std::sync::Arc<AppState>) {
    let app = state.clone();
    crate::eqstore::save_later(state.db.clone(), move || app.player.rack());
}

/// The whole effects rack, in the order the audio goes through it.
#[tauri::command]
pub async fn get_rack(state: St<'_>) -> Result<player::Rack, String> {
    Ok((*state.player.rack()).clone())
}

/// Replace the rack (add, remove, switch, reorder, retune). Fine to call on every step of a drag.
/// Returns it as applied.
#[tauri::command]
pub async fn set_rack(state: St<'_>, rack: player::Rack) -> Result<player::Rack, String> {
    state.player.set_rack(rack).map_err(|e| e.to_string())?;
    save_eq_later(state.inner());
    Ok((*state.player.rack()).clone())
}

/// Pick an Equalizer APO / AutoEq text file and make it the equalizer called `id` (else the
/// first); the other modules stay. `None` if the dialog was cancelled.
#[tauri::command]
pub async fn import_eq_apo(
    app: tauri::AppHandle,
    window: tauri::Window,
    state: St<'_>,
    filter: String,
    id: Option<String>,
) -> Result<Option<player::Rack>, String> {
    use std::io::Read;
    use tauri_plugin_dialog::DialogExt;

    let dialog = app.dialog().file().set_parent(&window).add_filter(&filter, &["txt"]);
    let Some(file) = dialog.blocking_pick_file() else {
        return Ok(None);
    };
    let path = file.into_path().map_err(|e| e.to_string())?;
    // One byte past the limit is enough to refuse it, whatever the file claims to be.
    let mut text = Vec::new();
    std::fs::File::open(path)
        .and_then(|f| f.take(player::APO_MAX_BYTES as u64 + 1).read_to_end(&mut text))
        .map_err(|e| e.to_string())?;
    let eq = player::parse_apo(&String::from_utf8_lossy(&text))?;
    state.player.set_eq_at(id.as_deref(), eq).map_err(|e| e.to_string())?;
    save_eq_later(state.inner());
    Ok(Some((*state.player.rack()).clone()))
}

/// Save the equalizer as `GraphicEQ.txt` (`graphic`) or `ParametricEQ.txt`. `false` if the dialog
/// was cancelled.
#[tauri::command]
pub async fn export_eq_apo(
    app: tauri::AppHandle,
    window: tauri::Window,
    state: St<'_>,
    graphic: bool,
    name: String,
    filter: String,
    id: Option<String>,
) -> Result<bool, String> {
    use tauri_plugin_dialog::DialogExt;

    let eq = state.player.rack().equalizer_at(id.as_deref());
    let text = if graphic { player::to_apo_graphic(&eq) } else { player::to_apo_parametric(&eq) };
    let dialog =
        app.dialog().file().set_parent(&window).add_filter(&filter, &["txt"]).set_file_name(&name);
    let Some(file) = dialog.blocking_save_file() else {
        return Ok(false);
    };
    let path = file.into_path().map_err(|e| e.to_string())?;
    std::fs::write(path, text).map_err(|e| e.to_string())?;
    Ok(true)
}

/// The AutoEq headphone list (`autoeq.rs`): the saved copy, or a download with `refresh` or when
/// there is none.
#[tauri::command]
pub async fn autoeq_index(
    app: tauri::AppHandle,
    refresh: bool,
) -> Result<crate::autoeq::Index, String> {
    use tauri::Manager;
    let dir = app.path().app_cache_dir().map_err(|e| e.to_string())?;
    crate::autoeq::index(&dir, refresh).await
}

/// Download one headphone's ParametricEQ and make it the equalizer called `id` (else the first).
#[tauri::command]
pub async fn autoeq_apply(
    state: St<'_>,
    path: String,
    name: String,
    id: Option<String>,
) -> Result<player::Rack, String> {
    let mut eq = crate::autoeq::fetch_eq(&path).await?;
    eq.headphone = Some(name);
    state.player.set_eq_at(id.as_deref(), eq).map_err(|e| e.to_string())?;
    save_eq_later(state.inner());
    Ok((*state.player.rack()).clone())
}

/// Save the user's presets as one JSON file. `false` if the dialog was cancelled.
#[tauri::command]
pub async fn export_eq_presets(
    app: tauri::AppHandle,
    window: tauri::Window,
    state: St<'_>,
    filter: String,
) -> Result<bool, String> {
    use tauri_plugin_dialog::DialogExt;

    let text = crate::eqstore::export_presets(&state.db)?;
    let dialog = app
        .dialog()
        .file()
        .set_parent(&window)
        .add_filter(&filter, &["json"])
        .set_file_name("limusic-presets.json");
    let Some(file) = dialog.blocking_save_file() else {
        return Ok(false);
    };
    let path = file.into_path().map_err(|e| e.to_string())?;
    std::fs::write(path, text).map_err(|e| e.to_string())?;
    Ok(true)
}

/// Merge a preset file. The number of presets read, `None` if the dialog was cancelled.
#[tauri::command]
pub async fn import_eq_presets(
    app: tauri::AppHandle,
    window: tauri::Window,
    state: St<'_>,
    filter: String,
) -> Result<Option<usize>, String> {
    use std::io::Read;
    use tauri_plugin_dialog::DialogExt;

    let dialog = app.dialog().file().set_parent(&window).add_filter(&filter, &["json"]);
    let Some(file) = dialog.blocking_pick_file() else {
        return Ok(None);
    };
    let path = file.into_path().map_err(|e| e.to_string())?;
    let mut json = Vec::new();
    std::fs::File::open(path)
        .and_then(|f| f.take(crate::eqstore::FILE_MAX_BYTES as u64 + 1).read_to_end(&mut json))
        .map_err(|e| e.to_string())?;
    crate::eqstore::import_presets(&state.db, &json).map(Some)
}

/// The input and output level meters on or off (`meters.rs`).
#[tauri::command]
pub async fn set_meters(state: St<'_>, on: bool) -> Result<(), String> {
    crate::meters::set(state.inner().clone(), on)
}

#[tauri::command]
pub async fn list_eq_presets(state: St<'_>) -> Result<Vec<crate::eqstore::EqPreset>, String> {
    Ok(crate::eqstore::presets(&state.db))
}

#[tauri::command]
pub async fn save_eq_preset(state: St<'_>, name: String) -> Result<(), String> {
    // The preset holds the whole rack as it is playing.
    crate::eqstore::save_preset(&state.db, &name, (*state.player.rack()).clone())
}

#[tauri::command]
pub async fn delete_eq_preset(state: St<'_>, name: String) -> Result<(), String> {
    crate::eqstore::delete_preset(&state.db, &name)
}

#[tauri::command]
pub async fn rename_eq_preset(state: St<'_>, name: String, to: String) -> Result<(), String> {
    crate::eqstore::rename_preset(&state.db, &name, &to)
}

#[tauri::command]
pub async fn duplicate_eq_preset(state: St<'_>, name: String, to: String) -> Result<(), String> {
    crate::eqstore::duplicate_preset(&state.db, &name, &to)
}

/// The spectrum analyzer on or off (`spectrum.rs`). The UI turns it on while a view shows it and
/// off when the last one goes, so nothing is filtered or sent while nobody is looking. The levels
/// go to `feed` as raw bytes.
#[tauri::command]
pub async fn set_spectrum(
    window: tauri::WebviewWindow,
    state: St<'_>,
    on: bool,
    fine: bool,
    feed: tauri::ipc::Channel<tauri::ipc::InvokeResponseBody>,
) -> Result<(), String> {
    crate::spectrum::set(state.inner().clone(), window.label(), on.then_some((feed, fine)))
}
