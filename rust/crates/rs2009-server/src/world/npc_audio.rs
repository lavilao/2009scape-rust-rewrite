//! Authoritative NPC combat events; snapshots and HP percentages never emit audio.
use super::*;
use rs2009_protocol::npc_combat;

pub(super) enum Event {
    Hit(packets::NpcHit),
    Consumed,
    Sound(packets::PositionalEffect),
    Sequence(packets::NpcSequence),
}

pub(super) fn sound(events: &mut Vec<Event>, npc_id: u16, position: Position, slot: usize) {
    if let Some(id) = npc_combat::get(npc_id)
        .and_then(|r| r.sounds)
        .map(|s| s[slot])
        .filter(|id| *id != 0)
    {
        events.push(Event::Sound(packets::PositionalEffect {
            sound: id,
            x: position.x,
            y: position.y,
            plane: position.plane,
            radius: 8,
            repeats: 1,
            delay: 0,
        }));
    }
}

fn sequence(events: &mut Vec<Event>, npc: &LiveNpc, generation: u64, id: Option<u16>, death: bool) {
    if let Some(id) = id {
        events.push(Event::Sequence(packets::NpcSequence {
            index: npc.index,
            npc_id: npc.npc_id,
            generation,
            sequence: if id == 0 { u16::MAX } else { id },
            delay: 0,
            x: npc.position.x,
            y: npc.position.y,
            plane: npc.position.plane,
            death,
        }));
    }
}

pub(super) fn attack(events: &mut Vec<Event>, npc: &LiveNpc, generation: u64) {
    if let Some(row) = npc_combat::get(npc.npc_id) {
        // NPC.init selects the first configured melee/magic/range attack.
        sequence(
            events,
            npc,
            generation,
            row.melee.or(row.magic).or(row.ranged),
            false,
        );
    }
    sound(events, npc.npc_id, npc.position, 0);
}

/// Preserve the signed reference outcomes even though native HP damage is unsigned.
/// CombatSpell maps a native zero damage spell to splash (-1), while pure
/// curse/Bind effects represent -2. Both satisfy CombatPulse's estimatedHit != 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ImpactOutcome {
    Damage(u32),
    SpellSplash,
    SpellEffect,
}

pub(super) fn outcome(damage: u32, spell: Option<rs2009_protocol::magic::Spell>) -> ImpactOutcome {
    use rs2009_protocol::magic::Effect;
    match spell {
        Some(spell) if matches!(spell.effect, Effect::Attack(0, _)) => ImpactOutcome::SpellEffect,
        Some(_) if damage == 0 => ImpactOutcome::SpellSplash,
        _ => ImpactOutcome::Damage(damage),
    }
}

pub(super) fn impact(
    events: &mut Vec<Event>,
    npc: &LiveNpc,
    generation: u64,
    outcome: ImpactOutcome,
    defend: bool,
) {
    if defend {
        sequence(
            events,
            npc,
            generation,
            npc_combat::get(npc.npc_id).and_then(|r| r.defence),
            false,
        );
    }
    if outcome != ImpactOutcome::Damage(0) {
        sound(events, npc.npc_id, npc.position, 1);
    }
}

pub(super) fn death(events: &mut Vec<Event>, npc: &LiveNpc, generation: u64) {
    sound(events, npc.npc_id, npc.position, 2);
    sequence(
        events,
        npc,
        generation,
        npc_combat::get(npc.npc_id).and_then(|r| r.death),
        true,
    );
}

/// Called only at an applied impact, never from HP snapshots.
pub(super) fn hit(
    events: &mut Vec<Event>,
    npc: &LiveNpc,
    generation: u64,
    damage: u32,
    poison: bool,
) {
    if poison && damage == 0 {
        return;
    }
    static SERIAL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    events.push(Event::Hit(packets::NpcHit {
        index: npc.index,
        npc_id: npc.npc_id,
        generation,
        serial: SERIAL.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        x: npc.position.x,
        y: npc.position.y,
        plane: npc.position.plane,
        primary: (damage as u8, if poison { 2 } else { u8::from(damage != 0) }),
        secondary: None,
        health: if npc.hp >= npc.max_hp() {
            255
        } else {
            (i32::from(npc.hp.max(0)) * 255 / i32::from(npc.max_hp().max(1))) as u8
        },
    }));
}

impl WorldState {
    pub(crate) fn npc_generation(&self, index: u16) -> u64 {
        self.npc_generations.get(&index).copied().unwrap_or(0)
    }

    pub(super) fn emit_npc_events(&self, events: &mut Vec<Event>) {
        let mut rows = std::mem::take(events);
        // Pair FIFO impacts in this production batch, with health after both.
        for i in 0..rows.len() {
            let Event::Hit(mut first) = rows[i] else {
                continue;
            };
            for row in rows.iter_mut().skip(i + 1) {
                if let Event::Hit(second) = row {
                    if (first.index, first.npc_id, first.generation)
                        == (second.index, second.npc_id, second.generation)
                    {
                        first.secondary = Some(second.primary);
                        first.health = second.health;
                        *row = Event::Consumed;
                        break;
                    }
                }
            }
            rows[i] = Event::Hit(first);
        }
        for event in rows {
            match event {
                Event::Consumed => {}
                Event::Hit(hit) => {
                    let frame = hit.frame();
                    for (name, tx) in &self.sessions {
                        if self.players.get(name).is_some_and(|p| {
                            p.position.plane == hit.plane
                                && p.position.x.abs_diff(hit.x) <= 48
                                && p.position.y.abs_diff(hit.y) <= 48
                        }) {
                            let _ = tx.send(frame.clone());
                        }
                    }
                }
                Event::Sound(effect) => self.broadcast_positional_effect(effect),
                Event::Sequence(action) => {
                    let position = Position {
                        x: action.x,
                        y: action.y,
                        plane: action.plane,
                    };
                    let frame = action.frame();
                    for (name, tx) in &self.sessions {
                        if self.players.get(name).is_some_and(|p| {
                            p.position.plane == position.plane
                                && chebyshev(&p.position, &position) <= 48
                        }) {
                            let _ = tx.send(frame.clone());
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
