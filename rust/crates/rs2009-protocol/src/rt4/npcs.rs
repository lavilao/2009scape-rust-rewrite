//! Retained opcode-32 NPC list, revision 530. Source: 2009scape 88f3482b,
//! NPCRenderer.kt, NPCFlags530.kt and Protocol.{clearAreaNPCs,loadAreaNPCs,npcCombat}.
use super::{chat::encode_cp1252, invalid, scene::Tile};
use crate::{packets::NpcView, PacketWriter, ProtocolError};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Actor {
    pub view: NpcView,
    pub generation: u64,
}

/// The bounded masks for which the server has an explicit source event.
/// HP snapshots alone must never fabricate hits or action requests.
#[derive(Debug, Clone, Copy, Default)]
pub struct Mask<'a> {
    /// Damage, hit kind, remaining health in 255ths.
    pub primary: Option<(u8, u8, u8)>,
    pub secondary: Option<(u8, u8)>,
    /// 65535 cancels. Delay is in 20 ms client cycles.
    pub animation: Option<(u16, u8)>,
    pub speech: Option<&'a str>,
}
impl Mask<'_> {
    fn write(self, out: &mut PacketWriter) -> Result<bool, ProtocolError> {
        if self
            .speech
            .is_some_and(|s| s.chars().count() > 80 || s.chars().any(char::is_control))
        {
            return Err(invalid("invalid NPC forced chat"));
        }
        let flags = u8::from(self.primary.is_some()) * 0x40
            | u8::from(self.secondary.is_some()) * 2
            | u8::from(self.animation.is_some()) * 0x10
            | u8::from(self.speech.is_some()) * 0x20;
        if flags == 0 {
            return Ok(false);
        }
        out.write_u8(flags);
        if let Some((damage, kind, health)) = self.primary {
            out.write_u8(damage);
            out.write_u8_i(kind);
            out.write_u8_s(health);
        }
        if let Some((damage, kind)) = self.secondary {
            out.write_u8_i(damage);
            out.write_u8_s(kind);
        }
        if let Some((id, delay)) = self.animation {
            out.write_u16(id);
            out.write_u8(delay);
        }
        if let Some(text) = self.speech {
            for ch in text.chars() {
                out.write_u8(encode_cp1252(ch));
            }
            out.write_u8(0);
        }
        Ok(true)
    }
}

#[derive(Debug, Default)]
pub struct Npcs {
    previous: Vec<Actor>,
}
impl Npcs {
    pub fn iter(&self) -> impl Iterator<Item = Actor> + '_ {
        self.previous.iter().copied()
    }

    pub fn get(&self, index: u16) -> Option<Actor> {
        self.previous
            .iter()
            .find(|n| n.view.index == index)
            .copied()
    }

    /// A scene rebuild does not clear NpcList in the original client. Preserve
    /// this list until a removal packet actually retires its actors.
    pub fn encode(
        &mut self,
        tile: Tile,
        actors: &[Actor],
        event: Option<(Actor, Mask<'_>)>,
    ) -> Result<Vec<Vec<u8>>, ProtocolError> {
        if let Some((_, mask)) = event {
            mask.write(&mut PacketWriter::new())?;
        }
        let mut visible = BTreeMap::new();
        for &actor in actors {
            let n = actor.view;
            if n.index < 32767
                && n.npc_id < 16384
                && n.plane == tile.plane
                && n.x.abs_diff(tile.x) <= 15
                && n.y.abs_diff(tile.y) <= 15
            {
                visible.entry(n.index).or_insert(actor);
            }
            if visible.len() == 255 {
                break;
            }
        }
        // readNpcPacket can retain an old Java Npc even across removal packets
        // when packets share client.loop. Explicit cancellation before retiring
        // changed lives prevents inherited actions and replacement priority.
        let changed = |old: &Actor| {
            visible.get(&old.view.index).is_some_and(|new| {
                old.generation != new.generation
                    || old.view.npc_id != new.view.npc_id
                    || old.view.plane != new.view.plane
            })
        };
        let replacements = self.previous.iter().any(changed);
        // Departures can re-enter through a later buffered packet in the same
        // client loop too. Cancel before every removal, including those cases.
        let resets: Vec<_> = self
            .previous
            .iter()
            .filter(|old| !visible.contains_key(&old.view.index) || changed(old))
            .copied()
            .collect();
        let mut frames = Vec::new();
        if !resets.is_empty() {
            frames.push(self.cancel_packet(&resets));
        }
        if replacements {
            let retained: BTreeMap<_, _> = visible
                .iter()
                .filter(|(id, new)| {
                    self.get(**id).is_some_and(|old| {
                        old.generation == new.generation
                            && old.view.npc_id == new.view.npc_id
                            && old.view.plane == new.view.plane
                    })
                })
                .map(|(&id, &n)| (id, n))
                .collect();
            frames.push(self.packet(tile, retained, None)?);
        }
        frames.push(self.packet(tile, visible, event)?);
        Ok(frames)
    }

    fn cancel_packet(&self, resets: &[Actor]) -> Vec<u8> {
        let mut bits = PacketWriter::new();
        let mut masks = PacketWriter::new();
        bits.start_bit_access();
        bits.write_bits(self.previous.len() as u32, 8);
        for old in &self.previous {
            if resets.contains(old) {
                bits.write_bits(4, 3); // stationary, extended mask
                masks.write_bytes(&[0x10, 0xff, 0xff, 0]);
            } else {
                bits.write_bits(0, 1);
            }
        }
        bits.write_bits(32767, 15);
        bits.finish_bit_access();
        bits.write_bytes(masks.as_bytes());
        bits.into_bytes()
    }

    fn packet(
        &mut self,
        tile: Tile,
        mut visible: BTreeMap<u16, Actor>,
        event: Option<(Actor, Mask<'_>)>,
    ) -> Result<Vec<u8>, ProtocolError> {
        let mut masks = PacketWriter::new();
        let mut bits = PacketWriter::new();
        let mut next = Vec::new();
        if let Some((_, mask)) = event {
            mask.write(&mut PacketWriter::new())?;
        }
        let write_mask = |actor: Actor, masks: &mut PacketWriter| -> Result<bool, ProtocolError> {
            if let Some((_, mask)) = event.filter(|(target, _)| {
                target.view.index == actor.view.index
                    && target.view.npc_id == actor.view.npc_id
                    && target.generation == actor.generation
            }) {
                mask.write(masks)
            } else {
                Ok(false)
            }
        };
        bits.start_bit_access();
        bits.write_bits(self.previous.len() as u32, 8);
        for &old in &self.previous {
            let Some(new) = visible.remove(&old.view.index) else {
                bits.write_bits(7, 3);
                continue;
            };
            let dx = i32::from(new.view.x) - i32::from(old.view.x);
            let dy = i32::from(new.view.y) - i32::from(old.view.y);
            let distance = dx.abs().max(dy.abs());
            if old.view.plane != new.view.plane
                || distance > 2
                || (distance == 2 && (dx.abs() == 1 || dy.abs() == 1))
            {
                bits.write_bits(7, 3);
                visible.insert(new.view.index, new);
                continue;
            }
            let masked = write_mask(new, &mut masks)?;
            if distance == 0 {
                bits.write_bits(if masked { 4 } else { 0 }, if masked { 3 } else { 1 });
            } else {
                let square = (1 - dy.signum()) * 3 + dx.signum() + 1;
                let direction = (square - i32::from(square > 4)) as u32;
                if distance == 2 {
                    bits.write_bits(13, 4);
                    bits.write_bits(direction, 3);
                } else {
                    bits.write_bits(5, 3);
                }
                bits.write_bits(direction, 3);
                bits.write_bits(masked as u32, 1);
            }
            next.push(new);
        }
        for (_, actor) in visible {
            let n = actor.view;
            bits.write_bits(n.index.into(), 15);
            bits.write_bits(1, 1);
            bits.write_bits(6, 3);
            bits.write_bits(write_mask(actor, &mut masks)? as u32, 1);
            bits.write_bits(n.y.wrapping_sub(tile.y).into(), 5);
            bits.write_bits(n.npc_id.into(), 14);
            bits.write_bits(n.x.wrapping_sub(tile.x).into(), 5);
            next.push(actor);
        }
        if !masks.is_empty() {
            bits.write_bits(32767, 15);
        }
        bits.finish_bit_access();
        bits.write_bytes(masks.as_bytes());
        self.previous = next;
        Ok(bits.into_bytes())
    }
}

#[cfg(test)]
mod tests;
