//! Actual source recipes; none require the quest to have started.
use super::*;
impl WorldState {
    pub(in crate::world) fn tears_light(&mut self, user: &str, slot: u8) -> bool {
        let Some(stack) = self
            .players
            .get(user)
            .and_then(|p| p.inventory.get(slot as usize))
        else {
            return false;
        };
        if stack.id != 4701 {
            return false;
        }
        let p = &self.players[user];
        if p.tears_session.is_some() || p.tutorial_step.is_some() || p.current_hp <= 0 {
            return true;
        }
        if pack(p, 590) == 0 {
            self.message(user, "You need a tinderbox to light the lantern.");
            return true;
        }
        if p.skills.levels()[packets::skill_id::FIREMAKING] < 49 {
            self.message(user, "You need level 49 Firemaking to light this lantern.");
            return true;
        }
        if self.tears_exchange(user, &[(4701, 1)], &[(4702, 1)]) {
            self.update_darkness(user);
            self.message(user, "You light the sapphire lantern.");
        }
        true
    }

    pub(in crate::world) fn tears_items(&mut self, user: &str, a: u16, b: u16) -> bool {
        let Some(p) = self.players.get(user) else {
            return false;
        };
        // Let Tutorial Island and unrelated recipes keep their own dispatch.
        if p.tutorial_step.is_some() {
            return false;
        }
        if p.tears_session.is_some() || p.current_hp <= 0 {
            return true;
        }
        if pack(p, a) == 0 || pack(p, b) == 0 {
            return false;
        }
        let pair = if a < b { (a, b) } else { (b, a) };
        if pair == (590, 4701) {
            let slot = self.players[user]
                .inventory
                .iter()
                .position(|s| s.id == 4701 && s.amount > 0);
            if let Some(slot) = slot {
                self.tears_light(user, slot as u8);
            }
            return true;
        }
        let (take, give, skill, level, xp): (&[(u16, u32)], &[(u16, u32)], usize, u8, f64) =
            match pair {
                (1755, 4703) => (
                    &[(4703, 1)],
                    &[(4704, 1)],
                    packets::skill_id::CRAFTING,
                    1,
                    0.0,
                ),
                (1607, 4544) => (
                    &[(1607, 1), (4544, 1)],
                    &[(4700, 1)],
                    packets::skill_id::CRAFTING,
                    20,
                    0.0,
                ),
                (4542, 4544) => (
                    &[(4542, 1), (4544, 1)],
                    &[(4546, 1)],
                    packets::skill_id::CRAFTING,
                    1,
                    0.0,
                ),
                (1607, 4548) => (
                    &[(1607, 1), (4548, 1)],
                    &[(4701, 1), (4542, 1)],
                    packets::skill_id::CRAFTING,
                    1,
                    0.0,
                ),
                (4542, 4701) => (
                    &[(4542, 1), (4701, 1)],
                    &[(4548, 1), (1607, 1)],
                    packets::skill_id::CRAFTING,
                    1,
                    0.0,
                ),
                (1623, 1755) => (
                    &[(1623, 1)],
                    &[(1607, 1)],
                    packets::skill_id::CRAFTING,
                    20,
                    50.0,
                ),
                (1607, 4549) | (1607, 4550) | (4542, 4702) => {
                    self.message(user, "The lantern is too hot to do that while it is lit.");
                    return true;
                }
                _ => return false,
            };
        let p = &self.players[user];
        if p.tutorial_step.is_some() || p.tears_session.is_some() {
            return true;
        }
        if p.skills.levels()[skill] < level {
            self.message(user, &format!("You need level {level} Crafting."));
            return true;
        }
        if self.tears_exchange(user, take, give) {
            if xp > 0.0 {
                self.award_xp(user, skill, xp);
            }
            self.message(user, "You carefully fashion the items together.");
        }
        true
    }
    pub(super) fn tears_oil(&mut self, user: &str) {
        let p = &self.players[user];
        if !p.tears_of_guthix.oil_ready {
            if self.tears_exchange(user, &[(1939, 1)], &[]) {
                self.players
                    .get_mut(user)
                    .unwrap()
                    .tears_of_guthix
                    .oil_ready = true;
                self.message(
                    user,
                    "You refine swamp tar into lamp oil. Offer an empty lantern to fill it.",
                );
            }
            return;
        }
        let p = &self.players[user];
        let Some((empty, full)) = [(4700, 4701), (4546, 4548), (4525, 4522), (4535, 4537)]
            .into_iter()
            .find(|(id, _)| pack(p, *id) > 0)
        else {
            self.message(
                user,
                "The still contains oil. Bring an empty lantern; it cannot hold more oil yet.",
            );
            return;
        };
        if self.tears_exchange(user, &[(empty, 1)], &[(full, 1)]) {
            self.players
                .get_mut(user)
                .unwrap()
                .tears_of_guthix
                .oil_ready = false;
            self.message(user, "You fill the lantern with oil.");
        }
    }
}
/// Source mining uses a tool appropriate to the current Mining level.
pub(super) fn pickaxe(p: &Player) -> bool {
    [
        (1265, 1),
        (1267, 1),
        (1269, 6),
        (1273, 21),
        (1271, 31),
        (1275, 41),
        (15259, 61),
        (13661, 41),
    ]
    .into_iter()
    .any(|(id, level)| {
        p.count_item(id) > 0 && p.skills.levels()[packets::skill_id::MINING] >= level
    })
}
impl WorldState {
    /// The source steel bullseye frame is one steel bar, level 49, 37.5 XP.
    /// Call at a validated anvil before the native bronze fallback.
    pub(in crate::world) fn tears_smith(&mut self, user: &str) -> bool {
        let p = &self.players[user];
        if pack(p, 2353) == 0 {
            return false;
        }
        if p.current_hp <= 0 || p.tutorial_step.is_some() || p.tears_session.is_some() {
            return true;
        }
        if pack(p, 2347) == 0 {
            self.message(user, "You need a hammer to work the metal.");
            return true;
        }
        if p.skills.levels()[packets::skill_id::SMITHING] < 49 {
            self.message(
                user,
                "You need level 49 Smithing to make a bullseye lantern frame.",
            );
            return true;
        }
        if self.tears_exchange(user, &[(2353, 1)], &[(4544, 1)]) {
            self.award_xp(user, packets::skill_id::SMITHING, 37.5);
            self.message(
                user,
                "You hammer the steel into an unfinished bullseye lantern.",
            );
        }
        true
    }
    /// Source swamp tar ground spawns: 150 ticks after a missing pickup is
    /// observed. Initial items are installed by ground_items() at world creation.
    pub(in crate::world) fn tears_tar_tick(&mut self) {
        for (i, &(x, y)) in q::TAR.iter().enumerate() {
            let pos = Position { x, y, plane: 0 };
            if self
                .ground_items
                .iter()
                .any(|g| g.item_id == 1939 && g.position == pos && g.amount > 0)
            {
                self.tears_tar_respawn[i] = None;
                continue;
            }
            let at = *self.tears_tar_respawn[i].get_or_insert(self.tick_count + 150);
            if self.tick_count >= at {
                self.spawn_ground_item(1939, 1, pos);
                if let Some(g) = self.ground_items.last_mut() {
                    g.despawn_at = u64::MAX;
                }
                self.tears_tar_respawn[i] = None;
            }
        }
    }
}
