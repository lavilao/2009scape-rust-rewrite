//! Revision 530 actor masks. Field order and transforms follow the RT4
//! Protocol.readExtendedPlayerInfo and Protocol.npcCombat readers and the
//! PlayerFlags530 and NPCFlags530 writers (2009scape revision 88f3482b).

use super::chat::{decode_cp1252, Huffman, MAX_PUBLIC_CHAT_CHARS};
use super::invalid;
use crate::{PacketReader, ProtocolError};

#[derive(Debug, PartialEq, Eq)]
pub struct Hit {
    pub damage: u16,
    pub kind: u8,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Animation {
    /// None cancels the previous sequence.
    pub id: Option<u16>,
    pub delay: u8,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Layer {
    pub animation: Animation,
    pub slots: u16,
}

#[derive(Debug, PartialEq, Eq)]
pub struct SpotAnimation {
    pub id: Option<u16>,
    pub height: i16,
    pub delay: u16,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ForcedMove {
    /// Positions are relative to the current scene origin. Times are cycle offsets.
    pub start: (u8, u8),
    pub end: (u8, u8),
    pub start_delay: u16,
    pub end_delay: u16,
    pub direction: u8,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Update {
    pub appearance: Option<Vec<u8>>,
    pub speech: Option<String>,
    /// Forced speech takes precedence over a simultaneous public chat bubble.
    pub forced_speech: bool,
    pub primary: Option<Hit>,
    pub secondary: Option<Hit>,
    /// Current life in 255ths, sent only with a primary hit.
    pub health: Option<u8>,
    pub animation: Option<Animation>,
    pub layers: Vec<Layer>,
    pub spot: Option<SpotAnimation>,
    pub movement: Option<ForcedMove>,
    /// Encoded entity index. 0xffff clears the active target.
    pub face_entity: Option<u16>,
    /// Half-tile coordinates.
    pub face_location: Option<(u16, u16)>,
    pub npc_type: Option<u16>,
}

fn sequence(raw: u16) -> Option<u16> {
    (raw != u16::MAX).then_some(raw)
}

fn animation(r: &mut PacketReader<'_>) -> Result<Animation, ProtocolError> {
    Ok(Animation {
        id: sequence(r.read_u16()?),
        delay: r.read_u8()?,
    })
}

fn spot(id: u16, timing: u32) -> SpotAnimation {
    SpotAnimation {
        id: sequence(id),
        height: (timing >> 16) as i16,
        delay: timing as u16,
    }
}

fn layers(r: &mut PacketReader<'_>, npc: bool) -> Result<Vec<Layer>, ProtocolError> {
    let count = r.read_u8_i()?;
    (0..count)
        .map(|_| {
            let id = sequence(r.read_u16_le()?);
            let delay = if npc { r.read_u8_s()? } else { r.read_u8_c()? };
            Ok(Layer {
                animation: Animation { id, delay },
                slots: r.read_u16()?,
            })
        })
        .collect()
}

fn message(r: &mut PacketReader<'_>) -> Result<String, ProtocolError> {
    let mut text = String::new();
    loop {
        let byte = r.read_u8()?;
        if byte == 0 {
            return Ok(text);
        }
        text.push(decode_cp1252(byte));
    }
}

fn flags(r: &mut PacketReader<'_>, extension: u16) -> Result<u16, ProtocolError> {
    let mut flags = u16::from(r.read_u8()?);
    if flags & extension != 0 {
        flags |= u16::from(r.read_u8()?) << 8;
    }
    Ok(flags)
}

/// Read one player's mask and leave the next actor's bytes untouched.
pub fn read(r: &mut PacketReader<'_>, codec: Option<&Huffman>) -> Result<Update, ProtocolError> {
    let flags = flags(r, 0x10)?;
    if flags & 0xf000 != 0 {
        return Err(invalid("unknown player update mask"));
    }
    let mut update = Update::default();
    if flags & 0x80 != 0 {
        let effects = r.read_u16_le()?;
        let _rights = r.read_u8()?;
        let len = usize::from(r.read_u8()?);
        let packed = r.read_bytes(len)?;
        // QuickChat is a phrase id with parameters, not a WordPack stream.
        if let Some(codec) = codec.filter(|_| effects & 0x8000 == 0) {
            let mut bytes = packed.to_vec();
            bytes.reverse();
            // RT4 method4350 substitutes Cabbage on dictionary errors. The
            // outer length has already been checked, preserving alignment.
            let text = codec
                .decode_wordpack(&bytes, MAX_PUBLIC_CHAT_CHARS)
                .unwrap_or_else(|_| "Cabbage".into());
            update.speech = Some(text.trim().to_owned());
        }
    }
    if flags & 0x1 != 0 {
        update.primary = Some(Hit {
            damage: r.read_smart()?,
            kind: r.read_u8_c()?,
        });
        update.health = Some(r.read_u8_s()?);
    }
    if flags & 0x8 != 0 {
        update.animation = Some(animation(r)?);
    }
    if flags & 0x4 != 0 {
        let len = usize::from(r.read_u8_c()?);
        update.appearance = Some(r.read_bytes(len)?.to_vec());
    }
    if flags & 0x2 != 0 {
        update.face_entity = Some(r.read_u16()? ^ 128);
    }
    if flags & 0x400 != 0 {
        update.movement = Some(ForcedMove {
            start: (r.read_u8_i()?, r.read_u8()?),
            end: (r.read_u8_c()?, r.read_u8()?),
            start_delay: r.read_u16_le()?,
            end_delay: r.read_u16_le()?,
            direction: r.read_u8_i()?,
        });
    }
    if flags & 0x20 != 0 {
        let mut text = message(r)?;
        if text.starts_with('~') {
            text.remove(0);
        }
        update.speech = Some(text);
        update.forced_speech = true;
    }
    if flags & 0x200 != 0 {
        update.secondary = Some(Hit {
            damage: r.read_smart()?,
            kind: r.read_u8_s()?,
        });
    }
    if flags & 0x800 != 0 {
        update.layers = layers(r, false)?;
    }
    if flags & 0x100 != 0 {
        update.spot = Some(spot(r.read_u16_le()?, r.read_u32_me()?));
    }
    if flags & 0x40 != 0 {
        update.face_location = Some((r.read_u16()?, r.read_u16_le()? ^ 128));
    }
    Ok(update)
}

/// NPCs use different flags, byte transforms and field order from players.
pub fn read_npc(r: &mut PacketReader<'_>) -> Result<Update, ProtocolError> {
    let flags = flags(r, 0x08)?;
    if flags & 0xfc00 != 0 {
        return Err(invalid("unknown NPC update mask"));
    }
    let mut update = Update::default();
    if flags & 0x40 != 0 {
        update.primary = Some(Hit {
            damage: u16::from(r.read_u8()?),
            kind: r.read_u8_i()?,
        });
        update.health = Some(r.read_u8_s()?);
    }
    if flags & 0x02 != 0 {
        update.secondary = Some(Hit {
            damage: u16::from(r.read_u8_i()?),
            kind: r.read_u8_s()?,
        });
    }
    if flags & 0x10 != 0 {
        update.animation = Some(animation(r)?);
    }
    if flags & 0x04 != 0 {
        update.face_entity = Some(r.read_u16()? ^ 128);
    }
    if flags & 0x80 != 0 {
        update.spot = Some(spot(r.read_u16()? ^ 128, r.read_u32_le()?));
    }
    if flags & 0x01 != 0 {
        update.npc_type = Some(r.read_u16_le()?);
    }
    if flags & 0x20 != 0 {
        update.speech = Some(message(r)?);
        update.forced_speech = true;
    }
    if flags & 0x100 != 0 {
        update.layers = layers(r, true)?;
    }
    if flags & 0x200 != 0 {
        update.face_location = Some((r.read_u16()? ^ 128, r.read_u16()?));
    }
    Ok(update)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chat_has_reversed_wordpack_and_forward_appearance() {
        let codec = Huffman::new(&[8; 256]).unwrap();
        let data = [0x84, 2, 11, 1, 4, 233, b'i', b'H', 3, 131, 2, 1, 0, 0];
        let mut r = PacketReader::new(&data);
        let update = read(&mut r, Some(&codec)).unwrap();
        assert_eq!(update.speech.as_deref(), Some("Hié"));
        assert_eq!(update.appearance, Some(vec![2, 1, 0]));
        assert_eq!(r.remaining(), 1);
        assert_eq!(read(&mut r, None).unwrap(), Update::default());
    }

    #[test]
    fn unavailable_chat_still_consumes_its_own_payload() {
        let codec = Huffman::new(&[8; 256]).unwrap();
        for (high, dictionary) in [(0x80, Some(&codec)), (0, None)] {
            let data = [0x84, 0, high, 0, 2, 1, 4, 129, 5];
            let mut r = PacketReader::new(&data);
            let update = read(&mut r, dictionary).unwrap();
            assert_eq!(update.speech, None);
            assert_eq!(update.appearance, Some(vec![5]));
            assert_eq!(r.remaining(), 0);
        }
        let mut r = PacketReader::new(&[0x80, 0, 0, 0, 1, 3]);
        let update = read(&mut r, Some(&codec)).unwrap();
        assert_eq!(update.speech.as_deref(), Some("Cabbage"));
    }

    #[test]
    fn combined_mask_handles_both_smart_widths_and_rejects_truncation() {
        let codec = Huffman::new(&[8; 256]).unwrap();
        let mut data = vec![0xff, 0x0f, 0, 0, 0, 2, b'A', 1];
        data.extend([0x80, 0xff, 128, 127, 0, 5, 0]); // first hit, animation
        data.extend([130, 7, 8, 0, 128]); // appearance, facing entity
        data.extend([255, 2, 131, 4, 5, 1, 6, 1, 249]); // movement
        data.extend([b'~', b'B', 128, 0, 127, 128]); // forced text, second hit
        data.push(254); // two layered sequences (g1neg)
        data.extend([1, 2, 133, 3, 4, 255, 255, 128, 0, 1]);
        data.extend([8, 1, 251, 255, 6, 7]); // spot animation
        data.extend([1, 2, 131, 4]); // facing coordinates
        for end in 0..data.len() {
            let mut r = PacketReader::new(&data[..end]);
            assert!(read(&mut r, Some(&codec)).is_err(), "prefix {end}");
        }
        let mut r = PacketReader::new(&data);
        let update = read(&mut r, Some(&codec)).unwrap();
        assert_eq!(update.appearance, Some(vec![7, 8]));
        assert_eq!(
            update.primary,
            Some(Hit {
                damage: 255,
                kind: 0
            })
        );
        assert_eq!(update.health, Some(1));
        assert_eq!(
            update.secondary,
            Some(Hit {
                damage: 127,
                kind: 0
            })
        );
        assert_eq!(
            update.animation,
            Some(Animation {
                id: Some(5),
                delay: 0
            })
        );
        assert_eq!(update.face_entity, Some(0));
        assert_eq!(
            update.movement,
            Some(ForcedMove {
                start: (1, 2),
                end: (3, 4),
                start_delay: 261,
                end_delay: 262,
                direction: 7,
            })
        );
        assert!(update.forced_speech);
        assert_eq!(
            update.layers,
            [
                Layer {
                    animation: Animation {
                        id: Some(0x201),
                        delay: 5
                    },
                    slots: 0x304
                },
                Layer {
                    animation: Animation { id: None, delay: 0 },
                    slots: 1
                },
            ]
        );
        assert_eq!(
            update.spot,
            Some(SpotAnimation {
                id: Some(264),
                height: -5,
                delay: 0x706
            })
        );
        assert_eq!(update.face_location, Some((0x102, 0x403)));
        assert_eq!(update.speech.as_deref(), Some("B€"));
        assert_eq!(r.remaining(), 0);
        assert!(read(&mut PacketReader::new(&[0x10, 0x10]), None).is_err());
    }

    #[test]
    fn npc_mask_uses_byte_hits_and_distinct_transforms_in_wire_order() {
        let data = [
            0xff, 3, // all NPC flags
            201, 254, 129, 251, 127, // hits and full health
            255, 255, 6, 255, 127, // cancel animation, clear target
            1, 130, 3, 4, 5, 6, // spot animation and timing
            8, 9, b'~', b'T', 128, 0, // type change and forced speech
            255, 3, 2, 125, 1, 2, // one sequence layer
            4, 133, 6, 7, // face coordinates
            0, // next actor
        ];
        for end in 0..data.len() - 1 {
            assert!(
                read_npc(&mut PacketReader::new(&data[..end])).is_err(),
                "prefix {end}"
            );
        }
        let mut r = PacketReader::new(&data);
        let update = read_npc(&mut r).unwrap();
        assert_eq!(
            update.primary,
            Some(Hit {
                damage: 201,
                kind: 2
            })
        );
        assert_eq!(update.health, Some(255));
        assert_eq!(update.secondary, Some(Hit { damage: 5, kind: 1 }));
        assert_eq!(update.animation, Some(Animation { id: None, delay: 6 }));
        assert_eq!(update.face_entity, Some(65535));
        assert_eq!(
            update.spot,
            Some(SpotAnimation {
                id: Some(258),
                height: 0x605,
                delay: 0x403
            })
        );
        assert_eq!(update.npc_type, Some(0x908));
        assert_eq!(update.speech.as_deref(), Some("~T€"));
        assert!(update.forced_speech);
        assert_eq!(
            update.layers,
            [Layer {
                animation: Animation {
                    id: Some(0x203),
                    delay: 3
                },
                slots: 0x102
            }]
        );
        assert_eq!(update.face_location, Some((0x405, 0x607)));
        assert_eq!(read_npc(&mut r).unwrap(), Update::default());
        assert_eq!(r.remaining(), 0);
        assert!(read_npc(&mut PacketReader::new(&[8, 4])).is_err());
    }
}
