//! One event to the plugins that are on, and what each answered carried out. What happens in the
//! app (sound, the web, files, links) is done here; what happens on screen goes back to the UI
//! (`plugins.svelte.ts`).

use std::{
    collections::{BTreeMap, VecDeque},
    path::PathBuf,
    sync::{Arc, Mutex},
};

use lantun_plugin_api::{Action, Event, FoundLyrics, Reply, Track, Widget};
use lantun_plugin_host::{self as host, Manifest, Package};
use serde::Serialize;
use tauri::AppHandle;

use super::{access, blocking, kept_key, root, trust, St};
use crate::state::AppState;

/// One run at a time, so a plugin's saved text is never written by two at once.
static RUN: Mutex<()> = Mutex::new(());
const MOST_MODULES: usize = 16;
/// How far an answer can lead: an event, what it fetched, and one more fetch from that.
const DEEPEST: usize = 2;
const MOST_FETCHES: usize = 4;

#[derive(Serialize)]
pub struct Done {
    plugin: String,
    name: String,
    actions: Vec<Action>,
    panel: Option<Vec<Widget>>,
    vars: Option<BTreeMap<String, String>>,
    notes: Option<Vec<String>>,
    /// The sound effects as they were before this plugin changed them, to put back.
    undo: Option<player::Rack>,
}

/// One event to one plugin, keeping whatever it asked to keep.
pub(crate) fn send(
    state: &AppState,
    package: &Package,
    manifest: &Manifest,
    id: &str,
    event: &Event,
    origin: &Event,
) -> Result<Reply, host::Error> {
    let Some(wasm) = package.module() else { return Ok(Reply::default()) };
    let _one = RUN.lock().unwrap_or_else(|e| e.into_inner());
    let kept = state.db.get_setting(&kept_key(id)).unwrap_or_default();
    let reply = host::call(wasm, manifest, event, origin, &kept)?;
    if let Some(new) = &reply.state {
        state.db.set_setting(&kept_key(id), new);
    }
    Ok(reply)
}

/// The plugins that are on and may look lyrics up, loaded and unchanged since they were approved.
fn lyric_sources(state: &AppState) -> Vec<(String, Package, Manifest)> {
    let Ok(dir) = root(&state.app) else { return Vec::new() };
    trust(state)
        .into_iter()
        .filter(|(id, _)| host::valid_id(id))
        .filter_map(|(id, digest)| {
            let package = Package::from_dir(&dir.join(&id)).ok()?;
            let manifest = package.manifest().ok()?;
            let may = manifest.may("lyrics") && manifest.may("network");
            (may && package.digest() == digest).then_some((id, package, manifest))
        })
        .collect()
}

pub(crate) fn has_lyric_source(state: &AppState) -> bool {
    !lyric_sources(state).is_empty()
}

/// Ask every lyric plugin for this song, running the fetches each asks for. Its kept text rides
/// along in memory: two songs looked up at once must not read each other's.
pub(crate) async fn find_lyrics(
    state: &AppState,
    track: Track,
    duration: Option<f64>,
) -> Result<Vec<FoundLyrics>, String> {
    let event = Event::FindLyrics { track, duration };
    let mut found = Vec::new();
    let mut unreachable = false;
    for (id, package, manifest) in lyric_sources(state) {
        if package.module().is_none() {
            continue;
        }
        let package = std::sync::Arc::new(package);
        let mut kept = state.db.get_setting(&kept_key(&id)).unwrap_or_default();
        let mut queue = VecDeque::from([(event.clone(), 0usize)]);
        let mut fetches = 0;
        while let Some((now, depth)) = queue.pop_front() {
            // Off the async runtime, as `Running::plugin` does: a slow plugin must not hold a worker.
            let (module, rules, asked, held) =
                (package.clone(), manifest.clone(), event.clone(), kept.clone());
            let reply = blocking(move || {
                let _one = RUN.lock().unwrap_or_else(|e| e.into_inner());
                module.module().map(|wasm| host::call(wasm, &rules, &now, &asked, &held))
            })
            .await?;
            let reply = match reply {
                Some(Ok(reply)) => reply,
                None => break,
                Some(Err(e)) => {
                    tracing::warn!(plugin = %id, "lyrics plugin failed: {e}");
                    break;
                }
            };
            kept = reply.state.unwrap_or(kept);
            if let Some(lyrics) = reply.lyrics {
                found.push(lyrics);
                break;
            }
            for action in reply.actions {
                let Action::Fetch { id: ask, url, method, body, content_type } = action else {
                    continue;
                };
                if depth < DEEPEST && fetches < MOST_FETCHES {
                    fetches += 1;
                    let request = access::Request { url, method, body, content_type };
                    let (status, body) = access::ask(state, &id, &manifest, request).await;
                    unreachable |= status == 0;
                    queue.push_back((Event::Fetched { id: ask, status, body }, depth + 1));
                }
            }
        }
    }
    // Not reaching a site is no answer: it must not cache as "no lyrics".
    if found.is_empty() && unreachable {
        return Err("plugin could not reach its source".into());
    }
    Ok(found)
}

/// A plugin's sound, set by the app's own engine: numbers clamped, the safety limiter kept, and
/// the listener's headphone correction kept in front of it.
fn set_sound(state: &Arc<AppState>, asked: &serde_json::Value) -> Result<player::Rack, String> {
    let mut rack: player::Rack =
        serde_json::from_value(asked.clone()).map_err(|e| format!("not a sound setup: {e}"))?;
    let before = (*state.player.rack()).clone();
    rack.loud = false;
    rack.v = before.v;
    rack.modules.truncate(MOST_MODULES);
    let headphone = |m: &player::Module| matches!(&m.effect, player::Effect::Equalizer(eq) if eq.headphone.is_some());
    rack.modules.retain(|m| !headphone(m));
    let kept: Vec<_> = before.modules.iter().filter(|m| headphone(m)).cloned().collect();
    rack.modules.splice(0..0, kept);
    state.player.set_rack(rack).map_err(|e| e.to_string())?;
    let app = state.clone();
    crate::eqstore::save_later(state.db.clone(), move || app.player.rack());
    Ok(before)
}

struct Running {
    app: AppHandle,
    window: tauri::WebviewWindow,
    state: Arc<AppState>,
    words: access::Words,
    dir: PathBuf,
}

impl Running {
    async fn plugin(
        &self,
        id: String,
        digest: String,
        event: Event,
    ) -> Result<Option<Done>, String> {
        let folder = self.dir.join(&id);
        let package =
            blocking(move || Package::from_dir(&folder)).await?.map_err(|e| e.to_string())?;
        if package.digest() != digest {
            return Ok(None);
        }
        let manifest = package.manifest().map_err(|e| e.to_string())?;
        // Lyrics are only shown to a plugin that asked to read them.
        if matches!(event, Event::Lyrics { .. }) && !manifest.may("lyrics") {
            return Ok(None);
        }
        let package = Arc::new(package);
        let manifest = Arc::new(manifest);
        let mut done = Done {
            plugin: id.clone(),
            name: manifest.name.clone(),
            actions: Vec::new(),
            panel: None,
            vars: None,
            notes: None,
            undo: None,
        };
        let origin = event.clone();
        let mut queue = VecDeque::from([(event, 0usize)]);
        let mut fetches = 0;
        while let Some((event, depth)) = queue.pop_front() {
            let (state, package2, manifest2, id2, origin2) =
                (self.state.clone(), package.clone(), manifest.clone(), id.clone(), origin.clone());
            let reply =
                blocking(move || send(&state, &package2, &manifest2, &id2, &event, &origin2))
                    .await?
                    .map_err(|e| e.to_string())?;
            done.panel = reply.panel.or(done.panel);
            done.vars = reply.vars.or(done.vars);
            done.notes = reply.notes.or(done.notes);
            for action in reply.actions {
                let further = depth < DEEPEST;
                match action {
                    Action::Audio { rack } => match set_sound(&self.state, &rack) {
                        Ok(before) => {
                            done.undo = done.undo.take().or(Some(before));
                            access::record(&self.state, &id, "changed the sound effects");
                        }
                        Err(e) => access::record(&self.state, &id, e),
                    },
                    Action::Fetch { id: ask, url, method, body, content_type } => {
                        if further && fetches < MOST_FETCHES {
                            fetches += 1;
                            let request = access::Request { url, method, body, content_type };
                            let (status, body) =
                                access::ask(&self.state, &id, &manifest, request).await;
                            queue.push_back((Event::Fetched { id: ask, status, body }, depth + 1));
                        }
                    }
                    Action::PickFile { id: ask } => {
                        let (app, window, state, plugin) =
                            (self.app.clone(), self.window.clone(), self.state.clone(), id.clone());
                        let picked =
                            blocking(move || access::pick(&app, &window, &state, &plugin)).await?;
                        if let Some((name, content)) = picked.filter(|_| further) {
                            queue.push_back((Event::File { id: ask, name, content }, depth + 1));
                        }
                    }
                    Action::SaveFile { name, content } => {
                        let (app, window, state, plugin) =
                            (self.app.clone(), self.window.clone(), self.state.clone(), id.clone());
                        blocking(move || {
                            access::save(&app, &window, &state, &plugin, &name, &content)
                        })
                        .await?;
                    }
                    Action::OpenLink { url } => {
                        let (app, window, state, plugin) =
                            (self.app.clone(), self.window.clone(), self.state.clone(), id.clone());
                        let (title, words) = (manifest.name.clone(), self.words.clone());
                        blocking(move || {
                            access::open_link(&app, &window, &state, &plugin, &title, &url, &words)
                        })
                        .await?;
                    }
                    shown => done.actions.push(shown),
                }
            }
        }
        Ok(Some(done))
    }
}

/// `event` to every plugin that is on, or to `only` that one. One that fails is logged and skipped:
/// a broken plugin must not take another's answer with it.
#[tauri::command]
pub async fn plugin_event(
    app: AppHandle,
    window: tauri::WebviewWindow,
    state: St<'_>,
    event: Event,
    only: Option<String>,
    words: Option<access::Words>,
) -> Result<Vec<Done>, String> {
    // These two are the app's own answers to a plugin; the UI has no business sending them.
    if matches!(event, Event::Fetched { .. } | Event::File { .. } | Event::FindLyrics { .. }) {
        return Err("not an event of the UI's".into());
    }
    let dir = root(&app)?;
    let running = Running {
        app,
        window,
        state: state.inner().clone(),
        words: words.unwrap_or_default(),
        dir,
    };
    let mut all = Vec::new();
    for (id, digest) in trust(&running.state) {
        if only.as_ref().is_some_and(|only| *only != id) || !host::valid_id(&id) {
            continue;
        }
        match running.plugin(id.clone(), digest, event.clone()).await {
            Ok(done) => all.extend(done),
            Err(e) => tracing::warn!(plugin = %id, "plugin failed: {e}"),
        }
    }
    Ok(all)
}
