//! The spectrum analyzer's feed: the player's band levels (`Player::band_levels`, measured by the
//! `@viz` filter on the real audio) sent to the webview as the `spectrum` event, about 30 times a
//! second, by one thread that exists only while something is showing it.
//!
//! The event's payload is one number per `player::VIZ_BANDS` entry (31, low to high): RMS dBFS,
//! `VIZ_FLOOR_DB` (-90) to 0, no tilt. Silence and pause read -90 everywhere.
//!
//! The polling, the output-latency lead and the stale-frame drop follow the approach of
//! ergosteur/YTMinamp-limusic (`src-tauri/src/viz.rs`, branch `ytminamp`), GPL-3.0-or-later like
//! this project.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use tauri::Emitter;

use crate::state::AppState;

/// A frame is filtered this long before it is heard (mpv's output buffer), so each reading waits
/// this long before it is drawn.
const LEAD: Duration = Duration::from_millis(200);
/// No new frame for this long means nothing is playing: the bars drop to the floor.
const STALE: Duration = Duration::from_millis(150);
const TICK: Duration = Duration::from_millis(33);

/// Bumped on every switch; a feed thread runs only while it still holds the current value.
static GEN: AtomicU64 = AtomicU64::new(0);

/// Turn the analyzer on or off: the player's filter, and the thread that feeds the event.
pub fn set(state: Arc<AppState>, on: bool) -> Result<(), String> {
    let gen = GEN.fetch_add(1, Ordering::SeqCst) + 1;
    state.player.set_spectrum(on).map_err(|e| e.to_string())?;
    if !on {
        return Ok(());
    }
    std::thread::Builder::new()
        .name("spectrum".into())
        .spawn(move || {
            let mut pacer = Pacer::new(player::VIZ_BANDS.len());
            while GEN.load(Ordering::SeqCst) == gen {
                let reading = state.player.band_levels();
                if let Some(bands) = pacer.step(Instant::now(), reading, state.player.is_paused()) {
                    let _ = state.app.emit("spectrum", bands);
                }
                std::thread::sleep(TICK);
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Turns raw readings into what to send: delayed by [`LEAD`], silent when stale or paused, and
/// nothing at all when it would repeat the last thing sent.
pub(crate) struct Pacer {
    len: usize,
    queue: VecDeque<(Instant, Vec<f32>)>,
    last: Option<(Instant, Vec<f32>)>,
    sent: Option<Vec<f32>>,
}

impl Pacer {
    pub(crate) fn new(len: usize) -> Self {
        Self { len, queue: VecDeque::new(), last: None, sent: None }
    }

    pub(crate) fn step(
        &mut self,
        now: Instant,
        reading: Option<Vec<f32>>,
        paused: bool,
    ) -> Option<Vec<f32>> {
        let silence = vec![player::VIZ_FLOOR_DB; self.len];
        let out = if paused {
            self.queue.clear();
            self.last = None;
            silence
        } else {
            let fresh = reading.and_then(|r| {
                // astats resets every frame, so even a steady tone changes in the last digits:
                // an identical reading is the same frame read again.
                if self.last.as_ref().is_none_or(|(_, last)| *last != r) {
                    self.last = Some((now, r));
                }
                let (at, r) = self.last.as_ref()?;
                (now.duration_since(*at) <= STALE).then(|| r.clone())
            });
            self.queue.push_back((now, fresh.unwrap_or(silence)));
            let mut due = None;
            while self.queue.front().is_some_and(|(at, _)| now.duration_since(*at) >= LEAD) {
                due = self.queue.pop_front().map(|(_, b)| b);
            }
            due?
        };
        if self.sent.as_ref() == Some(&out) {
            return None;
        }
        self.sent = Some(out.clone());
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::{Pacer, LEAD, TICK};
    use std::time::{Duration, Instant};

    fn bands(v: f32) -> Vec<f32> {
        vec![v; player::VIZ_BANDS.len()]
    }

    #[test]
    fn readings_arrive_after_the_lead_and_only_when_they_change() {
        let mut p = Pacer::new(player::VIZ_BANDS.len());
        let t0 = Instant::now();
        assert_eq!(p.step(t0, Some(bands(-30.0)), false), None, "too early to be heard");
        let mut t = t0;
        let mut got = Vec::new();
        for i in 1..=8 {
            t = t0 + TICK * i;
            // A new frame every tick, alternating, so each one is fresh.
            let v = if i % 2 == 0 { -30.0 } else { -24.0 };
            got.push((t - t0, p.step(t, Some(bands(v)), false)));
        }
        let first = got.iter().find(|(_, b)| b.is_some()).unwrap();
        assert!(first.0 >= LEAD, "sent after {:?}", first.0);
        assert_eq!(first.1, Some(bands(-30.0)), "the oldest due reading first");
        // The same frame read again sends nothing new.
        let mut q = Pacer::new(player::VIZ_BANDS.len());
        assert!(q.step(t, Some(bands(-42.0)), false).is_none());
        assert!(q.step(t + LEAD, Some(bands(-42.0)), false).is_some());
        assert!(q.step(t + LEAD + Duration::from_millis(1), Some(bands(-42.0)), false).is_none());
    }

    #[test]
    fn a_stale_reading_and_a_pause_drop_to_silence() {
        let mut p = Pacer::new(player::VIZ_BANDS.len());
        let t0 = Instant::now();
        let mut last = None;
        // One frame, then the same values for a second: playback stopped producing frames.
        for i in 0..30 {
            if let Some(b) = p.step(t0 + TICK * i, Some(bands(-18.0)), false) {
                last = Some(b);
            }
        }
        assert_eq!(last, Some(bands(player::VIZ_FLOOR_DB)), "a frame read for a second is stale");

        let mut p = Pacer::new(player::VIZ_BANDS.len());
        p.step(t0, Some(bands(-18.0)), false);
        assert_eq!(p.step(t0 + LEAD, Some(bands(-12.0)), false), Some(bands(-18.0)));
        assert_eq!(
            p.step(t0 + LEAD + TICK, Some(bands(-6.0)), true),
            Some(bands(player::VIZ_FLOOR_DB)),
            "paused"
        );
        assert_eq!(p.step(t0 + LEAD + TICK * 2, Some(bands(-6.0)), true), None, "once");
        // Off or refused: no readings at all reads as silence.
        let mut p = Pacer::new(player::VIZ_BANDS.len());
        p.step(t0, Some(bands(-18.0)), false);
        p.step(t0 + LEAD, None, false);
        assert_eq!(p.step(t0 + LEAD * 2, None, false), Some(bands(player::VIZ_FLOOR_DB)));
    }
}
