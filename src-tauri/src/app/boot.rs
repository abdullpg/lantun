//! Before Tauri exists: process env, logging and fatal errors.

use super::*;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
/// Logs to stdout **and** to `<app data>/logs/lantun.log`, truncated each launch (the previous run is
/// kept as `lantun.log.1`).
///
/// The filter names `app_lib`, the `[lib]` name, because that is what every tracing target in this
/// crate carries (`app_lib::orchestrator`). It said `limusic_app` until 2026-08-29, which only ever
/// matched `main.rs`, so every `debug!` in the app was dropped.
///
/// The file is the only way a Windows or macOS user can produce a log at all: `main.rs` sets
/// `windows_subsystem = "windows"` in release, so there is no console to print to, and a bug that
/// only reproduces on their machine (issue #71) otherwise has to be debugged by guessing.
/// `RUST_LOG` still overrides the default filter for both.
pub(crate) fn init_logging(dir: &std::path::Path) {
    use tracing_subscriber::layer::SubscriberExt;
    use tracing_subscriber::util::SubscriberInitExt;
    use tracing_subscriber::Layer;

    let filter = || {
        tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(
            |_| // discord_rich_presence warns on every retry while Discord isn't running.
                "info,app_lib=debug,ort=warn,flacenc=warn,discord_rich_presence=error".into(),
        )
    };
    let _ = std::fs::create_dir_all(dir);
    let path = dir.join("lantun.log");
    let _ = std::fs::rename(&path, dir.join("lantun.log.1"));
    // ponytail: one file per launch, no size cap. A run long enough to matter is a run whose log
    // someone wants anyway; add rotation if that stops being true.
    let file = std::fs::File::create(&path).ok().map(std::sync::Mutex::new);
    let file_layer = file.map(|f| {
        tracing_subscriber::fmt::layer().with_ansi(false).with_writer(f).with_filter(filter())
    });
    tracing_subscriber::registry()
        .with(tracing_subscriber::fmt::layer().with_filter(filter()))
        .with(file_layer)
        .init();
}

/// Log a startup failure and stop, instead of panicking.
///
/// Everything this is called for happens inside Tauri's `setup`, before any window exists.
/// `main.rs` sets `windows_subsystem = "windows"` in release, so a panic here writes to a stderr
/// that is not connected to anything: the user sees a process start and disappear, with no window,
/// no console and no log line. `init_logging` has already run by the time any caller gets here, so
/// this reaches lantun.log (the writer is unbuffered, so the line lands before the exit).
///
/// There is deliberately no dialog, although the dialog plugin is registered. `setup` runs on the
/// main thread inside the event loop's `Ready` handler, and the plugin shows a message box by
/// posting a task to that same thread. Blocking on it from here (directly, or by joining a thread
/// that does) waits on a task that can never run, so the process hangs instead of exiting, and a
/// hung instance keeps the single-instance name: every later launch hands off to it and silently
/// does nothing. A dialog needs a path that does not go through the event loop.
pub(crate) fn fatal(what: &str, detail: &str) -> ! {
    tracing::error!("fatal at startup: {what}: {detail}");
    std::process::exit(1)
}

/// The main window's WebView2 did not start (#933: a Windows reset can leave the runtime
/// registered with its files gone, and creating it fails with 0x80070002). Tauri only logs that
/// and `build` still returns Ok, so without this the process lives on with no window, holds the
/// single-instance name, and every later launch hands off to it and does nothing.
/// `MessageBoxW` runs its own modal loop, so it is the dialog path `fatal` says is missing.
/// English only: the translations live in the webview that just failed.
#[cfg(windows)]
pub(crate) fn webview2_failed() -> ! {
    use windows::core::HSTRING;
    use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
    let text = HSTRING::from(
        "Lantun could not open its window because Microsoft Edge WebView2 failed to start. \
         Its install may be damaged, which can happen after a Windows reset.\n\n\
         To repair it: open Settings > Apps > Installed apps, find \"Microsoft Edge WebView2 \
         Runtime\", choose Modify, then Repair. Then start Lantun again.",
    );
    unsafe { MessageBoxW(None, &text, &HSTRING::from("Lantun"), MB_OK | MB_ICONERROR) };
    fatal("the main window's WebView2 did not start", "see the WebView2 error above")
}

/// Everything that has to happen before Tauri exists: env variables, limits and, on Linux, the
/// graphics workarounds.
pub(crate) fn prepare_process() {
    let _ = STARTED.set(std::time::Instant::now());
    // Must happen before any webview exists: the limit is inherited by the web processes WebKit
    // forks, and cannot be raised for them afterwards.
    #[cfg(target_os = "linux")]
    raise_fd_limit();
    // As launched, before the writes below, for `relaunch_on_x11`.
    #[cfg(target_os = "linux")]
    let launch_env: Vec<_> = std::env::vars_os().collect();

    // See `AUTOSTARTED`. Up here with the other env writes, before any thread exists to read it.
    AUTOSTARTED.store(
        std::env::args_os().any(|a| a == "--autostart")
            && std::env::var_os(RESTARTED_ENV).is_none(),
        Ordering::Relaxed,
    );
    // Not on a restart either: the relaunch replays argv, so the linked song would start over after
    // every update. `args_os`, because `args` panics on an argument that is not UTF-8.
    if std::env::var_os(RESTARTED_ENV).is_none() {
        let args: Vec<String> =
            std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
        // A desktop-bound hotkey that found Lantun closed just opens it: its action is no link.
        if hotkeys::action_from_args(&args).is_none() {
            *LAUNCH_ARGS.lock().unwrap() = Some(args);
        }
    }
    std::env::set_var(RESTARTED_ENV, "1");

    // Cap what the webview holds on to. The variable, not a window's own arguments: every webview on
    // one profile must ask for the same ones, and the loader appends this to all of them.
    //
    // Measured in headless Edge, pages and player views opened and closed ten times, twice over:
    // the renderer 206 MB -> 169, the GPU process's peak 447 -> 408, screenshots identical.
    // `--enable-low-end-device-mode` saved more and is left out: it banded every gradient.
    #[cfg(windows)]
    {
        const WEBVIEW_ARGS: &str = "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS";
        let given = std::env::var(WEBVIEW_ARGS).unwrap_or_default();
        if !given.contains("--disk-cache-size") {
            let args = format!(
                "{given} --disk-cache-size={} --force-gpu-mem-available-mb=128 \
                 --js-flags=--optimize-for-size",
                100 << 20
            );
            std::env::set_var(WEBVIEW_ARGS, args.trim());
        }
    }

    // Two separate NVIDIA/WebKitGTK failures, two separate variables. Neither substitutes for
    // the other, which is the mistake ee48c55 made.
    #[cfg(target_os = "linux")]
    {
        // The AppImage's AppRun hook (linuxdeploy-plugin-gtk, shipped by Tauri's bundler) exports
        // GDK_BACKEND=x11 over whatever the user set. `scripts/linux/fix-appdir-tls.sh` deletes that line,
        // so the AppImage picks its backend the way GTK does: Wayland on a Wayland session. Through
        // XWayland a frame costs more to present: `ui/perf/framecost.py`, one small animation at
        // 1300x720, CPU per frame across the UI process, the web compositor and Xwayland, 6.5 ms on
        // X11 with SHM against 3.6 ms on Wayland. `LANTUN_GDK_BACKEND` wins over the user's
        // GDK_BACKEND and any hook, because it is read here, last: `LANTUN_GDK_BACKEND=x11` is the
        // way back for a desktop where the Wayland backend misbehaves.
        //
        // ponytail: an escape hatch, not a setting.
        if let Some(backend) = std::env::var_os("LANTUN_GDK_BACKEND") {
            std::env::set_var("GDK_BACKEND", backend);
        }
        // Without this the window dies at startup with "Gdk-Message: Error 71 (Protocol error)
        // dispatching to Wayland display". Harmless no-op on non-NVIDIA drivers.
        if std::env::var_os("__NV_DISABLE_EXPLICIT_SYNC").is_none() {
            std::env::set_var("__NV_DISABLE_EXPLICIT_SYNC", "1");
        }
        // On XWayland the proprietary driver cannot back the DMABUF renderer at all: "Failed to
        // create GBM buffer of size WxH: Invalid argument", zero frames, the window never paints.
        // Any build lands there on an X11 session or with `LANTUN_GDK_BACKEND=x11`. It was a
        // no-op there at first, because the AppImage's WebKitGTK switched acceleration off by
        // itself; WEBKIT_FORCE_DMABUF_RENDERER below turns it back on there too (#936).
        // `WEBKIT_DMABUF_RENDERER_FORCE_SHM=1` keeps the renderer, and the GPU, while
        // bypassing GBM. It costs about half the CPU of software rendering: 10% vs 18% on one
        // composited animation in `ui/perf/renderprobe.py`. A/B under `GDK_BACKEND=x11` on
        // 2026-08-31 (GTX 1060, driver 580.173.02, WebKitGTK 2.52.5): without it, a black window
        // and two GBM failures; with it, the app paints and keeps repainting across a track change.
        //
        // Native Wayland needs none of this and does not get it. The full DMABUF path is the
        // cheapest of the three (5% on that animation, 17% vs 23% scrolling 400 layered cards) and
        // it is stable: the "window frozen, music still playing" freeze this gate used to work
        // around was fd exhaustion, fixed by `raise_fd_limit` above. GPU compositing costs about
        // 90 MiB of web-process RSS, which is the whole price.
        //
        // `nvidia_loaded` is true when the proprietary driver is loaded and false under nouveau,
        // which does not have this bug. It does not go by /dev/nvidiactl: the node can stay
        // behind after the card is removed, and everything then painted on the CPU for a GPU
        // that was gone. Loaded is not drawing, though: a hybrid laptop has it loaded and draws on
        // Intel by default, where FORCE_SHM made album covers flicker black on hover and plain
        // DMABUF was fine (#458, UHD 630 + GTX 1050, X11). So the last check asks EGL which
        // vendor serves the display, and only a clear non-NVIDIA answer stands the gate down: no answer keeps the old behaviour, since the failure it guards
        // against is a window that never paints. Optimus-manager's "nvidia" mode and PRIME
        // offload should both answer NVIDIA, which is right: NVIDIA draws there.
        //
        // The variable is only defaulted, and skipped if either WEBKIT_ knob is already set by
        // hand, so retesting stays possible.
        //
        // ponytail: delete this the day the driver learns GBM on XWayland.
        //
        // GDK picks its backend from GDK_BACKEND when set, else Wayland when it can connect to
        // one, else X11.
        // A list ("wayland,x11") is tried in order, so with no Wayland display to connect to it
        // lands on x11 as well.
        let no_wayland = !wayland_reachable();
        let on_x11 = match std::env::var("GDK_BACKEND") {
            Ok(b) => {
                b.split(',').next() == Some("x11")
                    || (no_wayland && b.split(',').any(|x| x == "x11"))
            }
            Err(_) => no_wayland,
        };
        let nvidia_draws = nvidia_loaded(std::path::Path::new("/"))
            && (!on_x11 || x11_egl_vendor().map_or(true, |v| v.contains("NVIDIA")));
        if on_x11
            && nvidia_draws
            && std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none()
            && std::env::var_os("WEBKIT_DMABUF_RENDERER_FORCE_SHM").is_none()
        {
            std::env::set_var("WEBKIT_DMABUF_RENDERER_FORCE_SHM", "1");
        }

        // Debian, Ubuntu, openSUSE and Gentoo build WebKitGTK with a patch that turns hardware
        // acceleration off whenever the GL vendor is NVIDIA (disable-nvidia-dmabuf.patch, WebKit
        // bug 262607), and the AppImage bundles Ubuntu's. So the AppImage on NVIDIA, and the .deb
        // on those distros, painted every frame on the web process's main thread: `webkit://gpu`
        // said `Policy: never`. WEBKIT_FORCE_DMABUF_RENDERER is the patch's own override, and an
        // unpatched build (Fedora, Arch) never reads it. `framecost.py`, the AppImage's own
        // WebKitGTK 2.52.6, GTX 1060, 580.178.04: navigating Home and Library presents 18 frames a
        // second instead of 13 (p95 40 -> 36 ms), opening the player 14% -> 6% of frames over
        // 20 ms, the lyrics sweep 6% -> 2%, all within 2 points and 3 ms of `cargo tauri dev`
        // (docs/UI-PERF-COMPLAINTS.md, 2026-11-15).
        //
        // X11 gets it too (#936). Painted in software there, the music video flickers wherever the
        // page repaints over its hole (the command palette, a hover, any overlay): the mpv surface
        // under the webview (nativevideo.rs) and the page are no longer presented together. Why
        // exactly is not pinned down; forced, the flicker is gone (RTX 4090, 595.112.07, Zorin
        // X11, 1.5.0). It lands on the SHM path above, which Fedora and Arch users on X11 and
        // NVIDIA already run. The price is every steady animation: 25 points of a core more than
        // software painting (hovering a shelf 31% -> 57%), measured through XWayland, where 12-15
        // of those points are Xwayland's own; on Xorg it is unmeasured. Transitions get the
        // Wayland gain in the same move (navigation p95 40 -> 38 ms, opening the player 14% -> 6%
        // of frames over 20 ms). On Wayland it is the DMABUF path that Fedora and Arch users on
        // NVIDIA already run. With Intel drawing on a hybrid laptop the patch sees Mesa and stands
        // down by itself, so this changes nothing there.
        //
        // ponytail: buy back the X11 points the day the driver backs GBM there.
        if nvidia_draws && std::env::var_os("WEBKIT_FORCE_DMABUF_RENDERER").is_none() {
            std::env::set_var("WEBKIT_FORCE_DMABUF_RENDERER", "1");
        }

        // The web process deadlocks inside the NVIDIA driver when two of its threads free GL
        // textures at the same moment: the main thread, whose texture pool exists only for GPU
        // painting, and the compositor. Each pool sweeps out what it no longer uses on a timer;
        // when the two sweeps meet, one thread spins in libnvidia-eglcore and the other waits on
        // a libnvidia-glsi mutex, forever. The window keeps its last frame, takes no input, and
        // only the tray can quit. Six coredumps on 580.178.04 with WebKitGTK 2.52.1, all that
        // stack, most of them in the lyrics editor. CPU painting takes the main thread off GL
        // entirely: `ui/perf/texhang.py` churn under gdb, 45 s, main thread frees 7108 textures
        // with GPU painting and 0 with this, the compositor 46k and 55k. Price, `framecost.py`
        // on native Wayland: idle, hover, scroll and playing lyrics unchanged, navigation 33 ->
        // 36% web CPU (p95 frame 23 -> 32-37 ms), opening the player 45 -> 50%. Twice the
        // painting threads (WEBKIT_SKIA_CPU_PAINTING_THREADS=6 on six cores, default three) bought
        // nothing back. The lock that hangs is NVIDIA's, so Mesa keeps GPU painting (untested
        // there).
        //
        // ponytail: a hybrid laptop on Wayland with the driver loaded but Intel drawing gets CPU
        // painting too (the X11 vendor check would start Xwayland on GNOME just to ask). Drop
        // this once a driver or WebKitGTK release survives texhang.py under gdb with both threads
        // freeing.
        if nvidia_draws && std::env::var_os("WEBKIT_SKIA_ENABLE_CPU_RENDERING").is_none() {
            std::env::set_var("WEBKIT_SKIA_ENABLE_CPU_RENDERING", "1");
        }

        // No GL in GTK on Wayland: start again on XWayland (see `relaunch_on_x11`). Only when GDK
        // picked Wayland by itself and an X server answers, asked last so GNOME does not start
        // Xwayland for everyone: a stale DISPLAY would leave the new process no display at all.
        // After every env write, because initializing GTK may start threads; tao's own
        // `gtk::init` is then a no-op.
        if !on_x11
            && std::env::var_os("GDK_BACKEND").is_none()
            && gtk::init().is_ok()
            && !gtk_has_gl()
            && x11_reachable()
        {
            relaunch_on_x11(launch_env);
        }
    }
}
