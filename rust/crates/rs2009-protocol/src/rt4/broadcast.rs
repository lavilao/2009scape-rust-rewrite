//! Per-viewer player list for opcode 225. The wire order follows RT4-Client
//! 5f83213 Protocol.readPlayerInfoPacket and readExtendedPlayerInfo.

use super::{
    chat::{encode_cp1252, Huffman, MAX_PUBLIC_CHAT_CHARS},
    invalid,
    login::name37,
    scene::{appearance, Scene},
};
#[cfg(test)]
use crate::appearance::CharacterDesign;
use crate::{packets::NearbyPlayer, PacketWriter, ProtocolError};
use std::collections::BTreeMap;

#[derive(Debug)]
struct Tracked {
    id: u16,
    key: u64,
    x: u16,
    y: u16,
    plane: u8,
    look: Vec<u8>,
}

impl Tracked {
    fn new(id: u16, key: u64, p: &NearbyPlayer, look: Vec<u8>) -> Self {
        Self {
            id,
            key,
            x: p.x,
            y: p.y,
            plane: p.plane,
            look,
        }
    }
}

#[derive(Debug, Default)]
pub struct Broadcast {
    // Retained ids are implicit on the wire. Preserve their order even when
    // the server re-sorts its native snapshot by distance.
    previous: Vec<Tracked>,
}

impl Broadcast {
    /// A local-only mask between ticks. All already visible players must be
    /// retained in the bit section, even though their locations did not change.
    pub fn local_sequence(&self, id: u16, delay: u8) -> Vec<u8> {
        let mut w = PacketWriter::new();
        w.start_bit_access();
        w.write_bits(4, 3);
        w.write_bits(self.previous.len() as u32, 8);
        for _ in &self.previous {
            w.write_bits(0, 1);
        }
        w.write_bits(2047, 11);
        w.finish_bit_access();
        w.write_u8(8);
        w.write_u16(id);
        w.write_u8(delay);
        w.into_bytes()
    }

    pub fn encode(
        &mut self,
        scene: &Scene,
        moved: bool,
        local_look: Option<&[u8]>,
        nearby: &[NearbyPlayer],
        speech: Option<(&str, &str)>,
        codec: Option<&Huffman>,
    ) -> Result<Vec<u8>, ProtocolError> {
        self.encode_with_appearance(scene, moved, local_look, nearby, speech, codec, |p| {
            appearance(&p.name, p.design, 3)
        })
    }

    /// Supply the authoritative appearance without changing native snapshots.
    pub fn encode_with_appearance(
        &mut self,
        scene: &Scene,
        moved: bool,
        local_look: Option<&[u8]>,
        nearby: &[NearbyPlayer],
        speech: Option<(&str, &str)>,
        codec: Option<&Huffman>,
        appearance_for: impl Fn(&NearbyPlayer) -> Result<Vec<u8>, ProtocolError>,
    ) -> Result<Vec<u8>, ProtocolError> {
        let tile = scene.tile;
        let mut visible = BTreeMap::new();
        for p in nearby {
            if p.plane != tile.plane || p.x.abs_diff(tile.x) > 15 || p.y.abs_diff(tile.y) > 15 {
                continue;
            }
            if let Ok(key) = name37(&p.name) {
                visible.entry(key).or_insert((p, None));
            }
            if visible.len() == 255 {
                break;
            }
        }
        let speaker = speech.and_then(|(who, text)| {
            let key = if who.is_empty() { 0 } else { name37(who).ok()? };
            Some((key, text))
        });
        let line = |key| speaker.filter(|(id, _)| *id == key).map(|(_, text)| text);
        let mut masks = PacketWriter::new();
        let mut bits = PacketWriter::new();
        bits.start_bit_access();
        let local_mask = append_mask(&mut masks, local_look, line(0), codec)?;
        if moved {
            bits.write_bits(7, 3);
            bits.write_bits(tile.y.wrapping_sub(scene.origin.1).into(), 7);
            bits.write_bits(1, 1);
            bits.write_bits(tile.plane.into(), 2);
            bits.write_bits(local_mask as u32, 1);
            bits.write_bits(tile.x.wrapping_sub(scene.origin.0).into(), 7);
        } else if local_mask {
            bits.write_bits(4, 3);
        } else {
            bits.write_bits(0, 1);
        }

        let mut next = Vec::with_capacity(visible.len());
        let mut reserved = [false; 2047];
        bits.write_bits(self.previous.len() as u32, 8);
        for old in &self.previous {
            reserved[usize::from(old.id)] = true;
            let Some((p, _)) = visible.remove(&old.key) else {
                bits.write_bits(7, 3); // remove
                continue;
            };
            let dx = i32::from(p.x) - i32::from(old.x);
            let dy = i32::from(p.y) - i32::from(old.y);
            let distance = dx.abs().max(dy.abs());
            // Two observed tiles only determine both steps for a straight
            // run. Re-add teleports and ambiguous corners at their endpoint.
            if old.plane != p.plane
                || distance > 2
                || (distance == 2 && (dx.abs() == 1 || dy.abs() == 1))
            {
                visible.insert(old.key, (p, Some(old.id)));
                bits.write_bits(7, 3);
                continue;
            }
            let look = appearance_for(p)?;
            let mask = append_mask(
                &mut masks,
                (look != old.look).then_some(look.as_slice()),
                line(old.key),
                codec,
            )?;
            if distance == 0 {
                if mask {
                    bits.write_bits(4, 3);
                } else {
                    bits.write_bits(0, 1);
                }
            } else {
                // NW, N, NE, W, E, SW, S, SE as in PathingEntity.move.
                let square = (1 - dy.signum()) * 3 + dx.signum() + 1;
                let direction = (square - i32::from(square > 4)) as u32;
                if distance == 2 {
                    bits.write_bits(13, 4); // type 2, running
                    bits.write_bits(direction, 3);
                } else {
                    bits.write_bits(5, 3); // type 1, walking
                }
                bits.write_bits(direction, 3);
                bits.write_bits(mask as u32, 1);
            }
            next.push(Tracked::new(old.id, old.key, p, look));
        }

        // 1 is the local server index. 2047 terminates the addition list.
        // Keep departed slots reserved through the end of this frame.
        let mut free = (2u16..2047).filter(|&i| !reserved[usize::from(i)]);
        for (key, (p, previous_id)) in visible {
            let id = previous_id
                .or_else(|| free.next())
                .ok_or_else(|| invalid("no RT4 player index"))?;
            bits.write_bits(id.into(), 11);
            bits.write_bits(1, 1); // always refresh cached appearance on addition
            bits.write_bits(p.x.wrapping_sub(tile.x).into(), 5);
            bits.write_bits(6, 3);
            bits.write_bits(1, 1); // teleport
            bits.write_bits(p.y.wrapping_sub(tile.y).into(), 5);
            let look = appearance_for(p)?;
            append_mask(&mut masks, Some(&look), line(key), codec)?;
            next.push(Tracked::new(id, key, p, look));
        }
        if !masks.is_empty() {
            bits.write_bits(2047, 11);
        }
        bits.finish_bit_access();
        bits.write_bytes(masks.as_bytes());
        self.previous = next;
        Ok(bits.into_bytes())
    }
}

fn append_mask(
    out: &mut PacketWriter,
    look: Option<&[u8]>,
    speech: Option<&str>,
    codec: Option<&Huffman>,
) -> Result<bool, ProtocolError> {
    let mut flags = if look.is_some() { 4 } else { 0 };
    if let Some(text) = speech {
        if text.trim().is_empty()
            || text.chars().count() > MAX_PUBLIC_CHAT_CHARS
            || text.chars().any(char::is_control)
        {
            return Err(invalid("invalid RT4 speech"));
        }
        // The Java reader handles compressed chat before appearance and
        // ignores it for actors without a name. Forced text follows the look.
        if let Some(codec) = codec.filter(|_| look.is_none()) {
            if let Ok(mut packed) = codec.encode_wordpack(text) {
                if let Ok(len) = u8::try_from(packed.len()) {
                    out.write_bytes(&[0x80, 0, 0, 0, len]); // no effects, ordinary rights
                    packed.reverse();
                    out.write_bytes(&packed);
                    return Ok(true);
                }
            }
        }
        flags |= 0x20;
    }
    if flags == 0 {
        return Ok(false);
    }
    out.write_u8(flags);
    if let Some(bytes) = look {
        let len = u8::try_from(bytes.len()).map_err(|_| invalid("RT4 appearance length"))?;
        out.write_u8_c(len);
        out.write_bytes(bytes);
    }
    if let Some(text) = speech {
        out.write_u8(b'~');
        for ch in text.chars() {
            out.write_u8(encode_cp1252(ch));
        }
        out.write_u8(0);
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rt4::{look, masks, scene::Tile};
    use crate::PacketReader;

    fn scene() -> Scene {
        Scene::new(Tile {
            x: 3222,
            y: 3218,
            plane: 0,
        })
    }

    fn player(name: &str) -> NearbyPlayer {
        NearbyPlayer {
            name: name.into(),
            x: 3220,
            y: 3221,
            plane: 0,
            design: CharacterDesign::default(),
        }
    }

    #[test]
    fn authoritative_combat_appearance_refreshes_a_stationary_remote_once() {
        let mut writer = Broadcast::default();
        let scene = scene();
        let players = [player("bob")];
        let encode = |writer: &mut Broadcast, levels| {
            writer
                .encode_with_appearance(&scene, false, None, &players, None, None, |p| {
                    crate::rt4::scene::appearance_with_combat(&p.name, p.design, levels)
                })
                .unwrap()
        };
        let initial = encode(&mut writer, (126, 138));
        let expected =
            crate::rt4::scene::appearance_with_combat("bob", players[0].design, (126, 138))
                .unwrap();
        assert!(initial.ends_with(&expected));
        let frame = encode(&mut writer, (138, 138));
        let mut r = PacketReader::new(&frame);
        r.start_bit_access();
        assert_eq!(r.read_bits(1).unwrap(), 0);
        assert_eq!(r.read_bits(8).unwrap(), 1);
        assert_eq!(r.read_bits(3).unwrap(), 4);
        assert_eq!(r.read_bits(11).unwrap(), 2047);
        let start = frame.len() - r.available_bits() / 8;
        let mut r = PacketReader::new(&frame[start..]);
        let update = masks::read(&mut r, None).unwrap();
        let look = update.appearance.unwrap();
        assert_eq!(&look[look.len() - 4..], &[138, 138, 255, 0]);
        assert_eq!(r.remaining(), 0);
        let frame = encode(&mut writer, (138, 138));
        let mut r = PacketReader::new(&frame);
        r.start_bit_access();
        assert_eq!(r.read_bits(1).unwrap(), 0);
        assert_eq!(r.read_bits(8).unwrap(), 1);
        assert_eq!(r.read_bits(1).unwrap(), 0);
        let start = frame.len() - r.available_bits() / 8;
        let r = PacketReader::new(&frame[start..]);
        assert_eq!(r.remaining(), 0);
        assert_eq!(
            crate::packets::decode_nearby(&crate::packets::encode_nearby(&players)[1..]).unwrap(),
            players
        );
    }

    #[test]
    fn local_sequence_keeps_existing_players_and_can_be_cancelled() {
        let mut view = Broadcast::default();
        let mut scene = scene();
        let mut reader = crate::rt4::players::Players::default();
        let arrival = view
            .encode(&scene, false, None, &[player("Bob")], None, None)
            .unwrap();
        let original = reader.update(&mut scene, &arrival, None).unwrap();
        assert_eq!(original.nearby.len(), 1);
        for id in [879, u16::MAX] {
            let data = view.local_sequence(id, 2);
            let updated = reader.update(&mut scene, &data, None).unwrap();
            assert_eq!(updated.nearby, original.nearby);
            let animation = updated.local_animation.unwrap();
            assert_eq!(animation.delay, 2);
            assert_eq!(animation.id, (id != u16::MAX).then_some(id));
        }
    }

    #[test]
    fn self_only_keeps_legacy_frames_and_supports_forced_speech() {
        let mut out = Broadcast::default();
        let s = scene();
        let look = appearance("alice", CharacterDesign::default(), 3).unwrap();
        for (moved, body) in [(true, Some(look.as_slice())), (true, None)] {
            let bytes = out.encode(&s, moved, body, &[], None, None).unwrap();
            assert_eq!(bytes, s.player(body));
        }
        assert_eq!(
            out.encode(&s, false, None, &[], None, None).unwrap(),
            [0, 0]
        );
        let frame = out
            .encode(&s, false, None, &[], Some(("", "café")), None)
            .unwrap();
        // Self mask, zero retained, 2047 terminator and byte alignment.
        assert_eq!(&frame[..3], &[0x80, 0x1f, 0xfc]);
        assert_eq!(&frame[3..], &[32, b'~', b'c', b'a', b'f', 233, 0]);
    }

    #[test]
    fn local_appearance_matches_independent_java_source_frames() {
        let fixtures = include_str!("../../tests/fixtures/local-appearance530-reference.hex");
        assert_eq!(fixtures.lines().count(), 3);
        for row in fixtures.lines() {
            let (name, hex) = row.split_once(' ').unwrap();
            let expected = hex
                .as_bytes()
                .chunks_exact(2)
                .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
                .collect::<Vec<_>>();
            let mut design = CharacterDesign::default();
            let moved = name == "login-default";
            if !moved {
                design.styles[0] = 1;
            }
            if name == "stationary-color" {
                design.colors[0] = 20;
            }
            let body = appearance("alice", design, 3).unwrap();
            let mut writer = Broadcast::default();
            let frame = writer
                .encode(&scene(), moved, Some(&body), &[], None, None)
                .unwrap();
            assert_eq!(frame, expected, "{name}");
            let mut reader = crate::rt4::players::Players::default();
            let mut client_scene = scene();
            let update = reader.update(&mut client_scene, &frame, None).unwrap();
            assert_eq!(update.local, Some(design));
            for end in 0..frame.len() {
                let mut reader = crate::rt4::players::Players::default();
                assert!(
                    reader.update(&mut scene(), &frame[..end], None).is_err(),
                    "{name} prefix {end}"
                );
            }
        }
    }

    #[test]
    fn stationary_appearance_uses_source_mask_update_without_teleport() {
        let mut out = Broadcast::default();
        let mut scene = scene();
        let original = scene;
        let mut design = CharacterDesign::default();
        design.styles[0] = 1;
        let look = appearance("alice", design, 3).unwrap();
        let bytes = out
            .encode(&scene, false, Some(&look), &[], None, None)
            .unwrap();
        // PlayerRenderer.renderLocalPlayer writes updating=1, kind=0.
        // Zero retained players and the 2047 terminator complete these bits.
        assert_eq!(&bytes[..3], &[0x80, 0x1f, 0xfc]);
        assert_eq!(bytes[3], 4);
        assert_eq!(bytes[4], (look.len() as u8).wrapping_add(128));
        assert_eq!(&bytes[5..], &look);
        let mut reader = crate::rt4::players::Players::default();
        let update = reader.update(&mut scene, &bytes, None).unwrap();
        assert_eq!(update.local, Some(design));
        assert_eq!(scene.tile, original.tile);
        assert!(update.local_animation.is_none());
    }

    #[test]
    fn arrival_uses_look_then_forced_text_and_walking_uses_wordpack() {
        let mut out = Broadcast::default();
        let codec = Huffman::new(&[8; 256]).unwrap();
        let mut players = [player("bob")];
        players[0].design.gender = 1;
        let speech = Some(("bob", "hi"));
        let frame = out
            .encode(&scene(), false, None, &players, speech, Some(&codec))
            .unwrap();
        let mut r = PacketReader::new(&frame);
        r.start_bit_access();
        assert_eq!(r.read_bits(9).unwrap(), 0);
        assert_eq!(r.read_bits(11).unwrap(), 2);
        assert_eq!(r.read_bits(1).unwrap(), 1);
        assert_eq!(r.read_bits(5).unwrap(), 30); // dx = -2
        assert_eq!(r.read_bits(3).unwrap(), 6);
        assert_eq!(r.read_bits(1).unwrap(), 1);
        assert_eq!(r.read_bits(5).unwrap(), 3);
        assert_eq!(r.read_bits(11).unwrap(), 2047);
        assert_eq!(frame[6], 0x24);
        let mut masks = PacketReader::new(&frame[6..]);
        let update = masks::read(&mut masks, Some(&codec)).unwrap();
        assert_eq!(masks.remaining(), 0);
        assert_eq!(update.speech.as_deref(), Some("hi"));
        let actor = look::decode(&update.appearance.unwrap()).unwrap();
        assert_eq!(actor, ("bob".into(), players[0].design));

        players[0].x += 1;
        let walk = out
            .encode(&scene(), false, None, &players, speech, Some(&codec))
            .unwrap();
        let mut r = PacketReader::new(&walk);
        r.start_bit_access();
        assert_eq!(r.read_bits(9).unwrap(), 1);
        assert_eq!(r.read_bits(3).unwrap(), 5);
        assert_eq!(r.read_bits(3).unwrap(), 4); // east
        assert_eq!(r.read_bits(1).unwrap(), 1);
        assert_eq!(r.read_bits(11).unwrap(), 2047);
        assert_eq!(&walk[4..], &[128, 0, 0, 0, 3, b'i', b'h', 2]);
    }

    #[test]
    fn stable_list_retains_order_runs_and_removes_departures() {
        let mut out = Broadcast::default();
        let mut players = [player("alice"), player("bob")];
        out.encode(&scene(), false, None, &players, None, None)
            .unwrap();
        let first = out.previous[0].id;
        players.reverse();
        assert_eq!(out.previous[0].key, name37("bob").unwrap());
        players[0].y -= 2;
        players[1].plane = 1;
        let frame = out
            .encode(&scene(), false, None, &players, None, None)
            .unwrap();
        let mut r = PacketReader::new(&frame);
        r.start_bit_access();
        assert_eq!(r.read_bits(9).unwrap(), 2);
        assert_eq!(r.read_bits(4).unwrap(), 13);
        assert_eq!(r.read_bits(3).unwrap(), 6);
        assert_eq!(r.read_bits(3).unwrap(), 6);
        assert_eq!(r.read_bits(1).unwrap(), 0);
        assert_eq!(r.read_bits(3).unwrap(), 7);
        assert_eq!(out.previous.len(), 1);
        players[0].x += 6;
        out.encode(&scene(), false, None, &players, None, None)
            .unwrap();
        assert_eq!(out.previous[0].id, first);
        assert_eq!(out.previous[0].x, players[0].x);
    }

    #[test]
    fn bounded_list_excludes_invalid_duplicate_and_distant_players() {
        let mut out = Broadcast::default();
        let mut players = vec![player("bad!"), player("far"), player("different")];
        players[1].x = scene().tile.x + 16;
        players[2].plane = 1;
        players.extend([player("Bob"), player("bob")]);
        players.extend((0..300).map(|n| player(&format!("p{n}"))));
        out.encode(&scene(), false, None, &players, None, None)
            .unwrap();
        assert_eq!(out.previous.len(), 255);
        let mut ids = std::collections::BTreeSet::new();
        let mut keys = std::collections::BTreeSet::new();
        for p in &out.previous {
            assert!(keys.insert(p.key));
            assert!((2..2047).contains(&p.id) && ids.insert(p.id));
        }
        assert!(keys.contains(&name37("bob").unwrap()));
        assert!(!keys.contains(&name37("far").unwrap()));
        assert!(!keys.contains(&name37("different").unwrap()));
        let invalid = Some(("", "bad\0text"));
        assert!(out
            .encode(&scene(), false, None, &[], invalid, None)
            .is_err());
        assert_eq!(out.previous.len(), 255);
    }
}
