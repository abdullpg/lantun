//! The plugins in `<app data>/plugins` (`lantun-plugin-host`). One is run, and its styles applied,
//! only while its files are exactly the ones the listener switched on: what is kept is a hash of
//! them, not a yes.
//!
//! | Module | What it does |
//! |---|---|
//! | here | What is installed: list, look inside, switch on and off, install, remove |
//! | [`lists`] | The `index.json` lists and downloading from them |
//! | [`events`] | Sending a plugin an event and carrying out its answer |
//! | [`access`] | What reaches outside the app: web, files, links, and the record of them |

pub mod access;
pub mod events;
pub mod lists;

use std::{
    collections::BTreeMap,
    io::Read,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use lantun_plugin_api::{Command, Event};
use lantun_plugin_host::{self as host, index, scan, Package};
use serde::Serialize;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Manager, State};

use crate::state::AppState;

pub(crate) type St<'a> = State<'a, Arc<AppState>>;

/// Id to the hash of the files that were switched on, as JSON.
const TRUST: &str = "plugins_trust";
/// Id to where it was installed from: a list's URL, or [`FROM_FILE`].
const ORIGIN: &str = "plugins_origin";
/// Hashes the official list has withdrawn, kept so it holds without the network.
const REVOKED: &str = "plugins_revoked";
/// The key of the official list's publisher: what earns the "official" mark.
const OFFICIAL_KEY: &str = "f1VKPYRq49/EuK50dRmZsp1XP796zvfBPsNtPYEXiac=";
const FROM_FILE: &str = "file";
/// A zip that was shown to the listener and waits for their yes: its hash, origin and files.
static PENDING: Mutex<Option<(String, String, Package)>> = Mutex::new(None);

#[derive(Serialize)]
pub struct Info {
    id: String,
    name: String,
    version: String,
    author: String,
    description: String,
    permissions: Vec<String>,
    /// The sites it may ask.
    hosts: Vec<String>,
    /// The publisher's key, shortened for reading.
    signer: String,
    official: bool,
    /// Its publisher withdrew this version.
    revoked: bool,
    enabled: bool,
    /// It was on, and its files are not what they were then.
    changed: bool,
    panel: bool,
    code: bool,
    styles: bool,
    commands: Vec<Command>,
    css: String,
    vars: BTreeMap<String, String>,
    /// Why it cannot be read or run.
    error: Option<String>,
}

#[derive(Serialize)]
pub struct Listing {
    /// Where the plugins are.
    dir: String,
    plugins: Vec<Info>,
}

#[derive(Serialize)]
pub struct FileRow {
    name: String,
    size: usize,
}

/// What the listener reads before a zip is installed.
#[derive(Serialize)]
pub struct Review {
    id: String,
    name: String,
    version: String,
    author: String,
    description: String,
    permissions: Vec<String>,
    hosts: Vec<String>,
    signer: String,
    official: bool,
    /// Permissions and sites the installed version did not have.
    added: Vec<String>,
    /// The installed version this would replace.
    replaces: Option<String>,
    code: bool,
    styles: bool,
    files: Vec<FileRow>,
    /// Of the zip itself, to compare with the one its author published.
    sha256: String,
    /// The installed plugin of this id came from somewhere else.
    other_source: bool,
    report: scan::Report,
}

pub(crate) fn root(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?.join("plugins");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

pub(crate) fn read_json<T: Default + serde::de::DeserializeOwned>(
    state: &AppState,
    key: &str,
) -> T {
    state.db.get_setting(key).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub(crate) fn write_json(state: &AppState, key: &str, value: &impl Serialize) {
    state.db.set_setting(key, &serde_json::to_string(value).unwrap_or_default());
}

pub(crate) fn trust(state: &AppState) -> BTreeMap<String, String> {
    read_json(state, TRUST)
}

fn set_origin(state: &AppState, id: &str, origin: Option<String>) {
    let mut all: BTreeMap<String, String> = read_json(state, ORIGIN);
    match origin {
        Some(origin) => all.insert(id.into(), origin),
        None => all.remove(id),
    };
    write_json(state, ORIGIN, &all);
}

pub(crate) fn kept_key(id: &str) -> String {
    format!("plugin_state:{id}")
}

/// Off the async runtime: reading a plugin takes disk, and running one may use all its fuel.
pub(crate) async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())
}

fn info(state: &AppState, dir: &Path, id: String, trusted: Option<&String>) -> Info {
    let mut info = Info {
        name: id.clone(),
        version: String::new(),
        author: String::new(),
        description: String::new(),
        permissions: Vec::new(),
        hosts: Vec::new(),
        signer: String::new(),
        official: false,
        revoked: false,
        enabled: false,
        changed: false,
        panel: false,
        code: false,
        styles: false,
        commands: Vec::new(),
        css: String::new(),
        vars: BTreeMap::new(),
        error: None,
        id: id.clone(),
    };
    let checked = Package::from_dir(&dir.join(&id)).and_then(|p| p.check().map(|c| (p, c)));
    let (package, checked) = match checked {
        Ok(ok) => ok,
        Err(e) => {
            info.error = Some(e.to_string());
            return info;
        }
    };
    let m = &checked.manifest;
    info.name = m.name.clone();
    info.version = m.version.clone();
    info.author = m.author.clone();
    info.description = m.description.clone();
    info.permissions = m.permissions.clone();
    info.hosts = m.hosts.clone();
    info.panel = m.may("panel");
    info.code = package.module().is_some();
    info.styles = !m.styles.is_empty();
    info.signer = host::fingerprint(&checked.publisher);
    info.official = checked.publisher == OFFICIAL_KEY;
    let digest = package.digest();
    info.revoked = read_json::<Vec<String>>(state, REVOKED).contains(&digest);
    info.enabled = !info.revoked && trusted == Some(&digest);
    info.changed = !info.revoked && trusted.is_some() && !info.enabled;
    // A plugin that is off is not run and styles nothing, not even to ask for its commands.
    if info.enabled {
        match events::send(state, &package, m, &id, &Event::Load, &Event::Load) {
            Ok(reply) => {
                info.commands = reply.commands;
                info.vars = reply.vars.unwrap_or_default();
            }
            Err(e) => info.error = Some(e.to_string()),
        }
        info.css = checked.css;
    }
    info
}

#[tauri::command]
pub async fn plugins_list(app: AppHandle, state: St<'_>) -> Result<Listing, String> {
    let dir = root(&app)?;
    let state = state.inner().clone();
    blocking(move || {
        let trusted = trust(&state);
        let plugins = host::discover(&dir)
            .into_iter()
            .map(|id| {
                let digest = trusted.get(&id);
                info(&state, &dir, id, digest)
            })
            .collect();
        Listing { dir: dir.to_string_lossy().into_owned(), plugins }
    })
    .await
}

/// Everything inside an installed plugin, to be read.
#[tauri::command]
pub async fn plugin_inspect(app: AppHandle, id: String) -> Result<scan::Report, String> {
    if !host::valid_id(&id) {
        return Err(host::Error::Name.to_string());
    }
    let dir = root(&app)?.join(id);
    blocking(move || {
        let package = Package::from_dir(&dir)?;
        Ok::<_, host::Error>(scan::scan(&package, &package.manifest()?))
    })
    .await?
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn plugin_set_enabled(
    app: AppHandle,
    id: String,
    on: bool,
    state: St<'_>,
) -> Result<(), String> {
    if !host::valid_id(&id) {
        return Err(host::Error::Name.to_string());
    }
    let dir = root(&app)?.join(&id);
    let mut all = trust(&state);
    if on {
        let digest =
            blocking(move || Package::from_dir(&dir).and_then(|p| p.check().map(|_| p.digest())))
                .await?
                .map_err(|e| e.to_string())?;
        if read_json::<Vec<String>>(&state, REVOKED).contains(&digest) {
            return Err("its publisher withdrew this version".into());
        }
        all.insert(id, digest);
    } else {
        all.remove(&id);
    }
    write_json(&state, TRUST, &all);
    Ok(())
}

/// The way out when a plugin's styles make the window hard to use (Ctrl+Alt+Shift+P).
#[tauri::command]
pub fn plugins_disable_all(state: St<'_>) {
    write_json(&state, TRUST, &BTreeMap::<String, String>::new());
}

/// Check all of a zip and hold its bytes for [`plugin_install`]. Nothing is written.
pub(crate) fn review(
    dir: &Path,
    zip: &[u8],
    origin: String,
    origins: &BTreeMap<String, String>,
    listed: Option<&index::Entry>,
) -> Result<Review, host::Error> {
    let package = Package::from_zip(zip)?;
    let host::Checked { manifest: m, publisher, .. } = package.check()?;
    if m.id.is_empty() {
        return Err(host::Error::Refused("plugin.json has no \"id\"".into()));
    }
    // A list that says one thing and ships another is not to be trusted with either.
    if let Some(entry) = listed {
        if entry.publisher != publisher {
            return Err(host::Error::Refused(
                "the zip is signed by another key than listed".into(),
            ));
        }
        if entry.id != m.id {
            return Err(host::Error::Refused("the zip is a different plugin than listed".into()));
        }
        if m.permissions.iter().any(|p| !entry.permissions.contains(p))
            || m.hosts.iter().any(|h| !entry.hosts.contains(h))
        {
            return Err(host::Error::Refused("the zip asks for more than the list says".into()));
        }
    }
    let there = Package::from_dir(&dir.join(&m.id)).ok();
    // As with an app's signing key: a later version comes from the same hand, or not at all.
    if there.as_ref().and_then(|p| p.publisher().ok()).is_some_and(|old| old != publisher) {
        return Err(host::Error::Refused(
            "a plugin of this id by another publisher is installed; remove it first".into(),
        ));
    }
    let installed = there.and_then(|p| p.manifest().ok());
    let sha256 = format!("{:x}", Sha256::digest(zip));
    let review = Review {
        added: match &installed {
            Some(old) => m
                .permissions
                .iter()
                .filter(|p| !old.may(p))
                .chain(m.hosts.iter().filter(|h| !old.hosts.contains(h)))
                .cloned()
                .collect(),
            None => Vec::new(),
        },
        other_source: installed.is_some() && origins.get(&m.id) != Some(&origin),
        replaces: installed.map(|old| old.version),
        code: package.module().is_some(),
        styles: !m.styles.is_empty(),
        files: package.files().map(|(name, size)| FileRow { name: name.into(), size }).collect(),
        report: scan::scan(&package, &m),
        id: m.id,
        name: m.name,
        version: m.version,
        author: m.author,
        description: m.description,
        permissions: m.permissions,
        hosts: m.hosts,
        signer: host::fingerprint(&publisher),
        official: publisher == OFFICIAL_KEY,
        sha256: sha256.clone(),
    };
    *PENDING.lock().unwrap_or_else(|e| e.into_inner()) = Some((sha256, origin, package));
    Ok(review)
}

/// Ask for a zip on disk and say what it is.
#[tauri::command]
pub async fn plugin_pick(
    app: AppHandle,
    window: tauri::WebviewWindow,
    state: St<'_>,
    filter: String,
) -> Result<Option<Review>, String> {
    use tauri_plugin_dialog::DialogExt;

    let dialog = app.dialog().file().set_parent(&window).add_filter(&filter, &["zip"]);
    let Some(file) = dialog.blocking_pick_file() else {
        return Ok(None);
    };
    let path = file.into_path().map_err(|e| e.to_string())?;
    let dir = root(&app)?;
    let origins = read_json(&state, ORIGIN);
    blocking(move || -> Result<Option<Review>, host::Error> {
        let mut zip = Vec::new();
        std::fs::File::open(path)?.take(host::package::ZIP as u64 + 1).read_to_end(&mut zip)?;
        review(&dir, &zip, FROM_FILE.into(), &origins, None).map(Some)
    })
    .await?
    .map_err(|e| e.to_string())
}

/// Write the zip that [`plugin_pick`] or [`lists::plugin_fetch`] showed: the bytes held since
/// then, not anything read again. It arrives switched off.
#[tauri::command]
pub async fn plugin_install(app: AppHandle, sha256: String, state: St<'_>) -> Result<(), String> {
    let Some((held, origin, package)) = PENDING.lock().unwrap_or_else(|e| e.into_inner()).take()
    else {
        return Err("nothing is waiting to be installed".into());
    };
    if held != sha256 {
        return Err("that is not the plugin that was shown".into());
    }
    let dir = root(&app)?;
    let id = package.manifest().map_err(|e| e.to_string())?.id;
    let mut all = trust(&state);
    all.remove(&id);
    write_json(&state, TRUST, &all);
    let written = id.clone();
    blocking(move || package.install(&dir, &written)).await?.map_err(|e| e.to_string())?;
    set_origin(&state, &id, Some(origin));
    Ok(())
}

#[tauri::command]
pub async fn plugin_remove(app: AppHandle, id: String, state: St<'_>) -> Result<(), String> {
    let dir = root(&app)?;
    let mut all = trust(&state);
    all.remove(&id);
    write_json(&state, TRUST, &all);
    if host::valid_id(&id) {
        state.db.set_setting(&kept_key(&id), "");
        set_origin(&state, &id, None);
    }
    blocking(move || host::remove(&dir, &id)).await?.map_err(|e| e.to_string())
}
