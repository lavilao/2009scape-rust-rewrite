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
//! (same order), `11` melee strength, `12` prayer, `14` ranged strength.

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
    pub const AMMO: u8 = 13;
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

/// Weapon timings, animation and attack bonuses from item_configs.json.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct AttackStats {
    pub speed: u8,
    pub sequence: u16,
    pub stab: i32,
    pub crush: i32,
    pub ranged: i32,
    pub ranged_strength: i32,
}

/// The item table. Unknown ids answer [`ItemDefs::get`] with None and
/// [`ItemDefs::name`] with a generic label.
#[derive(Debug, Clone, Default)]
pub struct ItemDefs {
    defs: HashMap<u16, ItemDef>,
    attacks: HashMap<u16, AttackStats>,
    alchemy: HashMap<u16, [u32; 2]>,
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
            ItemDef::weapon(841, "Shortbow", 0, true),
            ItemDef::shield(1171, "Wooden shield", 0),
            // quest gear (#58): the anti-dragon shield (Dragon Slayer) and
            // Silverlight (Demon Slayer) are equippable even without the
            // upstream item configs (test worlds)
            ItemDef::shield(1540, "Anti-dragon shield", 0),
            ItemDef::weapon(2402, "Silverlight", 8, false),
            // the rune scimitar (melee strength 44 from the upstream
            // bonuses table) — the strongest F2P weapon
            ItemDef::weapon(1333, "Rune scimitar", 44, false),
            ItemDef {
                equipable: true,
                equipment_slot: slot::AMMO,
                ..ItemDef::plain(882, "Bronze arrows")
            },
            ItemDef::plain(590, "Tinderbox"),
            ItemDef::plain(303, "Small fishing net"),
            ItemDef::plain(526, "Bones"),
            ItemDef::plain(995, "Coins"),
            ItemDef::plain(554, "Fire rune"),
            ItemDef::plain(555, "Water rune"),
            ItemDef::plain(556, "Air rune"),
            ItemDef::plain(557, "Earth rune"),
            ItemDef::plain(558, "Mind rune"),
            ItemDef::plain(559, "Body rune"),
            ItemDef::plain(1511, "Logs"),
        ] {
            defs.defs.insert(def.id, def);
        }
        for id in (7810..=7829).chain([7854, 7855, 7856, 7908, 7909, 7910]) {
            if let Some(name) = rs2009_protocol::adventures::rag_and_bone_man::item_name(id) {
                let mut def = ItemDef::plain(id, name);
                if id == 7810 {
                    def.shop_price = 1;
                }
                defs.defs.insert(id, def);
            }
        }
        for (id, name, price) in [(1931, "Empty pot", 1), (1935, "Jug", 1)] {
            defs.defs.entry(id).or_insert_with(|| ItemDef {
                shop_price: price,
                ..ItemDef::plain(id, name)
            });
        }
        defs.add_cape_defs();
        for &(id, label, slot) in rs2009_protocol::adventures::ITEMS {
            defs.defs.entry(id).or_insert_with(|| ItemDef {
                equipable: slot.is_some(),
                equipment_slot: slot.unwrap_or(SLOT_NONE),
                ..ItemDef::plain(id, label)
            });
        }
        // Keep the same equipment requirements and weapon bonuses in test
        // worlds and in deployments without an external item table.
        static PRIZES: std::sync::LazyLock<Vec<ItemDef>> = std::sync::LazyLock::new(|| {
            let rows: Vec<Value> =
                serde_json::from_str(include_str!("../../../game/data/item_configs.json")).unwrap();
            rows.iter()
                .filter_map(|row| {
                    let id = str_field(row, "id")?.parse().ok()?;
                    rs2009_protocol::arenas::item(id)
                        .or_else(|| rs2009_protocol::competition::item(id))
                        .or_else(|| rs2009_protocol::activities::item(id))
                        .or_else(|| rs2009_protocol::skilling_games::item(id))
                        .or_else(|| {
                            matches!(
                                id,
                                2961 | 2963 | 1133 | 1075 | 1379 | 1757 | 1061 | 1059 | 1077 | 1125 | 1165 | 1580 | 775..=778 | 1393..=1407
                            )
                            .then_some("clue gear")
                        })?;
                    parse_entry(row)
                })
                .collect()
        });
        for prize in PRIZES.iter() {
            defs.insert(prize.clone());
        }
        // Keep casket prizes wearable on worlds without item_configs.json.
        for (id, equipment_slot, requirement) in [
            (2631, slot::HEAD, None),
            (2633, slot::HEAD, None),
            (2645, slot::HEAD, None),
            (2639, slot::HEAD, None),
            (2579, slot::FEET, Some((6, 20))),
            (2577, slot::FEET, Some((4, 40))),
            (2581, slot::HEAD, Some((4, 40))),
            (2661, slot::CHEST, Some((1, 40))),
            (2653, slot::CHEST, Some((1, 40))),
        ] {
            defs.insert(ItemDef {
                equipment_slot,
                equipable: true,
                requirements: requirement.into_iter().collect(),
                ..ItemDef::plain(id, rs2009_protocol::trails::item_label(id).unwrap())
            });
        }
        for &(id, name, equipment_slot) in rs2009_protocol::diary::GEAR {
            defs.insert(ItemDef {
                equipment_slot,
                equipable: true,
                ..ItemDef::plain(id, name)
            });
        }
        for lamp in crate::lamps::LAMPS {
            if let Some(name) = rs2009_protocol::diary::item_label(lamp.item_id) {
                defs.insert(ItemDef::plain(lamp.item_id, name));
            }
        }
        defs.alchemy.extend([
            (1171, [8, 12]),
            (1205, [4, 6]),
            (1277, [10, 15]),
            (1351, [6, 9]),
            (1511, [1, 2]),
            (1333, [10240, 15360]),
            (841, [20, 30]),
            (882, [2, 4]),
        ]);
        defs.attacks.insert(
            841,
            AttackStats {
                speed: 4,
                sequence: 426,
                ranged: 8,
                ..Default::default()
            },
        );
        defs.attacks.insert(
            882,
            AttackStats {
                ranged_strength: 7,
                ..Default::default()
            },
        );
        defs
    }

    pub(crate) fn attack_stats(&self, id: u16) -> AttackStats {
        self.attacks.get(&id).copied().unwrap_or_default()
    }

    /// Loads the upstream `item_configs.json` (array of stringly-typed
    /// objects). Missing fields default; bad entries are skipped.
    pub fn load(path: &Path) -> Result<Self, LoadError> {
        let bytes = std::fs::read(path).map_err(LoadError::Io)?;
        let raw: Vec<Value> = serde_json::from_slice(&bytes)?;
        let mut defs = Self::empty();
        for entry in &raw {
            if let Some(def) = parse_entry(entry) {
                if str_field(entry, "tradeable") == Some("true")
                    || str_field(entry, "alchemizable") == Some("true")
                {
                    let prices = ["low_alchemy", "high_alchemy"].map(|key| {
                        str_field(entry, key)
                            .and_then(|n| n.parse().ok())
                            .unwrap_or(0)
                    });
                    defs.alchemy.insert(def.id, prices);
                }
                if def.equipable {
                    let bonuses = str_field(entry, "bonuses").unwrap_or_default();
                    defs.attacks.insert(
                        def.id,
                        AttackStats {
                            speed: str_field(entry, "attack_speed")
                                .and_then(|s| s.parse().ok())
                                .unwrap_or_default(),
                            sequence: str_field(entry, "attack_anims")
                                .and_then(|s| s.split(',').next()?.parse().ok())
                                .unwrap_or_default(),
                            stab: parse_bonus(bonuses, 0).unwrap_or_default(),
                            crush: parse_bonus(bonuses, 2).unwrap_or_default(),
                            ranged: parse_bonus(bonuses, 4).unwrap_or_default(),
                            ranged_strength: parse_bonus(bonuses, 14).unwrap_or_default(),
                        },
                    );
                }
                defs.defs.insert(def.id, def);
            }
        }
        for id in (7810..=7829).chain([7854, 7855, 7856, 7908, 7909, 7910]) {
            if let Some(name) = rs2009_protocol::adventures::rag_and_bone_man::item_name(id) {
                let mut def = ItemDef::plain(id, name);
                if id == 7810 {
                    def.shop_price = 1;
                }
                defs.defs.insert(id, def);
            }
        }
        for (id, name, price) in [(1931, "Empty pot", 1), (1935, "Jug", 1)] {
            defs.defs.entry(id).or_insert_with(|| ItemDef {
                shop_price: price,
                ..ItemDef::plain(id, name)
            });
        }
        defs.add_cape_defs();
        defs.insert(ItemDef::plain(62250, "Guthix experience lamp"));
        Ok(defs)
    }

    fn add_cape_defs(&mut self) {
        let cape = rs2009_protocol::activities::CAPE;
        self.insert(ItemDef {
            equipment_slot: slot::CAPE,
            equipable: true,
            ..ItemDef::plain(cape, rs2009_protocol::activities::item(cape).unwrap())
        });
        for cape in rs2009_protocol::capes::CAPES {
            for id in cape.base..=cape.hood() {
                let def = self
                    .defs
                    .entry(id)
                    .or_insert_with(|| ItemDef::plain(id, cape.label(id).unwrap()));
                def.equipable = true;
                def.equipment_slot = if id == cape.hood() {
                    slot::HEAD
                } else {
                    slot::CAPE
                };
                def.shop_price = cape.price();
            }
        }
    }

    pub(crate) fn alchemy_value(&self, id: u16, high: bool) -> Option<u32> {
        self.alchemy
            .get(&id)
            .map(|v| v[usize::from(high)])
            .filter(|&v| v > 0)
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

    /// Original 14-slot equipment position for a native item definition.
    pub(crate) fn rt4_equipment_slot(&self, id: u16) -> Option<u8> {
        let def = self.get(id)?;
        if !def.equipable {
            return None;
        }
        Some(match def.equipment_slot {
            0..=5 => def.equipment_slot,
            slot::LEGS => 7,
            slot::HANDS => 9,
            slot::FEET => 10,
            slot::RING => 12,
            slot::AMMO => 13,
            _ => return None,
        })
    }

    /// Display name for any id ("Item" when unknown).
    pub fn name(&self, id: u16) -> &str {
        if let Some(label) = rs2009_protocol::activities::item(id) {
            return label;
        }
        // The data file names every tier simply "Clue scroll" or "Casket".
        if let Some(label) = rs2009_protocol::trails::item_label(id) {
            return label;
        }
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
}

#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON parse error: {0}")]
    Json(#[from] serde_json::Error),
}

/// Map source EquipmentContainer positions into the native slot constants.
fn native_equipment_slot(source: u8) -> Option<u8> {
    Some(match source {
        0..=5 => source,
        7 => slot::LEGS,
        9 => slot::HANDS,
        10 => slot::FEET,
        12 => slot::RING,
        13 => slot::AMMO,
        _ => return None,
    })
}

/// Parses one upstream JSON entry (all fields are strings or null).
fn parse_entry(entry: &Value) -> Option<ItemDef> {
    let id: u16 = str_field(entry, "id")?.parse().ok()?;
    let name = str_field(entry, "name")?.to_string();
    let examine = str_field(entry, "examine").unwrap_or_default().to_string();
    let equipment_slot = str_field(entry, "equipment_slot")
        .and_then(|raw| raw.parse::<u8>().ok())
        .and_then(native_equipment_slot)
        .unwrap_or(SLOT_NONE);
    let equipable = equipment_slot != SLOT_NONE;
    // bonus index 11 = melee strength (validated against known items)
    let melee_strength = str_field(entry, "bonuses")
        .and_then(|b| parse_bonus(b, 11))
        .unwrap_or(0);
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
    // The shipped file also uses "{18,55}-{4,50}" for broad arrows.
    raw.split('-')
        .flat_map(|group| {
            let fields: Vec<_> = group.trim().trim_matches(['{', '}']).split(',').collect();
            fields
                .chunks_exact(2)
                .filter_map(|pair| {
                    let skill: u8 = pair[0].trim().parse().ok()?;
                    let level = pair[1].trim().parse().ok()?;
                    (skill < 24).then_some((skill, level))
                })
                .collect::<Vec<_>>()
        })
        .collect()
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
        // The fallback also includes quest gear and activity prizes.
        for id in [
            1277, 1205, 1351, 1265, 841, 1171, 1540, 2402, 1333, 882, 590, 303, 526, 995, 554, 555,
            556, 557, 558, 559, 1511,
        ] {
            assert!(defs.get(id).is_some(), "missing starter item {id}");
        }
        assert_eq!(
            defs.get(rs2009_protocol::activities::CAPE)
                .unwrap()
                .equipment_slot,
            slot::CAPE
        );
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
        // Count just the input rows, independent of native reward definitions.
        let mut parsed = defs
            .defs
            .values()
            .filter(|item| matches!(item.id, 1277 | 1359 | 526) || item.name == "bad")
            .map(|item| item.id)
            .collect::<Vec<_>>();
        parsed.sort_unstable();
        assert_eq!(parsed, [526, 1277, 1359], "the malformed entry is skipped");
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
    #[test]
    fn family_gauntlets_keep_bonuses_and_use_native_hand_slot() {
        let defs = ItemDefs::fallback();
        for id in 775..=778 {
            let item = defs.get(id).unwrap();
            assert!(item.equipable);
            assert_eq!(item.equipment_slot, slot::HANDS);
            assert_eq!(item.melee_strength, 2);
        }
        let parsed = parse_entry(
            &serde_json::json!({"id":"775","name":"Cooking gauntlets","equipment_slot":"9"}),
        )
        .unwrap();
        assert_eq!(parsed.equipment_slot, slot::HANDS);
    }
    #[test]
    fn rt4_equipment_all_source_positions_round_trip_through_native_aliases() {
        let native = [
            0, 1, 2, 3, 4, 5, SLOT_NONE, 6, SLOT_NONE, 7, 8, SLOT_NONE, 9, 13,
        ];
        let mut defs = ItemDefs::empty();
        for source in 0..14u8 {
            let id = 60_000 + u16::from(source);
            let entry = serde_json::json!({"id":id.to_string(), "name":"Reference", "equipment_slot":source.to_string()});
            let item = parse_entry(&entry).unwrap();
            assert_eq!(item.equipment_slot, native[usize::from(source)]);
            assert_eq!(item.equipable, ![6, 8, 11].contains(&source));
            defs.insert(item);
            assert_eq!(
                defs.rt4_equipment_slot(id),
                (!matches!(source, 6 | 8 | 11)).then_some(source)
            );
        }
        assert_eq!(native_equipment_slot(255), None);
        assert_eq!(native_equipment_slot(14), None);
    }
    #[test]
    fn rt4_fallback_equipment_positions_include_family_gloves_and_ammunition() {
        let defs = ItemDefs::fallback();
        assert_eq!(defs.rt4_equipment_slot(1277), Some(3));
        assert_eq!(defs.rt4_equipment_slot(1171), Some(5));
        assert_eq!(defs.rt4_equipment_slot(882), Some(13));
        for id in 775..=778 {
            assert_eq!(defs.rt4_equipment_slot(id), Some(9));
        }
        assert_eq!(defs.rt4_equipment_slot(526), None);
        assert_eq!(defs.rt4_equipment_slot(60000), None);
    }
}
