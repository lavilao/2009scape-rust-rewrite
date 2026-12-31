//! RT4 Decoders530 scenery/objstack options and Protocol.readZonePacket.
use super::{invalid, scene::Scene, sizes::FROM_SERVER};
use crate::{cache::LocEntry, DiskCache, PacketReader, PacketWriter, ProtocolError};

pub const SCENERY: [u8; 5] = [254, 194, 84, 247, 170];
pub const TAKE: u8 = 66; // Objstack option index 2

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target {
    pub x: u16,
    pub y: u16,
    pub id: u16,
}

impl Target {
    pub fn encode(self, op: u8) -> Option<(u8, Vec<u8>)> {
        let Self { x, y, id } = self;
        let mut w = PacketWriter::new();
        match op {
            254 => {
                w.write_u16_le(x);
                w.write_u16(id ^ 128);
                w.write_u16(y);
            }
            194 => {
                w.write_u16_le(y ^ 128);
                w.write_u16_le(x);
                w.write_u16(id);
            }
            84 => {
                w.write_u16_le(id ^ 128);
                w.write_u16_le(y ^ 128);
                w.write_u16_le(x);
            }
            247 => {
                w.write_u16_le(y);
                w.write_u16_le(x ^ 128);
                w.write_u16(id);
            }
            170 => {
                w.write_u16_le(id ^ 128);
                w.write_u16_le(x ^ 128);
                w.write_u16_le(y ^ 128);
            }
            TAKE => {
                w.write_u16_le(x);
                w.write_u16(id);
                w.write_u16_le(y ^ 128);
            }
            _ => return None,
        }
        Some((op, w.into_bytes()))
    }

    pub fn decode(op: u8, data: &[u8]) -> Result<Self, ProtocolError> {
        let mut r = PacketReader::new(data);
        let (x, y, id) = match op {
            254 => {
                let x = r.read_u16_le()?;
                let id = r.read_u16()? ^ 128;
                (x, r.read_u16()?, id)
            }
            194 => {
                let y = r.read_u16_le()? ^ 128;
                (r.read_u16_le()?, y, r.read_u16()?)
            }
            84 => {
                let id = r.read_u16_le()? ^ 128;
                let y = r.read_u16_le()? ^ 128;
                (r.read_u16_le()?, y, id)
            }
            247 => {
                let y = r.read_u16_le()?;
                (r.read_u16_le()? ^ 128, y, r.read_u16()?)
            }
            170 => {
                let id = r.read_u16_le()? ^ 128;
                (r.read_u16_le()? ^ 128, r.read_u16_le()? ^ 128, id)
            }
            TAKE => {
                let x = r.read_u16_le()?;
                let id = r.read_u16()?;
                (x, r.read_u16_le()? ^ 128, id)
            }
            _ => return Err(invalid("world action opcode")),
        };
        if r.remaining() != 0 {
            return Err(invalid("world action size"));
        }
        Ok(Self { x, y, id })
    }
}

/// Map placements in the 104x104 scene, keyed by absolute world coordinates.
pub fn placements(scene: Scene, cache: &DiskCache, mut visit: impl FnMut(Target, LocEntry)) {
    let (x, y) = scene.origin;
    for rx in x / 64..=x.saturating_add(103) / 64 {
        for ry in y / 64..=y.saturating_add(103) / 64 {
            let Ok(Some(locs)) = cache.locs_chunk(rx.into(), ry.into()) else {
                continue;
            };
            for loc in locs {
                let target = Target {
                    x: rx * 64 + u16::from(loc.x),
                    y: ry * 64 + u16::from(loc.y),
                    id: loc.obj_id,
                };
                if loc.plane == scene.tile.plane
                    && target.x.wrapping_sub(x) < 104
                    && target.y.wrapping_sub(y) < 104
                {
                    visit(target, loc);
                }
            }
        }
    }
}

pub const FULL: u8 = 112;
pub const PARTIAL: u8 = 26;
pub const ENCLOSED: u8 = 230;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Sound {
        pos: u8,
        id: u16,
        radius: u8,
        repeats: u8,
        delay: u8,
    },
    SetLoc {
        pos: u8,
        shape: u8,
        id: u16,
    },
    DelLoc {
        pos: u8,
        shape: u8,
    },
    Add {
        pos: u8,
        id: u16,
        amount: u16,
    },
    Count {
        pos: u8,
        id: u16,
        old: u16,
        new: u16,
    },
    Remove {
        pos: u8,
        id: u16,
    },
}

impl Change {
    fn read(op: u8, r: &mut PacketReader<'_>, self_id: u16) -> Result<Option<Self>, ProtocolError> {
        Ok(Some(match op {
            97 => {
                let pos = r.read_u8()?;
                let id = r.read_u16()?;
                let settings = r.read_u8()?;
                let delay = r.read_u8()?;
                let repeats = settings & 7;
                if id == u16::MAX || repeats == 0 {
                    return Ok(None);
                }
                Self::Sound {
                    pos,
                    id,
                    radius: settings >> 4,
                    repeats,
                    delay,
                }
            }
            179 => Self::SetLoc {
                shape: r.read_u8_c()?,
                pos: r.read_u8()?,
                id: r.read_u16()? ^ 128,
            },
            195 => Self::DelLoc {
                shape: r.read_u8_i()?,
                pos: r.read_u8()?,
            },
            33 => Self::Add {
                id: r.read_u16_le()?,
                pos: r.read_u8()?,
                amount: r.read_u16()? ^ 128,
            },
            135 => {
                let owner = r.read_u16_le()? ^ 128;
                let pos = r.read_u8_i()?;
                let amount = r.read_u16_le()?;
                let id = r.read_u16_le()?;
                if owner == self_id {
                    return Ok(None);
                }
                Self::Add { pos, id, amount }
            }
            14 => Self::Count {
                pos: r.read_u8()?,
                id: r.read_u16()? & 0x7fff,
                old: r.read_u16()?,
                new: r.read_u16()?,
            },
            240 => Self::Remove {
                pos: r.read_u8_s()?,
                id: r.read_u16()? & 0x7fff,
            },
            // Projectile, area sound, animation and temporary attachment records
            // can share an enclosed update. Advance over each entire record.
            16 | 17 | 20 | 104 | 121 | 202 => {
                let len = if op == 104 {
                    17
                } else {
                    FROM_SERVER[op as usize] as usize
                };
                r.read_bytes(len)?;
                return Ok(None);
            }
            _ => return Err(invalid("enclosed zone opcode")),
        }))
    }
}

/// Parse the entire batch before applying it, so a broken final record cannot
/// leave half a zone installed. Origin is relative to the current scene.
pub fn changes(
    op: u8,
    data: &[u8],
    current: (u8, u8),
    self_id: u16,
) -> Result<((u8, u8), Vec<Change>), ProtocolError> {
    let mut r = PacketReader::new(data);
    let mut out = Vec::new();
    let origin = match op {
        FULL => (r.read_u8()?, r.read_u8_i()?),
        PARTIAL => (r.read_u8_i()?, r.read_u8()?),
        ENCLOSED => {
            let y = r.read_u8_c()?;
            let x = r.read_u8_s()?;
            while r.remaining() != 0 {
                let code = r.read_u8()?;
                out.extend(Change::read(code, &mut r, self_id)?);
            }
            (x, y)
        }
        _ => {
            out.extend(Change::read(op, &mut r, self_id)?);
            current
        }
    };
    if r.remaining() != 0 {
        return Err(invalid("zone packet size"));
    }
    Ok((origin, out))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rt4::{frame, sizes::FROM_CLIENT};

    #[test]
    fn original_area_sound_decodes_standalone_and_enclosed_atomically() {
        let body = [0x35, 0x12, 0x34, 0x81, 20];
        let expected = Change::Sound {
            pos: 0x35,
            id: 0x1234,
            radius: 8,
            repeats: 1,
            delay: 20,
        };
        assert_eq!(
            changes(97, &body, (48, 48), 0).unwrap(),
            ((48, 48), vec![expected])
        );
        let mut enclosed = vec![176, 80, 97];
        enclosed.extend(body);
        assert_eq!(
            changes(ENCLOSED, &enclosed, (0, 0), 0).unwrap().1,
            [expected]
        );
        for end in 0..body.len() {
            assert!(changes(97, &body[..end], (0, 0), 0).is_err());
        }
        enclosed.extend([33, 1]);
        assert!(changes(ENCLOSED, &enclosed, (0, 0), 0).is_err());
        for silent in [[0x35, 0xff, 0xff, 0x81, 0], [0x35, 0, 1, 0x80, 0]] {
            assert!(changes(97, &silent, (0, 0), 0).unwrap().1.is_empty());
        }
    }

    #[test]
    fn kotlin_scenery_and_ground_options() {
        let t = Target {
            x: 3222,
            y: 3218,
            id: 0x89ab,
        };
        for (op, bytes) in [
            (254, [150, 12, 137, 43, 12, 146]),
            (194, [18, 12, 150, 12, 137, 171]),
            (84, [43, 137, 18, 12, 150, 12]),
            (247, [146, 12, 22, 12, 137, 171]),
            (170, [43, 137, 22, 12, 18, 12]),
            (66, [150, 12, 137, 171, 18, 12]),
        ] {
            assert_eq!(t.encode(op).unwrap(), (op, bytes.to_vec()));
            assert_eq!(Target::decode(op, &bytes).unwrap(), t);
            assert!(Target::decode(op, &bytes[..5]).is_err());
            assert!(frame(op, &bytes, &FROM_CLIENT).is_ok());
        }
    }

    #[test]
    fn mixed_zone_skips_own_stack_and_consumes_all_records() {
        let data = [
            176, 88, 135, 129, 0, 222, 4, 0, 227, 3, 97, 0, 0, 0, 0, 0, 33, 227, 3, 34, 0, 140,
            179, 169, 35, 4, 124,
        ];
        let (origin, records) = changes(ENCLOSED, &data, (0, 0), 1).unwrap();
        assert_eq!(origin, (40, 48));
        assert_eq!(
            records,
            [
                Change::Add {
                    pos: 34,
                    id: 995,
                    amount: 12
                },
                Change::SetLoc {
                    pos: 35,
                    shape: 41,
                    id: 1276
                },
            ]
        );
        assert!(changes(ENCLOSED, &data[..data.len() - 1], (0, 0), 1).is_err());
        assert_eq!(
            changes(135, &data[3..10], (0, 0), 2).unwrap().1,
            [Change::Add {
                pos: 34,
                id: 995,
                amount: 4
            }]
        );
    }
}
