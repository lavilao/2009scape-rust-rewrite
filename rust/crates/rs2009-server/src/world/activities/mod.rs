//! Native activities share dialogue routing, inventory exchanges and timed world events.
mod calendar;
mod champions;
#[cfg(test)]
mod tests;
use super::{
    chebyshev, p, pack_count, remove_items, NpcDef, Player, Position, WorldState, ITEM_COINS,
    ITEM_GRAIN,
};
pub(super) use calendar::now;
use calendar::season;
pub(super) use calendar::{scenery, Sky};
pub(super) use champions::{actor, scroll_drop};
use rs2009_protocol::{
    activities::*,
    packets::{self, skill_id, DialogueView},
};

pub(super) const DIALOGUE: u8 = 231;
const SPACE: &str = "Make room in your pack and try again.";
// Keep job IDs stable in saves. The steward offers fixed quantities and uses
// the per-item rate from the revision 530 JobManager.rewardPlayer.
const fn job(kind: &'static str, product: u16, qty: u32) -> (&'static str, u16, u32, u32) {
    (kind, product, qty, qty * 250)
}
const WORK: [(&str, u16, u32, u32); 3] = [
    job("Woodcutting", 1511, 20),
    job("Fishing", 317, 22),
    job("Harvest", ITEM_GRAIN, 10),
];
// Activity NPC offsets 0..=52 share a dialogue code. Reserve a disjoint
// set of nodes for the spotter's skill group menu and four skill pages.
const SPY_GROUPS: u8 = 64;
fn activity_id(node: u8) -> u16 {
    if node >= SPY_GROUPS {
        KEEPER
    } else {
        LARXUS + u16::from(node)
    }
}
const ALL_STAMPS: u16 = (1 << PUBS.len()) - 1;

pub(super) fn spawns() -> impl Iterator<Item = (u16, Position)> {
    let (_, holiday) = season(now());
    [
        (LARXUS, p(3191, 3356)),
        (JOBS, p(3224, 3227)),
        (GUARD, p(2544, 3568)),
        (KEEPER, p(2592, 3270)),
        (SPRITE, p(3229, 3201)),
        (HOLIDAY + holiday, p(3224, 3216)),
    ]
    .into_iter()
    .chain(
        PUBS.iter()
            .enumerate()
            .map(|(i, &(_, x, y, _))| (BAR + i as u16, p(x, y))),
    )
    .chain(
        AGENTS
            .iter()
            .enumerate()
            .map(|(i, &(_, x, y))| (PENGUIN + i as u16, p(x, y))),
    )
}

// add_item saturates existing stacks. Do not spend supplies on a partial payout.
fn room_for_stack(player: &Player, id: u16, n: u32) -> bool {
    !Player::stackable(id) || pack_count(player, id).checked_add(n).is_some()
}

fn exchange(player: &mut Player, take: &[(u16, u32)], give: &[(u16, u32)]) -> bool {
    let before = player.inventory.clone();
    for &(id, n) in take {
        if pack_count(player, id) < n {
            player.inventory = before;
            return false;
        }
        remove_items(player, id, n);
    }
    for &(id, n) in give {
        if n > 0 && (!room_for_stack(player, id, n) || !player.add_item(id, n)) {
            player.inventory = before;
            return false;
        }
    }
    true
}

impl WorldState {
    pub(super) fn check_activity_item(&self, user: &str, slot: u8) -> bool {
        let Some(player) = self.players.get(user) else {
            return false;
        };
        let Some(stack) = player.inventory.get(slot as usize) else {
            return false;
        };
        match stack.id {
            CARD => {
                let count = player.activities.stamps.count_ones();
                if let Some(&(name, x, y, cost)) =
                    PUBS.get(player.activities.stamps.trailing_ones() as usize)
                {
                    self.message(
                        user,
                        &format!("{count}/10 signed. Try {name} at {x}, {y} for {cost} coins."),
                    );
                } else {
                    self.message(user, "All ten signed! Return to the guard at 2544, 3568.");
                }
            }
            DUST => self.message(
                user,
                "Trade up to 200 stardust with the star sprite at 3229, 3201.",
            ),
            6798..=6807 => {
                let title = CHAMPIONS[(stack.id - SCROLL) as usize].1;
                self.message(
                    user,
                    &format!("Facing the {title}? Show this scroll to Larxus at 3191, 3356."),
                );
            }
            _ => return false,
        }
        true
    }

    fn activity_menu(
        &mut self,
        user: &str,
        index: u16,
        node: u8,
        line: String,
        mut options: Vec<String>,
    ) {
        let player = self.players.get_mut(user).unwrap();
        player.pending_book = None;
        player.pending_jossik = false;
        player.shop_open = None;
        player.dialogue = Some((index, DIALOGUE, node));
        options.push("Leave".into());
        self.send_to(
            user,
            &packets::encode_dialogue(&DialogueView {
                npc_index: index,
                name: npc(activity_id(node)).unwrap().into(),
                line,
                options,
            }),
        );
    }
    pub(super) fn activity_talk(&mut self, user: &str, index: u16, id: u16) -> bool {
        if npc(id).is_none()
            || (CHAMPION..HOLIDAY).contains(&id)
            || self.players[user].tutorial_step.is_some()
        {
            return false;
        }
        let player = &self.players[user];
        let a = player.activities;
        let (line, options) = match id {
            LARXUS => self.challenge_options(user),
            JOBS => {
                if let Some(&(kind, product, qty, pay)) = a.job.and_then(|i| WORK.get(i as usize)) {
                    (
                        format!(
                            "{kind} job. Deliver {qty} x {} for {pay} coins.",
                            super::item_name(product)
                        ),
                        vec!["Deliver order".into(), "Cancel job".into()],
                    )
                } else {
                    (
                        "Choose a delivery job. Bring the goods back here for payment.".into(),
                        WORK.iter()
                            .map(|&(kind, _, _, pay)| format!("{kind} ({pay} coins)"))
                            .collect(),
                    )
                }
            }
            GUARD if a.barcrawl => (
                "Your card is complete. You can enter the outpost.".into(),
                vec!["Enter the outpost".into()],
            ),
            GUARD => (
                format!(
                    "Collect all ten signatures. You have {}.",
                    a.stamps.count_ones()
                ),
                vec!["Show or collect card".into()],
            ),
            BAR..PENGUIN => (
                format!(
                    "A house special costs {} coins. Shall I sign your barcrawl card?",
                    PUBS[(id - BAR) as usize].3
                ),
                vec!["Pay and drink".into()],
            ),
            PENGUIN..CHAMPION => {
                self.spy_penguin(user, id, now());
                return true;
            }
            KEEPER => self.penguin_options(user, now()),
            SPRITE => self.star_options(user),
            HOLIDAY..STAR => (
                format!(
                    "I brought a seasonal gift for you. Would you like the {}?",
                    item(HOLIDAYS[(id - HOLIDAY) as usize].1).unwrap()
                ),
                vec!["Accept gift".into()],
            ),
            _ => return false,
        };
        self.activity_menu(user, index, (id - LARXUS) as u8, line, options);
        true
    }
    pub(super) fn activity_choice(&mut self, user: &str, index: u16, node: u8, choice: u8) {
        self.close_dialogue(user);
        let player = self.players.get_mut(user).unwrap();
        player.dialogue = None;
        let id = activity_id(node);
        if player.tutorial_step.is_some()
            || !self.npcs.iter().any(|n| {
                n.index == index
                    && n.npc_id == id
                    && n.alive()
                    && n.position.plane == player.position.plane
                    && chebyshev(&n.position, &player.position) <= 3
            })
        {
            return;
        }
        match id {
            LARXUS => self.champion_challenge(user, choice),
            JOBS => self.delivery(user, choice),
            GUARD | BAR..PENGUIN if choice == 0 => self.barcrawl(user, id),
            KEEPER => self.redeem_penguins(user, index, node, choice),
            SPRITE if choice == 0 => self.redeem_dust(user, now()),
            HOLIDAY..STAR if choice == 0 => self.gift(user, id, now()),
            _ => (),
        }
    }
    fn delivery(&mut self, user: &str, choice: u8) {
        let player = self.players.get_mut(user).unwrap();
        if let Some(job) = player.activities.job {
            if choice == 1 {
                player.activities.job = None;
                self.message(user, "Delivery cancelled.");
                return;
            }
            if choice != 0 {
                return;
            }
            let Some(&(_, product, qty, pay)) = WORK.get(job as usize) else {
                return;
            };
            if !exchange(player, &[(product, qty)], &[(ITEM_COINS, pay)]) {
                self.message(
                    user,
                    "Bring the full order in your pack and make room for payment.",
                );
                return;
            }
            player.activities.job = None;
            self.send_item_panels(user);
            self.message(
                user,
                &format!("Order delivered. You've earned {pay} coins."),
            );
        } else if let Some(&(_, product, qty, _)) = WORK.get(choice as usize) {
            player.activities.job = Some(choice);
            self.message(
                user,
                &format!("Bring me {qty} x {}.", super::item_name(product)),
            );
        }
    }
    fn barcrawl(&mut self, user: &str, id: u16) {
        let player = self.players.get_mut(user).unwrap();
        if player.activities.barcrawl {
            if id == GUARD {
                self.teleport_player_plane(user, 2542, 3569, 0, "The guard waves you through.");
            }
            return;
        }
        if id == GUARD {
            if pack_count(player, CARD) == 0 {
                if player.bank.iter().any(|s| s.id == CARD) {
                    self.message(user, "Your card is in the bank.");
                    return;
                }
                if !player.add_item(CARD, 1) {
                    self.message(user, SPACE);
                    return;
                }
            }
            let count = player.activities.stamps;
            if count == ALL_STAMPS {
                remove_items(player, CARD, 1);
                player.activities.barcrawl = true;
                self.message(
                    user,
                    "Ten signatures! Speak to me again for entry to the outpost.",
                );
            } else {
                self.message(
                    user,
                    "Check your card for the next pub. You can visit them in any order.",
                );
            }
        } else {
            let i = (id - BAR) as usize;
            let cost = PUBS[i].3;
            if pack_count(player, CARD) == 0 {
                self.message(user, "Bring a barcrawl card from the Barbarian Outpost.");
                return;
            }
            if player.activities.stamps & (1 << i) != 0 {
                self.message(user, "I've signed your card already.");
                return;
            }
            if pack_count(player, ITEM_COINS) < cost {
                self.message(user, "You don't have enough coins.");
                return;
            }
            remove_items(player, ITEM_COINS, cost);
            player.activities.stamps |= 1 << i;
            let count = player.activities.stamps.count_ones();
            self.message(
                user,
                &format!("The bartender signs your card. {count} of 10 signatures."),
            );
        }
        self.send_item_panels(user);
    }
}
