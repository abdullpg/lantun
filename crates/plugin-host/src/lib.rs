//! Lantun plugins: checking a package ([`package`]), cleaning its CSS ([`css`]) and running its
//! code (here).
//!
//! The code gets no imports at all, so it can reach nothing outside its own memory. What bounds it:
//! a fuel budget (a loop that never ends is stopped), a memory ceiling, a cap on the size of its
//! answer, and the permissions its manifest asks for, which the listener agrees to before it is
//! switched on.

pub mod css;
pub mod index;
pub mod package;
pub mod scan;

use std::{collections::BTreeMap, path::Path};

use lantun_plugin_api::{Action, Event, Reply, Request, Widget};
pub use package::{fingerprint, Checked, Manifest, Package};
use wasmi::{Config, Engine, Linker, Module, Store, StoreLimits, StoreLimitsBuilder};

/// Roughly instructions: far above what answering one event takes, well under a second to run out.
const FUEL: u64 = 50_000_000;
const MEMORY: usize = 16 << 20;
/// Room for a whole word-timed lyric file.
const REPLY: usize = 320 << 10;
const STATE: usize = 8 << 10;
const ACTIONS: usize = 8;
const COMMANDS: usize = 16;
const WIDGETS: usize = 40;
const CHOICES: usize = 16;
const FETCHES: usize = 3;
const VARS: usize = 64;
pub const LINES: usize = 400;
const LYRICS: usize = 256 << 10;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("not a plugin name")]
    Name,
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("not a readable zip: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("plugin.json: {0}")]
    Manifest(serde_json::Error),
    #[error("refused: {0}")]
    Refused(String),
    #[error("plugin.wasm: {0}")]
    Wasm(#[from] wasmi::Error),
    #[error("the plugin answered with something unreadable")]
    Reply,
}

/// An id comes back from the UI and becomes a path, so it may only be a plain folder name.
pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Every plugin folder under `root`, by id, whether or not it can be read.
pub fn discover(root: &Path) -> Vec<String> {
    let mut ids: Vec<String> = std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().join("plugin.json").is_file())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|id| valid_id(id))
        .collect();
    ids.sort();
    ids
}

pub fn remove(root: &Path, id: &str) -> Result<(), Error> {
    if !valid_id(id) {
        return Err(Error::Name);
    }
    Ok(std::fs::remove_dir_all(root.join(id))?)
}

fn engine() -> Engine {
    let mut config = Config::default();
    config.consume_fuel(true);
    Engine::new(&config)
}

/// The module parses, asks the app for nothing, and has the two functions it will be called by.
pub(crate) fn check_module(wasm: &[u8]) -> Result<(), Error> {
    let module = Module::new(&engine(), wasm)?;
    if let Some(import) = module.imports().next() {
        return Err(Error::Refused(format!(
            "plugin.wasm asks the app for \"{}.{}\", and a plugin gets nothing",
            import.module(),
            import.name()
        )));
    }
    for name in ["memory", "lantun_alloc", "lantun_handle"] {
        if module.get_export(name).is_none() {
            return Err(Error::Refused(format!("plugin.wasm does not export {name}")));
        }
    }
    Ok(())
}

/// Whether `host` is one of the sites a plugin named.
pub fn host_listed(host: &str, sites: &[String]) -> bool {
    let host = host.to_ascii_lowercase();
    sites.iter().any(|site| match site.strip_prefix("*.") {
        Some(under) => host.strip_suffix(under).is_some_and(|sub| sub.ends_with('.')),
        None => host == *site,
    })
}

/// One event to a plugin, and what it may do in answer. A fresh instance each time. `origin` is
/// what started it all: the same event, or the one whose fetch or file this is the answer to.
pub fn call(
    wasm: &[u8],
    manifest: &Manifest,
    event: &Event,
    origin: &Event,
    state: &str,
) -> Result<Reply, Error> {
    let engine = engine();
    let module = Module::new(&engine, wasm)?;
    let limits = StoreLimitsBuilder::new().memory_size(MEMORY).instances(1).memories(1).build();
    let mut store: Store<StoreLimits> = Store::new(&engine, limits);
    store.limiter(|limits| limits);
    // A file or a page to read through takes more work than a button press.
    let heavy = matches!(event, Event::Fetched { .. } | Event::File { .. });
    store.set_fuel(if heavy { FUEL * 8 } else { FUEL })?;
    let instance = Linker::new(&engine).instantiate_and_start(&mut store, &module)?;

    let memory = instance.get_memory(&store, "memory").ok_or(Error::Reply)?;
    let alloc = instance.get_typed_func::<u32, u32>(&store, "lantun_alloc")?;
    let handle = instance.get_typed_func::<(u32, u32), u64>(&store, "lantun_handle")?;

    let request = Request { event: event.clone(), state: state.to_string() };
    let input = serde_json::to_vec(&request).map_err(|_| Error::Reply)?;
    let len = input.len() as u32;
    let at = alloc.call(&mut store, len)?;
    memory.write(&mut store, at as usize, &input).map_err(|_| Error::Reply)?;
    let out = handle.call(&mut store, (at, len))?;

    let (at, len) = ((out >> 32) as usize, (out & 0xffff_ffff) as usize);
    if len > REPLY {
        return Err(Error::Reply);
    }
    let mut bytes = vec![0; len];
    memory.read(&store, at, &mut bytes).map_err(|_| Error::Reply)?;
    let reply: Reply = serde_json::from_slice(&bytes).map_err(|_| Error::Reply)?;
    Ok(allowed(reply, manifest, origin))
}

/// What is left of an answer once everything not asked for, or too long, is taken out.
fn allowed(mut reply: Reply, manifest: &Manifest, event: &Event) -> Reply {
    let mut fetches = 0;
    // A song starting is not the listener asking: nothing may land on their clipboard then.
    // Nor may the sound or the playback change under them, or a dialog open. The exceptions:
    // passing a song over is what a filter is for, and asking a named site was agreed to.
    reply.actions.retain(|a| {
        let unasked = matches!(a, Action::Toast { .. } | Action::Skip | Action::Fetch { .. });
        if !(manifest.may(a.permission()) && (event.by_hand() || unasked)) {
            return false;
        }
        // Only a fetch that would run counts against the cap.
        let fetch = matches!(a, Action::Fetch { .. });
        fetches += usize::from(fetch);
        !(fetch && fetches > FETCHES)
    });
    reply.actions.truncate(ACTIONS);
    for action in &mut reply.actions {
        match action {
            Action::Toast { message } => clip(message, 200),
            Action::Copy { text } => clip(text, 4000),
            Action::SaveFile { name, .. } => clip(name, 80),
            Action::Fetch { id, .. } | Action::PickFile { id } => clip(id, 40),
            _ => {}
        }
    }
    reply.commands.truncate(COMMANDS);
    for command in &mut reply.commands {
        clip(&mut command.id, 40);
        clip(&mut command.title, 80);
    }
    let panel = manifest.may("panel") && matches!(event, Event::Panel { .. } | Event::Input { .. });
    reply.panel = reply.panel.filter(|_| panel).map(|mut widgets| {
        widgets.truncate(WIDGETS);
        widgets.iter_mut().for_each(clip_widget);
        widgets
    });
    reply.vars = reply.vars.filter(|_| manifest.may("style")).map(|vars| {
        vars.into_iter().filter(|(k, v)| var_ok(k, v)).take(VARS).collect::<BTreeMap<_, _>>()
    });
    let lines = match event {
        Event::Lyrics { lines, .. } if manifest.may("lyrics") => lines.len().min(LINES),
        _ => 0,
    };
    reply.notes = reply.notes.filter(|_| lines > 0).map(|mut notes| {
        notes.truncate(lines);
        notes.iter_mut().for_each(|n| clip(n, 200));
        notes
    });
    let finding = matches!(event, Event::FindLyrics { .. }) && manifest.may("lyrics");
    reply.lyrics = reply.lyrics.filter(|l| finding && l.text.len() <= LYRICS).map(|mut l| {
        clip(&mut l.source, 60);
        clip(&mut l.format, 10);
        l
    });
    reply.state = reply.state.filter(|s| s.len() <= STATE);
    reply
}

/// A custom property that cannot end its rule or load anything.
fn var_ok(name: &str, value: &str) -> bool {
    let name_ok = name.len() <= 48
        && name.strip_prefix("--").is_some_and(|n| {
            !n.is_empty()
                && n.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        });
    name_ok
        && value.len() <= 120
        && value.bytes().all(|b| b.is_ascii_alphanumeric() || b" #%.,()+*/_-".contains(&b))
        && css::clean(&format!("a{{{name}:{value}}}"), &|_| None).is_ok()
}

fn clip_widget(widget: &mut Widget) {
    match widget {
        Widget::Heading { text } => clip(text, 80),
        Widget::Text { text } => clip(text, 400),
        Widget::Button { id, label }
        | Widget::Toggle { id, label, .. }
        | Widget::Slider { id, label, .. } => {
            clip(id, 40);
            clip(label, 80);
        }
        Widget::Choice { id, label, value, options } => {
            clip(id, 40);
            clip(label, 80);
            clip(value, 40);
            options.truncate(CHOICES);
            for o in options {
                clip(&mut o.value, 40);
                clip(&mut o.label, 40);
            }
        }
        Widget::Divider => {}
    }
}

/// Shortened, and without characters that would make it read as something else.
fn clip(text: &mut String, chars: usize) {
    *text = text
        .chars()
        .filter(|&c| !package::reorders(c) && (!c.is_control() || c == '\n' || c == '\t'))
        .take(chars)
        .collect();
}

#[cfg(test)]
mod tests;
