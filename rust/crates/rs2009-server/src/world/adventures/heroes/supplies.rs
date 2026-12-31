use super::*;
impl WorldState {
    pub(in crate::world) fn heroes_items(&mut self, user: &str, a: u16, b: u16) -> bool {
        let pair = (a.min(b), a.max(b));
        let (take, give, xp): (&[(u16, u32)], &[(u16, u32)], f64) = match pair {
            (97, 1581) => (&[(97, 1), (1581, 1)], &[(1582, 1)], 80.0),
            (307, 1582) => (&[(307, 1), (1582, 1)], &[(1585, 1), (229, 1)], 0.0),
            _ => return false,
        };
        let p = &self.players[user];
        if !active(p) && p.stage(q::ID) != STAGE_COMPLETE {
            self.message(user, "Speak to Achietties about Heroes' Quest first.");
            return true;
        }
        if p.skills.levels()[packets::skill_id::HERBLORE] < 25 {
            self.message(user, "You need level 25 Herblore.");
            return true;
        }
        if self.heroes_exchange(user, take, give) {
            if xp > 0.0 {
                self.award_xp(user, packets::skill_id::HERBLORE, xp);
            }
            self.message(
                user,
                if xp > 0.0 {
                    "You mix the blamish slime into the harralander potion to make blamish oil."
                } else {
                    "You rub the blamish oil into your fishing rod and keep the empty vial."
                },
            );
        }
        true
    }
    pub(super) fn heroes_fish(&mut self, user: &str) {
        let p = &self.players[user];
        if p.skills.levels()[packets::skill_id::FISHING] < 53 {
            self.message(user, "You need level 53 Fishing.");
            return;
        }
        if carried(p, 1585) == 0 {
            self.message(user, "You need an oily fishing rod and fishing bait.");
            return;
        }
        if self.heroes_exchange(user, &[(313, 1)], &[(2148, 1)]) {
            self.award_xp(user, packets::skill_id::FISHING, 60.0);
            self.message(
                user,
                "You catch a raw lava eel. Cook it on a range or fire.",
            );
        }
    }
    pub(in crate::world) fn heroes_cook(&mut self, user: &str) -> bool {
        let p = &self.players[user];
        if carried(p, 2148) == 0 {
            return false;
        }
        if !self.objects.iter().any(|o| {
            o.ready()
                && matches!(
                    o.obj_id,
                    crate::world::OBJECT_RANGE | crate::world::OBJECT_FIRE
                )
                && o.position.plane == p.position.plane
                && chebyshev(&o.position, &p.position) <= 1
        }) {
            self.message(user, "Stand next to a fire or range to cook the lava eel.");
            return true;
        }
        if p.skills.levels()[packets::skill_id::COOKING] < 53 {
            self.message(user, "You need level 53 Cooking.");
            return true;
        }
        if self.heroes_exchange(user, &[(2148, 1)], &[(2149, 1)]) {
            self.award_xp(user, packets::skill_id::COOKING, 30.0);
            self.message(user, "You cook the lava eel. It never burns.");
        }
        true
    }
    pub(super) fn heroes_entrana_allowed(&self, user: &str) -> bool {
        self.players[user]
            .inventory
            .iter()
            .chain(&self.players[user].equipment)
            .all(|s| {
                s.amount == 0
                    || s.id == 1580
                    || !self.item_defs.get(s.id).is_some_and(|d| d.equipable)
            })
    }
    pub(in crate::world) fn heroes_pickup(
        &mut self,
        user: &str,
        x: u16,
        y: u16,
        item: u16,
    ) -> Option<bool> {
        if item != 1583 {
            return None;
        }
        let p = self.players.get(user)?;
        // Only intercept an actual feather drop on this plane; no phantom pickup grants.
        if !self.ground_items.iter().any(|g| {
            g.item_id == item
                && g.position
                    == Position {
                        x,
                        y,
                        plane: p.position.plane,
                    }
        }) {
            return Some(false);
        }
        if chebyshev(
            &p.position,
            &Position {
                x,
                y,
                plane: p.position.plane,
            },
        ) > 1
        {
            return Some(false);
        }
        if !p.equipment.iter().any(|s| s.id == 1580 && s.amount > 0) {
            let p = self.players.get_mut(user).unwrap();
            p.current_hp -= 9;
            let dead = p.current_hp <= 0;
            self.message(
                user,
                "Ouch! The feather is too hot to touch. Wear ice gloves.",
            );
            self.send_item_panels(user);
            if dead {
                self.kill_player(user);
            }
            return Some(false);
        }
        None // the normal pickup path validates capacity and removes the ground item atomically
    }
}
