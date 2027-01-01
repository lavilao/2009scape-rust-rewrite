use super::*;
use rs2009_protocol::rt4::actions::{self, Target};
use std::collections::{BTreeMap, HashMap};

/// AudioPacket.write and UpdateAreaPosition.getBuffer at 2009Scape 88f3482.
/// Chunk-relative audio is transient and must never enter the scenery snapshot.
pub(super) fn sound(
    scene: Scene,
    effect: packets::PositionalEffect,
    out: &mut Vec<u8>,
) -> io::Result<bool> {
    if packets::PositionalEffect::decode(&effect.frame()[1..]).is_none()
        || effect.delay > u16::from(u8::MAX)
        || effect.plane != scene.tile.plane
    {
        return Ok(false);
    }
    let x = effect.x.wrapping_sub(scene.origin.0);
    let y = effect.y.wrapping_sub(scene.origin.1);
    if x >= 104 || y >= 104 {
        return Ok(false);
    }
    let (x, y) = (x as u8, y as u8);
    let [hi, lo] = effect.sound.to_be_bytes();
    let mut encoded = Vec::new();
    send(
        &mut encoded,
        actions::PARTIAL,
        &[(x & !7).wrapping_neg(), y & !7],
    )?;
    send(
        &mut encoded,
        97,
        &[
            ((x & 7) << 4) | (y & 7),
            hi,
            lo,
            (effect.radius << 4) | effect.repeats,
            effect.delay as u8,
        ],
    )?;
    out.extend(encoded);
    Ok(true)
}

#[derive(Default)]
pub(super) struct Zones {
    shapes: HashMap<(u16, u16, u16), u8>,
    snapshot: BTreeMap<(u8, u8), Vec<u8>>,
}

impl Zones {
    pub(super) fn rebuild(&mut self, scene: Scene, cache: Option<&DiskCache>) {
        self.shapes.clear();
        self.snapshot.clear();
        if let Some(cache) = cache {
            actions::placements(scene, cache, |t, loc| {
                self.shapes
                    .insert((t.x, t.y, t.id), loc.loc_type << 2 | loc.rotation);
            });
        }
    }

    /// Refresh changed 8x8 chunks only. FULL clears old stacks before the
    /// enclosed records, including duplicate item ids sharing one tile.
    pub(super) fn update(
        &mut self,
        w: &WorldState,
        name: &str,
        scene: Scene,
        out: &mut Vec<u8>,
    ) -> io::Result<()> {
        let mut chunks = BTreeMap::<(u8, u8), Vec<u8>>::new();
        let mut add = |x: u16, y: u16, plane: u8, mut record: [u8; 6], n: usize| {
            let dx = x.wrapping_sub(scene.origin.0);
            let dy = y.wrapping_sub(scene.origin.1);
            if plane != scene.tile.plane || dx >= 104 || dy >= 104 {
                return;
            }
            let (cx, cy) = (dx as u8 & !7, dy as u8 & !7);
            let batch = chunks.entry((cx, cy)).or_default();
            let pos = ((dx as u8 & 7) << 4) | (dy as u8 & 7);
            record[n - 3] = pos;
            batch.extend_from_slice(&record[..n]);
        };
        for o in &w.objects {
            let p = o.position;
            let mut shape = self
                .shapes
                .get(&(p.x, p.y, o.obj_id))
                .copied()
                .unwrap_or(10 << 2);
            if let Some(door) = w
                .doors
                .get(&(p.x, p.y, p.plane))
                .filter(|d| d.obj_id == o.obj_id)
            {
                shape = door.loc_type << 2 | ((door.rotation + u8::from(door.open)) & 3);
            }
            let id = match o.obj_id {
                1276 | 1278 if !o.ready() => 1342,
                id => id,
            };
            let [hi, lo] = (id ^ 128).to_be_bytes();
            add(
                p.x,
                p.y,
                p.plane,
                [179, shape.wrapping_add(128), 0, hi, lo, 0],
                5,
            );
        }
        for item in &w.ground_items {
            let p = item.position;
            let [lo, hi] = item.item_id.to_le_bytes();
            let [a, b] = ((item.amount.min(65535) as u16) ^ 128).to_be_bytes();
            add(p.x, p.y, p.plane, [33, lo, hi, 0, a, b], 6);
        }
        // Personal quest loot must only enter the authenticated owner's snapshot.
        if let Some((pos, until)) = w.players.get(name).and_then(|p| {
            (p.quests.get(&32) == Some(&20))
                .then_some(p.crest_trial.drop)
                .flatten()
        }) {
            if until > w.tick_count {
                let [lo, hi] = 781u16.to_le_bytes();
                let [a, b] = (1u16 ^ 128).to_be_bytes();
                add(pos.x, pos.y, pos.plane, [33, lo, hi, 0, a, b], 6);
            }
        }
        for &(x, y) in self.snapshot.keys() {
            if !chunks.contains_key(&(x, y)) {
                send(out, actions::FULL, &[x, y.wrapping_neg()])?;
            }
        }
        for (&(x, y), records) in &chunks {
            if self.snapshot.get(&(x, y)) == Some(records) {
                continue;
            }
            send(out, actions::FULL, &[x, y.wrapping_neg()])?;
            let mut data = vec![y.wrapping_add(128), 128 - x];
            data.extend_from_slice(records);
            send(out, actions::ENCLOSED, &data)?;
        }
        self.snapshot = chunks;
        Ok(())
    }
}

pub(super) fn interact(
    w: &mut WorldState,
    name: &str,
    op: u8,
    data: &[u8],
) -> Result<(), NetError> {
    let Target { x, y, id } = Target::decode(op, data)?;
    if op == actions::TAKE {
        w.pickup_item(name, x, y, id);
    } else if let Some(p) = w.players.get(name) {
        let plane = p.position.plane;
        let object = w.objects.iter().find(|o| {
            o.position.x == x && o.position.y == y && o.position.plane == plane && o.ready()
        });
        if object.is_some_and(|o| o.obj_id == id) {
            w.object_action(name, x, y);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positional_sound_matches_original_chunk_and_sound_packets() {
        let scene = Scene::new(Tile {
            x: 3200,
            y: 3200,
            plane: 2,
        });
        let effect = packets::PositionalEffect {
            sound: 0x1234,
            x: 3203,
            y: 3205,
            plane: 2,
            radius: 8,
            repeats: 1,
            delay: 20,
        };
        let mut out = vec![];
        assert!(sound(scene, effect, &mut out).unwrap());
        assert_eq!(out, [26, 208, 48, 97, 0x35, 0x12, 0x34, 0x81, 20]);
        let (origin, changes) = actions::changes(actions::PARTIAL, &out[1..3], (0, 0), 0).unwrap();
        assert_eq!(origin, (48, 48));
        assert!(changes.is_empty());
        let (_, changes) = actions::changes(97, &out[4..], origin, 0).unwrap();
        assert_eq!(
            changes,
            [actions::Change::Sound {
                pos: 0x35,
                id: 0x1234,
                radius: 8,
                repeats: 1,
                delay: 20
            }]
        );
        out.clear();
        assert!(sound(
            scene,
            packets::PositionalEffect {
                delay: 0,
                repeats: 7,
                radius: 15,
                ..effect
            },
            &mut out
        )
        .unwrap());
        assert_eq!(&out[7..], &[0xf7, 0]);
    }

    #[test]
    fn positional_sound_rejects_lossy_values_and_wrong_scene_atomically() {
        let scene = Scene::new(Tile {
            x: 3200,
            y: 3200,
            plane: 0,
        });
        let effect = packets::PositionalEffect {
            sound: 511,
            x: 3200,
            y: 3200,
            plane: 0,
            radius: 8,
            repeats: 1,
            delay: 0,
        };
        for invalid in [
            packets::PositionalEffect {
                sound: u16::MAX,
                ..effect
            },
            packets::PositionalEffect {
                radius: 0,
                ..effect
            },
            packets::PositionalEffect {
                radius: 16,
                ..effect
            },
            packets::PositionalEffect {
                repeats: 0,
                ..effect
            },
            packets::PositionalEffect {
                repeats: 8,
                ..effect
            },
            packets::PositionalEffect {
                delay: 256,
                ..effect
            },
            packets::PositionalEffect { plane: 1, ..effect },
            packets::PositionalEffect {
                x: scene.origin.0 - 1,
                ..effect
            },
            packets::PositionalEffect {
                y: scene.origin.1 + 104,
                ..effect
            },
        ] {
            let mut out = vec![99];
            assert!(!sound(scene, invalid, &mut out).unwrap());
            assert_eq!(out, [99]);
        }
    }

    #[test]
    fn personal_crest_is_visible_only_to_owner_and_clears_after_pickup() {
        let mut w = WorldState::new(Default::default(), rs2009_db::Db::open_in_memory().unwrap());
        w.login_player("crestowner", "pw").unwrap();
        w.login_player("crestother", "pw").unwrap();
        w.objects.clear();
        w.ground_items.clear();
        let pos = crate::world::p(3200, 3200);
        for name in ["crestowner", "crestother"] {
            w.players.get_mut(name).unwrap().position = pos;
        }
        let p = w.players.get_mut("crestowner").unwrap();
        p.quests.insert(32, 20);
        p.crest_trial.drop = Some((pos, 500));
        let scene = Scene::new(Tile {
            x: pos.x,
            y: pos.y,
            plane: pos.plane,
        });
        let mut own = Zones::default();
        let mut other = Zones::default();
        let mut out = Vec::new();
        own.update(&w, "crestowner", scene, &mut out).unwrap();
        assert!(!out.is_empty());
        out.clear();
        other.update(&w, "crestother", scene, &mut out).unwrap();
        assert!(out.is_empty());
        let (op, data) = Target {
            x: pos.x,
            y: pos.y,
            id: 781,
        }
        .encode(actions::TAKE)
        .unwrap();
        interact(&mut w, "crestother", op, &data).unwrap();
        assert_eq!(w.players["crestother"].count_item(781), 0);
        interact(&mut w, "crestowner", op, &data).unwrap();
        assert_eq!(w.players["crestowner"].count_item(781), 1);
        own.update(&w, "crestowner", scene, &mut out).unwrap();
        assert_eq!(out[0], actions::FULL);
        assert_eq!(out.len(), 3);
    }

    #[test]
    fn zone_refresh_and_authenticated_interactions() {
        let mut w = WorldState::new(
            rs2009_config::WorldProps::default(),
            rs2009_db::Db::open_in_memory().unwrap(),
        );
        w.login_player("farmer", "pw").unwrap();
        let tile = crate::world::p(3215, 3236);
        w.players.get_mut("farmer").unwrap().position = tile;
        let scene = Scene::new(Tile {
            x: tile.x,
            y: tile.y,
            plane: 0,
        });
        let mut zones = Zones::default();
        let mut out = Vec::new();
        zones.update(&w, "farmer", scene, &mut out).unwrap();
        assert_eq!(out[0], actions::FULL);
        out.clear();
        zones.update(&w, "farmer", scene, &mut out).unwrap();
        assert!(out.is_empty());
        let grain = crate::world::ITEM_GRAIN;
        let before = w.players["farmer"].count_item(grain);
        // Wheat 313 at (3215, 3236). A stale id must not trigger its action.
        interact(&mut w, "farmer", 254, &[143, 12, 1, 184, 12, 164]).unwrap();
        assert_eq!(w.players["farmer"].count_item(grain), before);
        interact(&mut w, "farmer", 254, &[143, 12, 1, 185, 12, 164]).unwrap();
        assert_eq!(w.players["farmer"].count_item(grain), before + 1);
        w.spawn_ground_item(grain, 1, tile);
        zones.update(&w, "farmer", scene, &mut out).unwrap();
        assert!(!out.is_empty());
        let target = Target {
            x: tile.x,
            y: tile.y,
            id: grain,
        };
        let (op, data) = target.encode(actions::TAKE).unwrap();
        interact(&mut w, "farmer", op, &data).unwrap();
        assert_eq!(w.players["farmer"].count_item(grain), before + 2);
    }
}
