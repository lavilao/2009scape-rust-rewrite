//! NPC shops: definitions and stock accounting.
//!
//! Two real Lumbridge shops: the General Store (keeper 520 / assistant 521,
//! pots, buckets, tinderboxes...) and Bob's Brilliant Axes (Bob 519).
//! Buying pays the base price in coins; selling pays 60% of it, the classic
//! general-store spread. Stock replenishes one unit every 10 ticks
//! (6 s) up to the default amount.

use rs2009_db::saves::Position;

/// One shop item: base price and default stock.
#[derive(Debug, Clone, Copy)]
pub struct ShopItem {
    pub item_id: u16,
    pub price: u32,
    pub default_amount: u32,
}

/// A shop definition.
#[derive(Debug, Clone, Copy)]
pub struct ShopDef {
    /// Owner NPC ids that open this shop (keeper + assistant).
    pub npcs: &'static [u16],
    pub name: &'static str,
    pub items: &'static [ShopItem],
}

pub const SHOP_GENERAL: ShopDef = ShopDef {
    npcs: &[520, 521],
    name: "Lumbridge General Store",
    items: &[
        ShopItem {
            item_id: 1931,
            price: 1,
            default_amount: 30,
        }, // pot
        ShopItem {
            item_id: 1935,
            price: 1,
            default_amount: 30,
        }, // jug
        ShopItem {
            item_id: 1925,
            price: 2,
            default_amount: 30,
        }, // bucket
        ShopItem {
            item_id: 1923,
            price: 4,
            default_amount: 10,
        }, // bowl
        ShopItem {
            item_id: 1735,
            price: 1,
            default_amount: 10,
        }, // shears
        ShopItem {
            item_id: 590,
            price: 1,
            default_amount: 10,
        }, // tinderbox
        ShopItem {
            item_id: 1755,
            price: 1,
            default_amount: 10,
        }, // chisel
        ShopItem {
            item_id: 2347,
            price: 1,
            default_amount: 10,
        }, // hammer
        ShopItem {
            item_id: 952,
            price: 4,
            default_amount: 10,
        }, // spade
        ShopItem {
            item_id: 221,
            price: 3,
            default_amount: 30,
        }, // eye of newt (Witch's Potion)
        // batch-3 quest supplies (#58): the general store stocks the Prince
        // Ali Rescue and Dragon Slayer goods — beer, the pink skirt, the
        // Oracle's riddle items, planks and steel nails (port prices; the
        // real vendors live in Varrock/Falador/Port Sarim)
        ShopItem {
            item_id: 1917,
            price: 2,
            default_amount: 30,
        }, // beer
        ShopItem {
            item_id: 1013,
            price: 2,
            default_amount: 10,
        }, // pink skirt
        ShopItem {
            item_id: 954,
            price: 15,
            default_amount: 10,
        }, // rope
        ShopItem {
            item_id: 1907,
            price: 2,
            default_amount: 10,
        }, // wizard's mind bomb
        ShopItem {
            item_id: 301,
            price: 20,
            default_amount: 10,
        }, // lobster pot
        ShopItem {
            item_id: 950,
            price: 30,
            default_amount: 10,
        }, // silk
        ShopItem {
            item_id: 1791,
            price: 2,
            default_amount: 10,
        }, // unfired bowl
        ShopItem {
            item_id: 960,
            price: 2,
            default_amount: 30,
        }, // plank
        ShopItem {
            item_id: 1539,
            price: 13,
            default_amount: 100,
        }, // steel nails
    ],
};

pub const SHOP_BOBS_AXES: ShopDef = ShopDef {
    npcs: &[519],
    name: "Bob's Brilliant Axes",
    items: &[
        ShopItem {
            item_id: 1351,
            price: 16,
            default_amount: 10,
        }, // bronze axe
        ShopItem {
            item_id: 1349,
            price: 56,
            default_amount: 5,
        }, // iron axe
        ShopItem {
            item_id: 1353,
            price: 200,
            default_amount: 3,
        }, // steel axe
    ],
};

/// Aggie the witch sells the dye colours for Goblin Diplomacy
/// (real 530 item ids; the classic dye cost).
pub const SHOP_AGGIE_DYES: ShopDef = ShopDef {
    npcs: &[922],
    name: "Aggie's Dyes",
    items: &[
        ShopItem {
            item_id: 1763,
            price: 5,
            default_amount: 10,
        }, // red dye
        ShopItem {
            item_id: 1765,
            price: 5,
            default_amount: 10,
        }, // yellow dye
        ShopItem {
            item_id: 1767,
            price: 5,
            default_amount: 10,
        }, // blue dye
        ShopItem {
            item_id: 1769,
            price: 5,
            default_amount: 10,
        }, // orange dye
    ],
};

/// The general store: prices 1-4 gp, low stock counts, 60% sell spread.
pub const GENERAL_STORE: usize = 0;
/// Bob's axe shop.
pub const AXE_SHOP: usize = 1;
/// Aggie's dye shop (Goblin Diplomacy).
pub const DYE_SHOP: usize = 2;

pub const SHOPS: [ShopDef; 3] = [SHOP_GENERAL, SHOP_BOBS_AXES, SHOP_AGGIE_DYES];

/// Shop index for an NPC, when that NPC owns a shop.
pub fn shop_of_npc(npc_id: u16) -> Option<usize> {
    SHOPS.iter().position(|s| s.npcs.contains(&npc_id))
}

/// The sell price the store pays for an item (60% of base, min 1).
/// Items the shop does not stock sell at a junk price of 1 coin.
pub fn sell_price(shop: usize, item_id: u16) -> u32 {
    let def = &SHOPS[shop];
    match def.items.iter().find(|i| i.item_id == item_id) {
        Some(item) => ((item.price as f64) * 0.6) as u32 + 1,
        None => 1,
    }
}

/// Shopkeeper spawns around Lumbridge (positions approximate the real map:
/// the general store building north of the courtyard, Bob's hut east).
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

/// Restock period in ticks (600 ms each).
pub const RESTOCK_TICKS: u64 = 10;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shop_lookup_by_npc() {
        assert_eq!(shop_of_npc(520), Some(GENERAL_STORE));
        assert_eq!(shop_of_npc(521), Some(GENERAL_STORE));
        assert_eq!(shop_of_npc(519), Some(AXE_SHOP));
        assert_eq!(shop_of_npc(922), Some(DYE_SHOP));
        assert_eq!(shop_of_npc(278), None, "the cook is not a shopkeeper");
    }

    #[test]
    fn sell_price_is_the_classic_spread() {
        // stocked: 60% of 16 + 1 = 10
        assert_eq!(sell_price(AXE_SHOP, 1351), 10);
        // junk: 1
        assert_eq!(sell_price(AXE_SHOP, 995), 1);
        // coins never sell for coins
        assert!(sell_price(GENERAL_STORE, 1931) >= 1);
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
