//! The music video surface.

use super::*;

/// Resolve the music video for `video_id` and hand back a `limusicvideo://` URL the player view
/// can put in a `<video src>`. `None` when YouTube has no usable video stream for it, which is the
/// ordinary answer for a song and leaves the artwork in place. The real googlevideo URL never
/// leaves Rust (context/11).
#[tauri::command]
pub async fn video_stream(
    state: St<'_>,
    video_id: String,
    max_height: i32,
) -> Result<Option<String>, String> {
    if crate::local::is_local_song(&video_id) {
        return Ok(None);
    }
    // Already resolved and still live: the loopback URL is a pure function of the videoId, so
    // there is nothing left to do. Re-resolving costs up to two `/player` round trips, and the
    // player view pays them on every reopen otherwise.
    if state.video_url(&video_id).is_some() {
        return Ok(crate::videoproxy::url_for(&video_id));
    }
    // The webview picks the height from its own box, so clamp it here rather than trusting it.
    let max_height = max_height.clamp(144, 1080);
    match state.orchestrator.resolve_video(&video_id, max_height, &state.disabled_clients()).await {
        Some(url) => {
            state.put_video_url(&video_id, url);
            Ok(crate::videoproxy::url_for(&video_id))
        }
        None => Ok(None),
    }
}

/// The glow around the music video, where mpv draws the picture (Linux): the newest small frame
/// other than `after` (nativevideo.rs has the layout), or nothing if none came within a quarter
/// second. Raw bytes, so the ~22 KB a frame skips JSON both ways.
#[tauri::command]
pub async fn ambient_frame(after: u32) -> tauri::ipc::Response {
    #[cfg(any(target_os = "linux", windows))]
    let frame = crate::nativevideo::next_frame(after).await.map(|f| f.to_vec());
    // Typed: on macOS a bare `None` leaves nothing to infer from, and the PR checks only build on
    // Linux, so this broke rc.3's Windows and macOS builds with every check green.
    #[cfg(not(any(target_os = "linux", windows)))]
    let frame: Option<Vec<u8>> = {
        let _ = after;
        None
    };
    tauri::ipc::Response::new(frame.unwrap_or_default())
}

/// Where the page's hole for the music video is (`[x, y, w, h]`, CSS pixels, viewport-relative),
/// or `None` when it has none. mpv draws the picture there, underneath the webview
/// (nativevideo.rs, nativevideo_windows.rs). `false` means no picture is up, and for a rect that
/// there never will be: the page falls back to the `<video>` element. `dpr` is the page's
/// `devicePixelRatio`, which Windows needs for the page zoom; Linux gets it from `vw`, the page's
/// `innerWidth`, against the webview's own width.
#[tauri::command]
pub async fn native_video_rect(
    app: tauri::AppHandle,
    state: St<'_>,
    rect: Option<[f64; 4]>,
    dpr: Option<f64>,
    vw: Option<f64>,
) -> Result<bool, String> {
    #[cfg(target_os = "linux")]
    {
        let _ = dpr;
        Ok(crate::nativevideo::set_rect(&app, state.inner().clone(), rect, vw).await)
    }
    #[cfg(windows)]
    let _ = vw;
    #[cfg(windows)]
    return Ok(
        crate::nativevideo::set_rect(&app, state.inner().clone(), rect, dpr.unwrap_or(1.0)).await
    );
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        let _ = (app, state, rect, dpr, vw);
        Ok(false)
    }
}

/// Forget a resolved music-video URL, so the next `video_stream` for this id resolves a fresh one.
/// The player view calls this when the `<video>` element fails to load, which is what an expired
/// or revoked googlevideo link looks like from the webview. It also sends that track's next resolve
/// to VISIONOS first, so a WEB_REMIX URL that failed is not rebuilt from the same reply.
#[tauri::command]
pub async fn forget_video_stream(state: St<'_>, video_id: String) -> Result<(), String> {
    state.forget_video_url(&video_id);
    state.orchestrator.mark_video_failed(&video_id);
    Ok(())
}

/// Who draws the window frame, as the SPA needs to know it (issue #65). Read-only, derived: the
/// stored `system_titlebar` preference on Linux/Windows, and always `overlay` on macOS, where the
/// traffic lights come from `tauri.macos.conf.json`'s `titleBarStyle: Overlay` and there is no
/// preference to make. Anything but `off` means the app hides its own window buttons, drops its
/// corner rounding and leaves resizing to the compositor.
pub(super) fn native_chrome(db: &crate::db::Db) -> &'static str {
    if cfg!(target_os = "macos") {
        "overlay"
    } else if db.get_setting("system_titlebar").as_deref() == Some("true") {
        "on"
    } else {
        "off"
    }
}
