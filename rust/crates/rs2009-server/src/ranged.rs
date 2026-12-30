//! Ranged parity (#73): weapon/ammo tables, max-hit formula, attack speeds,
//! Ava's ammo recovery and weapon special attacks.
//!
//! The weapon table is the upstream `ranged_weapon_configs.json` (176 entries)
//! loaded once. Attack speed and bonuses come from `item_configs.json`.

use crate::items::ItemDefs;
use rs2009_db::saves::ItemStack;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::OnceLock;

const RANGED_CONFIGS: &str = include_str!("../../../game/data/ranged_weapon_configs.json");

/// Upstream `Weapon.WeaponType` indices in `ranged_weapon_configs.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeaponType {
    Default,
    Crossbow,
    DoubleShot,
    Thrown,
    Degrading,
    Staff,
    Chinchompa,
}

impl WeaponType {
    fn from_index(value: u16) -> Self {
        match value {
            1 => Self::Crossbow,
            2 => Self::DoubleShot,
            3 => Self::Thrown,
            4 => Self::Degrading,
            5 => Self::Staff,
            6 => Self::Chinchompa,
            _ => Self::Default,
        }
    }
}

/// One upstream ranged weapon definition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RangeWeapon {
    pub id: u16,
    pub name: String,
    pub ammo_slot: i16,
    pub weapon_type: WeaponType,
    pub animation: u16,
    pub drop_ammo: bool,
    pub ammunition: Vec<u16>,
}

fn table() -> &'static HashMap<u16, RangeWeapon> {
    static TABLE: OnceLock<HashMap<u16, RangeWeapon>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let raw: Vec<Value> = serde_json::from_str(RANGED_CONFIGS).expect("ranged configs parse");
        let mut out = HashMap::new();
        for entry in raw {
            let Some(id) = entry
                .get("itemId")
                .and_then(Value::as_str)
                .and_then(|v| v.parse::<u16>().ok())
            else {
                continue;
            };
            let field = |key: &str| {
                entry
                    .get(key)
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string()
            };
            let ammunition = field("ammunition")
                .split(',')
                .filter_map(|s| s.trim().parse::<u16>().ok())
                .collect();
            out.insert(
                id,
                RangeWeapon {
                    id,
                    name: field("name"),
                    ammo_slot: field("ammo_slot").parse().unwrap_or(-1),
                    weapon_type: WeaponType::from_index(field("weapon_type").parse().unwrap_or(0)),
                    animation: field("animation").parse().unwrap_or(426),
                    drop_ammo: field("drop_ammo") == "true",
                    ammunition,
                },
            );
        }
        out
    })
}

/// Upstream range weapon definition for an item id.
pub fn weapon(id: u16) -> Option<&'static RangeWeapon> {
    table().get(&id)
}

/// The equipped weapon item id (upstream equipment slot 3).
pub fn equipped_weapon(player: &crate::player::Player, defs: &ItemDefs) -> Option<(u16, usize)> {
    player
        .equipment
        .iter()
        .enumerate()
        .find(|(_, stack)| {
            defs.get(stack.id)
                .is_some_and(|d| d.equipment_slot == crate::items::slot::WEAPON)
        })
        .map(|(idx, stack)| (stack.id, idx))
}

/// The index of the equipped ammunition stack that this weapon fires.
/// Thrown weapons use their own weapon stack (slot 3); bows and crossbows
/// use the quiver slot (upstream slot 13) and require a matching ammo id.
pub fn ammo_index(
    player: &crate::player::Player,
    weapon_id: u16,
    weapon_stack_index: usize,
) -> Option<usize> {
    let def = weapon(weapon_id)?;
    if def.ammo_slot == 3 {
        let stack = player.equipment.get(weapon_stack_index)?;
        if stack.amount > 0 && def.ammunition.contains(&stack.id) {
            return Some(weapon_stack_index);
        }
        return None;
    }
    player
        .equipment
        .iter()
        .enumerate()
        .find(|(idx, stack)| {
            *idx != weapon_stack_index && stack.amount > 0 && def.ammunition.contains(&stack.id)
        })
        .map(|(idx, _)| idx)
}

/// True when the equipped weapon is a ranged weapon from the upstream table
/// and has matching ammunition (or is a degrading / thrown weapon).
pub fn has_ammo(player: &crate::player::Player, defs: &ItemDefs) -> bool {
    let Some((id, w_idx)) = equipped_weapon(player, defs) else {
        return false;
    };
    let Some(def) = weapon(id) else {
        return false;
    };
    if def.weapon_type == WeaponType::Degrading {
        return true;
    }
    let Some(a_idx) = ammo_index(player, id, w_idx) else {
        return false;
    };
    let amount = player.equipment[a_idx].amount;
    amount
        >= if def.weapon_type == WeaponType::DoubleShot {
            2
        } else {
            1
        }
}

/// Ranged strength bonus summed over worn equipment (bonus index 14).
pub fn ranged_strength_bonus(defs: &ItemDefs, equipment: &[ItemStack]) -> i32 {
    equipment
        .iter()
        .map(|s| defs.get(s.id).map(|d| d.ranged_strength).unwrap_or(0))
        .sum()
}

/// Ranged max hit: `floor((0.5 + eff * (bonus + 64) / 640.0) * modifier)`
/// where `eff = level + 8` (upstream `RangeSwingHandler.calculateHit`).
pub fn max_hit(level: u8, strength_bonus: i32, modifier: f64) -> u32 {
    let eff = level as f64 + 8.0;
    let style_bonus = strength_bonus as f64 + 64.0;
    ((0.5 + eff * style_bonus / 640.0) * modifier).floor() as u32
}

/// Attack speed from the item config (`attack_speed`, default 4).
pub fn attack_speed(defs: &ItemDefs, weapon_id: u16) -> u8 {
    defs.get(weapon_id)
        .map(|d| d.attack_speed)
        .filter(|&s| s > 0)
        .unwrap_or(4)
}

/// Weapon attack animation from the upstream table.
pub fn animation(weapon_id: u16) -> u16 {
    weapon(weapon_id).map(|w| w.animation).unwrap_or(426)
}

// ---- weapon specials (#73) ------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpecialKind {
    /// Dragon dagger "Puncture": two hits at 1.15x max hit.
    Puncture,
    /// Magic shortbow "Snapshot": two hits at normal max hit.
    Snapshot,
    /// Granite maul "Quick Smash": one instant hit on toggle.
    QuickSmash,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Special {
    pub kind: SpecialKind,
    pub energy: u8,
}

/// Starter ranged equipment seeded near Lowe's Archery Emporium in Varrock
/// (Lowe's tile is 3232,3423 in the upstream spawn list) so every ranged
/// path (#73) is reachable without a quest or a hidden tournament shop.
pub const RANGED_GROUND_ITEMS: &[(u16, u32, u16, u16)] = &[
    (9185, 1, 3232, 3421),   // rune crossbow
    (9144, 100, 3233, 3421), // rune bolts
    (861, 1, 3234, 3421),    // magic shortbow
    (892, 100, 3235, 3421),  // rune arrows
    (1215, 1, 3236, 3421),   // dragon dagger
    (4153, 1, 3237, 3421),   // granite maul
    (10499, 1, 3238, 3421),  // Ava's accumulator
];

pub const SPECIAL_ENERGY_MAX: u8 = 100;
pub const SPECIAL_ENERGY_RESTORE_TICKS: u64 = 50;
pub const SPECIAL_ENERGY_RESTORE_AMOUNT: u8 = 10;

/// Special attack for a weapon id, matching the upstream handler registrations.
pub fn special_for(weapon_id: u16) -> Option<Special> {
    match weapon_id {
        1215 | 1231 | 5680 | 5698 | 13465 | 13466 | 13467 | 13468 => Some(Special {
            kind: SpecialKind::Puncture,
            energy: 25,
        }),
        861 => Some(Special {
            kind: SpecialKind::Snapshot,
            energy: 55,
        }),
        4153 => Some(Special {
            kind: SpecialKind::QuickSmash,
            energy: 50,
        }),
        _ => None,
    }
}

/// Upstream `Settings.drainSpecial`: requires the bar to be toggled, always
/// untoggles it, and refuses (with the upstream message) when energy is short.
pub fn drain_special(special_toggled: &mut bool, energy: &mut u8, amount: u8) -> bool {
    if !*special_toggled {
        return false;
    }
    *special_toggled = false;
    if amount > *energy {
        return false;
    }
    *energy -= amount;
    true
}

/// Ava's device check: Attractor / Accumulator save 80% of fired ammo
/// (upstream `RangeSwingHandler.getDropRate`). Returns true when the shot is
/// saved and the ammo should not be consumed.
pub fn avas_saves(equipment: &[ItemStack], rng_roll: u8) -> bool {
    let has_avas = equipment.iter().any(|s| matches!(s.id, 10498 | 10499));
    has_avas && rng_roll < 80
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_loads_real_upstream_weapons() {
        let bow = weapon(861).expect("magic shortbow");
        assert_eq!(bow.weapon_type, WeaponType::Default);
        assert_eq!(bow.ammo_slot, 13);
        assert!(bow.ammunition.contains(&892));
        let crossbow = weapon(9185).expect("rune crossbow");
        assert_eq!(crossbow.weapon_type, WeaponType::Crossbow);
        assert!(crossbow.ammunition.contains(&9144));
        let dart = weapon(811).expect("rune dart");
        assert_eq!(dart.weapon_type, WeaponType::Thrown);
        assert_eq!(dart.ammo_slot, 3);
        assert_eq!(dart.animation, 6600);
    }

    #[test]
    fn ranged_max_hit_formula_matches_upstream() {
        // Rune crossbow (ranged bonus 90) + rune bolts (115), range 70:
        // floor(0.5 + 78 * (205+64) / 640) = floor(33.28) = 33.
        assert_eq!(max_hit(70, 205, 1.0), 33);
        // Dragon dagger special modifier 1.15 on normal max.
        assert_eq!(max_hit(70, 205, 1.15), 38);
        // No bonus, level 1: floor(0.5 + 9*64/640) = floor(1.4) = 1.
        assert_eq!(max_hit(1, 0, 1.0), 1);
    }

    #[test]
    fn item_config_parses_ranged_bonuses_and_speed() {
        let json = r#"[
            {"id":"9185","name":"Rune crossbow","equipment_slot":"3","bonuses":"0,0,0,0,90,0,0,0,0,0,0,0,0,0,0","attack_speed":"6","shop_price":"16200"},
            {"id":"9144","name":"Rune bolts","equipment_slot":"13","bonuses":"0,0,0,0,0,0,0,0,0,0,0,0,0,0,115"},
            {"id":"1215","name":"Dragon dagger","equipment_slot":"3","bonuses":"40,25,-4,1,0,0,0,0,1,0,0,40,0,0,0","attack_speed":"4"}
        ]"#;
        // load via temp file so the real loader path is covered
        let dir = std::env::temp_dir().join(format!("rs2009_ranged_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("item_configs.json");
        std::fs::write(&path, json).unwrap();
        let defs = ItemDefs::load(&path).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        let xbow = defs.get(9185).unwrap();
        assert_eq!(xbow.ranged_attack, 90);
        assert_eq!(xbow.attack_speed, 6);
        assert_eq!(xbow.ranged_strength, 0);
        let bolts = defs.get(9144).unwrap();
        assert_eq!(bolts.ranged_strength, 115);
        let dagger = defs.get(1215).unwrap();
        assert_eq!(dagger.melee_strength, 40);
        assert_eq!(dagger.attack_speed, 4);
        // Sum worn ranged strength: bolts 115 + crossbow 0.
        let worn = vec![
            ItemStack {
                id: 9185,
                amount: 1,
            },
            ItemStack {
                id: 9144,
                amount: 50,
            },
        ];
        assert_eq!(ranged_strength_bonus(&defs, &worn), 115);
    }

    #[test]
    fn weapon_specials_and_energy_drain() {
        assert_eq!(
            special_for(5698),
            Some(Special {
                kind: SpecialKind::Puncture,
                energy: 25
            })
        );
        assert_eq!(
            special_for(861),
            Some(Special {
                kind: SpecialKind::Snapshot,
                energy: 55
            })
        );
        assert_eq!(
            special_for(4153),
            Some(Special {
                kind: SpecialKind::QuickSmash,
                energy: 50
            })
        );
        assert_eq!(special_for(841), None);
        let mut toggled = true;
        let mut energy = 100;
        assert!(drain_special(&mut toggled, &mut energy, 55));
        assert!(!toggled);
        assert_eq!(energy, 45);
        // Not toggled: does nothing.
        assert!(!drain_special(&mut toggled, &mut energy, 25));
        // Toggled but too low: untoggles without draining.
        toggled = true;
        assert!(!drain_special(&mut toggled, &mut energy, 50));
        assert!(!toggled);
        assert_eq!(energy, 45);
    }

    #[test]
    fn avas_saves_eighty_percent() {
        let cape = vec![ItemStack {
            id: 10499,
            amount: 1,
        }];
        assert!(avas_saves(&cape, 0));
        assert!(avas_saves(&cape, 79));
        assert!(!avas_saves(&cape, 80));
        assert!(!avas_saves(&[], 0));
    }
}
