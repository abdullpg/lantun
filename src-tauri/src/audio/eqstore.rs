//! The effects rack on disk, all in `settings`: `eq_state` (the current [`Rack`]; a bare
//! [`EqConfig`] from an earlier version reads as a rack holding that equalizer) and
//! `eq_user_presets` (a JSON array of [`EqPreset`]). `eq_bands` is the 10-slider setting of
//! versions before that, read once there is no `eq_state` and never written.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use player::{EqConfig, Module, Rack};
use serde::{Deserialize, Serialize};

use crate::db::Db;

const STATE: &str = "eq_state";
const PRESETS: &str = "eq_user_presets";
const SAVE_AFTER: Duration = Duration::from_millis(500);
const MAX_PRESETS: usize = 100;
const FILE_TAG: u8 = 1;
/// A larger file is not a preset collection.
pub const FILE_MAX_BYTES: usize = 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EqPreset {
    pub name: String,
    /// Shipped with the app: can't be saved over or deleted.
    #[serde(default)]
    pub builtin: bool,
    /// The equalizer's own settings, at the top level as before the rack.
    #[serde(flatten)]
    pub eq: EqConfig,
    /// The whole rack. Empty only on disk, for a preset saved before there was one.
    #[serde(default)]
    pub modules: Vec<Module>,
}

impl EqPreset {
    fn new(name: &str, builtin: bool, rack: Rack) -> Self {
        Self { name: name.into(), builtin, eq: rack.equalizer(), modules: rack.modules }
    }

    fn filled(mut self) -> Self {
        if self.modules.is_empty() {
            self.modules = Rack::from_eq(self.eq.clone()).sanitized().modules;
        }
        self
    }
}

/// What to play at launch. Flat if nothing usable is saved: a bad setting should never be why
/// the audio graph does not start.
pub fn saved(db: &Db) -> Rack {
    db.get_setting(STATE)
        .and_then(|s| parse(&s))
        .unwrap_or_else(|| Rack::from_eq(EqConfig::graphic10(&legacy_gains(db))))
        .sanitized()
}

fn parse(json: &str) -> Option<Rack> {
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    if value.get("modules").is_some() {
        serde_json::from_value(value).ok()
    } else {
        serde_json::from_value(value).ok().map(Rack::from_eq)
    }
}

fn legacy_gains(db: &Db) -> [f64; 10] {
    db.get_setting("eq_bands")
        .and_then(|s| serde_json::from_str::<[f64; 10]>(&s).ok())
        .filter(|v| v.iter().all(|g| (-12.0..=12.0).contains(g)))
        .unwrap_or([0.0; 10])
}

/// Save what `read` returns once no newer call has come for [`SAVE_AFTER`], so a drag writes
/// once.
// ponytail: quitting within SAVE_AFTER of the last change loses it; flush on exit if that bites.
pub fn save_later(db: Arc<Db>, read: impl FnOnce() -> Arc<Rack> + Send + 'static) {
    static LATEST: AtomicU64 = AtomicU64::new(0);
    let mine = LATEST.fetch_add(1, Ordering::SeqCst) + 1;
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(SAVE_AFTER).await;
        if LATEST.load(Ordering::SeqCst) == mine {
            if let Ok(json) = serde_json::to_string(&*read()) {
                db.set_setting(STATE, &json);
            }
        }
    });
}

/// The built-in curves, then the user's.
pub fn presets(db: &Db) -> Vec<EqPreset> {
    let builtin = player::EQ_PRESETS.iter().map(|(name, gains)| {
        let eq = EqConfig { on: true, ..EqConfig::graphic10(gains) };
        EqPreset::new(name, true, Rack::from_eq(eq))
    });
    builtin.chain(user_presets(db).unwrap_or_default().into_iter().map(EqPreset::filled)).collect()
}

fn user_presets(db: &Db) -> Result<Vec<EqPreset>, String> {
    let Some(json) = db.get_setting(PRESETS) else { return Ok(Vec::new()) };
    // An error, not an empty list: saving must not write over presets it could not read.
    serde_json::from_str(&json).map_err(|e| format!("Saved equalizer presets are unreadable: {e}"))
}

/// Read, change, write, one caller at a time.
fn edit_presets(
    db: &Db,
    edit: impl FnOnce(&mut Vec<EqPreset>) -> Result<(), String>,
) -> Result<(), String> {
    static WRITING: Mutex<()> = Mutex::new(());
    let _writing = WRITING.lock().unwrap();
    let mut list = user_presets(db)?;
    edit(&mut list)?;
    db.set_setting(PRESETS, &serde_json::to_string(&list).map_err(|e| e.to_string())?);
    Ok(())
}

/// Add a preset, or replace the user's one of the same name.
pub fn save_preset(db: &Db, name: &str, rack: Rack) -> Result<(), String> {
    let preset = EqPreset::new(valid_name(name)?, false, rack.sanitized());
    edit_presets(db, |list| put(list, preset))
}

fn valid_name(name: &str) -> Result<&str, String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 64 {
        return Err("A preset name has 1 to 64 characters".into());
    }
    // `_31` is the UI's 31-band version of a built-in (`rack.ts`).
    let lower = name.to_ascii_lowercase();
    let base = lower.strip_suffix("_31").unwrap_or(&lower);
    if player::EQ_PRESETS.iter().any(|(b, _)| *b == base) {
        return Err("That name belongs to a built-in preset".into());
    }
    Ok(name)
}

fn put(list: &mut Vec<EqPreset>, preset: EqPreset) -> Result<(), String> {
    match list.iter().position(|p| p.name == preset.name) {
        Some(i) => list[i] = preset,
        None if list.len() >= MAX_PRESETS => return Err("Too many presets".into()),
        None => list.push(preset),
    }
    Ok(())
}

#[derive(Serialize, Deserialize)]
struct PresetFile {
    limusic_presets: u8,
    presets: Vec<EqPreset>,
}

/// The user's presets, each a whole rack, as one JSON file.
pub fn export_presets(db: &Db) -> Result<String, String> {
    let presets: Vec<_> = user_presets(db)?.into_iter().map(EqPreset::filled).collect();
    if presets.is_empty() {
        return Err("There are no presets of your own to export".into());
    }
    serde_json::to_string_pretty(&PresetFile { limusic_presets: FILE_TAG, presets })
        .map_err(|e| e.to_string())
}

/// Merge a file from [`export_presets`] into the user's presets; a same name is replaced. All or
/// nothing. Returns how many it held.
pub fn import_presets(db: &Db, json: &[u8]) -> Result<usize, String> {
    if json.len() > FILE_MAX_BYTES {
        return Err("The file is larger than 1 MB".into());
    }
    let file: PresetFile =
        serde_json::from_slice(json).map_err(|e| format!("Not a preset file: {e}"))?;
    if file.limusic_presets != FILE_TAG || file.presets.is_empty() {
        return Err("Not a preset file".into());
    }
    let mut incoming = Vec::new();
    for p in file.presets {
        if p.modules.is_empty() {
            return Err(format!("Preset \"{}\" has no modules", p.name));
        }
        let rack = Rack { v: 2, modules: p.modules, loud: false }.sanitized();
        incoming.push(EqPreset::new(valid_name(&p.name)?, false, rack));
    }
    let count = incoming.len();
    edit_presets(db, |list| incoming.into_iter().try_for_each(|p| put(list, p)))?;
    Ok(count)
}

pub fn delete_preset(db: &Db, name: &str) -> Result<(), String> {
    edit_presets(db, |list| {
        list.retain(|p| p.name != name);
        Ok(())
    })
}

/// Give the user's preset `from` the name `to`, in its place in the list.
pub fn rename_preset(db: &Db, from: &str, to: &str) -> Result<(), String> {
    let to = valid_name(to)?;
    edit_presets(db, |list| {
        let i = own_index(list, from)?;
        if to != from {
            free_name(list, to)?;
            list[i].name = to.into();
        }
        Ok(())
    })
}

/// A copy of the user's preset `from` under the new name `to`.
pub fn duplicate_preset(db: &Db, from: &str, to: &str) -> Result<(), String> {
    let to = valid_name(to)?;
    edit_presets(db, |list| {
        let i = own_index(list, from)?;
        free_name(list, to)?;
        let copy = EqPreset { name: to.into(), ..list[i].clone() };
        put(list, copy)
    })
}

fn own_index(list: &[EqPreset], name: &str) -> Result<usize, String> {
    list.iter()
        .position(|p| p.name == name)
        .ok_or_else(|| "No preset of yours has that name".into())
}

/// Unlike saving, renaming and copying never replace another preset.
fn free_name(list: &[EqPreset], name: &str) -> Result<(), String> {
    if list.iter().any(|p| p.name == name) {
        return Err("A preset with that name already exists".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use player::{EqMode, EqType};

    fn db() -> Db {
        Db::open(std::path::Path::new(":memory:")).unwrap()
    }

    /// The shape of `EqState` in `ui/src/lib/audio/eq-curve.ts`, which carries no `v`.
    const UI: &str = r#"{"on":true,"preamp":-2,"out":0,"mode":"graphic15","bands":[
        {"on":true,"type":"lowshelf","f":31.5,"g":3,"q":0.707},
        {"on":false,"type":"bandpass","f":1000,"g":0,"q":2}]}"#;

    const RACK: &str = r#"{"v":2,"modules":[
        {"id":"compressor","on":true,"kind":"compressor","params":{"threshold":-20,"ratio":4}},
        {"on":false,"kind":"equalizer","params":{"on":true,"preamp":-3}}]}"#;

    #[test]
    fn reads_the_ui_state_and_round_trips() {
        let cfg: EqConfig = serde_json::from_str(UI).unwrap();
        assert_eq!((cfg.v, cfg.mode, cfg.bands[0].kind), (1, EqMode::Graphic15, EqType::LowShelf));
        assert!(!cfg.bands[1].on);
        let json = serde_json::to_string(&cfg).unwrap();
        assert!(json.contains(r#""type":"lowshelf""#) && json.contains(r#""mode":"graphic15""#));
        assert_eq!(serde_json::from_str::<EqConfig>(&json).unwrap(), cfg);
        assert!(serde_json::from_str::<EqConfig>(r#"{"bands":[{"type":"comb"}]}"#).is_err());
    }

    #[test]
    fn migrates_the_old_sliders_until_a_state_is_saved() {
        let db = db();
        assert_eq!(saved(&db).equalizer(), EqConfig::default());
        db.set_setting("eq_bands", "[3,0,0,0,0,0,0,0,0,-4]");
        let eq = saved(&db).equalizer();
        assert!(eq.on && eq.mode == EqMode::Graphic10);
        assert_eq!((eq.bands[0].f, eq.bands[0].g, eq.bands[0].q), (31.0, 3.0, player::OCTAVE_Q));
        assert_eq!((eq.bands[9].f, eq.bands[9].g), (16000.0, -4.0));
        for bad in ["[1,2]", "[99,0,0,0,0,0,0,0,0,0]", "no"] {
            db.set_setting("eq_bands", bad);
            assert_eq!(saved(&db).equalizer(), EqConfig::default(), "{bad}");
        }
        db.set_setting("eq_bands", "[3,0,0,0,0,0,0,0,0,-4]");
        db.set_setting(STATE, UI);
        assert_eq!(saved(&db).equalizer().mode, EqMode::Graphic15);
        assert_eq!(saved(&db).modules.len(), 1);
        db.set_setting(STATE, "garbage");
        assert_eq!(saved(&db).equalizer().bands[0].g, 3.0);

        // A saved rack comes back whole, in its order.
        let rack: Rack = serde_json::from_str(RACK).unwrap();
        db.set_setting(STATE, &serde_json::to_string(&rack.clone().sanitized()).unwrap());
        assert_eq!(saved(&db), rack.sanitized());
        assert_eq!(saved(&db).modules[0].id, "compressor");
    }

    #[test]
    fn presets_save_replace_delete_and_survive_clearing_caches() {
        let db = db();
        let built_in = presets(&db).len();
        assert_eq!(built_in, player::EQ_PRESETS.len());
        assert!(presets(&db).iter().all(|p| p.builtin && p.eq.on && p.eq.bands.len() == 10));

        let mut eq: EqConfig = serde_json::from_str(UI).unwrap();
        let rack = |eq: &EqConfig| Rack::from_eq(eq.clone());
        save_preset(&db, " mine ", rack(&eq)).unwrap();
        eq.preamp = -99.0;
        let mut both: Rack = serde_json::from_str(RACK).unwrap();
        both = both.with_eq(eq.clone());
        save_preset(&db, "mine", both).unwrap();
        let mine = presets(&db).pop().unwrap();
        assert_eq!((mine.name.as_str(), mine.builtin, mine.eq.preamp), ("mine", false, -48.0));
        assert_eq!(mine.modules.len(), 2);
        assert_eq!(presets(&db).len(), built_in + 1);
        assert!(save_preset(&db, "Rock", rack(&eq)).is_err());
        assert!(save_preset(&db, "  ", rack(&eq)).is_err());
        // A preset from before the rack is a rack with its equalizer.
        let old: EqPreset =
            serde_json::from_str(r#"{"name":"old","on":true,"preamp":-2}"#).unwrap();
        assert_eq!(old.filled().modules.len(), 1);

        db.set_setting(STATE, UI);
        db.clear_stream_cache();
        crate::thumbcache::clear(&db);
        assert_eq!(saved(&db).equalizer().mode, EqMode::Graphic15);
        assert_eq!(presets(&db).len(), built_in + 1);

        delete_preset(&db, "mine").unwrap();
        assert_eq!(presets(&db).len(), built_in);

        db.set_setting(PRESETS, "not json");
        assert!(save_preset(&db, "mine", rack(&eq)).is_err());
        assert_eq!(db.get_setting(PRESETS).unwrap(), "not json");
    }

    #[test]
    fn preset_files_round_trip_and_are_validated() {
        let from = db();
        assert!(export_presets(&from).is_err());
        save_preset(&from, "mine", serde_json::from_str(RACK).unwrap()).unwrap();
        let file = export_presets(&from).unwrap();

        let to = db();
        assert_eq!(import_presets(&to, file.as_bytes()).unwrap(), 1);
        assert_eq!(presets(&to), presets(&from));

        let one = |p: &str| format!(r#"{{"limusic_presets":1,"presets":[{p}]}}"#);
        let module = r#"{"on":true,"kind":"limiter","params":{"ceiling":-999,"release":50}}"#;
        let good = format!(r#"{{"name":"ok","modules":[{module}]}}"#);
        for bad in [
            "[]".into(),
            r#"{"limusic_presets":2,"presets":[]}"#.into(),
            one(r#"{"name":"empty"}"#),
            one(r#"{"name":"x","modules":[{"on":true,"kind":"nope","params":{}}]}"#),
            one(&format!(r#"{good},{{"name":"Rock_31","modules":[{module}]}}"#)),
        ] {
            assert!(import_presets(&to, bad.as_bytes()).is_err(), "{bad}");
        }
        assert_eq!(presets(&to), presets(&from), "a refused file changed something");
        assert!(import_presets(&to, &vec![b' '; FILE_MAX_BYTES + 1]).is_err());
        import_presets(&to, one(&good).as_bytes()).unwrap();
        let clamped = serde_json::to_string(&presets(&to).pop().unwrap()).unwrap();
        assert!(clamped.contains(r#""ceiling":-24.0"#), "{clamped}");
    }

    #[test]
    fn renames_and_duplicates_only_the_users_own_presets() {
        let db = db();
        let rack = |g: f64| Rack::from_eq(EqConfig::graphic10(&[g; 10]));
        save_preset(&db, "A", rack(1.0)).unwrap();
        save_preset(&db, "B", rack(2.0)).unwrap();
        let own = || user_presets(&db).unwrap();
        let names = || own().iter().map(|p| p.name.clone()).collect::<Vec<_>>();
        let a = own()[0].clone();

        rename_preset(&db, "A", " A2 ").unwrap();
        assert_eq!(names(), ["A2", "B"], "keeps its place");
        assert_eq!((&own()[0].eq, &own()[0].modules), (&a.eq, &a.modules));

        duplicate_preset(&db, "A2", "A3").unwrap();
        assert_eq!(names(), ["A2", "B", "A3"]);
        assert_eq!((&own()[2].eq, &own()[2].modules), (&a.eq, &a.modules));
        save_preset(&db, "A3", rack(5.0)).unwrap();
        assert_eq!(own()[0].modules, a.modules, "the copy is independent");

        let before = own();
        for (from, to) in [
            ("A2", "B"),
            ("A2", "flat"),
            ("A2", "Rock_31"),
            ("A2", "  "),
            ("flat", "C"),
            ("no", "C"),
        ] {
            assert!(rename_preset(&db, from, to).is_err(), "rename {from} -> {to}");
            assert!(duplicate_preset(&db, from, to).is_err(), "duplicate {from} -> {to}");
        }
        assert_eq!(own(), before, "a refused change wrote something");
        rename_preset(&db, "A2", "A2").unwrap();
        assert_eq!(own(), before);
    }

    #[tokio::test]
    async fn a_burst_of_changes_is_one_late_write() {
        let db = Arc::new(db());
        for g in 1..=3 {
            let eq = Arc::new(Rack::from_eq(EqConfig::graphic10(&[f64::from(g); 10])));
            save_later(db.clone(), move || eq);
        }
        assert_eq!(db.get_setting(STATE), None, "written during the drag");
        tokio::time::sleep(SAVE_AFTER * 3).await;
        assert_eq!(saved(&db).equalizer().bands[0].g, 3.0);
    }
}
