use super::*;
// Base XP per skill, indexed by invitation 6798..=6807. Verified against
// the individual 530 cchallenge NPC rewardXP calls in the reference server.
const CHAMPION_XP: [u16; CHAMPIONS.len()] = [432, 400, 280, 128, 232, 160, 480, 592, 232, 240];
const ALL: u16 = (1 << CHAMPIONS.len()) - 1;

pub(in crate::world) fn actor(id: u16) -> Option<NpcDef> {
    let name = npc(id)?;
    let (max_hp, max_hit) = match id {
        CHAMPION..QUALIFIER => (40 + (id - CHAMPION) as i16 * 4, 8),
        QUALIFIER..HOLIDAY => (16, 3),
        _ => (0, 0),
    };
    Some(NpcDef {
        name,
        max_hp,
        max_hit,
        retaliates: max_hp > 0,
        xp: 0.0,
    })
}
pub(in crate::world) fn scroll_drop(id: u16, roll: u16) -> Option<u16> {
    if roll != 0 {
        return None;
    }
    let monster = crate::npcdata::stats(id)?.name;
    let family = match monster {
        "Hill Giant" | "Hill giant" | "Moss giant" | "Fire giant" | "Ice giant" => "Giant",
        _ => monster,
    };
    let i = CHAMPIONS
        .iter()
        .position(|&(name, _, _)| name.eq_ignore_ascii_case(family))?;
    Some(SCROLL + i as u16)
}
fn next(player: &Player) -> (u16, bool) {
    let wins = player.activities.champions;
    for i in 0..CHAMPIONS.len() as u16 {
        if wins & (1 << i) == 0 && pack_count(player, SCROLL + i) > 0 {
            return (i, true);
        }
    }
    (wins.trailing_ones() as u16, false)
}
impl WorldState {
    pub(super) fn challenge_options(&self, user: &str) -> (String, Vec<String>) {
        let player = &self.players[user];
        let wins = player.activities.champions;
        if wins == ALL {
            return (
                "All ten banners are yours.".into(),
                vec!["Claim champion's cape".into()],
            );
        }
        let (i, scroll) = next(player);
        let (name, title, _) = CHAMPIONS[i as usize];
        let action = if scroll {
            format!("Challenge {title}")
        } else {
            format!("Fight {name} for a scroll")
        };
        (
            format!(
                "{} of 10 champions defeated. Bring a scroll or earn one in a qualifier.",
                wins.count_ones()
            ),
            vec![action],
        )
    }
    pub(super) fn champion_challenge(&mut self, user: &str, choice: u8) {
        if choice != 0 {
            return;
        }
        let player = self.players.get_mut(user).unwrap();
        if player.activities.champions == ALL {
            if player.activities.cape_claimed {
                self.message(user, "You already claimed your cape.");
                return;
            }
            if !player.add_item(CAPE, 1) {
                self.message(user, SPACE);
                return;
            }
            player.activities.cape_claimed = true;
            self.send_item_panels(user);
            self.message(user, "Larxus presents you with the champion's cape.");
            return;
        }
        let (i, scroll) = next(player);
        if !scroll && player.inventory.len() >= Player::INVENTORY_CAPACITY {
            self.message(user, SPACE);
            return;
        }
        self.start_encounter(user, if scroll { CHAMPION + i } else { QUALIFIER + i });
    }
    pub(in crate::world) fn activity_victory(&mut self, user: &str, id: u16) {
        let player = self.players.get_mut(user).unwrap();
        if (QUALIFIER..HOLIDAY).contains(&id) {
            let scroll = SCROLL + (id - QUALIFIER);
            if !player.add_item(scroll, 1) {
                let pos = player.position;
                self.spawn_ground_item(scroll, 1, pos);
                self.message(user, "Your invitation landed at your feet.");
            } else {
                self.send_item_panels(user);
                self.message(user, "You earned a challenge scroll. Show it to Larxus.");
            }
        } else if (CHAMPION..QUALIFIER).contains(&id) {
            let i = id - CHAMPION;
            let flag = 1 << i;
            if player.activities.champions & flag != 0 {
                return;
            }
            // Keep the invitation through timeout, defeat and reconnect. Consume it once on victory.
            if pack_count(player, SCROLL + i) == 0 {
                self.message(user, "The challenge requires the invitation in your pack.");
                return;
            }
            remove_items(player, SCROLL + i, 1);
            player.activities.champions |= flag;
            let count = player.activities.champions.count_ones();
            let xp = CHAMPION_XP[usize::from(i)];
            self.award_xp(user, skill_id::SLAYER, f64::from(xp));
            self.award_xp(user, skill_id::HITPOINTS, f64::from(xp));
            self.send_item_panels(user);
            self.message(
                user,
                &format!("Victory! {count}/10 banners. {xp} base XP in Slayer and Hitpoints. Return to Larxus."),
            );
        }
    }
}
