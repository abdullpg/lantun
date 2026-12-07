//! The equalizer on disk, all in `settings`: `eq_state` (the current [`EqConfig`]) and
//! `eq_user_presets` (a JSON array of [`EqPreset`]). `eq_bands` is the 10-slider setting of
//! earlier versions, read once there is no `eq_state` and never written.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use player::EqConfig;
use serde::{Deserialize, Serialize};

use crate::db::Db;

const STATE: &str = "eq_state";
const PRESETS: &str = "eq_user_presets";
const SAVE_AFTER: Duration = Duration::from_millis(500);
const MAX_PRESETS: usize = 100;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EqPreset {
    pub name: String,
    /// Shipped with the app: can't be saved over or deleted.
    #[serde(default)]
    pub builtin: bool,
    #[serde(flatten)]
    pub eq: EqConfig,
}

/// What to play at launch. Flat if nothing usable is saved: a bad setting should never be why
/// the audio graph does not start.
pub fn saved(db: &Db) -> EqConfig {
    db.get_setting(STATE)
        .and_then(|s| serde_json::from_str::<EqConfig>(&s).ok())
        .map(EqConfig::sanitized)
        .unwrap_or_else(|| EqConfig::graphic10(&legacy_gains(db)))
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
pub fn save_later(db: Arc<Db>, read: impl FnOnce() -> Arc<EqConfig> + Send + 'static) {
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
    let builtin = player::EQ_PRESETS.iter().map(|(name, gains)| EqPreset {
        name: name.to_string(),
        builtin: true,
        eq: EqConfig { on: true, ..EqConfig::graphic10(gains) },
    });
    builtin.chain(user_presets(db).unwrap_or_default()).collect()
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
pub fn save_preset(db: &Db, name: &str, eq: EqConfig) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 64 {
        return Err("A preset name has 1 to 64 characters".into());
    }
    if player::EQ_PRESETS.iter().any(|(b, _)| b.eq_ignore_ascii_case(name)) {
        return Err("That name belongs to a built-in preset".into());
    }
    let preset = EqPreset { name: name.into(), builtin: false, eq: eq.sanitized() };
    edit_presets(db, |list| {
        match list.iter().position(|p| p.name == preset.name) {
            Some(i) => list[i] = preset,
            None if list.len() >= MAX_PRESETS => return Err("Too many presets".into()),
            None => list.push(preset),
        }
        Ok(())
    })
}

pub fn delete_preset(db: &Db, name: &str) -> Result<(), String> {
    edit_presets(db, |list| {
        list.retain(|p| p.name != name);
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use player::{EqMode, EqType};

    fn db() -> Db {
        Db::open(std::path::Path::new(":memory:")).unwrap()
    }

    /// The shape of `EqState` in `ui/src/lib/eq-curve.ts`, which carries no `v`.
    const UI: &str = r#"{"on":true,"preamp":-2,"out":0,"mode":"graphic15","bands":[
        {"on":true,"type":"lowshelf","f":31.5,"g":3,"q":0.707},
        {"on":false,"type":"bandpass","f":1000,"g":0,"q":2}]}"#;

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
        assert_eq!(saved(&db), EqConfig::default());
        db.set_setting("eq_bands", "[3,0,0,0,0,0,0,0,0,-4]");
        let eq = saved(&db);
        assert!(eq.on && eq.mode == EqMode::Graphic10);
        assert_eq!((eq.bands[0].f, eq.bands[0].g, eq.bands[0].q), (31.0, 3.0, player::OCTAVE_Q));
        assert_eq!((eq.bands[9].f, eq.bands[9].g), (16000.0, -4.0));
        for bad in ["[1,2]", "[99,0,0,0,0,0,0,0,0,0]", "no"] {
            db.set_setting("eq_bands", bad);
            assert_eq!(saved(&db), EqConfig::default(), "{bad}");
        }
        db.set_setting("eq_bands", "[3,0,0,0,0,0,0,0,0,-4]");
        db.set_setting(STATE, UI);
        assert_eq!(saved(&db).mode, EqMode::Graphic15);
        db.set_setting(STATE, "garbage");
        assert_eq!(saved(&db).bands[0].g, 3.0);
    }

    #[test]
    fn presets_save_replace_delete_and_survive_clearing_caches() {
        let db = db();
        let built_in = presets(&db).len();
        assert_eq!(built_in, player::EQ_PRESETS.len());
        assert!(presets(&db).iter().all(|p| p.builtin && p.eq.on && p.eq.bands.len() == 10));

        let mut eq: EqConfig = serde_json::from_str(UI).unwrap();
        save_preset(&db, " mine ", eq.clone()).unwrap();
        eq.preamp = -99.0;
        save_preset(&db, "mine", eq.clone()).unwrap();
        let mine = presets(&db).pop().unwrap();
        assert_eq!((mine.name.as_str(), mine.builtin, mine.eq.preamp), ("mine", false, -48.0));
        assert_eq!(presets(&db).len(), built_in + 1);
        assert!(save_preset(&db, "Rock", eq.clone()).is_err());
        assert!(save_preset(&db, "  ", eq.clone()).is_err());

        db.set_setting(STATE, UI);
        db.clear_stream_cache();
        crate::thumbcache::clear(&db);
        assert_eq!(saved(&db).mode, EqMode::Graphic15);
        assert_eq!(presets(&db).len(), built_in + 1);

        delete_preset(&db, "mine").unwrap();
        assert_eq!(presets(&db).len(), built_in);

        db.set_setting(PRESETS, "not json");
        assert!(save_preset(&db, "mine", eq).is_err());
        assert_eq!(db.get_setting(PRESETS).unwrap(), "not json");
    }

    #[tokio::test]
    async fn a_burst_of_changes_is_one_late_write() {
        let db = Arc::new(db());
        for g in 1..=3 {
            let eq = Arc::new(EqConfig::graphic10(&[f64::from(g); 10]));
            save_later(db.clone(), move || eq);
        }
        assert_eq!(db.get_setting(STATE), None, "written during the drag");
        tokio::time::sleep(SAVE_AFTER * 3).await;
        assert_eq!(saved(&db).bands[0].g, 3.0);
    }
}
