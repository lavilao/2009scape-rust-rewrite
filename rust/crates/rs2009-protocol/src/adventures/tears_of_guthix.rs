//! Source Tears of Guthix (88f3482): quest 0/1/100, activity separately.
use super::*;
pub const ID: u8 = 31;
/// Stable native save key for the not-yet-ported Wolf Whistle quest.
pub const WOLF_WHISTLE_ID: u8 = 213;
pub const JUNA: Step = inspect(31302,"Juna",3252,9516,"Tell Juna a story, then bring her a bowl carved from the magical stone south of the chasm. Juna is on plane 2.");
pub const CREATURE: Step = talk(
    2021,
    "Light creature",
    3228,
    9527,
    "Offer the beam of a lit sapphire lantern to cross the chasm.",
);
pub const ACTORS: &[(Step, u8)] = &[
    (CREATURE, 2),
    (
        talk(
            2021,
            "Light creature",
            3229,
            9504,
            "Offer the beam of a lit sapphire lantern to return across the chasm.",
        ),
        2,
    ),
];
/// Explicit curated native access tiles; these do not assert cache placement.
pub const OBJECTS: &[(Step, u8)] = &[
    (
        inspect(
            5947,
            "Swamp cave entrance",
            3169,
            3173,
            "Tie a rope here once, then descend.",
        ),
        0,
    ),
    (
        inspect(
            5946,
            "Climbing rope",
            3168,
            9572,
            "Climb back to Lumbridge swamp.",
        ),
        0,
    ),
    (
        inspect(
            5949,
            "Stepping stone",
            3221,
            9554,
            "Jump across the underground stream.",
        ),
        0,
    ),
    (
        inspect(
            32944,
            "Tears cavern entrance",
            3226,
            9542,
            "Enter the cavern beneath the swamp.",
        ),
        0,
    ),
    (
        inspect(
            6658,
            "Tears cavern exit",
            3219,
            9532,
            "Return to the swamp caves.",
        ),
        2,
    ),
    (
        inspect(
            6673,
            "Climbable rocks",
            3240,
            9527,
            "Climb across the rocks towards Juna.",
        ),
        2,
    ),
    (
        inspect(
            6672,
            "Uneven rocks",
            3239,
            9525,
            "These rocks can only be crossed towards the east.",
        ),
        2,
    ),
    (JUNA, 2),
    (
        inspect(
            6669,
            "Magic stone",
            3226,
            9500,
            "Mine magical stone with a usable pickaxe and level 20 Mining.",
        ),
        2,
    ),
    (
        inspect(
            6670,
            "Magic stone",
            3228,
            9500,
            "Mine magical stone with a usable pickaxe and level 20 Mining.",
        ),
        2,
    ),
    (
        inspect(
            6671,
            "Magic stone",
            3230,
            9500,
            "Mine magical stone with a usable pickaxe and level 20 Mining.",
        ),
        2,
    ),
    (
        inspect(
            5909,
            "Lamp oil still",
            2930,
            3219,
            "Refine swamp tar, then fill an empty lantern with the oil.",
        ),
        0,
    ),
];
pub const WALLS: &[(u16, u16)] = &[
    (3258, 9520),
    (3261, 9516),
    (3261, 9518),
    (3257, 9514),
    (3259, 9514),
    (3257, 9520),
    (3259, 9520),
    (3261, 9517),
    (3258, 9514),
];
pub const QUEST: Adventure = quest(ID,"Tears of Guthix",1,&[(CRAFTING,1000)],&[],&[
    JUNA,
    inspect(6669,"Magic stone and Juna",3226,9500,"Use a lit sapphire lantern on a light creature to reach the south cave. Mine magic stone, carve it with a chisel, return across the chasm, and give Juna the stone bowl. The gathering cave and Juna are on plane 2."),
]).gates(43,&[],&[(FIREMAKING,49),(CRAFTING,20),(MINING,20)]);
/// Source order also defines the result when XP values tie.
pub const REWARD_ORDER: &[usize] = &[
    COOKING,
    CRAFTING,
    FIREMAKING,
    FISHING,
    MAGIC,
    MINING,
    PRAYER,
    RANGED,
    RUNECRAFTING,
    SMITHING,
    WOODCUTTING,
    AGILITY,
    HERBLORE,
    FLETCHING,
    THIEVING,
    SLAYER,
    ATTACK,
    DEFENCE,
    STRENGTH,
    HITPOINTS,
    FARMING,
    CONSTRUCTION,
    HUNTER,
    SUMMONING,
];
pub const REENTRY_SECONDS: u64 = 6 * 86400;
pub const WALL_PERIOD: u64 = 12;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_tears_contract() {
        assert_eq!(QUEST.steps.len(), 2);
        assert!(QUEST.items.is_empty(), "Juna keeps the supplied bowl");
        assert_eq!(QUEST.min_qp, 43);
        assert_eq!(WALLS.len(), 9);
        assert_eq!(REWARD_ORDER.len(), 24);
        assert_eq!(REWARD_ORDER[0], COOKING);
    }
}
/// Lumbridge entries from pinned ground_spawns.json, item1939, amount1,
/// plane0, respawn150ticks. Mort Myre entries are outside this route.
pub const TAR: &[(u16, u16)] = &[
    (3193, 3181),
    (3194, 3168),
    (3191, 3162),
    (3189, 3163),
    (3185, 3161),
    (3182, 3165),
    (3172, 3166),
    (3170, 3167),
    (3164, 3169),
    (3171, 3177),
    (3173, 3178),
    (3164, 3180),
    (3165, 3187),
    (3171, 3191),
    (3178, 3190),
    (3181, 3193),
    (3182, 3181),
];
