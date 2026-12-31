//! The spectrum analyzer's feed: band levels, from an FFT of the player's PipeWire stream where
//! there is one (`pwtap.rs`) and else from the player's `@viz` filters (`Player::band_levels`), sent to the webview over an IPC channel, at most about 30 times
//! a second, by one thread that exists only while something is showing it.
//!
//! A message is raw bytes, one per band (`player::viz_bands`, 31 or 120, low to high): 0 is `VIZ_FLOOR_DB`
//! (-90 dBFS RMS) and 255 is 0 dBFS, no tilt. Silence and pause send one all-zero frame, then nothing.
//!
//! The polling, the output-latency lead and the stale-frame drop follow the approach of
//! ergosteur/YTMinamp-limusic (`src-tauri/src/audio/spectrum.rs`, branch `ytminamp`), GPL-3.0-or-later like
//! this project.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tauri::ipc::{Channel, InvokeResponseBody};

use crate::state::AppState;

/// A frame is filtered this long before it is heard (mpv's output buffer), so each reading waits
/// this long before it is drawn.
const LEAD: Duration = Duration::from_millis(200);
/// No new frame for this long means nothing is playing: the bars drop to the floor.
const STALE: Duration = Duration::from_millis(150);
const TICK: Duration = Duration::from_millis(33);

/// Bumped on every switch; a feed thread runs only while it still holds the current value.
static GEN: AtomicU64 = AtomicU64::new(0);

/// dB as the byte the webview reads; the cast saturates.
fn pack(bands: &[f32]) -> Vec<u8> {
    let floor = player::VIZ_FLOOR_DB;
    bands.iter().map(|db| ((db - floor) / -floor * 255.0).round() as u8).collect()
}

/// Who is looking: window label, its channel, and whether it wants the fine resolution. The main
/// window's bars and the island's line each come and go on their own.
static FEEDS: Mutex<Vec<(String, Channel<InvokeResponseBody>, bool)>> = Mutex::new(Vec::new());

/// Turn the analyzer on for `window` (with where to send it, and whether at the fine resolution) or
/// off (`None`): the player's filter, and the one thread that feeds every channel.
pub fn set(
    state: Arc<AppState>,
    window: &str,
    feed: Option<(Channel<InvokeResponseBody>, bool)>,
) -> Result<(), String> {
    // Held throughout: two windows switching at once must reach the player in order.
    let mut all = FEEDS.lock().unwrap_or_else(|e| e.into_inner());
    if feed.is_none() && !all.iter().any(|f| f.0 == window) {
        return Ok(());
    }
    all.retain(|f| f.0 != window);
    all.extend(feed.map(|(feed, fine)| (window.to_string(), feed, fine)));
    let feeds: Vec<_> = all.iter().map(|f| f.1.clone()).collect();
    let fine = all.iter().any(|f| f.2);
    let gen = GEN.fetch_add(1, Ordering::SeqCst) + 1;
    #[cfg(target_os = "linux")]
    let tap = !feeds.is_empty() && crate::pwtap::available();
    #[cfg(not(target_os = "linux"))]
    let tap = false;
    state.player.set_spectrum_bands(!feeds.is_empty() && !tap, fine).map_err(|e| e.to_string())?;
    if feeds.is_empty() {
        return Ok(());
    }
    std::thread::Builder::new()
        .name("spectrum".into())
        .spawn(move || {
            #[cfg(target_os = "linux")]
            if tap {
                if listen(&state, &feeds, gen, fine) {
                    return;
                }
                // `pw-record` would not run: measure inside mpv after all. Under the lock and only
                // while still current, or a switch-off that just landed would be undone.
                let _held = FEEDS.lock().unwrap_or_else(|e| e.into_inner());
                if GEN.load(Ordering::SeqCst) != gen {
                    return;
                }
                if let Err(e) = state.player.set_spectrum_bands(true, fine) {
                    tracing::warn!("spectrum: {e}");
                }
                drop(_held);
            }
            let mut pacer = Pacer::new(player::viz_bands(fine).len());
            let mut sent = Vec::new();
            while GEN.load(Ordering::SeqCst) == gen {
                let paused = state.player.is_paused();
                let reading = if paused { None } else { state.player.band_levels() };
                if let Some(bands) = pacer.step(Instant::now(), reading, paused) {
                    // Levels that differ can still pack to the same bytes: nothing new to draw.
                    let bytes = pack(&bands);
                    if bytes != sent {
                        sent.clone_from(&bytes);
                        for feed in &feeds {
                            let _ = feed.send(InvokeResponseBody::Raw(bytes.clone()));
                        }
                    }
                }
                std::thread::sleep(TICK);
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Feed from the PipeWire stream until switched off (`true`), or give up on it (`false`). What it
/// hears is already on its way to the speakers, so no [`LEAD`].
#[cfg(target_os = "linux")]
fn listen(state: &AppState, feeds: &[Channel<InvokeResponseBody>], gen: u64, fine: bool) -> bool {
    use crate::pwtap::{own_streams, Analyzer, Capture};
    /// How often to look for the stream again: the other deck takes over at a track change. Looking
    /// runs `pw-dump` and stalls the feed for a moment, so seldom while samples are arriving.
    const LOOK: Duration = Duration::from_secs(1);
    const LOOK_HEARD: Duration = Duration::from_secs(4);

    let bands = player::viz_bands(fine);
    let mut analyzer = Analyzer::new(&bands);
    let mut capture: Option<Capture> = None;
    let mut looked: Option<Instant> = None;
    let mut sent = Vec::new();
    while GEN.load(Ordering::SeqCst) == gen {
        let paused = state.player.is_paused();
        if let Some(c) = &capture {
            if c.broken() {
                return false;
            }
        }
        let heard = capture.as_ref().is_some_and(|c| c.window(STALE).is_some());
        let every = if heard { LOOK_HEARD } else { LOOK };
        if !paused && looked.is_none_or(|at| at.elapsed() >= every) {
            looked = Some(Instant::now());
            let streams = own_streams();
            let keep = capture.as_ref().is_some_and(|c| !c.ended() && streams.contains(&c.serial));
            if !keep {
                // The newest stream is the song coming in.
                capture = match streams.into_iter().max().map(Capture::start) {
                    Some(Ok(c)) => Some(c),
                    Some(Err(_)) => return false,
                    None => None,
                };
            }
        }
        let window = capture.as_ref().filter(|_| !paused).and_then(|c| c.window(STALE));
        let bytes = match window {
            Some(w) => pack(&analyzer.levels(&w)),
            None => vec![0; bands.len()],
        };
        if bytes != sent {
            sent.clone_from(&bytes);
            for feed in feeds {
                let _ = feed.send(InvokeResponseBody::Raw(bytes.clone()));
            }
        }
        std::thread::sleep(TICK);
    }
    true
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
    fn bytes_span_the_floor_to_full_scale() {
        assert_eq!(super::pack(&[-200.0, -90.0, -45.0, 0.0, 3.0]), [0, 0, 128, 255, 255]);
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
