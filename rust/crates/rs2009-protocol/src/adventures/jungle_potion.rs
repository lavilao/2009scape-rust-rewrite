//! Jungle Potion at source 88f3482. Native save key 38 is deliberately stable.
use super::*;
pub const ID: u8 = 38;
pub const TRUFITUS: Step = talk(
    740,
    "Trufitus",
    2808,
    3086,
    "Help Trufitus commune with the gods by collecting five fresh jungle herbs, one at a time.",
);
#[derive(Clone, Copy)]
pub struct Herb {
    pub object: Step,
    pub grimy: u16,
    pub clean: u16,
    pub requested: u8,
    pub clue: &'static str,
    pub chance: bool,
}
/// Object IDs and herb pairs come from JunglePotionListeners.kt. Coordinates
/// of plants are curated native access tiles, not verified cache placements.
pub const HERBS: &[Herb] = &[
    Herb { object: inspect(2575,"Marshy jungle vine",2762,3074,"Search the vine for snake weed."), grimy:1525, clean:1526, requested:1,
        clue:"Snake Weed grows near vines to the south west, where the ground turns soft and the water kisses your feet.", chance:true },
    Herb { object: inspect(2577,"Palm tree",2925,3113,"Search the palm for ardrigal."), grimy:1527, clean:1528, requested:3,
        clue:"Ardrigal is related to the palm. Search the small peninsula to the east, just after the cliffs meet the sands.", chance:false },
    Herb { object: inspect(2579,"Scorched earth",2784,3046,"Search the scorched earth for sito foil."), grimy:1529, clean:1530, requested:5,
        clue:"Sito Foil grows best where the ground has been blackened by the living flame.", chance:false },
    Herb { object: inspect(2581,"Rock",2854,3035,"Search the rocks for volencia moss."), grimy:1531, clean:1532, requested:7,
        clue:"Volencia Moss clings to rocks with high metal content, in a frequently disturbed environment south east of the village.", chance:false },
    Herb { object: inspect(32106,"Fungus-covered cavern wall",2832,9522,"Search the cavern wall for rogue's purse."), grimy:1533, clean:1534, requested:9,
        clue:"Rogue's Purse inhabits underground caverns to the north. A secret entrance is set into the northern cliffs. Take care, Bwana.", chance:true },
];
pub const ACTORS: &[(Step, u8)] = &[(TRUFITUS, 0)];
pub const OBJECTS: &[(Step, u8)] = &[
    (HERBS[0].object, 0),
    (HERBS[1].object, 0),
    (HERBS[2].object, 0),
    (HERBS[3].object, 0),
    (HERBS[4].object, 0),
    (
        inspect(
            2584,
            "Rocks",
            2823,
            3120,
            "Search for an entrance into the pothole caverns.",
        ),
        0,
    ),
    (
        inspect(
            2585,
            "Hand holds",
            2830,
            9523,
            "Climb back out of the cavern.",
        ),
        0,
    ),
];
pub const REGROW_TICKS: u64 = 80;
/// Upstream reads Animation.duration from cache. Native has no server sequence
/// duration table: retain the upstream missing-definition fallback of one tick.
pub const SEARCH_TICKS: u64 = 1;
const fn steps() -> [Step; 12] {
    let mut out = [TRUFITUS; 12];
    let mut i = 0;
    while i < 5 {
        out[1 + i * 2] = HERBS[i].object;
        out[2 + i * 2] = talk(
            740,
            "Trufitus",
            2808,
            3086,
            "Clean your freshly picked herb, then bring it back to Trufitus.",
        );
        i += 1;
    }
    out[11] = talk(
        740,
        "Trufitus",
        2808,
        3086,
        "Trufitus can now prepare the potion. Speak to him for Herblore training.",
    );
    out
}
pub const QUEST: Adventure = quest(ID, "Jungle Potion", 1, &[(HERBLORE, 775)], &[], &steps());
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn jungle_potion_source_catalog() {
        assert_eq!(QUEST.id, 38);
        assert!(QUEST.requires.is_empty()); // Druidic Ritual gates cleaning, not admission.
        assert_eq!(QUEST.qp, 1);
        assert_eq!(QUEST.xp, &[(HERBLORE, 775)]);
        assert_eq!(QUEST.steps.len(), 12);
        assert_eq!(TRUFITUS.id, 740);
        assert_eq!(
            HERBS.iter().map(|h| h.object.id).collect::<Vec<_>>(),
            [2575, 2577, 2579, 2581, 32106]
        );
        for (i, h) in HERBS.iter().enumerate() {
            assert_eq!(h.requested, 1 + 2 * i as u8);
            assert_eq!(
                (h.grimy, h.clean),
                (1525 + 2 * i as u16, 1526 + 2 * i as u16)
            );
            assert!(super::super::scenery(h.object.id).is_some());
            assert!(super::super::item_label(h.grimy).is_some());
        }
        assert_eq!(REGROW_TICKS, 80);
    }
}
