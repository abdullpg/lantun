//! Wallpaper mode: the kinetic stage as a web page on this machine, for Wallpaper Engine, Lively
//! or a browser source. Off until switched on in the app.
//!
//! Loopback only and read-only: it serves the app's own front-end and a stream of what is playing,
//! and takes no requests that change anything. The page is public to this machine; what is playing
//! needs the key in the address, so another program here can't read it by guessing the port.

use std::convert::Infallible;
use std::net::Ipv4Addr;
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

use futures_util::StreamExt;
use http_body_util::{combinators::BoxBody, BodyExt, Empty, Full, StreamBody};
use hyper::body::{Bytes, Frame, Incoming};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{header, Method, Request, Response, StatusCode};
use hyper_util::rt::{TokioIo, TokioTimer};
use tokio::sync::broadcast;

/// Fixed, so the address put into the wallpaper program keeps working across launches.
pub const PORT: u16 = 47615;

type Body = BoxBody<Bytes, Infallible>;

/// Stands in for Tauri so the front-end's modules load in a plain browser: a window called `wall`
/// whose every command fails.
const SHIM: &str = "<script>window.__TAURI_INTERNALS__={metadata:{currentWindow:{label:'wall'},\
currentWebview:{label:'wall',windowLabel:'wall'}},invoke:()=>Promise.reject(new Error('wallpaper')),\
transformCallback:()=>0,convertFileSrc:()=>''};\
window.__TAURI_EVENT_PLUGIN_INTERNALS__={unregisterListener(){}};</script>";

/// The newest of each kind of frame, for a page that opens in the middle of a song.
static LAST: Mutex<[String; 2]> = Mutex::new([String::new(), String::new()]);
static FEED: LazyLock<broadcast::Sender<String>> = LazyLock::new(|| broadcast::channel(128).0);
static RUNNING: Mutex<Option<(String, tauri::async_runtime::JoinHandle<()>)>> = Mutex::new(None);

#[derive(Debug, PartialEq)]
enum Route {
    Page,
    Events,
    Asset,
    Refused(u16),
}

/// What a request gets, from nothing but its own words.
fn route(method: &Method, host: Option<&str>, path: &str, query: Option<&str>, key: &str) -> Route {
    if method != Method::GET {
        return Route::Refused(405);
    }
    // A web page elsewhere can point a name at 127.0.0.1; its requests carry that name.
    let ours = [format!("127.0.0.1:{PORT}"), format!("localhost:{PORT}")];
    if !host.is_some_and(|h| ours.iter().any(|o| o == h)) {
        return Route::Refused(403);
    }
    const ASSETS: [&str; 10] = [
        "/_app/",
        "/fonts/",
        "/kertas/",
        "/kolase/",
        "/bahan/",
        "/bunga/",
        "/retro/",
        "/benda/",
        "/emoji3d/",
        "/rain/",
    ];
    match path {
        "/wall" => Route::Page,
        "/events" if query.and_then(|q| q.strip_prefix("k=")) == Some(key) => Route::Events,
        "/events" => Route::Refused(403),
        p if ASSETS.iter().any(|a| p.starts_with(a)) && !p.contains("..") => Route::Asset,
        _ => Route::Refused(404),
    }
}

fn whole(status: StatusCode, mime: &str, bytes: Vec<u8>) -> Response<Body> {
    let mut res = Response::new(Full::new(Bytes::from(bytes)).boxed());
    *res.status_mut() = status;
    if let Ok(v) = mime.parse() {
        res.headers_mut().insert(header::CONTENT_TYPE, v);
    }
    res
}

fn refused(code: u16) -> Response<Body> {
    let mut res = Response::new(Empty::new().boxed());
    *res.status_mut() = StatusCode::from_u16(code).unwrap_or(StatusCode::NOT_FOUND);
    res
}

/// The frames as they come, the latest ones first.
fn events() -> Response<Body> {
    let rx = FEED.subscribe();
    let first = LAST.lock().map(|l| l.concat()).unwrap_or_default();
    let rest = futures_util::stream::unfold(rx, |mut rx| async move {
        match rx.recv().await {
            Ok(frame) => Some((frame, rx)),
            // A page that fell behind takes up from the newest, told the song again: the frame
            // that changed it may be among the ones dropped.
            Err(broadcast::error::RecvError::Lagged(_)) => {
                rx = rx.resubscribe();
                Some((LAST.lock().map(|l| l.concat()).unwrap_or_default(), rx))
            }
            Err(broadcast::error::RecvError::Closed) => None,
        }
    });
    let stream = futures_util::stream::iter([first])
        .chain(rest)
        .map(|s| Ok::<_, Infallible>(Frame::data(Bytes::from(s))));
    let mut res = Response::new(BodyExt::boxed(StreamBody::new(stream)));
    res.headers_mut()
        .insert(header::CONTENT_TYPE, header::HeaderValue::from_static("text/event-stream"));
    res.headers_mut().insert(header::CACHE_CONTROL, header::HeaderValue::from_static("no-store"));
    res
}

fn serve(app: &tauri::AppHandle, req: &Request<Incoming>, key: &str) -> Response<Body> {
    let host = req.headers().get(header::HOST).and_then(|h| h.to_str().ok());
    let path = req.uri().path();
    match route(req.method(), host, path, req.uri().query(), key) {
        Route::Refused(code) => refused(code),
        Route::Events => events(),
        Route::Page => match app.asset_resolver().get("index.html".into()) {
            Some(asset) => {
                let html = String::from_utf8_lossy(&asset.bytes);
                let page = html.replacen("<head>", &format!("<head>{SHIM}"), 1);
                whole(StatusCode::OK, "text/html; charset=utf-8", page.into_bytes())
            }
            None => refused(404),
        },
        Route::Asset => match app.asset_resolver().get(path.into()) {
            // The resolver answers a file it does not have with the app's page.
            Some(asset) if !asset.mime_type.starts_with("text/html") => {
                whole(StatusCode::OK, &asset.mime_type, asset.bytes)
            }
            _ => refused(404),
        },
    }
}

/// Serve the wallpaper page, and give its address. Already serving under this key: only the address.
pub fn start(app: tauri::AppHandle, key: String) -> Result<String, String> {
    if key.len() < 32 || !key.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err("wallpaper: bad key".into());
    }
    let url = format!("http://127.0.0.1:{PORT}/wall?k={key}");
    let mut running = RUNNING.lock().map_err(|e| e.to_string())?;
    if running.as_ref().is_some_and(|(k, _)| *k == key) {
        return Ok(url);
    }
    if let Some((_, task)) = running.take() {
        task.abort();
    }
    // The aborted server lets go of the port a moment later, not at once.
    let mut tries = 0;
    let listener = loop {
        match std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, PORT)) {
            Ok(listener) => break listener,
            Err(_) if tries < 20 => tries += 1,
            Err(e) => return Err(format!("wallpaper: port {PORT}: {e}")),
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    };
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let own = key.clone();
    let task = tauri::async_runtime::spawn(async move {
        let Ok(listener) = tokio::net::TcpListener::from_std(listener) else { return };
        // Dropped with this task, and the open connections with it.
        let mut open = tokio::task::JoinSet::new();
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                tokio::time::sleep(Duration::from_millis(100)).await;
                continue;
            };
            while open.try_join_next().is_some() {}
            let (app, key) = (app.clone(), own.clone());
            open.spawn(async move {
                let svc = service_fn(move |req| {
                    let res = serve(&app, &req, &key);
                    async move { Ok::<_, Infallible>(res) }
                });
                let _ = http1::Builder::new()
                    // hyper 1.x panics when it arms a timeout without a timer installed.
                    .timer(TokioTimer::new())
                    .header_read_timeout(Duration::from_secs(15))
                    .serve_connection(TokioIo::new(stream), svc)
                    .await;
            });
        }
    });
    *running = Some((key, task));
    tracing::info!(PORT, "wallpaper page served on loopback");
    Ok(url)
}

const PACK_PAGE: &str = include_str!("wallpaper_pack/index.html");

/// The knobs, once for both programs: name, label, default, lowest, highest.
const KNOBS: [(&str, &str, i32, i32, i32); 8] = [
    ("zoom", "Zoom (%)", 100, 50, 150),
    ("x", "Geser mendatar (%)", 0, -30, 30),
    ("y", "Geser tegak (%)", 0, -30, 30),
    ("bottom", "Jarak dari bawah (px)", 0, 0, 120),
    ("dim", "Gelapkan (%)", 0, 0, 90),
    ("brightness", "Kecerahan (%)", 100, 50, 150),
    ("saturation", "Kepekatan warna (%)", 100, 0, 200),
    ("hue", "Putar warna (derajat)", 0, 0, 360),
];

/// Write the wallpaper as a folder Wallpaper Engine opens, plus the same thing zipped for Lively.
/// The address, key included, is inside: the folder is for this computer, not for publishing.
pub fn export(dir: &std::path::Path, key: &str) -> Result<(), String> {
    use serde_json::{json, Map, Value};
    if key.len() < 32 || !key.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err("wallpaper: bad key".into());
    }
    let idle = "Buka Lantun untuk menampilkan lirik";
    let (mut engine, mut lively) = (Map::new(), Map::new());
    for (order, (name, text, value, min, max)) in KNOBS.into_iter().enumerate() {
        let knob =
            json!({ "type": "slider", "text": text, "value": value, "min": min, "max": max });
        let mut ordered = knob.clone();
        ordered["order"] = Value::from(order);
        engine.insert(name.into(), ordered);
        let mut stepped = knob;
        stepped["step"] = Value::from(1);
        lively.insert(name.into(), stepped);
    }
    let label = "Tulisan saat Lantun tertutup";
    engine.insert(
        "idletext".into(),
        json!({ "type": "textinput", "text": label, "value": idle, "order": KNOBS.len() }),
    );
    lively.insert("idletext".into(), json!({ "type": "textbox", "text": label, "value": idle }));

    let page = PACK_PAGE.replace("__ADDRESS__", &format!("http://127.0.0.1:{PORT}/wall?k={key}"));
    let project = json!({
        "file": "index.html",
        "title": "Lantun",
        "type": "web",
        "visibility": "private",
        "description": "Lirik Lantun. Berisi kunci pribadi: jangan diterbitkan ke Workshop.",
        "general": { "properties": engine },
    });
    let info = json!({
        "Title": "Lantun",
        "Author": "abdullpg",
        "Desc": "Lirik Lantun di wallpaper",
        "FileName": "index.html",
        "Type": 1,
    });
    let files = [
        ("index.html", page),
        ("project.json", format!("{project:#}")),
        ("LivelyInfo.json", format!("{info:#}")),
        ("LivelyProperties.json", format!("{:#}", Value::Object(lively))),
    ];

    let fail = |e: &dyn std::fmt::Display| format!("wallpaper: {e}");
    std::fs::create_dir_all(dir).map_err(|e| fail(&e))?;
    let zipped = std::fs::File::create(dir.join("lantun-lively.zip")).map_err(|e| fail(&e))?;
    let mut zip = zip::ZipWriter::new(zipped);
    for (name, body) in files {
        std::fs::write(dir.join(name), &body).map_err(|e| fail(&e))?;
        zip.start_file(name, zip::write::SimpleFileOptions::default()).map_err(|e| fail(&e))?;
        std::io::Write::write_all(&mut zip, body.as_bytes()).map_err(|e| fail(&e))?;
    }
    zip.finish().map_err(|e| fail(&e))?;
    Ok(())
}

/// Where Wallpaper Engine keeps the user's own wallpapers, if Steam has it installed.
pub fn engine_projects() -> Option<std::path::PathBuf> {
    use std::path::PathBuf;
    let mut libraries: Vec<PathBuf> =
        ('C'..='H').map(|d| PathBuf::from(format!("{d}:\\SteamLibrary"))).collect();
    if let Some(programs) = std::env::var_os("ProgramFiles(x86)") {
        let steam = PathBuf::from(programs).join("Steam");
        // Steam lists the libraries it has on other drives here, one `"path"  "D:\\Games"` a line.
        let list = std::fs::read_to_string(steam.join("steamapps/libraryfolders.vdf"));
        for line in list.unwrap_or_default().lines() {
            if let Some(rest) = line.trim().strip_prefix("\"path\"") {
                libraries.push(rest.trim().trim_matches('"').replace("\\\\", "\\").into());
            }
        }
        libraries.push(steam);
    }
    libraries
        .into_iter()
        .map(|l| l.join("steamapps/common/wallpaper_engine/projects"))
        .find(|p| p.is_dir())
        .map(|p| p.join("myprojects"))
}

/// How many wallpaper pages are connected right now.
pub fn watchers() -> usize {
    FEED.receiver_count()
}

pub fn stop() {
    if let Ok(mut running) = RUNNING.lock() {
        if let Some((_, task)) = running.take() {
            task.abort();
        }
    }
}

/// The music's levels, for a page that moves with it. Not kept: the next ones follow at once.
pub fn bands(levels: &[u8]) {
    if FEED.receiver_count() == 0 {
        return;
    }
    // A list of numbers prints as JSON.
    let _ = FEED.send(format!("event: bands\ndata: {levels:?}\n\n"));
}

/// Keep and pass on what the app says is playing: `state` (song, lyrics, look) or `clock`.
pub fn publish(kind: &str, data: &str) -> Result<(), String> {
    let slot = match kind {
        "state" => 0,
        "clock" => 1,
        _ => return Err("wallpaper: unknown frame".into()),
    };
    // A line break would end the frame and let the rest pose as another.
    if data.contains(['\n', '\r']) {
        return Err("wallpaper: frame on more than one line".into());
    }
    let frame = format!("event: {kind}\ndata: {data}\n\n");
    LAST.lock().map_err(|e| e.to_string())?[slot].clone_from(&frame);
    // Nobody listening is not an error.
    let _ = FEED.send(frame);
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_pack_is_complete_and_carries_the_address() {
        let dir = tempfile::tempdir().unwrap();
        let key = "0123456789abcdef0123456789abcdef";
        super::export(dir.path(), key).unwrap();
        let read = |n: &str| std::fs::read_to_string(dir.path().join(n)).unwrap();
        assert!(read("index.html").contains(&format!("/wall?k={key}")));
        for name in ["project.json", "LivelyInfo.json", "LivelyProperties.json"] {
            serde_json::from_str::<serde_json::Value>(&read(name)).unwrap();
        }
        assert!(dir.path().join("lantun-lively.zip").metadata().unwrap().len() > 0);
        assert!(super::export(dir.path(), "x'; alert(1)//").is_err());
    }

    use super::*;

    #[test]
    fn only_local_reads_and_the_state_needs_the_key() {
        let host = format!("127.0.0.1:{PORT}");
        let ask = |m: Method, h: &str, p: &str, q: Option<&str>| route(&m, Some(h), p, q, "secret");
        assert_eq!(ask(Method::GET, &host, "/wall", None), Route::Page);
        assert_eq!(ask(Method::GET, &host, "/bahan/bata.webp", None), Route::Asset);
        assert_eq!(ask(Method::GET, &host, "/rain/harbor.webm", None), Route::Asset);
        assert_eq!(ask(Method::GET, &host, "/bunga/aster.webp", None), Route::Asset);
        assert_eq!(ask(Method::GET, &host, "/events", Some("k=secret")), Route::Events);
        assert_eq!(ask(Method::GET, &host, "/events", Some("k=guess")), Route::Refused(403));
        assert_eq!(ask(Method::GET, &host, "/events", None), Route::Refused(403));
        assert_eq!(ask(Method::POST, &host, "/wall", None), Route::Refused(405));
        assert_eq!(ask(Method::GET, "evil.example:47615", "/wall", None), Route::Refused(403));
        assert_eq!(ask(Method::GET, &host, "/_app/../secret", None), Route::Refused(404));
        assert_eq!(ask(Method::GET, &host, "/settings", None), Route::Refused(404));
        assert!(publish("state", "{}\nevent: clock").is_err());
    }
}
