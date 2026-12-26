//! Linux: WebKitGTK tuning and the graphics and display workarounds.

use super::*;

/// Hand glibc's freed-but-retained heap back to the OS every few minutes.
///
/// glibc gives each thread its own arena and never returns those pages on `free`, so this process
/// (45 threads across tokio, GTK, mpv and souvlaki) accumulates empty heap it will never reuse.
/// Measured against a running 0.3.2 build: `malloc_trim(0)` dropped it from 211 MiB to 160 MiB PSS
/// and the slack came back at roughly 15 MiB per 15 minutes, so a periodic trim keeps it flat.
///
/// ponytail: trim only. `mallopt(M_ARENA_MAX, 2)` would cap the sprawl at the source, but it
/// serialises allocation across all those threads for a win the trim already gets. Reach for it
/// only if RSS starts climbing between trims.
#[cfg(target_os = "linux")]
pub(crate) fn spawn_heap_trimmer() {
    tauri::async_runtime::spawn(async {
        loop {
            tokio::time::sleep(Duration::from_secs(180)).await;
            // Safe: no arguments, no allocation, glibc walks its own arenas.
            unsafe { libc::malloc_trim(0) };
        }
    });
}

/// Pull WebKitGTK off its full-browser defaults, which wry never touches.
///
/// **Caches.** WebKitGTK defaults to `WEBKIT_CACHE_MODEL_WEB_BROWSER` ("cache a very large number of
/// resources and previously viewed content"), sized against total system RAM. A music client
/// browsing YTM shelves fills that with thumbnails: measured 627 MiB of on-disk WebKitCache and a
/// web process that would not give the memory back (`malloc_trim` there freed 1 MiB, so it is all
/// live cache). `DocumentBrowser` keeps a working cache but drops dead resources instead of
/// hoarding them. wry also hard-enables the back/forward page cache (`webkitgtk/mod.rs:438`), which
/// keeps whole previous documents alive; this is a SvelteKit SPA doing client-side routing, so it
/// never gets a back/forward navigation to restore and that memory is pure waste.
///
/// **Subsystems.** Audio is libmpv's job and the UI has no `<audio>`, `AudioContext`,
/// `getUserMedia` or WebGL anywhere in it (only 2D canvas, in `theme.svelte.ts`), yet every web
/// process boots the media and 3D stacks regardless: GStreamer, libLLVM and Mesa's gallium are all
/// mapped into it. Measured A/B in `cargo tauri dev`, same build otherwise, home feed loaded:
/// **259 MiB → 247 MiB** PSS at T+180s (236 → 223 at T+60s).
///
/// `media` is the one exception, and only the main window passes `true`: the player view draws a
/// `<video>` for music videos (plan 031). That is a plain `<video src>`, so `mediasource`,
/// `media_stream`, `media_capabilities`, `encrypted_media`, `webaudio`, `webrtc` and `webgl` all
/// stay off. The mini player has no video surface, so it keeps the whole media stack off. WebGL
/// comes back on in the main window only while the ambient light is on ([`set_webgl`]).
///
/// Applies to one webview, because WebKit settings are per-view: the main window and the mini
/// player each cost their own web process, so each has to be told. The hidden cipher/PoToken
/// webviews are deliberately left at the defaults, since the fingerprinting code they exist to run
/// is entitled to probe whatever it likes.
#[cfg(target_os = "linux")]
pub(crate) fn tune_webview(win: &tauri::WebviewWindow, media: bool) {
    use webkit2gtk::{
        CacheModel, NetworkProxyMode, NetworkProxySettings, SettingsExt, WebContextExt, WebViewExt,
        WebsiteDataManagerExt,
    };

    let label = win.label().to_owned();
    let res = win.with_webview(move |wv| {
        let webview = wv.inner();
        // Context-wide, so the second call is a no-op. Set here anyway: whichever window comes up
        // first should not depend on the other existing.
        if let Some(ctx) = WebViewExt::context(&webview) {
            ctx.set_cache_model(CacheModel::DocumentBrowser);
            // The proxy setting, for what the webviews load themselves (#465). Not tauri's
            // `proxy_url`: wry gives WebKit no bypass list, and WebKit then sends loopback through
            // the proxy too (unlike WebView2), so the dev server and the music-video proxy would
            // be out of reach of a remote one.
            if let (Some(url), Some(dm)) = (http::webview_proxy(), ctx.website_data_manager()) {
                let bypass = ["localhost", "127.0.0.0/8", "::1"];
                let mut proxy = NetworkProxySettings::new(Some(url.as_str()), &bypass);
                dm.set_network_proxy_settings(NetworkProxyMode::Custom, Some(&mut proxy));
            }
        }
        if let Some(settings) = WebViewExt::settings(&webview) {
            settings.set_enable_page_cache(false);
            settings.set_enable_media(media);
            settings.set_enable_mediasource(false);
            settings.set_enable_media_stream(false);
            settings.set_enable_media_capabilities(false);
            settings.set_enable_encrypted_media(false);
            settings.set_enable_webaudio(false);
            settings.set_enable_webrtc(false);
            settings.set_enable_webgl(false);
            settings.set_enable_html5_database(false); // WebSQL. localStorage is a separate switch.

            // Two-finger swipe to go back (#302). WebKit walks its own back/forward list, which
            // for this SPA is SvelteKit's pushState entries: the same ones the titlebar's back
            // button steps through. It only fires once a horizontal scroller has run out, so the
            // shelves keep their swipes. Windows has this on by default; macOS would need
            // WKWebView's allowsBackForwardNavigationGestures, which wry does not expose.
            settings.set_enable_back_forward_navigation_gestures(true);

            // Speculative loading (2.52+): after every batch of DOM writes WebKit walks all the
            // document's links to see whether a speculation rule now matches one. The app has no
            // such rules and nothing to prefetch, and a page that writes the DOM every frame (the
            // lyric sweep, the seek bar) pays the walk every frame. `ui/perf/framecost.py`, player
            // view open with a song playing, 2.52.1: `Document::considerSpeculationRules` in 31%
            // of the web main thread's samples, and 19% of a core with it on against 16% off. Read
            // live, so it needs no restart.
            //
            // Damage propagation (on by default in 2.52) repaints only what WebKit believes
            // changed. Scrolling and moving layers left ghosts of the old frame behind, so whole
            // frames are presented instead.
            // ponytail: costs some GPU work per frame; try it back on with a newer WebKitGTK.
            features_off(
                &settings,
                &[b"SpeculationRulesPrefetch", b"PropagateDamagingInformation"],
            );
        }
        heal_lost_release(&webview);
    });
    match res {
        Ok(()) => {
            tracing::info!(label, media, "webkit: DocumentBrowser cache, page cache + webgl off")
        }
        Err(e) => tracing::warn!(label, error = %e, "webkit tuning failed (continuing)"),
    }
    // Once per webview, like the tuning: a dead or hung web process is logged and the page given
    // back (#807).
    webhealth::watch(win);
}

/// Turns WebKit runtime features off by identifier. Returns whether any was on.
///
/// WebKit's feature list (2.42+) has no binding in webkit2gtk 2.0, so its seven functions come from
/// the already-loaded library by name. A WebKit without one of them, or without a feature, is left
/// alone.
#[cfg(target_os = "linux")]
pub(crate) fn features_off(settings: &webkit2gtk::Settings, off: &[&[u8]]) -> bool {
    use gtk::glib::translate::ToGlibPtr;
    use std::ffi::{c_char, c_int, c_void, CStr};
    type AllFeatures = unsafe extern "C" fn() -> *mut c_void;
    type Length = unsafe extern "C" fn(*mut c_void) -> usize;
    type Get = unsafe extern "C" fn(*mut c_void, usize) -> *mut c_void;
    type Identifier = unsafe extern "C" fn(*mut c_void) -> *const c_char;
    type Enabled = unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_int;
    type SetEnabled = unsafe extern "C" fn(*mut c_void, *mut c_void, c_int);
    type Unref = unsafe extern "C" fn(*mut c_void);

    // SAFETY: all dlsym'd from the WebKitGTK this process already links, each cast to its signature
    // in webkit/WebKitSettings.h and WebKitFeature.h. The list is ours to unref; the features in
    // it are borrowed from the list.
    unsafe {
        let sym = |name: &CStr| libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr());
        let syms = [
            sym(c"webkit_settings_get_all_features"),
            sym(c"webkit_feature_list_get_length"),
            sym(c"webkit_feature_list_get"),
            sym(c"webkit_feature_get_identifier"),
            sym(c"webkit_settings_get_feature_enabled"),
            sym(c"webkit_settings_set_feature_enabled"),
            sym(c"webkit_feature_list_unref"),
        ];
        if syms.iter().any(|s| s.is_null()) {
            return false;
        }
        let all: AllFeatures = std::mem::transmute(syms[0]);
        let length: Length = std::mem::transmute(syms[1]);
        let get: Get = std::mem::transmute(syms[2]);
        let identifier: Identifier = std::mem::transmute(syms[3]);
        let enabled: Enabled = std::mem::transmute(syms[4]);
        let set_enabled: SetEnabled = std::mem::transmute(syms[5]);
        let unref: Unref = std::mem::transmute(syms[6]);

        let raw: *mut webkit2gtk::ffi::WebKitSettings = settings.to_glib_none().0;
        let list = all();
        if list.is_null() {
            return false;
        }
        let mut changed = false;
        for i in 0..length(list) {
            let feature = get(list, i);
            let id = identifier(feature);
            if !id.is_null()
                && off.contains(&CStr::from_ptr(id).to_bytes())
                && enabled(raw.cast(), feature) != 0
            {
                set_enabled(raw.cast(), feature, 0);
                changed = true;
            }
        }
        unref(list);
        changed
    }
}

/// Hands WebKit a left-button release it never got. A titlebar drag starts a compositor move grab
/// (tauri's `start_dragging`, run later on the GTK loop), and the grab eats the release of whichever
/// press it caught. WebKit then still counts the button as down and turns the next press into a
/// `pointermove`, so nothing listening for `pointerdown` sees it: after a double-click on the bar,
/// the first click outside an open dialog didn't close it (#427). A second left press without a
/// release in between can only mean one was lost, so it is sent first. At (-1, -1), so its
/// `mouseup`/`click` land on `<html>` rather than on whatever is now under the old spot.
/// `ui/perf/dragpress.py` shows both the stuck press and this fix on the system WebKitGTK.
#[cfg(target_os = "linux")]
pub(crate) fn heal_lost_release(webview: &webkit2gtk::WebView) {
    use gtk::gdk::{self, glib::translate::ToGlibPtrMut};
    use gtk::prelude::*;
    use std::{cell::Cell, rc::Rc};

    let held = Rc::new(Cell::new(false));
    let on_press = held.clone();
    webview.connect_button_press_event(move |view, e| {
        if e.button() != 1 || e.event_type() != gdk::EventType::ButtonPress {
            return gtk::glib::Propagation::Proceed;
        }
        if on_press.get() {
            let mut release = e.clone();
            // SAFETY: `release` is our own copy of a GdkEventButton; only plain fields change.
            unsafe {
                let raw: *mut gdk::ffi::GdkEventButton = release.to_glib_none_mut().0;
                (*raw).type_ = gdk::ffi::GDK_BUTTON_RELEASE;
                (*raw).x = -1.0;
                (*raw).y = -1.0;
                (*raw).state |= gdk::ffi::GDK_BUTTON1_MASK;
            }
            view.event(&release); // runs the release handler below, which clears `held`
        }
        on_press.set(true);
        gtk::glib::Propagation::Proceed
    });
    webview.connect_button_release_event(move |_, e| {
        if e.button() == 1 {
            held.set(false);
        }
        gtk::glib::Propagation::Proceed
    });
}

/// WebGL in the main window, which [`tune_webview`] turns off: the ambient light draws its glow with
/// it (ui/src/lib/rain/ambient.ts), so it is on exactly while that setting is. WebKit checks the setting
/// when the page asks for a context, so a change applies without a reload.
#[cfg(target_os = "linux")]
pub(crate) fn set_webgl(app: &tauri::AppHandle, on: bool) {
    use webkit2gtk::{SettingsExt, WebViewExt};

    if let Some(win) = app.get_webview_window("main") {
        let _ = win.with_webview(move |wv| {
            if let Some(settings) = WebViewExt::settings(&wv.inner()) {
                settings.set_enable_webgl(on);
            }
        });
    }
}

/// [`tune_webview`] for a window looked up by label. No-op if it isn't up.
#[cfg(target_os = "linux")]
pub(crate) fn tune_webview_labelled(app: &tauri::AppHandle, label: &str, media: bool) {
    if let Some(win) = app.get_webview_window(label) {
        tune_webview(&win, media);
    }
}

/// Gives a transparent webview an opaque background where WebKitGTK 2.54 would leave it invisible
/// (#728). Runs for every webview, from the plugin hook in [`run`].
///
/// When GTK cannot make a GL context, WebKit turns hardware acceleration off ("Disabled hardware
/// acceleration because GTK failed to initialize GL", in the log), and 2.54 then draws a
/// transparent view with only what changed: the window is see-through except whatever just
/// repainted. With `ui/perf/damageprobe.py` and `GDK_GL=disable`, 2.54.2 paints 0.3% of the
/// window, and 99.7% once the background is opaque and the page rebuilt; 2.52.1 paints 99.7% either
/// way. A colour set after the page exists changes nothing, hence the restart. The window loses its
/// rounded corners (black there instead), and native video, which needs GL anyway, falls back to
/// `<video>`. [`relaunch_on_x11`] usually gets GL back first; this is for where it cannot (no
/// XWayland, a backend chosen by hand, no GL on X11 either).
///
/// ponytail: delete once a WebKitGTK release passes `damageprobe.py` under `GDK_GL=disable`.
#[cfg(target_os = "linux")]
pub(crate) fn opaque_without_gl(webview: &tauri::Webview) {
    use webkit2gtk::WebViewExt;

    // SAFETY: takes nothing.
    if unsafe { webkit2gtk::ffi::webkit_get_minor_version() } < 54 {
        return;
    }
    let _ = webview.with_webview(|wv| {
        let view = wv.inner();
        if view.background_color().alpha() >= 1.0 {
            return;
        }
        if gtk_has_gl() {
            return;
        }
        view.set_background_color(&gtk::gdk::RGBA::new(0.0, 0.0, 0.0, 1.0));
        restart_web_process(&view);
    });
}

/// Whether GTK can make a GL context, asked the way WebKit asks before it decides to paint on the
/// CPU (AcceleratedBackingStore.cpp, `gtkCanUseHardwareAcceleration`). Once per process, on the main
/// thread, with GTK initialized.
#[cfg(target_os = "linux")]
pub(crate) fn gtk_has_gl() -> bool {
    use gtk::prelude::{WidgetExt, WidgetExtManual};

    static GL: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *GL.get_or_init(|| {
        let probe = gtk::Window::new(gtk::WindowType::Popup);
        probe.realize();
        let ok = probe.window().is_some_and(|w| w.create_gl_context().is_ok());
        // SAFETY: ours, never shown, and nothing else holds it.
        unsafe { probe.destroy() };
        ok
    })
}

/// Starts this process again on XWayland, where GTK makes its GL context with GLX instead of EGL
/// (#728). Mesa 26.3.1 gives GTK no EGL config on Wayland (mesa#16934), and without GL in GTK,
/// WebKit paints every frame on the CPU: hovers and animations crawl at full HD. A reporter on that
/// Mesa: laggy on Wayland, smooth with `LIMUSIC_GDK_BACKEND=x11`. The price is XWayland's: a blurry
/// window at a fractional scale, and a little more per frame to present.
///
/// `exec`, so it stays one process: an AppImage keeps its mount, and nothing holds the
/// single-instance name yet. It gets the environment it was launched with plus that one variable,
/// so `run` reads argv and LIMUSIC_RESTARTED afresh and sets the NVIDIA switches for X11, and the
/// diagnostics show `LIMUSIC_GDK_BACKEND=x11`. Returns only if the exec fails, which leaves the app
/// on Wayland and [`opaque_without_gl`] keeping the window visible.
///
/// ponytail: drop it once Mesa fixes #16934 and its fix has been out a while.
#[cfg(target_os = "linux")]
pub(crate) fn relaunch_on_x11(env: Vec<(std::ffi::OsString, std::ffi::OsString)>) {
    use std::os::unix::process::CommandExt;

    let Ok(exe) = std::env::current_exe() else { return };
    let mut args = std::env::args_os();
    eprintln!("limusic: GTK has no GL on Wayland, starting again on XWayland (#728)");
    let err = std::process::Command::new(exe)
        .arg0(args.next().unwrap_or_default())
        .args(args)
        .env_clear()
        .envs(env)
        .env("LIMUSIC_GDK_BACKEND", "x11")
        .exec();
    eprintln!("limusic: could not start again ({err}), staying on Wayland");
}

/// Builds the page again so a setting the web process reads once, when it creates the page, takes
/// effect. wry starts that load inside `build()`, before tauri hands the webview over, so the
/// process is killed and the same URL loaded again. `reload()` would not do: the first load has
/// usually not committed yet, and a reload of nothing paints nothing. A later crash is not ours to
/// answer, hence the reason check, and the handler goes after its one load: a later kill is
/// `webhealth`'s (#807), which reloads by itself, and two loads would race.
#[cfg(target_os = "linux")]
pub(crate) fn restart_web_process(view: &webkit2gtk::WebView) {
    use gtk::glib::{prelude::ObjectExt, SignalHandlerId};
    use std::{cell::RefCell, rc::Rc};
    use webkit2gtk::{WebProcessTerminationReason, WebViewExt};

    let Some(uri) = view.uri() else {
        tracing::warn!("webkit: no GL in GTK and no URI to rebuild the page with (#728)");
        return;
    };
    let handler: Rc<RefCell<Option<SignalHandlerId>>> = Rc::default();
    let own = handler.clone();
    let id = view.connect_web_process_terminated(move |view, reason| {
        if reason == WebProcessTerminationReason::TerminatedByApi {
            view.load_uri(&uri);
            let id = own.borrow_mut().take();
            if let Some(id) = id {
                view.disconnect(id);
            }
        }
    });
    *handler.borrow_mut() = Some(id);
    view.terminate_web_process();
    tracing::info!("webkit: no GL in GTK, opaque background, page rebuilt (#728)");
}

/// Let a destroyed webview's web process exit (#572). Runs for every webview, from the plugin hook
/// in [`run`].
///
/// wry 0.55 connects its IPC handler on the view's own `UserContentManager` with a closure that
/// holds the view (tauri-apps/wry#1871), so the view is never freed. WebKitGTK 2.52 closes the
/// web process when the widget is destroyed anyway; 2.54 keeps it until the view is freed, so every
/// webview torn down at runtime (cipher idle teardown, mini player, sign-in, session refresh) left
/// a whole `WebKitWebProcess` behind, ~90 MiB PSS each. Dropping the manager's handlers when GTK
/// destroys the view breaks the cycle.
///
/// ponytail: delete once wry captures the view weakly.
#[cfg(target_os = "linux")]
pub(crate) fn release_on_destroy(webview: &tauri::Webview) {
    use gtk::glib::{gobject_ffi, prelude::*, translate::IntoGlib};
    use gtk::prelude::WidgetExt;
    use webkit2gtk::{UserContentManager, WebViewExt};

    let _ = webview.with_webview(|wv| {
        let view = wv.inner();
        let Some(manager) = view.user_content_manager() else { return };
        view.connect_destroy(move |_| {
            let signal = gtk::glib::subclass::signal::SignalId::lookup(
                "script-message-received",
                UserContentManager::static_type(),
            );
            if let Some(signal) = signal {
                // Safe: `manager` is a live GObject we hold a reference to, and matching on the
                // signal id alone needs none of the closure/func/data pointers.
                unsafe {
                    gobject_ffi::g_signal_handlers_disconnect_matched(
                        manager.as_ptr().cast(),
                        gobject_ffi::G_SIGNAL_MATCH_ID,
                        signal.into_glib(),
                        0,
                        std::ptr::null_mut(),
                        std::ptr::null_mut(),
                        std::ptr::null_mut(),
                    );
                }
            }
        });
    });
}

/// Raise the open-file soft limit to the hard limit, capped.
///
/// WebKitGTK's DMABUF renderer spends a file descriptor per buffer, so a busy page can hold
/// hundreds. Against the 1024 soft limit a login shell often hands us, the web process runs out,
/// and a web process that cannot open an fd cannot allocate a buffer or even create a GWakeup
/// pipe: it stops painting and never recovers, while playback carries on in this process. That is
/// the "window frozen, music still playing" report, and it is a resource limit, not a driver bug.
///
/// Browsers do exactly this at startup for the same reason. The cap keeps us clear of code that
/// sizes arrays by the limit or loops over every possible fd; 64k is ~60x the headroom we need.
#[cfg(target_os = "linux")]
pub(crate) fn raise_fd_limit() {
    const WANT: libc::rlim_t = 65536;
    let mut lim = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
    // SAFETY: both calls take a pointer to a live, fully initialised `rlimit`.
    unsafe {
        if libc::getrlimit(libc::RLIMIT_NOFILE, &mut lim) != 0 {
            return;
        }
        let want = WANT.min(lim.rlim_max);
        if lim.rlim_cur >= want {
            return;
        }
        let old = lim.rlim_cur;
        lim.rlim_cur = want;
        if libc::setrlimit(libc::RLIMIT_NOFILE, &lim) == 0 {
            tracing::info!(from = old, to = want, "raised open-file limit");
        }
    }
}

/// Whether GDK's Wayland backend will get a display, asked the way `wl_display_connect` does:
/// WAYLAND_SOCKET is an already-open fd, WAYLAND_DISPLAY a socket name under XDG_RUNTIME_DIR or an
/// absolute path. A set but stale WAYLAND_DISPLAY (left over from a Wayland login, forwarded over
/// ssh) makes GDK fall back to X11 without a word, so its mere presence is not an answer: with it,
/// the NVIDIA gates below took the window for Wayland and it never painted (two GBM failures,
/// reproduced with `WAYLAND_DISPLAY=wayland-stale` on an X server).
#[cfg(target_os = "linux")]
pub(crate) fn wayland_reachable() -> bool {
    if std::env::var_os("WAYLAND_SOCKET").is_some() {
        return true;
    }
    let Some(name) = std::env::var_os("WAYLAND_DISPLAY") else {
        return false;
    };
    let name = std::path::PathBuf::from(name);
    let path = if name.is_absolute() {
        name
    } else {
        match std::env::var_os("XDG_RUNTIME_DIR") {
            Some(dir) => std::path::PathBuf::from(dir).join(name),
            None => return false,
        }
    };
    std::os::unix::net::UnixStream::connect(path).is_ok()
}

/// Whether the proprietary NVIDIA driver is loaded under `root` (`/` outside tests). Not
/// /dev/nvidiactl: that node can stay behind after the card is removed.
#[cfg(target_os = "linux")]
pub(crate) fn nvidia_loaded(root: &std::path::Path) -> bool {
    ["proc/driver/nvidia", "sys/module/nvidia"].iter().any(|p| root.join(p).exists())
}

/// The vendor of the EGL that serves the X11 display: "NVIDIA" when the proprietary driver draws
/// the screen, "Mesa Project" when Intel or AMD does, which is a hybrid laptop's default even with
/// the NVIDIA driver loaded (#458). WebKit's UI process opens its EGL display the same way, and
/// the GPU behind it is the one the DMABUF renderer allocates from, so this asks the question
/// WebKit is about to answer. `None` when there is no EGL or it will not initialize.
#[cfg(target_os = "linux")]
pub(crate) fn x11_egl_vendor() -> Option<String> {
    use std::ffi::{c_char, c_void, CStr};
    type GetPlatformDisplay = unsafe extern "C" fn(u32, *mut c_void, *const isize) -> *mut c_void;
    type Initialize = unsafe extern "C" fn(*mut c_void, *mut i32, *mut i32) -> u32;
    type Terminate = unsafe extern "C" fn(*mut c_void) -> u32;
    type QueryString = unsafe extern "C" fn(*mut c_void, i32) -> *const c_char;
    const EGL_PLATFORM_X11_KHR: u32 = 0x31D5;
    const EGL_VENDOR: i32 = 0x3053;

    // SAFETY: dlopen/dlsym by name, each symbol cast to its EGL 1.5 signature. Never dlclosed:
    // WebKit loads the same library a moment later, and vendor drivers do not like being unloaded.
    unsafe {
        let lib = libc::dlopen(c"libEGL.so.1".as_ptr(), libc::RTLD_LAZY);
        if lib.is_null() {
            return None;
        }
        let sym = |name: &CStr| libc::dlsym(lib, name.as_ptr());
        let syms = [
            sym(c"eglGetPlatformDisplay"),
            sym(c"eglInitialize"),
            sym(c"eglTerminate"),
            sym(c"eglQueryString"),
        ];
        if syms.iter().any(|s| s.is_null()) {
            return None;
        }
        let get_display: GetPlatformDisplay = std::mem::transmute(syms[0]);
        let initialize: Initialize = std::mem::transmute(syms[1]);
        let terminate: Terminate = std::mem::transmute(syms[2]);
        let query: QueryString = std::mem::transmute(syms[3]);

        // A null native display is $DISPLAY (EGL_KHR_platform_x11).
        let dpy = get_display(EGL_PLATFORM_X11_KHR, std::ptr::null_mut(), std::ptr::null());
        if dpy.is_null() || initialize(dpy, std::ptr::null_mut(), std::ptr::null_mut()) == 0 {
            return None;
        }
        let vendor = query(dpy, EGL_VENDOR);
        let vendor = (!vendor.is_null()).then(|| CStr::from_ptr(vendor).to_string_lossy().into());
        terminate(dpy);
        vendor
    }
}

/// Whether an X server answers on DISPLAY, by opening it the way GDK's X11 backend will
/// (`XOpenDisplay`, authentication included) and closing it again.
#[cfg(target_os = "linux")]
pub(crate) fn x11_reachable() -> bool {
    use std::ffi::{c_char, c_void};
    type Open = unsafe extern "C" fn(*const c_char) -> *mut c_void;
    type Close = unsafe extern "C" fn(*mut c_void) -> i32;

    // SAFETY: dlopen/dlsym by name, each symbol cast to its Xlib signature; a null name is DISPLAY.
    // Not dlclosed, GTK has libX11 loaded already.
    unsafe {
        let lib = libc::dlopen(c"libX11.so.6".as_ptr(), libc::RTLD_LAZY);
        if lib.is_null() {
            return false;
        }
        let (open, close) = (
            libc::dlsym(lib, c"XOpenDisplay".as_ptr()),
            libc::dlsym(lib, c"XCloseDisplay".as_ptr()),
        );
        if open.is_null() || close.is_null() {
            return false;
        }
        let (open, close): (Open, Close) = (std::mem::transmute(open), std::mem::transmute(close));
        let dpy = open(std::ptr::null());
        if dpy.is_null() {
            return false;
        }
        close(dpy);
        true
    }
}
