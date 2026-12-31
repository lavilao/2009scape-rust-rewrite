//! One-shot sounds in the local cache's effects index. All envelopes run at
//! the source sample rate. The device rate is handled after voices are mixed.
use rs2009_protocol::buffer::PacketReader as Reader;
use std::f32::consts::TAU;

pub(super) const HZ: usize = 22_050;
const LIMIT: usize = HZ * 6;
fn samples(ms: u16) -> usize {
    usize::from(ms) * HZ / 1000
}
fn lerp([a, b]: [f32; 2], t: f32) -> f32 {
    a + (b - a) * t
}

#[derive(Default)]
struct Envelope {
    wave: u8,
    range: [f32; 2],
    points: Vec<(u16, f32)>,
    segment: usize,
    phase: f32,
}
impl Envelope {
    fn read(r: &mut Reader<'_>) -> Option<Self> {
        let wave = r.read_u8().ok()?;
        let range = [r.read_i32().ok()? as f32, r.read_i32().ok()? as f32];
        let mut env = Self {
            wave,
            range,
            ..Self::default()
        };
        env.points(r)?;
        Some(env)
    }
    fn points(&mut self, r: &mut Reader<'_>) -> Option<()> {
        let n = r.read_u8().ok()?;
        for _ in 0..n {
            self.points
                .push((r.read_u16().ok()?, f32::from(r.read_u16().ok()?) / 65536.));
        }
        Some(())
    }
    fn at(&mut self, i: usize, len: usize) -> f32 {
        let t = i as f32 / len as f32 * 65536.;
        while let Some(&(end, b)) = self.points.get(self.segment + 1) {
            let (start, a) = self.points[self.segment];
            if end > start && t < f32::from(end) {
                return lerp(
                    [a, b],
                    ((t - f32::from(start)) / f32::from(end - start)).max(0.),
                );
            }
            self.segment += 1;
        }
        self.points.last().map_or(0., |p| p.1)
    }
    fn frequency(&mut self, i: usize, len: usize) -> f32 {
        lerp(self.range, self.at(i, len))
    }
}

fn present(r: &mut Reader<'_>) -> Option<bool> {
    if r.clone().read_u8().ok()? != 0 {
        return Some(true);
    }
    r.read_u8().ok()?;
    Some(false)
}

fn pair(r: &mut Reader<'_>) -> Option<Option<(Envelope, Envelope)>> {
    Some(if present(r)? {
        Some((Envelope::read(r)?, Envelope::read(r)?))
    } else {
        None
    })
}

fn wave(shape: u8, phase: f32) -> f32 {
    match shape {
        1 => {
            if phase.rem_euclid(1.) < 0.5 {
                1.
            } else {
                -1.
            }
        }
        2 => (phase * TAU).sin(),
        3 => phase.rem_euclid(1.) * 2. - 1.,
        4 => {
            // RT4 noise uses the second bit from java.util.Random(0). Each
            // step lasts 2607 phase units within a 32768-unit cycle.
            static NOISE: std::sync::LazyLock<[i8; 32768]> = std::sync::LazyLock::new(|| {
                let mut seed = 0x5DEECE66Du64;
                std::array::from_fn(|_| {
                    seed = seed.wrapping_mul(0x5DEECE66D).wrapping_add(11) & ((1 << 48) - 1);
                    ((seed >> 16) & 2) as i8 - 1
                })
            });
            let step = (phase * 32768.) as i32 / 2607;
            f32::from(NOISE[(step & 32767) as usize])
        }
        _ => 0.,
    }
}

fn modulation(pair: &mut Option<(Envelope, Envelope)>, i: usize, len: usize) -> f32 {
    let Some((speed, depth)) = pair else {
        return 0.;
    };
    let value = wave(speed.wave, speed.phase) * depth.at(i, len);
    speed.phase += speed.frequency(i, len) / HZ as f32;
    value
}

// A filter is a cascade of conjugate zero and pole pairs. The optional
// envelope sweeps between two sets of frequency and attenuation values.
#[derive(Default, Copy, Clone)]
struct Section {
    pitch: [f32; 2],
    db: [f32; 2],
    delay: [f32; 2],
}
fn filter(r: &mut Reader<'_>, pcm: &mut [f32]) -> Option<()> {
    let mask = r.read_u8().ok()?;
    if mask == 0 {
        return Some(());
    }
    let counts = [mask >> 4, mask & 15];
    if counts.iter().any(|&n| n > 4) {
        return None;
    }
    let gain = [r.read_u16().ok()? as f32, r.read_u16().ok()? as f32];
    let sweep = r.read_u8().ok()?;
    let mut sections = [[Section::default(); 4]; 2];
    for pass in 0..2 {
        for (side, row) in sections.iter_mut().enumerate() {
            for (k, section) in row.iter_mut().take(counts[side] as usize).enumerate() {
                if pass == 0 || sweep & (1 << (side * 4 + k)) != 0 {
                    section.pitch[pass] = r.read_u16().ok()? as f32;
                    section.db[pass] = r.read_u16().ok()? as f32;
                } else {
                    section.pitch[1] = section.pitch[0];
                    section.db[1] = section.db[0];
                }
            }
        }
    }
    let mut envelope = Envelope::default();
    if sweep != 0 || gain[0] != gain[1] {
        envelope.points(r)?;
    }
    let len = pcm.len();
    for (block, chunk) in pcm.chunks_mut(128).enumerate() {
        let t = envelope.at(block * 128, len);
        // The global filter gain is in 20/6553.6 dB units.
        let volume = 0.1f32.powf(lerp(gain, t) / 6553.6);
        for x in chunk.iter_mut() {
            *x *= volume;
        }
        for (side, row) in sections.iter_mut().enumerate() {
            for section in row.iter_mut().take(counts[side] as usize) {
                let radius = 1. - 0.1f32.powf(lerp(section.db, t) / 13107.2);
                let hz = 32.7032 * (lerp(section.pitch, t) / 8192.).exp2();
                let a = -2. * radius * (TAU * hz / HZ as f32).cos();
                let b = radius * radius;
                for x in chunk.iter_mut() {
                    let diff = a * section.delay[0] + b * section.delay[1];
                    let input = *x;
                    *x += if side == 0 { diff } else { -diff };
                    section.delay = [if side == 0 { input } else { *x }, section.delay[0]];
                }
            }
        }
    }
    Some(())
}

struct Oscillator {
    gain: f32,
    detune: f32,
    delay: usize,
    phase: f32,
}
fn tone(r: &mut Reader<'_>, out: &mut Vec<f32>) -> Option<()> {
    let mut pitch = Envelope::read(r)?;
    let mut volume = Envelope::read(r)?;
    let mut vibrato = pair(r)?;
    let mut tremolo = pair(r)?;
    let mut gate = pair(r)?;
    let mut voices = Vec::new();
    for _ in 0..10 {
        let strength = r.read_smart().ok()?;
        if strength == 0 {
            break;
        }
        // Tone detuning uses a biased signed smart, unlike packet deltas.
        let wide = r.clone().read_u8().ok()? >= 128;
        let tenths = f32::from(r.read_smart().ok()?) - if wide { 16384. } else { 64. };
        voices.push(Oscillator {
            gain: f32::from(strength) / 100.,
            detune: (tenths / 120.).exp2(),
            delay: samples(r.read_smart().ok()?),
            phase: 0.,
        });
    }
    let echo = samples(r.read_smart().ok()?);
    let feedback = f32::from(r.read_smart().ok()?) / 100.;
    let len = samples(r.read_u16().ok()?);
    let start = samples(r.read_u16().ok()?);
    if start + len > LIMIT || feedback > 1. {
        return None;
    }
    let mut pcm = vec![0.; len];
    for i in 0..len {
        let freq = pitch.frequency(i, len)
            + 0.5 * modulation(&mut vibrato, i, len) * (pitch.range[1] - pitch.range[0]);
        let gain = volume.at(i, len) * (1. + modulation(&mut tremolo, i, len));
        for v in &mut voices {
            if let Some(x) = pcm.get_mut(i + v.delay) {
                *x += wave(pitch.wave, v.phase) * v.gain * gain;
                v.phase += (pitch.range[0] + (freq - pitch.range[0]) * v.detune) / HZ as f32;
            }
        }
    }
    if let Some((quiet, loud)) = &mut gate {
        let mut muted = true;
        let mut elapsed = 0.;
        for (i, x) in pcm.iter_mut().enumerate() {
            let t = if muted {
                quiet.at(i, len)
            } else {
                loud.at(i, len)
            };
            // Gate intervals use 8 fractional bits. Only the envelope value
            // is scaled by 256, while the minimum interval is already fixed-point.
            elapsed += 256.;
            if elapsed >= quiet.range[0] + ((quiet.range[1] - quiet.range[0]) * t * 256.).floor() {
                elapsed = 0.;
                muted = !muted;
            }
            if muted {
                *x = 0.;
            }
        }
    }
    if echo > 0 {
        for i in echo..len {
            pcm[i] += pcm[i - echo] * feedback;
        }
    }
    filter(r, &mut pcm)?;
    out.resize(out.len().max(start + len), 0.);
    for (dst, x) in out[start..].iter_mut().zip(pcm) {
        if !x.is_finite() {
            return None;
        }
        *dst = (*dst + x.clamp(-1., 1.)).clamp(-1., 1.);
    }
    Some(())
}

pub(super) fn decode(data: &[u8], loops: u8) -> Option<Vec<f32>> {
    let mut r = Reader::new(data);
    let mut pcm = Vec::new();
    for _ in 0..10 {
        if present(&mut r)? {
            tone(&mut r, &mut pcm)?;
        }
    }
    let begin = samples(r.read_u16().ok()?);
    let end = samples(r.read_u16().ok()?);
    if loops > 1 && begin < end && end <= pcm.len() {
        let tail = pcm.split_off(end);
        for _ in 1..loops {
            if pcm.len() + end - begin + tail.len() > LIMIT {
                break;
            }
            pcm.extend_from_within(begin..end);
        }
        pcm.extend(tail);
    }
    (!pcm.is_empty()).then_some(pcm)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_changes_at_reference_phase_boundaries() {
        // First 12 signs from the second output bit of java.util.Random(0).
        let signs = [-1, -1, 1, 1, 1, 1, 1, 1, 1, -1, 1, 1];
        for (i, sign) in signs.into_iter().enumerate() {
            for phase in [i * 2607, (i + 1) * 2607 - 1] {
                assert_eq!(wave(4, phase as f32 / 32768.), sign as f32);
            }
        }
    }

    #[test]
    fn filter_master_gain_matches_decibel_scale() {
        // Zero attenuation on the sole section leaves only the master gain.
        let mut stream = Reader::new(&[0x10, 0x10, 0, 0x10, 0, 0, 0, 0, 0, 0]);
        let mut input = [1.; 256];
        filter(&mut stream, &mut input).unwrap();
        let gain = 10f32.powf(-12.5 / 20.);
        assert!(input.iter().all(|sample| (*sample - gain).abs() < 1e-6));
    }
}
