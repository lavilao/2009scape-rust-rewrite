use super::*;
use rs2009_protocol::rt4::actions::{self, Target};
use std::collections::{BTreeMap, HashMap};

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
        zones.update(&w, scene, &mut out).unwrap();
        assert_eq!(out[0], actions::FULL);
        out.clear();
        zones.update(&w, scene, &mut out).unwrap();
        assert!(out.is_empty());
        let grain = crate::world::ITEM_GRAIN;
        let before = w.players["farmer"].count_item(grain);
        // Wheat 313 at (3215, 3236). A stale id must not trigger its action.
        interact(&mut w, "farmer", 254, &[143, 12, 1, 184, 12, 164]).unwrap();
        assert_eq!(w.players["farmer"].count_item(grain), before);
        interact(&mut w, "farmer", 254, &[143, 12, 1, 185, 12, 164]).unwrap();
        assert_eq!(w.players["farmer"].count_item(grain), before + 1);
        w.spawn_ground_item(grain, 1, tile);
        zones.update(&w, scene, &mut out).unwrap();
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
