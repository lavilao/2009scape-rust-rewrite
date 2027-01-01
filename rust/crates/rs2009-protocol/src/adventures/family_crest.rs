//! Family Crest, source stages from 2009Scape 88f3482.
use super::*;
pub const ID: u8 = 32;
pub const FISH: &[(u16, u32)] = &[(315, 1), (329, 1), (361, 1), (365, 1), (373, 1)];
pub const ACTORS: &[(Step, u8)] = &[
    (
        talk(
            8171,
            "Dimintheis",
            3281,
            3403,
            "Restore the three parts of the Fitzharmon crest.",
        ),
        0,
    ),
    (
        talk(
            666,
            "Caleb",
            2819,
            3451,
            "Caleb needs cooked shrimp, salmon, tuna, bass and swordfish.",
        ),
        0,
    ),
    (
        talk(
            540,
            "Gem Trader",
            3288,
            3212,
            "Ask the trader about Avan Fitzharmon.",
        ),
        0,
    ),
    (
        talk(
            663,
            "Avan",
            3290,
            3290,
            "Make a perfect ruby ring and necklace for Avan.",
        ),
        0,
    ),
    (
        talk(
            665,
            "Boot",
            2986,
            9811,
            "Ask Boot about perfect gold in Witchaven dungeon.",
        ),
        0,
    ),
    (
        talk(
            668,
            "Johnathon",
            3284,
            3503,
            "Cure Johnathon with one dose of regular antipoison.",
        ),
        1,
    ),
];
pub const DEMON: Step = defeat(
    667,
    "Chronozon",
    3086,
    9936,
    "Land positive damage with Wind, Water, Earth and Fire Blast before defeating Chronozon.",
);
// Native access geometry is curated. Original puzzle/ore definition IDs remain.
// Door graph: outside0--north1--outside0--south2--ore3.
pub const OBJECTS: &[(Step, u8)] = &[
    (
        inspect(
            2098,
            "Gold rock",
            3292,
            3294,
            "Mine ordinary gold in the Al Kharid pit at level 40 Mining.",
        ),
        0,
    ),
    (
        inspect(
            2421,
            "North lever A",
            2740,
            9712,
            "Pull the north lever outside the room.",
        ),
        0,
    ),
    (
        inspect(
            2425,
            "North lever B",
            2746,
            9715,
            "Pull the lever inside the north room.",
        ),
        0,
    ),
    (
        inspect(
            2423,
            "South lever",
            2744,
            9704,
            "Pull the lever inside the south room.",
        ),
        0,
    ),
    (
        inspect(
            2431,
            "North door",
            2744,
            9713,
            "The north door needs north A down and south or north B up.",
        ),
        0,
    ),
    (
        inspect(
            2429,
            "Southeast door",
            2745,
            9707,
            "The southeast door needs north A and south up.",
        ),
        0,
    ),
    (
        inspect(
            2427,
            "Southwest door",
            2742,
            9707,
            "The southwest door needs north A up and south down.",
        ),
        0,
    ),
    (
        inspect(
            2430,
            "Hellhound door",
            2740,
            9697,
            "The gold chamber needs both north levers up and south down.",
        ),
        0,
    ),
    (
        inspect(
            2098,
            "Gold rock",
            2738,
            9692,
            "Mine perfect gold with a pickaxe and level 40 Mining.",
        ),
        0,
    ),
    (
        inspect(
            2099,
            "Gold rock",
            2739,
            9689,
            "Mine a second piece of perfect gold.",
        ),
        0,
    ),
    // These stair/entrance definitions are native transport adapters, not puzzle objectives.
    (
        inspect(
            61480,
            "Witchaven dungeon entrance",
            2729,
            3287,
            "Enter the ruins beneath Witchaven.",
        ),
        0,
    ),
    (
        inspect(61481, "Witchaven exit", 2733, 9725, "Return to Witchaven."),
        0,
    ),
    (
        inspect(
            61482,
            "Dwarven mine stairs",
            3019,
            3450,
            "Descend to the dwarven mine to meet Boot.",
        ),
        0,
    ),
    (
        inspect(
            61483,
            "Dwarven mine stairs",
            3019,
            9850,
            "Return to the surface.",
        ),
        0,
    ),
    (
        inspect(
            61484,
            "Inn stairs up",
            3283,
            3501,
            "Climb to Johnathon's room.",
        ),
        0,
    ),
    (
        inspect(
            61485,
            "Inn stairs down",
            3283,
            3501,
            "Return to the inn's ground floor.",
        ),
        1,
    ),
    (
        inspect(
            61486,
            "Edgeville dungeon entrance",
            3096,
            3468,
            "Descend into Edgeville dungeon.",
        ),
        0,
    ),
    (
        inspect(
            61487,
            "Edgeville ladder",
            3096,
            9868,
            "Return to Edgeville.",
        ),
        0,
    ),
];
const STEPS: [Step; 21] = {
    let mut s = [ACTORS[0].0; 21];
    s[10] = ACTORS[1].0;
    s[11] = ACTORS[1].0;
    s[12] = ACTORS[2].0;
    s[13] = ACTORS[3].0;
    s[14] = ACTORS[4].0;
    s[15] = ACTORS[3].0;
    s[16] = ACTORS[5].0;
    s[17] = ACTORS[5].0;
    s[18] = ACTORS[5].0;
    s[19] = DEMON;
    s[20]=talk(8171,"Dimintheis",3281,3403,"Pick up Chronozon's crest part. Use any two parts with all three in your pack, then return the assembled crest to Dimintheis.");
    s
};
pub const QUEST: Adventure = quest(ID, "Family Crest", 1, &[], &[(778, 1)], &STEPS).gates(
    0,
    &[],
    &[(CRAFTING, 40), (SMITHING, 40), (MINING, 40), (MAGIC, 59)],
);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn family_crest_catalog_keeps_source_stages_supplies_planes_and_rewards() {
        let quest = super::super::find(ID).unwrap();
        assert_eq!(quest.name, "Family Crest");
        assert_eq!(quest.qp, 1);
        assert!(quest.xp.is_empty());
        assert!(quest.requires.is_empty());
        assert_eq!(quest.items, &[(778, 1)]);
        for (stage, id) in [
            (0, 8171),
            (10, 666),
            (11, 666),
            (12, 540),
            (13, 663),
            (14, 665),
            (15, 663),
            (16, 668),
            (17, 668),
            (18, 668),
            (19, 667),
            (20, 8171),
        ] {
            assert_eq!(quest.steps[stage].id, id);
        }
        assert_eq!(FISH, &[(315, 1), (329, 1), (361, 1), (365, 1), (373, 1)]);
        assert_eq!(ACTORS.iter().find(|(s, _)| s.id == 668).unwrap().1, 1);
        assert_eq!(super::super::actor(667).unwrap().kind, Kind::Defeat);
        for (s, _) in ACTORS {
            assert!(super::super::actor(s.id).is_some());
        }
        for (s, _) in OBJECTS {
            assert!(super::super::scenery(s.id).is_some());
        }
        assert_eq!(
            quest.skills,
            &[(CRAFTING, 40), (SMITHING, 40), (MINING, 40), (MAGIC, 59)]
        );
    }
}
