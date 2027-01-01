use std::fs;

/// The version being installed is the app's, from its own config.
fn app_version() {
    let conf = "../src-tauri/tauri.conf.json";
    println!("cargo:rerun-if-changed={conf}");
    let text = fs::read_to_string(conf).expect("tauri.conf.json");
    let version = text
        .lines()
        .find_map(|l| l.trim().strip_prefix("\"version\": \""))
        .and_then(|l| l.split('"').next())
        .expect("version in tauri.conf.json");
    println!("cargo:rustc-env=LANTUN_VERSION={version}");
}

fn main() {
    app_version();
    // this exe can run as admin out of Downloads: take DLLs from System32, never from beside it
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    }
    // only these commands can be called from the page
    // a clean PC has no Visual C++ runtime, and the setup must start on it
    let windows = tauri_build::WindowsAttributes::new().static_vc_runtime(true);
    let commands = tauri_build::AppManifest::new().commands(&[
        "look",
        "apply",
        "cancel",
        "launch",
        "open_repo",
    ]);
    tauri_build::try_build(
        tauri_build::Attributes::new().windows_attributes(windows).app_manifest(commands),
    )
    .expect("tauri build");
}
