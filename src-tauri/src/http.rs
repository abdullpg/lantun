//! The app's one outbound HTTP client.
//!
//! There used to be six of these inside `src-tauri` (orchestrator, PoToken, cipher fetcher, cipher
//! config, lyrics, and Last.fm twice), each built from its own `Client::builder()`. `reqwest` pools
//! connections and holds its TLS config per client, so that was six rustls configs, six connection
//! pools and six sets of idle sockets to the same handful of Google hosts.
//!
//! Everything the separate clients were configured for (a User-Agent, a timeout) is per-request
//! state, so it moved to the call sites. The User-Agent is deliberately NOT a default here: what
//! YouTube serves for `player.js` depends on it, so it should be visible at the fetch rather than
//! inherited from somewhere else and quietly lost in a later edit.
//!
//! `crates/innertube` keeps its own client on purpose. It is the other side of the transport
//! boundary (context/11) and it configures a proxy per session, which is client-level state.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

/// Desktop Chrome. YouTube serves the web `player.js` and the BotGuard endpoints against this, so
/// the cipher fetcher and the PoToken minter both send it.
pub const WEB_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

static PROXY: OnceLock<String> = OnceLock::new();

/// Point this client at the user's proxy. Called once during setup, before anything fetches:
/// [`client`] reads it when it builds, so a later call changes nothing (the setting already
/// says "restart to apply").
///
/// The `proxy` setting used to reach `crates/innertube` alone, which left player.js, the BotGuard
/// endpoints, lyrics and the music-video proxy going direct (#241).
pub fn set_proxy(proxy: Option<&str>) {
    if let Some(p) = proxy.map(str::trim).filter(|p| !p.is_empty()) {
        let _ = PROXY.set(p.to_owned());
    }
}

/// Whether [`client`] was pointed at a user proxy. mpv gets the same setting as its `http-proxy`
/// (#241), and ffmpeg would send a loopback URL through it, so the audio proxy has to stand down
/// when this is set. See `state::mpv_stream_url`.
pub fn has_proxy() -> bool {
    PROXY.get().is_some()
}

/// The proxy setting itself, for an mpv built after startup (the Recap's preview player).
pub fn proxy() -> Option<&'static str> {
    PROXY.get().map(String::as_str)
}

/// The proxy setting in the one shape a webview takes: `http://` or `socks5://` with an explicit
/// port. Anything else fails the window build in `tauri-runtime-wry` (`parse_proxy_url`), so it
/// leaves the webviews on the system proxy instead. Credentials do not reach WebView2, which wry
/// only hands a host and port.
///
/// The webviews load the artwork and the sign-in page themselves, so before this the setting never
/// reached them and the images broke behind a proxy that only Limusic knew about (#465).
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub fn webview_proxy() -> Option<tauri::Url> {
    static URL: OnceLock<Option<tauri::Url>> = OnceLock::new();
    URL.get_or_init(|| {
        let p = PROXY.get()?;
        let url = webview_url(p);
        if url.is_none() {
            // Scheme only, as in `client`.
            let scheme = p.split_once("://").map_or("(none)", |(s, _)| s);
            tracing::warn!(scheme, "webviews need http:// or socks5:// with a port, going direct");
        }
        url
    })
    .clone()
}

#[cfg_attr(target_os = "macos", allow(dead_code))]
fn webview_url(proxy: &str) -> Option<tauri::Url> {
    tauri::Url::parse(proxy).ok().filter(|u| {
        matches!(u.scheme(), "http" | "socks5") && u.host_str().is_some() && u.port().is_some()
    })
}

/// Gives a webview window the user's proxy, on Windows. Every webview has to get the same one:
/// wry turns it into a WebView2 browser argument, and WebView2 refuses to create an environment
/// whose options differ from the one already running on the same data folder (ERROR_INVALID_STATE),
/// so a window built without it would fail to open. Linux sets it once on the shared WebKit context
/// instead (`tune_webview`), and macOS would need tauri's `macos-proxy` feature.
pub fn proxied<'a, R: tauri::Runtime, M: tauri::Manager<R>>(
    b: tauri::WebviewWindowBuilder<'a, R, M>,
) -> tauri::WebviewWindowBuilder<'a, R, M> {
    #[cfg(windows)]
    if let Some(url) = webview_proxy() {
        return b.proxy_url(url);
    }
    b
}

pub fn client() -> &'static reqwest::Client {
    static HTTP: OnceLock<reqwest::Client> = OnceLock::new();
    // No default User-Agent and no default timeout: both are set per request, by the callers
    // that actually need them.
    HTTP.get_or_init(|| proxied_builder().build().unwrap_or_default())
}

/// [`client`] that follows no redirect, for a fetch held to one host (`autoeq.rs`).
pub fn client_no_redirect() -> Result<&'static reqwest::Client, String> {
    static HTTP: OnceLock<reqwest::Client> = OnceLock::new();
    if let Some(client) = HTTP.get() {
        return Ok(client);
    }
    // No `unwrap_or_default` here: the default client would follow redirects.
    let client = proxied_builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| e.to_string())?;
    Ok(HTTP.get_or_init(|| client))
}

pub(crate) fn proxied_builder() -> reqwest::ClientBuilder {
    let mut b = reqwest::Client::builder();
    if let Some(p) = PROXY.get() {
        match reqwest::Proxy::all(p.as_str()) {
            Ok(proxy) => b = b.proxy(proxy),
            // Scheme only: the URI can carry credentials in its userinfo, and this lands in
            // limusic.log, which is what users attach to bug reports.
            Err(e) => {
                let scheme = p.split_once("://").map_or("(none)", |(s, _)| s);
                tracing::warn!(scheme, "unusable proxy setting, going direct: {e}")
            }
        }
    }
    b
}

/// Whether YouTube Music answers at all. Any status counts, only getting no reply means the
/// network is down.
pub async fn network_reachable() -> bool {
    let up = client()
        .head("https://music.youtube.com/")
        .timeout(std::time::Duration::from_secs(5))
        .send()
        .await
        .is_ok();
    note_network(up);
    up
}

/// What the last page request (`snapshot::reach`) or probe found: no network. Pages then stop
/// waiting out the transport's retries, about 30s when DNS hangs, before showing their saved copy.
static DOWN: AtomicBool = AtomicBool::new(false);
static WATCHER: OnceLock<tauri::AppHandle> = OnceLock::new();

/// Tell the windows (`network`, true when it is back) whenever [`note_network`] changes its mind.
pub fn watch_network(app: tauri::AppHandle) {
    let _ = WATCHER.set(app);
}

pub fn network_down() -> bool {
    DOWN.load(Ordering::Relaxed)
}

pub fn note_network(up: bool) {
    if DOWN.swap(!up, Ordering::Relaxed) == up {
        tell(up);
    }
}

/// A page answered after its saved copy was shown (`snapshot.rs`): the network is up, and the
/// windows fetch the page on screen again (`network` true), even if it was never noted down.
pub fn note_late_answer() {
    DOWN.store(false, Ordering::Relaxed);
    tell(true);
}

fn tell(up: bool) {
    if let Some(app) = WATCHER.get() {
        use tauri::{Emitter, Manager};
        let _ = app.emit("network", up);
        // Back online: fetch the lyrics the kept songs are still missing.
        if up {
            if let Some(state) = app.try_state::<std::sync::Arc<crate::state::AppState>>() {
                crate::lyrics::keep_offline(state.inner());
            }
        }
    }
}

/// Waits about a minute for [`network_reachable`], probing again on a backoff. Returns false if
/// the network never came up.
pub async fn wait_for_network() -> bool {
    for delay in [0, 2, 4, 8, 15, 30] {
        tokio::time::sleep(std::time::Duration::from_secs(delay)).await;
        if network_reachable().await {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::webview_url;

    #[test]
    fn webview_url_takes_only_what_wry_can_build() {
        assert!(webview_url("http://127.0.0.1:7890").is_some());
        assert!(webview_url("socks5://user:pass@proxy.lan:1080").is_some());
        // `parse_proxy_url` refuses these schemes, which would fail the window build.
        assert!(webview_url("https://proxy.lan:8443").is_none());
        assert!(webview_url("socks5h://proxy.lan:1080").is_none());
        // No port reaches wry as an empty one, and the url crate drops a default :80.
        assert!(webview_url("http://proxy.lan").is_none());
        assert!(webview_url("http://proxy.lan:80").is_none());
        assert!(webview_url("127.0.0.1:7890").is_none());
    }
}
