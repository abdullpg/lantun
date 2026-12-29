//! Checks a plugin zip or folder exactly as the app would, then sends it some events.
//! `cargo run -p lantun-plugin-host --example run -- <zip or folder> [song title] [--dump folder]`
//! `... -- <zip> <title> --lyrics <artist> <seconds>` runs a lyrics lookup for real, over `curl`.

use lantun_plugin_api::{Action, Event, Track};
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
    if let Some(at) = args.iter().position(|a| a == "--lyrics") {
        let track = Track { title, artist: args[at + 1].clone(), ..Track::default() };
        return lyrics(wasm, &checked.manifest, track, args[at + 2].parse().ok());
    }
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

/// The app's lyrics loop (`plugins/events.rs`), with `curl` for the app's own requests.
fn lyrics(
    wasm: &[u8],
    manifest: &lantun_plugin_host::Manifest,
    track: Track,
    duration: Option<f64>,
) -> Result<(), Box<dyn std::error::Error>> {
    let event = Event::FindLyrics { track, duration };
    let mut state = String::new();
    let mut queue = std::collections::VecDeque::from([event.clone()]);
    while let Some(now) = queue.pop_front() {
        let reply = call(wasm, manifest, &now, &event, &state)?;
        state = reply.state.unwrap_or(state);
        if let Some(l) = reply.lyrics {
            println!("lyrics from {} ({}, {} bytes)", l.source, l.format, l.text.len());
            return Ok(());
        }
        for action in reply.actions {
            let Action::Fetch { id, url, method, body, content_type } = action else { continue };
            let mut curl = std::process::Command::new("curl");
            curl.args(["-s", "-m", "20", "-A", "Lantun", "-w", "\n%{http_code}", &url]);
            if method == "POST" {
                curl.args(["--data-raw", body.as_deref().unwrap_or_default()]);
                if let Some(kind) = content_type {
                    curl.args(["-H", &format!("Content-Type: {kind}")]);
                }
            }
            let out = String::from_utf8_lossy(&curl.output()?.stdout).into_owned();
            let (text, code) = out.rsplit_once('\n').unwrap_or(("", "0"));
            let status = code.parse().unwrap_or(0);
            println!("{id} {status} {url}");
            queue.push_back(Event::Fetched { id, status, body: text.to_owned() });
        }
    }
    println!("no lyrics");
    Ok(())
}
