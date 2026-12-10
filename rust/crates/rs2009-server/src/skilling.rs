//! Trainable skilling objects: trees, rocks and fishing spots around
//! Lumbridge, with the classic action loop (roll every few ticks, succeed by
//! level, deplete, regrow).
//!
//! Object ids follow the classic table reused by the singleplayer edition
//! (1276 "One of the most common trees in RuneScape." is confirmed verbatim
//! in the upstream `object_configs.json` examine list).

use rs2009_db::saves::Position;
use rs2009_protocol::packets::skill_id;

/// Tool item ids (starter pack).
pub const TOOL_AXE: u16 = 1351;
pub const TOOL_PICKAXE: u16 = 1265;
pub const TOOL_NET: u16 = 303;

/// A skilling object definition.
#[derive(Debug, Clone, Copy)]
pub struct SkillObjectDef {
    pub obj_id: u16,
    pub name: &'static str,
    /// skill index (packets::skill_id) trained by this object.
    pub skill: usize,
    pub req_level: u8,
    pub xp: f64,
    /// item granted on success.
    pub product: u16,
    pub product_name: &'static str,
    /// tool required in inventory or equipment.
    pub tool: u16,
    pub tool_name: &'static str,
    /// "You swing your axe..." flavor for the first roll.
    pub verb: &'static str,
    /// ticks the object stays depleted after a success.
    pub respawn_ticks: u64,
    /// ticks between success rolls once adjacent.
    pub roll_ticks: u8,
}

pub const OBJECT_TREE: u16 = 1276;
pub const OBJECT_OAK: u16 = 1278;
pub const OBJECT_FISHING_SPOT: u16 = 316;
pub const OBJECT_COPPER_ROCK: u16 = 2090;
pub const OBJECT_TIN_ROCK: u16 = 2094;
pub const OBJECT_IRON_ROCK: u16 = 2093;
pub const OBJECT_CLAY_ROCK: u16 = 2106;
/// The blurite rock by Thurgo's hut (a real 530 "Rocks" loc; the
/// Imcando dwarf's seam — 10 Mining, The Knight's Sword).
pub const OBJECT_BLURITE_ROCK: u16 = 2110;

const DEFS: &[SkillObjectDef] = &[
    SkillObjectDef {
        obj_id: OBJECT_TREE,
        name: "Tree",
        skill: skill_id::WOODCUTTING,
        req_level: 1,
        xp: 25.0,
        product: 1511,
        product_name: "Logs",
        tool: TOOL_AXE,
        tool_name: "an axe",
        verb: "You swing your axe at the tree.",
        respawn_ticks: 8,
        roll_ticks: 4,
    },
    SkillObjectDef {
        obj_id: OBJECT_OAK,
        name: "Oak",
        skill: skill_id::WOODCUTTING,
        req_level: 15,
        xp: 37.5,
        product: 1521,
        product_name: "Oak logs",
        tool: TOOL_AXE,
        tool_name: "an axe",
        verb: "You swing your axe at the tree.",
        respawn_ticks: 12,
        roll_ticks: 5,
    },
    SkillObjectDef {
        obj_id: OBJECT_FISHING_SPOT,
        name: "Fishing spot",
        skill: skill_id::FISHING,
        req_level: 1,
        xp: 10.0,
        product: 317,
        product_name: "Raw shrimps",
        tool: TOOL_NET,
        tool_name: "a small fishing net",
        verb: "You cast out your net...",
        respawn_ticks: 0,
        roll_ticks: 5,
    },
    SkillObjectDef {
        obj_id: OBJECT_COPPER_ROCK,
        name: "Copper rock",
        skill: skill_id::MINING,
        req_level: 1,
        xp: 17.5,
        product: 436,
        product_name: "Copper ore",
        tool: TOOL_PICKAXE,
        tool_name: "a pickaxe",
        verb: "You swing your pickaxe at the rock.",
        respawn_ticks: 4,
        roll_ticks: 4,
    },
    SkillObjectDef {
        obj_id: OBJECT_TIN_ROCK,
        name: "Tin rock",
        skill: skill_id::MINING,
        req_level: 1,
        xp: 17.5,
        product: 438,
        product_name: "Tin ore",
        tool: TOOL_PICKAXE,
        tool_name: "a pickaxe",
        verb: "You swing your pickaxe at the rock.",
        respawn_ticks: 4,
        roll_ticks: 4,
    },
    SkillObjectDef {
        obj_id: OBJECT_IRON_ROCK,
        name: "Iron rock",
        skill: skill_id::MINING,
        req_level: 15,
        xp: 35.0,
        product: 440,
        product_name: "Iron ore",
        tool: TOOL_PICKAXE,
        tool_name: "a pickaxe",
        verb: "You swing your pickaxe at the rock.",
        respawn_ticks: 9,
        roll_ticks: 5,
    },
    SkillObjectDef {
        obj_id: OBJECT_CLAY_ROCK,
        name: "Clay rock",
        skill: skill_id::MINING,
        req_level: 1,
        xp: 5.0,
        product: 434,
        product_name: "Clay",
        tool: TOOL_PICKAXE,
        tool_name: "a pickaxe",
        verb: "You swing your pickaxe at the rock.",
        respawn_ticks: 2,
        roll_ticks: 3,
    },
    SkillObjectDef {
        // blurite needs 10 Mining — The Knight's Sword's real gate
        obj_id: OBJECT_BLURITE_ROCK,
        name: "Blurite rock",
        skill: skill_id::MINING,
        req_level: 10,
        xp: 17.5,
        product: 668,
        product_name: "Blurite ore",
        tool: TOOL_PICKAXE,
        tool_name: "a pickaxe",
        verb: "You swing your pickaxe at the rock.",
        respawn_ticks: 6,
        roll_ticks: 5,
    },
];

/// The definition behind an object id, when it is a skilling object.
pub fn skill_object_def(obj_id: u16) -> Option<&'static SkillObjectDef> {
    let obj_id = match obj_id {
        3033..=3036 => OBJECT_TREE,
        3042 => OBJECT_COPPER_ROCK,
        3043 => OBJECT_TIN_ROCK,
        id => id,
    };
    DEFS.iter().find(|d| d.obj_id == obj_id)
}

/// Seeded skilling objects around Lumbridge. Positions approximate the real
/// map (trees west of the castle, fishing by the river, rocks near the
/// sheep pen south-east).
pub fn lumbridge_skill_objects() -> Vec<(u16, Position)> {
    let mut out = Vec::new();
    // regular trees west/north of the castle courtyard
    for (x, y) in [
        (3212, 3229),
        (3210, 3226),
        (3215, 3233),
        (3214, 3221),
        (3223, 3217), // right by the spawn — the tutorial tree
    ] {
        out.push((OBJECT_TREE, Position { x, y, plane: 0 }));
    }
    // an oak by the churchyard path
    out.push((
        OBJECT_OAK,
        Position {
            x: 3222,
            y: 3228,
            plane: 0,
        },
    ));
    // fishing spots along the river east of the castle
    for (x, y) in [(3242, 3242), (3244, 3236)] {
        out.push((OBJECT_FISHING_SPOT, Position { x, y, plane: 0 }));
    }
    // copper + tin near the sheep pen
    out.push((
        OBJECT_COPPER_ROCK,
        Position {
            x: 3228,
            y: 3202,
            plane: 0,
        },
    ));
    out.push((
        OBJECT_TIN_ROCK,
        Position {
            x: 3231,
            y: 3204,
            plane: 0,
        },
    ));
    out
}

/// Success chance for one roll: `min(1, (level + 20 - req) / (level + 30))`.
/// Level 1 chopping a Tree (req 1): 20/31 ≈ 65%. Adept levels approach 1.
pub fn success_chance(level: u8, req_level: u8) -> f64 {
    let base = level as i32 + 20 - req_level as i32;
    if base <= 0 {
        return 0.05; // never fully impossible once the level gate passed
    }
    (base as f64 / (level as f64 + 30.0)).min(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defs_cover_all_seeded_kinds() {
        assert!(skill_object_def(OBJECT_TREE).is_some());
        assert!(skill_object_def(OBJECT_OAK).is_some());
        assert!(skill_object_def(OBJECT_FISHING_SPOT).is_some());
        assert!(skill_object_def(OBJECT_COPPER_ROCK).is_some());
        assert!(skill_object_def(OBJECT_TIN_ROCK).is_some());
        assert!(skill_object_def(OBJECT_IRON_ROCK).is_some());
        assert!(skill_object_def(OBJECT_CLAY_ROCK).is_some());
        assert!(skill_object_def(9999).is_none());
        let tree = skill_object_def(OBJECT_TREE).unwrap();
        assert_eq!(tree.skill, skill_id::WOODCUTTING);
        assert_eq!(tree.product, 1511);
        assert_eq!(tree.tool, TOOL_AXE);
        // The Knight's Sword gate: blurite needs 10 Mining (#58)
        let blurite = skill_object_def(OBJECT_BLURITE_ROCK).expect("blurite rock");
        assert_eq!(blurite.req_level, 10);
        assert_eq!(blurite.product, 668);
        assert_eq!(blurite.skill, skill_id::MINING);
    }

    #[test]
    fn seeds_are_plausible_and_unique() {
        let seeds = lumbridge_skill_objects();
        assert!(seeds.len() >= 9);
        let mut tiles: Vec<(u16, u16)> = seeds.iter().map(|(_, p)| (p.x, p.y)).collect();
        tiles.sort();
        tiles.dedup();
        assert_eq!(tiles.len(), seeds.len(), "one object per tile");
        // the tutorial tree sits next to the spawn (3222, 3218)
        assert!(seeds
            .iter()
            .any(|(id, p)| *id == OBJECT_TREE && p.x == 3223 && p.y == 3217));
    }

    #[test]
    fn chance_scales_with_level() {
        let low = success_chance(1, 1);
        let mid = success_chance(40, 1);
        let hard = success_chance(1, 14);
        assert!(low > 0.5 && low < 1.0);
        assert!(mid > low);
        assert!(hard < low, "over-leveled requirements are harder");
        assert!(success_chance(99, 1) <= 1.0);
    }
}
