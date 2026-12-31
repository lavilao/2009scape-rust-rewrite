//! Escrow-backed offers. Each operation updates the saved inventory and
//! outstanding proceeds in a single SQLite transaction under the world lock.
use crate::{Db, DbError, GeOffer, GeOfferState, GeSide, PlayerSave};
use rusqlite::{params, Connection};

#[derive(Clone, Debug)]
pub struct Slot {
    pub index: u8,
    pub offer: GeOffer,
    pub items: u32,
    pub coins: u64,
}
impl Slot {
    pub fn pending(&self) -> bool {
        matches!(
            self.offer.state,
            GeOfferState::Pending | GeOfferState::Active
        )
    }
}
fn rows(db: &Db, filter: &str, value: i64) -> Result<Vec<Slot>, DbError> {
    db.with_conn(|conn|{
        let mut stmt=conn.prepare(&format!("SELECT s.slot,o.id,o.UID,o.item_id,o.side,o.amount,o.unit_price,o.filled,o.state,s.items,s.coins FROM ge_slots s JOIN ge_offers o ON s.offer=o.id AND s.UID=o.UID WHERE {filter} ORDER BY o.id"))?;
        let result=stmt.query_map([value],|r|Ok(Slot{index:r.get(0)?,offer:GeOffer{id:r.get(1)?,uid:r.get(2)?,item_id:r.get(3)?,side:if r.get::<_,u8>(4)?==0{GeSide::Buy}else{GeSide::Sell},amount:r.get(5)?,unit_price:r.get(6)?,filled:r.get(7)?,state:match r.get::<_,u8>(8)? {0=>GeOfferState::Pending,1=>GeOfferState::Active,2=>GeOfferState::Completed,_=>GeOfferState::Cancelled}},items:r.get(9)?,coins:r.get(10)?}))?.collect::<Result<Vec<_>,_>>()?;
        Ok(result)
    })
}
pub fn slots(db: &Db, uid: i64) -> Result<Vec<Slot>, DbError> {
    rows(db, "s.UID=?1", uid)
}
pub fn open_for_item(db: &Db, item: u16) -> Result<Vec<Slot>, DbError> {
    rows(db, "o.item_id=?1 AND o.state IN (0,1)", item.into())
}
fn one(n: usize) -> Result<(), DbError> {
    if n == 1 {
        Ok(())
    } else {
        Err(rusqlite::Error::QueryReturnedNoRows.into())
    }
}
fn update(conn: &Connection, s: &Slot) -> Result<(), DbError> {
    let o = &s.offer;
    one(conn.execute(
        "UPDATE ge_offers SET filled=?1,state=?2 WHERE id=?3 AND UID=?4",
        params![o.filled, o.state as u8, o.id, o.uid],
    )?)?;
    if !s.pending() && s.items == 0 && s.coins == 0 {
        one(conn.execute(
            "DELETE FROM ge_slots WHERE offer=?1 AND UID=?2",
            params![o.id, o.uid],
        )?)
    } else {
        one(conn.execute(
            "UPDATE ge_slots SET items=?1,coins=?2 WHERE offer=?3 AND UID=?4",
            params![s.items, s.coins, o.id, o.uid],
        )?)
    }
}
/// A zero id denotes a new order. A slot collision rolls back the entire exchange.
pub fn settle(db: &Db, save: &PlayerSave, slot: &Slot, makers: &[Slot]) -> Result<(), DbError> {
    let o = &slot.offer;
    let json = serde_json::to_string(save)?;
    db.with_conn(|conn|{
        let tx=conn.unchecked_transaction()?;
        one(tx.execute("UPDATE members SET bank=?1 WHERE UID=?2",params![json,o.uid])?)?;
        for other in makers {update(&tx,other)?;}
        if o.id==0 {
            tx.execute("INSERT INTO ge_offers(UID,item_id,side,amount,unit_price,filled,state) VALUES(?,?,?,?,?,?,?)",params![o.uid,o.item_id,o.side as u8,o.amount,o.unit_price,o.filled,o.state as u8])?;
            tx.execute("INSERT INTO ge_slots(UID,slot,offer,items,coins) VALUES(?,?,?,?,?)",params![o.uid,slot.index,tx.last_insert_rowid(),slot.items,slot.coins])?;
        } else { update(&tx,slot)?; }
        tx.commit()?;Ok(())
    })
}
