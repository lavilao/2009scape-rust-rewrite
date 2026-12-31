//! Three native activities. Fight ownership, timeouts, poison and reconnects
//! share the personal encounter lifecycle used for Treasure Trails.
#[cfg(test)]
mod tests;
mod training;

use super::{chebyshev, p, NpcDef, Player, Position, WorldState};
use rand::Rng;
use rs2009_protocol::{
    arenas::*,
    packets::{self, skill_id::MAGIC, DialogueView},
};

pub(super) const DIALOGUE: u8 = 230;
const ALL_CRYPTS: u8 = (1 << BROTHERS.len()) - 1;

pub(super) fn scenery() -> impl Iterator<Item = (u16, Position)> {
    SITES
        .iter()
        .enumerate()
        .map(|(i, &(_, _, x, y))| (CRYPT + i as u16, p(x, y)))
}

pub(super) fn opponent(id: u16) -> Option<NpcDef> {
    let name = npc(id)?;
    let (max_hp, max_hit) = match id {
        KOLODION => (80, 12),
        2025 | 2028 => (70, 10),
        2026 => (90, 16),
        _ => (90, 11),
    };
    Some(NpcDef {
        name,
        max_hp,
        max_hit,
        xp: 0.0,
        retaliates: true,
    })
}

pub(super) fn victory(player: &mut Player, id: u16) -> Option<String> {
    if id == KOLODION {
        player.arenas.kolodion = true;
        return Some("Kolodion yields. Pray at the god statues south of the circle.".into());
    }
    let brother = BROTHERS.iter().position(|&n| n == id)?;
    player.arenas.crypts |= 1 << brother;
    Some(if player.arenas.crypts == ALL_CRYPTS {
        "The final seal breaks. Search the Barrows chest at 3564, 3287.".into()
    } else {
        format!(
            "You have broken {} of the six crypt seals.",
            player.arenas.crypts.count_ones()
        )
    })
}

fn at_site(player: &Player, id: u16) -> bool {
    site(id).is_some_and(|&(_, _, x, y)| {
        player.tutorial_step.is_none()
            && player.position.plane == 0
            && chebyshev(&player.position, &p(x, y)) <= 1
    })
}

impl WorldState {
    pub(super) fn arena_object(&mut self, name: &str, id: u16) -> bool {
        if site(id).is_none() {
            return false;
        }
        let player = self.players.get_mut(name).unwrap();
        if !at_site(player, id) {
            self.message(name, "Stand next to the site first.");
            return true;
        }
        if matches!(player.dialogue, Some((_, DIALOGUE, _))) {
            player.dialogue = None;
            self.close_dialogue(name);
        }
        let progress = self.players[name].arenas;
        match id {
            CRYPT..CHEST => {
                let i = usize::from(id - CRYPT);
                if progress.crypts & (1 << i) == 0 {
                    self.start_encounter(name, BROTHERS[i]);
                } else {
                    self.message(name, "This door stands open. The crypt is empty.");
                }
            }
            CHEST => self.barrows_chest(name),
            CHALLENGE if progress.kolodion => self.message(
                name,
                "You have earned the right to pray at the god statues.",
            ),
            CHALLENGE if self.players[name].skills.levels()[MAGIC] < 60 => {
                self.message(name, "Kolodion requires level 60 Magic.")
            }
            CHALLENGE => self.start_encounter(name, KOLODION),
            ALTAR if !progress.kolodion => {
                self.message(name, "Defeat Kolodion at the circle to the north first.")
            }
            ALTAR => self.arena_menu(
                name,
                id,
                0,
                "Choose a cape and staff. One pair per god.".into(),
                GODS.iter()
                    .map(|&(cape, _)| item(cape).unwrap().into())
                    .collect(),
            ),
            _ => self.training_site(name, id),
        }
        true
    }

    fn arena_menu(
        &mut self,
        name: &str,
        id: u16,
        node: u8,
        line: String,
        mut options: Vec<String>,
    ) {
        let player = self.players.get_mut(name).unwrap();
        player.dialogue = Some((id, DIALOGUE, node));
        player.pending_fletch = None;
        player.pending_lamp = None;
        player.pending_jewellery = None;
        player.pending_book = None;
        player.pending_jossik = false;
        player.shop_open = None;
        options.push("Leave".into());
        self.send_to(
            name,
            &packets::encode_dialogue(&DialogueView {
                npc_index: id,
                name: site(id).unwrap().0.into(),
                line,
                options,
            }),
        );
    }

    pub(super) fn arena_choice(&mut self, name: &str, id: u16, node: u8, choice: u8) {
        self.close_dialogue(name);
        let player = self.players.get_mut(name).unwrap();
        player.dialogue = None;
        if !at_site(player, id) {
            return;
        }
        match id {
            ALTAR if player.arenas.kolodion => {
                let mut player = player.clone();
                let Some(&(cape, staff)) = GODS.get(usize::from(choice)) else {
                    return;
                };
                if player.arenas.gods & (1 << choice) != 0 {
                    self.message(name, "You already received this pair.");
                } else if player.inventory.len() + 2 > Player::INVENTORY_CAPACITY {
                    self.message(name, "You need two free inventory slots.");
                } else {
                    player.add_item(cape, 1);
                    player.add_item(staff, 1);
                    player.arenas.gods |= 1 << choice;
                    if !self.save_reward(name, player) {
                        return;
                    }
                    self.message(
                        name,
                        &format!("You receive a {} and matching staff.", item(cape).unwrap()),
                    );
                }
            }
            SHOP => self.spend_points(name, choice),
            STATION..RETURN => self.training_choice(name, id, node, choice),
            _ => (),
        }
    }

    fn barrows_chest(&mut self, name: &str) {
        let mut player = self.players[name].clone();
        if player.arenas.crypts & ALL_CRYPTS != ALL_CRYPTS {
            let next = player.arenas.crypts.trailing_ones() as usize;
            let (label, _, x, y) = SITES[next];
            self.message(
                name,
                &format!("The chest is sealed. Try {label} at {x}, {y}."),
            );
            return;
        }
        // Reserve space before rolling so opening a full pack can't reroll loot.
        let mut rng = rand::thread_rng();
        if player.inventory.len() >= Player::INVENTORY_CAPACITY {
            self.message(name, "Make room for a piece of armour.");
            return;
        }
        let set = SETS[rng.gen_range(0..SETS.len())];
        let armour = set[rng.gen_range(0..3)];
        player.add_item(armour, 1);
        player.arenas.crypts = 0;
        let bonus = match rng.gen_range(0..8) {
            0 => (set[3], 1),
            1..=3 => (560, 20),
            4..=5 => (565, 10),
            _ => (995, 500),
        };
        let pos = player.position;
        let fits = super::pack_count(&player, bonus.0)
            .checked_add(bonus.1)
            .is_some()
            && player.add_item(bonus.0, bonus.1);
        if !self.save_reward(name, player) {
            return;
        }
        if !fits {
            self.spawn_ground_item(bonus.0, bonus.1, pos);
            self.message(name, "Your bonus loot landed at your feet.");
        }
        self.message(
            name,
            &format!(
                "You recover {}. The crypts seal themselves again.",
                item(armour).unwrap()
            ),
        );
    }
}
