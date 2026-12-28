//! Lantun's own wallpaper engine, early: the wallpaper page (`services/wallpaper.rs`) in a window
//! of ours, set behind the desktop icons, on the primary display. Windows, macOS, and Linux on X11;
//! Wayland needs layer-shell, which is not here yet. On Windows the window is hidden while another
//! program is full screen, so the stage isn't drawn for nobody.

use std::sync::atomic::{AtomicU32, Ordering};

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

/// The label the front-end reads to draw the wallpaper page and nothing else.
const LABEL: &str = "wall";
/// Which window is current, so the watcher of a closed one ends.
static TURN: AtomicU32 = AtomicU32::new(0);

/// Put the page at `url` behind the icons, or take it away with `None`.
pub fn set(app: &AppHandle, url: Option<String>) -> Result<(), String> {
    let turn = TURN.fetch_add(1, Ordering::SeqCst) + 1;
    if let Some(w) = app.get_webview_window(LABEL) {
        let _ = w.destroy();
    }
    let Some(url) = url else { return Ok(()) };
    #[cfg(target_os = "linux")]
    if std::env::var_os("WAYLAND_DISPLAY").is_some()
        && std::env::var("GDK_BACKEND").map_or(true, |b| !b.starts_with("x11"))
    {
        return Err("The desktop wallpaper doesn't work on Wayland yet".into());
    }
    let url = url.parse().map_err(|e| format!("wallpaper: {e}"))?;
    let handle = app.clone();
    // A destroyed window keeps its label until the event loop has turned.
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        let app = handle.clone();
        let _ = handle.run_on_main_thread(move || {
            if TURN.load(Ordering::SeqCst) == turn {
                if let Err(e) = build(&app, url) {
                    tracing::warn!("desktop wallpaper: {e}");
                }
            }
        });
        let mut hidden = false;
        while TURN.load(Ordering::SeqCst) == turn {
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
            let Some(w) = handle.get_webview_window(LABEL) else { continue };
            let full = super::mini::other_fullscreen();
            if full != hidden {
                hidden = full;
                let _ = if full { w.hide() } else { w.show() };
            }
        }
    });
    Ok(())
}

fn build(app: &AppHandle, url: tauri::Url) -> Result<(), String> {
    let builder = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::External(url))
        .title("Lantun Wallpaper")
        .decorations(false)
        .resizable(false)
        .skip_taskbar(true)
        .focusable(false)
        .focused(false)
        .shadow(false)
        .visible(false);
    let win = crate::http::proxied(builder).build().map_err(|e| e.to_string())?;
    let done = attach(&win);
    if done.is_err() {
        // Never leave a full-screen window over the user's work.
        let _ = win.destroy();
    }
    done
}

/// Below Finder's icons, on every Space, and deaf to the mouse.
#[cfg(target_os = "macos")]
fn attach(win: &tauri::WebviewWindow) -> Result<(), String> {
    use objc2::{msg_send, runtime::AnyObject};
    let fail = |e: tauri::Error| e.to_string();
    let monitor = win.primary_monitor().map_err(fail)?.ok_or("no display")?;
    win.set_position(*monitor.position()).map_err(fail)?;
    win.set_size(*monitor.size()).map_err(fail)?;
    let ns = win.ns_window().map_err(fail)?;
    // SAFETY: `ns` is this window's live NSWindow, and this runs on the main thread.
    unsafe {
        let ns: &AnyObject = &*(ns as *const AnyObject);
        // kCGDesktopWindowLevel.
        let _: () = msg_send![ns, setLevel: -2147483623isize];
        // CanJoinAllSpaces | Stationary | IgnoresCycle.
        let _: () = msg_send![ns, setCollectionBehavior: 81usize];
    }
    win.show().map_err(fail)?;
    win.set_ignore_cursor_events(true).map_err(fail)
}

/// A window of the desktop type, which X11 window managers keep under everything.
#[cfg(target_os = "linux")]
fn attach(win: &tauri::WebviewWindow) -> Result<(), String> {
    use gtk::prelude::GtkWindowExt;
    let fail = |e: tauri::Error| e.to_string();
    let monitor = win.primary_monitor().map_err(fail)?.ok_or("no display")?;
    let gtk = win.gtk_window().map_err(fail)?;
    // Before it is mapped: a window manager reads the type once.
    gtk.set_type_hint(gtk::gdk::WindowTypeHint::Desktop);
    gtk.stick();
    win.set_position(*monitor.position()).map_err(fail)?;
    win.set_size(*monitor.size()).map_err(fail)?;
    win.show().map_err(fail)?;
    win.set_ignore_cursor_events(true).map_err(fail)
}

/// Make the window a child of the desktop, under the icons.
#[cfg(windows)]
fn attach(win: &tauri::WebviewWindow) -> Result<(), String> {
    use windows::core::{w, BOOL};
    use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::*;

    unsafe extern "system" fn behind_icons(top: HWND, out: LPARAM) -> BOOL {
        // SAFETY: `out` is the `HWND` below, alive for the whole of `EnumWindows`.
        unsafe {
            if FindWindowExW(Some(top), None, w!("SHELLDLL_DefView"), None).is_ok() {
                if let Ok(next) = FindWindowExW(None, Some(top), w!("WorkerW"), None) {
                    *(out.0 as *mut HWND) = next;
                }
            }
        }
        true.into()
    }

    let hwnd = win.hwnd().map_err(|e| e.to_string())?;
    let monitor = win.primary_monitor().map_err(|e| e.to_string())?.ok_or("no display")?;
    let fail = |e: windows::core::Error| e.to_string();
    // SAFETY: window calls on handles just looked up, and on our own window.
    unsafe {
        let progman = FindWindowW(w!("Progman"), None).map_err(fail)?;
        // Asks Explorer to make the layer between the picture and the icons.
        // 24H2 ignores the message without these two numbers.
        SendMessageTimeoutW(progman, 0x052C, WPARAM(0xD), LPARAM(1), SMTO_NORMAL, 1000, None);
        // Windows 11 24H2 keeps the icons inside Progman; before, the layer is a window of its own.
        let icons = FindWindowExW(Some(progman), None, w!("SHELLDLL_DefView"), None).ok();
        let parent = if icons.is_some() {
            progman
        } else {
            let mut layer = HWND::default();
            let _ = EnumWindows(Some(behind_icons), LPARAM(&mut layer as *mut HWND as isize));
            if layer.is_invalid() {
                return Err("Explorer gave no wallpaper layer".into());
            }
            layer
        };
        let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
        SetWindowLongW(hwnd, GWL_STYLE, ((style & !WS_POPUP.0) | WS_CHILD.0) as i32);
        // 24H2 only composes a child of the desktop when it is layered.
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        SetWindowLongW(hwnd, GWL_EXSTYLE, (ex | WS_EX_LAYERED.0) as i32);
        SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA).map_err(fail)?;
        SetParent(hwnd, Some(parent)).map_err(fail)?;
        // The desktop spans every display, from the leftmost and topmost one.
        let (at, size) = (monitor.position(), monitor.size());
        SetWindowPos(
            hwnd,
            icons,
            at.x - GetSystemMetrics(SM_XVIRTUALSCREEN),
            at.y - GetSystemMetrics(SM_YVIRTUALSCREEN),
            size.width as i32,
            size.height as i32,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        )
        .map_err(fail)?;
    }
    Ok(())
}
