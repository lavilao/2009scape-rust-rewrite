use super::*;
use rs2009_protocol::{
    packets::{GroundItemView, ObjectView},
    rt4::actions::{self, Change, Target},
};

#[derive(Default)]
pub(super) struct Zones {
    pub(super) cache: Option<DiskCache>,
    pub(super) self_id: u16,
    origin: (u8, u8),
    objects: Vec<ObjectView>,
    base: Vec<ObjectView>,
    ground: Vec<GroundItemView>,
}

impl Zones {
    pub(super) fn rebuild(&mut self, scene: Scene) -> [SessionEvent; 2] {
        self.origin = (0, 0);
        self.ground.clear();
        self.base.clear();
        if let Some(cache) = &self.cache {
            actions::placements(scene, cache, |t, _| {
                if crate::game::object_name(t.id) != "Object" {
                    self.base.push(ObjectView {
                        x: t.x,
                        y: t.y,
                        plane: scene.tile.plane,
                        obj_id: t.id,
                        depleted: 0,
                    });
                }
            });
        }
        self.objects.clone_from(&self.base);
        [
            SessionEvent::ObjectList(self.objects.clone()),
            SessionEvent::GroundItemList(Vec::new()),
        ]
    }

    pub(super) fn click(&self, x: u16, y: u16) -> Option<(u8, Vec<u8>)> {
        let id = self.objects.iter().find(|o| o.x == x && o.y == y)?.obj_id;
        let def = self
            .cache
            .as_ref()
            .and_then(|cache| cache.loc_def(id).ok().flatten());
        let slot = def
            .and_then(|d| {
                d.actions
                    .iter()
                    .position(|v| {
                        v.as_deref()
                            .is_some_and(|a| a.eq_ignore_ascii_case(crate::game::object_verb(id)))
                    })
                    .or_else(|| d.actions.iter().position(Option::is_some))
            })
            .unwrap_or(0);
        Target { x, y, id }.encode(actions::SCENERY[slot])
    }

    pub(super) fn receive(
        &mut self,
        scene: Scene,
        op: u8,
        data: &[u8],
    ) -> Result<Vec<SessionEvent>, ProtocolError> {
        let (origin, records) = actions::changes(op, data, self.origin, self.self_id)?;
        self.origin = origin;
        let mut objects = false;
        let mut ground = false;
        let mut events = Vec::new();
        if origin.0 >= 104 || origin.1 >= 104 {
            return Ok(Vec::new());
        }
        let x0 = scene.origin.0 + u16::from(origin.0);
        let y0 = scene.origin.1 + u16::from(origin.1);
        let plane = scene.tile.plane;
        if op == actions::FULL {
            let inside = |x: u16, y: u16| x.wrapping_sub(x0) < 8 && y.wrapping_sub(y0) < 8;
            self.ground.retain(|i| !inside(i.x, i.y));
            self.objects.retain(|o| !inside(o.x, o.y));
            self.objects
                .extend(self.base.iter().copied().filter(|o| inside(o.x, o.y)));
            ground = true;
            objects = true;
        }
        for record in records {
            let pos = match record {
                Change::Sound { pos, .. }
                | Change::SetLoc { pos, .. }
                | Change::DelLoc { pos, .. }
                | Change::Add { pos, .. }
                | Change::Count { pos, .. }
                | Change::Remove { pos, .. } => pos,
            };
            let dx = (pos >> 4) & 7;
            let dy = pos & 7;
            if origin.0 + dx >= 104 || origin.1 + dy >= 104 {
                continue;
            }
            let (x, y) = (x0 + u16::from(dx), y0 + u16::from(dy));
            match record {
                Change::Sound {
                    id,
                    radius,
                    repeats,
                    delay,
                    ..
                } => {
                    events.push(SessionEvent::PositionalEffect(
                        rs2009_protocol::packets::PositionalEffect {
                            sound: id,
                            x,
                            y,
                            plane,
                            radius,
                            repeats,
                            delay: u16::from(delay),
                        },
                    ));
                }
                Change::SetLoc { .. } | Change::DelLoc { .. } => {
                    self.objects.retain(|o| o.x != x || o.y != y);
                    if let Change::SetLoc { id, .. } = record {
                        self.objects.push(ObjectView {
                            x,
                            y,
                            plane,
                            obj_id: id,
                            depleted: u8::from(id == 1342),
                        });
                    }
                    objects = true;
                }
                Change::Add { id, amount, .. } => {
                    self.ground.push(GroundItemView {
                        x,
                        y,
                        plane,
                        item_id: id,
                        amount: amount.into(),
                    });
                    ground = true;
                }
                Change::Count { id, old, new, .. } => {
                    if let Some(i) = self.ground.iter_mut().find(|i| {
                        i.x == x && i.y == y && i.item_id == id && i.amount == u32::from(old)
                    }) {
                        i.amount = new.into();
                        ground = true;
                    }
                }
                Change::Remove { id, .. } => {
                    if let Some(index) = self
                        .ground
                        .iter()
                        .position(|i| i.x == x && i.y == y && i.item_id == id)
                    {
                        self.ground.remove(index);
                        ground = true;
                    }
                }
            }
        }
        if objects {
            events.push(SessionEvent::ObjectList(self.objects.clone()));
        }
        if ground {
            events.push(SessionEvent::GroundItemList(self.ground.clone()));
        }
        Ok(events)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn area_sound_emits_once_without_entering_world_snapshots() {
        let mut zones = Zones::default();
        let scene = Scene {
            origin: (3152, 3152),
            tile: scene::Tile {
                x: 3200,
                y: 3200,
                plane: 2,
            },
        };
        assert!(zones.receive(scene, 26, &[208, 48]).unwrap().is_empty());
        let events = zones
            .receive(scene, 97, &[0x35, 0x12, 0x34, 0x81, 20])
            .unwrap();
        assert!(
            matches!(events.as_slice(), [SessionEvent::PositionalEffect(effect)]
            if *effect == rs2009_protocol::packets::PositionalEffect {
                sound: 0x1234, x: 3203, y: 3205, plane: 2, radius: 8, repeats: 1, delay: 20
            })
        );
        assert!(zones.objects.is_empty() && zones.ground.is_empty());
        assert!(zones.receive(scene, 26, &[208, 48]).unwrap().is_empty());
        assert!(zones
            .receive(scene, 97, &[0, 0xff, 0xff, 0x81, 0])
            .unwrap()
            .is_empty());
        assert!(zones
            .receive(scene, 97, &[0, 0, 1, 0x80, 0])
            .unwrap()
            .is_empty());
        let old_origin = zones.origin;
        assert!(zones.receive(scene, 230, &[184, 72, 97, 0, 1]).is_err());
        assert_eq!(zones.origin, old_origin);
        let enclosed = zones
            .receive(scene, 230, &[176, 80, 97, 0x35, 0x12, 0x34, 0x81, 0])
            .unwrap();
        assert!(
            matches!(enclosed.as_slice(), [SessionEvent::PositionalEffect(effect)] if effect.delay == 0)
        );
        assert!(zones.receive(scene, 26, &[153, 103]).unwrap().is_empty());
        assert!(zones
            .receive(scene, 97, &[0x11, 0, 1, 0x81, 0])
            .unwrap()
            .is_empty());
    }
    #[test]
    fn enclosed_zone_supports_clicks_counts_and_removals() {
        let mut state = State::default();
        let scene = Scene {
            origin: (3168, 3168),
            ..Scene::default()
        };
        let batch = [176, 80, 179, 168, 98, 4, 124, 33, 227, 3, 98, 0, 129];
        let events = state.zones.receive(scene, 230, &batch).unwrap();
        assert_eq!(events.len(), 2);
        let click = Command::ObjectAction { x: 3222, y: 3218 };
        assert_eq!(
            state.encode(click.clone()),
            Some((254, vec![150, 12, 4, 124, 12, 146]))
        );
        assert_eq!(
            state.encode(Command::Pickup {
                x: 3222,
                y: 3218,
                item_id: 995
            }),
            Some((66, vec![150, 12, 3, 227, 18, 12]))
        );
        state
            .zones
            .receive(scene, 14, &[98, 3, 227, 0, 1, 0, 3])
            .unwrap();
        assert_eq!(state.zones.ground[0].amount, 3);
        state.zones.receive(scene, 240, &[30, 3, 227]).unwrap();
        state.zones.receive(scene, 195, &[216, 98]).unwrap();
        assert!(state.zones.ground.is_empty());
        assert_eq!(state.encode(click), None);
    }
}
