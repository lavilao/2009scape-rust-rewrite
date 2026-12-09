//! NPC shops: the real upstream shop table and stock accounting.
//!
//! Loads `game/data/shops.json` (245 shops from the 2009Scape server) once.
//! Each shop keeps main stock and the player stock sold to it. Main stock
//! restocks one unit per item on its upstream timer; the buy price rises as
//! stock falls, and sells pay the classic 60% spread.

use rs2009_db::saves::Position;
use serde_json::Value;
use std::sync::OnceLock;

/// One shop stock line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShopItem {
    pub item_id: u16,
    pub default_amount: u32,
    /// Restock period in server ticks (600 ms each).
    pub restock_ticks: u64,
}

/// One shop definition from the upstream JSON.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShopDef {
    pub id: u32,
    /// Owner NPC ids that open this shop.
    pub npcs: Vec<u16>,
    pub name: String,
    pub items: Vec<ShopItem>,
    pub general_store: bool,
    /// Item id used to pay (995 = coins).
    pub currency: u16,
}

impl ShopDef {
    pub fn item(&self, item_id: u16) -> Option<&ShopItem> {
        self.items.iter().find(|i| i.item_id == item_id)
    }
}

const RAW: &str = include_str!("../../../game/data/shops.json");

/// The real shop table, parsed once.
pub fn shops() -> &'static [ShopDef] {
    static TABLE: OnceLock<Vec<ShopDef>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut table = parse_shops(RAW).unwrap_or_default();
        // Aggie's dyes are not in the upstream JSON but Goblin Diplomacy
        // needs them, so keep the curated shop.
        if !table.iter().any(|s| s.npcs.contains(&922)) {
            table.push(ShopDef {
                id: 10_001,
                npcs: vec![922],
                name: "Aggie's Dyes".to_string(),
                items: [1763u16, 1765, 1767, 1769]
                    .into_iter()
                    .map(|item_id| ShopItem {
                        item_id,
                        default_amount: 10,
                        restock_ticks: 100,
                    })
                    .collect(),
                general_store: false,
                currency: 995,
            });
        }
        table
    })
}

/// Parses the upstream array (all fields are strings).
pub fn parse_shops(raw: &str) -> Result<Vec<ShopDef>, serde_json::Error> {
    let entries: Vec<Value> = serde_json::from_str(raw)?;
    let mut out = Vec::with_capacity(entries.len());
    for entry in &entries {
        let id = field(entry, "id").and_then(|v| v.parse().ok()).unwrap_or(0);
        let name = field(entry, "title").unwrap_or("Shop").to_string();
        let general_store = matches!(field(entry, "general_store"), Some("true" | "1"));
        let currency = field(entry, "currency")
            .and_then(|v| v.parse().ok())
            .unwrap_or(995);
        let npcs = field(entry, "npcs")
            .map(|list| {
                list.split(',')
                    .filter_map(|n| n.trim().parse().ok())
                    .collect()
            })
            .unwrap_or_default();
        let items = parse_stock(field(entry, "stock").unwrap_or(""));
        out.push(ShopDef {
            id,
            npcs,
            name,
            items,
            general_store,
            currency,
        });
    }
    Ok(out)
}

fn field<'a>(entry: &'a Value, key: &str) -> Option<&'a str> {
    entry.get(key).and_then(Value::as_str)
}

/// Parses `{item,amount,restock}-{...}`; `inf` means an effectively
/// unlimited main stock.
fn parse_stock(stock: &str) -> Vec<ShopItem> {
    let mut out: Vec<ShopItem> = Vec::new();
    for token in stock.split('-') {
        let inner = token.trim().trim_start_matches('{').trim_end_matches('}');
        if inner.is_empty() {
            continue;
        }
        let mut parts = inner.split(',');
        let Some(item_id) = parts.next().and_then(|v| v.trim().parse::<u16>().ok()) else {
            continue;
        };
        let amount = match parts.next().map(str::trim) {
            Some("inf") => 100_000,
            Some(v) => v.parse().unwrap_or(1),
            None => 1,
        };
        let restock = parts
            .next()
            .and_then(|v| v.trim().parse::<u64>().ok())
            .unwrap_or(100);
        if let Some(line) = out.iter_mut().find(|i| i.item_id == item_id) {
            line.default_amount += amount;
        } else {
            out.push(ShopItem {
                item_id,
                default_amount: amount,
                restock_ticks: restock.max(1),
            });
        }
    }
    out
}

/// Shop index for an NPC, when that NPC owns a shop.
pub fn shop_of_npc(npc_id: u16) -> Option<usize> {
    shops().iter().position(|s| s.npcs.contains(&npc_id))
}

/// The sell price a shop pays (60% of base, minimum 1).
pub fn sell_price(base: u32) -> u32 {
    ((base as f64) * 0.6) as u32 + 1
}

/// The buy price at the current main stock: 5% over base per missing unit,
/// capped at 10x base. The first missing unit always adds at least 1 gp.
pub fn buy_price(base: u32, default_amount: u32, stock: u32) -> u32 {
    let base = base.max(1);
    let missing = default_amount.saturating_sub(stock);
    if missing == 0 {
        return base;
    }
    let bump = (base as u64 * missing as u64 / 20)
        .max(1)
        .min(base as u64 * 9);
    (base as u64 + bump) as u32
}

/// Shopkeeper spawns around Lumbridge (positions approximate the real map:
/// the general store building north of the courtyard, Bob's hut east).
/// Other shopkeepers come from the real upstream spawn list.
pub fn shop_npc_spawns() -> Vec<(u16, Position)> {
    vec![
        (
            520,
            Position {
                x: 3216,
                y: 3243,
                plane: 0,
            },
        ), // general store keeper
        (
            521,
            Position {
                x: 3218,
                y: 3243,
                plane: 0,
            },
        ), // assistant
        (
            519,
            Position {
                x: 3231,
                y: 3235,
                plane: 0,
            },
        ), // Bob
    ]
}

/// Restock period used by the curated fallback shops.
pub const RESTOCK_TICKS: u64 = 100;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upstream_table_has_the_main_towns() {
        let all = shops();
        assert!(all.len() >= 200, "245 shops, got {}", all.len());
        for name in [
            "Lumbridge General Store",
            "Edgeville General Store",
            "Al Kharid General Store",
            "Varrock General Store",
            "Falador General Store",
            "Draynor Seed Market",
            "Karamja General Store",
        ] {
            assert!(all.iter().any(|s| s.name == name), "missing shop {name}");
        }
    }

    #[test]
    fn shop_lookup_by_npc() {
        let general = shop_of_npc(520).expect("Lumbridge general store");
        assert_eq!(shops()[general].name, "Lumbridge General Store");
        assert_eq!(shop_of_npc(521), Some(general));
        let bob = shop_of_npc(519).expect("Bob's axes");
        assert_eq!(shops()[bob].name, "Bob's Brilliant Axes");
        assert_eq!(shop_of_npc(922), Some(shops().len() - 1), "Aggie dyes");
        assert_eq!(shop_of_npc(278), None, "the cook is not a shopkeeper");
    }

    #[test]
    fn stock_parsing_reads_amounts_and_timers() {
        let items = parse_stock("{1931,30,100}-{1735,10,7}-{995,inf,100}");
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].item_id, 1931);
        assert_eq!(items[0].default_amount, 30);
        assert_eq!(items[0].restock_ticks, 100);
        assert_eq!(items[1].restock_ticks, 7);
        assert_eq!(items[2].default_amount, 100_000, "inf stock");
    }

    #[test]
    fn prices_follow_stock_and_the_classic_spread() {
        assert_eq!(buy_price(16, 10, 10), 16);
        assert_eq!(buy_price(16, 10, 0), 24, "5% per missing unit, capped");
        assert_eq!(buy_price(1, 30, 29), 2, "the first missing unit adds 1");
        assert_eq!(sell_price(16), 10);
        assert_eq!(sell_price(1), 1);
    }

    #[test]
    fn spawn_tiles_unique() {
        let spawns = shop_npc_spawns();
        let mut tiles: Vec<(u16, u16)> = spawns.iter().map(|(_, p)| (p.x, p.y)).collect();
        tiles.sort();
        tiles.dedup();
        assert_eq!(tiles.len(), spawns.len());
    }
}
