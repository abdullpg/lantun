//! The app's windows: mini, floating lyrics, splash, fullscreen, updates.

use super::*;

// --- mini player (mini.rs) ------------------------------------------------------------------

/// Swap the app for the floating widget: the main window hides to the tray behind it.
#[tauri::command]
pub async fn open_mini(app: tauri::AppHandle) -> Result<(), String> {
    // GTK wants window creation on the main thread, so hop and post the result back rather than
    // logging a failure the user would only see as a click that did nothing.
    let (tx, rx) = tokio::sync::oneshot::channel();
    let handle = app.clone();
    app.run_on_main_thread(move || {
        let _ = tx.send(crate::mini::open(&handle));
    })
    .map_err(|e| e.to_string())?;
    rx.await.map_err(|_| "the mini player never answered".to_string())?
}

/// The widget's page has drawn itself: put it on screen in place of the app.
#[tauri::command]
pub async fn mini_ready(app: tauri::AppHandle) -> Result<(), String> {
    let handle = app.clone();
    app.run_on_main_thread(move || crate::mini::reveal(&handle)).map_err(|e| e.to_string())
}

/// Swap back. Same path as the tray, so the widget and the tray can't disagree about what
/// "show Lantun" means.
#[tauri::command]
pub async fn close_mini(app: tauri::AppHandle) -> Result<(), String> {
    crate::tray::show_main(&app);
    Ok(())
}

/// Serve the wallpaper page (services/wallpaper.rs) and give its address.
#[tauri::command]
pub async fn wall_start(app: tauri::AppHandle, key: String) -> Result<String, String> {
    crate::services::wallpaper::start(app, key)
}

/// Write the wallpaper pack, into Wallpaper Engine when it is here, and show the folder.
#[tauri::command]
pub async fn wall_export(app: tauri::AppHandle, key: String) -> Result<String, String> {
    use crate::services::wallpaper;
    let dir = match wallpaper::engine_projects() {
        Some(projects) => projects.join("lantun"),
        None => app.path().app_data_dir().map_err(|e| e.to_string())?.join("wallpaper"),
    };
    wallpaper::export(&dir, &key)?;
    #[cfg(windows)]
    let _ = std::process::Command::new("explorer").arg(&dir).spawn();
    Ok(dir.display().to_string())
}

/// Lantun's own wallpaper behind the desktop icons (desktop/deskwall.rs). No key takes it away.
#[tauri::command]
pub async fn wall_desktop(app: tauri::AppHandle, key: Option<String>) -> Result<(), String> {
    let url = match key {
        Some(key) => Some(crate::services::wallpaper::start(app.clone(), key)?),
        None => None,
    };
    crate::deskwall::set(&app, url)
}

#[tauri::command]
pub async fn wall_stop() -> Result<(), String> {
    crate::services::wallpaper::stop();
    Ok(())
}

#[tauri::command]
pub fn wall_watchers() -> usize {
    crate::services::wallpaper::watchers()
}

/// The 3D lyric looks ask for WebGL, which Linux keeps off until something wants it.
#[tauri::command]
pub fn webgl_on(app: tauri::AppHandle) {
    #[cfg(target_os = "linux")]
    crate::set_webgl(&app, true);
    #[cfg(not(target_os = "linux"))]
    let _ = app;
}

/// What the wallpaper page shows, from the app that knows.
#[tauri::command]
pub async fn wall_publish(kind: String, data: String) -> Result<(), String> {
    crate::services::wallpaper::publish(&kind, &data)
}

/// Send the music's levels along to the wallpaper page, or stop. The page can't hear it itself.
#[tauri::command]
pub async fn wall_listen(state: St<'_>, on: bool) -> Result<(), String> {
    let feed = on.then(|| {
        let channel = tauri::ipc::Channel::new(|body| {
            if let tauri::ipc::InvokeResponseBody::Raw(levels) = body {
                crate::services::wallpaper::bands(&levels);
            }
            Ok(())
        });
        (channel, false)
    });
    crate::spectrum::set(state.inner().clone(), "wall", feed)
}

/// Open or close the floating lyrics window (lyricswindow.rs). The main window stays as it is.
#[tauri::command]
pub async fn toggle_lyrics_window(app: tauri::AppHandle) -> Result<(), String> {
    // Main-thread hop with the result posted back, as in `open_mini`.
    let (tx, rx) = tokio::sync::oneshot::channel();
    let handle = app.clone();
    app.run_on_main_thread(move || {
        let _ = tx.send(crate::lyricswindow::toggle(&handle));
    })
    .map_err(|e| e.to_string())?;
    rx.await.map_err(|_| "the floating lyrics never answered".to_string())?
}

/// The widget's shrink/expand button (#301).
/// The widget as the island at the top of the screen, or back as the card.
#[tauri::command]
pub async fn set_mini_island(app: tauri::AppHandle, island: bool) -> Result<(), String> {
    crate::mini::set_island(&app, island)
}

#[tauri::command]
pub async fn set_mini_island_panel(
    app: tauri::AppHandle,
    open: bool,
    typing: bool,
) -> Result<(), String> {
    crate::mini::set_island_panel(&app, open, typing)
}

#[tauri::command]
pub async fn island_fullscreen() -> bool {
    crate::mini::other_fullscreen()
}

#[tauri::command]
pub async fn hold_mini_island(app: tauri::AppHandle, on: bool) {
    crate::mini::hold(&app, on)
}

#[tauri::command]
pub async fn set_mini_compact(app: tauri::AppHandle, compact: bool) -> Result<(), String> {
    crate::mini::set_compact(&app, compact)
}

/// The arguments this process was launched with, handed over once (#348). See `LAUNCH_ARGS`.
#[tauri::command]
pub fn take_launch_args() -> Vec<String> {
    crate::LAUNCH_ARGS.lock().unwrap().take().unwrap_or_default()
}

/// The last time a window's web process died or hung and the page was reloaded (#807), handed
/// over once so the main window can say so. Always `None` off Linux.
#[tauri::command]
pub fn take_web_recovery(
    slot: State<'_, crate::webhealth::RecoverySlot>,
) -> Option<crate::webhealth::WebRecovery> {
    slot.take()
}

#[tauri::command]
pub async fn show_main(state: St<'_>, window: tauri::WebviewWindow) -> Result<bool, String> {
    crate::UI_MOUNTED.notify_one();
    if crate::should_start_minimized(&state.db) {
        return Ok(false);
    }
    window.show().map_err(|e| e.to_string())?;
    window.unminimize().map_err(|e| e.to_string())?;
    window.set_focus().map_err(|e| e.to_string())?;
    crate::tray::set_main_visible(window.app_handle(), true);
    #[cfg(windows)]
    if state.db.get_setting("open_sound").as_deref() != Some("false") {
        hello();
    }
    Ok(true)
}

/// A short gamelan phrase as the window first appears. Windows plays it, not the page: a page can't
/// sound before a click, and loosening that would have to be done for every window alike.
#[cfg(windows)]
fn hello() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use windows::core::PCWSTR;
    use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
    /// Made by the installer's own synth (`installer/ui/index.html`, `buka`).
    static SOUND: &[u8] = include_bytes!("../../sounds/buka.wav");
    static SAID: AtomicBool = AtomicBool::new(false);
    if !SAID.swap(true, Ordering::Relaxed) {
        // with SND_MEMORY the "name" is the file itself, which has to outlive the playing
        let _ = unsafe {
            PlaySoundW(PCWSTR(SOUND.as_ptr().cast()), None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT)
        };
    }
}

/// The window, for the loading screen in `app.html`, long before the UI is mounted: no
/// `UI_MOUNTED` here, `show_main` says that.
#[tauri::command]
pub async fn show_splash(state: St<'_>, window: tauri::WebviewWindow) -> Result<(), String> {
    if !crate::should_start_minimized(&state.db) {
        window.show().map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Whether this build can install an update itself, or only point the user at the download.
///
/// Tauri's Linux updater knows one trick: rewrite an AppImage in place. It takes the path from
/// `Env::appimage` and, when that is unset, falls back to `current_exe()` and writes the downloaded
/// AppImage bytes over whatever it finds there. On the `.rpm` and on distro packages (the AUR's
/// `limusic-bin`) that is a package-manager-owned `/usr/bin/lantun-app`: it fails on permissions
/// rather than doing damage, but offering the button at all is a lie. Those users update through
/// their package manager, so the UI shows them a download link instead.
///
/// Reads the same `Env::appimage` the updater plugin decides on, so the two cannot disagree.
#[tauri::command]
pub fn can_self_update(app: tauri::AppHandle) -> bool {
    #[cfg(target_os = "linux")]
    {
        use tauri::Manager;
        app.env().appimage.is_some()
    }
    // Windows runs the NSIS installer and macOS swaps the .app bundle; both work however the app
    // was installed.
    #[cfg(not(target_os = "linux"))]
    {
        let _ = app;
        true
    }
}

/// The beta channel's manifest. `beta` is a permanent prerelease holding nothing but this file, and
/// the release workflows move it to the newest release candidate, or to the newest release once that
/// is ahead, so the URL never changes.
pub(super) const BETA_MANIFEST: &str =
    "https://github.com/abdullpg/lantun/releases/download/beta/latest.json";

/// What the updater plugin's own `check` command returns, so the UI can wrap it in the plugin's
/// `Update` class and install it the usual way.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BetaUpdate {
    rid: tauri::ResourceId,
    current_version: String,
    version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    body: Option<String>,
    raw_json: serde_json::Value,
}

/// The updater plugin's `check()`, pointed at the beta manifest. The plugin takes its endpoint from
/// tauri.conf.json and its JS `check` has no way to pass another, so this mirrors its `check`
/// command (tauri-plugin-updater 2.10.1, `commands.rs`) with the endpoint swapped. The `Update` goes
/// into the same resource table, which is what lets the plugin's `downloadAndInstall` find it.
///
/// Any different version counts, same as `allowDowngrades` on stable: the pointer only moves forward
/// by itself, so a lower version there is a beta rollback somebody made on purpose.
#[tauri::command]
pub async fn check_beta_update(webview: tauri::Webview) -> Result<Option<BetaUpdate>, String> {
    use tauri::Manager;
    use tauri_plugin_updater::UpdaterExt;
    // GitHub's edge caches the download redirect for up to an hour (it carries a one-hour signed
    // link), so for that long after the pointer moves the bare URL can still name the old manifest
    // and a beta install is told it is up to date. A query GitHub ignores makes each check its own
    // cache entry: 1.4.0-rc.5's swap served rc.4 for ~35 minutes without it.
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let url = tauri::Url::parse(&format!("{BETA_MANIFEST}?t={now}")).map_err(|e| e.to_string())?;
    let update = webview
        .updater_builder()
        .endpoints(vec![url])
        .map_err(|e| e.to_string())?
        .version_comparator(|current, remote| remote.version != current)
        .build()
        .map_err(|e| e.to_string())?
        .check()
        .await
        .map_err(|e| e.to_string())?;
    Ok(update.map(|u| BetaUpdate {
        current_version: u.current_version.clone(),
        version: u.version.clone(),
        body: u.body.clone(),
        raw_json: u.raw_json.clone(),
        rid: webview.resources_table().add(u),
    }))
}

/// Open a link from the UI in the real browser. An `<a href>` inside the webview would navigate
/// the app itself off the SPA, with no way back.
#[tauri::command]
pub async fn open_external(url: String) -> Result<(), String> {
    crate::lastfm::open_browser(&url)
}

/// Real quit from the UI (Ctrl+Q / Cmd+Q). Positions are saved by the Exit handler in lib.rs.
#[tauri::command]
pub fn quit_app(app: tauri::AppHandle) {
    app.exit(0);
}

/// Theater mode's fullscreen toggle (#139).
///
/// `setFullscreen` on its own is not enough on Windows. tao decides the client area in
/// WM_NCCALCSIZE: while the window is maximized it clamps the client to the monitor's *work*
/// area, so the "fullscreen" window sits under the taskbar with a frame-thick border around it,
/// and while the window is undecorated-with-shadow it insets the client by the frame thickness.
/// Both are decided before the fullscreen flag is.
///
/// Un-maximizing first got around that, and was wrong (#606): the window shrank to its restored
/// size on the way in, tao saved that as the size to leave fullscreen to, so closing theater
/// showed the small window over the desktop before it maximized again, and the window-state
/// plugin, which records the size of every un-maximized window, took the monitor size for the
/// restored one. So a maximized window stays maximized and only moves, the way Chromium does
/// fullscreen, and `theater_client` overrides tao's WM_NCCALCSIZE while theater is up. On the
/// main thread, where the window messages run inline and the order is guaranteed.
///
/// A window that was fullscreen already when theater opened (macOS's green button, a window
/// manager's shortcut) is left alone both ways, so closing theater doesn't drop the user out of a
/// fullscreen they chose (#485).
#[tauri::command]
pub fn theater_fullscreen(window: tauri::WebviewWindow, on: bool) -> Result<(), String> {
    use std::sync::atomic::{AtomicBool, Ordering};

    static WAS_FULLSCREEN: AtomicBool = AtomicBool::new(false);
    if on {
        let already = window.is_fullscreen().unwrap_or(false);
        WAS_FULLSCREEN.store(already, Ordering::Relaxed);
        if already {
            return Ok(());
        }
    } else if WAS_FULLSCREEN.swap(false, Ordering::Relaxed) {
        return Ok(());
    }

    #[cfg(not(target_os = "windows"))]
    {
        window.set_fullscreen(on).map_err(|e| e.to_string())
    }
    #[cfg(target_os = "windows")]
    {
        use std::sync::Mutex;
        use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
        use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
        use windows::Win32::UI::WindowsAndMessaging::{
            GetWindowRect, IsZoomed, SetWindowPos, SWP_FRAMECHANGED, SWP_NOMOVE, SWP_NOSIZE,
            SWP_NOZORDER, WM_NCCALCSIZE,
        };

        const SUBCLASS_ID: usize = 0x7e_a7_e5;

        /// The whole window is client area while theater is up. WM_NCCALCSIZE hands over the new
        /// window rect in `rgrc[0]`, and returning 0 without touching it makes all of it client.
        /// Installed after tao's subclass, so it runs first and tao's clamp never sees the message.
        unsafe extern "system" fn theater_client(
            hwnd: HWND,
            msg: u32,
            wparam: WPARAM,
            lparam: LPARAM,
            _id: usize,
            _data: usize,
        ) -> LRESULT {
            if msg == WM_NCCALCSIZE && wparam.0 != 0 {
                return LRESULT(0);
            }
            unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
        }

        /// The maximized window's rect, to move it back to: it is still maximized, so nothing
        /// else puts it back on the work area.
        static MAXIMIZED: Mutex<Option<RECT>> = Mutex::new(None);

        let w = window.clone();
        window
            .run_on_main_thread(move || {
                let Ok(hwnd) = w.hwnd() else { return };
                if on {
                    let mut r = RECT::default();
                    let zoomed =
                        unsafe { IsZoomed(hwnd).as_bool() && GetWindowRect(hwnd, &mut r).is_ok() };
                    *MAXIMIZED.lock().unwrap() = zoomed.then_some(r);
                    unsafe {
                        let _ = SetWindowSubclass(hwnd, Some(theater_client), SUBCLASS_ID, 0);
                    }
                    let _ = w.set_fullscreen(true);
                    if let Ok(Some(m)) = w.current_monitor() {
                        let (p, s) = (m.position(), m.size());
                        unsafe {
                            let _ = SetWindowPos(
                                hwnd,
                                None,
                                p.x,
                                p.y,
                                s.width as i32,
                                s.height as i32,
                                SWP_FRAMECHANGED | SWP_NOZORDER,
                            );
                        }
                    }
                } else {
                    let _ = w.set_fullscreen(false);
                    unsafe {
                        let _ = RemoveWindowSubclass(hwnd, Some(theater_client), SUBCLASS_ID);
                    }
                    // The frame change hands WM_NCCALCSIZE back to tao, with its clamp.
                    let (r, flags) = match MAXIMIZED.lock().unwrap().take() {
                        Some(r) => (r, SWP_FRAMECHANGED | SWP_NOZORDER),
                        None => (
                            RECT::default(),
                            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER,
                        ),
                    };
                    unsafe {
                        let _ = SetWindowPos(
                            hwnd,
                            None,
                            r.left,
                            r.top,
                            r.right - r.left,
                            r.bottom - r.top,
                            flags,
                        );
                    }
                }
            })
            .map_err(|e| e.to_string())
    }
}
