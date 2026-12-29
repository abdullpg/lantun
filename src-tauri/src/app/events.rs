//! Window and app events: tray, close-to-tray, quitting.

use super::*;

/// ✕ hides to tray unless the user explicitly set close_to_tray=false (unset → default on).
///
/// Gated by [`tray::available`] at the call site: with no tray to click, hiding would strand the
/// app with no window (#232).
pub(crate) fn close_hides(setting: Option<&str>) -> bool {
    setting != Some("false")
}

/// Minimize tracking and close-to-tray.
pub(crate) fn on_window_event(window: &tauri::Window, event: &tauri::WindowEvent) {
    // Windows/Linux do not tell the page about minimize/restore.
    match event {
        tauri::WindowEvent::Resized(_) | tauri::WindowEvent::Focused(_) => {
            tray::sync_main_visible(window);
        }
        _ => {}
    }
    if let (tauri::WindowEvent::Focused(focused), "main") = (event, window.label()) {
        mini::follow_focus(window.app_handle(), *focused);
    }

    // Close-to-tray: ✕ hides the main window and playback keeps running; real quit is
    // the tray's Quit item (or the "close_to_tray=false" setting). Label-gated: the
    // hidden cipher/PoToken webviews are windows too and must close normally.
    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
        match window.label() {
            "main" => {
                let hide = tray::available()
                    && window
                        .app_handle()
                        .try_state::<Arc<AppState>>()
                        .map(|s| close_hides(s.db.get_setting("close_to_tray").as_deref()))
                        .unwrap_or(true);
                if hide {
                    api.prevent_close();
                    let _ = window.hide();
                    tray::set_main_visible(window.app_handle(), false);
                }
            }
            // Nothing in the widget closes it, but a WM shortcut still can. Turn that into
            // the ordinary "back to the app" path — closing it on its own would leave the
            // app running with no window at all.
            mini::LABEL => {
                api.prevent_close();
                tray::show_main(window.app_handle());
            }
            _ => {}
        }
    }
}

/// macOS reopen and links, quitting with the main window, saving positions on exit.
pub(crate) fn on_run_event(handle: &tauri::AppHandle, event: tauri::RunEvent) {
    // macOS: Clicking the Dock icon when close-to-tray hid the window brings it back.
    #[cfg(target_os = "macos")]
    if let tauri::RunEvent::Reopen { .. } = &event {
        tray::show_main(handle);
    }

    // macOS: custom-scheme links (`limusic://...`) arrive via Apple Events rather than argv.
    #[cfg(target_os = "macos")]
    if let tauri::RunEvent::Opened { urls } = &event {
        dispatch_open_links(handle, urls.iter().map(ToString::to_string).collect());
    }

    // The hidden cipher/PoToken webviews are windows too, so closing the main window no
    // longer auto-exits the app. Quit when the main window is destroyed.
    if let tauri::RunEvent::WindowEvent { label, event: tauri::WindowEvent::Destroyed, .. } = &event
    {
        if label == "main" {
            handle.exit(0);
        } else if label == mini::LABEL {
            // The island is destroyed, not closed: its page never gets to unsubscribe.
            if let Some(state) = handle.try_state::<Arc<AppState>>() {
                let state = state.inner().clone();
                std::thread::spawn(move || spectrum::set(state, mini::LABEL, None));
            }
        }
    }

    // The single place that saves positions on exit. It covers `app.exit`,
    // `request_restart`, the main window closing, and macOS Cmd+Q from the native menu.
    if let tauri::RunEvent::Exit = &event {
        if let Some(state) = handle.try_state::<Arc<AppState>>() {
            state.flush_position();
        }
        mini::save_position(handle);
    }
}
