//! Equipment bonuses and shop prices (issue #90), cut from the upstream
//! `item_configs.json` into the compact `game/data/item_stats.json`.
//!
//! Bonus array layout (same as the server's parser): `0..=4` attack
//! (stab/slash/crush/magic/range), `5..=9` defence, `10` ranged strength,
//! `11` melee strength, `12` prayer.

use serde_json::Value;
use std::collections::HashMap;
use std::sync::OnceLock;

const RAW: &str = include_str!("../../../game/data/item_stats.json");

/// Compact item table: 15-slot bonus arrays and shop prices by item id.
pub struct ItemStats {
    bonuses: HashMap<u16, [i32; 15]>,
    prices: HashMap<u16, i32>,
}

impl ItemStats {
    /// Parses the embedded table once.
    pub fn global() -> &'static ItemStats {
        static TABLE: OnceLock<ItemStats> = OnceLock::new();
        TABLE.get_or_init(|| Self::parse(RAW).unwrap_or_else(|_| Self::empty()))
    }

    fn empty() -> Self {
        Self {
            bonuses: HashMap::new(),
            prices: HashMap::new(),
        }
    }

    /// Parses the `{bonuses, prices}` JSON shape.
    pub fn parse(raw: &str) -> Result<Self, serde_json::Error> {
        let root: Value = serde_json::from_str(raw)?;
        let mut table = Self::empty();
        if let Some(map) = root.get("bonuses").and_then(Value::as_object) {
            for (id, value) in map {
                let Ok(id) = id.parse::<u16>() else { continue };
                let Some(list) = value.as_array() else {
                    continue;
                };
                let mut arr = [0i32; 15];
                for (slot, v) in arr.iter_mut().zip(list.iter()) {
                    *slot = v.as_i64().unwrap_or(0) as i32;
                }
                table.bonuses.insert(id, arr);
            }
        }
        if let Some(map) = root.get("prices").and_then(Value::as_object) {
            for (id, value) in map {
                let Ok(id) = id.parse::<u16>() else { continue };
                if let Some(price) = value.as_i64() {
                    table.prices.insert(id, price as i32);
                }
            }
        }
        Ok(table)
    }

    pub fn bonus(&self, id: u16) -> [i32; 15] {
        self.bonuses.get(&id).copied().unwrap_or([0; 15])
    }

    pub fn price(&self, id: u16) -> i32 {
        self.prices.get(&id).copied().unwrap_or(0)
    }
}

/// Summed equipment bonuses for the stats screen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WornBonuses {
    /// Stab, slash, crush, magic, ranged attack.
    pub attack: [i32; 5],
    /// Stab, slash, crush, magic, ranged defence.
    pub defence: [i32; 5],
    pub ranged_strength: i32,
    pub strength: i32,
    pub prayer: i32,
}

impl WornBonuses {
    /// Sums the worn item ids into the stats-screen rows.
    pub fn sum(ids: impl IntoIterator<Item = u16>) -> Self {
        let table = ItemStats::global();
        let mut out = Self::default();
        for id in ids {
            let b = table.bonus(id);
            for i in 0..5 {
                out.attack[i] += b[i];
                out.defence[i] += b[i + 5];
            }
            out.ranged_strength += b[10];
            out.strength += b[11];
            out.prayer += b[12];
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bronze_sword_bonuses_match_the_upstream_table() {
        let table = ItemStats::global();
        let sword = table.bonus(1277);
        assert_eq!(&sword[0..3], &[4, 3, -2], "stab/slash/crush attack");
        assert_eq!(sword[11], 5, "melee strength");
        assert_eq!(table.price(1277), 33);
    }

    #[test]
    fn worn_bonuses_sum_sword_and_shield() {
        let sword_only = WornBonuses::sum([1277]);
        assert_eq!(sword_only.attack[0], 4);
        assert_eq!(sword_only.strength, 5);
        assert_eq!(sword_only.defence, [0, 2, 1, 0, 0], "sword defence");
        let both = WornBonuses::sum([1277, 1171]);
        assert_eq!(both.defence[0], 4, "wooden shield + sword stab defence");
        assert_eq!(both.defence[1], 7, "slash defence sums both items");
        assert_eq!(both.strength, 5, "shield adds no strength");
    }

    #[test]
    fn parse_reads_compact_json() {
        let table = ItemStats::parse(
            r#"{"bonuses":{"1277":[4,3,-2,0,0,0,2,1,0,0,0,5,0,0,0]},"prices":{"1277":33}}"#,
        )
        .unwrap();
        assert_eq!(table.bonus(1277)[0], 4);
        assert_eq!(table.price(1277), 33);
        assert_eq!(table.bonus(9999), [0; 15]);
        assert_eq!(table.price(9999), 0);
    }
}
