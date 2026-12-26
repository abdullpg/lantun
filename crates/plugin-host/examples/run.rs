//! Checks a plugin zip or folder exactly as the app would, then sends it some events.
//! `cargo run -p lantun-plugin-host --example run -- <zip or folder> [song title] [--dump folder]`

use lantun_plugin_api::{Event, Track};
use lantun_plugin_host::{call, Package};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let path = args.first().ok_or("usage: run <zip or folder> [title] [--dump folder]")?;
    let package = if std::path::Path::new(path).is_dir() {
        Package::from_dir(path.as_ref())?
    } else {
        Package::from_zip(&std::fs::read(path)?)?
    };
    let checked = package.check()?;
    println!(
        "passed: {} {} ({})",
        checked.manifest.name,
        checked.manifest.version,
        package.digest()
    );
    for (name, size) in package.files() {
        println!("  {size:>8}  {name}");
    }
    for f in lantun_plugin_host::scan::scan(&package, &checked.manifest).findings {
        println!("  {} {} {}: {}", f.level, f.kind, f.file, f.detail);
    }
    // `--dump <folder>`: what the app would hand its screen, as JSON, for looking at without the app.
    let dump =
        args.iter().position(|a| a == "--dump").map(|at| std::path::PathBuf::from(&args[at + 1]));
    if let Some(dir) = &dump {
        std::fs::create_dir_all(dir)?;
        std::fs::write(
            dir.join("report.json"),
            serde_json::to_vec(&lantun_plugin_host::scan::scan(&package, &checked.manifest))?,
        )?;
        std::fs::write(dir.join("manifest.json"), serde_json::to_vec(&checked.manifest)?)?;
        std::fs::write(dir.join("style.css"), &checked.css)?;
    }
    let Some(wasm) = package.module() else { return Ok(()) };
    let title =
        args.get(1).filter(|a| !a.starts_with("--")).cloned().unwrap_or_else(|| "A song".into());
    let track = Track { title, artist: "Someone".into(), ..Track::default() };
    let mut state = String::new();
    for event in [
        Event::Load,
        Event::TrackChanged { track: track.clone() },
        Event::Panel { track: Some(track.clone()) },
    ] {
        let reply = call(wasm, &checked.manifest, &event, &event, &state)?;
        println!("{event:?}\n  -> {}", serde_json::to_string(&reply)?);
        if let Some(dir) = &dump {
            let name = match event {
                Event::Load => "load",
                Event::Panel { .. } => "panel",
                _ => "track",
            };
            std::fs::write(dir.join(format!("{name}.json")), serde_json::to_vec(&reply)?)?;
        }
        if let Some(kept) = reply.state {
            state = kept;
        }
    }
    Ok(())
}
