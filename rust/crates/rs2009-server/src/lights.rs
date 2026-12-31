//! Light sources and dark zones (#110).
//!
//! Ported from upstream `content/data/LightSource.java` and
//! `content/global/skill/crafting/lightsources/LightSources.kt`:
//! * the eleven light sources with their unlit/lit ids, Firemaking levels
//!   and the overlay strength shown inside a dark area,
//! * the dark zones of `DarkZone.java` (regions and border boxes),
//! * the overlay id chosen for a player: 96 = darkness, 97 = dim,
//!   98 = medium, 0 = clear.

use rs2009_db::saves::{ItemStack, Position};

/// Upstream `Components.DARKNESS_OVERLAY` (96): total darkness, insects bite.
pub const DARKNESS: u8 = 96;
/// Upstream `Components.DARKNESS_LIGHT_97`: dim light.
pub const DARKNESS_LIGHT: u8 = 97;
/// Upstream `Components.DARKNESS_MEDIUM_98`: medium light.
pub const DARKNESS_MEDIUM: u8 = 98;

/// One light source. `open` sources (candles, torches) have no glass.
pub struct Light {
    pub name: &'static str,
    pub raw: u16,
    pub lit: u16,
    pub level: u8,
    /// Overlay id seen while this source is active in a dark zone
    /// (`0` = bright enough to clear the darkness, upstream `-1`).
    pub overlay: u8,
}

/// All upstream light sources, in enum order.
pub const LIGHTS: &[Light] = &[
    Light {
        name: "candle",
        raw: 36,
        lit: 33,
        level: 0,
        overlay: DARKNESS_MEDIUM,
    },
    Light {
        name: "black candle",
        raw: 38,
        lit: 32,
        level: 0,
        overlay: DARKNESS_MEDIUM,
    },
    Light {
        name: "torch",
        raw: 596,
        lit: 594,
        level: 0,
        overlay: DARKNESS_MEDIUM,
    },
    Light {
        name: "candle lantern",
        raw: 4529,
        lit: 4531,
        level: 4,
        overlay: DARKNESS_MEDIUM,
    },
    Light {
        name: "black candle lantern",
        raw: 4532,
        lit: 4534,
        level: 4,
        overlay: DARKNESS_MEDIUM,
    },
    Light {
        name: "oil lamp",
        raw: 4522,
        lit: 4524,
        level: 12,
        overlay: DARKNESS_LIGHT,
    },
    Light {
        name: "oil lantern",
        raw: 4537,
        lit: 4539,
        level: 26,
        overlay: DARKNESS_LIGHT,
    },
    Light {
        name: "bullseye lantern",
        raw: 4548,
        lit: 4550,
        level: 49,
        overlay: 0,
    },
    Light {
        name: "sapphire lantern",
        raw: 4701,
        lit: 4702,
        level: 49,
        overlay: 0,
    },
    Light {
        name: "emerald lantern",
        raw: 9064,
        lit: 9065,
        level: 49,
        overlay: 0,
    },
    Light {
        name: "mining helmet",
        raw: 5014,
        lit: 5013,
        level: 65,
        overlay: DARKNESS_LIGHT,
    },
];

/// Finds a light source by its unlit (or filled, unlit) item id.
pub fn for_raw(id: u16) -> Option<&'static Light> {
    LIGHTS.iter().find(|l| l.raw == id)
}

/// Finds a light source by its lit item id.
pub fn for_lit(id: u16) -> Option<&'static Light> {
    LIGHTS.iter().find(|l| l.lit == id)
}

/// Finds a light source by either id.
pub fn for_any(id: u16) -> Option<&'static Light> {
    LIGHTS.iter().find(|l| l.raw == id || l.lit == id)
}

/// The lit source the player carries: inventory first, then equipment
/// (upstream `LightSource.getActiveLightSource`).
pub fn active(inventory: &[ItemStack], equipment: &[ItemStack]) -> Option<&'static Light> {
    inventory
        .iter()
        .find_map(|s| for_lit(s.id))
        .or_else(|| equipment.iter().find_map(|s| for_lit(s.id)))
}

/// Regions fully dark in upstream `DarkZone.configure`.
const DARK_REGIONS: [u16; 3] = [12693, 12948, 12949];

/// Border boxes from upstream `DarkZone.configure` as
/// `(min_x, min_y, max_x, max_y)`.
const DARK_BORDERS: [(u16, u16, u16, u16); 3] = [
    (1728, 5120, 1791, 5247),
    (3222, 9600, 3306, 9661),
    (3717, 9346, 3841, 9473),
];

/// World region id of a tile: `(x >> 6) << 8 | (y >> 6)`.
fn region_id(pos: Position) -> u16 {
    ((pos.x >> 6) << 8) | (pos.y >> 6)
}

/// True inside an upstream dark zone (plane 0 only, as `ZoneBorders`).
pub fn in_dark_zone(pos: Position) -> bool {
    if pos.plane != 0 {
        return false;
    }
    if DARK_REGIONS.contains(&region_id(pos)) {
        return true;
    }
    DARK_BORDERS
        .iter()
        .any(|&(x1, y1, x2, y2)| pos.x >= x1 && pos.x <= x2 && pos.y >= y1 && pos.y <= y2)
}

/// Upstream region 10648 (Temple of Ikov basement): dropping or
/// extinguishing the active light source there is refused.
pub fn blocks_removal(pos: Position) -> bool {
    in_dark_zone(pos) || region_id(pos) == 10648
}

/// True when the tinderbox cannot be used here (Sea Slug fishing
/// platform, upstream region 11059).
pub fn tinderbox_damp(pos: Position) -> bool {
    region_id(pos) == 11059
}

/// The darkness overlay id for a player at `pos`: `0` = clear,
/// else `DARKNESS`, `DARKNESS_LIGHT` or `DARKNESS_MEDIUM`.
pub fn overlay(pos: Position, inventory: &[ItemStack], equipment: &[ItemStack]) -> u8 {
    if !in_dark_zone(pos) {
        return 0;
    }
    if crate::world::capes::grants(equipment, rs2009_protocol::packets::skill_id::FIREMAKING) {
        return 0;
    }
    match active(inventory, equipment) {
        None => DARKNESS,
        Some(light) => light.overlay,
    }
}

/// Recomputes the overlay against the last one sent (`last` starts at
/// `255` so the first check always reports). Returns the new overlay id
/// when it changed.
pub fn sync(
    last: &mut u8,
    pos: Position,
    inventory: &[ItemStack],
    equipment: &[ItemStack],
) -> Option<u8> {
    let new = overlay(pos, inventory, equipment);
    if *last == new {
        None
    } else {
        *last = new;
        Some(new)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stack(id: u16) -> ItemStack {
        ItemStack { id, amount: 1 }
    }

    #[test]
    fn tables_match_upstream() {
        assert_eq!(LIGHTS.len(), 11);
        // ids and Firemaking levels from LightSources.kt
        for (raw, lit, level) in [
            (36, 33, 0),      // white candle
            (38, 32, 0),      // black candle
            (596, 594, 0),    // torch
            (4529, 4531, 4),  // white candle lantern
            (4532, 4534, 4),  // black candle lantern
            (4522, 4524, 12), // oil lamp
            (4537, 4539, 26), // oil lantern
            (4548, 4550, 49), // bullseye lantern
            (4701, 4702, 49), // sapphire lantern
            (9064, 9065, 49), // emerald lantern
            (5014, 5013, 65), // mining helmet
        ] {
            let l = for_raw(raw).unwrap_or_else(|| panic!("raw {raw} missing"));
            assert_eq!(l.lit, lit, "raw {raw}");
            assert_eq!(l.level, level, "raw {raw}");
            assert_eq!(for_lit(lit).unwrap().raw, raw);
            assert_eq!(for_any(lit).unwrap().raw, raw);
            assert_eq!(for_any(raw).unwrap().lit, lit);
        }
        // overlay strengths from LightSource.java
        assert_eq!(for_lit(33).unwrap().overlay, DARKNESS_MEDIUM); // candle
        assert_eq!(for_lit(4531).unwrap().overlay, DARKNESS_MEDIUM); // candle lantern
        assert_eq!(for_lit(4539).unwrap().overlay, DARKNESS_LIGHT); // oil lantern
        assert_eq!(for_lit(5013).unwrap().overlay, DARKNESS_LIGHT); // mining helmet
        assert_eq!(for_lit(4550).unwrap().overlay, 0); // bullseye lantern
    }

    #[test]
    fn active_checks_inventory_then_equipment() {
        let empty: [ItemStack; 0] = [];
        assert!(active(&[stack(36)], &empty).is_none());
        assert_eq!(active(&[stack(36), stack(33)], &empty).unwrap().lit, 33);
        // worn mining helmet lights the way too
        let inv = [stack(36)];
        let equip = [stack(5013)];
        assert_eq!(active(&inv, &equip).unwrap().lit, 5013);
        // inventory wins over equipment
        let equip = [stack(5013), stack(4550)];
        let inv = [stack(594)];
        assert_eq!(active(&inv, &equip).unwrap().lit, 594);
    }

    #[test]
    fn dark_zones_match_upstream() {
        // region 12693 (near the Lumbridge swamp caves)
        assert!(in_dark_zone(Position {
            x: 3150,
            y: 9560,
            plane: 0
        }));
        // regions 12948 and 12949
        assert!(in_dark_zone(Position {
            x: 3220,
            y: 9500,
            plane: 0
        }));
        assert!(in_dark_zone(Position {
            x: 3220,
            y: 9560,
            plane: 0
        }));
        // border box 1728,5120..1791,5247
        assert!(in_dark_zone(Position {
            x: 1750,
            y: 5200,
            plane: 0
        }));
        // border box 3222,9600..3306,9661
        assert!(in_dark_zone(Position {
            x: 3300,
            y: 9650,
            plane: 0
        }));
        // border box 3717,9346..3841,9473
        assert!(in_dark_zone(Position {
            x: 3720,
            y: 9470,
            plane: 0
        }));
        // Lumbridge spawn is in daylight
        assert!(!in_dark_zone(Position {
            x: 3222,
            y: 3218,
            plane: 0
        }));
        // another plane is never dark
        assert!(!in_dark_zone(Position {
            x: 3150,
            y: 9560,
            plane: 1
        }));
        // Temple of Ikov region 10648 is not a DarkZone (own handlers)
        assert!(!in_dark_zone(Position {
            x: 2639,
            y: 9738,
            plane: 0
        }));
        assert!(blocks_removal(Position {
            x: 2639,
            y: 9738,
            plane: 0
        }));
    }

    #[test]
    fn overlay_follows_light_source() {
        let dark = Position {
            x: 1750,
            y: 5200,
            plane: 0,
        };
        let daylight = Position {
            x: 3222,
            y: 3218,
            plane: 0,
        };
        let empty: [ItemStack; 0] = [];
        // no light: total darkness
        assert_eq!(overlay(dark, &empty, &empty), DARKNESS);
        // lit candle: medium
        assert_eq!(overlay(dark, &[stack(33)], &empty), DARKNESS_MEDIUM);
        // oil lantern: dim
        assert_eq!(overlay(dark, &[stack(4539)], &empty), DARKNESS_LIGHT);
        // bullseye lantern: clear
        assert_eq!(overlay(dark, &[stack(4550)], &empty), 0);
        // unlit items do nothing
        assert_eq!(overlay(dark, &[stack(36), stack(4537)], &empty), DARKNESS);
        // outside the dark zone the overlay is always clear
        assert_eq!(overlay(daylight, &empty, &empty), 0);
        assert_eq!(overlay(daylight, &[stack(33)], &empty), 0);
        // sync only reports changes
        let mut last = 255u8;
        assert_eq!(sync(&mut last, daylight, &empty, &empty), Some(0));
        assert_eq!(sync(&mut last, daylight, &empty, &empty), None);
        assert_eq!(sync(&mut last, dark, &empty, &empty), Some(DARKNESS));
        assert_eq!(sync(&mut last, dark, &[stack(33)], &empty), Some(98));
        assert_eq!(sync(&mut last, dark, &empty, &empty), Some(DARKNESS));
    }
}
