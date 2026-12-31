//! Decode local effects into the source's signed 8-bit, 22050 Hz mix. Preserve
//! fixed-point rounding through the mix, then convert to the device worker's f32.
use rs2009_protocol::buffer::PacketReader as Reader;
use std::sync::LazyLock;

pub(super) const HZ: usize = 22_050;
// The Java instrument synthesizer has a 220,500-sample work buffer.
const MAX_INSTRUMENT_SAMPLES: usize = HZ * 10;
fn samples(ms: u16) -> usize {
    usize::from(ms) * HZ / 1000
}
fn lerp([a, b]: [f32; 2], t: f32) -> f32 {
    a + (b - a) * t
}

#[derive(Default)]
struct Envelope {
    wave: u8,
    base: i32,
    span: i32,
    points: Vec<(u16, i32)>,
    segment: usize,
    end: usize,
    level: i32,
    slope: i32,
}
impl Envelope {
    fn read(r: &mut Reader<'_>) -> Option<Self> {
        let wave = r.read_u8().ok()?;
        let base = r.read_i32().ok()?;
        let span = r.read_i32().ok()?.wrapping_sub(base);
        let mut env = Self {
            wave,
            base,
            span,
            ..Self::default()
        };
        env.points(r)?;
        Some(env)
    }
    fn points(&mut self, r: &mut Reader<'_>) -> Option<()> {
        let n = r.read_u8().ok()?;
        if n == 0 {
            return None;
        }
        for _ in 0..n {
            self.points
                .push((r.read_u16().ok()?, i32::from(r.read_u16().ok()?) << 15));
        }
        Some(())
    }
    // Advance both sides of a gate even while one side is inaudible. Each
    // stage has an integer sample deadline and a truncated Q15 slope.
    fn next(&mut self, i: usize, len: usize) -> i32 {
        if i >= self.end {
            self.level = self.points[self.segment].1;
            self.segment = (self.segment + 1).min(self.points.len() - 1);
            let (time, target) = self.points[self.segment];
            self.end = ((u64::from(time) * len as u64) >> 16) as usize;
            self.slope = if self.end > i {
                (target - self.level) / (self.end - i) as i32
            } else {
                0
            };
        }
        let value = self.level >> 15;
        self.level = self.level.wrapping_add(self.slope);
        value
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

fn wave(shape: u8, phase: i32, gain: i32) -> i32 {
    let offset = phase & 32767;
    match shape {
        1 if offset < 16384 => gain,
        1 => -gain,
        2 => {
            static SINE: LazyLock<Vec<i32>> = LazyLock::new(|| {
                (0..32768)
                    .map(|i| ((f64::from(i) / 5215.1903).sin() * 16384.) as i32)
                    .collect()
            });
            SINE[offset as usize].wrapping_mul(gain) >> 14
        }
        3 => (offset.wrapping_mul(gain) >> 14) - gain,
        4 => {
            // The second bit from java.util.Random(0), held for 2607 phase units.
            static NOISE: LazyLock<[i8; 32768]> = LazyLock::new(|| {
                let mut seed = 0x5DEECE66Du64;
                std::array::from_fn(|_| {
                    seed = seed.wrapping_mul(0x5DEECE66D).wrapping_add(11) & ((1 << 48) - 1);
                    ((seed >> 16) & 2) as i8 - 1
                })
            });
            i32::from(NOISE[((phase / 2607) & 32767) as usize]) * gain
        }
        _ => 0,
    }
}

struct Phase {
    value: i32,
    base: i32,
    span: i32,
}
impl Phase {
    fn new(env: &Envelope, rate: f64, detune: i32) -> Self {
        // Detune is measured in tenths of a semitone. Apply it to the
        // variable span before truncation, leaving the base unchanged.
        let scale = 1.0057929410678534_f64.powf(f64::from(detune));
        Self {
            value: 0,
            base: (f64::from(env.base) * 32.768 / rate) as i32,
            span: (f64::from(env.span) * 32.768 * scale / rate) as i32,
        }
    }
    fn advance(&mut self, level: i32) -> i32 {
        let phase = self.value;
        self.value = phase
            .wrapping_add(self.base)
            .wrapping_add(level.wrapping_mul(self.span) >> 16);
        phase
    }
}

struct Modulator {
    speed: Envelope,
    depth: Envelope,
    phase: Phase,
}
impl Modulator {
    fn new((speed, depth): (Envelope, Envelope), rate: f64) -> Self {
        let phase = Phase::new(&speed, rate, 0);
        Self {
            speed,
            depth,
            phase,
        }
    }
    fn next(&mut self, i: usize, len: usize) -> i32 {
        let phase = self.phase.advance(self.speed.next(i, len));
        wave(self.speed.wave, phase, self.depth.next(i, len)) >> 1
    }
}

#[derive(Default, Copy, Clone)]
struct Section {
    pitch: [f32; 2],
    db: [f32; 2],
}

// Multiply second-order factors into a single polynomial. Applying the factors
// separately rounds at different points and gives different feedback samples.
fn coefficients(sections: &[Section], t: f32, gain: f32) -> [i32; 9] {
    let mut poly = [0f32; 9];
    poly[0] = 1.;
    for (i, section) in sections.iter().enumerate() {
        let db = lerp(section.db, t) * 0.0015258789;
        let radius = 1. - 10f64.powf(f64::from(-db / 20.)) as f32;
        let hz = 2f64.powf(f64::from(lerp(section.pitch, t) / 8192.)) as f32 * 32.703197;
        let angle = hz * std::f32::consts::PI / 11025.;
        let a = -2. * radius * f64::from(angle).cos() as f32;
        let b = radius * radius;
        for k in (2..=2 * i + 2).rev() {
            poly[k] += poly[k - 1] * a + poly[k - 2] * b;
        }
        poly[1] += a;
    }
    poly.map(|x| (x * gain * 65536.) as i32)
}

fn filter(r: &mut Reader<'_>, pcm: &mut [i32]) -> Option<()> {
    let mask = r.read_u8().ok()?;
    if mask == 0 {
        return Some(());
    }
    let counts = [usize::from(mask >> 4), usize::from(mask & 15)];
    if counts.iter().any(|&n| n > 4) {
        return None;
    }
    let gain = [r.read_u16().ok()? as f32, r.read_u16().ok()? as f32];
    let sweep = r.read_u8().ok()?;
    let mut sections = [[Section::default(); 4]; 2];
    for pass in 0..2 {
        for (side, row) in sections.iter_mut().enumerate() {
            for (k, section) in row.iter_mut().take(counts[side]).enumerate() {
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
    let [ahead, behind] = counts.map(|n| 2 * n);
    let len = pcm.len();
    if len < ahead + behind {
        return Some(());
    }
    let product = |sample: i32, weight: i32| ((i64::from(sample) * i64::from(weight)) >> 16) as i32;
    let mut feed = [0; 9];
    let mut feedback = [0; 9];
    for i in 0..len {
        let level = if envelope.points.is_empty() {
            0
        } else {
            envelope.next(i, len + 1)
        };
        // Use the last full block's coefficients when flushing the filter tail.
        if i % 128 == 0 && i + ahead < len {
            let t = level as f32 / 65536.;
            let db = lerp(gain, t) * 0.0030517578;
            let volume = 0.1f64.powf(f64::from(db / 20.)) as f32;
            feed = coefficients(&sections[0][..counts[0]], t, volume);
            feedback = coefficients(&sections[1][..counts[1]], t, 1.);
        }
        // Input is read ahead by the numerator order. Future samples past the
        // end are zero. The feedback taps only use already processed samples.
        let mut y = 0i32;
        for (x, weight) in pcm[i..].iter().zip(feed[..=ahead].iter().rev()) {
            y = y.wrapping_add(product(*x, *weight));
        }
        for (x, weight) in pcm[..i].iter().rev().zip(&feedback[1..=behind]) {
            y = y.wrapping_sub(product(*x, *weight));
        }
        pcm[i] = y;
    }
    Some(())
}

struct Oscillator {
    gain: i32,
    detune: i32,
    delay: usize,
}
fn tone(r: &mut Reader<'_>, out: &mut Vec<i8>, first_tick: &mut u16) -> Option<()> {
    let mut pitch = Envelope::read(r)?;
    let mut volume = Envelope::read(r)?;
    let vibrato = pair(r)?;
    let tremolo = pair(r)?;
    let mut gate = pair(r)?;
    let mut voices = Vec::new();
    loop {
        let strength = r.read_smart().ok()?;
        if strength == 0 {
            break;
        }
        if voices.len() >= 5 {
            return None;
        }
        let wide = r.clone().read_u8().ok()? >= 128;
        let detune = i32::from(r.read_smart().ok()?) - if wide { 16384 } else { 64 };
        voices.push(Oscillator {
            gain: (i32::from(strength) << 14) / 100,
            detune,
            delay: usize::from(r.read_smart().ok()?),
        });
    }
    let echo_ms = r.read_smart().ok()?;
    let feedback = i32::from(r.read_smart().ok()?);
    let duration = r.read_u16().ok()?;
    let offset = r.read_u16().ok()?;
    *first_tick = (*first_tick).min(offset / 20);
    let len = samples(duration);
    if len > MAX_INSTRUMENT_SAMPLES {
        return None;
    }
    // Java adds these as ints. The sum can exceed the u16 field range.
    let end = (usize::from(offset) + usize::from(duration)) * HZ / 1000;
    out.resize(out.len().max(end), 0);
    if duration < 10 {
        // Consume the filter definition even when this instrument is silent.
        return filter(r, &mut []);
    }
    // The integer sample count is divided back by the duration. Rounding at
    // this point also affects the delays and oscillator phase increments.
    let rate = len as f64 / f64::from(duration);
    let mut vibrato = vibrato.map(|env| Modulator::new(env, rate));
    let mut tremolo = tremolo.map(|env| Modulator::new(env, rate));
    let mut oscillators: Vec<_> = voices
        .into_iter()
        .map(|voice| {
            let phase = Phase::new(&pitch, rate, voice.detune);
            let delay = (voice.delay as f64 * rate) as usize;
            (voice.gain, delay, phase)
        })
        .collect();
    let mut pcm = vec![0i32; len];
    for i in 0..len {
        let mut freq = pitch.next(i, len);
        let mut level = volume.next(i, len);
        if let Some(m) = &mut vibrato {
            freq += m.next(i, len);
        }
        if let Some(m) = &mut tremolo {
            level = level.wrapping_mul(32768 + m.next(i, len)) >> 15;
        }
        for (gain, delay, phase) in &mut oscillators {
            if let Some(x) = pcm.get_mut(i + *delay) {
                *x += wave(
                    pitch.wave,
                    phase.advance(freq),
                    level.wrapping_mul(*gain) >> 15,
                );
            }
        }
    }
    if let Some((quiet, loud)) = &mut gate {
        let mut muted = true;
        let mut elapsed = 0;
        for (i, x) in pcm.iter_mut().enumerate() {
            let closed = quiet.next(i, len);
            let open = loud.next(i, len);
            let level = if muted { closed } else { open };
            let interval = quiet.base.wrapping_add(quiet.span.wrapping_mul(level) >> 8);
            elapsed += 256;
            if elapsed >= interval {
                elapsed = 0;
                muted = !muted;
            }
            if muted {
                *x = 0;
            }
        }
    }
    let echo = (f64::from(echo_ms) * rate) as usize;
    if echo > 0 && feedback > 0 {
        for i in echo..len {
            pcm[i] = pcm[i].wrapping_add(pcm[i - echo].wrapping_mul(feedback) / 100);
        }
    }
    filter(r, &mut pcm)?;
    for (dst, x) in out[samples(offset)..].iter_mut().zip(pcm) {
        let sample = (x.clamp(-32768, 32767) >> 8) as i8;
        *dst = dst.saturating_add(sample);
    }
    Some(())
}

pub(super) fn decode(data: &[u8], loops: u8) -> Option<Vec<f32>> {
    decode_with_start(data, loops).map(|(mut pcm, start)| {
        let mut original = vec![0.; usize::from(start) * (HZ / 50)];
        original.append(&mut pcm);
        original
    })
}

// SynthSound.getStart uses instrument offsets and a valid loop start, rounded
// down to 20 ms ticks. Do not infer this from sample amplitude (gates/envelopes
// may intentionally begin silently). Its removed prefix becomes request delay.
pub(super) fn decode_with_start(data: &[u8], loops: u8) -> Option<(Vec<f32>, u16)> {
    let mut r = Reader::new(data);
    let mut pcm = Vec::new();
    let mut first_tick = u16::MAX;
    for _ in 0..10 {
        if present(&mut r)? {
            tone(&mut r, &mut pcm, &mut first_tick)?;
        }
    }
    let begin_ms = r.read_u16().ok()?;
    let end_ms = r.read_u16().ok()?;
    if begin_ms < end_ms {
        first_tick = first_tick.min(begin_ms / 20);
    }
    let first_tick = if first_tick == u16::MAX {
        0
    } else {
        first_tick
    };
    let begin = samples(begin_ms);
    let end = samples(end_ms);
    if loops > 1 && begin < end && end <= pcm.len() {
        let tail = pcm.split_off(end);
        for _ in 1..loops {
            pcm.extend_from_within(begin..end);
        }
        pcm.extend(tail);
    }
    if pcm.is_empty() {
        return None;
    }
    let prefix = usize::from(first_tick) * (HZ / 50);
    Some((
        pcm.into_iter()
            .skip(prefix)
            .map(|x| f32::from(x) / 128.)
            .collect(),
        first_tick,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_changes_at_reference_phase_boundaries() {
        let signs = [-1, -1, 1, 1, 1, 1, 1, 1, 1, -1, 1, 1];
        for (i, sign) in signs.into_iter().enumerate() {
            for phase in [i * 2607, (i + 1) * 2607 - 1] {
                assert_eq!(wave(4, phase as i32, 1), sign);
            }
        }
    }

    #[test]
    fn filter_master_gain_matches_decibel_scale() {
        let mut stream = Reader::new(&[0x10, 0x10, 0, 0x10, 0, 0, 0, 0, 0, 0]);
        let mut input = [65536; 256];
        filter(&mut stream, &mut input).unwrap();
        let gain = (10f32.powf(-12.5 / 20.) * 65536.) as i32;
        assert_eq!(input[..254], [gain; 254]);
        assert_eq!(input[254..], [0; 2]);
    }

    #[test]
    fn envelope_rounds_stage_deadlines_and_slope() {
        let mut env = Envelope::default();
        env.points(&mut Reader::new(&[2, 0, 0, 0, 0, 255, 255, 0, 9]))
            .unwrap();
        assert_eq!(
            (0..6).map(|i| env.next(i, 6)).collect::<Vec<_>>(),
            [0, 1, 3, 5, 7, 9]
        );
        assert!(Envelope::default().points(&mut Reader::new(&[0])).is_none());
    }

    #[test]
    #[ignore = "run python3 tests/synth-diff.py with a local RT4 source tree"]
    fn java_samples() {
        use std::{env, fs, path::PathBuf};
        let dir = PathBuf::from(env::var_os("RS2009_SYNTH_FIXTURES").unwrap());
        let mut total = 0;
        for item in fs::read_dir(&dir).unwrap() {
            let path = item.unwrap().path();
            if !path.extension().is_some_and(|ext| ext == "sfx") {
                continue;
            }
            let expected = fs::read(path.with_extension("sfx.pcm")).unwrap();
            let actual = decode(&fs::read(&path).unwrap(), 1).unwrap();
            assert_eq!(expected.len(), actual.len(), "{path:?}");
            for (i, (x, y)) in expected.iter().zip(&actual).enumerate() {
                assert_eq!(f32::from(*x as i8) / 128., *y, "{path:?} at sample {i}");
            }
            total += actual.len();
        }
        assert!(total > 0);
        fs::write(dir.join("matched"), total.to_string()).unwrap();
    }
}
