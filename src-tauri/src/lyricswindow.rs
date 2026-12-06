//! Floating lyrics: a small transparent window that shows the line being sung over whatever else is
//! on screen.
//!
//! Same SPA as the main window, like the mini player (see mini.rs): the root layout branches on the
//! `lyrics` label, and every playback event is emitted app-wide, so it needs no feed of its own.
//! Unlike the mini player it stands beside the app instead of replacing it: opening it leaves the
//! main window alone, and closing the main window to the tray leaves it up.
//!
//! On GNOME Wayland `always_on_top` and positions are ignored (tao: "Unsupported"); the user pins it
//! with the window menu (Alt+Space). Its title is what that menu and the window switcher show.

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

pub const LABEL: &str = "lyrics";

/// Logical size it opens at. Resizable from there; the text follows the window's height.
const SIZE: (f64, f64) = (640.0, 150.0);
const MIN: (f64, f64) = (240.0, 72.0);

/// Open the window, or close it if it is up.
///
/// **Main thread only**, like [`crate::mini::open`]: GTK wants window creation there.
pub fn toggle(app: &AppHandle) -> Result<(), String> {
    if let Some(w) = app.get_webview_window(LABEL) {
        return w.destroy().map_err(|e| e.to_string());
    }
    let win = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html".into()))
        // Untranslated on purpose, for the same reason as the mini player's: compositor rules
        // match the title, and a language switch must not break them.
        .title("Limusic — Lirik")
        .inner_size(SIZE.0, SIZE.1)
        .min_inner_size(MIN.0, MIN.1)
        .resizable(true)
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        // A square WM shadow around text floating on nothing looks broken.
        .shadow(false)
        // Opening it from the bar or the tray must not take the keyboard from what the user is in.
        .focused(false)
        .visible(false);
    let win = crate::http::proxied(win)
        .build()
        .map_err(|e| format!("couldn't open the floating lyrics: {e}"))?;
    // WebKitGTK's 200px minimum view height, as in mini.rs: without this the window can't be made
    // shorter than that.
    #[cfg(target_os = "linux")]
    let _ = win.with_webview(|wv| {
        use gtk::prelude::WidgetExt;
        wv.inner().set_size_request(1, 1);
    });
    #[cfg(target_os = "linux")]
    crate::tune_webview_labelled(app, LABEL, false);
    win.show().map_err(|e| e.to_string())
}
