//! Short local sound effects (#64). The worker decodes action sequences and
//! mixes their timed effects. Neither cache I/O nor synthesis runs on the UI
//! or audio callback. The output and gain are independent of the music player.
mod runtime;
mod synth;
#[cfg(test)]
pub(crate) mod tests;
mod weapons;
use super::{output_stream, PcmQueue, Shared};
use crate::game::{is_door, GameState, SessionEvent};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use rs2009_protocol::{cache::DiskCache, model::SeqDef};
use runtime::{Actor, Command, Position, Runtime};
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
    Effect { id: u16, repeats: u8 },
    Weapon { sequence: u16, sound: u16 },
    Door { object: u16, open: bool },
    TreeFall,
    Level,
}

fn cue(game: &GameState, event: &SessionEvent, level_up: bool) -> Option<Cue> {
    match event {
        SessionEvent::Skill { .. } if level_up => Some(Cue::Level),
        SessionEvent::PlayerSequence(id) | SessionEvent::PlayerSequenceDelayed(id, _)
            if *id != u16::MAX =>
        {
            // The native server emits 422 for most melee attacks, independent of weapon.
            // Equipment packets carry pack offsets, so identify weapons by item ID.
            if matches!(*id, 422 | 426 | 582 | 806 | 929 | 1665 | 2075 | 4230 | 7617) {
                if let Some(sound) = game
                    .equipment
                    .iter()
                    .find_map(|item| weapons::attack(item.item_id))
                {
                    return Some(Cue::Weapon {
                        sequence: *id,
                        sound,
                    });
                }
            }
            Some(Cue::Action(*id))
        }
        SessionEvent::ObjectUpdate(view)
            if is_door(view.obj_id) || matches!(view.obj_id, 1276 | 1278 | 3033..=3036) =>
        {
            let p = &game.player;
            if view.plane != p.plane || view.x.abs_diff(p.x).max(view.y.abs_diff(p.y)) > 8 {
                return None;
            }
            let previous = game.objects.iter().find(|o| {
                o.obj_id == view.obj_id && o.x == view.x && o.y == view.y && o.plane == view.plane
            })?;
            let open = view.depleted != 0;
            if (previous.depleted != 0) == open {
                return None;
            }
            if is_door(view.obj_id) {
                Some(Cue::Door {
                    object: view.obj_id,
                    open,
                })
            } else {
                open.then_some(Cue::TreeFall)
            }
        }
        _ => None,
    }
}

// An explicit spell action supplies both effects as one event. The shared
// cast animation is deliberately excluded from cue selection for this event.
fn event_cues(game: &GameState, event: &SessionEvent, level_up: bool) -> Vec<(Cue, u16)> {
    if let SessionEvent::SpellSequence(action) = event {
        return vec![
            (
                Cue::Effect {
                    id: action.cast_sound,
                    repeats: action.repeats,
                },
                action.cast_delay,
            ),
            (
                Cue::Effect {
                    id: action.impact_sound,
                    repeats: action.repeats,
                },
                action.impact_delay,
            ),
        ];
    }
    let delay = match event {
        SessionEvent::PlayerSequenceDelayed(_, delay) => u16::from(*delay),
        _ => 0,
    };
    cue(game, event, level_up)
        .map(|cue| (cue, delay))
        .into_iter()
        .collect()
}

// on_event precedes game.handle_event, so movement compares with the last
// authoritative tile. Nearby snapshots carry remote actor identity/plane.
fn event_commands(game: &GameState, event: &SessionEvent, level_up: bool) -> Vec<Command> {
    let listener = Position::new(game.player.x, game.player.y, game.player.plane);
    let action = |actor, id, delay, cue| Command::Action {
        actor,
        id,
        delay,
        cue,
    };
    let mut commands = vec![
        Command::Listener(listener),
        Command::Enabled(game.options.effects > 0),
    ];
    match event {
        SessionEvent::Options(options) => commands.push(Command::Enabled(options.effects > 0)),
        SessionEvent::PlayerSequence(id) | SessionEvent::PlayerSequenceDelayed(id, _) => {
            let delay = match event {
                SessionEvent::PlayerSequenceDelayed(_, delay) => *delay,
                _ => 0,
            };
            commands.push(action(Actor::Local, *id, delay, cue(game, event, level_up)));
        }
        SessionEvent::PositionalEffect(effect) => commands.push(Command::Positional(*effect)),
        SessionEvent::NpcSequence(packet) => commands.push(Command::NpcAction(*packet)),
        SessionEvent::NpcList(views) => commands.push(Command::NpcList(views.clone())),
        SessionEvent::NpcUpdate(view) => commands.push(Command::NpcUpdate(*view)),
        SessionEvent::NpcRemove(index) => commands.push(Command::NpcRemove(*index)),
        SessionEvent::SpellAnimation(sequence) => {
            commands.push(action(Actor::Local, *sequence, 0, None));
        }
        SessionEvent::SpellSequence(spell) => {
            // Explicit effects are independent even if animation loses priority.
            commands.push(action(Actor::Local, spell.sequence, 0, None));
            commands.extend(
                event_cues(game, event, level_up)
                    .into_iter()
                    .map(|(cue, delay)| Command::Independent(cue, delay)),
            );
        }
        SessionEvent::RemoteSequence(name, id) => commands.push(action(
            Actor::Remote(name.clone()),
            *id,
            0,
            Some(Cue::Action(*id)),
        )),
        SessionEvent::RemoteSequenceDelayed(name, id, delay) => commands.push(action(
            Actor::Remote(name.clone()),
            *id,
            *delay,
            Some(Cue::Action(*id)),
        )),
        SessionEvent::PlayerPos { x, y, plane } | SessionEvent::Region { x, y, plane } => {
            let position = Position::new(*x, *y, *plane);
            commands.push(Command::Listener(position));
            if position != listener {
                commands.push(Command::Movement(Actor::Local));
            }
        }
        SessionEvent::Nearby(players) => commands.push(Command::Nearby(
            players
                .iter()
                .map(|p| (p.name.clone(), Position::new(p.x, p.y, p.plane)))
                .collect(),
        )),
        SessionEvent::Disconnected(_) | SessionEvent::LoginOk { .. } => {
            commands.push(Command::Reset)
        }
        _ => commands.extend(
            event_cues(game, event, level_up)
                .into_iter()
                .map(|(cue, delay)| Command::Independent(cue, delay)),
        ),
    }
    commands
}

// Original procedural one-shots for actions without frame sounds and worlds
// without an installed cache. Each preset combines a swept resonance, a
// second partial and a short noise transient. No samples or music required.
fn fallback(cue: Cue) -> Vec<f32> {
    let (ms, start, end, ratio, noise, decay) = match cue {
        Cue::Door { open: true, .. } => (520, 165., 455., 2.03, 0.17, 1.7),
        Cue::Door { open: false, .. } => (380, 370., 98., 1.98, 0.26, 1.2),
        Cue::Weapon { sequence, .. } => return fallback(Cue::Action(sequence)),
        Cue::TreeFall => (680, 190., 42., 1.57, 0.84, 3.),
        Cue::Effect { .. } => return Vec::new(),
        Cue::Level => (460, 1340., 1340., 2.72, 0.01, 5.),
        Cue::Action(879) => (165, 230., 78., 1.67, 0.75, 6.), // axe
        Cue::Action(625) => (310, 1580., 1380., 2.31, 0.52, 6.), // pickaxe
        Cue::Action(621 | 6605) => (360, 425., 115., 1.8, 0.95, 3.), // net
        Cue::Action(733 | 883 | 897) => (440, 152., 55., 1.6, 0.97, 2.), // fire, cooking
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
            let wobble = if matches!(cue, Cue::Door { .. }) {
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

#[cfg(test)]
fn timeline(
    seq: &SeqDef,
    variation: usize,
    read: impl FnMut(u16, u8) -> Option<Vec<f32>>,
) -> Vec<f32> {
    timeline_delayed(seq, variation, 0, read)
}

#[cfg(test)]
fn timeline_delayed(
    seq: &SeqDef,
    variation: usize,
    delay: u16,
    mut read: impl FnMut(u16, u8) -> Option<Vec<f32>>,
) -> Vec<f32> {
    let mut pcm = Vec::<f32>::new();
    let mut offsets = seq
        .frame_lengths
        .iter()
        .enumerate()
        .scan(0usize, |at, (frame, &ticks)| {
            let start = *at;
            // NpcList.method879 increments before comparing strictly greater.
            // The initial frame starts at cycle zero and later frames at one.
            let ticks = usize::try_from(ticks).unwrap_or(usize::MAX);
            let ticks = if frame == 0 {
                ticks.saturating_add(1)
            } else {
                ticks.max(1)
            };
            *at = at.saturating_add(ticks.saturating_mul(HZ / 50));
            Some(start)
        })
        .enumerate();
    for (ordinal, sound) in seq.sounds.iter().enumerate() {
        let Some((_, start)) = offsets.find(|&(i, _)| i == usize::from(sound.frame)) else {
            continue;
        };
        // Player.animate triggers frame zero as soon as the request is
        // accepted. Its delay postpones advancement to subsequent frames.
        let start = start
            + if sound.frame == 0 {
                0
            } else {
                usize::from(delay) * HZ / 50
            };
        if sound.effects.is_empty() || (sound.loops == 0 && sound.radius == 0) {
            continue;
        }
        let id = sound.effects[variation.wrapping_add(ordinal) % sound.effects.len()];
        let Some(samples) = read(id, sound.loops) else {
            continue;
        };
        let Some(end) = start.checked_add(samples.len()) else {
            continue;
        };
        if end > pcm.len() {
            if pcm.try_reserve(end - pcm.len()).is_err() {
                continue;
            }
            pcm.resize(end, 0.);
        }
        for (dst, x) in pcm[start..].iter_mut().zip(samples) {
            *dst += x;
        }
    }
    pcm
}

// DoorHelper and door_configs.json distinguish wooden doors, fences and metal.
// Other direct effects cover server actions without an embedded sound timeline.
fn direct_effect(cue: Cue, variation: usize) -> Option<u16> {
    Some(match cue {
        Cue::Door { object, open } => {
            let (close, open_id) = match object {
                3015 | 3016 | 36912..=36916 => (66, 67),
                3020..=3023 => (70, 71),
                _ => (60, 62),
            };
            if open {
                open_id
            } else {
                close
            }
        }
        Cue::Effect { id, .. } => id,
        Cue::TreeFall => 2734,
        Cue::Weapon { sound, .. } => sound,
        Cue::Action(422) => 2566,
        Cue::Action(1665) => 2714,
        Cue::Action(1667) => 2715,
        Cue::Action(1062) => 2537,
        Cue::Action(1074) => 2545,
        // Partial caches may have index 4 but no animation metadata.
        Cue::Action(879) => 3037 + (variation % 6) as u16,
        Cue::Action(625) => 3220 + (variation % 6) as u16,
        Cue::Action(621) => [4995, 4992, 4990, 4991, 4994, 4993][variation % 6],
        Cue::Action(733) => 2597,
        Cue::Action(883 | 897) => 2577,
        _ => return None,
    })
}

fn render(cue: Cue, cache: Option<&DiskCache>, variation: usize) -> Vec<f32> {
    let Some(cache) = cache else {
        return fallback(cue);
    };
    let read = |id, loops| synth::decode(&cache.read_data(4, id).ok()?, loops);
    render_original(cue, variation, None, read)
}

fn render_original(
    cue: Cue,
    variation: usize,
    _sequence: Option<&SeqDef>,
    mut read: impl FnMut(u16, u8) -> Option<Vec<f32>>,
) -> Vec<f32> {
    // Native generic attack animations do not identify the equipped weapon.
    // Their cached timeline can contain an unarmed attack, so a weapon cue
    // must retain the equipment-specific effect selected from item configs.
    #[cfg(test)]
    if let Cue::Action(_) = cue {
        if let Some(seq) = _sequence {
            let pcm = timeline(seq, variation, &mut read);
            if !pcm.is_empty() {
                return pcm;
            }
        }
    }
    // Gathering frame sounds repeat their loop region twice in the original
    // sequence definition, including when only the effect index is installed.
    let loops = match cue {
        Cue::Effect { repeats, .. } => repeats,
        Cue::Action(879 | 625 | 621 | 733) => 2,
        _ => 1,
    };
    direct_effect(cue, variation)
        .and_then(|id| read(id, loops))
        .unwrap_or_else(|| fallback(cue))
}

struct Voice {
    samples: Vec<f32>,
    index: f64,
}

impl Voice {
    fn new(samples: Vec<f32>, delay: u16) -> Self {
        // Animation masks express their delay in 20 ms client ticks.
        Self {
            samples,
            index: -(f64::from(delay) * HZ as f64 / 50.),
        }
    }

    fn mix(&mut self, chunk: &mut [f32], step: f64) -> bool {
        for x in chunk {
            if self.index < 0. {
                self.index += step;
                continue;
            }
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

fn run(rx: mpsc::Receiver<Vec<Command>>, shared: Arc<Shared>, cache: Option<DiskCache>, rate: u32) {
    let mut runtime = Runtime::default();
    let mut variation = 0usize;
    let step = HZ as f64 / f64::from(rate);
    let mut chunk = [0.; 256];
    loop {
        let timeout = if !runtime.has_work() {
            Duration::from_secs(5)
        } else if shared.pcm.writable() < chunk.len() {
            Duration::from_millis(2)
        } else {
            Duration::ZERO
        };
        match rx.recv_timeout(timeout) {
            Ok(commands) => {
                // Keep each network event atomic: a position update and its
                // movement interruption must precede the next frame trigger.
                for command in commands.into_iter().chain(rx.try_iter().flatten()) {
                    runtime.command(command, cache.as_ref(), &mut variation);
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        if runtime.has_work() && shared.pcm.writable() >= chunk.len() {
            chunk.fill(0.);
            runtime.mix(&mut chunk, step);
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
    tx: mpsc::Sender<Vec<Command>>,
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
        let (tx, rx) = mpsc::channel();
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
    pub(crate) fn reset(&self) {
        let _ = self.tx.send(vec![Command::Reset]);
    }
    pub(crate) fn on_event(&self, game: &GameState, event: &SessionEvent, level_up: bool) {
        if let SessionEvent::Options(options) = event {
            self.volume(options.effects);
        }
        // Controls must not be dropped behind a burst of sound requests.
        let _ = self.tx.send(event_commands(game, event, level_up));
    }
}
