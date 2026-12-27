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
static FEED: LazyLock<broadcast::Sender<String>> = LazyLock::new(|| broadcast::channel(16).0);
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
    const ASSETS: [&str; 9] = [
        "/_app/",
        "/fonts/",
        "/kertas/",
        "/kolase/",
        "/bahan/",
        "/bunga/",
        "/retro/",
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
        loop {
            match rx.recv().await {
                Ok(frame) => return Some((frame, rx)),
                // A page that fell behind takes up from the newest.
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(broadcast::error::RecvError::Closed) => return None,
            }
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
    let listener = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, PORT))
        .map_err(|e| format!("wallpaper: port {PORT}: {e}"))?;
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
