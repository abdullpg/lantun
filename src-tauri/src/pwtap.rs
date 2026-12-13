//! Linux: the spectrum analyzer listens to the player's own PipeWire stream (`pw-record`) and does
//! the FFT here, instead of running a filter per band inside mpv. Finer in the bass, the same cost
//! for 31 bands or 120, and nothing is added to the audio path. Where PipeWire or its tools are
//! missing, `spectrum.rs` keeps to the filters.
//!
//! ponytail: an output that bypasses PipeWire (an exclusive `alsa/hw:` device) has no stream to
//! find and shows a flat line. Fall back on the chosen device if someone hits it.

use std::collections::VecDeque;
use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use realfft::num_complex::Complex;
use realfft::{RealFftPlanner, RealToComplex};
use serde_json::Value;

const RATE: u32 = 48_000;
/// 11.7 Hz a bin, 85 ms of signal. Twice as long is finer in the bass but visibly behind the beat.
pub const WINDOW: usize = 4096;

/// Band levels of the newest [`WINDOW`] samples, on the filters' scale: RMS dBFS.
pub struct Analyzer {
    fft: Arc<dyn RealToComplex<f32>>,
    window: Vec<f32>,
    input: Vec<f32>,
    output: Vec<Complex<f32>>,
    /// (low, centre, high) of each band, in bins.
    bands: Vec<(f32, f32, f32)>,
    norm: f32,
}

impl Analyzer {
    pub fn new(centres: &[f64]) -> Self {
        let fft = RealFftPlanner::<f32>::new().plan_fft_forward(WINDOW);
        let window: Vec<f32> = (0..WINDOW)
            .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / WINDOW as f32).cos())
            .collect();
        let norm = 2.0 / (WINDOW as f32 * window.iter().map(|w| w * w).sum::<f32>());
        let bin = |hz: f64| (hz * WINDOW as f64 / RATE as f64) as f32;
        let last = centres.len() - 1;
        let bands = (0..=last)
            .map(|i| {
                // Halfway (by ratio) to each neighbour; the ends mirror their only one.
                let down =
                    if i > 0 { centres[i] / centres[i - 1] } else { centres[1] / centres[0] };
                let up = if i < last { centres[i + 1] / centres[i] } else { down };
                let f = centres[i];
                (bin(f / down.sqrt()), bin(f), bin(f * up.sqrt()))
            })
            .collect();
        let (input, output) = (fft.make_input_vec(), fft.make_output_vec());
        Self { fft, window, input, output, bands, norm }
    }

    pub fn levels(&mut self, samples: &[f32]) -> Vec<f32> {
        for ((x, s), w) in self.input.iter_mut().zip(samples).zip(&self.window) {
            *x = s * w;
        }
        if self.fft.process(&mut self.input, &mut self.output).is_err() {
            return vec![player::VIZ_FLOOR_DB; self.bands.len()];
        }
        let power: Vec<f32> = self.output.iter().map(|c| c.norm_sqr() * self.norm).collect();
        let at = |k: usize| power.get(k).copied().unwrap_or(0.0);
        self.bands
            .iter()
            .map(|&(lo, centre, hi)| {
                let sum = if hi - lo < 1.0 {
                    // Narrower than a bin (the bass): read between the two around it.
                    let k = centre as usize;
                    let t = centre - k as f32;
                    (at(k) * (1.0 - t) + at(k + 1) * t) * (hi - lo)
                } else {
                    // Bin k spans k-0.5..k+0.5; take the share of it inside the band.
                    ((lo + 0.5) as usize..=(hi + 0.5) as usize)
                        .map(|k| {
                            at(k) * ((k as f32 + 0.5).min(hi) - (k as f32 - 0.5).max(lo)).max(0.0)
                        })
                        .sum()
                };
                (10.0 * sum.log10()).clamp(player::VIZ_FLOOR_DB, 0.0)
            })
            .collect()
    }
}

/// Whether this system can be listened to at all: a PipeWire daemon and its two tools.
pub fn available() -> bool {
    let ok = |tool: &str, arg: &str| {
        Command::new(tool)
            .arg(arg)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    };
    ok("pw-record", "--version") && ok("pw-dump", "--no-colors")
}

/// The serials of this process's playback streams that are sounding (two during a crossfade).
pub fn own_streams() -> Vec<u64> {
    let Ok(out) = Command::new("pw-dump").arg("--no-colors").output() else { return Vec::new() };
    let dump: Vec<Value> = serde_json::from_slice(&out.stdout).unwrap_or_default();
    streams_of(&dump, std::process::id() as u64)
}

fn streams_of(dump: &[Value], pid: u64) -> Vec<u64> {
    // A number or a string, depending on who set it.
    let num = |v: &Value| v.as_u64().or_else(|| v.as_str()?.parse().ok());
    let props = |o: &Value| o["info"]["props"].clone();
    let clients: Vec<u64> = dump
        .iter()
        .filter(|o| o["type"].as_str().is_some_and(|t| t.ends_with(":Client")))
        .filter(|o| num(&props(o)["application.process.id"]) == Some(pid))
        .filter_map(|o| o["id"].as_u64())
        .collect();
    dump.iter()
        .filter(|o| o["info"]["state"] == "running")
        .filter_map(|o| {
            let p = props(o);
            let mine = num(&p["application.process.id"]) == Some(pid)
                || num(&p["client.id"]).is_some_and(|c| clients.contains(&c));
            (p["media.class"] == "Stream/Output/Audio" && mine).then(|| num(&p["object.serial"]))?
        })
        .collect()
}

#[derive(Default)]
struct Heard {
    samples: VecDeque<f32>,
    at: Option<Instant>,
    ended: bool,
}

/// One `pw-record` on one stream, its newest [`WINDOW`] samples kept. Killed on drop.
pub struct Capture {
    pub serial: u64,
    child: Child,
    heard: Arc<Mutex<Heard>>,
}

impl Capture {
    pub fn start(serial: u64) -> std::io::Result<Self> {
        let mut child = Command::new("pw-record")
            .args(["--raw", "--format=f32", "--channels=1", "--latency=20ms"])
            .arg(format!("--rate={RATE}"))
            .arg(format!("--target={serial}"))
            .arg("-")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let mut pipe = child.stdout.take().expect("piped");
        let heard = Arc::new(Mutex::new(Heard::default()));
        let into = heard.clone();
        std::thread::Builder::new().name("spectrum-pw".into()).spawn(move || {
            let mut buf = [0u8; 8192];
            let mut held = 0;
            loop {
                let n = match pipe.read(&mut buf[held..]) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => held + n,
                };
                let whole = n - n % 4;
                let mut h = into.lock().unwrap();
                for s in buf[..whole].chunks_exact(4) {
                    h.samples.push_back(f32::from_le_bytes([s[0], s[1], s[2], s[3]]));
                }
                let extra = h.samples.len().saturating_sub(WINDOW);
                h.samples.drain(..extra);
                h.at = Some(Instant::now());
                drop(h);
                buf.copy_within(whole..n, 0);
                held = n - whole;
            }
            into.lock().unwrap().ended = true;
        })?;
        Ok(Self { serial, child, heard })
    }

    /// The newest window, or `None` when nothing has arrived for `stale`.
    pub fn window(&self, stale: Duration) -> Option<Vec<f32>> {
        let h = self.heard.lock().unwrap();
        let fresh = h.at.is_some_and(|at| at.elapsed() <= stale);
        (fresh && h.samples.len() == WINDOW).then(|| h.samples.iter().copied().collect())
    }

    /// The tool gave up without ever delivering: not worth starting again.
    pub fn broken(&self) -> bool {
        let h = self.heard.lock().unwrap();
        h.ended && h.at.is_none()
    }

    pub fn ended(&self) -> bool {
        self.heard.lock().unwrap().ended
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tone_lands_in_its_band_at_its_level() {
        for fine in [false, true] {
            let bands = player::viz_bands(fine);
            let mut a = Analyzer::new(&bands);
            for hz in [63.0, 1000.0, 8000.0] {
                let tone: Vec<f32> = (0..WINDOW)
                    .map(|i| (std::f64::consts::TAU * hz * i as f64 / RATE as f64).sin() as f32)
                    .collect();
                let db = a.levels(&tone);
                let top = (0..db.len()).max_by(|&a, &b| db[a].total_cmp(&db[b])).unwrap();
                let octaves = (bands[top] / hz).log2().abs();
                assert!(octaves < 0.17, "{hz} Hz peaked at {} Hz", bands[top]);
                // A full-scale sine is -3 dBFS RMS in all; a narrow band holds only its share.
                assert!(db[top] <= -2.0 && db[top] > -12.0, "{hz} Hz read {} dB", db[top]);
            }
        }
    }

    #[test]
    fn only_our_own_sounding_streams() {
        let dump: Vec<Value> = serde_json::from_str(
            r#"[{"id":9,"type":"PipeWire:Interface:Client","info":{"props":{"application.process.id":"7"}}},
                {"id":1,"info":{"state":"running","props":{"media.class":"Stream/Output/Audio","client.id":9,"object.serial":11}}},
                {"id":2,"info":{"state":"idle","props":{"media.class":"Stream/Output/Audio","client.id":9,"object.serial":12}}},
                {"id":3,"info":{"state":"running","props":{"media.class":"Stream/Output/Audio","application.process.id":8,"object.serial":13}}}]"#,
        )
        .unwrap();
        assert_eq!(streams_of(&dump, 7), [11]);
    }
}
