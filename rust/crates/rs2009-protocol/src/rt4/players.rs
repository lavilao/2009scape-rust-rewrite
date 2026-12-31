//! PlayerInfo (225), following RT4 Protocol.readPlayerInfoPacket at 5f83213.
//! A malformed frame must leave the previous list and scene intact.
use super::{
    chat::Huffman,
    invalid, look, masks,
    scene::{step, Scene, Tile},
};
use crate::{appearance::CharacterDesign, packets::NearbyPlayer, PacketReader, ProtocolError};
use std::collections::{HashMap, HashSet};

const SELF: u16 = 2047;

#[derive(Default)]
pub struct Players {
    active: Vec<(u16, Tile)>,
    looks: HashMap<u16, (String, CharacterDesign)>,
}

#[derive(Default)]
pub struct Changes {
    pub local_animation: Option<masks::Animation>,
    pub animations: Vec<(String, masks::Animation)>,
    pub local: Option<CharacterDesign>,
    pub nearby: Vec<NearbyPlayer>,
    /// The local speaker has an empty name, as in the native transport.
    pub speech: Vec<(String, String)>,
}

impl Players {
    pub fn update(
        &mut self,
        scene: &mut Scene,
        data: &[u8],
        codec: Option<&Huffman>,
    ) -> Result<Changes, ProtocolError> {
        let mut next = *scene;
        let mut r = PacketReader::new(data);
        r.start_bit_access();
        let mut extended = Vec::new();
        if next.read_self(&mut r)? {
            extended.push(SELF);
        }
        let count = r.read_bits(8)? as usize;
        let mut active = Vec::with_capacity(count);
        let mut seen = HashSet::new();
        for &(id, mut tile) in self
            .active
            .get(..count)
            .ok_or_else(|| invalid("player count"))?
        {
            tile.plane = next.tile.plane;
            if r.read_bits(1)? != 0 {
                let kind = r.read_bits(2)?;
                if kind == 3 {
                    continue;
                }
                if kind != 0 {
                    let running = kind == 2 && r.read_bits(1)? != 0;
                    step(&mut tile, &mut r)?;
                    if running {
                        step(&mut tile, &mut r)?;
                    }
                }
                if kind == 0 || r.read_bits(1)? != 0 {
                    extended.push(id);
                }
            }
            active.push((id, tile));
            seen.insert(id);
        }
        while r.available_bits() >= 11 {
            let id = r.read_bits(11)? as u16;
            if id == SELF {
                break;
            }
            if !seen.insert(id) || active.len() == 255 {
                return Err(invalid("invalid player list"));
            }
            if r.read_bits(1)? != 0 {
                extended.push(id);
            }
            let offset = |n: u32| if n >= 16 { n as i16 - 32 } else { n as i16 };
            let dx = offset(r.read_bits(5)?);
            r.read_bits(4)?; // heading and teleport bit
            let dy = offset(r.read_bits(5)?);
            active.push((
                id,
                Tile {
                    x: next
                        .tile
                        .x
                        .checked_add_signed(dx)
                        .ok_or_else(|| invalid("player x"))?,
                    y: next
                        .tile
                        .y
                        .checked_add_signed(dy)
                        .ok_or_else(|| invalid("player y"))?,
                    plane: next.tile.plane,
                },
            ));
        }
        let start = data.len() - r.available_bits() / 8;
        let mut bytes = PacketReader::new(&data[start..]);
        let mut changes = Changes::default();
        let mut looks = HashMap::new();
        for id in extended {
            let update = masks::read(&mut bytes, codec)?;
            if let Some(body) = update.appearance {
                let appearance = look::decode(&body)?;
                if id == SELF {
                    changes.local = Some(appearance.1);
                }
                looks.insert(id, appearance);
            }
            if id == SELF {
                changes.local_animation = update.animation;
            } else if let Some(animation) = update.animation {
                if let Some((name, _)) = looks.get(&id).or_else(|| self.looks.get(&id)) {
                    changes.animations.push((name.clone(), animation));
                }
            }
            if let Some(text) = update.speech {
                if id == SELF {
                    changes.speech.push((String::new(), text));
                } else if let Some((name, _)) = looks.get(&id).or_else(|| self.looks.get(&id)) {
                    changes.speech.push((name.clone(), text));
                }
            }
        }
        if bytes.remaining() != 0 {
            return Err(invalid("trailing player data"));
        }
        self.looks.extend(looks);
        changes.nearby = active
            .iter()
            .filter_map(|(id, t)| {
                let (name, design) = self.looks.get(id)?;
                Some(NearbyPlayer {
                    name: name.clone(),
                    x: t.x,
                    y: t.y,
                    plane: t.plane,
                    design: *design,
                })
            })
            .collect();
        self.active = active;
        *scene = next;
        Ok(changes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rt4::{broadcast::Broadcast, scene::appearance};
    use crate::PacketWriter;

    #[test]
    fn remote_sequences_use_same_frame_appearance_and_commit_atomically() {
        let mut scene = Scene::new(Tile {
            x: 3222,
            y: 3218,
            plane: 0,
        });
        let mut players = Players::default();
        let look = appearance("bob", CharacterDesign::default(), 3).unwrap();
        let mut writer = PacketWriter::new();
        writer.start_bit_access();
        writer.write_bits(0, 1); // local unchanged
        writer.write_bits(0, 8); // no retained players
        writer.write_bits(7, 11);
        writer.write_bits(1, 1); // new player's mask
        writer.write_bits(1, 5);
        writer.write_bits(0, 4);
        writer.write_bits(0, 5);
        writer.write_bits(2047, 11);
        writer.finish_bit_access();
        writer.write_u8(12); // sequence followed by appearance
        writer.write_u16(879);
        writer.write_u8(12);
        writer.write_u8_c(look.len() as u8);
        writer.write_bytes(&look);
        let mut frame = writer.into_bytes();
        frame.push(0);
        assert!(players.update(&mut scene, &frame, None).is_err());
        assert!(players.active.is_empty() && players.looks.is_empty());
        frame.pop();
        let update = players.update(&mut scene, &frame, None).unwrap();
        assert_eq!(
            update.animations,
            [(
                String::from("bob"),
                masks::Animation {
                    id: Some(879),
                    delay: 12
                }
            )]
        );
        assert_eq!(update.nearby.len(), 1);
        assert!(update.local_animation.is_none());

        let mut writer = PacketWriter::new();
        writer.start_bit_access();
        writer.write_bits(0, 1);
        writer.write_bits(1, 8);
        writer.write_bits(1, 1);
        writer.write_bits(0, 2);
        writer.write_bits(2047, 11);
        writer.finish_bit_access();
        writer.write_u8(8);
        writer.write_u16(u16::MAX);
        writer.write_u8(0);
        let update = players
            .update(&mut scene, &writer.into_bytes(), None)
            .unwrap();
        assert_eq!(
            update.animations,
            [(String::from("bob"), masks::Animation { id: None, delay: 0 })]
        );
    }

    #[test]
    fn player_list_tracks_design_speech_and_departure() {
        let codec = Huffman::new(&[8; 256]).unwrap();
        let mut scene = Scene::new(Tile {
            x: 3222,
            y: 3218,
            plane: 0,
        });
        let mut players = Players::default();
        let mut sender = Broadcast::default();
        let local = CharacterDesign {
            gender: 1,
            ..Default::default()
        };
        let look = appearance("alice", local, 3).unwrap();
        let mut other = NearbyPlayer {
            name: "bob".into(),
            x: 3219,
            y: 3221,
            plane: 0,
            design: CharacterDesign::default(),
        };
        let initial = sender
            .encode(
                &scene,
                true,
                Some(&look),
                &[other.clone()],
                None,
                Some(&codec),
            )
            .unwrap();
        let change = players.update(&mut scene, &initial, Some(&codec)).unwrap();
        assert_eq!(change.local, Some(local));
        assert_eq!(change.nearby, [other.clone()]);
        other.x += 1;
        let frame = sender
            .encode(
                &scene,
                false,
                None,
                &[other.clone()],
                Some(("bob", "hello")),
                Some(&codec),
            )
            .unwrap();
        let before = scene.tile;
        assert!(players
            .update(&mut scene, &frame[..frame.len() - 1], Some(&codec))
            .is_err());
        assert_eq!(scene.tile, before);
        let change = players.update(&mut scene, &frame, Some(&codec)).unwrap();
        assert_eq!(change.nearby, [other]);
        assert_eq!(
            change.speech,
            [(String::from("bob"), String::from("hello"))]
        );
        let frame = sender.encode(&scene, false, None, &[], None, None).unwrap();
        assert!(players
            .update(&mut scene, &frame, None)
            .unwrap()
            .nearby
            .is_empty());
        assert!(players.update(&mut scene, &[0, 128], None).is_err());
    }
}
