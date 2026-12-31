//! Personal, fixed-price cape shops. The customer never interacts with shared
//! restock counters, and the server derives the available variant on every buy.
use super::{
    chebyshev, construction, pack_count, remove_items, Interaction, Player, Position, WorldState,
    ITEM_COINS,
};
use crate::shops;
use rs2009_protocol::{
    capes::{self, Cape, Requirement},
    packets::{self, skill_id},
};

#[cfg(test)]
mod tests;

const fn ground(x: u16, y: u16) -> Position {
    Position { x, y, plane: 0 }
}
// Preserve the original spawns. Five masters also meet customers at ground
// level because the native world has no general staircase or den routing yet.
pub(super) const SPAWNS: [(u16, Position); 8] = [
    (capes::WILFRED, ground(3028, 3437)),
    (capes::TWIGGY, ground(3099, 3225)),
    (capes::MAX_MASTER, ground(3252, 3421)),
    (4297, ground(2869, 3542)),
    (802, ground(3052, 3486)),
    (1658, ground(2597, 3087)),
    (2270, ground(2905, 3535)),
    (8275, ground(2868, 2982)),
];
const LEVEL_99: u32 = 13_034_431;
const PERK_TICKS: u64 = 100;

pub(crate) fn grants(equipment: &[super::ItemStack], skill: usize) -> bool {
    equipment.iter().any(|s| {
        s.amount > 0
            && capes::worn(s.id).is_some_and(|c| {
                c.requirement == Requirement::Skill(skill) || c.requirement == Requirement::Max
            })
    })
}

impl Player {
    fn multiple_masteries(&self) -> bool {
        self.skills
            .xp
            .iter()
            .filter(|&&xp| xp >= LEVEL_99)
            .nth(1)
            .is_some()
    }

    /// Only earned levels count, independent of boosts and temporary drains.
    fn offer(&self, c: Cape) -> Result<u16, String> {
        match c.requirement {
            Requirement::Skill(id) if self.skills.xp[id] < LEVEL_99 => Err(format!(
                "You need level 99 {} to buy this cape.",
                crate::SKILL_NAMES[id]
            )),
            Requirement::Quest if self.quest_points < 270 => {
                Err("You need 270 quest points.".into())
            }
            Requirement::Diaries if !self.all_diaries_complete() => {
                Err("You need to complete every achievement diary.".into())
            }
            Requirement::Max if !self.skills.xp.iter().all(|&xp| xp >= LEVEL_99) => {
                Err("You need a total level of 2,376.".into())
            }
            _ => Ok(c
                .trimmed()
                .filter(|_| self.multiple_masteries())
                .unwrap_or(c.base)),
        }
    }

    pub(super) fn can_wear_cape(&self, id: u16) -> bool {
        let Some(c) = capes::item(id) else {
            return true;
        };
        self.offer(*c)
            .is_ok_and(|offer| id == c.hood() || id == offer)
    }

    /// Upgrades earned capes wherever they were stored, keeping the bank tab.
    pub(crate) fn trim_capes(&mut self) -> bool {
        if !self.multiple_masteries() {
            return false;
        }
        let mut changed = false;
        for stack in self
            .inventory
            .iter_mut()
            .chain(&mut self.equipment)
            .chain(&mut self.bank)
        {
            if let Some(trim) = capes::worn(stack.id)
                .filter(|c| stack.id == c.base)
                .and_then(|c| c.trimmed())
            {
                if let Some(tab) = self.bank_settings.assigned.remove(&stack.id) {
                    self.bank_settings.assigned.insert(trim, tab);
                }
                stack.id = trim;
                changed = true;
            }
        }
        changed
    }
}

impl WorldState {
    pub(super) fn mastery_gained(&mut self, name: &str, skill: usize) {
        if self.players.get_mut(name).is_some_and(Player::trim_capes) {
            self.send_item_panels(name);
        }
        let Some(c) = capes::CAPES
            .iter()
            .find(|c| c.requirement == Requirement::Skill(skill))
        else {
            return;
        };
        self.message(
            name,
            &format!("You can now buy the {} and hood from {}.", c.name, c.seller),
        );
    }

    pub(crate) fn cape_shop(&mut self, name: &str, index: u16) -> bool {
        let Some(npc) = self.npcs.iter().find(|n| n.index == index && n.alive()) else {
            return false;
        };
        let Some(c) = capes::master(npc.npc_id) else {
            return false;
        };
        let pos = npc.position;
        if self.approach_interaction(name, pos, Interaction::CapeShop(index), None) {
            return true;
        }
        let Some(player) = self.players.get_mut(name) else {
            return false;
        };
        if player.tutorial_step.is_some()
            || construction::inside(player).is_some()
            || player.position.plane != pos.plane
            || chebyshev(&player.position, &pos) > 3
        {
            return false;
        }
        player.shop_open = None;
        let id = match player.offer(*c) {
            Ok(id) => id,
            Err(msg) => {
                self.message(name, &msg);
                return true;
            }
        };
        // The range after the fixed shop table represents personal offers
        // keyed by the live NPC index. Closing any shop clears the same state.
        player.shop_open = Some(shops::shops().len() + usize::from(index));
        player.dialogue = None;
        player.pending_farm = None;
        player.pending_travel = None;
        let entry = packets::ShopEntryView {
            item_id: id,
            amount: 1,
            price: c.price(),
            name: c.label(id).unwrap().into(),
        };
        self.send_to(name, &packets::encode_shop(index, &[entry]));
        true
    }

    pub(super) fn buy_cape(&mut self, name: &str, index: u16, item: u16) -> bool {
        let Some(npc) = self.npcs.iter().find(|n| n.index == index && n.alive()) else {
            return false;
        };
        let Some(c) = capes::master(npc.npc_id) else {
            return false;
        };
        let Some(p) = self.players.get_mut(name) else {
            return false;
        };
        if p.shop_open != Some(shops::shops().len() + usize::from(index))
            || p.tutorial_step.is_some()
            || construction::inside(p).is_some()
            || p.position.plane != npc.position.plane
            || chebyshev(&p.position, &npc.position) > 3
            || p.offer(*c) != Ok(item)
        {
            self.message(name, "Talk to the cape master again.");
            return false;
        }
        if pack_count(p, ITEM_COINS) < c.price() {
            self.message(name, "You don't have enough coins for that cape.");
            return false;
        }
        let before = p.inventory.clone();
        remove_items(p, ITEM_COINS, c.price());
        if !p.add_item(item, 1) || !p.add_item(c.hood(), 1) {
            p.inventory = before;
            self.message(name, "Make room for both the cape and its hood.");
            return false;
        }
        self.message(
            name,
            &format!(
                "You buy the {} and its matching hood.",
                c.label(item).unwrap()
            ),
        );
        self.send_item_panels(name);
        true
    }

    /// A matching emote activates one non-stacking perk per minute. Never
    /// trust a client-supplied animation as evidence of ownership or mastery.
    pub(crate) fn cape_perk(&mut self, name: &str, sequence: u16) -> bool {
        let Some(p) = self.players.get_mut(name) else {
            return false;
        };
        if p.cape_until > self.tick_count {
            return false;
        }
        let Some(c) = p.equipment.iter().find_map(|s| {
            capes::worn(s.id).filter(|c| c.sequence == sequence && p.can_wear_cape(s.id))
        }) else {
            return false;
        };
        let mut frames = Vec::new();
        let notice = match c.requirement {
            Requirement::Skill(_) | Requirement::Max => {
                for skill in 0..skill_id::COUNT {
                    if c.requirement != Requirement::Max
                        && c.requirement != Requirement::Skill(skill)
                    {
                        continue;
                    }
                    if p.skills.boost_mastery(skill) {
                        frames.push(packets::encode_skill_update(
                            skill,
                            p.visible_skill_level(skill),
                            p.skills.xp[skill] as i32,
                        ));
                    }
                }
                if frames.is_empty() {
                    return false;
                }
                "Your cape grants a one-minute mastery boost."
            }
            Requirement::Quest => {
                p.run_energy = (p.run_energy + 20).min(100);
                frames.push(packets::encode_run_energy(p.run_energy));
                "Your quest cape restores up to 20 run energy."
            }
            Requirement::Diaries => {
                p.prayer_points = (p.prayer_points + 10).min(p.skills.levels()[skill_id::PRAYER]);
                "Your diary cape restores up to 10 prayer points."
            }
        };
        p.cape_until = self.tick_count + PERK_TICKS;
        for frame in frames {
            self.send_to(name, &frame);
        }
        self.message(name, notice);
        true
    }

    pub(super) fn tick_capes(&mut self) {
        let mut frames = Vec::new();
        for (name, p) in &mut self.players {
            if p.cape_until == 0 || p.cape_until > self.tick_count {
                continue;
            }
            p.cape_until = 0;
            for skill in 0..skill_id::COUNT {
                if p.skills.expire_mastery(skill) {
                    if skill == skill_id::HITPOINTS {
                        p.current_hp = p.current_hp.min(99);
                    }
                    if skill == skill_id::PRAYER {
                        p.prayer_points = p.prayer_points.min(99);
                    }
                    frames.push((
                        name.clone(),
                        packets::encode_skill_update(
                            skill,
                            p.visible_skill_level(skill),
                            p.skills.xp[skill] as i32,
                        ),
                    ));
                }
            }
        }
        for (name, frame) in frames {
            self.send_to(&name, &frame);
        }
    }
}
