//! Reading and writing settings, hotkeys, icons and fonts.

use super::*;

/// Settings the UI is allowed to read *and write*. Session/auth material (`session_cookie`,
/// `selected_identity_json`, `data_sync_id`, `account_json`, `account_selection_pending`,
/// `visitor_data`) and internal blobs (`queue_json`, `queue_index`, `queue_position`) never cross
/// into the webview: they'd otherwise ship the login credential to the renderer on every open, and
/// the webview can't overwrite them either.
pub(crate) const UI_SETTINGS: [&str; 48] = [
    "open_sound",
    "volume",
    "offline_mode",
    "audio_cache_limit_mb",
    "proxy",
    "quality",
    "normalize_volume",
    "enable_history",
    "disabled_stream_clients",
    "discord_rpc",
    "discord_rpc_config",
    "close_to_tray",
    "track_notifications",
    "track_notifications_focused",
    "play_on_start",
    "autostart",
    "start_minimized",
    "autoplay",
    "hide_videos",
    "prevent_duplicates",
    "auto_pause_other_audio",
    "update_banner",
    "update_channel",
    "lyrics_providers",
    "lyrics_prefer_words",
    "lyrics_translate",
    "lyrics_translate_provider",
    "lyrics_translate_model",
    "lyrics_translate_to",
    "lyrics_translate_id_to",
    "groq_api_key",
    "music_videos",
    "videos_first",
    "ambient_light",
    "sticky_shuffle",
    "shuffle_whole_queue",
    "system_titlebar",
    "lastfm_primary_artist",
    "lastfm_primary_strict",
    "lastfm_config",
    "crossfade",
    "crossfade_secs",
    "locale",
    "island_auto",
    "island_peek",
    "island_size",
    "island_spot",
    "island_open",
];

/// Settings represented by switches in the UI. Keep their persisted representation canonical so
/// every subsystem reads the same meaning instead of treating an arbitrary string differently.
pub(super) const BOOLEAN_UI_SETTINGS: &[&str] = &[
    "open_sound",
    "offline_mode",
    "normalize_volume",
    "enable_history",
    "discord_rpc",
    "close_to_tray",
    "track_notifications",
    "track_notifications_focused",
    "play_on_start",
    "autostart",
    "start_minimized",
    "autoplay",
    "hide_videos",
    "prevent_duplicates",
    "auto_pause_other_audio",
    "update_banner",
    "lyrics_prefer_words",
    "lyrics_translate",
    "music_videos",
    "videos_first",
    "ambient_light",
    "sticky_shuffle",
    "shuffle_whole_queue",
    "system_titlebar",
    "island_auto",
    "island_peek",
];

/// GTK's `gtk-decoration-layout` (`menu:close`, `:minimize,maximize,close`), read once on the main
/// thread in `setup`. Linux only: the titlebar draws minimize and maximize only when it names
/// them, as GTK's own headerbars do (#481). Tiling compositors (Hyprland, sway, niri) ignore
/// minimize and often drop maximize, and their unconfigured layout is `menu:close`.
pub static BUTTON_LAYOUT: std::sync::OnceLock<String> = std::sync::OnceLock::new();

#[tauri::command]
pub async fn get_settings(state: St<'_>) -> Result<serde_json::Value, String> {
    let mut map: serde_json::Map<String, serde_json::Value> = state
        .db
        .all_settings()
        .into_iter()
        .filter(|(k, _)| UI_SETTINGS.contains(&k.as_str()) && k != "groq_api_key")
        .map(|(k, v)| (k, serde_json::Value::String(v)))
        .collect();
    map.insert("native_chrome".into(), native_chrome(&state.db).into());
    // Windows 11 rounds an undecorated window with a shadow (our main window) by itself, so the
    // SPA's own rounding would leave transparent slivers inside DWM's curve (#504). Windows 10
    // rounds nothing, and square is its native corner anyway.
    map.insert("os_corners".into(), cfg!(target_os = "windows").to_string().into());
    map.insert("native_video".into(), crate::state::native_video().to_string().into());
    map.insert(
        "groq_api_key_configured".into(),
        (state.db.get_setting("groq_api_key").is_some_and(|v| !v.trim().is_empty()))
            .to_string()
            .into(),
    );
    if let Some(layout) = BUTTON_LAYOUT.get() {
        map.insert("button_layout".into(), layout.clone().into());
    }
    Ok(serde_json::Value::Object(map))
}

/// Models visible to the configured Groq key. The key never crosses into the webview; this command
/// returns only model ids so the Settings selector can follow Groq's current catalog.
#[tauri::command]
pub async fn groq_models(state: St<'_>) -> Result<Vec<String>, String> {
    let key = state
        .db
        .get_setting("groq_api_key")
        .filter(|v| !v.trim().is_empty())
        .ok_or_else(|| "groq_api_key_missing".to_owned())?;
    let response = crate::http::client()
        .get("https://api.groq.com/openai/v1/models")
        .bearer_auth(key)
        .timeout(std::time::Duration::from_secs(15))
        .send()
        .await
        .map_err(|e| format!("groq_models: {e}"))?
        .error_for_status()
        .map_err(|e| format!("groq_models: {e}"))?;
    let json: serde_json::Value = response.json().await.map_err(|e| format!("groq_models: {e}"))?;
    let mut models: Vec<String> = json
        .get("data")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|m| m.get("id").and_then(serde_json::Value::as_str).map(str::to_owned))
        .filter(|id| {
            !["image", "video", "voice", "whisper", "tts", "guard", "safeguard"]
                .iter()
                .any(|kind| id.to_ascii_lowercase().contains(kind))
        })
        .collect();
    models.sort();
    models.dedup();
    Ok(models)
}

#[tauri::command]
pub async fn set_setting(
    app: tauri::AppHandle,
    state: St<'_>,
    key: String,
    value: String,
) -> Result<(), String> {
    if !UI_SETTINGS.contains(&key.as_str()) {
        return Err(format!("unknown setting: {key}"));
    }
    if BOOLEAN_UI_SETTINGS.contains(&key.as_str()) && !matches!(value.as_str(), "true" | "false") {
        return Err(format!("{key} must be true or false"));
    }
    if key == "quality" && !matches!(value.as_str(), "LOW" | "AUTO" | "HIGH") {
        return Err("quality must be LOW, AUTO, or HIGH".into());
    }
    if key == "audio_cache_limit_mb" {
        let limit = value
            .parse::<i64>()
            .map_err(|_| "audio cache limit must be a whole number".to_owned())?;
        if !(0..=1_048_576).contains(&limit) {
            return Err("audio cache limit must be between 0 and 1048576 MB".into());
        }
    }
    if key == "crossfade_secs" {
        let seconds = value.parse::<f64>().map_err(|_| "crossfade must be a number".to_owned())?;
        if !seconds.is_finite() || !(0.0..=60.0).contains(&seconds) {
            return Err("crossfade must be between 0 and 60 seconds".into());
        }
    }
    if key == "proxy" && !value.trim().is_empty() {
        reqwest::Proxy::all(value.trim()).map_err(|_| "proxy URL is invalid".to_owned())?;
    }
    if key == "lyrics_translate_provider" && !matches!(value.as_str(), "google" | "groq") {
        return Err("lyrics translation provider must be google or groq".into());
    }
    if key == "lyrics_translate_model" {
        let model = value.trim();
        if model.is_empty() || model.len() > 200 || model.chars().any(char::is_whitespace) {
            return Err("lyrics translation model is invalid".into());
        }
    }
    if matches!(key.as_str(), "lyrics_translate_to" | "lyrics_translate_id_to")
        && value != "off"
        && !crate::translate::is_target(&value)
    {
        return Err("lyrics translation language is not supported".into());
    }
    if key == "groq_api_key" && value.len() > 400 {
        return Err("Groq API key is too long".into());
    }
    if key == "groq_api_key"
        && !value.trim().is_empty()
        && !(value.trim().starts_with("gsk_") && value.trim().len() >= 20)
    {
        return Err("Groq API key format is invalid".into());
    }
    // The queue panel's switch is the playing device's: while the player bar controls a linked
    // phone, it flips the phone's Autoplay and leaves this desktop's as it is.
    if key == "autoplay" && state.showing_remote() {
        let on = value != "false";
        state.link.remote(listen_protocol::RemoteAction::SetAutoplay { on }, None);
        return Ok(());
    }
    // Registers/removes the login autostart entry on toggle; the OS persists it from there, and
    // startup repoints an existing entry at the running binary (lib.rs). Before the write, so a
    // failure leaves the setting as it was. A dev build would register itself, and at login its
    // window needs a vite server that isn't running.
    if key == "autostart" {
        if tauri::is_dev() {
            return Err(
                "autostart: a dev build can't register itself, use an installed build".into()
            );
        }
        use tauri_plugin_autostart::ManagerExt;
        let al = app.autolaunch();
        let res = if value == "true" {
            al.enable()
        } else if al.is_enabled().unwrap_or(false) {
            al.disable()
        } else {
            Ok(())
        };
        res.map_err(|e| format!("autostart: {e}"))?;
    }
    state.db.set_setting(&key, &value);
    // Stream URLs are quality/client-specific, while the legacy cache is keyed only by videoId.
    // Invalidate it when either selection changes so a LOW/AUTO/HIGH switch or a disabled-client
    // change never reuses a URL resolved under the previous policy.
    if matches!(key.as_str(), "quality" | "disabled_stream_clients") {
        state.db.clear_stream_url_cache();
    }
    // A music video track already playing gets its picture now rather than from the next track.
    if key == "music_videos" && value == "true" {
        state.inner().attach_current_video().await;
    }
    // And the rest of the queue moves to the version the settings now pick.
    if key == "music_videos" || key == "videos_first" {
        state.inner().apply_version_preference().await;
    }
    #[cfg(target_os = "linux")]
    if key == "ambient_light" {
        crate::set_webgl(&app, value == "true");
    }
    // Presence connects/clears the moment it's toggled — the user shouldn't have to skip a track
    // to see it take effect.
    if key == "discord_rpc" {
        state.set_discord_enabled(value == "true");
    }
    // Same reasoning for the card layout: the settings tab previews it live, so the real card has
    // to follow without waiting for the next track.
    if key == "discord_rpc_config" {
        state.set_discord_config(&value);
    }
    // Takes effect at once: if other media is already playing, the music pauses without waiting.
    if key == "auto_pause_other_audio" {
        state.inner().set_auto_pause_enabled(value == "true");
    }
    // The Scrobbling tab's settings, read whole each time: the two switches from #231 keep rows of
    // their own, and the scrobbler wants all of it in one message.
    if matches!(key.as_str(), "lastfm_config" | "lastfm_primary_artist" | "lastfm_primary_strict") {
        state.lastfm.set_config(crate::lastfm::ScrobbleConfig::load(&state.db));
    }
    // A lowered limit takes effect right away — otherwise the cache only shrinks the next time
    // something new gets fetched into it, which could be days.
    if key == "audio_cache_limit_mb" {
        crate::playcache::apply_new_limit(&state.inner().clone());
    }
    // Retune the track that's playing. Unlike crossfade below, this one has to apply to what the
    // user is hearing right now: the switch exists so they can A/B the same loud section (#298).
    if key == "normalize_volume" {
        state.reapply_gain().await;
    }
    // The queue panel's switch sits right above the tracks it adds, so they come and go with it.
    // Spawned: turning it on can mean a radio fetch, and the switch shouldn't wait on the network.
    if key == "autoplay" {
        let (state, on) = (state.inner().clone(), value != "false");
        tauri::async_runtime::spawn(async move { state.autoplay_changed(on).await });
    }
    // Both halves are one player setting. Applies from the next track change: the transition the
    // user is already hearing keeps the length it started with.
    if key == "crossfade" || key == "crossfade_secs" {
        state.apply_crossfade().await;
    }
    // The language YouTube answers in (#274). The SPA writes it whenever the two disagree, which is
    // also how a fresh install's language gets here at all. It drops its own browse cache and
    // remounts the route afterwards, so what is already on screen follows without a restart.
    if key == "locale" {
        state.it.set_locale(&value);
    }
    // Applies to what's fetched from here on: the live queue keeps whatever is already in it.
    if key == "hide_videos" {
        state.it.set_hide_videos(value == "true");
    }
    // Cached lyrics outlive the order that produced them, so a reorder would otherwise reach only
    // songs never played. Songs whose source was picked by hand keep it.
    if key == "lyrics_providers" || key == "lyrics_prefer_words" {
        state.db.clear_lyrics_cache();
    }
    // Hand the frame back to the compositor (or take it again). macOS is not on this path: its
    // titlebar style is fixed at window creation, so the setting is hidden there.
    #[cfg(not(target_os = "macos"))]
    if key == "system_titlebar" {
        use tauri::Manager;
        if let Some(w) = app.get_webview_window("main") {
            w.set_decorations(value == "true").map_err(|e| format!("decorations: {e}"))?;
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn get_global_hotkeys(
    hotkeys: State<'_, Arc<crate::hotkeys::HotkeysManager>>,
) -> Result<crate::hotkeys::HotkeysConfig, String> {
    Ok(hotkeys.get_config())
}

/// What a desktop key binding runs for `--hotkey`, on Wayland only.
#[derive(serde::Serialize)]
pub struct HotkeyCommand {
    /// The program to run: the AppImage file itself (its inner binary moves on every launch), else
    /// this executable. `lantun-app` alone is on PATH only for the deb and rpm.
    program: String,
    /// Hyprland has no keyboard settings page, so Settings shows the config line to add.
    hyprland: bool,
}

/// A Wayland session, where the X11 grab the hotkeys use only fires if the compositor passes keys
/// on to XWayland (KDE Plasma does, GNOME does not). The GDK backend doesn't matter, the session does.
#[tauri::command]
pub fn global_hotkeys_on_wayland() -> Option<HotkeyCommand> {
    if !cfg!(target_os = "linux") || std::env::var_os("WAYLAND_DISPLAY").is_none() {
        return None;
    }
    let program = std::env::var("APPIMAGE")
        .ok()
        .or_else(|| std::env::current_exe().ok().map(|p| p.display().to_string()))
        .unwrap_or_else(|| "lantun".into());
    // Pasted into a shell command line, so a path with a space needs its quotes.
    let program = if program.contains(' ') { format!("'{program}'") } else { program };
    let hyprland = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some();
    Some(HotkeyCommand { program, hyprland })
}

#[tauri::command]
pub async fn set_global_hotkeys(
    app: tauri::AppHandle,
    state: St<'_>,
    hotkeys: State<'_, Arc<crate::hotkeys::HotkeysManager>>,
    config: crate::hotkeys::HotkeysConfig,
) -> Result<crate::hotkeys::HotkeyRegisterResult, String> {
    let result = hotkeys.apply_config(&app, config);
    // Saved even on partial failure: apply_config already made this the live config, and a
    // combo another app holds shouldn't cost the user every other binding on the next launch.
    crate::hotkeys::save_config(&state.db, &result.config);
    Ok(result)
}

#[tauri::command]
pub async fn reset_global_hotkeys(
    app: tauri::AppHandle,
    state: St<'_>,
    hotkeys: State<'_, Arc<crate::hotkeys::HotkeysManager>>,
) -> Result<crate::hotkeys::HotkeyRegisterResult, String> {
    // Resets the bindings only: the default has hotkeys off, and the button is on the enabled page.
    let prev = hotkeys.get_config();
    let default_config = crate::hotkeys::HotkeysConfig {
        enabled: prev.enabled,
        target_playlist_id: prev.target_playlist_id,
        target_playlist_name: prev.target_playlist_name,
        notify_playlist_toggle: prev.notify_playlist_toggle,
        ..Default::default()
    };
    let result = hotkeys.apply_config(&app, default_config);
    crate::hotkeys::save_config(&state.db, &result.config);
    Ok(result)
}

/// The streamable client keys the orchestrator tries, for the "disabled clients" setting. Names
/// come from the innertube crate so the UI stays free of YouTube-shaped identity strings.
#[tauri::command]
pub async fn get_stream_clients() -> Result<Vec<String>, String> {
    let mut v = vec![innertube::MAIN_CLIENT.to_string()];
    v.extend(innertube::STREAM_FALLBACK_ORDER.iter().map(|s| s.to_string()));
    Ok(v)
}

/// Let the webview fetch one font file the user picked in the Themes tab, so a `@font-face` can
/// point at it.
///
/// Same runtime-scope trick as local artwork (`local::allow_covers`): the static asset scope stays
/// empty, and only the exact file gets a URL. The extension check keeps the command from being a
/// general "give the page a URL for any path on this machine" — today only the main window holds a
/// capability to call commands at all, and this stays safe if that ever widens.
#[tauri::command]
pub async fn allow_font_file(app: tauri::AppHandle, path: String) -> Result<(), String> {
    use tauri::Manager;
    const FONT_EXTS: [&str; 4] = ["ttf", "otf", "woff", "woff2"];
    let p = std::path::Path::new(&path);
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase();
    if !FONT_EXTS.contains(&ext.as_str()) {
        return Err(format!("not a font file: {path}"));
    }
    // Scope grants succeed for paths that don't exist, so check here: this failing is how the UI
    // learns a loaded font was deleted or moved, and drops it instead of listing a dead entry.
    if !p.is_file() {
        return Err(format!("font file not found: {path}"));
    }
    let scope = app.asset_protocol_scope();
    scope.allow_file(&path).map_err(|e| e.to_string())?;
    // The scope check canonicalizes what it is asked about, so a font reached through a symlinked
    // folder needs the real path allowed too (see local::allow_covers).
    if let Ok(real) = p.canonicalize() {
        let _ = scope.allow_file(real);
    }
    Ok(())
}

// --- app icon (#173) -------------------------------------------------------------------------

/// Set the app icon to a PNG the user picked, or clear it back to the bundled one with `None`.
/// The file is copied rather than referenced (see appicon.rs).
#[tauri::command]
pub async fn set_app_icon(app: tauri::AppHandle, path: Option<String>) -> Result<(), String> {
    let dest = crate::appicon::path(&app).ok_or("no app data directory")?;
    match path {
        Some(src) => {
            // `from_path` reads and decodes the whole file, so bound it first: a compressed
            // 16 MB of uniform 8192x8192 still unpacks into 256 MB before anything can reject it.
            // The signature and IHDR are the first 24 bytes of any PNG.
            let len =
                std::fs::metadata(&src).map_err(|e| format!("couldn't read that PNG: {e}"))?.len();
            if len > 16 * 1024 * 1024 {
                return Err("that file is too big; use a PNG under 16 MB".into());
            }
            let mut head = [0u8; 24];
            {
                use std::io::Read;
                std::fs::File::open(&src)
                    .and_then(|mut f| f.read_exact(&mut head))
                    .map_err(|e| format!("couldn't read that PNG: {e}"))?;
            }
            if head[..8] != *b"\x89PNG\r\n\x1a\n" {
                return Err("that file isn't a PNG".into());
            }
            let width = u32::from_be_bytes([head[16], head[17], head[18], head[19]]);
            let height = u32::from_be_bytes([head[20], head[21], head[22], head[23]]);
            // Nothing draws an icon above 256px, and every launch would pay to decode whatever
            // was picked: a 5000px photo is a 100 MB buffer for a 16px titlebar logo.
            if width > 1024 || height > 1024 {
                return Err(format!(
                    "that image is {width}x{height}; use one no larger than 1024x1024"
                ));
            }
            // Decoding it here is the validation, now bounded to 1024x1024. Storing a file the
            // icon loader can't read would fail silently at every launch instead, with the old
            // icon still showing.
            tauri::image::Image::from_path(&src)
                .map_err(|e| format!("couldn't read that PNG: {e}"))?;
            if let Some(dir) = dest.parent() {
                std::fs::create_dir_all(dir).map_err(|e| format!("couldn't save the icon: {e}"))?;
            }
            // Copy beside the destination and rename over it. `fs::copy` truncates the old file
            // before writing, so a failure part way through would leave a half-written PNG that
            // every later launch still treats as the custom icon.
            let tmp = dest.with_extension("png.tmp");
            std::fs::copy(&src, &tmp).and_then(|_| std::fs::rename(&tmp, &dest)).map_err(|e| {
                let _ = std::fs::remove_file(&tmp);
                format!("couldn't save the icon: {e}")
            })?;
        }
        None => match std::fs::remove_file(&dest) {
            Ok(()) => {}
            // Already gone is the state the caller asked for; anything else means the custom icon
            // is still on disk and `apply` below would just put it back.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("couldn't remove the icon: {e}")),
        },
    }
    crate::appicon::apply(&app);
    Ok(())
}

/// The custom icon's path, granted to the asset protocol so the in-app logo can render it. `None`
/// when the bundled icon is in use.
#[tauri::command]
pub async fn app_icon_path(app: tauri::AppHandle) -> Result<Option<String>, String> {
    use tauri::Manager;
    let Some(p) = crate::appicon::custom_path(&app) else { return Ok(None) };
    let scope = app.asset_protocol_scope();
    scope.allow_file(&p).map_err(|e| e.to_string())?;
    // Same symlink dance as the font grant: the scope check canonicalizes what it is asked about.
    if let Ok(real) = p.canonicalize() {
        let _ = scope.allow_file(real);
    }
    Ok(Some(p.to_string_lossy().into_owned()))
}
