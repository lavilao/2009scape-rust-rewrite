//! Witch's House: pinned 2009Scape 88f3482, source quest stages 0,10,100.
use super::*;
pub const ID: u8 = 24;
pub const BOY: Step = talk(895, "Boy", 2929, 3456, "A boy north of Taverley has lost his ball in the witch's garden. Offer to retrieve it. You must fight four experiment forms, up to level 53.");
pub const ACTORS: &[(Step, u8)] = &[
    (BOY, 0),
    (
        talk(
            896,
            "Nora T. Hagg",
            2904,
            3463,
            "Stay behind the hedges while the witch patrols her garden.",
        ),
        0,
    ),
    (
        talk(
            901,
            "Mouse",
            2903,
            3466,
            "Lure the mouse with cheese, then quickly attach a magnet to its harness.",
        ),
        0,
    ),
];
// Access tiles not stated in the scripts are curated; see source coverage doc.
pub const OBJECTS: &[(Step, u8)] = &[
    (
        inspect(
            2867,
            "Flower pot",
            2900,
            3474,
            "Look under the flower pot for the house key.",
        ),
        0,
    ),
    (
        inspect(
            2861,
            "House door",
            2900,
            3473,
            "The house key opens this door.",
        ),
        0,
    ),
    (
        inspect(24672, "Stairs", 2906, 3468, "Walk up to the security room."),
        0,
    ),
    (
        inspect(24673, "Stairs", 2906, 3472, "Return to the house."),
        1,
    ),
    (
        inspect(
            24692,
            "Boxes",
            2907,
            3472,
            "Search the boxes for needle, leather gloves, boots, cabbage and thread.",
        ),
        1,
    ),
    (
        inspect(
            2865,
            "Electric gate",
            2904,
            3472,
            "Wear leather gloves to avoid an electric shock.",
        ),
        1,
    ),
    (
        inspect(
            2869,
            "Cupboard",
            2901,
            3472,
            "Search the cupboard for a magnet.",
        ),
        1,
    ),
    (
        inspect(
            15518,
            "Mouse hole",
            2903,
            3467,
            "Use cheese to lure a mouse; quickly attach a magnet.",
        ),
        0,
    ),
    (
        inspect(
            2862,
            "Garden door",
            2903,
            3466,
            "The mouse's magnetic harness releases this door once.",
        ),
        0,
    ),
    (
        inspect(
            2864,
            "Fountain",
            2915,
            3460,
            "Read the diary before checking for its hidden compartment.",
        ),
        0,
    ),
    (
        inspect(
            2863,
            "Shed door",
            2934,
            3463,
            "The fountain's key opens the shed.",
        ),
        0,
    ),
];
pub const FIGHTS: &[Step] = &[
    defeat(
        897,
        "Witch's experiment",
        2936,
        3463,
        "Defeat the experiment.",
    ),
    defeat(
        898,
        "Witch's experiment",
        2936,
        3463,
        "Defeat its spider form.",
    ),
    defeat(
        899,
        "Witch's experiment",
        2936,
        3463,
        "Defeat its bear form.",
    ),
    defeat(
        900,
        "Witch's experiment",
        2936,
        3463,
        "Defeat its wolf form.",
    ),
];
const STEPS: [Step; 12] = {
    let mut s = [BOY; 12];
    s[1] = FIGHTS[0];
    s[2] = FIGHTS[1];
    s[3] = FIGHTS[2];
    s[4] = FIGHTS[3];
    s[10]=inspect(2867,"Witch's house",2900,3474,"Find the house key under the flower pot. Read the diary at 2903,3471. Wear leather gloves past the upstairs electric gate for a magnet. Lure the mouse with cheese, attach the magnet, and enter the garden. Avoid Nora; search the fountain for the shed key. Try taking the ball in the shed and defeat all four forms before returning it.");
    s[11] = BOY;
    s
};
pub const QUEST: Adventure = quest(ID, "Witch's House", 4, &[(HITPOINTS, 6325)], &[], &STEPS);
pub const GROUND: &[(u16, u16, u16)] = &[(2408, 2903, 3471), (2407, 2935, 3460)];
