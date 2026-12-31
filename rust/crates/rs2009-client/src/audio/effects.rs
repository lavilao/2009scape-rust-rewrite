//! Short local sound effects (#64). The worker decodes action sequences and
//! mixes their timed effects. Neither cache I/O nor synthesis runs on the UI
//! or audio callback. The output and gain are independent of the music player.
mod synth;
#[cfg(test)]
mod tests;
use super::{output_stream, PcmQueue, Shared};
use crate::game::{is_door, GameState, SessionEvent};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use rs2009_protocol::{cache::DiskCache, model::SeqDef};
use std::path::Path;
use std::sync::{
    atomic::{AtomicU32, AtomicUsize, Ordering},
    mpsc, Arc,
};
use std::time::Duration;
use synth::HZ;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cue {
    Action(u16),
    Door(bool),
    Level,
}

fn cue(game: &GameState, event: &SessionEvent, level_up: bool) -> Option<Cue> {
    match event {
        SessionEvent::Skill { .. } if level_up => Some(Cue::Level),
        SessionEvent::PlayerSequence(id) if *id != u16::MAX => Some(Cue::Action(*id)),
        SessionEvent::ObjectUpdate(view) if is_door(view.obj_id) => {
            let p = &game.player;
            if view.plane != p.plane || view.x.abs_diff(p.x).max(view.y.abs_diff(p.y)) > 8 {
                return None;
            }
            let previous = game.objects.iter().find(|o| {
                o.obj_id == view.obj_id && o.x == view.x && o.y == view.y && o.plane == view.plane
            })?;
            (previous.depleted != view.depleted).then_some(Cue::Door(view.depleted != 0))
        }
        _ => None,
    }
}

// Original procedural one-shots for actions without frame sounds and worlds
// without an installed cache. Each preset combines a swept resonance, a
// second partial and a short noise transient. No samples or music required.
fn fallback(cue: Cue) -> Vec<f32> {
    let (ms, start, end, ratio, noise, decay) = match cue {
        Cue::Door(true) => (520, 165., 455., 2.03, 0.17, 1.7),
        Cue::Door(false) => (380, 370., 98., 1.98, 0.26, 1.2),
        Cue::Level => (460, 1340., 1340., 2.72, 0.01, 5.),
        Cue::Action(879) => (165, 230., 78., 1.67, 0.75, 6.), // axe
        Cue::Action(625) => (310, 1580., 1380., 2.31, 0.52, 6.), // pickaxe
        Cue::Action(621 | 6605) => (360, 425., 115., 1.8, 0.95, 3.), // net
        Cue::Action(733 | 897) => (440, 152., 55., 1.6, 0.97, 2.), // fire, cooking
        Cue::Action(422 | 1665 | 1667 | 1062) => (180, 160., 52., 2.08, 0.58, 5.),
        Cue::Action(426 | 582 | 806 | 929 | 1074 | 2075 | 4230 | 7617) => {
            (230, 650., 104., 2.2, 0.53, 4.)
        }
        Cue::Action(710..=729 | 1978..=1979 | 9599 | 9623 | 9631) => {
            (390, 160., 830., 1.43, 0.48, 3.)
        }
        Cue::Action(5207 | 5208 | 5215 | 832 | 881 | 536) => (115, 465., 120., 1.9, 0.74, 6.),
        _ => return Vec::new(),
    };
    let frames = HZ * ms / 1000;
    let mut phase = 0.0f32;
    let mut seed = 31u32;
    let mut low = 0.;
    (0..frames)
        .map(|i| {
            let t = i as f32 / frames as f32;
            let wobble = if matches!(cue, Cue::Door(_)) {
                1. + 0.08 * (t * 84.).sin()
            } else {
                1.
            };
            phase += std::f32::consts::TAU * (start + t * (end - start)) * wobble / HZ as f32;
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            low += 0.37 * (seed as i32 as f32 / i32::MAX as f32 - low);
            let attack = (t * 110.).min(1.);
            let envelope = attack * (-t * decay).exp() * ((1. - t) * 18.).min(1.);
            let ring = 0.64 * phase.sin() + 0.36 * (phase * ratio).sin();
            envelope * ((1. - noise) * ring + noise * low * 2.)
        })
        .collect()
}

fn timeline(
    seq: &SeqDef,
    variation: usize,
    mut read: impl FnMut(u16, u8) -> Option<Vec<f32>>,
) -> Vec<f32> {
    let mut pcm = Vec::<f32>::new();
    let mut offsets = seq
        .frame_lengths
        .iter()
        .scan(0usize, |at, &ticks| {
            let start = *at;
            *at = at.saturating_add((ticks as usize).max(1) * HZ / 50);
            Some(start)
        })
        .enumerate();
    for sound in seq.sounds.iter().take(16) {
        let Some((_, start)) = offsets.find(|&(i, _)| i == usize::from(sound.frame)) else {
            continue;
        };
        if start >= HZ * 6 || sound.effects.is_empty() {
            continue;
        }
        let id = sound.effects[variation % sound.effects.len()];
        let Some(samples) = read(id, sound.loops) else {
            continue;
        };
        pcm.resize(pcm.len().max(start + samples.len()), 0.);
        for (dst, x) in pcm[start..].iter_mut().zip(samples) {
            *dst += x;
        }
    }
    pcm
}

fn render(cue: Cue, cache: Option<&DiskCache>, variation: usize) -> Vec<f32> {
    if let (Cue::Action(id), Some(cache)) = (cue, cache) {
        if let Ok(Some(seq)) = cache.seq_def(id) {
            let pcm = timeline(&seq, variation, |id, loops| {
                synth::decode(&cache.read_data(4, id).ok()?, loops)
            });
            if !pcm.is_empty() {
                return pcm;
            }
        }
    }
    fallback(cue)
}

struct Voice {
    samples: Vec<f32>,
    index: f64,
}
impl Voice {
    fn mix(&mut self, chunk: &mut [f32], step: f64) -> bool {
        for x in chunk {
            let i = self.index as usize;
            let Some(&a) = self.samples.get(i) else {
                return false;
            };
            let b = self.samples.get(i + 1).copied().unwrap_or(0.);
            *x += 0.45 * (a + (b - a) * self.index.fract() as f32);
            self.index += step;
        }
        self.index < self.samples.len() as f64
    }
}

fn run(rx: mpsc::Receiver<Cue>, shared: Arc<Shared>, cache: Option<DiskCache>, rate: u32) {
    let mut voices = Vec::<Voice>::new();
    let mut variation = 0usize;
    let step = HZ as f64 / f64::from(rate);
    let mut chunk = [0.; 256];
    loop {
        let timeout = if voices.is_empty() {
            Duration::from_secs(5)
        } else if shared.pcm.writable() < chunk.len() {
            Duration::from_millis(2)
        } else {
            Duration::ZERO
        };
        match rx.recv_timeout(timeout) {
            Ok(cue) => {
                let samples = render(cue, cache.as_ref(), variation);
                variation = variation.wrapping_add(1);
                if !samples.is_empty() {
                    if voices.len() == 8 {
                        voices.remove(0);
                    }
                    voices.push(Voice { samples, index: 0. });
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        if !voices.is_empty() && shared.pcm.writable() >= chunk.len() {
            chunk.fill(0.);
            voices.retain_mut(|v| v.mix(&mut chunk, step));
            shared.pcm.push(&chunk, &chunk);
        }
    }
}

fn set_volume(shared: &Shared, value: u8) {
    shared
        .gain
        .store(u32::from(value.min(100)), Ordering::Relaxed);
}

pub(crate) struct Effects {
    tx: mpsc::SyncSender<Cue>,
    shared: Arc<Shared>,
    _stream: cpal::Stream,
}
impl Effects {
    pub(crate) fn start(dir: Option<&Path>) -> Option<Self> {
        let device = cpal::default_host().default_output_device()?;
        let config = device.default_output_config().ok()?;
        let rate = config.sample_rate();
        if rate == 0 || config.channels() == 0 {
            return None;
        }
        let shared = Arc::new(Shared {
            pcm: PcmQueue::new(1024),
            gain: AtomicU32::new(70),
            stream_errors: AtomicUsize::new(0),
        });
        use cpal::SampleFormat::*;
        let stream = match config.sample_format() {
            F32 => output_stream::<f32>(&device, config.config(), &shared),
            F64 => output_stream::<f64>(&device, config.config(), &shared),
            I16 => output_stream::<i16>(&device, config.config(), &shared),
            U16 => output_stream::<u16>(&device, config.config(), &shared),
            I32 => output_stream::<i32>(&device, config.config(), &shared),
            U32 => output_stream::<u32>(&device, config.config(), &shared),
            _ => return None,
        }
        .ok()?;
        let cache = dir.and_then(DiskCache::open_optional);
        let (tx, rx) = mpsc::sync_channel(16);
        let worker = shared.clone();
        std::thread::Builder::new()
            .name("rs2009-effects".into())
            .spawn(move || run(rx, worker, cache, rate))
            .ok()?;
        stream.play().ok()?;
        Some(Self {
            tx,
            shared,
            _stream: stream,
        })
    }
    pub(crate) fn volume(&self, value: u8) {
        set_volume(&self.shared, value);
    }
    pub(crate) fn on_event(&self, game: &GameState, event: &SessionEvent, level_up: bool) {
        if let SessionEvent::Options(options) = event {
            self.volume(options.effects);
        } else if game.options.effects > 0 {
            if let Some(sound) = cue(game, event, level_up) {
                let _ = self.tx.try_send(sound);
            }
        }
    }
}
