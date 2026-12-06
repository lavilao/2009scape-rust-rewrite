//! Grand Exchange offer persistence (`ge_offers` table).
//!
//! Matching itself lives in `rs2009-server::ge`; this module persists offers
//! so they survive server restarts (upstream stored a JSON blob in
//! `members.ge`; explicit rows are cleaner and let the engine query by item).

use super::{Db, DbError};
use serde::{Deserialize, Serialize};

/// Offer side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GeSide {
    Buy = 0,
    Sell = 1,
}

/// Offer lifecycle state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GeOfferState {
    /// Waiting in the order book.
    Pending = 0,
    /// Fully or partially filled, still active.
    Active = 1,
    /// Completed.
    Completed = 2,
    /// Cancelled by the player.
    Cancelled = 3,
}

/// One GE offer row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeOffer {
    pub id: i64,
    pub uid: i64,
    pub item_id: u16,
    pub side: GeSide,
    pub amount: u32,
    pub unit_price: u32,
    pub filled: u32,
    pub state: GeOfferState,
}

/// Inserts an offer; returns the offer with its row id.
pub fn insert_offer(
    db: &Db,
    uid: i64,
    item_id: u16,
    side: GeSide,
    amount: u32,
    unit_price: u32,
) -> Result<GeOffer, DbError> {
    let id = db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO ge_offers (UID, item_id, side, amount, unit_price, filled, state)
             VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6)",
            rusqlite::params![
                uid,
                item_id,
                side as i64,
                amount,
                unit_price,
                GeOfferState::Pending as i64
            ],
        )?;
        Ok(conn.last_insert_rowid())
    })?;
    Ok(GeOffer {
        id,
        uid,
        item_id,
        side,
        amount,
        unit_price,
        filled: 0,
        state: GeOfferState::Pending,
    })
}

/// Updates fill/state after a match tick.
pub fn update_offer(db: &Db, offer: &GeOffer) -> Result<(), DbError> {
    db.with_conn(|conn| {
        conn.execute(
            "UPDATE ge_offers SET filled = ?1, state = ?2 WHERE id = ?3",
            rusqlite::params![offer.filled, offer.state as i64, offer.id],
        )?;
        Ok(())
    })
}

/// Active offers for an item on one side (pending or active), oldest first.
pub fn open_offers_for_item(db: &Db, item_id: u16, side: GeSide) -> Result<Vec<GeOffer>, DbError> {
    db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT id, UID, item_id, side, amount, unit_price, filled, state
             FROM ge_offers
             WHERE item_id = ?1 AND side = ?2 AND state IN (?3, ?4)
             ORDER BY unit_price DESC, created ASC",
        )?;
        let rows = stmt
            .query_map(
                rusqlite::params![
                    item_id,
                    side as i64,
                    GeOfferState::Pending as i64,
                    GeOfferState::Active as i64
                ],
                |r| {
                    Ok(GeOffer {
                        id: r.get(0)?,
                        uid: r.get(1)?,
                        item_id: r.get::<_, i64>(2)? as u16,
                        side: if r.get::<_, i64>(3)? == 0 {
                            GeSide::Buy
                        } else {
                            GeSide::Sell
                        },
                        amount: r.get::<_, i64>(4)? as u32,
                        unit_price: r.get::<_, i64>(5)? as u32,
                        filled: r.get::<_, i64>(6)? as u32,
                        state: match r.get::<_, i64>(7)? {
                            1 => GeOfferState::Active,
                            2 => GeOfferState::Completed,
                            3 => GeOfferState::Cancelled,
                            _ => GeOfferState::Pending,
                        },
                    })
                },
            )?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    })
}

/// All offers of one player.
pub fn offers_for_player(db: &Db, uid: i64) -> Result<Vec<GeOffer>, DbError> {
    db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT id, UID, item_id, side, amount, unit_price, filled, state
             FROM ge_offers WHERE UID = ?1 ORDER BY created DESC",
        )?;
        let rows = stmt
            .query_map([uid], |r| {
                Ok(GeOffer {
                    id: r.get(0)?,
                    uid: r.get(1)?,
                    item_id: r.get::<_, i64>(2)? as u16,
                    side: if r.get::<_, i64>(3)? == 0 {
                        GeSide::Buy
                    } else {
                        GeSide::Sell
                    },
                    amount: r.get::<_, i64>(4)? as u32,
                    unit_price: r.get::<_, i64>(5)? as u32,
                    filled: r.get::<_, i64>(6)? as u32,
                    state: match r.get::<_, i64>(7)? {
                        1 => GeOfferState::Active,
                        2 => GeOfferState::Completed,
                        3 => GeOfferState::Cancelled,
                        _ => GeOfferState::Pending,
                    },
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounts::{create_account, IronManMode, Rights};
    use crate::Db;

    fn test_account(db: &Db) -> i64 {
        create_account(db, "geuser", "pw", Rights::Player, IronManMode::None)
            .unwrap()
            .uid
    }

    #[test]
    fn offer_insert_and_query_round_trip() {
        let db = Db::open_in_memory().unwrap();
        let uid = test_account(&db);
        let offer = insert_offer(&db, uid, 995, GeSide::Buy, 100, 25).unwrap();
        assert_eq!(offer.id, 1);
        assert_eq!(offer.state, GeOfferState::Pending);

        let mut offers = open_offers_for_item(&db, 995, GeSide::Buy).unwrap();
        assert_eq!(offers.len(), 1);
        offers[0].filled = 40;
        offers[0].state = GeOfferState::Active;
        update_offer(&db, &offers[0]).unwrap();

        let offers = open_offers_for_item(&db, 995, GeSide::Buy).unwrap();
        assert_eq!(offers[0].filled, 40);
        assert_eq!(offers[0].state, GeOfferState::Active);

        let player_offers = offers_for_player(&db, uid).unwrap();
        assert_eq!(player_offers.len(), 1);
    }

    #[test]
    fn open_offers_filters_side_and_state() {
        let db = Db::open_in_memory().unwrap();
        let uid = test_account(&db);
        insert_offer(&db, uid, 1, GeSide::Buy, 10, 5).unwrap();
        insert_offer(&db, uid, 1, GeSide::Sell, 10, 5).unwrap();
        let mut sell = open_offers_for_item(&db, 1, GeSide::Sell).unwrap();
        sell[0].state = GeOfferState::Completed;
        update_offer(&db, &sell[0]).unwrap();

        assert_eq!(open_offers_for_item(&db, 1, GeSide::Buy).unwrap().len(), 1);
        assert_eq!(open_offers_for_item(&db, 1, GeSide::Sell).unwrap().len(), 0);
    }
}
