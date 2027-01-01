//! The Golem, pinned 2009Scape 88f3482 source stages.
use super::*;
pub const ID: u8 = 207;
pub const ACTORS: &[(Step, u8)] = &[
    (
        talk(
            1907,
            "Clay golem",
            3488,
            3091,
            "Repair the golem using four pieces of soft clay.",
        ),
        0,
    ),
    (
        talk(
            646,
            "Curator Haig Halen",
            3257,
            3447,
            "The Uzer statuette is upstairs. Pickpocket the curator for its key.",
        ),
        0,
    ),
    (
        talk(
            1911,
            "Desert phoenix",
            3416,
            3155,
            "After reading Varmen's notes, take a tail feather.",
        ),
        0,
    ),
    (
        talk(
            1912,
            "Elissa",
            3376,
            3429,
            "Varmen's notes are in the Exam Centre library.",
        ),
        0,
    ),
];
// Source scripts identify scenery and transport destinations. Sites without
// source coordinates are curated native sites, documented in docs/quests/golem.md.
pub const OBJECTS: &[(Step, u8)] = &[
    (
        inspect(
            34978,
            "Uzer stairs",
            3492,
            3089,
            "Descend into the ruined temple.",
        ),
        0,
    ),
    (
        inspect(6372, "Uzer stairs", 2721, 4884, "Return to Uzer."),
        0,
    ),
    (
        inspect(
            35226,
            "Exam Centre bookcase",
            3353,
            3334,
            "Read Elissa's letter before searching for Varmen's notes.",
        ),
        0,
    ),
    (
        inspect(
            24627,
            "Museum display case",
            3260,
            3448,
            "Open with the tiny key.",
        ),
        1,
    ),
    (
        inspect(
            6309,
            "Empty alcove",
            2727,
            4907,
            "Insert the missing statuette.",
        ),
        0,
    ),
    (
        inspect(
            6303,
            "Northwest statuette",
            2718,
            4909,
            "Turn the statuette left or right.",
        ),
        0,
    ),
    (
        inspect(
            6304,
            "Southwest statuette",
            2718,
            4907,
            "Turn the statuette left or right.",
        ),
        0,
    ),
    (
        inspect(
            6305,
            "Northeast statuette",
            2726,
            4909,
            "Turn the statuette left or right.",
        ),
        0,
    ),
    (
        inspect(
            6306,
            "Southeast statuette",
            2726,
            4907,
            "Turn the inserted statuette left or right.",
        ),
        0,
    ),
    (
        inspect(
            6364,
            "Thammaron's portal",
            2722,
            4912,
            "The four statuettes must face the centre.",
        ),
        0,
    ),
    (
        inspect(
            6282,
            "Uzer portal",
            3552,
            4947,
            "Return to the ruined temple.",
        ),
        0,
    ),
    (
        inspect(
            6301,
            "Demon's throne",
            3551,
            4954,
            "A hammer, chisel and six free spaces can remove the gems once.",
        ),
        0,
    ),
    (
        inspect(
            6311,
            "Black mushrooms",
            2718,
            4897,
            "Pick a mushroom for ink.",
        ),
        0,
    ),
    (
        inspect(
            879,
            "Varrock fountain",
            3213,
            3424,
            "Fill a carried bucket, bowl or jug with water.",
        ),
        0,
    ),
    (
        inspect(
            61670,
            "Museum stairs",
            3258,
            3450,
            "Climb to the display cases.",
        ),
        0,
    ),
    (
        inspect(61671, "Museum stairs", 3258, 3450, "Return to the curator."),
        1,
    ),
    (
        inspect(
            2108,
            "Clay rock",
            3180,
            3372,
            "Mine ordinary clay with a suitable pickaxe, then soften it with water.",
        ),
        0,
    ),
];
pub const GROUND: &[(u16, u16, u16)] = &[(4615, 3479, 3092), (4619, 2713, 4913)];
const STEPS: &[Step] = &[
    talk(
        1907,
        "Clay golem",
        3488,
        3091,
        "Offer to repair the damaged golem in Uzer.",
    ),
    talk(
        1907,
        "Clay golem",
        3488,
        3091,
        "Use four pieces of soft clay to repair the golem.",
    ),
    talk(
        1907,
        "Clay golem",
        3488,
        3091,
        "Ask the repaired golem about its task.",
    ),
    OBJECTS[9].0,
    talk(
        1907,
        "Clay golem",
        3488,
        3091,
        "Tell the golem that the demon is dead.",
    ),
    talk(
        1907,
        "Clay golem",
        3488,
        3091,
        "Try again to convince the golem its task is complete.",
    ),
    talk(
        1907,
        "Clay golem",
        3488,
        3091,
        "The golem still insists its task is incomplete.",
    ),
    talk(
        1907,
        "Clay golem",
        3488,
        3091,
        "Read Varmen's notes and use the strange implement to open the golem's skull.",
    ),
    talk(
        1907,
        "Clay golem",
        3488,
        3091,
        "Insert a programme written on papyrus with a phoenix quill.",
    ),
];
pub const QUEST: Adventure = quest(
    ID,
    "The Golem",
    1,
    &[(CRAFTING, 1000), (THIEVING, 1000)],
    &[],
    STEPS,
)
.gates(0, &[], &[(CRAFTING, 20), (THIEVING, 25)]);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_catalog_stages_and_rewards() {
        assert_eq!(QUEST.steps.len(), 9);
        assert_eq!(QUEST.steps[3].id, 6364);
        assert_eq!(QUEST.qp, 1);
        assert_eq!(QUEST.xp, &[(CRAFTING, 1000), (THIEVING, 1000)]);
        assert_eq!(QUEST.skills, &[(CRAFTING, 20), (THIEVING, 25)]);
        assert!(QUEST.items.is_empty());
        assert!(OBJECTS.iter().any(|(s, z)| s.id == 24627 && *z == 1));
    }
}
