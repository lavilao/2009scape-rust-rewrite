//! Post-quest services from 88f3482; integration and source ledger in docs/kandarin-unlocks.md.
use super::*;
use rs2009_db::saves::ItemStack;

pub(in crate::world) const DIALOGUE: u8 = 250;
const BERT: (u16, u16, u16) = (61918, 2549, 3101);
const THORMAC: (u16, u16, u16) = (389, 2704, 3405);
const NULODION: (u16, u16, u16) = (61922, 3012, 3451);
const STAFFS: [(u16, u16); 4] = [(1397, 1405), (1395, 1403), (1399, 1407), (1393, 1401)];
const PARTS: [u16; 4] = [6, 8, 10, 12];
// Surface-to-surface links retain the native condensed-route convention.
// IDs55/57 and9738/9330 are source scenery IDs; positions are native integration sites.
const LINKS: [(u16, u16, u16, u16, u16, u8); 4] = [
    (55, 2818, 3485, 2876, 3479, 53),
    (57, 2876, 3479, 2818, 3485, 53),
    (9738, 2558, 3301, 2556, 3301, 50),
    (9330, 2557, 3301, 2559, 3301, 50),
];
pub(in crate::world) fn sites(objects: bool) -> impl Iterator<Item = (u16, Position)> {
    let actors = [BERT, THORMAC, NULODION];
    let rows: Vec<_> = if objects {
        LINKS
            .iter()
            .map(|&(id, x, y, _, _, _)| (id, tile(x, y)))
            .collect()
    } else {
        actors
            .into_iter()
            .map(|(id, x, y)| (id, tile(x, y)))
            .collect()
    };
    rows.into_iter()
}
fn actor(node: u8) -> Option<((u16, u16, u16), u8)> {
    Some(match node {
        0 => (BERT, 62),
        1 => (THORMAC, 60),
        2 | 3 => (NULODION, 64),
        _ => return None,
    })
}
fn today() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        / 86_400
}
/// Pinned Shop.kt262–273: integer percent then ceil(value * percent/100).
fn cannon_part_price(default: u32, current: u32) -> u32 {
    let percent = if default == 0 || current >= default {
        100
    } else if current == 0 {
        130
    } else {
        130 - 30 * current / default
    };
    (187_500u64 * u64::from(percent)).div_ceil(100) as u32
}
impl WorldState {
    /// Source-price override for global shop138 panels and buy transactions.
    pub(in crate::world) fn kandarin_cannon_price(&self, shop: usize, item: u16) -> Option<u32> {
        let def = crate::shops::shops().get(shop)?;
        if !def.npcs.contains(&209) || !PARTS.contains(&item) {
            return None;
        }
        Some(cannon_part_price(
            def.item(item)?.default_amount,
            self.shop_main_stock(shop, item),
        ))
    }

    /// Guard the existing source shop209 as well as the native dialogue route.
    /// Call from shop_action before any shop mutation, and before opening shop138.
    pub(in crate::world) fn kandarin_cannon_shop_allowed(
        &self,
        user: &str,
        index: u16,
        shop: usize,
    ) -> bool {
        let Some(def) = crate::shops::shops().get(shop) else {
            return true;
        };
        if !def.npcs.contains(&209) {
            return true;
        }
        let Some(p) = self.players.get(user) else {
            return false;
        };
        p.tutorial_step.is_none()
            && p.current_hp > 0
            && p.stage(64) == STAGE_COMPLETE
            && self.npcs.iter().any(|n| {
                n.index == index
                    && matches!(n.npc_id, 209 | 61922)
                    && n.alive()
                    && n.position.plane == p.position.plane
                    && chebyshev(&p.position, &n.position) <= 3
            })
    }
    fn kandarin_service_near(&self, user: &str, index: u16, node: u8) -> bool {
        let Some(((id, x, y), quest)) = actor(node) else {
            return false;
        };
        let Some(p) = self.players.get(user) else {
            return false;
        };
        p.tutorial_step.is_none()
            && p.current_hp > 0
            && p.stage(quest) == STAGE_COMPLETE
            && p.position.plane == 0
            && chebyshev(&p.position, &tile(x, y)) <= 3
            && self.npcs.iter().any(|n| {
                n.index == index && n.npc_id == id && n.alive() && n.position == tile(x, y)
            })
    }
    fn kandarin_service_menu(&mut self, user: &str, index: u16, node: u8) {
        let (name, line, choices): (&str, &str, &[&str]) = match node {
            0 => (
                "Bert",
                "Would you like your daily 84 buckets of sand delivered to your bank?",
                &["Please deliver my sand.", "No, thanks."],
            ),
            1 => (
                "Thormac",
                "Enchant one battlestaff for 40,000 coins. Bring the staff and coins in your pack.",
                &[
                    "Air battlestaff",
                    "Water battlestaff",
                    "Earth battlestaff",
                    "Fire battlestaff",
                ],
            ),
            2 => (
                "Nulodion",
                "The full multicannon costs 750,000 coins. Separate parts are available too.",
                &[
                    "Buy a complete cannon.",
                    "Buy a separate part.",
                    "No, thanks.",
                ],
            ),
            3 => (
                "Nulodion",
                "Choose one part. Prices rise as the shop stock falls.",
                &[
                    "Cannon base",
                    "Cannon stand",
                    "Cannon barrels",
                    "Cannon furnace",
                ],
            ),
            _ => return,
        };
        let options = if node == 3 {
            let shop = crate::shops::shop_of_npc(209);
            choices
                .iter()
                .zip(PARTS)
                .map(|(name, item)| {
                    let main = shop.map(|i| self.shop_main_stock(i, item)).unwrap_or(0);
                    let price = cannon_part_price(5, main);
                    format!("{name} ({price} coins)")
                })
                .collect()
        } else {
            choices.iter().map(|s| (*s).into()).collect()
        };
        let p = self.players.get_mut(user).unwrap();
        p.dialogue = Some((index, DIALOGUE, node));
        p.pending_fletch = None;
        p.pending_lamp = None;
        p.pending_jewellery = None;
        p.pending_book = None;
        p.shop_open = None;
        self.send_to(
            user,
            &packets::encode_dialogue(&packets::DialogueView {
                npc_index: index,
                name: name.into(),
                line: line.into(),
                options,
            }),
        );
    }
    pub(in crate::world) fn kandarin_unlock_talk(
        &mut self,
        user: &str,
        id: u16,
        pos: Position,
        index: u16,
    ) -> bool {
        let node = match (id, pos.x, pos.y, pos.plane) {
            (61918, 2549, 3101, 0) => 0,
            (389, 2704, 3405, 0) => 1,
            (61922, 3012, 3451, 0) => 2,
            _ => return false,
        };
        // Incomplete quests keep their existing adventure dialogue.
        if !self.kandarin_service_near(user, index, node) {
            return false;
        }
        self.kandarin_service_menu(user, index, node);
        true
    }
    /// Consumes the exact menu before any mutation; a repeated reply has no effect.
    pub(in crate::world) fn kandarin_unlock_reply(
        &mut self,
        user: &str,
        index: u16,
        node: u8,
        choice: u8,
    ) -> bool {
        let Some(p) = self.players.get_mut(user) else {
            return false;
        };
        if p.dialogue != Some((index, DIALOGUE, node)) {
            return false;
        }
        p.dialogue = None;
        self.close_dialogue(user);
        if !self.kandarin_service_near(user, index, node) {
            return true;
        }
        match (node, choice) {
            (0, 0) => {
                self.kandarin_deliver_sand(user, today());
            }
            (1, n @ 0..=3) => {
                let (basic, enchanted) = STAFFS[n as usize];
                self.kandarin_service_exchange(
                    user,
                    &[(995, 40_000), (basic, 1)],
                    &[(enchanted, 1)],
                );
            }
            (2, 0) => {
                self.kandarin_service_exchange(
                    user,
                    &[(995, 750_000)],
                    &[(6, 1), (8, 1), (10, 1), (12, 1)],
                );
            }
            (2, 1) => self.kandarin_service_menu(user, index, 3),
            (3, n @ 0..=3) => {
                let item = PARTS[n as usize];
                let Some(shop) = crate::shops::shop_of_npc(209) else {
                    return true;
                };
                let default = crate::shops::shops()[shop]
                    .item(item)
                    .map(|i| i.default_amount)
                    .unwrap_or(5);
                let main = self.shop_main_stock(shop, item);
                // Pinned item configs: all four parts have base shop_price187500.
                let price = cannon_part_price(default, main);
                if self.shop_stock(shop, item) == 0 {
                    self.message(user, "The shop has run out of that part.");
                } else if self.kandarin_service_exchange(user, &[(995, price)], &[(item, 1)]) {
                    let player_stock = self
                        .shop_player_stock
                        .get(&(shop, item))
                        .copied()
                        .unwrap_or(0);
                    if player_stock > 0 {
                        self.shop_player_stock
                            .insert((shop, item), player_stock - 1);
                    } else {
                        *self.shop_sold.entry((shop, item)).or_insert(0) += 1;
                    }
                }
            }
            _ => {}
        }
        true
    }
    fn kandarin_service_exchange(
        &mut self,
        user: &str,
        take: &[(u16, u32)],
        give: &[(u16, u32)],
    ) -> bool {
        let p = self.players.get_mut(user).unwrap();
        if take.iter().any(|&(id, n)| p.inventory_count(id) < n) {
            self.message(user, "Bring the required items and coins in your pack.");
            return false;
        }
        let before = p.inventory.clone();
        for &(id, n) in take {
            remove_items(p, id, n);
        }
        for &(id, n) in give {
            let ok = if Player::stackable(id) {
                p.add_item(id, n)
            } else {
                (0..n).all(|_| p.add_item(id, 1))
            };
            if !ok {
                p.inventory = before;
                self.message(user, "Free space in your pack and try again.");
                return false;
            }
        }
        self.send_item_panels(user);
        true
    }
    /// The timestamp commits only after the complete bank delivery succeeds.
    fn kandarin_deliver_sand(&mut self, user: &str, day: u64) -> bool {
        let p = self.players.get_mut(user).unwrap();
        if p.stage(62) != STAGE_COMPLETE || p.activities.bert_next > day.saturating_mul(86_400) {
            self.message(user, "Come back tomorrow for more sand.");
            return false;
        }
        if let Some(row) = p.bank.iter_mut().find(|s| s.id == 1783) {
            let Some(amount) = row.amount.checked_add(84) else {
                self.message(user, "Your bank cannot hold more sand.");
                return false;
            };
            row.amount = amount;
        } else {
            if p.bank.len() >= packets::BANK_CAPACITY {
                self.message(user, "Free a space in your bank and ask Bert again.");
                return false;
            }
            p.bank.push(ItemStack {
                id: 1783,
                amount: 84,
            });
        }
        p.activities.bert_next = day.saturating_add(1).saturating_mul(86_400);
        self.send_bank_panel(user);
        self.message(user, "Bert delivers 84 buckets of sand to your bank.");
        true
    }
    pub(in crate::world) fn kandarin_unlock_object(
        &mut self,
        user: &str,
        id: u16,
        pos: Position,
    ) -> bool {
        let Some(&(_, _, _, x, y, quest)) = LINKS
            .iter()
            .find(|&&(n, x, y, _, _, _)| n == id && pos == tile(x, y))
        else {
            return false;
        };
        let Some(p) = self.players.get(user) else {
            return false;
        };
        if p.position.plane != 0
            || p.tutorial_step.is_some()
            || p.current_hp <= 0
            || chebyshev(&p.position, &pos) > 1
        {
            return true;
        }
        if p.stage(quest) != STAGE_COMPLETE {
            self.message(
                user,
                if quest == 53 {
                    "Win the Fishing Contest before using the dwarves' tunnel."
                } else {
                    "Complete Biohazard before using the West Ardougne gates."
                },
            );
            return true;
        }
        self.players.get_mut(user).unwrap().dialogue = None;
        self.teleport_player_plane(user, x, y, 0, "You pass through to the other side.");
        true
    }
}
#[cfg(test)]
mod tests;
