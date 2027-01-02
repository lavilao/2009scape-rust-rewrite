//! UpdateSceneGraph, PlayerRenderer and NPCRenderer bit layouts.
use super::{invalid, login::name37};
use crate::{
    appearance::CharacterDesign, cache::XteaKeys, packets::NpcView, PacketReader, PacketWriter,
    ProtocolError,
};
#[derive(Debug, Default, Copy, Clone, PartialEq, Eq)]
pub struct Tile {
    pub x: u16,
    pub y: u16,
    pub plane: u8,
}
#[derive(Debug, Default, Copy, Clone)]
pub struct Scene {
    pub origin: (u16, u16),
    pub tile: Tile,
}
impl Scene {
    pub fn new(tile: Tile) -> Self {
        Self {
            origin: (
                (tile.x / 8).saturating_sub(6) * 8,
                (tile.y / 8).saturating_sub(6) * 8,
            ),
            tile,
        }
    }
    pub fn needs_rebuild(&self, t: Tile) -> bool {
        let (x, y) = self.origin;
        !(16..88).contains(&t.x.wrapping_sub(x))
            || !(16..88).contains(&t.y.wrapping_sub(y))
            || t.plane != self.tile.plane
    }
    pub fn rebuild(&self, keys: &XteaKeys) -> Vec<u8> {
        let (x, y) = self.origin;
        let mut w = PacketWriter::new();
        w.write_u16((self.tile.x - x) ^ 128);
        for rx in i32::from(x) / 64..=(i32::from(x) + 96) / 64 {
            for ry in i32::from(y) / 64..=(i32::from(y) + 96) / 64 {
                for key in keys.keys_for(rx, ry) {
                    let [a, b, c, d] = key.to_be_bytes();
                    w.write_bytes(&[b, a, d, c]);
                }
            }
        }
        w.write_u8_s(self.tile.plane);
        w.write_u16(x / 8 + 6);
        w.write_u16((y / 8 + 6) ^ 128);
        w.write_u16((self.tile.y - y) ^ 128);
        w.into_bytes()
    }
    pub fn parse(data: &[u8]) -> Result<Self, ProtocolError> {
        if data.len() % 16 != 9 {
            return Err(invalid("region size"));
        }
        let mut r = PacketReader::new(data);
        let dx = r.read_u16()? ^ 128;
        r.read_bytes(data.len() - 9)?;
        let plane = r.read_u8_s()?;
        let origin = |zone: u16| {
            zone.checked_sub(6)
                .and_then(|n| n.checked_mul(8))
                .ok_or_else(|| invalid("zone origin"))
        };
        let x = origin(r.read_u16()?)?;
        let y = origin(r.read_u16()? ^ 128)?;
        let dy = r.read_u16()? ^ 128;
        if dx >= 104 || dy >= 104 || plane > 3 || x > 65432 || y > 65432 {
            return Err(invalid("scene coordinates"));
        }
        Ok(Self {
            origin: (x, y),
            tile: Tile {
                x: x + dx,
                y: y + dy,
                plane,
            },
        })
    }
    pub fn player(&self, appearance: Option<&[u8]>) -> Vec<u8> {
        let mut w = PacketWriter::new();
        w.start_bit_access();
        w.write_bits(7, 3);
        w.write_bits((self.tile.y - self.origin.1).into(), 7);
        w.write_bits(1, 1);
        w.write_bits(self.tile.plane.into(), 2);
        w.write_bits(appearance.is_some() as u32, 1);
        w.write_bits((self.tile.x - self.origin.0).into(), 7);
        w.write_bits(0, 8);
        if appearance.is_some() {
            w.write_bits(2047, 11);
        }
        w.finish_bit_access();
        if let Some(bytes) = appearance {
            w.write_u8(4);
            w.write_u8_c(bytes.len() as u8);
            w.write_bytes(bytes);
        }
        w.into_bytes()
    }
    pub fn update(&mut self, data: &[u8]) -> Result<(), ProtocolError> {
        let mut r = PacketReader::new(data);
        r.start_bit_access();
        self.read_self(&mut r).map(|_| ())
    }
    pub(super) fn read_self(&mut self, r: &mut PacketReader<'_>) -> Result<bool, ProtocolError> {
        let mut t = self.tile;
        let mut mask = false;
        if r.read_bits(1)? != 0 {
            match r.read_bits(2)? {
                0 => mask = true,
                kind @ (1 | 2) => {
                    let running = kind == 2 && r.read_bits(1)? != 0;
                    step(&mut t, r)?;
                    if running {
                        step(&mut t, r)?;
                    }
                    mask = r.read_bits(1)? != 0;
                }
                _ => {
                    t.y = self
                        .origin
                        .1
                        .checked_add(r.read_bits(7)? as u16)
                        .ok_or_else(|| invalid("position"))?;
                    r.read_bits(1)?;
                    t.plane = r.read_bits(2)? as u8;
                    mask = r.read_bits(1)? != 0;
                    t.x = self
                        .origin
                        .0
                        .checked_add(r.read_bits(7)? as u16)
                        .ok_or_else(|| invalid("position"))?;
                }
            }
        }
        self.tile = t;
        Ok(mask)
    }
}
pub(super) fn step(t: &mut Tile, r: &mut PacketReader<'_>) -> Result<(), ProtocolError> {
    let (dx, dy) = [
        (-1, 1),
        (0, 1),
        (1, 1),
        (-1, 0),
        (1, 0),
        (-1, -1),
        (0, -1),
        (1, -1),
    ][r.read_bits(3)? as usize];
    t.x = t.x.saturating_add_signed(dx);
    t.y = t.y.saturating_add_signed(dy);
    Ok(())
}

pub fn appearance(name: &str, d: CharacterDesign, level: u8) -> Result<Vec<u8>, ProtocolError> {
    appearance_with_combat(name, d, (level, level))
}

/// PlayerFlags530.Appearance sends the base and Summoning-inclusive levels
/// separately in the Wilderness when Summoning is unused.
pub fn appearance_with_combat(
    name: &str,
    d: CharacterDesign,
    levels: (u8, u8),
) -> Result<Vec<u8>, ProtocolError> {
    if !d.valid() {
        return Err(invalid("appearance"));
    }
    let mut w = PacketWriter::new();
    w.write_bytes(&[d.gender, 255, 255]);
    for i in [
        None,
        None,
        None,
        None,
        Some(2),
        None,
        Some(3),
        Some(5),
        Some(0),
        Some(4),
        Some(6),
        Some(1),
    ] {
        if let Some(kit) = i.map(|part| d.kit(part)).filter(|&k| k != 1000) {
            w.write_u16(256 + kit);
        } else {
            w.write_u8(0);
        }
    }
    w.write_bytes(&d.colors);
    w.write_u16(1);
    w.write_u64(name37(name)?);
    w.write_bytes(&[levels.0, levels.1, 255, 0]);
    Ok(w.into_bytes())
}

// A count of zero retires the previous local NPC list. Send additions only
// when the visible list changes. The client also accepts incremental updates.
pub fn npc_snapshot(tile: Tile, npcs: &[NpcView]) -> Vec<u8> {
    let mut w = PacketWriter::new();
    w.start_bit_access();
    w.write_bits(0, 8);
    for n in npcs
        .iter()
        .filter(|n| {
            n.index < 32767
                && n.npc_id < 16384
                && n.plane == tile.plane
                && n.x.abs_diff(tile.x) <= 15
                && n.y.abs_diff(tile.y) <= 15
        })
        .take(255)
    {
        w.write_bits(n.index.into(), 15);
        w.write_bits(1, 1);
        w.write_bits(6, 3);
        w.write_bits(0, 1);
        w.write_bits(n.y.wrapping_sub(tile.y).into(), 5);
        w.write_bits(n.npc_id.into(), 14);
        w.write_bits(n.x.wrapping_sub(tile.x).into(), 5);
    }
    w.finish_bit_access();
    w.into_bytes()
}

pub fn npcs(tile: Tile, previous: &[NpcView], data: &[u8]) -> Result<Vec<NpcView>, ProtocolError> {
    let mut r = PacketReader::new(data);
    r.start_bit_access();
    let count = r.read_bits(8)? as usize;
    let mut next = Vec::new();
    let mut extended = Vec::new();
    for n in previous.get(..count).ok_or_else(|| invalid("NPC count"))? {
        let mut n = n.clone();
        if r.read_bits(1)? != 0 {
            let kind = r.read_bits(2)?;
            if kind == 3 {
                continue;
            }
            if kind != 0 {
                let mut t = Tile {
                    x: n.x,
                    y: n.y,
                    plane: tile.plane,
                };
                let run = kind == 2 && r.read_bits(1)? != 0;
                step(&mut t, &mut r)?;
                if run {
                    step(&mut t, &mut r)?;
                }
                n.x = t.x;
                n.y = t.y;
            }
            if kind == 0 || r.read_bits(1)? != 0 {
                extended.push(next.len());
            }
        }
        next.push(n);
    }
    // The mask block starts after a 15-bit sentinel, aligned to a byte.
    // Unmasked snapshots end in at most seven padding bits.
    let mut sentinel = false;
    while r.available_bits() >= 15 {
        let index = r.read_bits(15)? as u16;
        if index == 32767 {
            sentinel = true;
            break;
        }
        if next.len() >= 255 {
            return Err(invalid("NPC list too long"));
        }
        r.read_bits(4)?; // teleport and heading
        if r.read_bits(1)? != 0 {
            extended.push(next.len());
        }
        let offset = |n: u32| ((n as i16) << 11) >> 11;
        let y = tile.y.saturating_add_signed(offset(r.read_bits(5)?));
        let npc_id = r.read_bits(14)? as u16;
        let x = tile.x.saturating_add_signed(offset(r.read_bits(5)?));
        next.push(NpcView {
            index,
            npc_id,
            x,
            y,
            plane: tile.plane,
            hp_pct: 100,
            talkable: 0,
        });
    }
    if !extended.is_empty() && !sentinel {
        return Err(invalid("missing NPC mask sentinel"));
    }
    let mut bytes = PacketReader::new(&data[data.len() - r.available_bits() / 8..]);
    for slot in extended {
        let update = super::masks::read_npc(&mut bytes)?;
        let n = &mut next[slot];
        if let Some(id) = update.npc_type {
            n.npc_id = id;
        }
        if let Some(health) = update.health {
            n.hp_pct = (u16::from(health) * 100).div_ceil(255) as u8;
        }
    }
    if bytes.remaining() != 0 {
        return Err(invalid("trailing NPC data"));
    }
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scene_and_actors() {
        let tile = Tile {
            x: 3222,
            y: 3218,
            plane: 0,
        };
        let scene = Scene::new(tile);
        let body = scene.rebuild(&XteaKeys::default());
        let mut decoded = Scene::parse(&body).unwrap();
        assert_eq!(decoded.tile, tile);
        decoded.update(&[0b10110000, 0]).unwrap();
        assert_eq!(decoded.tile.x, 3223);
        decoded
            .update(&scene.player(Some(
                &appearance("test", CharacterDesign::default(), 3).unwrap(),
            )))
            .unwrap();
        assert_eq!(decoded.tile, tile);
        let n = NpcView {
            index: 42,
            npc_id: 10,
            x: 3215,
            y: 3221,
            plane: 0,
            hp_pct: 100,
            talkable: 0,
        };
        assert_eq!(
            npcs(tile, &[], &npc_snapshot(tile, std::slice::from_ref(&n))).unwrap(),
            [n]
        );
        assert!(Scene::parse(&[0; 9]).is_err());
    }

    #[test]
    fn npc_masks_follow_retained_walking_and_new_actors_in_order() {
        let tile = Tile {
            x: 50,
            y: 60,
            plane: 0,
        };
        let npc = |index| NpcView {
            index,
            npc_id: 7,
            x: 49,
            y: 59,
            plane: 0,
            hp_pct: 100,
            talkable: 0,
        };
        let previous = [npc(12), npc(13), npc(14)];
        let mut w = PacketWriter::new();
        w.start_bit_access();
        w.write_bits(3, 8);
        w.write_bits(0b111, 3); // remove first actor
        w.write_bits(0b100, 3); // stationary with mask
        w.write_bits(0b1011001, 7); // walk east with mask
        w.write_bits(15, 15);
        w.write_bits(1, 5); // no teleport, heading 0, mask
        w.write_bits(0, 5);
        w.write_bits(8, 14);
        w.write_bits(1, 5);
        w.write_bits(32767, 15);
        w.finish_bit_access();
        let mut data = w.into_bytes();
        let start = data.len();
        data.extend([0x60, 9, 0, 1, b'A', 0]); // 127/255, forced speech
        data.extend([0x41, 2, 0, 128, 12, 0]); // zero health, type swap
        data.extend([0x40, 4, 0, 127]); // 1/255
        let result = npcs(tile, &previous, &data).unwrap();
        assert_eq!(
            result,
            [
                NpcView {
                    hp_pct: 50,
                    ..npc(13)
                },
                NpcView {
                    hp_pct: 0,
                    npc_id: 12,
                    x: 50,
                    ..npc(14)
                },
                NpcView {
                    hp_pct: 1,
                    npc_id: 8,
                    x: 51,
                    y: 60,
                    ..npc(15)
                },
            ]
        );
        for end in start..data.len() {
            assert!(npcs(tile, &previous, &data[..end]).is_err(), "prefix {end}");
        }
        data.push(0);
        assert!(npcs(tile, &previous, &data).is_err());
        assert!(npcs(tile, &previous, &[1, 0b10000000]).is_err());
    }
}
