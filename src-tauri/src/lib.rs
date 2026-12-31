///! Lantun's Tauri app. Wires transport + player + db + orchestrator behind the command boundary.
mod app;
mod audio;
mod commands;
mod desktop;
mod library;
mod plugins;
mod services;
mod state;
mod system;
mod vocal;
mod youtube;

// The modules keep their short paths (`crate::lyrics`), whichever folder holds them.
#[cfg(target_os = "linux")]
use audio::pwtap;
use audio::{audioproxy, autoeq, autopause, eqstore, meters, preview, spectrum};
#[cfg(any(target_os = "linux", windows))]
use desktop::inhibit;
#[cfg(any(target_os = "linux", windows))]
use desktop::nativevideo;
#[cfg(target_os = "windows")]
use desktop::taskbar;
use desktop::{appicon, deskwall, hotkeys, matugen, media, mini, notify, tray, windowtitle};
use library::{
    auto_backup, backup, blocked, db, download, import, local, offline, playcache, snapshot,
    spotify, stats, thumbcache,
};
use services::{devicelink, discord, lastfm, listenbrainz, listentogether};
use system::{account_crypto, diagnostics, http, webhealth};
use vocal::{
    karaoke, karaoke_model, karaoke_runtime, limusic, lyrics, lyricswindow, romanize, translate,
};
use youtube::{cipher, orchestrator, potoken, session, videoproxy, watchtime, webview};

use app::*;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use innertube::{Clients, InnerTube, Locale, Session};
use player::{Player, PlayerEvent};
use tauri::{Emitter, Manager};

use cipher::{CipherDeobfuscator, PlayerConfigStore};
use db::Db;
use orchestrator::Orchestrator;
use potoken::PoTokenGenerator;
use state::AppState;

/// Whether the OS launched us at login, through the autostart entry's `--autostart`.
///
/// Not the argument alone: Tauri restarts (the update banner's relaunch, the tray's Restart) hand
/// the old process's arguments on, so a copy started at login would come back hidden after every
/// update. A restarted process inherits the environment instead, and finds [`RESTARTED_ENV`],
/// which `run` sets once it has read this. Windows keeps it too: the updater starts the per-user
/// NSIS installer with a plain ShellExecute, and the installer starts the new version the same way.
static AUTOSTARTED: AtomicBool = AtomicBool::new(false);
const RESTARTED_ENV: &str = "LANTUN_RESTARTED";

/// What a cold launch was given, so `lantun-app 'https://music.youtube.com/watch?v=…'` or a
/// `limusic://…` deep link opens once the SPA has mounted (#348). Taken once by
/// `take_launch_args`, which flips this to `None`; any link arriving after that is emitted
/// directly as `open-link`. Raw strings either way: the UI decides what is a link, so there is
/// one parser.
pub(crate) static LAUNCH_ARGS: std::sync::Mutex<Option<Vec<String>>> =
    std::sync::Mutex::new(Some(Vec::new()));

/// Raised by `show_main` once the SPA has mounted, whether it shows the window or stays in the
/// tray. `play_on_start` waits for it: started off the setup timeline, the music began while the
/// window was still coming up.
pub(crate) static UI_MOUNTED: tokio::sync::Notify = tokio::sync::Notify::const_new();

/// When `run` started, for the uptime in `webhealth`'s lines and for whether a diagnostics report
/// should carry the previous run's log too (#807).
static STARTED: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

/// Tauri entry point. Applies the platform boot fixes (open-fd limit, NVIDIA/WebKit env), restores
/// the persisted session, wires every command and plugin, and runs the event loop. context/01
/// §startup.
pub fn run() {
    prepare_process();

    // The whole UI is drawn by WebView2: without it there'd be nothing to see, so say that and
    // offer to get it. `LANTUN_NO_WEBVIEW2` shows the screen in a debug build, installing nothing.
    #[cfg(windows)]
    {
        let pretend = cfg!(debug_assertions) && std::env::var_os("LANTUN_NO_WEBVIEW2").is_some();
        let check = || tauri::webview_version().is_ok();
        if (pretend || !check()) && !nowebview::show(nowebview::Screen::App, None, pretend, check) {
            return;
        }
    }

    // the profile used to be Limusic's; the first start under Lantun's own id copies it
    if !move_profile() {
        return;
    }

    let mut builder = tauri::Builder::default();

    // Must be the first plugin registered (its documented requirement). A second launch —
    // e.g. clicking the app icon while we're hidden in the tray — re-shows this instance
    // instead of spawning a second one (which would fight over SQLite and mpv).
    //
    // `LANTUN_MULTI=1` lifts the guard, because the guard is exactly what makes Listen Together
    // impossible to test on one machine. Pair it with `XDG_DATA_HOME` (Linux) or `APPDATA`
    // (Windows) pointing somewhere else, or the second copy opens the first one's SQLite file and
    // the two fight over it, which is what the guard exists to prevent:
    //
    //     LANTUN_MULTI=1 XDG_DATA_HOME=/tmp/limusic-b ./target/debug/lantun-app
    if std::env::var_os("LANTUN_MULTI").is_none() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            // A hotkey bound in the desktop's own settings: run it, leave the window where it is.
            if let Some(action) = hotkeys::action_from_args(&args) {
                hotkeys::execute_action(app, action);
                return;
            }
            tray::show_main(app);
            // `lantun-app <link>` against this instance (#348). argv[0] leads on every platform.
            if args.len() > 1 {
                dispatch_open_links(app, args[1..].to_vec());
            }
        }));
    }

    // Every webview, so a destroyed one gives its web process back on WebKitGTK 2.54 (#572), and
    // a transparent one stays visible without GL (#728).
    #[cfg(target_os = "linux")]
    {
        builder = builder.plugin(
            tauri::plugin::Builder::<_, ()>::new("webview-release")
                .on_webview_ready(|webview| {
                    opaque_without_gl(&webview);
                    release_on_destroy(&webview);
                })
                .build(),
        );
    }

    builder
        // The hidden cipher webview's document (webview.rs). A registered scheme, because a
        // `data:` URL is not a document WebView2 will navigate to.
        .register_uri_scheme_protocol(webview::SCHEME, |_ctx, _req| {
            tauri::http::Response::builder()
                .header(tauri::http::header::CONTENT_TYPE, "text/html")
                .body(webview::HARNESS_HTML.as_bytes())
                .expect("static harness response")
        })
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        // Folder picker for the local-music library (local.rs).
        .plugin(tauri_plugin_dialog::init())
        // Copying goes through Rust, not the webview. WebKitGTK gates JavaScript clipboard writes
        // (both `execCommand('copy')` and `navigator.clipboard`) behind its own policy, and on
        // Fedora every copy button in the app silently did nothing. The OS clipboard from the app
        // process has no such gate. See ui/src/lib/system/clipboard.ts.
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--autostart"]),
        ))
        // Reopen at the size/position the window was left at. Only "main": the mini widget is
        // fixed-size and the login/cipher/PoToken webviews are windows too. Size, position and
        // maximized only — VISIBLE would restore a window hidden to the tray as invisible, and
        // DECORATIONS would fight the custom titlebar.
        .plugin(
            tauri_plugin_window_state::Builder::new()
                .with_state_flags(
                    tauri_plugin_window_state::StateFlags::SIZE
                        | tauri_plugin_window_state::StateFlags::POSITION
                        | tauri_plugin_window_state::StateFlags::MAXIMIZED,
                )
                .with_filter(|label| label == "main")
                .build(),
        )
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if let Some(mgr) = app.try_state::<Arc<hotkeys::HotkeysManager>>() {
                        mgr.handle_event(app, shortcut, event.state());
                    }
                })
                .build(),
        )
        .setup(setup)
        .invoke_handler(only_ui(handlers()))
        .on_window_event(on_window_event)
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(on_run_event);
}

/// Decide whether a position tick is worth forwarding to the UI. Passes ~4 Hz of steady
/// playback through, plus any discontinuity (seek/track change) immediately so the slider
/// never lags a jump. Pure so it's testable; the pump owns the state.
// ponytail: fixed 250ms cadence; make it adaptive only if someone ever wants sub-second UI time.
struct PositionThrottle {
    last_emit: std::time::Instant,
    last_pos: f64,
}
