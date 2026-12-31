use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

fn walk(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("LANTUN_PAYLOAD") {
        let path = entry.expect("LANTUN_PAYLOAD").path();
        if path.is_dir() {
            walk(&path, found);
        } else if path.file_name().is_some_and(|n| n != "uninstall.exe") {
            found.push(path);
        }
    }
}

/// Pack `LANTUN_PAYLOAD` (the app's files) into the exe. Without it the file is empty, and the
/// setup can only run as a try-out. The format is read by `src/payload.rs`.
fn pack(out: &Path) {
    println!("cargo:rerun-if-env-changed=LANTUN_PAYLOAD");
    let Some(dir) = std::env::var_os("LANTUN_PAYLOAD").map(PathBuf::from) else {
        fs::write(out, []).expect("payload");
        return;
    };
    let mut files = Vec::new();
    walk(&dir, &mut files);
    files.sort();
    assert!(files.iter().any(|f| f.ends_with("lantun.exe")), "LANTUN_PAYLOAD has no lantun.exe");
    let total: u64 = files.iter().map(|f| fs::metadata(f).expect("size").len()).sum();
    let mut stream = flate2::write::DeflateEncoder::new(
        fs::File::create(out).expect("payload"),
        flate2::Compression::best(),
    );
    stream.write_all(&total.to_le_bytes()).expect("payload");
    for file in files {
        println!("cargo:rerun-if-changed={}", file.display());
        let name = file.strip_prefix(&dir).expect("inside").to_string_lossy().replace('\\', "/");
        let body = fs::read(&file).expect("read");
        stream.write_all(&(name.len() as u32).to_le_bytes()).expect("payload");
        stream.write_all(name.as_bytes()).expect("payload");
        stream.write_all(&(body.len() as u64).to_le_bytes()).expect("payload");
        stream.write_all(&body).expect("payload");
    }
    stream.write_all(&0u32.to_le_bytes()).expect("payload");
    stream.finish().expect("payload");
}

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
    pack(&PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR")).join("payload.bin"));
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
