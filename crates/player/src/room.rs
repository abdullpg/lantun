//! The room reverb's impulse response, computed from its settings (`rack.rs`, `afir` in mpv).
//! Discrete early reflections, then a noise tail whose highs die first and lows may ring longer.
//! Original work, no samples. The controls follow what room reverbs commonly offer.

use crate::rack::Room;

pub(crate) const RATE: u32 = 48_000;
/// 8 s of decay plus pre-delay and reflections; a longer response costs convolution for nothing
/// anyone hears.
const MAX_SECONDS: f64 = 10.0;
/// The speed of sound, for turning a room's size into reflection times.
const SOUND: f64 = 343.0;

/// xorshift: the same settings always give the same room.
struct Noise(u64);

impl Noise {
    /// -1..1
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 52) as f64 - 1.0
    }

    /// 0..1
    fn unit(&mut self) -> f64 {
        (self.next() + 1.0) / 2.0
    }
}

/// One-pole lowpass in place.
fn lowpass(samples: &mut [f64], hz: f64) {
    let a = 1.0 - (-std::f64::consts::TAU * hz / f64::from(RATE)).exp();
    let mut held = 0.0;
    for s in samples {
        held += a * (*s - held);
        *s = held;
    }
}

fn unit_energy(channels: &mut [Vec<f64>; 2]) {
    let energy: f64 = channels.iter().flatten().map(|x| x * x).sum::<f64>() / 2.0;
    if energy > 0.0 {
        let k = energy.sqrt().recip();
        channels.iter_mut().flatten().for_each(|x| *x *= k);
    }
}

/// The wet signal's left and right responses, early and late already at their levels.
pub(crate) fn impulse(room: &Room) -> [Vec<f64>; 2] {
    let rate = f64::from(RATE);
    let pre = room.predelay / 1000.0;
    // How long sound takes to cross the room.
    let cross = room.size / SOUND;
    let seconds = (pre + cross * 4.0 + room.decay * 1.2).min(MAX_SECONDS);
    let n = (seconds * rate) as usize;
    let mut early = [vec![0.0; n], vec![0.0; n]];
    let mut late = [vec![0.0; n], vec![0.0; n]];

    for ch in 0..2 {
        let mut noise = Noise(0x9e37_79b9_7f4a_7c15 ^ (ch as u64 + 1) << 32);
        // The first bounces off the walls. Diffusion smears each into a short burst.
        let smear = (room.diffuse * 0.004 * rate) as usize;
        let taps: Vec<(usize, f64)> = (0..14)
            .map(|i| {
                let t = cross * (0.35 + 0.22 * f64::from(i) + 0.2 * noise.unit());
                let sign = if noise.next() < 0.0 { -1.0 } else { 1.0 };
                (((pre + t) * rate) as usize, sign / (1.0 + t / cross))
            })
            .collect();
        for &(at, amp) in &taps {
            for k in 0..=smear {
                let Some(out) = early[ch].get_mut(at + k) else { break };
                let fade = 1.0 - k as f64 / (smear + 1) as f64;
                *out += if k == 0 { amp } else { amp * noise.next() * fade * room.diffuse };
            }
        }

        // The tail: noise, sparse when little diffused, dying by 60 dB per `decay`.
        let start = ((pre + cross) * rate) as usize;
        let density = 0.04 + 0.96 * room.diffuse * room.diffuse;
        let raw: Vec<f64> = (0..n)
            .map(|i| {
                if i < start || noise.unit() > density {
                    0.0
                } else {
                    noise.next() / density.sqrt()
                }
            })
            .collect();
        let mut body = raw.clone();
        lowpass(&mut body, room.late_damp);
        let mut lows = raw.clone();
        lowpass(&mut lows, room.boost_freq);
        for i in start..n {
            let t = (i - start) as f64 / rate;
            let env = |rt: f64| (-std::f64::consts::LN_10 * 3.0 * t / rt).exp();
            // What the damping took out of the body are the highs: they decay much sooner.
            let highs = raw[i] - body[i];
            late[ch][i] = body[i] * env(room.decay)
                + highs * env(room.decay * 0.35)
                + lows[i] * room.low_boost * 2.0 * env(room.decay);
        }
        // Early send: the reflections feed the tail, which makes it swell the way a room's does.
        if room.send > 0.0 {
            let tail = late[ch].clone();
            let norm = taps.iter().map(|t| t.1 * t.1).sum::<f64>().sqrt();
            for &(at, amp) in &taps {
                let gain = room.send * amp / norm;
                for (out, s) in late[ch].iter_mut().skip(at).zip(&tail) {
                    *out += gain * s;
                }
            }
        }
        lowpass(&mut early[ch], room.early_damp);
    }

    unit_energy(&mut early);
    unit_energy(&mut late);
    let mut wet = [0, 1].map(|ch| {
        early[ch]
            .iter()
            .zip(&late[ch])
            .map(|(e, l)| e * room.early + l * room.late)
            .collect::<Vec<f64>>()
    });
    for channel in &mut wet {
        lowpass(channel, room.high_cut);
        if room.low_cut > 0.0 {
            // Highpass: what the lowpass lets through, taken away.
            let mut rumble = channel.clone();
            lowpass(&mut rumble, room.low_cut);
            channel.iter_mut().zip(rumble).for_each(|(s, r)| *s -= r);
        }
    }
    let [left, right] = &mut wet;
    for (l, r) in left.iter_mut().zip(right) {
        let mid = (*l + *r) / 2.0;
        let side = (*l - *r) / 2.0 * room.width;
        (*l, *r) = (mid + side, mid - side);
    }
    wet
}

/// 16-bit stereo WAV with the layout spelled out (FL/FR), which `amovie` needs.
pub(crate) fn wav(channels: &[Vec<f64>; 2]) -> Vec<u8> {
    let frames = channels[0].len();
    let data = (frames * 4) as u32;
    let mut out = Vec::with_capacity(68 + frames * 4);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(4 + 48 + 8 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&0xfffeu16.to_le_bytes()); // WAVE_FORMAT_EXTENSIBLE
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 4).to_le_bytes());
    for v in [4u16, 16, 22, 16] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&3u32.to_le_bytes()); // front left | front right
    out.extend_from_slice(&[1, 0, 0, 0, 0, 0, 0x10, 0, 0x80, 0, 0, 0xaa, 0, 0x38, 0x9b, 0x71]);
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    for i in 0..frames {
        for ch in channels {
            out.extend_from_slice(&((ch[i].clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn energy(s: &[f64]) -> f64 {
        s.iter().map(|x| x * x).sum()
    }

    #[test]
    fn settings_shape_the_room() {
        let short = impulse(&Room { decay: 0.4, ..Default::default() });
        let long = impulse(&Room { decay: 3.0, ..Default::default() });
        assert!(long[0].len() > short[0].len() * 2);
        // Nothing before the pre-delay.
        let late = impulse(&Room { predelay: 80.0, ..Default::default() });
        assert_eq!(energy(&late[0][..(0.079 * f64::from(RATE)) as usize]), 0.0);
        // Both levels down is silence; the same settings give the same room.
        let none = impulse(&Room { early: 0.0, late: 0.0, ..Default::default() });
        assert_eq!(energy(&none[0]), 0.0);
        assert_eq!(impulse(&Room::default())[1], impulse(&Room::default())[1]);
        // No width: both sides alike.
        let mono = impulse(&Room { width: 0.0, ..Default::default() });
        assert_eq!(mono[0], mono[1]);
        assert_eq!(wav(&short).len(), 68 + short[0].len() * 4);
    }
}
