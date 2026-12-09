//! Runecrafting (#59): the 15th F2P skill — rune essence mining, the four
//! F2P altar ruins (plus fire and body, all craftable free-to-play in 2009),
//! the interior altars and the craft math.
//!
//! Object ids and positions verified against the real 530 cache (`l` files,
//! see `probe_rc`): the "Mysterious Ruins" are locs 2452-2457, the interior
//! altars 2478-2483 and the exit portals 2465-2470. The rune essence mine
//! (region 45,75) carries four "Rune essence" rocks (2491) and four
//! portals (2492). XP and per-level rune multiples match the upstream
//! `RunecraftingData.kt` / `Rune.java` tables.

use rs2009_protocol::packets::skill_id;

/// Rune essence (the F2P craft ingredient).
pub const ITEM_RUNE_ESSENCE: u16 = 1436;

/// The Rune essence rocks in the essence mine (region 45,75).
pub const OBJECT_RUNE_ESSENCE_ROCK: u16 = 2491;
/// The exit portals of the essence mine.
pub const OBJECT_RUNE_ESSENCE_PORTAL: u16 = 2492;

/// One F2P altar: surface ruin -> interior (altar + exit portal).
#[derive(Debug, Clone, Copy)]
pub struct AltarDef {
    /// Rune display name ("Air").
    pub rune: &'static str,
    /// Rune item id (556 air ...).
    pub rune_item: u16,
    /// The talisman that attunes entry (1438 air ...).
    pub talisman: u16,
    /// Runecrafting level required to craft.
    pub req_level: u8,
    /// XP per essence crafted (upstream Rune.java).
    pub xp: f64,
    /// One extra rune every N levels (upstream multiple tables).
    pub multiple_every: u8,
    /// The surface "Mysterious Ruins" loc (2452 air ...).
    pub ruin_obj: u16,
    /// Where the ruins stand (verified cache locs).
    pub ruin_pos: (u16, u16),
    /// The interior altar loc (2478 air ...).
    pub altar_obj: u16,
    /// Where the altar stands inside the rift.
    pub altar_pos: (u16, u16),
    /// The interior exit portal loc (2465 air ...).
    pub portal_obj: u16,
    /// Where the exit portal stands inside the rift (verified cache locs).
    pub portal_pos: (u16, u16),
    /// Where the player lands inside the rift (upstream MysteriousRuins.end,
    /// adjacent to the portal).
    pub interior_pos: (u16, u16),
    /// Where the exit portal returns on the surface (upstream base).
    pub exit_pos: (u16, u16),
}

/// The six F2P-craftable altars with the real 2009 numbers.
pub const F2P_ALTARS: &[AltarDef] = &[
    AltarDef {
        rune: "Air",
        rune_item: 556,
        talisman: 1438,
        req_level: 1,
        xp: 5.0,
        multiple_every: 11,
        ruin_obj: 2452,
        ruin_pos: (2984, 3291),
        altar_obj: 2478,
        altar_pos: (2843, 4833),
        portal_obj: 2465,
        portal_pos: (2841, 4828),
        interior_pos: (2841, 4829),
        exit_pos: (2983, 3292),
    },
    AltarDef {
        rune: "Mind",
        rune_item: 558,
        talisman: 1448,
        req_level: 2,
        xp: 5.5,
        multiple_every: 14,
        ruin_obj: 2453,
        ruin_pos: (2981, 3513),
        altar_obj: 2479,
        altar_pos: (2785, 4840),
        portal_obj: 2466,
        portal_pos: (2793, 4827),
        interior_pos: (2793, 4828),
        exit_pos: (2980, 3514),
    },
    AltarDef {
        rune: "Water",
        rune_item: 555,
        talisman: 1444,
        req_level: 5,
        xp: 6.0,
        multiple_every: 19,
        ruin_obj: 2454,
        ruin_pos: (3184, 3164),
        altar_obj: 2480,
        altar_pos: (3483, 4835),
        portal_obj: 2467,
        portal_pos: (3495, 4832),
        interior_pos: (3482, 4838),
        exit_pos: (3183, 3163),
    },
    AltarDef {
        rune: "Earth",
        rune_item: 557,
        talisman: 1440,
        req_level: 9,
        xp: 6.5,
        multiple_every: 26,
        ruin_obj: 2455,
        ruin_pos: (3305, 3473),
        altar_obj: 2481,
        altar_pos: (2657, 4840),
        portal_obj: 2468,
        portal_pos: (2655, 4829),
        interior_pos: (2655, 4830),
        exit_pos: (3304, 3475),
    },
    AltarDef {
        rune: "Fire",
        rune_item: 554,
        talisman: 1442,
        req_level: 14,
        xp: 7.0,
        multiple_every: 35,
        ruin_obj: 2456,
        ruin_pos: (3312, 3254),
        altar_obj: 2482,
        altar_pos: (2584, 4837),
        portal_obj: 2469,
        portal_pos: (2576, 4846),
        interior_pos: (2574, 4849),
        exit_pos: (3312, 3253),
    },
    AltarDef {
        rune: "Body",
        rune_item: 559,
        talisman: 1446,
        req_level: 20,
        xp: 7.5,
        multiple_every: 46,
        ruin_obj: 2457,
        ruin_pos: (3052, 3444),
        altar_obj: 2483,
        altar_pos: (2522, 4839),
        portal_obj: 2470,
        portal_pos: (2521, 4833),
        interior_pos: (2521, 4834),
        exit_pos: (3051, 3443),
    },
];

/// The altar a surface ruin id stands for.
pub fn ruin_def(obj_id: u16) -> Option<&'static AltarDef> {
    F2P_ALTARS.iter().find(|a| a.ruin_obj == obj_id)
}

/// The altar an interior altar id belongs to.
pub fn altar_def(obj_id: u16) -> Option<&'static AltarDef> {
    F2P_ALTARS.iter().find(|a| a.altar_obj == obj_id)
}

/// The altar an interior exit-portal id belongs to.
pub fn portal_def(obj_id: u16) -> Option<&'static AltarDef> {
    F2P_ALTARS.iter().find(|a| a.portal_obj == obj_id)
}

/// The altar a talisman item attunes (for the Locate action).
pub fn talisman_def(item_id: u16) -> Option<&'static AltarDef> {
    F2P_ALTARS.iter().find(|a| a.talisman == item_id)
}

/// Runes crafted per essence at the given level: the upstream multiple
/// tables are exactly `1 + level / step` (air at 11 -> 2 runes at level 11).
pub fn craft_multiple(level: u8, def: &AltarDef) -> u32 {
    1 + u32::from(level) / u32::from(def.multiple_every)
}

/// The essence mine landing tiles (upstream EssenceTeleport.LOCATIONS —
/// the four rock clusters around the cavern).
pub const ESSENCE_MINE_LANDINGS: &[(u16, u16)] =
    &[(2911, 4832), (2913, 4837), (2930, 4850), (2922, 4820)];

/// Where the essence mine portal returns you: Sedridor's camp in this
/// rewrite (he spawns at 3209,3162 south of Lumbridge by the swamps;
/// upstream parks him in the Wizards' Tower basement at 3107,9573).
pub const SEDRIDOR_BASEMENT: (u16, u16) = (3209, 3161);

/// The rune essence rocks and portals to seed (cache-verified placements).
pub fn essence_mine_objects() -> Vec<(u16, u16, u16)> {
    // (obj_id, x, y)
    vec![
        (OBJECT_RUNE_ESSENCE_ROCK, 2891, 4847),
        (OBJECT_RUNE_ESSENCE_ROCK, 2893, 4812),
        (OBJECT_RUNE_ESSENCE_ROCK, 2925, 4848),
        (OBJECT_RUNE_ESSENCE_ROCK, 2927, 4814),
        (OBJECT_RUNE_ESSENCE_PORTAL, 2885, 4850),
        (OBJECT_RUNE_ESSENCE_PORTAL, 2889, 4813),
        (OBJECT_RUNE_ESSENCE_PORTAL, 2932, 4854),
        (OBJECT_RUNE_ESSENCE_PORTAL, 2933, 4815),
    ]
}

/// The runecrafting world objects to seed: the six surface ruins, the six
/// interior altars and the six interior exit portals.
pub fn altar_objects() -> Vec<(u16, u16, u16)> {
    let mut out = Vec::new();
    for a in F2P_ALTARS {
        out.push((a.ruin_obj, a.ruin_pos.0, a.ruin_pos.1));
        out.push((a.altar_obj, a.altar_pos.0, a.altar_pos.1));
        out.push((a.portal_obj, a.portal_pos.0, a.portal_pos.1));
    }
    out
}

/// Talisman Locate: the compass direction the ruin lies in (upstream
/// Talisman.locate wording). RS bearings: +y is north, +x is east.
pub fn locate_direction(from: (u16, u16), to: (u16, u16)) -> &'static str {
    let (dx, dy) = (to.0 as i32 - from.0 as i32, to.1 as i32 - from.1 as i32);
    match (dx, dy) {
        (dx, dy) if dx == 0 && dy == 0 => "",
        (dx, dy) if dx > 0 && dy > 0 => "north-east",
        (dx, dy) if dx > 0 && dy < 0 => "south-east",
        (dx, dy) if dx < 0 && dy > 0 => "north-west",
        (dx, dy) if dx < 0 && dy < 0 => "south-west",
        (_, dy) if dy > 0 => "north",
        (_, dy) if dy < 0 => "south",
        (dx, _) if dx > 0 => "east",
        _ => "west",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn altars_cover_the_f2p_set_with_unique_objects() {
        assert_eq!(F2P_ALTARS.len(), 6);
        for a in F2P_ALTARS {
            // rune item ids: air 556, mind 558, water 555, earth 557,
            // fire 554, body 559 — the stackable(554..=562) band
            assert!((554..=562).contains(&a.rune_item), "{} rune id", a.rune);
        }
        let mut ids: Vec<u16> = Vec::new();
        for a in F2P_ALTARS {
            ids.extend_from_slice(&[a.ruin_obj, a.altar_obj, a.portal_obj, a.talisman]);
        }
        let n = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), n, "ruin/altar/portal/talisman ids unique");
        // lookups agree
        for a in F2P_ALTARS {
            assert_eq!(ruin_def(a.ruin_obj).map(|d| d.rune_item), Some(a.rune_item));
            assert_eq!(
                altar_def(a.altar_obj).map(|d| d.rune_item),
                Some(a.rune_item)
            );
            assert_eq!(
                portal_def(a.portal_obj).map(|d| d.rune_item),
                Some(a.rune_item)
            );
            assert_eq!(
                talisman_def(a.talisman).map(|d| d.rune_item),
                Some(a.rune_item)
            );
        }
        assert!(ruin_def(9999).is_none());
    }

    #[test]
    fn multiple_table_matches_upstream() {
        // air: 1 rune until 10, 2 at 11, 3 at 22, 10 at 99
        let air = &F2P_ALTARS[0];
        assert_eq!(craft_multiple(1, air), 1);
        assert_eq!(craft_multiple(10, air), 1);
        assert_eq!(craft_multiple(11, air), 2);
        assert_eq!(craft_multiple(22, air), 3);
        assert_eq!(craft_multiple(99, air), 10);
        // mind: 2 at 14, 8 at 98
        let mind = &F2P_ALTARS[1];
        assert_eq!(craft_multiple(14, mind), 2);
        assert_eq!(craft_multiple(98, mind), 8);
        // water: 2 at 19, 6 at 95
        let water = &F2P_ALTARS[2];
        assert_eq!(craft_multiple(19, water), 2);
        assert_eq!(craft_multiple(95, water), 6);
        // earth: 2 at 26, 4 at 78
        let earth = &F2P_ALTARS[3];
        assert_eq!(craft_multiple(26, earth), 2);
        assert_eq!(craft_multiple(78, earth), 4);
        // fire: 2 at 35, 3 at 70
        let fire = &F2P_ALTARS[4];
        assert_eq!(craft_multiple(35, fire), 2);
        assert_eq!(craft_multiple(70, fire), 3);
        // body: 2 at 46, 3 at 92
        let body = &F2P_ALTARS[5];
        assert_eq!(craft_multiple(46, body), 2);
        assert_eq!(craft_multiple(92, body), 3);
    }

    #[test]
    fn xp_and_levels_match_upstream() {
        // upstream Rune.java: AIR(1, 5.0), MIND(2, 5.5), WATER(5, 6.0),
        // EARTH(9, 6.5), FIRE(14, 7.0), BODY(20, 7.5)
        let expect = [
            ("Air", 1u8, 5.0f64),
            ("Mind", 2, 5.5),
            ("Water", 5, 6.0),
            ("Earth", 9, 6.5),
            ("Fire", 14, 7.0),
            ("Body", 20, 7.5),
        ];
        for (rune, level, xp) in expect {
            let a = F2P_ALTARS.iter().find(|a| a.rune == rune).unwrap();
            assert_eq!(a.req_level, level, "{rune} level");
            assert_eq!(a.xp, xp, "{rune} xp");
        }
    }

    #[test]
    fn seeds_are_unique_tiles() {
        let mut all = altar_objects();
        all.extend(essence_mine_objects());
        let mut tiles: Vec<(u16, u16)> = all.iter().map(|(_, x, y)| (*x, *y)).collect();
        tiles.sort();
        tiles.dedup();
        assert_eq!(tiles.len(), all.len(), "one object per tile");
        assert_eq!(all.len(), 6 * 3 + 8);
    }

    #[test]
    fn locate_direction_wording() {
        // standing on the Lumbridge spawn, the air ruins (2984,3291) pull north-east
        assert_eq!(locate_direction((3222, 3218), (2984, 3291)), "north-west");
        assert_eq!(locate_direction((2984, 3291), (2984, 3291)), "");
        // lower y = south in RS bearings
        assert_eq!(locate_direction((2984, 3300), (2984, 3291)), "south");
        assert_eq!(locate_direction((2984, 3280), (2984, 3291)), "north");
    }

    #[test]
    fn runecrafting_is_the_rc_skill_id() {
        assert_eq!(skill_id::RUNECRAFTING, 20);
    }
}
