//! Grand Exchange order book — real matching engine.
//!
//! Replaces the old "instant fill at guide price" stub:
//! * **price-time priority**: best price first, FIFO within a price level
//! * **partial fills** are normal; offers stay open until amount is filled
//! * **autostock**: a liquidity provider trades at the guide price so solo
//!   players always have a counterparty
//! * offers persist through `rs2009-db::ge` so restarts keep the book

use rs2009_db::ge::{GeOfferState, GeSide};
use rs2009_db::Db;
use std::collections::BTreeMap;

/// Default guide prices seeded like upstream's singleplayer edition.
pub fn seeded_guide_prices() -> BTreeMap<u16, u32> {
    BTreeMap::from([
        (1511, 24),        // Logs
        (436, 55),         // Copper ore
        (438, 5),          // Tin ore
        (317, 18),         // Raw shrimps
        (556, 12),         // Air rune
        (558, 13),         // Mind rune
        (995, 1),          // Coins
        (2138, 30),        // Raw chicken
        (4151, 1_650_000), // Abyssal whip
        (1163, 24_640),    // Rune full helm
        (1165, 18_720),    // Mithril full helm
        (841, 26),         // Shortbow
        (882, 2),          // Bronze arrow
        (1351, 16),        // Bronze axe
        (1265, 2),         // Bronze pickaxe
    ])
}

/// One open order on the book.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Order {
    pub offer_id: i64,
    pub uid: i64,
    pub amount: u32,
    pub filled: u32,
    pub unit_price: u32,
}

impl Order {
    pub fn remaining(&self) -> u32 {
        self.amount.saturating_sub(self.filled)
    }
}

/// A matched trade.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Trade {
    /// None for the virtual autostock counterparty.
    pub maker_offer: Option<i64>,
    pub buyer_uid: i64,
    pub seller_uid: i64,
    pub item_id: u16,
    pub amount: u32,
    /// Price per item actually paid (maker side's price).
    pub unit_price: u32,
}

/// The book for one item.
#[derive(Debug, Default)]
pub struct ItemBook {
    /// Bids: highest price first, FIFO within a price.
    pub buys: Vec<Order>,
    /// Asks: lowest price first, FIFO within a price.
    pub sells: Vec<Order>,
}

impl ItemBook {
    /// Inserts an order keeping price-time ordering (buys: highest price
    /// first; sells: lowest price first; FIFO within a price level).
    pub fn insert(&mut self, side: GeSide, order: Order) {
        // Position = first index where the existing order is STRICTLY worse
        // than the new one; equal prices keep FIFO (existing stay ahead).
        let worse_than = match side {
            GeSide::Buy => |a: &Order, b: &Order| a.unit_price < b.unit_price,
            GeSide::Sell => |a: &Order, b: &Order| a.unit_price > b.unit_price,
        };
        let book = match side {
            GeSide::Buy => &mut self.buys,
            GeSide::Sell => &mut self.sells,
        };
        let pos = book
            .iter()
            .position(|o| worse_than(o, &order))
            .unwrap_or(book.len());
        book.insert(pos, order);
    }

    /// Match a new order against the opposing side. Returns trades executed
    /// (and mutates opposing orders' fills). Does NOT insert the remainder —
    /// the caller decides (open vs autostock vs cancel).
    pub fn match_against(&mut self, side: GeSide, order: &Order) -> Vec<Trade> {
        let mut trades = Vec::new();
        let mut remaining = order.remaining();
        let opposing = match side {
            GeSide::Buy => &mut self.sells,
            GeSide::Sell => &mut self.buys,
        };
        let price_ok = |maker: &Order, taker: &Order| match side {
            GeSide::Buy => maker.unit_price <= taker.unit_price,
            GeSide::Sell => maker.unit_price >= taker.unit_price,
        };
        while remaining > 0 {
            // find first opposing order that (a) has remaining stock and
            // (b) satisfies the price condition
            let Some(idx) = opposing
                .iter()
                .position(|m| m.remaining() > 0 && price_ok(m, order))
            else {
                break;
            };
            let maker = &mut opposing[idx];
            let qty = remaining.min(maker.remaining());
            maker.filled += qty;
            remaining -= qty;
            let (buyer_uid, seller_uid) = match side {
                GeSide::Buy => (order.uid, maker.uid),
                GeSide::Sell => (maker.uid, order.uid),
            };
            trades.push(Trade {
                maker_offer: Some(maker.offer_id),
                buyer_uid,
                seller_uid,
                item_id: 0, // caller stamps the item id (book is per-item)
                amount: qty,
                unit_price: maker.unit_price,
            });
        }
        trades
    }

    /// Removes fully filled orders from the book.
    pub fn prune_filled(&mut self) {
        self.buys.retain(|o| o.remaining() > 0);
        self.sells.retain(|o| o.remaining() > 0);
    }
}

/// The Grand Exchange engine: all items' books plus autostock liquidity.
pub struct GrandExchange {
    pub guide_prices: BTreeMap<u16, u32>,
    pub books: BTreeMap<u16, ItemBook>,
    /// Autostock provider account id (server-owned virtual account).
    pub autostock_uid: i64,
    /// Total trades executed since boot (test/debug counter).
    pub trades_executed: u64,
}

impl GrandExchange {
    pub fn new(autostock_uid: i64) -> Self {
        Self {
            guide_prices: seeded_guide_prices(),
            books: BTreeMap::new(),
            autostock_uid,
            trades_executed: 0,
        }
    }

    fn book(&mut self, item_id: u16) -> &mut ItemBook {
        self.books.entry(item_id).or_default()
    }

    /// Places and matches a buy or sell order immediately; remaining qty is
    /// kept on the book (and optionally autostock-filled). Returns trades.
    pub fn place_order(
        &mut self,
        uid: i64,
        item_id: u16,
        side: GeSide,
        amount: u32,
        unit_price: u32,
        autostock: bool,
    ) -> Vec<Trade> {
        let mut order = Order {
            offer_id: 0,
            uid,
            amount,
            filled: 0,
            unit_price,
        };
        let mut trades = self.book(item_id).match_against(side, &order);
        for trade in &mut trades {
            trade.item_id = item_id;
        }
        order.filled = trades.iter().map(|t| t.amount).sum();
        self.trades_executed += trades.len() as u64;

        let remaining = order.remaining();
        if remaining > 0 {
            if autostock {
                // Autostock fills at the guide price if it satisfies the order.
                let guide = *self.guide_prices.get(&item_id).unwrap_or(&unit_price);
                let fills = match side {
                    GeSide::Buy if unit_price >= guide => remaining,
                    GeSide::Sell if unit_price <= guide => remaining,
                    _ => 0,
                };
                if fills > 0 {
                    trades.push(Trade {
                        maker_offer: None,
                        buyer_uid: match side {
                            GeSide::Buy => uid,
                            GeSide::Sell => self.autostock_uid,
                        },
                        seller_uid: match side {
                            GeSide::Buy => self.autostock_uid,
                            GeSide::Sell => uid,
                        },
                        item_id,
                        amount: fills,
                        unit_price: guide,
                    });
                    order.filled += fills;
                    self.trades_executed += 1;
                }
            }
            if order.remaining() > 0 {
                // keep the remainder open on the book
                self.book(item_id).insert(
                    side,
                    Order {
                        offer_id: order.offer_id,
                        uid,
                        amount: order.amount,
                        filled: order.filled,
                        unit_price,
                    },
                );
            }
        }
        self.book(item_id).prune_filled();
        trades
    }

    /// Cancels an open order; returns true if it was on the book.
    pub fn cancel(&mut self, item_id: u16, offer_id: i64) -> bool {
        let book = self.book(item_id);
        let before_buys = book.buys.len();
        let before_sells = book.sells.len();
        book.buys.retain(|o| o.offer_id != offer_id);
        book.sells.retain(|o| o.offer_id != offer_id);
        book.buys.len() != before_buys || book.sells.len() != before_sells
    }

    /// Current spread: (best_bid, best_ask) if present.
    pub fn spread(&self, item_id: u16) -> Option<(u32, u32)> {
        let book = self.books.get(&item_id)?;
        Some((
            book.buys.first()?.unit_price,
            book.sells.first()?.unit_price,
        ))
    }
}

/// Persists an offer row to the database.
pub fn persist_offer(
    db: &Db,
    uid: i64,
    item_id: u16,
    side: GeSide,
    amount: u32,
    unit_price: u32,
    filled: u32,
    state: GeOfferState,
) -> Result<i64, rs2009_db::DbError> {
    let offer = rs2009_db::ge::insert_offer(db, uid, item_id, side, amount, unit_price)?;
    let mut updated = offer;
    updated.filled = filled;
    updated.state = state;
    rs2009_db::ge::update_offer(db, &updated)?;
    Ok(updated.id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buy_matches_cheapest_sell_first() {
        let mut ge = GrandExchange::new(0);
        ge.books.entry(1511u16).or_default().insert(
            GeSide::Sell,
            Order {
                offer_id: 1,
                uid: 10,
                amount: 10,
                filled: 0,
                unit_price: 30,
            },
        );
        ge.books.entry(1511u16).or_default().insert(
            GeSide::Sell,
            Order {
                offer_id: 2,
                uid: 11,
                amount: 10,
                filled: 0,
                unit_price: 24,
            },
        );
        let trades = ge.place_order(1, 1511, GeSide::Buy, 5, 30, false);
        assert_eq!(trades.len(), 1);
        assert_eq!(trades[0].seller_uid, 11, "cheapest ask first");
        assert_eq!(trades[0].unit_price, 24, "maker's price");
        assert_eq!(trades[0].amount, 5);
    }

    #[test]
    fn partial_fill_keeps_offer_open() {
        let mut ge = GrandExchange::new(0);
        ge.place_order(10, 1511, GeSide::Sell, 10, 24, false);
        let trades = ge.place_order(1, 1511, GeSide::Buy, 3, 24, false);
        assert_eq!(trades.len(), 1);
        assert_eq!(trades[0].amount, 3);
        // 7 remaining on the book, 3 filled on the maker order
        let book = ge.books.get(&1511).unwrap();
        assert_eq!(book.sells.len(), 1);
        assert_eq!(book.sells[0].filled, 3);
        assert_eq!(book.sells[0].remaining(), 7);
    }

    #[test]
    fn price_time_priority_within_same_price() {
        let mut ge = GrandExchange::new(0);
        ge.books.entry(436u16).or_default().insert(
            GeSide::Sell,
            Order {
                offer_id: 1,
                uid: 10,
                amount: 2,
                filled: 0,
                unit_price: 55,
            },
        );
        ge.books.entry(436u16).or_default().insert(
            GeSide::Sell,
            Order {
                offer_id: 2,
                uid: 11,
                amount: 2,
                filled: 0,
                unit_price: 55,
            },
        );
        let trades = ge.place_order(1, 436, GeSide::Buy, 3, 55, false);
        // one trade per maker: uid 10 fills 2, uid 11 fills 1
        assert_eq!(trades.len(), 2);
        assert_eq!(
            trades[0].seller_uid, 10,
            "earlier order first at same price"
        );
        assert_eq!(trades[0].amount, 2, "only the first maker's stock");
        assert_eq!(trades[1].seller_uid, 11);
        assert_eq!(trades[1].amount, 1);
        // the second maker's remainder stays open
        let book = ge.books.get(&436).unwrap();
        assert_eq!(book.sells.len(), 1);
        assert_eq!(book.sells[0].uid, 11);
        assert_eq!(book.sells[0].remaining(), 1);
    }

    #[test]
    fn autostock_fills_buy_at_guide_price() {
        let mut ge = GrandExchange::new(777);
        let trades = ge.place_order(1, 1511, GeSide::Buy, 4, 24, true);
        assert_eq!(trades.len(), 1);
        assert_eq!(trades[0].seller_uid, 777);
        assert_eq!(trades[0].unit_price, 24, "guide price");
        assert_eq!(trades[0].amount, 4);
        // nothing left on the book
        assert!(ge
            .books
            .get(&1511)
            .map(|b| b.buys.is_empty())
            .unwrap_or(true));
    }

    #[test]
    fn autostock_rejects_lowball_buys() {
        let mut ge = GrandExchange::new(777);
        let trades = ge.place_order(1, 1511, GeSide::Buy, 4, 10, true);
        assert!(trades.is_empty(), "buy below guide price waits on the book");
        let book = ge.books.get(&1511).unwrap();
        assert_eq!(book.buys[0].unit_price, 10);
    }

    #[test]
    fn autostock_fills_high_sells() {
        let mut ge = GrandExchange::new(777);
        let trades = ge.place_order(1, 4151, GeSide::Sell, 1, 1_600_000, true);
        assert_eq!(trades.len(), 1);
        assert_eq!(trades[0].buyer_uid, 777);
        assert_eq!(
            trades[0].unit_price, 1_650_000,
            "guide price paid to seller"
        );
    }

    #[test]
    fn cancel_removes_order() {
        let mut ge = GrandExchange::new(0);
        ge.books.entry(556u16).or_default().insert(
            GeSide::Buy,
            Order {
                offer_id: 42,
                uid: 5,
                amount: 100,
                filled: 0,
                unit_price: 12,
            },
        );
        assert!(ge.cancel(556, 42));
        assert!(!ge.cancel(556, 42));
    }

    #[test]
    fn crossing_orders_match_both_directions() {
        let mut ge = GrandExchange::new(0);
        // buy 10@25 first (waits), then sell 10@20 -> crosses at maker price 25
        ge.place_order(1, 317, GeSide::Buy, 10, 25, false);
        let trades = ge.place_order(2, 317, GeSide::Sell, 10, 20, false);
        assert_eq!(trades.len(), 1);
        assert_eq!(trades[0].buyer_uid, 1);
        assert_eq!(trades[0].unit_price, 25, "maker's (higher) price");
    }
}
