//! Ordinary supply extensions used by Family Crest; no quest item shortcuts.
use super::*;
use rand::Rng;
/// MiningListener.kt: baseline1/282 gem discovery and16:8:4:1 gem weights.
/// Rolls are supplied separately to test the distribution without inventory cheats.
pub(in crate::world) fn mining_gem(discovery: u32, selection: u32) -> Option<u16> {
    if discovery != 0 {
        return None;
    }
    match selection % 29 {
        0..=15 => Some(1623),
        16..=23 => Some(1621),
        24..=27 => Some(1619),
        _ => Some(1617),
    }
}
pub(in crate::world) fn gold_xp(p: &Player, product: u16, base: f64) -> f64 {
    if product == 2357 && p.equipment.iter().any(|s| s.id == 776 && s.amount > 0) {
        56.2
    } else {
        base
    }
}
/// CookableItems.java success endpoints, not universal no-burn protection.
pub(in crate::world) fn cooking_curve(p: &Player, raw: u16) -> Option<(i32, i32)> {
    if !p.equipment.iter().any(|s| s.id == 775 && s.amount > 0) {
        return None;
    }
    match raw {
        377 => Some((55, 368)),
        371 => Some((30, 310)),
        7944 => Some((24, 290)),
        383 => Some((15, 270)),
        _ => None,
    }
}
fn furnace(p: &Player, w: &WorldState) -> bool {
    p.tutorial_step.is_none()
        && p.current_hp > 0
        && w.objects.iter().any(|o| {
            o.ready()
                && o.obj_id == crate::world::OBJECT_FURNACE
                && o.position.plane == p.position.plane
                && chebyshev(&o.position, &p.position) <= 1
        })
}
impl WorldState {
    /// Invoke once on successful non-essence ore production, not on a mining click.
    pub(in crate::world) fn family_mining_bonus(&mut self, user: &str, product: u16) {
        if !matches!(
            product,
            434 | 436 | 438 | 440 | 442 | 444 | 446 | 447 | 449 | 451 | 453 | 668 | 3211
        ) {
            return;
        }
        let p = &self.players[user];
        let mut chance = 282;
        // MiningListener's charged glory/ring-of-wealth adjustments.
        if p.equipment
            .iter()
            .any(|s| matches!(s.id, 2572 | 14652) && s.amount > 0)
        {
            chance = (chance as f64 / 1.5) as u32;
        }
        if p.equipment
            .iter()
            .any(|s| (1705..=1713).contains(&s.id) && s.amount > 0)
        {
            chance = (chance as f64 / 1.5) as u32;
        }
        let mut rng = rand::thread_rng();
        if let Some(gem) = mining_gem(rng.gen_range(0..chance), rng.gen_range(0..29)) {
            if !self.players.get_mut(user).unwrap().add_item(gem, 1) {
                let pos = self.players[user].position;
                self.spawn_ground_item(gem, 1, pos);
            }
            self.send_item_panels(user);
            self.message(user, "You find an uncut gem in the rock.");
        }
    }
    pub(super) fn family_mine(&mut self, user: &str) {
        let p = &self.players[user];
        let perfect = witchaven(p.position);
        if perfect && p.crest_trial.room != 3 {
            self.message(
                user,
                "Reach the gold chamber through the lever-controlled door.",
            );
            return;
        }
        if p.skills.levels()[packets::skill_id::MINING] < 40 {
            self.message(user, "You need level 40 Mining.");
            return;
        }
        if ![1265, 1267, 1269, 1271, 1273, 1275, 15259, 13661, 13662]
            .iter()
            .any(|&id| {
                p.inventory
                    .iter()
                    .chain(&p.equipment)
                    .any(|s| s.id == id && s.amount > 0)
            })
        {
            self.message(user, "Bring a usable pickaxe.");
            return;
        }
        if p.crest_trial.next_mine > self.tick_count {
            return;
        }
        let ore = if perfect { 446 } else { 444 };
        if self.family_exchange(user, &[], &[(ore, 1)]) {
            self.players.get_mut(user).unwrap().crest_trial.next_mine = self.tick_count + 4;
            self.play_sequence(user, 625);
            self.award_xp(user, packets::skill_id::MINING, 65.0);
            self.family_mining_bonus(user, ore);
            self.message(
                user,
                if perfect {
                    "You mine a piece of perfect gold ore."
                } else {
                    "You mine a piece of gold ore."
                },
            );
        }
    }
    /// Called before the ordinary smelting handler on any normal native furnace.
    pub(in crate::world) fn family_furnace(&mut self, user: &str) -> bool {
        let p = &self.players[user];
        if p.count_item(446) == 0 && p.count_item(2365) == 0 && p.count_item(444) == 0 {
            return false;
        }
        if !furnace(p, self) {
            return false;
        }
        self.family_menu(user,u16::MAX,110,"Furnace","Smelt perfect gold ore, or set a cut ruby into perfect gold using the matching mould. Each piece uses one bar and one ruby.",&["Smelt one gold ore (perfect ore first).","Make a perfect ruby ring.","Make a perfect ruby necklace.","Leave."]);
        true
    }
    pub(super) fn family_furnace_reply(&mut self, user: &str, choice: u8) {
        if !furnace(&self.players[user], self) {
            return;
        }
        let p = &self.players[user];
        match choice {
            0 => {
                let ore = if p.count_item(446) > 0 { 446 } else { 444 };
                if ore == 444 && p.skills.levels()[packets::skill_id::SMITHING] < 40 {
                    self.message(user, "You need level 40 Smithing.");
                    return;
                }
                if p.count_item(ore) > 0 && p.crest_trial.smelt_due.is_none() {
                    self.players.get_mut(user).unwrap().crest_trial.smelt_ore = ore;
                    self.players.get_mut(user).unwrap().crest_trial.smelt_due =
                        Some(self.tick_count + 2);
                    self.play_sequence(user, 3243);
                }
            }
            1 | 2 => {
                let (mould, product) = if choice == 1 {
                    (1592, 773)
                } else {
                    (1597, 774)
                };
                if p.count_item(mould) == 0 {
                    self.message(user, "Bring the matching mould in your inventory.");
                    return;
                }
                if self.family_exchange(user, &[(2365, 1), (1603, 1)], &[(product, 1)]) {
                    self.message(user, "You make the perfect ruby jewellery.");
                }
            }
            _ => {}
        }
    }
    pub(super) fn family_smelt_tick(&mut self, user: &str) {
        let Some(due) = self.players[user].crest_trial.smelt_due else {
            return;
        };
        if !furnace(&self.players[user], self) {
            self.players.get_mut(user).unwrap().crest_trial.smelt_due = None;
            return;
        }
        if due > self.tick_count {
            return;
        }
        self.players.get_mut(user).unwrap().crest_trial.smelt_due = None;
        let ore = self.players[user].crest_trial.smelt_ore;
        if !matches!(ore, 444 | 446) {
            return;
        }
        let bar = if ore == 446 { 2365 } else { 2357 };
        if furnace(&self.players[user], self)
            && self.family_exchange(user, &[(ore, 1)], &[(bar, 1)])
        {
            let xp = gold_xp(&self.players[user], bar, 22.5);
            self.award_xp(user, packets::skill_id::SMITHING, xp);
        }
    }
    pub(in crate::world) fn family_items(&mut self, user: &str, a: u16, b: u16) -> bool {
        let p = &self.players[user];
        if p.tutorial_step.is_some() || p.current_hp <= 0 {
            return false;
        }
        if (779..=781).contains(&a) && (779..=781).contains(&b) {
            if p.stage(q::ID) != 20 {
                self.message(user, "Recover all three parts of the crest first.");
                return true;
            }
            self.family_exchange(user, &[(779, 1), (780, 1), (781, 1)], &[(782, 1)]);
            return true;
        }
        if (a.min(b), a.max(b)) == (1619, 1755) {
            if p.skills.levels()[packets::skill_id::CRAFTING] < 34 {
                self.message(user, "You need level 34 Crafting to cut a ruby.");
            } else if p.count_item(1755) > 0
                && self.family_exchange(user, &[(1619, 1)], &[(1603, 1)])
            {
                self.play_sequence(user, 887);
                self.award_xp(user, packets::skill_id::CRAFTING, 85.0);
            }
            return true;
        }
        false
    }
}
