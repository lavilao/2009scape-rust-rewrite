//! Native six-slot exchange view and the bundled tradeable item catalogue.
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::OnceLock};

pub const OPCODE_EXCHANGE: u8 = 114;
pub const SLOTS: u8 = 6;
pub struct Product {
    pub name: String,
    pub price: u32,
    pub limit: u32,
}
pub fn catalogue() -> &'static BTreeMap<u16, Product> {
    static LIST: OnceLock<BTreeMap<u16, Product>> = OnceLock::new();
    LIST.get_or_init(|| {
        let entries: Vec<serde_json::Value> =
            serde_json::from_str(include_str!("../../../game/data/item_configs.json"))
                .expect("bundled item data");
        entries
            .into_iter()
            .filter_map(|e| {
                let id = e["id"].as_str()?.parse().ok()?;
                let price = e["grand_exchange_price"].as_str()?.parse().ok()?;
                // Autostock must not mint reward caskets without a trail.
                if id == 995 || crate::trails::casket(id) || price == 0 || e["tradeable"] != "true"
                {
                    return None;
                }
                let limit = e["ge_buy_limit"]
                    .as_str()
                    .and_then(|n| n.parse().ok())
                    .filter(|&n| n > 0)
                    .unwrap_or(i32::MAX as u32);
                Some((
                    id,
                    Product {
                        name: e["name"].as_str()?.into(),
                        price,
                        limit,
                    },
                ))
            })
            .collect()
    })
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offer {
    pub slot: u8,
    pub id: i64,
    pub buy: bool,
    pub item: u16,
    pub quantity: u32,
    pub price: u32,
    pub filled: u32,
    pub cancelled: bool,
    pub items: u32,
    pub coins: u64,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Exchange {
    pub open: bool,
    pub offers: Vec<Offer>,
}
impl Exchange {
    pub fn frame(&self) -> Vec<u8> {
        let mut frame = vec![OPCODE_EXCHANGE];
        serde_json::to_writer(&mut frame, self).unwrap();
        frame
    }
}
pub fn is_clerk(id: u16) -> bool {
    matches!(id, 6528..=6531)
}
