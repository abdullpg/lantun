//! The level meters' feed: `Player::meter_levels` sent to the webview as the `meters` event, about
//! 18 times a second, by one thread that exists only while something is showing it. Paced like
//! the spectrum (`spectrum.rs`): delayed by the output buffer, silent when stale or paused.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::Emitter;

use crate::spectrum::Pacer;
use crate::state::AppState;

const TICK: Duration = Duration::from_millis(55);

static GEN: AtomicU64 = AtomicU64::new(0);

/// Left and right, dBFS, -90 to 0.
#[derive(Clone, Serialize)]
struct Levels {
    peak: [f32; 2],
    rms: [f32; 2],
}

#[derive(Clone, Serialize)]
struct Meters {
    input: Levels,
    output: Levels,
    /// Of the output: momentary, short-term, integrated (LUFS), range (LU), true peak L and R (dBTP).
    loudness: Option<[f32; 6]>,
}

impl From<&[f32]> for Meters {
    fn from(v: &[f32]) -> Self {
        let side = |i: usize| Levels { peak: [v[i], v[i + 1]], rms: [v[i + 2], v[i + 3]] };
        let loudness = v.get(8..14).and_then(|l| l.try_into().ok());
        Self { input: side(0), output: side(4), loudness }
    }
}

pub fn set(state: Arc<AppState>, on: bool) -> Result<(), String> {
    let gen = GEN.fetch_add(1, Ordering::SeqCst) + 1;
    state.player.set_meters(on).map_err(|e| e.to_string())?;
    if !on {
        return Ok(());
    }
    std::thread::Builder::new()
        .name("meters".into())
        .spawn(move || {
            let mut pacer = Pacer::new(14);
            while GEN.load(Ordering::SeqCst) == gen {
                let reading = state.player.meter_levels().map(|levels| {
                    let mut all = levels.to_vec();
                    all.extend(state.player.loudness().unwrap_or([player::VIZ_FLOOR_DB; 6]));
                    all
                });
                if let Some(v) = pacer.step(Instant::now(), reading, state.player.is_paused()) {
                    let _ = state.app.emit("meters", Meters::from(v.as_slice()));
                }
                std::thread::sleep(TICK);
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(())
}
