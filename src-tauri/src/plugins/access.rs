//! What a plugin can have the app do outside itself: ask a site it named, read a file the listener
//! chooses, save one where they say, open a link they agree to. Each is written down, and the
//! dialogs are the system's own, which no plugin's styles can dress up.

use std::{
    io::Read,
    net::{IpAddr, SocketAddr},
    sync::{Mutex, OnceLock},
};

use lantun_plugin_host::{self as host, Manifest};
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use serde::{Deserialize, Serialize};
use tauri::AppHandle;
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};

use super::{read_json, write_json, St};
use crate::state::AppState;

const LOG: &str = "plugins_log";
const MOST_LOGGED: usize = 200;
const PAGE: usize = 256 << 10;
const READ: u64 = 512 << 10;
/// Text and playlists. Nothing that a system would run.
const SAVABLE: [&str; 8] = ["txt", "json", "csv", "md", "lrc", "srt", "m3u", "m3u8"];
static WRITING: Mutex<()> = Mutex::new(());

#[derive(Clone, Serialize, Deserialize)]
pub struct Entry {
    /// Seconds since 1970.
    at: i64,
    plugin: String,
    what: String,
}

pub(crate) fn record(state: &AppState, plugin: &str, what: impl Into<String>) {
    let _one = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let mut all: Vec<Entry> = read_json(state, LOG);
    let what: String = what.into().chars().take(300).collect();
    all.push(Entry { at: crate::db::now_secs(), plugin: plugin.into(), what });
    let extra = all.len().saturating_sub(MOST_LOGGED);
    all.drain(..extra);
    write_json(state, LOG, &all);
}

#[tauri::command]
pub fn plugin_log(state: St<'_>) -> Vec<Entry> {
    read_json(&state, LOG)
}

#[tauri::command]
pub fn plugin_log_clear(state: St<'_>) {
    write_json(&state, LOG, &Vec::<Entry>::new());
}

/// Out on the internet, not this computer or the network it sits in.
fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [a, b, ..] = ip.octets();
            !(ip.is_private()
                || ip.is_loopback()
                || ip.is_link_local()
                || ip.is_documentation()
                || a == 0
                || a >= 224
                || (a == 100 && (64..128).contains(&b)))
        }
        IpAddr::V6(ip) => match ip.to_ipv4_mapped() {
            Some(v4) => public(v4.into()),
            None => {
                let first = ip.segments()[0];
                !(ip.is_loopback()
                    || ip.is_unspecified()
                    || ip.is_multicast()
                    || first & 0xfe00 == 0xfc00
                    || first & 0xffc0 == 0xfe80)
            }
        },
    }
}

/// A public name that points at a private address is refused when it is looked up.
struct PublicOnly;

impl Resolve for PublicOnly {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let found: Vec<SocketAddr> = tokio::net::lookup_host((name.as_str(), 0))
                .await?
                .filter(|a| public(a.ip()))
                .collect();
            if found.is_empty() {
                return Err("that name is not a public address".into());
            }
            Ok(Box::new(found.into_iter()) as Addrs)
        })
    }
}

fn web() -> Result<&'static reqwest::Client, String> {
    static HTTP: OnceLock<reqwest::Client> = OnceLock::new();
    if let Some(client) = HTTP.get() {
        return Ok(client);
    }
    let client = crate::http::proxied_builder()
        .redirect(reqwest::redirect::Policy::none())
        .https_only(true)
        .dns_resolver(std::sync::Arc::new(PublicOnly))
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| e.to_string())?;
    Ok(HTTP.get_or_init(|| client))
}

/// An `https` address with a plain name in it: no login, no port, no bare number.
fn address(typed: &str) -> Result<reqwest::Url, String> {
    let url = reqwest::Url::parse(typed).map_err(|_| "that is not an address".to_string())?;
    let plain = url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && url.domain().is_some();
    plain.then_some(url).ok_or_else(|| "only plain https addresses".to_string())
}

pub(crate) struct Request {
    pub url: String,
    pub method: String,
    pub body: Option<String>,
    pub content_type: Option<String>,
}

/// The status and text of one request, or 0 and why there is none.
pub(crate) async fn ask(
    state: &AppState,
    id: &str,
    manifest: &Manifest,
    r: Request,
) -> (u16, String) {
    let method = if r.method.eq_ignore_ascii_case("post") { "POST" } else { "GET" };
    let answer = async {
        let url = address(&r.url)?;
        let site = url.domain().unwrap_or_default();
        if !host::host_listed(site, &manifest.hosts) {
            return Err(format!("{site} is not one of its sites"));
        }
        let mut request = match method {
            "POST" => web()?.post(url).body(r.body.unwrap_or_default()),
            _ => web()?.get(url),
        };
        if let Some(kind) = r.content_type.as_deref() {
            request = request.header(reqwest::header::CONTENT_TYPE, kind);
        }
        let mut response = request
            .header(reqwest::header::USER_AGENT, "Lantun-plugin")
            .send()
            .await
            .map_err(|e| e.to_string())?;
        let status = response.status().as_u16();
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|e| e.to_string())? {
            bytes.extend_from_slice(&chunk);
            if bytes.len() > PAGE {
                return Err("the answer is larger than 256 KB".into());
            }
        }
        Ok::<_, String>((status, String::from_utf8_lossy(&bytes).into_owned()))
    }
    .await;
    let (status, body) = answer.unwrap_or_else(|why| (0, why));
    record(
        state,
        id,
        format!(
            "{method} {} → {}",
            r.url,
            if status == 0 { body.clone() } else { status.to_string() }
        ),
    );
    (status, body)
}

/// The name and text of a file the listener picks, or `None` if they do not.
pub(crate) fn pick(
    app: &AppHandle,
    window: &tauri::WebviewWindow,
    state: &AppState,
    id: &str,
) -> Option<(String, String)> {
    let file =
        app.dialog().file().set_parent(window).add_filter("Text", &SAVABLE).blocking_pick_file()?;
    let path = file.into_path().ok()?;
    let name = path.file_name()?.to_string_lossy().into_owned();
    let mut bytes = Vec::new();
    std::fs::File::open(&path).ok()?.take(READ + 1).read_to_end(&mut bytes).ok()?;
    let text = (bytes.len() as u64 <= READ).then(|| String::from_utf8(bytes).ok()).flatten();
    match text {
        Some(text) => {
            record(state, id, format!("read {name}"));
            Some((name, text))
        }
        None => {
            record(state, id, format!("could not read {name}: not text, or over 512 KB"));
            None
        }
    }
}

fn savable(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, e)| SAVABLE.contains(&e.to_ascii_lowercase().as_str()))
}

pub(crate) fn save(
    app: &AppHandle,
    window: &tauri::WebviewWindow,
    state: &AppState,
    id: &str,
    name: &str,
    content: &str,
) {
    let mut name: String =
        name.chars().filter(|c| c.is_alphanumeric() || " ._-".contains(*c)).collect();
    name = name.trim_matches(['.', ' ']).to_string();
    if !savable(&name) {
        name.push_str(".txt");
    }
    let dialog = app.dialog().file().set_parent(window).set_file_name(&name);
    let Some(mut path) = dialog.blocking_save_file().and_then(|f| f.into_path().ok()) else {
        return record(state, id, format!("save of {name} cancelled"));
    };
    // Whatever was typed into the dialog, a plugin's text does not become a script.
    if !path.file_name().is_some_and(|n| savable(&n.to_string_lossy())) {
        path.as_mut_os_string().push(".txt");
    }
    match std::fs::write(&path, content) {
        Ok(()) => record(
            state,
            id,
            format!("saved {}", path.file_name().unwrap_or_default().to_string_lossy()),
        ),
        Err(e) => record(state, id, format!("could not save {name}: {e}")),
    }
}

/// The words of the question, in the app's language.
#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Words {
    pub title: String,
    pub open: String,
    pub cancel: String,
}

pub(crate) fn open_link(
    app: &AppHandle,
    window: &tauri::WebviewWindow,
    state: &AppState,
    id: &str,
    name: &str,
    typed: &str,
    words: &Words,
) {
    let url = match address(typed) {
        Ok(url) => url,
        Err(why) => return record(state, id, format!("link refused: {why}: {typed}")),
    };
    let or = |word: &str, other: &str| {
        if word.is_empty() {
            other.to_string()
        } else {
            word.to_string()
        }
    };
    let yes = app
        .dialog()
        .message(format!("{name}\n\n{url}"))
        .title(or(&words.title, "Open this link?"))
        .buttons(MessageDialogButtons::OkCancelCustom(
            or(&words.open, "Open"),
            or(&words.cancel, "Cancel"),
        ))
        .parent(window)
        .blocking_show();
    if !yes {
        return record(state, id, format!("link not opened: {url}"));
    }
    match crate::lastfm::open_browser(url.as_str()) {
        Ok(()) => record(state, id, format!("opened {url}")),
        Err(e) => record(state, id, format!("could not open {url}: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plugins_reach_only_plain_public_addresses() {
        for ip in [
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "0.0.0.0",
            "100.64.0.1",
            "::1",
            "fe80::1",
            "fc00::1",
            "::ffff:127.0.0.1",
        ] {
            assert!(!public(ip.parse().unwrap()), "{ip}");
        }
        assert!(public("93.184.216.34".parse().unwrap()));
        for bad in [
            "http://example.com",
            "https://user@example.com",
            "https://example.com:8080",
            "https://127.0.0.1/",
            "file:///c:/x",
            "javascript:alert(1)",
        ] {
            assert!(address(bad).is_err(), "{bad}");
        }
        assert!(address("https://example.com/a?b=c").is_ok());
        assert!(savable("a.lrc") && !savable("a.bat") && !savable("a.txt.exe") && !savable("a"));
    }
}
