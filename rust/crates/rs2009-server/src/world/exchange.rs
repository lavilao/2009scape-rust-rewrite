//! The persistent books are loaded per product, in offer-id order. The matching
//! engine runs on a local copy so a failed transaction cannot change the book.
use super::{chebyshev, free_space_for, pack_count, remove_items, Player, WorldState, ITEM_COINS};
use crate::ge::{GrandExchange, Order, Trade};
use rs2009_db::{
    accounts::IronManMode,
    exchange::{self, Slot},
    GeOffer, GeOfferState, GeSide,
};
use rs2009_protocol::exchange::{catalogue, is_clerk, Exchange, Offer, SLOTS};

const UNAVAILABLE: &str = "The Grand Exchange is unavailable. Please try again.";
fn credit(s: &mut Slot, qty: u32, price: u32) {
    let o = &mut s.offer;
    o.filled += qty;
    o.state = if o.amount == o.filled {
        GeOfferState::Completed
    } else {
        GeOfferState::Active
    };
    if o.side == GeSide::Buy {
        s.items += qty;
        s.coins += u64::from(o.unit_price - price) * u64::from(qty);
    } else {
        s.coins += u64::from(price) * u64::from(qty);
    }
}
fn collect(player: &mut Player, s: &mut Slot) -> bool {
    let coins = (s
        .coins
        .min(u64::from(u32::MAX - pack_count(player, ITEM_COINS)))) as u32;
    let mut collected = false;
    if coins > 0 && player.add_item(ITEM_COINS, coins) {
        s.coins -= u64::from(coins);
        collected = true;
    }
    let id = s.offer.item_id;
    let fit = s
        .items
        .min(free_space_for(player, id))
        .min(u32::MAX - pack_count(player, id));
    if fit > 0 {
        if Player::stackable(id) {
            player.add_item(id, fit);
        } else {
            for _ in 0..fit {
                player.add_item(id, 1);
            }
        }
        s.items -= fit;
        collected = true;
    }
    collected
}
impl WorldState {
    pub(super) fn show_exchange(&self, name: &str, open: bool) {
        let Some(player) = self.players.get(name) else {
            return;
        };
        let Ok(slots) = exchange::slots(&self.db, player.uid) else {
            self.message(name, UNAVAILABLE);
            return;
        };
        let offers = slots
            .into_iter()
            .map(|s| {
                let o = s.offer;
                Offer {
                    slot: s.index,
                    id: o.id,
                    buy: o.side == GeSide::Buy,
                    item: o.item_id,
                    quantity: o.amount,
                    price: o.unit_price,
                    filled: o.filled,
                    cancelled: o.state == GeOfferState::Cancelled,
                    items: s.items,
                    coins: s.coins,
                }
            })
            .collect();
        self.send_to(name, &Exchange { open, offers }.frame());
    }
    fn at_exchange(&self, name: &str) -> bool {
        let pos = self.players[name].position;
        self.npcs.iter().any(|n| {
            is_clerk(n.npc_id)
                && n.alive()
                && n.position.plane == pos.plane
                && chebyshev(&n.position, &pos) <= 3
        })
    }
    pub(super) fn exchange_action(&mut self, name: &str, args: &str) {
        if !self.players.contains_key(name) {
            return;
        }
        if !self.at_exchange(name) {
            self.message(name, "Talk to a Grand Exchange clerk in Varrock first.");
            return;
        }
        if self.trade_index(name).is_some() {
            self.message(name, "Finish your trade first.");
            return;
        }
        let parts: Vec<_> = args.split_whitespace().collect();
        let result = match parts.as_slice() {
            [side @ ("buy" | "sell"), slot, item, qty, price] => {
                match (slot.parse(), item.parse(), qty.parse(), price.parse()) {
                    (Ok(slot), Ok(item), Ok(qty), Ok(price)) => self
                        .place_exchange(
                            name,
                            slot,
                            item,
                            if *side == "buy" {
                                GeSide::Buy
                            } else {
                                GeSide::Sell
                            },
                            qty,
                            price,
                        )
                        .map(|_| ()),
                    _ => Err("Invalid item, quantity or price."),
                }
            }
            [op @ ("cancel" | "collect"), id] => {
                self.take_exchange(name, id.parse().unwrap_or(-1), *op == "cancel")
            }
            [] => Ok(()),
            _ => Err("Select an offer at the Grand Exchange."),
        };
        if let Err(reason) = result {
            self.message(name, reason);
        }
        self.show_exchange(name, true);
    }
    fn place_exchange(
        &mut self,
        name: &str,
        index: u8,
        item: u16,
        side: GeSide,
        amount: u32,
        unit_price: u32,
    ) -> Result<Vec<Trade>, &'static str> {
        let mut player = self.players[name].clone();
        let uid = player.uid;
        if player.iron_man_mode != IronManMode::None {
            return Err("Ironmen cannot use the Grand Exchange.");
        }
        let product = catalogue()
            .get(&item)
            .ok_or("That item cannot be exchanged.")?;
        if index >= SLOTS
            || exchange::slots(&self.db, uid)
                .map_err(|_| UNAVAILABLE)?
                .iter()
                .any(|s| s.index == index)
        {
            return Err("Choose an empty offer slot.");
        }
        let total = amount
            .checked_mul(unit_price)
            .filter(|&n| n > 0 && n <= i32::MAX as u32)
            .ok_or("Invalid offer total.")?;
        if side == GeSide::Buy && amount > product.limit {
            return Err("That exceeds this item's buy limit.");
        }
        let (payment, units) = if side == GeSide::Buy {
            (ITEM_COINS, total)
        } else {
            (item, amount)
        };
        if pack_count(&player, payment) < units {
            return Err("You don't have enough coins or items in your backpack.");
        }
        remove_items(&mut player, payment, units);
        let mut taker = Slot {
            index,
            items: 0,
            coins: 0,
            offer: GeOffer {
                id: 0,
                uid,
                item_id: item,
                side,
                amount,
                unit_price,
                filled: 0,
                state: GeOfferState::Pending,
            },
        };
        let mut engine = GrandExchange::new(self.ge.autostock_uid);
        engine.guide_prices.insert(item, product.price);
        let mut makers = exchange::open_for_item(&self.db, item).map_err(|_| UNAVAILABLE)?;
        makers.retain(|s| s.offer.uid != uid && s.offer.side != side);
        for m in &makers {
            let o = &m.offer;
            engine.books.entry(item).or_default().insert(
                o.side,
                Order {
                    offer_id: o.id,
                    uid: o.uid,
                    amount: o.amount,
                    filled: o.filled,
                    unit_price: o.unit_price,
                },
            );
        }
        let trades = engine.place_order(uid, item, side, amount, unit_price, true);
        let mut changed = Vec::new();
        for trade in &trades {
            credit(&mut taker, trade.amount, trade.unit_price);
            if let Some(id) = trade.maker_offer {
                let mut maker = makers
                    .iter()
                    .find(|s| s.offer.id == id)
                    .ok_or(UNAVAILABLE)?
                    .clone();
                credit(&mut maker, trade.amount, trade.unit_price);
                changed.push(maker);
            }
        }
        exchange::settle(&self.db, &player.to_save(), &taker, &changed).map_err(|_| UNAVAILABLE)?;
        self.players.get_mut(name).unwrap().inventory = player.inventory;
        self.ge.trades_executed += trades.len() as u64;
        self.send_item_panels(name);
        for (other, p) in &self.players {
            if changed.iter().any(|m| m.offer.uid == p.uid) {
                self.show_exchange(other, false);
                self.message(other, "One of your Grand Exchange offers has been updated.");
            }
        }
        Ok(trades)
    }
    fn take_exchange(&mut self, name: &str, id: i64, cancel: bool) -> Result<(), &'static str> {
        let mut player = self.players[name].clone();
        let mut s = exchange::slots(&self.db, player.uid)
            .map_err(|_| UNAVAILABLE)?
            .into_iter()
            .find(|s| s.offer.id == id)
            .ok_or("That offer is no longer available.")?;
        if cancel {
            if !s.pending() {
                return Err("That offer has already ended.");
            }
            let left = s.offer.amount - s.offer.filled;
            match s.offer.side {
                GeSide::Buy => s.coins += u64::from(left) * u64::from(s.offer.unit_price),
                GeSide::Sell => s.items += left,
            }
            s.offer.state = GeOfferState::Cancelled;
        }
        if !collect(&mut player, &mut s) && !cancel {
            return Err("Nothing to collect or your backpack is full.");
        }
        exchange::settle(&self.db, &player.to_save(), &s, &[]).map_err(|_| UNAVAILABLE)?;
        self.players.get_mut(name).unwrap().inventory = player.inventory;
        self.send_item_panels(name);
        Ok(())
    }
    /// Programmatic equivalent of placing an offer in the first free slot.
    pub fn ge_place_order(
        &mut self,
        name: &str,
        item: u16,
        side: GeSide,
        amount: u32,
        price: u32,
    ) -> Option<Vec<Trade>> {
        let uid = self.players.get(name)?.uid;
        if self.trade_index(name).is_some() {
            return None;
        }
        let slots = exchange::slots(&self.db, uid).ok()?;
        let index = (0..SLOTS).find(|&n| !slots.iter().any(|s| s.index == n))?;
        self.place_exchange(name, index, item, side, amount, price)
            .ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rs2009_db::{saves::ItemStack, Db};
    fn slots(w: &WorldState, name: &str) -> Vec<Slot> {
        exchange::slots(&w.db, w.players[name].uid).unwrap()
    }
    fn world() -> WorldState {
        let mut w = WorldState::new(Default::default(), Db::open_in_memory().unwrap());
        w.login_player("buyer", "pw").unwrap();
        let p = w.players.get_mut("buyer").unwrap();
        p.inventory = vec![ItemStack {
            id: 995,
            amount: 10000,
        }];
        w
    }
    #[test]
    fn exchange_clerk_and_autostock_collect_price_improvement() {
        let mut w = world();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        w.attach_session("buyer", tx);
        w.chat("buyer", "::ge buy 0 1511 1 130");
        assert!(slots(&w, "buyer").is_empty());
        let n = w.npcs.iter().find(|n| is_clerk(n.npc_id)).unwrap();
        let index = n.index;
        assert!(n.position.x.abs_diff(3164) < 3 && n.position.y.abs_diff(3490) < 3);
        w.players.get_mut("buyer").unwrap().position = n.position;
        assert!(w.talk_to("buyer", index));
        let mut opened = false;
        while let Ok(frame) = rx.try_recv() {
            if frame[0] == rs2009_protocol::exchange::OPCODE_EXCHANGE {
                let view: Exchange = serde_json::from_slice(&frame[1..]).unwrap();
                opened = view.open && view.offers.is_empty();
            }
        }
        assert!(opened);
        w.chat("buyer", "::ge buy 5 1511 3 130");
        let s = slots(&w, "buyer").pop().unwrap();
        assert_eq!((s.index, s.items, s.coins), (5, 3, 30));
        assert_eq!(pack_count(&w.players["buyer"], 995), 9610);
        w.chat("buyer", &format!("::ge collect {}", s.offer.id));
        assert_eq!(pack_count(&w.players["buyer"], 995), 9640);
        assert_eq!(pack_count(&w.players["buyer"], 1511), 3);
        assert!(slots(&w, "buyer").is_empty());
        assert!(w.take_exchange("buyer", s.offer.id, false).is_err());
        w.chat("buyer", "::ge buy 5 1511 2 100");
        let id = slots(&w, "buyer")[0].offer.id;
        assert_eq!(pack_count(&w.players["buyer"], 995), 9440);
        w.chat("buyer", &format!("::ge cancel {id}"));
        assert_eq!(pack_count(&w.players["buyer"], 995), 9640);
        assert!(slots(&w, "buyer").is_empty());
    }
    #[test]
    fn exchange_offline_maker_partial_fill_restarts_and_full_inventory() {
        let mut w = world();
        w.login_player("seller", "pw").unwrap();
        let p = w.players.get_mut("seller").unwrap();
        p.inventory = vec![ItemStack {
            id: 1511,
            amount: 3,
        }];
        w.place_exchange("seller", 0, 1511, GeSide::Sell, 3, 150)
            .unwrap();
        let id = slots(&w, "seller")[0].offer.id;
        w.logout_player("seller").unwrap();
        let trades = w
            .place_exchange("buyer", 0, 1511, GeSide::Buy, 2, 180)
            .unwrap();
        assert_eq!(trades[0].maker_offer, Some(id));
        let mut w = WorldState::new(Default::default(), w.db);
        w.login_player("seller", "pw").unwrap();
        w.login_player("buyer", "pw").unwrap();
        let seller = slots(&w, "seller").pop().unwrap();
        assert_eq!((seller.offer.filled, seller.coins), (2, 300));
        assert!(w.take_exchange("buyer", id, true).is_err());
        w.take_exchange("seller", id, true).unwrap();
        assert_eq!(pack_count(&w.players["seller"], 995), 300);
        assert_eq!(pack_count(&w.players["seller"], 1511), 1);
        let bid = slots(&w, "buyer")[0].offer.id;
        let p = w.players.get_mut("buyer").unwrap();
        p.inventory.resize(27, ItemStack { id: 123, amount: 1 });
        w.take_exchange("buyer", bid, false).unwrap();
        assert_eq!(pack_count(&w.players["buyer"], 995), 9700);
        assert_eq!(slots(&w, "buyer")[0].items, 1);
        assert!(w.take_exchange("buyer", bid, false).is_err());
        w.players.get_mut("buyer").unwrap().inventory.remove(1);
        w.take_exchange("buyer", bid, false).unwrap();
        assert_eq!(pack_count(&w.players["buyer"], 1511), 2);
        assert!(slots(&w, "buyer").is_empty());
    }
    #[test]
    fn exchange_rejects_invalid_offers_and_rolls_back_slot_conflicts() {
        let mut w = world();
        for (item, qty, price) in [
            (995, 1, 1),
            (1511, 0, 1),
            (1511, u32::MAX, 4),
            (1511, 100, 200),
        ] {
            assert!(w
                .place_exchange("buyer", 0, item, GeSide::Buy, qty, price)
                .is_err());
        }
        for i in 0..SLOTS {
            w.place_exchange("buyer", i, 1511, GeSide::Buy, 1, 10)
                .unwrap();
        }
        assert!(w
            .ge_place_order("buyer", 1511, GeSide::Buy, 1, 10)
            .is_none());
        let mut duplicate = slots(&w, "buyer")[0].clone();
        duplicate.offer.id = 0;
        let p = &w.players["buyer"];
        let mut save = p.to_save();
        save.inventory.clear();
        assert!(exchange::settle(&w.db, &save, &duplicate, &[]).is_err());
        assert_eq!(
            rs2009_db::saves::load_save(&w.db, p.uid)
                .unwrap()
                .unwrap()
                .inventory[0]
                .amount,
            9940
        );
        assert_eq!(
            rs2009_db::ge::offers_for_player(&w.db, p.uid)
                .unwrap()
                .len(),
            6
        );
    }
}
