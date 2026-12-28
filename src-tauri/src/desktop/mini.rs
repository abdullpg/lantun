//! Mini player: a small always-on-top widget that stands in for the main window.
//!
//! It loads the same SPA as the main window — the root layout branches on the window label — so
//! there is no second bundle and no second copy of the playback state: every event this app emits
//! is global (`app.emit`, never `emit_to`), so both webviews are driven by the same stream.
//!
//! Opening it hides the main window; the app keeps running in the tray. Coming back is always
//! [`crate::tray::show_main`] — the widget's restore button, a tray click, the tray menu and a
//! second launch all land there, so they cannot drift apart.
//!
//! ponytail: a second webview costs a second WebKit web process. Resizing the main window in place
//! would be cheaper, but it throws away everything the app has rendered on every toggle. Revisit
//! only if idle memory in mini mode ever matters more than an instant restore.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

use crate::state::AppState;

pub const LABEL: &str = "mini";

/// Logical sizes of the widget, full and compact (#301). Not user-resizable: it's a pill, not a
/// window you arrange, and its own shrink/expand button is the only way between the two.
const FULL: (f64, f64) = (600.0, 200.0);
const COMPACT: (f64, f64) = (360.0, 104.0);
/// `"true"` while the user wants it compact. Sticky: the widget reopens at the size it was left.
const COMPACT_KEY: &str = "mini_compact";
/// The island: cover, title, a few buttons and the sung line, stuck to the top middle of the screen.
/// The window keeps this size: the page draws the resting pill and the opening inside it, and lets
/// clicks through around the pill, so nothing is ever resized under the pointer. It is not dragged,
/// so it keeps no spot of its own, and switching back returns the card to where it was. It is the
/// shape the widget takes until the user picks the card.
/// Both island sizes are the page's 400px layout drawn at 0.85 (`ISLAND_ZOOM` in MiniPlayer).
const ISLAND: (f64, f64) = (340.0, 85.0);
/// The island with its search or playlists open: taller, from the same top edge.
const ISLAND_OPEN: (f64, f64) = (340.0, 357.0);
/// `"left"` or `"right"` of the top edge; anything else is the middle.
const SPOT_KEY: &str = "island_spot";
const ISLAND_KEY: &str = "mini_island";
/// `"false"` when the island should not show by itself.
const AUTO_KEY: &str = "island_auto";
/// Set while the island is up on its own, beside the app rather than in its place.
static AUTO: AtomicBool = AtomicBool::new(false);
/// Set while the island waits for a yes or a no: it doesn't leave on its own until answered.
static HELD: AtomicBool = AtomicBool::new(false);
/// How long the app stays out of focus before the island comes down, and how long it takes to leave.
const SETTLE: Duration = Duration::from_millis(500);
const LEAVE: Duration = Duration::from_millis(260);
/// Inset from the screen edge the first time it opens.
const MARGIN: f64 = 24.0;
/// Where the user last dragged it, as physical `"x,y"`. Physical because monitor geometry is, and
/// two displays can disagree on scale factor.
const POS_KEY: &str = "mini_position";
/// Show the widget anyway if its page never says it is ready.
const REVEAL_TIMEOUT: Duration = Duration::from_secs(3);
/// When the widget being built was asked for, for the log line in [`reveal`].
static ASKED: Mutex<Option<Instant>> = Mutex::new(None);

/// Build (or re-show) the widget. A fresh one stays hidden until its page calls [`reveal`]: a new
/// web process takes a few hundred ms to draw, and swapping before that left a blank screen.
///
/// **Main thread only** — GTK wants window creation there, same rule as the login and cipher
/// webviews. `commands::open_mini` does the hop.
pub fn open(app: &AppHandle) -> Result<(), String> {
    // Asked for by hand: it is the user's widget from here on.
    AUTO.store(false, Ordering::SeqCst);
    if let Some(win) = app.get_webview_window(LABEL) {
        let _ = win.set_focusable(true);
        let shape = size(app);
        reshape(app, &win, shape, is_island(app))?;
        reveal(app);
    } else {
        build(app)?;
    }
    Ok(())
}

/// The main window lost or got back the keyboard. Out of focus with something to play (minimized,
/// closed to the tray, or behind another app) the island comes down from the top; back, it goes up.
pub fn follow_focus(app: &AppHandle, focused: bool) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if focused {
            leave(&app).await;
            return;
        }
        tokio::time::sleep(SETTLE).await;
        let Some(state) = app.try_state::<Arc<AppState>>() else { return };
        if state.db.get_setting(AUTO_KEY).as_deref() == Some("false")
            || state.shown_item().await.is_none()
        {
            return;
        }
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            // Focus moved to a window of ours (a dialog, the sign-in page) is not leaving the app.
            let ours = handle.webview_windows().values().any(|w| w.is_focused().unwrap_or(false));
            if ours || handle.get_webview_window(LABEL).is_some() {
                return;
            }
            AUTO.store(true, Ordering::SeqCst);
            if let Err(e) = build(&handle) {
                AUTO.store(false, Ordering::SeqCst);
                tracing::warn!("island: {e}");
            }
        });
    });
}

/// Send an island that came by itself back up, then take it down.
async fn leave(app: &AppHandle) {
    if !AUTO.load(Ordering::SeqCst) || HELD.load(Ordering::SeqCst) {
        return;
    }
    let _ = app.emit_to(LABEL, "island-leave", ());
    tokio::time::sleep(LEAVE).await;
    if AUTO.swap(false, Ordering::SeqCst) {
        if let Some(w) = app.get_webview_window(LABEL) {
            let _ = w.destroy();
        }
    }
}

/// Make the widget's window, hidden until its page is ready. **Main thread only.**
fn build(app: &AppHandle) -> Result<(), String> {
    HELD.store(false, Ordering::SeqCst);
    let auto = AUTO.load(Ordering::SeqCst);
    let asked = Instant::now();
    *ASKED.lock().unwrap() = Some(asked);
    let (w, h) = size(app);
    let win = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html".into()))
        // Distinct from the main window's "Limusic" so compositor window rules (niri, KDE) can
        // match it, and set here because they only read the title the window is created with
        // (#362). Deliberately untranslated: a localised title breaks the rule on a language
        // switch. The app_id can't differ instead, GTK sets that once per process.
        .title("Lantun Mini Player")
        .inner_size(w, h)
        .resizable(false)
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        // One that comes by itself must not take the keyboard from whatever the user turned to.
        .focusable(!auto)
        .focused(!auto)
        // A square WM shadow around a rounded transparent window looks broken.
        .shadow(false)
        // Tauri's own file drop would swallow a link dragged onto the island: the page takes it.
        .disable_drag_drop_handler()
        // Positioned before it is shown, so it never flashes wherever the WM guessed first.
        .visible(false);
    let win = crate::http::proxied(win)
        .build()
        .map_err(|e| format!("couldn't open the mini player: {e}"))?;

    // WebKitGTK's view keeps a 200px minimum height and GTK sizes the window to fit it, so on
    // Linux the 180px widget came out 200 and the compact one couldn't shrink at all. Without
    // the view's own size request, the window's size is the only one left. Synchronous here:
    // this runs on the main thread, so it lands before the window is first shown.
    #[cfg(target_os = "linux")]
    let _ = win.with_webview(|wv| {
        use gtk::prelude::WidgetExt;
        wv.inner().set_size_request(1, 1);
    });
    if let Some(p) = placement(app, &win, (w, h), is_island(app)) {
        let _ = win.set_position(p);
    }
    // Same treatment as the main window: this is a second web process, and it needs the media
    // and 3D stacks even less than the app does.
    #[cfg(target_os = "linux")]
    crate::tune_webview_labelled(app, LABEL, false);
    tracing::debug!(ms = asked.elapsed().as_millis() as u64, "mini: webview built");
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(REVEAL_TIMEOUT).await;
        let app = handle.clone();
        let _ = handle.run_on_main_thread(move || reveal(&app));
    });
    Ok(())
}

/// Swap the app for the built widget. **Main thread only.** No-op without one.
pub fn reveal(app: &AppHandle) {
    let Some(w) = app.get_webview_window(LABEL) else { return };
    let asked = ASKED.lock().unwrap().take();
    // Come by itself: shown beside the app, which stays as it is.
    if AUTO.load(Ordering::SeqCst) {
        let _ = w.show();
        return;
    }
    // Already up and the app already out of the way: the late timeout, nothing to do.
    let main = app.get_webview_window("main").filter(|m| m.is_visible().unwrap_or(false));
    if main.is_none() && w.is_visible().unwrap_or(false) {
        return;
    }
    let _ = w.show();
    let _ = w.set_focus();
    // Last, and only once the widget is actually up: a failed build must not leave the app with
    // no window at all, reachable only from the tray.
    if let Some(main) = main {
        let _ = main.hide();
        crate::tray::set_main_visible(app, false);
    }
    if let Some(asked) = asked {
        tracing::debug!(ms = asked.elapsed().as_millis() as u64, "mini: shown");
    }
}

/// Switch the widget between its full and compact size, and remember the choice. The widget's
/// layout follows its window's width, so the resize is the whole switch: there is no second copy
/// of the mode in the webview to disagree with this one.
pub fn set_compact(app: &AppHandle, compact: bool) -> Result<(), String> {
    let win = app.get_webview_window(LABEL).ok_or("the mini player isn't open")?;
    let (w, h) = if compact { COMPACT } else { FULL };
    let scale = win.scale_factor().map_err(|e| e.to_string())?;
    let new = PhysicalSize::new((w * scale).round() as u32, (h * scale).round() as u32);
    // Read before the resize: afterwards the old size may already be gone.
    let to = match (win.outer_position(), win.outer_size(), win.current_monitor()) {
        (Ok(pos), Ok(old), Ok(Some(m))) => Some(anchored(pos, old, new, *m.position(), *m.size())),
        _ => None,
    };
    win.set_size(new).map_err(|e| e.to_string())?;
    // A no-op on Wayland, where the compositor keeps the top-left corner where it was.
    if let Some(p) = to {
        let _ = win.set_position(p);
    }
    if let Some(state) = app.try_state::<Arc<AppState>>() {
        state.db.set_setting(COMPACT_KEY, if compact { "true" } else { "false" });
    }
    Ok(())
}

fn flag(app: &AppHandle, key: &str) -> bool {
    app.try_state::<Arc<AppState>>()
        .and_then(|s| s.db.get_setting(key))
        .is_some_and(|v| v == "true")
}

fn is_island(app: &AppHandle) -> bool {
    AUTO.load(Ordering::SeqCst)
        || app
            .try_state::<Arc<AppState>>()
            .is_some_and(|s| s.db.get_setting(ISLAND_KEY).is_none_or(|v| v != "false"))
}

/// The size to open at: whichever the user left it at.
fn size(app: &AppHandle) -> (f64, f64) {
    if is_island(app) {
        ISLAND
    } else if flag(app, COMPACT_KEY) {
        COMPACT
    } else {
        FULL
    }
}

/// Turn the widget into the island, or back into the card it was. **Main thread not needed**: it
/// only resizes and moves a window that is already up.
pub fn set_island(app: &AppHandle, island: bool) -> Result<(), String> {
    let win = app.get_webview_window(LABEL).ok_or("the mini player isn't open")?;
    // Where it stands now belongs to the shape it is leaving.
    save_position(app);
    // Choosing a shape makes it the user's widget, which stays.
    AUTO.store(false, Ordering::SeqCst);
    let _ = win.set_focusable(true);
    if let Some(state) = app.try_state::<Arc<AppState>>() {
        state.db.set_setting(ISLAND_KEY, if island { "true" } else { "false" });
    }
    let shape = size(app);
    reshape(app, &win, shape, island)
}

/// Keep the island up while it has a question open. Answered with the app back in front, an island
/// that came by itself leaves then.
pub fn hold(app: &AppHandle, on: bool) {
    HELD.store(on, Ordering::SeqCst);
    let main_focused =
        app.get_webview_window("main").is_some_and(|w| w.is_focused().unwrap_or(false));
    if !on && main_focused {
        let app = app.clone();
        tauri::async_runtime::spawn(async move { leave(&app).await });
    }
}

/// Grow the island for its panel, or shrink it back. `typing`: the search box needs the keyboard,
/// which an island that came by itself was built not to take.
pub fn set_island_panel(app: &AppHandle, open: bool, typing: bool) -> Result<(), String> {
    let win = app.get_webview_window(LABEL).ok_or("the mini player isn't open")?;
    if !is_island(app) {
        return Ok(());
    }
    let (w, h) = if open { ISLAND_OPEN } else { ISLAND };
    let scale = win.scale_factor().map_err(|e| e.to_string())?;
    win.set_size(PhysicalSize::new((w * scale).round() as u32, (h * scale).round() as u32))
        .map_err(|e| e.to_string())?;
    if open && typing {
        let _ = win.set_focusable(true);
        let _ = win.set_focus();
    } else if !open && AUTO.load(Ordering::SeqCst) {
        let _ = win.set_focusable(false);
    }
    Ok(())
}

/// Move the island into the screen's corner, where it rests as a thin glowing line, or back.
pub fn set_island_tuck(app: &AppHandle, on: bool) -> Result<(), String> {
    let win = app.get_webview_window(LABEL).ok_or("the mini player isn't open")?;
    if !is_island(app) {
        return Ok(());
    }
    let Some(mut p) = placement(app, &win, ISLAND, true) else { return Ok(()) };
    if on {
        if let Ok(Some(m)) = win.current_monitor() {
            let area = m.work_area();
            let right = app
                .try_state::<Arc<AppState>>()
                .is_some_and(|s| s.db.get_setting(SPOT_KEY).as_deref() == Some("right"));
            let free = area.size.width as i32 - win.outer_size().map_or(0, |s| s.width as i32);
            p.x = area.position.x + if right { free } else { 0 };
        }
    }
    win.set_position(p).map_err(|e| e.to_string())
}

/// Is another program covering its whole display (a video, a game, a slideshow)?
#[cfg(windows)]
pub fn other_fullscreen() -> bool {
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetForegroundWindow, GetShellWindow, GetWindowLongW, GetWindowRect,
        GetWindowThreadProcessId, GWL_STYLE, WS_CAPTION,
    };
    // SAFETY: plain queries about a window handle; a stale one only makes them fail.
    unsafe {
        let w = GetForegroundWindow();
        if w.is_invalid() || w == GetShellWindow() {
            return false;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(w, Some(&mut pid));
        let mut class = [0u16; 16];
        let n = GetClassNameW(w, &mut class) as usize;
        // The desktop itself covers the display; so does Lantun's own theater, which isn't "other".
        if pid == std::process::id() || String::from_utf16_lossy(&class[..n]) == "WorkerW" {
            return false;
        }
        // A maximized window keeps its caption style; with an auto-hidden taskbar it covers too.
        if GetWindowLongW(w, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0 {
            return false;
        }
        let mut r = Default::default();
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetWindowRect(w, &mut r).is_err()
            || !GetMonitorInfoW(MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST), &mut m).as_bool()
        {
            return false;
        }
        let d = m.rcMonitor;
        r.left <= d.left && r.top <= d.top && r.right >= d.right && r.bottom >= d.bottom
    }
}

#[cfg(not(windows))]
pub fn other_fullscreen() -> bool {
    false
}

/// Give the window a new size and put it where that shape belongs.
fn reshape(
    app: &AppHandle,
    win: &WebviewWindow,
    (w, h): (f64, f64),
    island: bool,
) -> Result<(), String> {
    let scale = win.scale_factor().map_err(|e| e.to_string())?;
    win.set_size(PhysicalSize::new((w * scale).round() as u32, (h * scale).round() as u32))
        .map_err(|e| e.to_string())?;
    // A no-op on Wayland, which places windows itself.
    if let Some(p) = placement(app, win, (w, h), island) {
        let _ = win.set_position(p);
    }
    Ok(())
}

/// Top-left for a widget going from `old` to `new` size, so it stays against the screen edges it
/// is parked near: shrunk in the bottom-right corner, it stays in that corner instead of leaving a
/// gap below and to the right. Decided per axis by which half of the display its centre is in, so
/// shrinking and growing back always returns it to the same spot.
fn anchored(
    pos: PhysicalPosition<i32>,
    old: PhysicalSize<u32>,
    new: PhysicalSize<u32>,
    origin: PhysicalPosition<i32>,
    display: PhysicalSize<u32>,
) -> PhysicalPosition<i32> {
    let axis = |p: i32, old: u32, new: u32, start: i32, len: u32| {
        let far_half = 2 * p + old as i32 > 2 * start + len as i32;
        if far_half {
            p + old as i32 - new as i32
        } else {
            p
        }
    };
    PhysicalPosition::new(
        axis(pos.x, old.width, new.width, origin.x, display.width),
        axis(pos.y, old.height, new.height, origin.y, display.height),
    )
}

/// Remember where the widget currently sits. No-op when it isn't up. Its own function because
/// quitting from the tray is a way down that never reaches [`close`].
pub fn save_position(app: &AppHandle) {
    let Some(w) = app.get_webview_window(LABEL) else { return };
    // The island has one place and is never dragged: nothing to remember.
    if is_island(app) {
        return;
    }
    if let (Ok(p), Some(state)) = (w.outer_position(), app.try_state::<Arc<AppState>>()) {
        state.db.set_setting(POS_KEY, &format!("{},{}", p.x, p.y));
    }
}

/// Take the widget down, remembering where it ended up. Callable from any thread; bringing the
/// main window back is [`crate::tray::show_main`]'s job, which is what calls this.
pub fn close(app: &AppHandle) {
    if app.get_webview_window(LABEL).is_none() {
        return;
    }
    save_position(app);
    AUTO.store(false, Ordering::SeqCst);
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(w) = handle.get_webview_window(LABEL) {
            let _ = w.destroy();
        }
    });
}

/// Where to put it: the last position if that spot still exists (a display can be unplugged
/// between sessions), otherwise the bottom-right of whichever display the app is on (the top
/// middle for the island).
fn placement(
    app: &AppHandle,
    win: &WebviewWindow,
    size: (f64, f64),
    island: bool,
) -> Option<PhysicalPosition<i32>> {
    if island {
        return default_spot(app, win, size, true);
    }
    app.try_state::<Arc<AppState>>()
        .and_then(|s| s.db.get_setting(POS_KEY))
        .and_then(|v| parse_pos(&v))
        .filter(|p| on_a_display(win, *p, win.outer_size().unwrap_or_default()))
        .or_else(|| default_spot(app, win, size, false))
}

/// `"x,y"` in physical pixels, as [`close`] wrote it.
fn parse_pos(s: &str) -> Option<PhysicalPosition<i32>> {
    let (x, y) = s.split_once(',')?;
    Some(PhysicalPosition::new(x.trim().parse().ok()?, y.trim().parse().ok()?))
}

/// Is a window at `p`, this size, on a display that is currently connected? Its middle has to be.
/// A corner is not enough: one can sit on a display with only the invisible resize border showing,
/// which is how the main window came back off-screen after a monitor layout change (#459).
pub(crate) fn on_a_display(
    win: &WebviewWindow,
    p: PhysicalPosition<i32>,
    size: PhysicalSize<u32>,
) -> bool {
    let mid = middle(p, size);
    win.available_monitors()
        .is_ok_and(|monitors| monitors.iter().any(|m| contains(*m.position(), *m.size(), mid)))
}

/// Where and how big a window of `outer` size has to be to sit inside a display's work area, or
/// `None` when it already fits. Only a window bigger than the whole display counts, so one that
/// was dragged a little under the taskbar, or snapped with its invisible border overhanging, stays
/// as the user left it. The result is centered on the work area (#984).
pub(crate) fn fit_into(
    outer: PhysicalSize<u32>,
    display: PhysicalSize<u32>,
    area_pos: PhysicalPosition<i32>,
    area: PhysicalSize<u32>,
) -> Option<(PhysicalPosition<i32>, PhysicalSize<u32>)> {
    if outer.width <= display.width && outer.height <= display.height {
        return None;
    }
    let size = PhysicalSize::new(outer.width.min(area.width), outer.height.min(area.height));
    let at = PhysicalPosition::new(
        area_pos.x + (area.width - size.width) as i32 / 2,
        area_pos.y + (area.height - size.height) as i32 / 2,
    );
    Some((at, size))
}

fn middle(p: PhysicalPosition<i32>, size: PhysicalSize<u32>) -> PhysicalPosition<i32> {
    PhysicalPosition::new(p.x + size.width as i32 / 2, p.y + size.height as i32 / 2)
}

/// Bottom-right (the island: top middle) of the display the main window is on, inside its *work
/// area* so a taskbar or dock doesn't end up sitting on top of the widget.
fn default_spot(
    app: &AppHandle,
    win: &WebviewWindow,
    (w, h): (f64, f64),
    island: bool,
) -> Option<PhysicalPosition<i32>> {
    let anchor = app.get_webview_window("main").unwrap_or_else(|| win.clone());
    let m = anchor
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| anchor.primary_monitor().ok().flatten())?;
    let area = m.work_area();
    let px = |logical: f64| (logical * m.scale_factor()).round() as i32;
    if island {
        let free = area.size.width as i32 - px(w);
        let spot = app.try_state::<Arc<AppState>>().and_then(|s| s.db.get_setting(SPOT_KEY));
        let along = match spot.as_deref() {
            Some("left") => 0,
            // Short of the edge: the minimize, maximize and close buttons of a window sit there.
            Some("right") => free - px(60.0),
            _ => free / 2,
        };
        return Some(PhysicalPosition::new(area.position.x + along, area.position.y));
    }
    Some(PhysicalPosition::new(
        area.position.x + area.size.width as i32 - px(w + MARGIN),
        area.position.y + area.size.height as i32 - px(h + MARGIN),
    ))
}

/// Point-in-rect, physical pixels. Its own function because a second monitor placed left of or
/// above the primary has a negative origin, which is exactly the case that goes wrong.
fn contains(
    origin: PhysicalPosition<i32>,
    size: PhysicalSize<u32>,
    p: PhysicalPosition<i32>,
) -> bool {
    (origin.x..origin.x + size.width as i32).contains(&p.x)
        && (origin.y..origin.y + size.height as i32).contains(&p.y)
}

#[cfg(test)]
mod tests {
    use super::{anchored, contains, fit_into, middle, parse_pos};
    use tauri::{PhysicalPosition, PhysicalSize};

    #[test]
    fn parses_what_close_wrote() {
        assert_eq!(parse_pos("120,64"), Some(PhysicalPosition::new(120, 64)));
        // A monitor left of the primary gives negative coordinates.
        assert_eq!(parse_pos("-1800,-200"), Some(PhysicalPosition::new(-1800, -200)));
        assert_eq!(parse_pos("garbage"), None);
        assert_eq!(parse_pos("12,"), None);
    }

    #[test]
    fn point_lands_on_the_right_display() {
        let primary = (PhysicalPosition::new(0, 0), PhysicalSize::new(1920u32, 1080));
        // Second monitor to the *left* of the primary: origin is negative.
        let left = (PhysicalPosition::new(-1920, 0), PhysicalSize::new(1920u32, 1080));

        assert!(contains(primary.0, primary.1, PhysicalPosition::new(1300, 800)));
        assert!(!contains(primary.0, primary.1, PhysicalPosition::new(-500, 800)));
        assert!(contains(left.0, left.1, PhysicalPosition::new(-500, 800)));
        // Right/bottom edges are exclusive — that pixel belongs to the next display.
        assert!(!contains(primary.0, primary.1, PhysicalPosition::new(1920, 500)));
        assert!(!contains(primary.0, primary.1, PhysicalPosition::new(500, 1080)));
    }

    #[test]
    fn a_window_counts_by_its_middle() {
        // #459: the window was saved maximized on a laptop display that sat right of monitor A,
        // then restored with A as the only display at that height.
        let a = (PhysicalPosition::new(0, 0), PhysicalSize::new(1920u32, 1080));
        let (at, size) = (PhysicalPosition::new(1911, -9), PhysicalSize::new(1900u32, 1008));
        // Its bottom-left corner is inside A, which is all the window-state plugin checks...
        assert!(contains(a.0, a.1, PhysicalPosition::new(at.x, at.y + size.height as i32)));
        // ...but its middle is on nothing.
        assert!(!contains(a.0, a.1, middle(at, size)));
        // Maximized on A, the frame overhangs every edge by its border and still counts.
        let maxed = middle(PhysicalPosition::new(-9, -9), PhysicalSize::new(1938, 1098));
        assert!(contains(a.0, a.1, maxed));
    }

    #[test]
    fn resizing_keeps_the_nearest_screen_edges() {
        let full = PhysicalSize::new(560u32, 180);
        let small = PhysicalSize::new(320u32, 88);
        let at = |x, y| PhysicalPosition::new(x, y);
        let shrink = |p, origin, display| anchored(p, full, small, origin, display);
        let grow = |p, origin, display| anchored(p, small, full, origin, display);
        let fhd = PhysicalSize::new(1920u32, 1080);

        // Bottom-right (the default spot): right and bottom edges stay put.
        assert_eq!(shrink(at(1336, 876), at(0, 0), fhd), at(1576, 968));
        // Top-left: nothing moves.
        assert_eq!(shrink(at(24, 24), at(0, 0), fhd), at(24, 24));
        // Top-right: only the right edge is held.
        assert_eq!(shrink(at(1336, 24), at(0, 0), fhd), at(1576, 24));
        // Same corner on a display left of the primary, where the origin is negative.
        assert_eq!(shrink(at(-584, 876), at(-1920, 0), fhd), at(-344, 968));

        // Shrinking and growing back is a round trip, wherever it sits.
        for (p, origin) in
            [(at(1336, 876), at(0, 0)), (at(24, 24), at(0, 0)), (at(900, 300), at(0, 0))]
        {
            assert_eq!(grow(shrink(p, origin, fhd), origin, fhd), p);
        }
    }

    #[test]
    fn a_window_bigger_than_its_display_shrinks_onto_it() {
        let at = |x, y| PhysicalPosition::new(x, y);
        // #984: a 1080p landscape display with a 48 px taskbar, and a window saved at the size of
        // two displays side by side.
        let display = PhysicalSize::new(1920u32, 1080);
        let (area_at, area) = (at(0, 0), PhysicalSize::new(1920u32, 1032));
        let fit = |outer| fit_into(outer, display, area_at, area);

        assert_eq!(
            fit(PhysicalSize::new(3360, 2560)),
            Some((at(0, 0), PhysicalSize::new(1920, 1032)))
        );
        // Too tall only: the width is kept and the window centered.
        assert_eq!(
            fit(PhysicalSize::new(1200, 1400)),
            Some((at(360, 0), PhysicalSize::new(1200, 1032)))
        );
        // Fits the display, even if it runs under the taskbar: left alone.
        assert_eq!(fit(PhysicalSize::new(1200, 800)), None);
        assert_eq!(fit(PhysicalSize::new(1920, 1046)), None);

        // A portrait display left of the primary: negative origin.
        let portrait = PhysicalSize::new(1440u32, 2560);
        let (p_at, p_area) = (at(-1440, -740), PhysicalSize::new(1440u32, 2512));
        assert_eq!(
            fit_into(PhysicalSize::new(3360, 2560), portrait, p_at, p_area),
            Some((at(-1440, -740), PhysicalSize::new(1440, 2512)))
        );
    }
}
