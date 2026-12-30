//! Item definitions: names, examines, equipment slots and melee strength
//! bonuses.
//!
//! The upstream 2009scape server ships its item table as
//! `data/item_configs.json` (11k+ entries; every field is a JSON *string*
//! following the original parser's style). We load that file when the game
//! data directory provides it and fall back to a small built-in classic
//! table for the starter/drop items, so a bare install still equips things.
//!
//! Bonus array layout in the upstream file (15 entries, pinned by known
//! items): `0..=4` attack (stab/slash/crush/magic/range), `5..=9` defence
//! (same order), `10` ranged strength, **`11` melee strength**, `12` prayer.

use rs2009_db::saves::ItemStack;
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;

/// Sentinel "not an equipment slot" value.
pub const SLOT_NONE: u8 = 255;

/// Classic equipment slot ids (upstream `equipment_slot` field).
pub mod slot {
    pub const HEAD: u8 = 0;
    pub const CAPE: u8 = 1;
    pub const NECK: u8 = 2;
    pub const WEAPON: u8 = 3;
    pub const CHEST: u8 = 4;
    pub const SHIELD: u8 = 5;
    pub const LEGS: u8 = 6;
    pub const HANDS: u8 = 7;
    pub const FEET: u8 = 8;
    pub const RING: u8 = 9;
    pub const AMMO: u8 = 10;
    /// Upstream quiver slot in item_configs (arrows/bolts).
    pub const ARROWS: u8 = 13;
}

/// One item definition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemDef {
    pub id: u16,
    pub name: String,
    pub examine: String,
    pub equipable: bool,
    pub equipment_slot: u8,
    pub melee_strength: i32,
    /// Ranged attack bonus (bonus index 4, #73).
    pub ranged_attack: i32,
    /// Ranged strength bonus (bonus index 14, #73).
    pub ranged_strength: i32,
    /// Weapon attack speed in ticks (`attack_speed`, default 4, #73).
    pub attack_speed: u8,
    /// Base shop value in coins (0 when the config has no price).
    pub shop_price: u32,
    pub two_handed: bool,
    /// (skill id, level) pairs required to equip.
    pub requirements: Vec<(u8, u8)>,
}

impl ItemDef {
    /// A minimal non-equipable def (unknown items).
    fn plain(id: u16, name: &str) -> Self {
        Self {
            id,
            name: name.to_string(),
            examine: String::new(),
            equipable: false,
            equipment_slot: SLOT_NONE,
            melee_strength: 0,
            ranged_attack: 0,
            ranged_strength: 0,
            attack_speed: 4,
            shop_price: 0,
            two_handed: false,
            requirements: Vec::new(),
        }
    }

    fn weapon(id: u16, name: &str, strength: i32, two_handed: bool) -> Self {
        Self {
            equipment_slot: slot::WEAPON,
            equipable: true,
            melee_strength: strength,
            two_handed,
            ..Self::plain(id, name)
        }
    }

    fn shield(id: u16, name: &str, strength: i32) -> Self {
        Self {
            equipment_slot: slot::SHIELD,
            equipable: true,
            melee_strength: strength,
            ..Self::plain(id, name)
        }
    }
}

/// The item table. Unknown ids answer [`ItemDefs::get`] with None and
/// [`ItemDefs::name`] with a generic label.
#[derive(Debug, Clone, Default)]
pub struct ItemDefs {
    defs: HashMap<u16, ItemDef>,
}

impl ItemDefs {
    /// Empty table (everything unknown).
    pub fn empty() -> Self {
        Self::default()
    }

    /// The built-in classic table: starter items and NPC drops, so a bare
    /// install without the upstream data file still plays.
    pub fn fallback() -> Self {
        let mut defs = Self::empty();
        for def in [
            ItemDef::weapon(1277, "Bronze sword", 5, false),
            ItemDef::weapon(1205, "Bronze dagger", 4, false),
            ItemDef::weapon(1351, "Bronze axe", 5, false),
            ItemDef::weapon(1265, "Bronze pickaxe", 5, false),
            ItemDef {
                ranged_attack: 8,
                ..ItemDef::weapon(841, "Shortbow", 0, true)
            },
            ItemDef {
                ranged_attack: 8,
                attack_speed: 6,
                ..ItemDef::weapon(839, "Longbow", 0, true)
            },
            ItemDef {
                ranged_attack: 69,
                attack_speed: 4,
                requirements: vec![(4, 50)],
                ..ItemDef::weapon(861, "Magic shortbow", 0, true)
            },
            ItemDef {
                ranged_attack: 90,
                attack_speed: 6,
                requirements: vec![(4, 61)],
                ..ItemDef::weapon(9185, "Rune crossbow", 0, true)
            },
            ItemDef {
                id: 4153,
                name: "Granite maul".into(),
                equipable: true,
                equipment_slot: slot::WEAPON,
                melee_strength: 79,
                attack_speed: 7,
                two_handed: true,
                requirements: vec![(0, 50), (2, 50)],
                ..ItemDef::plain(4153, "Granite maul")
            },
            ItemDef {
                id: 1215,
                name: "Dragon dagger".into(),
                equipable: true,
                equipment_slot: slot::WEAPON,
                melee_strength: 40,
                attack_speed: 4,
                requirements: vec![(0, 60)],
                ..ItemDef::plain(1215, "Dragon dagger")
            },
            ItemDef {
                id: 5698,
                name: "Dragon dagger(p++)".into(),
                equipable: true,
                equipment_slot: slot::WEAPON,
                melee_strength: 40,
                attack_speed: 4,
                requirements: vec![(0, 60)],
                ..ItemDef::plain(5698, "Dragon dagger(p++)")
            },
            ItemDef {
                id: 10499,
                name: "Ava's accumulator".into(),
                equipable: true,
                equipment_slot: slot::CAPE,
                ..ItemDef::plain(10499, "Ava's accumulator")
            },
            ItemDef {
                id: 9144,
                name: "Rune bolts".into(),
                equipable: true,
                equipment_slot: slot::ARROWS,
                ranged_strength: 115,
                ..ItemDef::plain(9144, "Rune bolts")
            },
            ItemDef {
                id: 892,
                name: "Rune arrow".into(),
                equipable: true,
                equipment_slot: slot::ARROWS,
                ranged_strength: 49,
                ..ItemDef::plain(892, "Rune arrow")
            },
            ItemDef {
                id: 882,
                name: "Bronze arrow".into(),
                equipable: true,
                equipment_slot: slot::ARROWS,
                ranged_strength: 7,
                ..ItemDef::plain(882, "Bronze arrow")
            },
            ItemDef::shield(1171, "Wooden shield", 0),
            // quest gear (#58): the anti-dragon shield (Dragon Slayer) and
            // Silverlight (Demon Slayer) are equippable even without the
            // upstream item configs (test worlds)
            ItemDef::shield(1540, "Anti-dragon shield", 0),
            ItemDef::weapon(2402, "Silverlight", 8, false),
            // the rune scimitar (melee strength 44 from the upstream
            // bonuses table) — the strongest F2P weapon
            ItemDef::weapon(1333, "Rune scimitar", 44, false),
            ItemDef::plain(590, "Tinderbox"),
            ItemDef::plain(303, "Small fishing net"),
            ItemDef::plain(526, "Bones"),
            ItemDef::plain(995, "Coins"),
            ItemDef::plain(554, "Air rune"),
            ItemDef::plain(555, "Water rune"),
            ItemDef::plain(556, "Earth rune"),
            ItemDef::plain(557, "Fire rune"),
            ItemDef::plain(558, "Mind rune"),
            ItemDef::plain(559, "Body rune"),
            ItemDef::plain(1511, "Logs"),
        ] {
            defs.defs.insert(def.id, def);
        }
        defs
    }

    /// Loads the upstream `item_configs.json` (array of stringly-typed
    /// objects). Missing fields default; bad entries are skipped.
    pub fn load(path: &Path) -> Result<Self, LoadError> {
        let bytes = std::fs::read(path).map_err(LoadError::Io)?;
        let raw: Vec<Value> = serde_json::from_slice(&bytes)?;
        let mut defs = Self::empty();
        for entry in &raw {
            if let Some(def) = parse_entry(entry) {
                defs.defs.insert(def.id, def);
            }
        }
        Ok(defs)
    }

    pub fn get(&self, id: u16) -> Option<&ItemDef> {
        self.defs.get(&id)
    }

    /// Inserts/overwrites one definition (tests and admin tools).
    pub fn insert(&mut self, def: ItemDef) {
        self.defs.insert(def.id, def);
    }

    pub fn len(&self) -> usize {
        self.defs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.defs.is_empty()
    }

    /// Display name for any id ("Item" when unknown).
    pub fn name(&self, id: u16) -> &str {
        self.defs
            .get(&id)
            .map(|d| d.name.as_str())
            .unwrap_or("Item")
    }

    /// Melee strength bonus summed over the worn equipment.
    pub fn strength_bonus(&self, equipment: &[ItemStack]) -> i32 {
        equipment
            .iter()
            .map(|s| self.defs.get(&s.id).map(|d| d.melee_strength).unwrap_or(0))
            .sum()
    }

    /// Ranged strength bonus summed over the worn equipment (#73).
    pub fn ranged_strength_bonus(&self, equipment: &[ItemStack]) -> i32 {
        equipment
            .iter()
            .map(|s| self.defs.get(&s.id).map(|d| d.ranged_strength).unwrap_or(0))
            .sum()
    }

    /// Ranged attack bonus summed over the worn equipment (#73).
    pub fn ranged_attack_bonus(&self, equipment: &[ItemStack]) -> i32 {
        equipment
            .iter()
            .map(|s| self.defs.get(&s.id).map(|d| d.ranged_attack).unwrap_or(0))
            .sum()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON parse error: {0}")]
    Json(#[from] serde_json::Error),
}

/// Parses one upstream JSON entry (all fields are strings or null).
fn parse_entry(entry: &Value) -> Option<ItemDef> {
    let id: u16 = str_field(entry, "id")?.parse().ok()?;
    let name = str_field(entry, "name")?.to_string();
    let examine = str_field(entry, "examine").unwrap_or_default().to_string();
    let equipment_slot = match str_field(entry, "equipment_slot") {
        Some(raw) => raw.parse::<u8>().unwrap_or(SLOT_NONE),
        None => SLOT_NONE,
    };
    let equipable = equipment_slot != SLOT_NONE;
    // bonus index 11 = melee strength, 4 = ranged attack, 14 = ranged strength
    let melee_strength = str_field(entry, "bonuses")
        .and_then(|b| parse_bonus(b, 11))
        .unwrap_or(0);
    let ranged_attack = str_field(entry, "bonuses")
        .and_then(|b| parse_bonus(b, 4))
        .unwrap_or(0);
    let ranged_strength = str_field(entry, "bonuses")
        .and_then(|b| parse_bonus(b, 14))
        .unwrap_or(0);
    let attack_speed = str_field(entry, "attack_speed")
        .and_then(|v| v.parse::<u8>().ok())
        .unwrap_or(4);
    let two_handed = str_field(entry, "two_handed")
        .map(|v| v == "true")
        .unwrap_or(false);
    let requirements = str_field(entry, "requirements")
        .map(parse_requirements)
        .unwrap_or_default();
    let shop_price = str_field(entry, "shop_price")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    Some(ItemDef {
        id,
        name,
        examine,
        equipable,
        equipment_slot,
        melee_strength,
        ranged_attack,
        ranged_strength,
        attack_speed,
        shop_price,
        two_handed,
        requirements,
    })
}

fn str_field<'a>(entry: &'a Value, key: &str) -> Option<&'a str> {
    entry.get(key).and_then(Value::as_str)
}

/// Splits a comma-separated bonus list and reads index `idx`.
fn parse_bonus(list: &str, idx: usize) -> Option<i32> {
    list.split(',').nth(idx)?.trim().parse().ok()
}

/// Parses the requirements field, e.g. `"{13,35}"` or `"{0,40,2,40}"`:
/// brace-wrapped (skill, level) pairs.
fn parse_requirements(raw: &str) -> Vec<(u8, u8)> {
    let inner = raw.trim().trim_start_matches('{').trim_end_matches('}');
    let nums: Vec<i64> = inner
        .split(',')
        .filter_map(|n| n.trim().parse().ok())
        .collect();
    let mut pairs = Vec::new();
    let mut i = 0;
    while i + 1 < nums.len() {
        pairs.push((nums[i] as u8, nums[i + 1] as u8));
        i += 2;
    }
    pairs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_table_covers_starter_kit() {
        let defs = ItemDefs::fallback();
        let sword = defs.get(1277).expect("bronze sword defined");
        assert!(sword.equipable);
        assert_eq!(sword.equipment_slot, slot::WEAPON);
        assert_eq!(sword.melee_strength, 5);
        assert!(!sword.two_handed);
        let bow = defs.get(841).expect("shortbow defined");
        assert!(bow.two_handed);
        assert_eq!(defs.get(1171).unwrap().equipment_slot, slot::SHIELD);
        assert_eq!(defs.get(1540).unwrap().equipment_slot, slot::SHIELD);
        assert!(defs.get(2402).unwrap().equipable, "Silverlight equips");
        assert_eq!(defs.name(60_000), "Item", "unknown ids stay generic");
        assert_eq!(defs.len(), 30);
    }

    #[test]
    fn strength_bonus_sums_equipment() {
        let defs = ItemDefs::fallback();
        let worn = vec![
            ItemStack {
                id: 1277,
                amount: 1,
            },
            ItemStack {
                id: 1171,
                amount: 1,
            },
            ItemStack {
                id: 9999,
                amount: 1,
            }, // unknown: contributes 0
        ];
        assert_eq!(defs.strength_bonus(&worn), 5);
        assert_eq!(defs.strength_bonus(&[]), 0);
    }

    #[test]
    fn parses_upstream_json_format() {
        let json = r#"[
            {"id":"1277","name":"Bronze sword","examine":"A razor sharp sword.",
             "equipment_slot":"3","bonuses":"4,3,-2,0,0,0,2,1,0,0,0,5,0,0,0",
             "shop_price":"33","two_handed":"false","requirements":null},
            {"id":"1359","name":"Rune axe","equipment_slot":"3",
             "bonuses":"-2,26,24,0,0,0,1,0,0,0,0,29,0,0,0",
             "requirements":"{14,41}"},
            {"id":"526","name":"Bones","examine":"Bones are for burying!"},
            {"id":"oops","name":"bad"}
        ]"#;
        let dir = std::env::temp_dir().join(format!("rs2009-itemdefs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("item_configs.json");
        std::fs::write(&path, json).unwrap();
        let defs = ItemDefs::load(&path).unwrap();
        assert_eq!(defs.len(), 3, "the malformed entry is skipped");
        let sword = defs.get(1277).unwrap();
        assert_eq!(sword.melee_strength, 5);
        assert_eq!(sword.shop_price, 33);
        assert!(!sword.two_handed);
        assert!(sword.requirements.is_empty());
        let axe = defs.get(1359).unwrap();
        assert_eq!(axe.melee_strength, 29, "rune axe str bonus from index 11");
        assert_eq!(axe.requirements, vec![(14, 41)]);
        let bones = defs.get(526).unwrap();
        assert!(!bones.equipable);
        assert_eq!(bones.equipment_slot, SLOT_NONE);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn requirement_parsing_pairs() {
        assert_eq!(parse_requirements("{0,40,2,40}"), vec![(0, 40), (2, 40)]);
        assert!(parse_requirements("").is_empty());
        assert!(parse_requirements("{1}").is_empty(), "odd counts drop out");
    }
}
