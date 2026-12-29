//! Combat conditions (#75): poison, disease, bind/freeze, teleblock and
//! multi-way combat zones, matching the upstream 2009Scape mechanics.
//!
//! Upstream sources:
//! * `core/game/system/timer/impl/Poison.kt` (30-tick timer, severity decay,
//!   damage `(severity + 4) / 5`)
//! * `core/game/system/timer/impl/Disease.kt` (30-tick timer, 25 hits,
//!   1..=4 damage and a random skill drain, never Hitpoints)
//! * `core/game/system/timer/impl/PoisonImmunity.kt` and teleblock timers
//! * `content/global/skill/magic/modern/BindSpell.java` (9/17/25 ticks)
//! * `core/game/world/map/zone/impl/MultiwayCombatZone.java` (the zone list)

use rs2009_db::saves::Position;

/// Ticks between poison hits (upstream timer run interval).
pub const POISON_INTERVAL: u16 = 30;
/// Ticks between disease hits.
pub const DISEASE_INTERVAL: u16 = 30;
/// How many disease hits a fresh disease lasts.
pub const DISEASE_HITS: u8 = 25;
/// Gravestone lifetime with the default (small) gravestone: 2 minutes.
pub const GRAVESTONE_TICKS: u64 = 200;
/// Number of items kept on death in normal single combat.
pub const KEEP_ITEMS: usize = 3;

/// Poison damage from a severity, upstream `floor((severity + 4) / 5)`.
pub fn poison_damage(severity: u16) -> i32 {
    severity.div_ceil(5) as i32
}

/// Bind/snare/entangle movement-lock duration in ticks
/// (`BindSpell.fireEffect`: 9, 17 and 25 ticks).
pub fn bind_ticks(spell: BindSpell) -> u16 {
    match spell {
        BindSpell::Bind => 9,
        BindSpell::Snare => 17,
        BindSpell::Entangle => 25,
    }
}

/// The three binding spells from the standard spellbook.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BindSpell {
    Bind,
    Snare,
    Entangle,
}

/// Returns the poison severity of a poisoned weapon by its item name.
/// Upstream `MeleeSwingHandler.adjustBattleState` checks the item name:
/// `(p++)`, `(s)` or `(kp)` -> 30, `(p+)` -> 25, `(p)` -> 20.
pub fn weapon_poison_severity(name: &str) -> Option<u16> {
    let lower = name.to_ascii_lowercase();
    if lower.contains("(p++") || lower.contains("(s)") || lower.contains("(kp)") {
        Some(30)
    } else if lower.contains("(p+)") {
        Some(25)
    } else if lower.contains("(p)") {
        Some(20)
    } else {
        None
    }
}

/// What drinking/eating a curative item does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CureEffect {
    /// Remove poison (and start the immunity timer).
    pub cure_poison: bool,
    /// Poison immunity timer length in ticks (0 = no timer).
    pub immunity_ticks: u32,
    /// Remove the disease completely (`RemoveTimerEffect("disease")`).
    pub cure_disease: bool,
    /// Reduce the remaining disease hits by 9 (Relicym's balm).
    pub ease_disease: bool,
    /// Hitpoints healed by the item (Guthix rest heals 5).
    pub heal: i32,
    /// True when the item is a potion (menu verb "Drink" rather than "Eat").
    pub potion: bool,
}

impl CureEffect {
    const fn none() -> Self {
        Self {
            cure_poison: false,
            immunity_ticks: 0,
            cure_disease: false,
            ease_disease: false,
            heal: 0,
            potion: false,
        }
    }
}

const ANTIPOISON: CureEffect = CureEffect {
    cure_poison: true,
    immunity_ticks: 150, // secondsToTicks(90) = 150 ticks
    ..CureEffect::none()
};
const ANTIPOISON_PLUS: CureEffect = CureEffect {
    cure_poison: true,
    immunity_ticks: 900, // 9 minutes
    ..CureEffect::none()
};
const ANTIPOISON_PLUS_PLUS: CureEffect = CureEffect {
    cure_poison: true,
    immunity_ticks: 1200, // 12 minutes
    ..CureEffect::none()
};
const SUPER_ANTIPOISON: CureEffect = CureEffect {
    cure_poison: true,
    immunity_ticks: 600, // 6 minutes
    ..CureEffect::none()
};
const ANTIPOISON_MIX: CureEffect = CureEffect {
    cure_poison: true,
    immunity_ticks: 150,
    heal: 3,
    potion: true,
    ..CureEffect::none()
};
const ANTIDOTE_PLUS_MIX: CureEffect = CureEffect {
    cure_poison: true,
    immunity_ticks: 900,
    heal: 6,
    potion: true,
    ..CureEffect::none()
};
const ANTIPOISON_SUPERMIX: CureEffect = CureEffect {
    cure_poison: true,
    immunity_ticks: 600,
    heal: 6,
    potion: true,
    ..CureEffect::none()
};
const GUTHIX_REST: CureEffect = CureEffect {
    cure_poison: true,
    heal: 5,
    ..CureEffect::none()
};
const SANFEW: CureEffect = CureEffect {
    cure_poison: true,
    immunity_ticks: 150,
    cure_disease: true,
    ..CureEffect::none()
};
const RELICYM: CureEffect = CureEffect {
    ease_disease: true,
    ..CureEffect::none()
};

/// Curative items from upstream `content/data/consumables/Consumables.java`
/// (antipoison, super antipoison, antidote+/++, Guthix rest, Sanfew serum,
/// Relicym's balm and the barbarian mixes).
pub fn cure_effect(item_id: u16) -> Option<CureEffect> {
    Some(match item_id {
        // Antipoison (3)/(2)/(1) + 4-dose id
        2446 | 175 | 177 | 179 => CureEffect {
            potion: true,
            ..ANTIPOISON
        },
        // Antidote+ (4)..(1)
        5943 | 5945 | 5947 | 5949 => CureEffect {
            potion: true,
            ..ANTIPOISON_PLUS
        },
        // Antidote++ (4)..(1)
        5952 | 5954 | 5956 | 5958 => CureEffect {
            potion: true,
            ..ANTIPOISON_PLUS_PLUS
        },
        // Super antipoison (4)..(1)
        2448 | 181 | 183 | 185 => CureEffect {
            potion: true,
            ..SUPER_ANTIPOISON
        },
        // Sanfew serum (4)..(1)
        10925 | 10927 | 10929 | 10931 => CureEffect {
            potion: true,
            ..SANFEW
        },
        // Guthix rest (4)..(1)
        4417 | 4419 | 4421 | 4423 => GUTHIX_REST,
        // Relicym's balm (4)..(1) and mix
        4842 | 4844 | 4846 | 4848 | 11437 | 11439 => CureEffect {
            potion: true,
            ..RELICYM
        },
        // Barbarian mixes
        11433 | 11435 => ANTIPOISON_MIX,
        11501 | 11503 => ANTIDOTE_PLUS_MIX,
        11473 | 11475 => ANTIPOISON_SUPERMIX,
        // Strange fruit removes poison (and gives 30% energy upstream)
        464 | 465 => CureEffect {
            cure_poison: true,
            ..CureEffect::none()
        },
        _ => return None,
    })
}

/// Poison karambwan: upstream `PoisonKarambwanEffect` hurts the eater for 5
/// when their hitpoints are above 5. Not a timer, but part of the same
/// consumable family.
pub const POISON_KARAMBWAN: u16 = 3146;

/// True when an item is a potion/curative the client should show as "Drink".
pub fn is_drink(item_id: u16) -> bool {
    cure_effect(item_id).is_some_and(|e| e.potion)
}

/// The multi-way combat rectangles from upstream
/// `MultiwayCombatZone.configure()` (inclusive tile bounds, `(min_x, min_y,
/// max_x, max_y, plane)`).
const MULTI_BORDERS: &[(u16, u16, u16, u16, u8)] = &[
    (3210, 9333, 3339, 9424, 0),
    (2607, 3296, 2644, 3332, 0),
    (2949, 3370, 3001, 3392, 0),
    (3250, 9800, 3342, 9870, 0),
    (3190, 3648, 3327, 3839, 0),
    (3200, 3840, 3390, 3967, 0),
    (2992, 3912, 3007, 3967, 0),
    (2946, 3816, 2959, 3831, 0),
    (3008, 3856, 3199, 3903, 0),
    (3008, 3600, 3071, 3711, 0),
    (3072, 3608, 3327, 3647, 0),
    (2624, 2550, 2690, 2619, 0),
    (2371, 5062, 2422, 5117, 0),
    (2896, 3595, 2927, 3630, 0),
    (2820, 5250, 2955, 5370, 0),
    (2892, 4435, 2932, 4464, 0),
    (2724, 5071, 2747, 5109, 0),
    (2256, 4680, 2287, 4711, 0),
    (3107, 3234, 3134, 3259, 0),
    (2931, 3514, 2940, 3518, 0),
    (2869, 3687, 2940, 3839, 0),
    (1728, 5120, 1791, 5247, 0),
    (3136, 3523, 3328, 3710, 0),
    (3282, 3159, 3303, 3177, 0),
    (3154, 3483, 3176, 3500, 2),
    (2424, 5105, 2536, 5183, 0),
    (2487, 10113, 2563, 10174, 0),
    (3097, 4224, 3225, 4317, 0),
    (3116, 5412, 3362, 5584, 0),
    (3078, 5520, 3123, 5552, 0),
    (2855, 9928, 2880, 9968, 0),
];

/// Regions registered by `MultiwayCombatZone.registerRegion(id)`; the region
/// id encodes `(x >> 6) << 8 | (y >> 6)`.
const MULTI_REGIONS: &[u16] = &[
    12341, 13972, 12107, 7505, 10554, 12337, 13131, 14682, 7236, 7492, 12615, 12616, 7748, 12610,
    11318, 11844, 10329, 13370, 12603, 14939, 9532, 10810, 12590, 10140,
];

/// True when the tile is inside an upstream multi-way combat zone.
pub fn in_multi_combat(pos: Position) -> bool {
    let region = ((pos.x as u32 >> 6) << 8) | (pos.y as u32 >> 6);
    if MULTI_REGIONS.contains(&(region as u16)) {
        return true;
    }
    MULTI_BORDERS
        .iter()
        .any(|&(min_x, min_y, max_x, max_y, plane)| {
            pos.plane == plane
                && pos.x >= min_x
                && pos.x <= max_x
                && pos.y >= min_y
                && pos.y <= max_y
        })
}

/// Indices of the items kept on death: the three most valuable stacks from
/// the combined inventory and equipment lists (upstream keeps the highest
/// value items, `shop_price` is the closest value in the item table).
pub fn kept_indices(values: &[u32]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..values.len()).collect();
    order.sort_by(|&a, &b| values[b].cmp(&values[a]).then(a.cmp(&b)));
    order.truncate(KEEP_ITEMS);
    order
}

/// Poison spider spawn tiles from the upstream cache spawn list
/// (`game/data/npc_spawns.json`, NPC 134). The first one is in Edgeville
/// Dungeon, reachable through the Edgeville dungeon ladder.
pub const POISON_SPIDER_ID: u16 = 134;
pub const POISON_SPIDER_SPAWNS: &[(u16, u16, u8)] =
    &[(2869, 9799, 0), (3088, 9945, 0), (3090, 9944, 0)];

/// Seed NPC spawns for the condition slice.
pub fn condition_npc_spawns() -> Vec<(u16, Position)> {
    POISON_SPIDER_SPAWNS
        .iter()
        .map(|&(x, y, plane)| (POISON_SPIDER_ID, Position { x, y, plane }))
        .collect()
}

/// Seed ground items so the feature can be tried near Lumbridge: a dose of
/// antipoison and a weapon poison vial on the Lumbridge Castle kitchen table
/// tile. (The item ids are upstream; the spawn tile is a convenience.)
pub const CONDITION_GROUND_ITEMS: &[(u16, u32, u16, u16)] = &[
    (175, 1, 3209, 3213), // Antipoison(3)
    (187, 1, 3210, 3213), // Weapon poison
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn poison_damage_matches_upstream_formula() {
        assert_eq!(poison_damage(1), 1);
        assert_eq!(poison_damage(6), 2);
        assert_eq!(poison_damage(20), 4);
        assert_eq!(poison_damage(30), 6);
        assert_eq!(poison_damage(40), 8);
        assert_eq!(poison_damage(80), 16);
    }

    #[test]
    fn bind_spell_ticks_match_upstream() {
        assert_eq!(bind_ticks(BindSpell::Bind), 9);
        assert_eq!(bind_ticks(BindSpell::Snare), 17);
        assert_eq!(bind_ticks(BindSpell::Entangle), 25);
    }

    #[test]
    fn weapon_names_map_to_poison_severity() {
        assert_eq!(weapon_poison_severity("Dragon dagger(p)"), Some(20));
        assert_eq!(weapon_poison_severity("Dragon dagger(p+)"), Some(25));
        assert_eq!(weapon_poison_severity("Dragon dagger(p++)"), Some(30));
        assert_eq!(weapon_poison_severity("Bronze dagger(s)"), Some(30));
        assert_eq!(weapon_poison_severity("Bronze dagger(kp)"), Some(30));
        assert_eq!(weapon_poison_severity("Dragon dagger"), None);
    }

    #[test]
    fn cure_items_match_consumable_table() {
        // antipoison: removes poison, 90 s immunity
        let anti = cure_effect(175).unwrap();
        assert!(anti.cure_poison);
        assert_eq!(anti.immunity_ticks, 150);
        assert!(anti.potion);
        // antidote++: 12 minutes
        assert_eq!(cure_effect(5952).unwrap().immunity_ticks, 1200);
        // super antipoison: 6 minutes
        assert_eq!(cure_effect(2448).unwrap().immunity_ticks, 600);
        // sanfew serum cures disease as well
        let sanfew = cure_effect(10925).unwrap();
        assert!(sanfew.cure_poison && sanfew.cure_disease);
        // relicym's balm eases disease only
        let relicym = cure_effect(4842).unwrap();
        assert!(!relicym.cure_poison && relicym.ease_disease);
        // strange fruit removes poison without a timer
        let fruit = cure_effect(464).unwrap();
        assert!(fruit.cure_poison && fruit.immunity_ticks == 0);
        // non-cure item
        assert!(cure_effect(995).is_none());
        assert!(cure_effect(187).is_none());
    }

    #[test]
    fn multi_combat_zone_matches_upstream_borders() {
        // Edgeville Dungeon / Wilderness strip border
        assert!(in_multi_combat(Position {
            x: 3222,
            y: 3648,
            plane: 0
        }));
        // Grand Exchange top floor border (plane 2 only)
        assert!(in_multi_combat(Position {
            x: 3160,
            y: 3490,
            plane: 2
        }));
        assert!(!in_multi_combat(Position {
            x: 3160,
            y: 3490,
            plane: 0
        }));
        // Lumbridge town centre is single-way
        assert!(!in_multi_combat(Position {
            x: 3222,
            y: 3218,
            plane: 0
        }));
        // region 12341 (Wilderness north of Varrock)
        assert!(in_multi_combat(Position {
            x: 3080,
            y: 3420,
            plane: 0
        }));
    }

    #[test]
    fn keeps_the_three_most_valuable_stacks() {
        let values = [5, 100, 50, 20, 500];
        let kept = kept_indices(&values);
        assert_eq!(kept.len(), 3);
        assert!(kept.contains(&4) && kept.contains(&1) && kept.contains(&2));
        // fewer than three stacks: all kept
        assert_eq!(kept_indices(&[1, 2]).len(), 2);
    }
}
