//! Actor timelines own future frame triggers. PCM voices own sounds that have
//! already fired, so replacing an animation never truncates a playing effect.
use super::{fallback, render, synth, Cue, Voice, HZ};
use crate::action_sequence::{ActionSequence, NpcActors, NpcLife, NPC_DEATH_MAX_MS};
use rs2009_protocol::{cache::DiskCache, model::SeqDef};
use std::{collections::BTreeMap, sync::Arc};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Actor {
    Local,
    Remote(String),
    Npc(NpcLife),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Position {
    x: u16,
    y: u16,
    plane: u8,
}
impl Position {
    pub(super) fn new(x: u16, y: u16, plane: u8) -> Self {
        Self { x, y, plane }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Command {
    Action {
        actor: Actor,
        id: u16,
        delay: u8,
        cue: Option<Cue>,
    },
    Movement(Actor),
    NpcAction(rs2009_protocol::packets::NpcSequence),
    NpcList(Vec<rs2009_protocol::packets::NpcView>),
    NpcUpdate(rs2009_protocol::packets::NpcView),
    NpcRemove(u16),
    Nearby(Vec<(String, Position)>),
    Listener(Position),
    Independent(Cue, u16),
    Positional(rs2009_protocol::packets::PositionalEffect),
    Enabled(bool),
    Reset,
}

// SoundPlayer.playSeqSound: radius zero is self-only. Positional sounds use
// Manhattan fine-coordinate distance with one tile removed, then linear gain.
// Native snapshots provide tile centers and plane, not interpolated fine coords.
fn spatial_gain(actor: &Actor, source: Position, listener: Position, radius: u8) -> f32 {
    if source.plane != listener.plane {
        return 0.;
    }
    if radius == 0 {
        return if *actor == Actor::Local { 1. } else { 0. };
    }
    let distance = (u32::from(source.x.abs_diff(listener.x))
        + u32::from(source.y.abs_diff(listener.y)))
    .saturating_sub(1);
    let radius = u32::from(radius);
    radius.saturating_sub(distance) as f32 / radius as f32
}

struct Clip {
    samples: Vec<f32>,
    radius: u8,
    start: u16,
}

#[derive(Default)]
struct Plan {
    frames: Vec<(usize, Clip)>,
    direct: Option<Clip>,
}
impl Plan {
    #[cfg(test)]
    fn prepare(
        cue: Option<Cue>,
        sequence: &SeqDef,
        local: bool,
        variation: usize,
        mut read: impl FnMut(u16, u8) -> Option<Vec<f32>>,
    ) -> Self {
        Self::prepare_timed(cue, sequence, local, variation, |id, loops| {
            read(id, loops).map(|pcm| (pcm, 0))
        })
    }

    fn prepare_timed(
        cue: Option<Cue>,
        sequence: &SeqDef,
        local: bool,
        variation: usize,
        mut read: impl FnMut(u16, u8) -> Option<(Vec<f32>, u16)>,
    ) -> Self {
        let mut plan = Self::default();
        if matches!(cue, Some(Cue::Action(_))) {
            for (ordinal, sound) in sequence.sounds.iter().enumerate() {
                if usize::from(sound.frame) >= sequence.frame_ids.len()
                    || sound.effects.is_empty()
                    || (sound.radius == 0 && (sound.loops == 0 || !local))
                {
                    continue;
                }
                let id = sound.effects[variation.wrapping_add(ordinal) % sound.effects.len()];
                if let Some((samples, start)) =
                    read(id, sound.loops).filter(|(pcm, _)| !pcm.is_empty())
                {
                    plan.frames.push((
                        usize::from(sound.frame),
                        Clip {
                            samples,
                            radius: sound.radius,
                            start,
                        },
                    ));
                }
            }
        }
        // Remote actors need actual frame/radius metadata. Never guess a nearby
        // weapon or turn a radius-zero sound into an audible positional effect.
        if plan.frames.is_empty() && local {
            if let Some(cue) = cue {
                let loops = match cue {
                    Cue::Effect { repeats, .. } => repeats,
                    Cue::Action(879 | 625 | 621 | 733) => 2,
                    _ => 1,
                };
                let (samples, start) = super::direct_effect(cue, variation)
                    .and_then(|id| read(id, loops))
                    .unwrap_or_else(|| (fallback(cue), 0));
                if !samples.is_empty() {
                    plan.direct = Some(Clip {
                        samples,
                        radius: 0,
                        start,
                    });
                }
            }
        }
        plan
    }
}

struct Playing {
    action: ActionSequence,
    sequence: Arc<SeqDef>,
    plan: Plan,
    until_frame: u64,
    direct_delay: u8,
    until_tick: f64,
    death: Option<(Position, u16)>,
}

struct Pending {
    samples: Vec<f32>,
    until_start: f64,
    // Source tile is captured when the frame triggers, like SoundPlayer.positions.
    // The listener is read only after intrinsic and explicit delays expire.
    source: Option<(Actor, Position, u8)>,
}

pub(super) struct Runtime {
    actions: BTreeMap<Actor, Playing>,
    nearby: BTreeMap<String, Position>,
    npcs: NpcActors,
    listener: Position,
    voices: Vec<Voice>,
    pending: Vec<Pending>,
    enabled: bool,
}
impl Default for Runtime {
    fn default() -> Self {
        Self {
            actions: BTreeMap::new(),
            nearby: BTreeMap::new(),
            npcs: NpcActors::default(),
            listener: Position::default(),
            voices: Vec::new(),
            pending: Vec::new(),
            enabled: true,
        }
    }
}
impl Runtime {
    pub(super) fn has_work(&self) -> bool {
        !self.actions.is_empty() || !self.voices.is_empty() || !self.pending.is_empty()
    }

    pub(super) fn command(
        &mut self,
        command: Command,
        cache: Option<&DiskCache>,
        variation: &mut usize,
    ) {
        match command {
            Command::Action {
                actor,
                id,
                delay,
                cue,
            } => {
                if id == u16::MAX {
                    self.actions.remove(&actor);
                    return;
                }
                if matches!(&actor, Actor::Remote(name) if !self.nearby.contains_key(name)) {
                    return;
                }
                let sequence = cache
                    .and_then(|cache| cache.seq_def(id).ok().flatten())
                    .unwrap_or_else(|| SeqDef {
                        // Missing metadata retains the former immediate fallback.
                        // A pending fallback can still be cleared or interrupted.
                        frame_ids: vec![0],
                        frame_lengths: vec![0],
                        replay_mode: 1,
                        new_movement_mode: 1,
                        ..Default::default()
                    });
                self.request_lazy(actor.clone(), id, delay, Arc::new(sequence), |sequence| {
                    let plan = Plan::prepare_timed(
                        cue,
                        sequence,
                        actor == Actor::Local,
                        *variation,
                        |id, loops| synth::decode_with_start(&cache?.read_data(4, id).ok()?, loops),
                    );
                    *variation = variation.wrapping_add(1);
                    plan
                });
            }
            Command::NpcAction(packet) => {
                let old = self.npcs.life(packet.index);
                let Some(life) = self.npcs.request(packet) else {
                    return;
                };
                if old != Some(life) {
                    self.actions.retain(|actor, _| !matches!(actor, Actor::Npc(previous) if previous.index == life.index));
                }
                if let Some(mut view) = self.npcs.views.get(&life.index).copied() {
                    view.x = packet.x;
                    view.y = packet.y;
                    view.plane = packet.plane;
                    self.npc_observe(view);
                }
                let actor = Actor::Npc(life);
                if packet.sequence == u16::MAX {
                    self.npcs.death(life, false);
                    self.actions.remove(&actor);
                    return;
                }
                // NPCs never get a human or procedural fallback when cache
                // metadata is missing. Selection still uses the shared rules.
                let sequence = cache
                    .and_then(|cache| cache.seq_def(packet.sequence).ok().flatten())
                    .unwrap_or_default();
                let accepted = self.request_lazy(
                    actor.clone(),
                    packet.sequence,
                    packet.delay,
                    Arc::new(sequence),
                    |sequence| {
                        let plan = Plan::prepare_timed(
                            Some(Cue::Action(packet.sequence)),
                            sequence,
                            false,
                            *variation,
                            |id, loops| {
                                synth::decode_with_start(&cache?.read_data(4, id).ok()?, loops)
                            },
                        );
                        *variation = variation.wrapping_add(1);
                        plan
                    },
                );
                if accepted {
                    self.npcs.death(life, packet.death);
                    if let Some(current) = self.actions.get_mut(&actor) {
                        if packet.death {
                            current.death.get_or_insert((
                                Position::new(packet.x, packet.y, packet.plane),
                                (NPC_DEATH_MAX_MS / 20.) as u16,
                            ));
                        } else {
                            current.death = None;
                        }
                    }
                }
            }
            Command::NpcList(views) => {
                let departed: Vec<_> = self
                    .npcs
                    .views
                    .keys()
                    .copied()
                    .filter(|index| !views.iter().any(|view| view.index == *index))
                    .collect();
                for index in departed {
                    self.npc_remove(index);
                }
                for view in views {
                    self.npc_observe(view);
                }
            }
            Command::NpcUpdate(view) => self.npc_observe(view),
            Command::NpcRemove(index) => self.npc_remove(index),
            Command::Movement(actor) => self.movement(&actor),
            Command::Listener(position) => self.listener = position,
            Command::Nearby(players) => {
                let next: BTreeMap<_, _> = players.into_iter().collect();
                let moved: Vec<_> = next
                    .iter()
                    .filter_map(|(name, position)| {
                        self.nearby
                            .get(name)
                            .filter(|old| *old != position)
                            .map(|_| Actor::Remote(name.clone()))
                    })
                    .collect();
                for actor in moved {
                    self.movement(&actor);
                }
                self.actions.retain(|actor, _| match actor {
                    Actor::Local => true,
                    Actor::Remote(name) => next.contains_key(name),
                    Actor::Npc(_) => true,
                });
                self.nearby = next;
            }
            Command::Independent(cue, delay) if self.enabled => {
                let timed = super::direct_effect(cue, *variation).and_then(|id| {
                    let loops = match cue {
                        Cue::Effect { repeats, .. } => repeats,
                        _ => 1,
                    };
                    synth::decode_with_start(&cache?.read_data(4, id).ok()?, loops)
                });
                let (samples, start) = timed.unwrap_or_else(|| (render(cue, cache, *variation), 0));
                *variation = variation.wrapping_add(1);
                self.enqueue(Pending {
                    samples,
                    until_start: (f64::from(delay) + f64::from(start)) * (HZ / 50) as f64,
                    source: None,
                });
            }
            Command::Positional(effect) if self.enabled => {
                // Explicit world effects have no actor lifetime. Capture the source
                // once, then resolve listener distance only when the sound starts.
                if let Some((samples, start)) = cache
                    .and_then(|cache| cache.read_data(4, effect.sound).ok())
                    .and_then(|data| synth::decode_with_start(&data, effect.repeats))
                {
                    self.positional(effect, samples, start);
                }
            }
            Command::Positional(_) => {}
            Command::Independent(_, _) => {}
            Command::Enabled(enabled) => self.enabled = enabled,
            Command::Reset => {
                self.actions.clear();
                self.nearby.clear();
                self.npcs = NpcActors::default();
                self.voices.clear();
                self.pending.clear();
            }
        }
    }

    #[cfg(test)]
    fn request(&mut self, actor: Actor, id: u16, delay: u8, sequence: Arc<SeqDef>, plan: Plan) {
        self.request_lazy(actor, id, delay, sequence, |_| plan);
    }

    fn request_lazy(
        &mut self,
        actor: Actor,
        id: u16,
        delay: u8,
        sequence: Arc<SeqDef>,
        prepare: impl FnOnce(&SeqDef) -> Plan,
    ) -> bool {
        if id == u16::MAX {
            self.actions.remove(&actor);
            return true;
        }
        let current = self
            .actions
            .entry(actor.clone())
            .or_insert_with(|| Playing {
                action: ActionSequence::default(),
                sequence: sequence.clone(),
                plan: Plan::default(),
                until_frame: 0,
                direct_delay: 0,
                until_tick: (HZ / 50) as f64,
                death: None,
            });
        let restart = current.action.id() != Some(id) || sequence.replay_mode == 1;
        if !current.action.request(id, delay, sequence.clone()) {
            return false;
        }
        if !restart {
            return true;
        }
        current.plan = prepare(&sequence);
        current.sequence = sequence;
        current.direct_delay = delay;
        current.until_tick = (HZ / 50) as f64;
        current.until_frame = u64::from(delay)
            + u64::from(current.sequence.frame_lengths.first().copied().unwrap_or(0))
            + 1;
        let source = match &actor {
            Actor::Local => self.listener,
            Actor::Remote(name) => self.nearby.get(name).copied().unwrap_or_default(),
            Actor::Npc(life) => self
                .npcs
                .views
                .get(&life.index)
                .map(|view| Position::new(view.x, view.y, view.plane))
                .unwrap_or_default(),
        };
        let samples = Self::frame_samples(current, &actor, source, 0, delay == 0);
        if self.enabled {
            for pcm in samples {
                self.enqueue(pcm);
            }
        }
        true
    }

    fn npc_remove(&mut self, index: u16) {
        self.npcs.remove(index);
        self.actions.retain(|actor, current| {
            !matches!(actor, Actor::Npc(life) if life.index == index) || current.death.is_some()
        });
    }

    fn npc_observe(&mut self, view: rs2009_protocol::packets::NpcView) {
        let old = self.npcs.views.get(&view.index).copied();
        if !old.is_some_and(|old| old.npc_id == view.npc_id) {
            self.actions
                .retain(|actor, _| !matches!(actor, Actor::Npc(life) if life.index == view.index));
        } else if old.is_some_and(|old| (old.x, old.y, old.plane) != (view.x, view.y, view.plane)) {
            if let Some(life) = self.npcs.life(view.index) {
                let actor = Actor::Npc(life);
                if self
                    .actions
                    .get(&actor)
                    .is_some_and(|current| current.death.is_none())
                {
                    self.movement(&actor);
                }
            }
        }
        self.npcs.observe(view);
    }

    fn movement(&mut self, actor: &Actor) {
        if let Some(current) = self.actions.get_mut(actor) {
            current.action.movement_received();
            if current.action.id().is_none() {
                self.actions.remove(actor);
            }
        }
    }

    fn frame_samples(
        current: &mut Playing,
        actor: &Actor,
        source: Position,
        frame: usize,
        direct: bool,
    ) -> Vec<Pending> {
        let mut samples = Vec::new();
        for (_, clip) in current.plan.frames.iter().filter(|(at, _)| *at == frame) {
            samples.push(Pending {
                samples: clip.samples.clone(),
                until_start: f64::from(clip.start) * (HZ / 50) as f64,
                source: (clip.radius != 0).then(|| (actor.clone(), source, clip.radius)),
            });
        }
        if direct {
            if let Some(clip) = current.plan.direct.take() {
                samples.push(Pending {
                    samples: clip.samples,
                    until_start: f64::from(clip.start) * (HZ / 50) as f64,
                    source: None,
                });
            }
        }
        samples
    }

    fn tick(&mut self) {
        let mut samples = Vec::new();
        self.actions.retain(|actor, current| {
            if current.until_tick > 1e-8 {
                return true;
            }
            current.until_tick += (HZ / 50) as f64;
            let source = match actor {
                Actor::Local => self.listener,
                Actor::Remote(name) => self.nearby.get(name).copied().unwrap_or_default(),
                Actor::Npc(life) => self
                    .npcs
                    .views
                    .get(&life.index)
                    .map(|view| Position::new(view.x, view.y, view.plane))
                    .unwrap_or_default(),
            };
            let source = if let Some((position, remaining)) = &mut current.death {
                *remaining = remaining.saturating_sub(1);
                if *remaining == 0 {
                    return false;
                }
                *position
            } else {
                source
            };
            if current.direct_delay > 0 {
                current.direct_delay -= 1;
                if current.direct_delay == 0 {
                    if let Some(clip) = current.plan.direct.take() {
                        samples.push(Pending {
                            samples: clip.samples,
                            until_start: f64::from(clip.start) * (HZ / 50) as f64,
                            source: None,
                        });
                    }
                }
            }
            current.action.advance(20.);
            current.until_frame = current.until_frame.saturating_sub(1);
            if current.action.id().is_none() {
                return false;
            }
            if current.until_frame == 0 {
                if let Some((frame, _)) = current.action.visible_frame() {
                    samples.extend(Self::frame_samples(current, actor, source, frame, false));
                    current.until_frame = u64::from(
                        current
                            .sequence
                            .frame_lengths
                            .get(frame)
                            .copied()
                            .unwrap_or(0)
                            .max(1),
                    );
                }
            }
            true
        });
        if self.enabled {
            for pcm in samples {
                self.enqueue(pcm);
            }
        }
    }

    #[cfg(test)]
    fn start(&mut self, samples: Vec<f32>, delay: u16) {
        self.enqueue(Pending {
            samples,
            until_start: f64::from(delay) * (HZ / 50) as f64,
            source: None,
        });
    }

    fn positional(
        &mut self,
        effect: rs2009_protocol::packets::PositionalEffect,
        samples: Vec<f32>,
        intrinsic_start: u16,
    ) {
        self.enqueue(Pending {
            samples,
            until_start: (f64::from(effect.delay) + f64::from(intrinsic_start)) * (HZ / 50) as f64,
            source: Some((
                Actor::Local,
                Position::new(effect.x, effect.y, effect.plane),
                effect.radius,
            )),
        });
    }

    fn enqueue(&mut self, request: Pending) {
        // The original 50 slots are pending requests, not playing streams.
        if !request.samples.is_empty() && self.pending.len() < 50 {
            self.pending.push(request);
        }
    }

    fn start_ready(&mut self) {
        let mut ready = Vec::new();
        self.pending.retain_mut(|request| {
            if request.until_start > 1e-8 {
                return true;
            }
            if !self.enabled {
                return false;
            }
            let gain = request
                .source
                .as_ref()
                .map_or(1., |(actor, source, radius)| {
                    spatial_gain(actor, *source, self.listener, *radius)
                });
            if gain > 0. {
                ready.push(Voice::new(
                    std::mem::take(&mut request.samples)
                        .into_iter()
                        .map(|x| x * gain)
                        .collect(),
                    0,
                ));
            }
            false
        });
        self.voices.extend(ready);
    }

    pub(super) fn mix(&mut self, chunk: &mut [f32], step: f64) {
        // Split at client ticks rather than baking silence/future effects into
        // one Voice. Commands between chunks can cancel every unentered frame.
        let mut offset = 0;
        while offset < chunk.len() {
            while self
                .actions
                .values()
                .any(|current| current.until_tick <= 1e-8)
            {
                self.tick();
            }
            self.start_ready();
            let until_tick = self
                .actions
                .values()
                .map(|current| current.until_tick)
                .chain(self.pending.iter().map(|request| request.until_start))
                .fold(f64::INFINITY, f64::min);
            let count = if until_tick.is_finite() {
                ((until_tick / step).ceil() as usize)
                    .max(1)
                    .min(chunk.len() - offset)
            } else {
                chunk.len() - offset
            };
            self.voices
                .retain_mut(|voice| voice.mix(&mut chunk[offset..offset + count], step));
            for current in self.actions.values_mut() {
                current.until_tick -= count as f64 * step;
            }
            for request in &mut self.pending {
                request.until_start -= count as f64 * step;
            }
            offset += count;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rs2009_protocol::model::FrameSound;

    fn definition(priority: u8, mode: u8, movement: u8) -> Arc<SeqDef> {
        Arc::new(SeqDef {
            frame_ids: vec![1, 2, 3],
            frame_lengths: vec![2, 2, 2],
            sounds: (0..3)
                .map(|frame| FrameSound {
                    frame,
                    effects: vec![10 + frame],
                    loops: 1,
                    radius: 0,
                })
                .collect(),
            priority,
            replay_mode: mode,
            new_movement_mode: movement,
            replay_offset: Some(2),
            max_loops: 2,
            ..Default::default()
        })
    }
    fn plan(seq: &SeqDef) -> Plan {
        Plan::prepare(Some(Cue::Action(10)), seq, true, 0, |id, _| {
            Some(vec![(id - 9) as f32])
        })
    }
    fn request(runtime: &mut Runtime, id: u16, delay: u8, seq: Arc<SeqDef>) {
        let sounds = plan(&seq);
        runtime.request(Actor::Local, id, delay, seq, sounds);
    }
    fn pull(runtime: &mut Runtime, samples: usize) -> Vec<f32> {
        let mut pcm = vec![0.; samples];
        runtime.mix(&mut pcm, 1.);
        pcm
    }
    fn nonzero(pcm: &[f32]) -> Vec<(usize, i32)> {
        pcm.iter()
            .enumerate()
            .filter(|(_, x)| x.abs() > 0.0001)
            .map(|(i, x)| (i, (x / 0.45).round() as i32))
            .collect()
    }
    fn command(runtime: &mut Runtime, command: Command) {
        runtime.command(command, None, &mut 0);
    }

    #[test]
    fn future_frames_follow_first_cycle_delay_and_tail_rewind() {
        for length in [0, 1, 2] {
            for delay in [0, 2, 255] {
                let mut seq = (*definition(5, 1, 1)).clone();
                seq.frame_lengths[0] = length;
                let mut runtime = Runtime::default();
                request(&mut runtime, 10, delay, Arc::new(seq));
                let first = (length as usize + 1 + delay as usize) * (HZ / 50);
                let pcm = pull(&mut runtime, first + 6 * HZ / 50 + 1);
                assert_eq!(
                    nonzero(&pcm),
                    [
                        (0, 1),
                        (first, 2),
                        (first + 2 * HZ / 50, 3),
                        (first + 4 * HZ / 50, 2),
                        (first + 6 * HZ / 50, 3)
                    ]
                );
            }
        }
    }

    #[test]
    fn lower_priority_during_delay_leaves_old_future_frames_and_equal_priority_replaces() {
        let mut runtime = Runtime::default();
        request(&mut runtime, 10, 4, definition(7, 1, 1));
        pull(&mut runtime, 1);
        request(&mut runtime, 11, 0, definition(6, 1, 1));
        assert_eq!(runtime.actions[&Actor::Local].action.id(), Some(10));
        assert!(runtime.voices.is_empty());
        assert_eq!(
            nonzero(&pull(&mut runtime, 7 * HZ / 50)),
            [(7 * HZ / 50 - 1, 2)]
        );
        request(&mut runtime, 12, 3, definition(7, 1, 1));
        assert_eq!(runtime.actions[&Actor::Local].action.id(), Some(12));
        pull(&mut runtime, 1);
        assert!(nonzero(&pull(&mut runtime, 5 * HZ / 50)).is_empty());
    }

    #[test]
    fn cancellation_removes_future_frames_during_delay_and_preserves_started_voice() {
        let seq = definition(5, 1, 1);
        let mut runtime = Runtime::default();
        let mut sounds = plan(&seq);
        sounds.frames[0].1.samples = vec![1.; 2 * HZ];
        runtime.request(Actor::Local, 10, 20, seq.clone(), sounds);
        assert_eq!(pull(&mut runtime, 200), vec![0.45; 200]);
        runtime.request(Actor::Local, u16::MAX, 255, seq, Plan::default());
        assert!(runtime.actions.is_empty());
        assert_eq!(pull(&mut runtime, HZ), vec![0.45; HZ]);
    }

    #[test]
    fn same_id_modes_zero_one_two_match_animation_requests() {
        for mode in [0, 1, 2] {
            let mut runtime = Runtime::default();
            let seq = definition(5, mode, 1);
            request(&mut runtime, 10, 0, seq.clone());
            // Frame 1 of the second iteration is entered at tick 7.
            pull(&mut runtime, 8 * HZ / 50);
            request(&mut runtime, 10, 3, seq);
            let pcm = pull(&mut runtime, 16 * HZ / 50);
            let events = nonzero(&pcm);
            match mode {
                0 => assert_eq!(events, [(HZ / 50, 3)]),
                1 => assert_eq!(
                    events,
                    [
                        (0, 1),
                        (6 * HZ / 50, 2),
                        (8 * HZ / 50, 3),
                        (10 * HZ / 50, 2),
                        (12 * HZ / 50, 3)
                    ]
                ),
                2 => assert_eq!(events, [(HZ / 50, 3), (3 * HZ / 50, 2), (5 * HZ / 50, 3)]),
                _ => unreachable!(),
            }
        }
    }

    #[test]
    fn new_movement_only_cancels_mode_one_and_does_not_cancel_later_action() {
        for mode in [0, 1, 2] {
            for delay in [0, 10] {
                let mut runtime = Runtime::default();
                request(&mut runtime, 10, delay, definition(5, 1, mode));
                pull(&mut runtime, 1);
                command(&mut runtime, Command::Movement(Actor::Local));
                assert_eq!(runtime.actions.contains_key(&Actor::Local), mode != 1);
                let sounds = nonzero(&pull(&mut runtime, (usize::from(delay) + 10) * HZ / 50));
                assert_eq!(sounds.is_empty(), mode == 1);
                request(&mut runtime, 11, 2, definition(5, 1, mode));
                assert_eq!(runtime.actions[&Actor::Local].action.id(), Some(11));
            }
        }
    }

    #[test]
    fn actor_timelines_are_independent_and_departure_cancels_only_future_remote_frames() {
        let mut runtime = Runtime::default();
        let actor = Actor::Remote("bob".into());
        command(
            &mut runtime,
            Command::Nearby(vec![("bob".into(), Position::new(0, 0, 0))]),
        );
        let local = definition(5, 1, 1);
        let mut remote = (*local).clone();
        for sound in &mut remote.sounds {
            sound.radius = 8;
        }
        let remote_plan = Plan::prepare(Some(Cue::Action(11)), &remote, false, 0, |_, _| {
            Some(vec![4.])
        });
        request(&mut runtime, 10, 0, local);
        runtime.request(actor.clone(), 11, 0, Arc::new(remote), remote_plan);
        assert_eq!(nonzero(&pull(&mut runtime, 1)), [(0, 5)]);
        command(&mut runtime, Command::Movement(Actor::Local));
        assert!(!runtime.actions.contains_key(&Actor::Local));
        assert!(runtime.actions.contains_key(&actor));
        assert_eq!(
            nonzero(&pull(&mut runtime, 3 * HZ / 50)),
            [(3 * HZ / 50 - 1, 4)]
        );
        command(&mut runtime, Command::Nearby(Vec::new()));
        assert!(!runtime.actions.contains_key(&actor));
        assert!(nonzero(&pull(&mut runtime, HZ)).is_empty());
    }

    #[test]
    fn remote_sound_uses_radius_manhattan_attenuation_and_plane_at_frame_entry() {
        let actor = Actor::Remote("bob".into());
        let origin = Position::new(100, 100, 0);
        for (position, radius, gain) in [
            (origin, 0, 0.),
            (origin, 2, 1.),
            (Position::new(101, 100, 0), 2, 1.),
            (Position::new(101, 101, 0), 2, 0.5),
            (Position::new(102, 101, 0), 2, 0.),
            (Position::new(100, 100, 1), 2, 0.),
        ] {
            assert_eq!(spatial_gain(&actor, position, origin, radius), gain);
        }
        assert_eq!(spatial_gain(&Actor::Local, origin, origin, 0), 1.);
        let mut runtime = Runtime::default();
        command(&mut runtime, Command::Listener(origin));
        command(&mut runtime, Command::Nearby(vec![("bob".into(), origin)]));
        let mut seq = (*definition(5, 1, 0)).clone();
        for sound in &mut seq.sounds {
            sound.radius = 2;
        }
        let plan = Plan::prepare(Some(Cue::Action(10)), &seq, false, 0, |_, _| Some(vec![1.]));
        runtime.request(actor.clone(), 10, 0, Arc::new(seq), plan);
        assert_eq!(pull(&mut runtime, 1), [0.45]);
        command(
            &mut runtime,
            Command::Nearby(vec![("bob".into(), Position::new(101, 101, 0))]),
        );
        let pcm = pull(&mut runtime, 3 * HZ / 50);
        assert_eq!(*pcm.last().unwrap(), 0.225);
        command(&mut runtime, Command::Listener(Position::new(100, 100, 1)));
        assert!(nonzero(&pull(&mut runtime, HZ)).is_empty());
    }

    #[test]
    fn explicit_independent_delays_survive_replacement_clear_and_movement() {
        let mut runtime = Runtime::default();
        request(&mut runtime, 10, 0, definition(5, 1, 1));
        runtime.start(vec![4.], 8);
        pull(&mut runtime, 1);
        request(&mut runtime, 11, 0, definition(6, 1, 1));
        command(&mut runtime, Command::Movement(Actor::Local));
        command(
            &mut runtime,
            Command::Action {
                actor: Actor::Local,
                id: u16::MAX,
                delay: 0,
                cue: None,
            },
        );
        assert_eq!(
            nonzero(&pull(&mut runtime, 8 * HZ / 50 + 1)),
            [(0, 1), (8 * HZ / 50 - 1, 4)]
        );
    }

    #[test]
    fn fallback_waits_for_delay_and_is_cancellable_while_pending() {
        for cancel in [false, true] {
            let mut runtime = Runtime::default();
            let seq = definition(5, 1, 1);
            runtime.request(
                Actor::Local,
                10,
                4,
                seq,
                Plan {
                    frames: Vec::new(),
                    direct: Some(Clip {
                        samples: vec![1.],
                        radius: 0,
                        start: 0,
                    }),
                },
            );
            assert!(nonzero(&pull(&mut runtime, HZ / 50)).is_empty());
            if cancel {
                command(&mut runtime, Command::Movement(Actor::Local));
            }
            let events = nonzero(&pull(&mut runtime, 4 * HZ / 50));
            assert_eq!(
                events,
                if cancel {
                    vec![]
                } else {
                    vec![(3 * HZ / 50, 1)]
                }
            );
        }
    }

    #[test]
    fn one_frame_rewinds_emit_even_when_frame_index_does_not_change() {
        let seq = Arc::new(SeqDef {
            frame_ids: vec![1],
            frame_lengths: vec![2],
            sounds: vec![FrameSound {
                frame: 0,
                effects: vec![10],
                loops: 1,
                radius: 0,
            }],
            replay_offset: Some(1),
            max_loops: 3,
            ..Default::default()
        });
        let mut runtime = Runtime::default();
        request(&mut runtime, 10, 0, seq);
        assert_eq!(
            nonzero(&pull(&mut runtime, 8 * HZ / 50)),
            [(0, 1), (3 * HZ / 50, 1), (5 * HZ / 50, 1)]
        );
    }

    #[test]
    fn remote_movement_interrupts_pending_mode_one_without_affecting_other_actors() {
        for movement in [0, 1, 2] {
            let mut runtime = Runtime::default();
            let actor = Actor::Remote("bob".into());
            command(
                &mut runtime,
                Command::Nearby(vec![("bob".into(), Position::default())]),
            );
            let mut seq = (*definition(5, 1, movement)).clone();
            for sound in &mut seq.sounds {
                sound.radius = 8;
            }
            let plan = Plan::prepare(Some(Cue::Action(10)), &seq, false, 0, |_, _| Some(vec![4.]));
            runtime.request(actor.clone(), 10, 10, Arc::new(seq), plan);
            request(&mut runtime, 11, 0, definition(5, 1, 1));
            pull(&mut runtime, 1);
            command(
                &mut runtime,
                Command::Nearby(vec![("bob".into(), Position::new(1, 0, 0))]),
            );
            assert_eq!(runtime.actions.contains_key(&actor), movement != 1);
            assert!(runtime.actions.contains_key(&Actor::Local));
        }
    }

    #[test]
    fn remote_zero_radius_and_missing_metadata_never_use_local_fallback() {
        let seq = definition(5, 1, 1);
        let remote = Plan::prepare(Some(Cue::Action(879)), &seq, false, 0, |_, _| {
            panic!("radius-zero remote sound")
        });
        assert!(remote.frames.is_empty());
        assert!(remote.direct.is_none());
        let missing = Plan::prepare(
            Some(Cue::Action(879)),
            &SeqDef::default(),
            false,
            0,
            |_, _| None,
        );
        assert!(missing.direct.is_none());
        let local = Plan::prepare(
            Some(Cue::Action(879)),
            &SeqDef::default(),
            true,
            0,
            |_, _| None,
        );
        assert!(local.direct.is_some());
    }

    #[test]
    fn session_reset_clears_actions_remote_positions_and_delayed_voices() {
        let mut runtime = Runtime::default();
        request(&mut runtime, 10, 20, definition(5, 1, 1));
        command(
            &mut runtime,
            Command::Nearby(vec![("bob".into(), Position::default())]),
        );
        runtime.start(vec![1.; 8], 10);
        assert!(runtime.has_work());
        command(&mut runtime, Command::Reset);
        assert!(runtime.actions.is_empty());
        assert!(runtime.nearby.is_empty());
        assert!(runtime.pending.is_empty());
        assert!(runtime.voices.is_empty());
        assert!(!runtime.has_work());
        assert!(nonzero(&pull(&mut runtime, 30 * HZ / 50)).is_empty());
    }

    #[test]
    fn rejected_and_nonrestarting_requests_do_not_decode_effects() {
        let mut runtime = Runtime::default();
        request(&mut runtime, 10, 20, definition(7, 1, 1));
        runtime.request_lazy(Actor::Local, 11, 0, definition(6, 1, 1), |seq| {
            Plan::prepare(Some(Cue::Action(11)), seq, true, 0, |_, _| {
                panic!("rejected effect read")
            })
        });
        assert_eq!(runtime.actions[&Actor::Local].action.id(), Some(10));
        for mode in [0, 2] {
            runtime.request_lazy(Actor::Local, 10, 0, definition(7, mode, 1), |seq| {
                Plan::prepare(Some(Cue::Action(10)), seq, true, 0, |_, _| {
                    panic!("same-ID effect read")
                })
            });
        }
        let mut reads = 0;
        runtime.request_lazy(Actor::Local, 11, 0, definition(7, 1, 1), |seq| {
            Plan::prepare(Some(Cue::Action(11)), seq, true, 0, |_, _| {
                reads += 1;
                Some(vec![1.])
            })
        });
        assert_eq!(reads, 3);
    }

    #[test]
    fn intrinsic_delay_defers_gain_and_captures_source_tile_before_actor_moves() {
        let mut data = super::super::tests::synthetic_effect();
        // Instrument duration/offset are fixed fields after envelopes/oscillators.
        data[47..49].copy_from_slice(&200u16.to_be_bytes());
        let n = data.len();
        data[n - 4..n].copy_from_slice(&[0, 0, 0, 0]); // no loop limiting getStart
        let (pcm, ticks) = synth::decode_with_start(&data, 1).unwrap();
        assert_eq!(ticks, 10);
        assert!(pcm.iter().any(|sample| *sample != 0.));
        for enter in [false, true] {
            let actor = Actor::Remote("bob".into());
            let origin = Position::new(100, 100, 0);
            let far = Position::new(110, 110, 0);
            let mut runtime = Runtime::default();
            command(
                &mut runtime,
                Command::Listener(if enter { far } else { origin }),
            );
            command(&mut runtime, Command::Nearby(vec![("bob".into(), origin)]));
            let seq = Arc::new(SeqDef {
                frame_ids: vec![1],
                frame_lengths: vec![50],
                sounds: vec![FrameSound {
                    frame: 0,
                    effects: vec![10],
                    loops: 1,
                    radius: 2,
                }],
                ..Default::default()
            });
            let plan = Plan::prepare_timed(Some(Cue::Action(10)), &seq, false, 0, |_, _| {
                synth::decode_with_start(&data, 1)
            });
            runtime.request(actor.clone(), 10, 0, seq, plan);
            assert!(nonzero(&pull(&mut runtime, HZ / 10)).is_empty());
            command(
                &mut runtime,
                Command::Listener(if enter { origin } else { far }),
            );
            // Playback captures origin; later actor movement must not drag the
            // queued request to far. The listener alone moves during the prefix.
            command(&mut runtime, Command::Nearby(vec![("bob".into(), far)]));
            command(
                &mut runtime,
                Command::Action {
                    actor,
                    id: u16::MAX,
                    delay: 0,
                    cue: None,
                },
            );
            let tail = pull(&mut runtime, HZ / 5);
            assert_eq!(nonzero(&tail).is_empty(), !enter);
        }
    }

    fn world_effect() -> rs2009_protocol::packets::PositionalEffect {
        rs2009_protocol::packets::PositionalEffect {
            sound: 220,
            x: 100,
            y: 100,
            plane: 0,
            radius: 8,
            repeats: 1,
            delay: 20,
        }
    }

    #[test]
    fn positional_effects_capture_source_and_resolve_listener_after_both_delays() {
        for (listener, gain) in [
            (Position::new(100, 100, 0), 1.),
            (Position::new(102, 103, 0), 0.5),
            (Position::new(108, 100, 0), 0.125),
            (Position::new(108, 101, 0), 0.),
            (Position::new(100, 100, 1), 0.),
        ] {
            let mut runtime = Runtime::default();
            let mut effect = world_effect();
            command(&mut runtime, Command::Listener(Position::new(200, 200, 0)));
            runtime.positional(effect, vec![1.], 10);
            assert!(nonzero(&pull(&mut runtime, 20 * HZ / 50)).is_empty());
            // Actor snapshots, movement and action clears cannot drag or cancel
            // a location event. Only the listener at onset controls its gain.
            effect.x = 200;
            command(
                &mut runtime,
                Command::Nearby(vec![("bob".into(), Position::new(effect.x, 200, 0))]),
            );
            command(&mut runtime, Command::Movement(Actor::Local));
            command(
                &mut runtime,
                Command::Action {
                    actor: Actor::Local,
                    id: u16::MAX,
                    delay: 0,
                    cue: None,
                },
            );
            command(&mut runtime, Command::Listener(listener));
            assert!(nonzero(&pull(&mut runtime, 10 * HZ / 50)).is_empty());
            assert_eq!(pull(&mut runtime, 1), [0.45 * gain]);
            assert!(runtime.pending.is_empty());
        }
        let mut runtime = Runtime::default();
        command(&mut runtime, Command::Listener(Position::new(100, 100, 0)));
        runtime.positional(world_effect(), vec![1.], 0);
        pull(&mut runtime, 10 * HZ / 50);
        command(&mut runtime, Command::Listener(Position::new(200, 200, 0)));
        assert!(nonzero(&pull(&mut runtime, 11 * HZ / 50)).is_empty());
    }

    #[test]
    fn positional_effects_obey_mute_reset_pending_cap_and_missing_cache_silence() {
        for reset in [false, true] {
            let mut runtime = Runtime::default();
            runtime.positional(world_effect(), vec![1.], 5);
            pull(&mut runtime, HZ / 50);
            command(
                &mut runtime,
                if reset {
                    Command::Reset
                } else {
                    Command::Enabled(false)
                },
            );
            assert!(nonzero(&pull(&mut runtime, HZ)).is_empty());
            assert!(runtime.pending.is_empty());
            command(&mut runtime, Command::Enabled(true));
            assert!(nonzero(&pull(&mut runtime, HZ)).is_empty());
        }
        let mut runtime = Runtime::default();
        command(&mut runtime, Command::Positional(world_effect()));
        assert!(!runtime.has_work()); // no invented fallback for explicit IDs
        for _ in 0..51 {
            runtime.positional(world_effect(), vec![1.], 0);
        }
        assert_eq!(runtime.pending.len(), 50);
        pull(&mut runtime, HZ);
        assert!(runtime.pending.is_empty());
    }

    #[test]
    fn fifty_limit_counts_pending_requests_and_frees_slots_after_start() {
        let mut runtime = Runtime::default();
        for _ in 0..50 {
            runtime.start(vec![1.; HZ], 0);
        }
        assert_eq!(runtime.pending.len(), 50);
        pull(&mut runtime, 1);
        assert_eq!(runtime.voices.len(), 50);
        assert!(runtime.pending.is_empty());
        runtime.start(vec![1.; HZ], 0);
        pull(&mut runtime, 1);
        assert_eq!(runtime.voices.len(), 51);
        for _ in 0..51 {
            runtime.start(vec![1.], 10);
        }
        assert_eq!(runtime.pending.len(), 50);
        // Existing streams do not occupy the 50 pending request slots.
        assert_eq!(runtime.voices.len(), 51);
        pull(&mut runtime, 10 * HZ / 50 + 1);
        assert!(runtime.pending.is_empty());
        runtime.start(vec![1.; HZ], 0);
        pull(&mut runtime, 1);
        assert_eq!(runtime.voices.len(), 52);
    }

    #[test]
    fn pending_sounds_muted_at_onset_are_discarded() {
        for muted_at_start in [false, true] {
            let mut runtime = Runtime::default();
            runtime.start(vec![1.; HZ], 5);
            pull(&mut runtime, HZ / 50);
            command(&mut runtime, Command::Enabled(false));
            pull(&mut runtime, 2 * HZ / 50);
            assert_eq!(runtime.pending.len(), 1);
            if !muted_at_start {
                command(&mut runtime, Command::Enabled(true));
            }
            pull(&mut runtime, 3 * HZ / 50);
            assert!(runtime.pending.is_empty());
            assert_eq!(runtime.voices.is_empty(), muted_at_start);
            command(&mut runtime, Command::Enabled(true));
            assert_eq!(
                nonzero(&pull(&mut runtime, HZ / 50)).is_empty(),
                muted_at_start
            );
        }
    }

    #[test]
    fn muting_keeps_control_state_and_skips_only_unheard_frame_triggers() {
        let mut runtime = Runtime::default();
        command(&mut runtime, Command::Enabled(false));
        request(&mut runtime, 10, 0, definition(5, 1, 1));
        assert!(nonzero(&pull(&mut runtime, 4 * HZ / 50)).is_empty());
        command(&mut runtime, Command::Enabled(true));
        let pcm = pull(&mut runtime, 2 * HZ / 50);
        assert_eq!(nonzero(&pcm), [(HZ / 50, 3)]);
        command(&mut runtime, Command::Enabled(false));
        command(
            &mut runtime,
            Command::Action {
                actor: Actor::Local,
                id: u16::MAX,
                delay: 0,
                cue: None,
            },
        );
        assert!(runtime.actions.is_empty());
    }
    fn npc_cache_command(
        runtime: &mut Runtime,
        fixture: &super::super::tests::NpcCache,
        command: Command,
    ) {
        runtime.command(command, Some(&fixture.cache), &mut 0);
    }

    fn npc_definition(priority: u8, mode: u8, movement: u8) -> SeqDef {
        let mut seq = (*definition(priority, mode, movement)).clone();
        for sound in &mut seq.sounds {
            sound.radius = 8;
        }
        seq
    }

    #[test]
    fn npc_cached_actions_apply_priorities_replay_modes_and_clear() {
        use super::super::tests::{npc_action, npc_view, NpcCache};
        for mode in [0, 1, 2] {
            let fixture = NpcCache::new(&[
                (10, npc_definition(7, mode, 0)),
                (11, npc_definition(6, 1, 0)),
                (12, npc_definition(7, 1, 0)),
            ]);
            let mut runtime = Runtime::default();
            npc_cache_command(&mut runtime, &fixture, Command::NpcList(vec![npc_view()]));
            let packet = npc_action(10, false);
            let actor = Actor::Npc(packet.into());
            npc_cache_command(&mut runtime, &fixture, Command::NpcAction(packet));
            pull(&mut runtime, 4 * HZ / 50 + 1);
            let before = runtime.actions[&actor].action.visible_frame();
            let before_tick = runtime.actions[&actor].until_tick;
            npc_cache_command(
                &mut runtime,
                &fixture,
                Command::NpcAction(npc_action(11, false)),
            );
            assert_eq!(runtime.actions[&actor].action.id(), Some(10));
            assert_eq!(runtime.actions[&actor].action.visible_frame(), before);
            let mut repeat = packet;
            repeat.delay = 10;
            npc_cache_command(&mut runtime, &fixture, Command::NpcAction(repeat));
            assert_eq!(
                runtime.actions[&actor].action.visible_frame(),
                if mode == 1 { None } else { before }
            );
            if mode != 1 {
                assert_eq!(runtime.actions[&actor].until_tick, before_tick);
            }
            npc_cache_command(
                &mut runtime,
                &fixture,
                Command::NpcAction(npc_action(12, false)),
            );
            assert_eq!(runtime.actions[&actor].action.id(), Some(12));
            npc_cache_command(
                &mut runtime,
                &fixture,
                Command::NpcAction(npc_action(u16::MAX, false)),
            );
            assert!(runtime.actions.is_empty());
        }
    }

    #[test]
    fn npc_movement_uses_current_tile_and_only_interrupts_mode_one() {
        use super::super::tests::{npc_action, npc_view, NpcCache};
        for mode in [0, 1, 2] {
            let fixture = NpcCache::new(&[(10, npc_definition(7, 1, mode))]);
            let mut runtime = Runtime::default();
            npc_cache_command(
                &mut runtime,
                &fixture,
                Command::Listener(Position::new(100, 100, 0)),
            );
            npc_cache_command(&mut runtime, &fixture, Command::NpcList(vec![npc_view()]));
            let packet = npc_action(10, false);
            let actor = Actor::Npc(packet.into());
            npc_cache_command(&mut runtime, &fixture, Command::NpcAction(packet));
            let mut view = npc_view();
            view.x += 2;
            npc_cache_command(&mut runtime, &fixture, Command::NpcUpdate(view));
            assert_eq!(runtime.actions.contains_key(&actor), mode != 1);
            if mode != 1 {
                // At tick three frame one enters, its intrinsic start is still
                // pending and captures the new tile, never the listener tile.
                pull(&mut runtime, 3 * HZ / 50 + 1);
                assert!(runtime.pending.iter().any(|request| request.source
                    == Some((actor.clone(), Position::new(102, 100, 0), 8))));
            }
            npc_cache_command(&mut runtime, &fixture, Command::NpcList(vec![]));
            assert!(runtime.actions.is_empty());
        }
    }

    #[test]
    fn npc_death_snapshot_freezes_origin_and_index_reuse_cannot_inherit_it() {
        use super::super::tests::{bork_sequence, npc_action, npc_view, NpcCache};
        let fixture = NpcCache::new(&[(8756, bork_sequence(8756)), (10, npc_definition(7, 1, 0))]);
        let mut runtime = Runtime::default();
        npc_cache_command(&mut runtime, &fixture, Command::NpcList(vec![npc_view()]));
        let death = npc_action(8756, true);
        let dead_actor = Actor::Npc(death.into());
        npc_cache_command(&mut runtime, &fixture, Command::NpcAction(death));
        let mut moved = npc_view();
        moved.x += 20;
        npc_cache_command(&mut runtime, &fixture, Command::NpcUpdate(moved));
        npc_cache_command(&mut runtime, &fixture, Command::NpcRemove(7));
        assert!(runtime.actions.contains_key(&dead_actor));
        pull(&mut runtime, 28 * HZ / 50 + 1);
        assert!(runtime
            .pending
            .iter()
            .any(|request| request.source
                == Some((dead_actor.clone(), Position::new(100, 100, 0), 15))));
        npc_cache_command(&mut runtime, &fixture, Command::NpcUpdate(npc_view()));
        assert!(!runtime.actions.contains_key(&dead_actor));
        // The prior death request has already fired; later original death
        // frames must not be inherited by the new life at this index.
        let mut next = npc_action(10, false);
        next.generation += 1;
        npc_cache_command(&mut runtime, &fixture, Command::NpcAction(next));
        let next_actor = Actor::Npc(next.into());
        npc_cache_command(&mut runtime, &fixture, Command::NpcAction(death));
        assert_eq!(
            runtime.actions.keys().cloned().collect::<Vec<_>>(),
            [next_actor]
        );
        let mut morph = npc_view();
        morph.npc_id += 1;
        npc_cache_command(&mut runtime, &fixture, Command::NpcUpdate(morph));
        assert!(runtime.actions.is_empty());
        npc_cache_command(&mut runtime, &fixture, Command::Reset);
        assert!(!runtime.has_work());
        npc_cache_command(&mut runtime, &fixture, Command::NpcList(vec![npc_view()]));
        npc_cache_command(&mut runtime, &fixture, Command::NpcAction(death));
        assert!(runtime.actions.contains_key(&dead_actor)); // new session
    }

    #[test]
    fn npc_looping_death_is_bounded_and_resets_discard_its_future_frames() {
        use super::super::tests::{npc_action, npc_view, NpcCache};
        let mut sequence = npc_definition(10, 1, 0);
        sequence.frame_lengths = vec![1000; 3];
        sequence.replay_offset = Some(3);
        sequence.max_loops = 255;
        let fixture = NpcCache::new(&[(10, sequence)]);
        for reset in [false, true] {
            let mut runtime = Runtime::default();
            npc_cache_command(&mut runtime, &fixture, Command::NpcList(vec![npc_view()]));
            npc_cache_command(
                &mut runtime,
                &fixture,
                Command::NpcAction(npc_action(10, true)),
            );
            npc_cache_command(&mut runtime, &fixture, Command::NpcRemove(7));
            assert_eq!(runtime.actions.len(), 1);
            if reset {
                npc_cache_command(&mut runtime, &fixture, Command::Reset);
            }
            pull(&mut runtime, 18 * HZ + 1);
            assert!(runtime.actions.is_empty());
            assert!(!runtime.has_work());
        }
    }
}
