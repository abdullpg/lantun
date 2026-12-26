use super::{close_hides, PositionThrottle};
use std::time::{Duration, Instant};

#[tauri::command]
fn ping() {}

/// A removed card leaves /dev/nvidiactl behind; only a loaded driver counts.
#[cfg(target_os = "linux")]
#[test]
fn nvidia_is_the_loaded_driver_not_the_device_node() {
    let empty = tempfile::tempdir().unwrap();
    assert!(!super::nvidia_loaded(empty.path()));
    std::fs::create_dir(empty.path().join("dev")).unwrap();
    std::fs::write(empty.path().join("dev/nvidiactl"), "").unwrap();
    assert!(!super::nvidia_loaded(empty.path()));
    for node in ["proc/driver/nvidia", "sys/module/nvidia"] {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join(node)).unwrap();
        assert!(super::nvidia_loaded(root.path()), "{node}");
    }
}

/// A lyrics edit is announced to the floating lyrics window only (commands.rs), and it is
/// usually not open: that has to be a quiet no-op, not an error.
#[test]
fn lyrics_update_to_a_closed_floating_window_is_harmless() {
    use tauri::Emitter;
    let app = tauri::test::mock_builder()
        .build(tauri::test::mock_context(tauri::test::noop_assets()))
        .unwrap();
    assert!(app.emit_to(super::lyricswindow::LABEL, "lyrics-updated", "abc").is_ok());
}

/// The hidden cipher webview runs YouTube's player.js on a local origin, so Tauri lets it
/// reach app commands unless `only_ui` turns it away.
#[test]
fn app_commands_answer_only_the_ui() {
    let app = tauri::test::mock_builder()
        .invoke_handler(super::only_ui(tauri::generate_handler![ping]))
        .build(tauri::test::mock_context(tauri::test::noop_assets()))
        .unwrap();
    for (label, allowed) in [("main", true), ("mini", true), ("lyrics", true), ("cipher", false)] {
        let wv = tauri::WebviewWindowBuilder::new(&app, label, Default::default()).build().unwrap();
        let res = tauri::test::get_ipc_response(
            &wv,
            tauri::webview::InvokeRequest {
                cmd: "ping".into(),
                callback: tauri::ipc::CallbackFn(0),
                error: tauri::ipc::CallbackFn(1),
                url: if cfg!(windows) { "http://tauri.localhost" } else { "tauri://localhost" }
                    .parse()
                    .unwrap(),
                body: Default::default(),
                headers: Default::default(),
                invoke_key: tauri::test::INVOKE_KEY.into(),
            },
        );
        assert_eq!(res.is_ok(), allowed, "{label}");
    }
}

/// `tauri.macos.conf.json` overrides the main window so macOS gets real traffic lights over the
/// app's own titlebar (issue #65). Tauri merges platform config with RFC 7386 JSON Merge Patch,
/// which replaces arrays wholesale, so that file has to repeat every window key from
/// `tauri.conf.json` rather than patch the few it changes. Nothing on this machine builds for
/// macOS, so a key dropped from the copy would only surface as a wrongly sized window shipped
/// by CI. This fails instead.
#[test]
fn macos_window_config_mirrors_the_base_window() {
    let base: serde_json::Value =
        serde_json::from_str(include_str!("../../tauri.conf.json")).unwrap();
    let mac: serde_json::Value =
        serde_json::from_str(include_str!("../../tauri.macos.conf.json")).unwrap();
    let base_win = base["app"]["windows"][0].as_object().unwrap();
    let mac_win = mac["app"]["windows"][0].as_object().unwrap();

    // Only these two may differ; the frame is the compositor's on macOS.
    let overridden = ["decorations", "transparent"];
    for (k, v) in base_win {
        let got = mac_win.get(k).unwrap_or_else(|| panic!("tauri.macos.conf.json drops `{k}`"));
        if !overridden.contains(&k.as_str()) {
            assert_eq!(got, v, "tauri.macos.conf.json disagrees on `{k}`");
        }
    }
    assert_eq!(mac_win["decorations"], serde_json::json!(true));
    assert_eq!(mac_win["titleBarStyle"], serde_json::json!("Overlay"));
    assert_eq!(mac_win["hiddenTitle"], serde_json::json!(true));

    // Catches a typo or a key Tauri would reject: WindowConfig is `deny_unknown_fields`.
    serde_json::from_value::<tauri::utils::config::WindowConfig>(mac["app"]["windows"][0].clone())
        .expect("macOS window config is not a valid WindowConfig");
}

#[test]
fn deep_link_registers_limusic_scheme() {
    let base: serde_json::Value =
        serde_json::from_str(include_str!("../../tauri.conf.json")).unwrap();
    let schemes = base["plugins"]["deep-link"]["desktop"]["schemes"].as_array().unwrap();
    assert!(schemes.contains(&serde_json::json!("limusic")));
    // GIO and kde-open pass a URL only to a `%u`, and the bundler's own template has none.
    assert!(include_str!("../../limusic.desktop").contains("Exec={{exec}} %u"));
}

#[test]
fn close_hides_unless_explicitly_disabled() {
    assert!(close_hides(None)); // fresh install → tray on
    assert!(close_hides(Some("true")));
    assert!(close_hides(Some("garbage")));
    assert!(!close_hides(Some("false")));
}

#[test]
fn steady_playback_throttles_to_250ms() {
    let mut t = PositionThrottle::new();
    let base = Instant::now();
    // First tick ever → emitted regardless of cadence.
    assert!(t.should_emit(0.0, base));
    // 100ms later, small forward move → still within the 250ms window, suppressed.
    assert!(!t.should_emit(0.1, base + Duration::from_millis(100)));
    assert!(!t.should_emit(0.2, base + Duration::from_millis(200)));
    // 250ms accumulated since last emit → emitted again.
    assert!(t.should_emit(0.25, base + Duration::from_millis(250)));
}

#[test]
fn forward_jump_emits_immediately() {
    let mut t = PositionThrottle::new();
    let base = Instant::now();
    assert!(t.should_emit(10.0, base));
    // 50ms later but position jumped +30s (e.g. media-key seek) → emit despite short dt.
    assert!(t.should_emit(40.0, base + Duration::from_millis(50)));
}

#[test]
fn backward_jump_emits_immediately() {
    let mut t = PositionThrottle::new();
    let base = Instant::now();
    assert!(t.should_emit(60.0, base));
    // 50ms later but position jumped -30s → emit despite short dt.
    assert!(t.should_emit(30.0, base + Duration::from_millis(50)));
}

#[test]
fn first_tick_ever_emits() {
    let mut t = PositionThrottle::new();
    // NaN last_pos (fresh throttle) → always emits on the very first tick, even at t=now.
    assert!(t.should_emit(5.0, Instant::now()));
}
