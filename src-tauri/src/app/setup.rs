//! Building the app's state once the event loop is up.

use super::*;

/// Pull the main window back onto a display if the window-state plugin restored it somewhere that
/// no longer exists (#459). The plugin keeps a saved position when any one corner lands on a
/// monitor, so after a layout change the window could come back with only its invisible resize
/// border on screen and no titlebar to drag. Called from `setup`: the plugin has restored by then
/// (it runs as the window is built, just before), and the window is still hidden.
///
/// Wayland gives the app no real position and ignores `center`, which is fine: the compositor
/// places the window there, so the bug cannot happen.
pub(crate) fn keep_on_screen(w: &tauri::WebviewWindow) {
    let (Ok(p), Ok(size)) = (w.outer_position(), w.outer_size()) else { return };
    if !mini::on_a_display(w, p, size) {
        tracing::info!(x = p.x, y = p.y, "main window restored off-screen, centering it");
        // A maximized window has to come back to its normal size to move: maximizing again then
        // fills the display it was centered on.
        let maximized = w.is_maximized().unwrap_or(false);
        if maximized {
            let _ = w.unmaximize();
        }
        let _ = w.center();
        if maximized {
            let _ = w.maximize();
        }
    }
    fit_on_display(w);
}

/// Shrink the main window onto its display if the window-state plugin restored it bigger than
/// that display (#984). The plugin puts the saved size back without checking it against any
/// monitor, and the middle-of-the-window test above passes a window stretched across two
/// displays, so it opened that way on every launch until the user snapped it. A maximized window
/// is left alone: maximizing already fits it to one display.
pub(crate) fn fit_on_display(w: &tauri::WebviewWindow) {
    if w.is_maximized().unwrap_or(false) {
        return;
    }
    let (Ok(outer), Ok(inner), Ok(Some(m))) = (w.outer_size(), w.inner_size(), w.current_monitor())
    else {
        return;
    };
    let area = m.work_area();
    let Some((at, fit)) = mini::fit_into(outer, *m.size(), area.position, area.size) else {
        return;
    };
    tracing::info!(
        width = outer.width,
        height = outer.height,
        "main window restored bigger than its display, shrinking it"
    );
    // set_size takes the inner size; the outer one can carry a frame or shadow on top.
    let _ = w.set_size(tauri::PhysicalSize::new(
        fit.width.saturating_sub(outer.width.saturating_sub(inner.width)),
        fit.height.saturating_sub(outer.height.saturating_sub(inner.height)),
    ));
    let _ = w.set_position(at);
}

/// Hand external launch or deep-link arguments to the UI: queued in [`LAUNCH_ARGS`] until the SPA
/// has taken its launch args, emitted as `open-link` after. Only the second case shows the window:
/// before the SPA mounts, `show_main` would show it blank.
pub(crate) fn dispatch_open_links(app: &tauri::AppHandle, args: Vec<String>) {
    if args.is_empty() {
        return;
    }
    let emit = {
        let mut pending = LAUNCH_ARGS.lock().unwrap();
        if let Some(buf) = pending.as_mut() {
            buf.extend(args);
            None
        } else {
            Some(args)
        }
    };
    if let Some(args) = emit {
        tray::show_main(app);
        let _ = app.emit_to("main", "open-link", &args);
    }
}

/// How long this process has run. `None` before `run` (in tests).
pub(crate) fn uptime() -> Option<Duration> {
    STARTED.get().map(|t| t.elapsed())
}

/// Stay in the tray instead of showing the window: launched at login with "Start minimized to
/// tray" on, and a tray icon to come back from. Asked by the startup safety net and by
/// `show_main` once the SPA has mounted.
pub(crate) fn should_start_minimized(db: &Db) -> bool {
    AUTOSTARTED.load(Ordering::Relaxed)
        && db.get_setting("start_minimized").as_deref() == Some("true")
        && tray::available()
}

/// Whether the login entry is gone although nobody turned it off (#789). Running a new setup.exe
/// over an installed copy first runs the old uninstaller (the setup's default, "Uninstall before
/// installing"), and that deletes our `Run` value but keeps the app data, so the switch still reads
/// on. The in-app update passes `/UPDATE`, which skips the uninstaller. A Task Manager disable
/// keeps the `Run` value and marks the name in `StartupApproved\Run` instead, and that mark
/// survives the uninstaller, so a disabled entry is never counted as lost. The disabled test is
/// the one `auto-launch` uses for `is_enabled`: the last eight bytes are not all zero.
#[cfg(windows)]
pub(crate) fn autostart_entry_lost(name: &str) -> bool {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let value = |key: &str| hkcu.open_subkey(key).and_then(|k| k.get_raw_value(name)).ok();
    if value(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run").is_some() {
        return false;
    }
    let disabled = value(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run")
        .is_some_and(|v| v.bytes.len() >= 8 && v.bytes.iter().rev().take(8).any(|b| *b != 0));
    !disabled
}

/// Builds the app's state (database, player, transport, windows) once the event loop is up.
pub(crate) fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let handle = app.handle().clone();
    commands::drop_installed_update(&handle);

    // GtkSettings belongs to the main thread, which is where setup runs (#481).
    #[cfg(target_os = "linux")]
    if let Some(layout) = gtk::Settings::default()
        .and_then(|s| gtk::prelude::GtkSettingsExt::gtk_decoration_layout(&s))
    {
        let _ = commands::BUTTON_LAYOUT.set(layout.into());
    }

    // What is the user's goes in the data folder, what can be rebuilt stays local (`paths.rs`).
    let data_dir = app.path().app_data_dir().unwrap_or_else(|_| std::env::temp_dir());
    std::fs::create_dir_all(data_dir.join("db")).ok();
    init_logging(&data_dir.join("logs"));
    let local_dir = paths::local(&handle);
    let cache = paths::cache(&handle);
    // Last.fm's API key and secret, read once here: the environment, then
    // `<config dir>/lastfm.keys`, then whatever this build baked in. A distro package
    // cannot ship a secret, so the same binary has to find one on the machine (see
    // `lastfm::init_keys`, and `LANTUN_PROXY` below for the same env-first shape).
    lastfm::init_keys(&app.path().app_config_dir().unwrap_or_else(|_| data_dir.clone()));
    // Which display GDK actually opened: a Wayland connection that fails falls back to X11
    // without a word, and a report's log tail should say which one it was.
    #[cfg(target_os = "linux")]
    if let Some(d) = gtk::gdk::Display::default() {
        tracing::info!(display = %gtk::glib::prelude::ObjectExt::type_(&d).name(), "gdk");
    }
    #[cfg(target_os = "linux")]
    webhealth::log_fd_limit();
    // Every platform, so `take_web_recovery` always has its state; only Linux fills it.
    app.manage(webhealth::RecoverySlot::default());
    app.manage(preview::Preview::default());
    let cache_dir = cache.join("stream");
    std::fs::create_dir_all(&cache_dir).ok();

    // Shared: the PoToken generator persists its session token through the same file,
    // and it is built before AppState takes ownership of everything else.
    let (db, quarantined) = match Db::open_or_quarantine(&data_dir.join("db").join("lantun.sqlite"))
    {
        Ok(v) => v,
        Err(e) => fatal(
            "Lantun could not open or create its database",
            &format!("{}: {e}", data_dir.display()),
        ),
    };
    // Log only: nothing tells the UI yet, so to the user this is an empty library. A
    // notice needs a startup-event path to the SPA, and there is none to reuse.
    if let Some(aside) = &quarantined {
        tracing::warn!("started with a fresh database; the previous one is at {}", aside.display());
    }
    let db = Arc::new(db);

    // Session bootstrap (context/15 startup ordering): load the persisted login session
    // (cookie/dataSyncId/visitorData) from settings; fetch visitorData anonymously
    // (context/04 §A) only if we've never stored one.
    // `LANTUN_PROXY` overrides the stored setting, so a region-locked surface can be
    // tested for one run without a system-wide VPN (CLAUDE.md).
    let proxy = std::env::var("LANTUN_PROXY")
        .ok()
        .filter(|p| !p.trim().is_empty())
        .or_else(|| db.get_setting("proxy").filter(|p| !p.trim().is_empty()))
        // The setting is free text from the UI. An unparseable one used to fail
        // `InnerTube::new` below, and that `expect` bricks the app: no window, so no way
        // to reach settings and undo it. Drop it once here, for every consumer.
        .filter(|p| match reqwest::Proxy::all(p.as_str()) {
            Ok(_) => true,
            // Scheme only: the URI can carry credentials in its userinfo (see http.rs).
            Err(e) => {
                let scheme = p.split_once("://").map_or("(none)", |(s, _)| s);
                tracing::warn!(scheme, "unusable proxy setting, going direct: {e}");
                false
            }
        });
    // Before the first fetch: the shared client builds itself on first use.
    http::set_proxy(proxy.as_deref());
    // Before the first webview opens its profile.
    #[cfg(windows)]
    if let Ok(local) = app.path().app_local_data_dir() {
        // The executable's own stamp: an update or a rebuild makes a new one.
        let build = std::env::current_exe()
            .and_then(|exe| exe.metadata()?.modified())
            .ok()
            .and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or_else(String::new, |at| at.as_secs().to_string());
        let freed =
            commands::trim_web_caches(&local.join("EBWebView").join("Default"), 250 << 20, &build);
        if freed > 0 {
            tracing::info!(freed, "trimmed the webview's caches");
        }
    }
    // Built here instead of from the config (`create: false`), because WebView2 only takes
    // a proxy at creation and it isn't known until the database is open (#465).
    if let Some(config) = app.config().app.windows.first() {
        let w = http::proxied(tauri::WebviewWindowBuilder::from_config(&handle, config)?)
            // A full reload (devtools, a Vite full reload) runs none of the old
            // page's Svelte cleanup, so a lyrics page's crossfade hold (#694) would
            // never be released. Started fires once a new document commits (WebKitGTK
            // `Committed`, WebView2 `ContentLoading`, WKWebView
            // `didCommitNavigation`), never on pushState, so SPA navigation doesn't
            // trip it. On the first load AppState doesn't exist yet.
            .on_page_load(|w, payload| {
                if payload.event() == tauri::webview::PageLoadEvent::Started {
                    if let Some(state) = w.try_state::<Arc<AppState>>() {
                        state.drop_crossfade_hold();
                        // Same for the spectrum analyzer's subscription: the new page
                        // turns it on again if it shows the bars. Off its own thread:
                        // that rewrites both decks' filter chains.
                        let state = state.inner().clone();
                        let label = w.label().to_string();
                        std::thread::spawn(move || {
                            if state.player.meter_levels().is_some() {
                                let _ = meters::set(state.clone(), false);
                            }
                            let _ = spectrum::set(state, &label, None);
                        });
                    }
                }
            })
            .build()?;
        // On the main thread a failed window is handled synchronously and only logged,
        // so a getter on a window the runtime never kept errors right away.
        #[cfg(windows)]
        if w.hwnd().is_err() {
            webview2_failed();
        }
        keep_on_screen(&w);
    }
    let cookie = db.get_setting("session_cookie").filter(|s| !s.is_empty());
    let data_sync_id = state::persisted_data_sync_id(&db);
    let visitor_data = db.get_setting("visitor_data").filter(|s| !s.is_empty());
    // First run (no stored visitorData): bootstrap it in the background after the window is
    // up, rather than blocking setup on a network GET (up to 60s on a bad connection). See
    // the spawned task after AppState is created.
    let needs_visitor_bootstrap = visitor_data.is_none();
    if cookie.is_some() {
        tracing::info!("loaded persisted login session");
    }

    let visitor_for_prewarm = visitor_data.clone();
    let session = Session {
        locale: Locale::default(),
        visitor_data,
        data_sync_id,
        cookie,
        page_id: state::persisted_page_id(&db),
    };
    let it = match InnerTube::new(session, proxy.as_deref()) {
        Ok(it) => it,
        Err(e) => fatal("Lantun could not start its network client", &e.to_string()),
    };
    // Shelf titles, mood chips and playlist subtitles are YouTube's text, so the UI's
    // language has to go out with the request (#274). Persisted rather than pushed from the
    // SPA at startup, because the first home fetch is already in flight by the time the
    // webview could tell us; the SPA writes it whenever it changes (`set_setting`).
    if let Some(hl) = db.get_setting("locale") {
        it.set_locale(&hl);
    }
    it.set_hide_videos(db.get_setting("hide_videos").as_deref() == Some("true"));
    // Read while `db` is still ours; the window is decorated further down, once the rest of
    // the setup that could fail is out of the way.
    #[cfg_attr(target_os = "macos", allow(unused_variables))]
    let system_titlebar = db.get_setting("system_titlebar").as_deref() == Some("true");
    it.set_blocked(blocked::block_list(&db));
    let clients = Clients::bundled();

    let mut player = match Player::new(&cache_dir.to_string_lossy()) {
        Ok(p) => p,
        Err(e) => fatal(
            "Lantun could not load libmpv, which it uses to play audio",
            &format!(
                "{e}. On Linux, install your distribution's mpv library \
                 (Fedora: mpv-libs, Debian/Ubuntu: libmpv2)."
            ),
        ),
    };
    // The audio bytes are the one request that never went through the proxy setting (#241).
    if let Err(e) = player.set_http_proxy(proxy.as_deref()) {
        tracing::warn!("mpv refused the proxy setting: {e}");
    }
    // Before anything can play: the first track of a restored queue has to come out at the
    // level the user left, not at 100.
    let volume = state::saved_volume(&db);
    let _ = player.set_volume(volume);
    if volume > 0 {
        // The level a mute hotkey returns to, when the app muted before any change.
        hotkeys::LAST_NONZERO_VOLUME.store(volume, std::sync::atomic::Ordering::Relaxed);
    }
    player.set_crossfade(state::saved_crossfade(&db));
    let _ = player.set_rack(eqstore::saved(&db));
    let events = match player.take_events() {
        Some(ev) => ev,
        None => fatal(
            "Lantun could not start its audio event loop",
            "the player's event channel was already taken, which is a bug",
        ),
    };

    // Phase 2 extraction stack: cipher + PoToken hidden webviews behind the orchestrator.
    let config = Arc::new(PlayerConfigStore::new(&cache));
    let cipher = Arc::new(CipherDeobfuscator::new(handle.clone(), &cache, config));
    let potoken = Arc::new(PoTokenGenerator::new(db.clone()));
    let orchestrator =
        Arc::new(Orchestrator::new(it.clone(), clients.clone(), cipher.clone(), potoken.clone()));

    // OS media controls (MPRIS/SMTC/NowPlaying). Its callback resolves AppState lazily, so
    // it's fine to spawn before AppState is managed. context/16, D11.
    let media = media::spawn(handle.clone());
    // MPRIS starts at 1.0 and would show 100% until the first change.
    if let Some(m) = &media {
        m.set_volume(volume);
    }
    // Taskbar preview buttons (#47). Windows-only, and a different API from the SMTC
    // session above.
    #[cfg(target_os = "windows")]
    taskbar::init(&handle);

    // Discord rich presence — off unless the user opted in; parks on its channel until then.
    let discord = discord::spawn(
        db.get_setting("discord_rpc").as_deref() == Some("true"),
        discord::RpcConfig::parse(db.get_setting("discord_rpc_config").as_deref()),
    );

    // Scrobbler — one task, one clock for Last.fm + ListenBrainz. Each half parks until
    // its own credential exists (session key via the titlebar flow, user token via settings).
    let lastfm = lastfm::spawn(
        handle.clone(),
        db.get_setting("lastfm_session_key").filter(|s| !s.is_empty()),
        db.get_setting("listenbrainz_token")
            .filter(|s| !s.is_empty())
            .map(|t| (db.get_setting("listenbrainz_url").unwrap_or_default(), t)),
        lastfm::ScrobbleConfig::load(&db),
    );

    // Listen Together session (context/19). Server URL is a DB setting so "home PC → VPS" is
    // config, not a rebuild. The sync channel feeds the guest-playback bridge below.
    // Empty means the built-in default, which `LtSession` resolves when it connects. The
    // URL does not live here so that nothing ever has to hand it to the UI.
    let lt_url = db.get_setting("lt_server_url").unwrap_or_default();
    let lt_auto_admit = db.get_setting("lt_auto_admit").as_deref() == Some("1");
    let lt_allow_guests = db.get_setting("lt_guest_control").as_deref() == Some("1");
    let (lt, lt_sync_rx) =
        listentogether::LtSession::new(handle.clone(), lt_url, lt_auto_admit, lt_allow_guests);
    // Device link: opens a socket only once the user has linked a device.
    let (link, link_rx) = devicelink::LinkSession::new(handle.clone(), db.clone());

    let app_state = Arc::new(AppState::new(
        it,
        clients,
        player,
        db.clone(),
        handle.clone(),
        orchestrator,
        lt,
        link,
        cache_dir.clone(),
        media,
        discord,
        lastfm,
    ));
    app.manage(app_state.clone());
    let automatic_backup = Arc::new(auto_backup::AutoBackup::new(&db));
    app.manage(automatic_backup.clone());
    auto_backup::start(handle.clone(), automatic_backup, db.clone());

    app_state.set_auto_pause_enabled(
        app_state.db.get_setting("auto_pause_other_audio").as_deref() == Some("true"),
    );
    autopause::spawn(app_state.clone());
    import::spawn_auto_updates(app_state.clone());
    playcache::reconcile(&app_state);
    download::resume(app_state.clone());

    // The player view's <video> pulls its bytes from Rust over loopback, so the webview
    // never sees a googlevideo URL (context/11). videoproxy.rs explains why a socket and
    // not a custom scheme.
    videoproxy::start(app_state.clone());

    // mpv's audio goes through a second loopback socket so the open-ended range ffmpeg
    // sends becomes bounded ranges upstream, which is the difference between 32 KB/s and
    // several MB/s on the same URL. audioproxy.rs has the measurements.
    audioproxy::start();

    // Local music artwork reaches the webview over the asset protocol, whose configured
    // scope is empty — the folders it may read are the ones the user picked (local.rs).
    local::allow_music_paths(&handle, &app_state.db);

    // The login entry runs whichever binary last wrote it. A dev build that wrote it leaves
    // the login launch loading the vite server, which isn't running then: tray icon, no
    // window, "Could not connect to localhost". An AppImage moved after enabling leaves it
    // pointing at nothing. So an installed build repoints an existing entry at itself.
    // Only an existing one: `is_enabled` is false after a Task Manager disable on Windows,
    // and that choice is the user's. The one exception is an entry the installer deleted
    // while the switch stayed on (`autostart_entry_lost`).
    if !tauri::is_dev() {
        use tauri_plugin_autostart::ManagerExt;
        let al = app.autolaunch();
        #[cfg(windows)]
        let lost = app_state.db.get_setting("autostart").as_deref() == Some("true")
            && autostart_entry_lost(&app.package_info().name);
        #[cfg(not(windows))]
        let lost = false;
        if lost {
            tracing::info!("autostart is on but its login entry was gone, registering it again");
        }
        if lost || al.is_enabled().unwrap_or(false) {
            if let Err(e) = al.enable() {
                tracing::warn!(error = %e, "could not repoint the autostart entry");
            }
        }
    }

    // System tray: playback controls + show/quit while running in the background.
    if let Err(e) = tray::init(&handle) {
        tracing::warn!(error = %e, "tray init failed (continuing without tray)");
        tray::set_available(false);
    }

    // System-wide global hotkeys for playback control
    let hotkeys_cfg = hotkeys::load_config(&app_state.db);
    let hotkeys_mgr = Arc::new(hotkeys::HotkeysManager::new(hotkeys_cfg.clone()));
    app.manage(hotkeys_mgr.clone());
    let reg_res = hotkeys_mgr.apply_config(&handle, hotkeys_cfg);
    if !reg_res.success {
        tracing::warn!(errors = ?reg_res.errors, "some global hotkeys could not be registered on startup");
    }

    // Karaoke model manager
    let karaoke_model_mgr = Arc::new(karaoke_model::ModelManager::new(&local_dir));
    app.manage(karaoke_model_mgr.clone());

    // Karaoke engine
    let karaoke_engine =
        karaoke::KaraokeEngine::new(handle.clone(), &cache, karaoke_model_mgr.clone());
    app.manage(karaoke_engine);
    app_state.spawn_karaoke_listener();

    // A custom app icon (#173) has to be pushed at each surface every launch, since only
    // the .exe/.desktop icon is baked in and that one we can't touch. Guarded, rather than
    // unconditional: with no custom icon there is nothing to restore, and on Windows
    // `apply` would take over ICON_BIG from the .exe's own icon for no reason.
    if appicon::custom_path(&handle).is_some() {
        appicon::apply(&handle);
    }

    // Bridge: apply Listen Together sync commands (guest playback / host seed) to AppState.
    {
        let st = app_state.clone();
        let mut rx = lt_sync_rx;
        tauri::async_runtime::spawn(async move {
            while let Some(cmd) = rx.recv().await {
                st.apply_sync(cmd).await;
            }
        });
    }

    // Bridge: apply what the device link asks of the player (remote controls, pause on a
    // takeover by another device).
    {
        let st = app_state.clone();
        let mut rx = link_rx;
        tauri::async_runtime::spawn(async move {
            while let Some(cmd) = rx.recv().await {
                st.apply_link(cmd).await;
            }
        });
    }

    // Restore the last session's queue, then optionally start playback.
    {
        let st = app_state.clone();
        tauri::async_runtime::spawn(async move {
            st.restore_queue().await;
            st.play_on_start().await;
        });
    }

    // First-run visitorData bootstrap, off the startup path. `set_visitor_data` writes
    // through the shared session (Arc<RwLock>), so the orchestrator's InnerTube clone sees
    // it; resolves degrade gracefully (no PoToken) until it lands. context/04 §A.
    if needs_visitor_bootstrap {
        let st = app_state.clone();
        let potoken = potoken.clone();
        tauri::async_runtime::spawn(async move {
            match st.it.fetch_visitor_data().await {
                Ok(vd) => {
                    st.it.set_visitor_data(Some(vd.clone()));
                    st.db.set_setting("visitor_data", &vd);
                    tracing::info!("visitorData bootstrapped (background)");
                    potoken.prewarm(&vd).await;
                }
                Err(e) => {
                    tracing::warn!(error = %e, "visitorData bootstrap failed (continuing)")
                }
            }
        });
    }

    // Keep the login alive by itself (#165 / KI-2). Two signals from the transport:
    // `cookie_changed` when a response rotated `__Secure-*SIDTS` (persist it, or the next
    // launch starts from a dead snapshot again), and `session_rejected` when YouTube
    // turned the session down (re-mint it from the login webview's own Google session,
    // instead of leaving the user with a "sign in again" they have to act on).
    {
        let st = app_state.clone();
        let app_handle = handle.clone();
        let rejected = st.it.session_rejected();
        let rotated = st.it.cookie_changed();
        tauri::async_runtime::spawn(async move {
            // Ask once, up front, rather than waiting for whatever the UI happens to
            // request first: the app can start straight to the tray, with nothing on
            // screen to run into the dead session and report it. One request, and the
            // 401 it may come back with goes down the same healing path as any other.
            if st.it.is_logged_in() {
                if let Some(client) = st.clients.get(innertube::METADATA_CLIENT) {
                    // No heal-waiting for it: this runs *before* the loop below, so
                    // there is nobody to answer a wait yet, and a dead session would
                    // stall the healer's own startup for the whole timeout. Its 401
                    // raises the flag instead, and the loop picks that up on entry.
                    let _ = innertube::without_healing(st.it.account_menu(client)).await;
                }
            }
            // Google rolls its short-lived tokens on the requests the app makes, so an
            // idle night leaves the jar to expire on its own. Half-hourly is well inside
            // the window and costs one request.
            let mut keepalive = tokio::time::interval(Duration::from_secs(30 * 60));
            keepalive.tick().await; // the first tick is immediate; the ping above covered it
            loop {
                tokio::select! {
                    _ = rejected.notified() => {
                        // The guard is what parked requests are watching: while it lives
                        // they keep waiting however long this takes, and dropping it
                        // releases them whether or not anything was re-minted. They retry
                        // either way, so the ones that really are dead can say so instead
                        // of holding a spinner until the timeout.
                        let _heal = st.it.begin_heal();
                        innertube::without_healing(
                            session::refresh_session(app_handle.clone(), st.clone()),
                        )
                        .await;
                    }
                    _ = rotated.notified() => st.persist_rotated_cookie(),
                    _ = keepalive.tick() => st.keep_session_alive().await,
                }
            }
        });
    }

    offline::start(app_state.clone());

    // Plays whose watch-history ping failed (offline) go out once it can be sent again.
    {
        let st = app_state.clone();
        tauri::async_runtime::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(60)).await;
                // A dead session is the keepalive's to heal, not a queued ping's.
                innertube::without_healing(st.flush_pending_history()).await;
            }
        });
    }

    // Pump mpv events → UI events + queue advance. context/11 events, context/14 §TrackEnded.
    #[cfg(any(target_os = "linux", windows))]
    let video_state = app_state.clone();
    spawn_event_pump(app_state, handle, events);

    // Prewarm the webviews off the first-play path (context/04 §startup). The delays let
    // the event loop come up first (run_on_main_thread needs it pumping).
    {
        let cipher = cipher.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_millis(1500)).await;
            cipher.prewarm().await;
        });
    }
    if let Some(vd) = visitor_for_prewarm {
        let potoken = potoken.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_millis(2500)).await;
            potoken.prewarm(&vd).await;
        });
    }
    // Mint-and-destroy policy (Phase-0 decision), now applied to the BotGuard V8 isolate
    // rather than a webview. Measured: the live isolate costs ~92 MB RSS, of which a
    // teardown returns ~39 MB (the rest is V8 platform + arenas, retained for the life of
    // the process once BotGuard has run at all).
    //
    // The idle window has to outlast a track, not a track gap. The gapless lookahead mints
    // for the next track seconds after the current one starts, so the runtime then sits
    // idle for the whole song: at 60s it was torn down and rebuilt once per track, and a
    // cold bootstrap (~0.8-2.3s) landed on the critical path whenever a track started from
    // a stop. 10 minutes covers any normal song, so continuous playback keeps one isolate,
    // and the memory still comes back ten minutes after the user stops listening.
    //
    // The cipher webview rides the same tick, for the same reason: it is a whole
    // `WebKitWebProcess` (91 MiB PSS / 234 MiB RSS measured on Fedora) held for two
    // functions that run once per track resolve. Not on Windows, where rebuilding it
    // freezes the app: see `CipherDeobfuscator::teardown_if_idle` (issue #288).
    {
        let potoken = potoken.clone();
        let cipher = cipher.clone();
        tauri::async_runtime::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(30)).await;
                potoken.teardown_if_idle(Duration::from_secs(600)).await;
                cipher.teardown_if_idle(Duration::from_secs(600)).await;
            }
        });
    }

    // Hand the frame to the compositor when the user asked for it (issue #65). The window
    // is created undecorated, so this is the one place that reverses it; macOS never gets
    // here, its traffic lights come from `tauri.macos.conf.json`. Done before the SPA shows
    // the window, so the frame is already there rather than popping in.
    #[cfg(not(target_os = "macos"))]
    if system_titlebar {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.set_decorations(true);
        }
    }

    // The window starts hidden and the SPA shows it once it has mounted, so the saved size
    // is already applied by then (#45). Safety net: if the frontend never gets that far,
    // show it anyway rather than leaving the app with no window at all. Not when starting
    // in the tray, where the hidden window is the point.
    if let Some(w) = app.get_webview_window("main") {
        if !should_start_minimized(&db) {
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(Duration::from_secs(2)).await;
                if !w.is_visible().unwrap_or(true) {
                    let _ = w.show();
                }
            });
        }
    }

    #[cfg(target_os = "linux")]
    {
        tune_webview_labelled(app.handle(), "main", true);
        if db.get_setting("ambient_light").as_deref() == Some("true") {
            set_webgl(app.handle(), true);
        }
        if let Some(w) = app.get_webview_window("main") {
            nativevideo::install(&w, video_state);
        }
        spawn_heap_trimmer();
        webhealth::spawn(app.handle().clone());
    }
    #[cfg(windows)]
    {
        if let Some(w) = app.get_webview_window("main") {
            nativevideo::install(&w, video_state);
        }
    }
    Ok(())
}
