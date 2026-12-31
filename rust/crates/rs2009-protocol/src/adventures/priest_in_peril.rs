//! Priest in Peril, original stages from pinned 2009Scape 88f3482.
use super::*;
pub const ID: u8 = 204;
pub const ROALD: Step = talk(648, "King Roald", 3222, 3473, "Investigate why Drezel at the temple east of Varrock has stopped communicating with King Roald.");
pub const ACTORS: &[(Step, u8)] = &[
    (ROALD, 0),
    (
        defeat(
            7711,
            "Temple guardian",
            3405,
            9902,
            "The level 30 guardian is beneath the mausoleum north of the temple.",
        ),
        0,
    ),
    (
        defeat(
            1046,
            "Monk of Zamorak",
            3409,
            3489,
            "The temple monks carry a golden key.",
        ),
        0,
    ),
    (
        defeat(
            1046,
            "Monk of Zamorak",
            3413,
            3485,
            "The temple monks carry a golden key.",
        ),
        0,
    ),
    (
        defeat(
            1046,
            "Monk of Zamorak",
            3414,
            3491,
            "The temple monks carry a golden key.",
        ),
        1,
    ),
    (
        talk(
            7690,
            "Drezel",
            3415,
            3489,
            "Drezel is imprisoned on the temple's top floor.",
        ),
        2,
    ),
    (
        talk(
            7707,
            "Drezel",
            3440,
            9895,
            "Help Drezel restore the Salve's blessing.",
        ),
        0,
    ),
];
// Access tiles are curated. 61605/61606 restore temple floor access in the
// native map; every quest puzzle uses its original object/item definition.
pub const OBJECTS: &[(Step, u8)] = &[
    (
        inspect(
            30707,
            "Temple door",
            3406,
            3488,
            "Knock at the temple door.",
        ),
        0,
    ),
    (
        inspect(
            30571,
            "Mausoleum entrance",
            3405,
            3506,
            "Descend beneath the mausoleum.",
        ),
        0,
    ),
    (
        inspect(
            30575,
            "Mausoleum ladder",
            3405,
            9906,
            "Return to the surface.",
        ),
        0,
    ),
    (
        inspect(61605, "Temple stairs up", 3412, 3489, "Climb one floor."),
        0,
    ),
    (
        inspect(
            61605,
            "Temple stairs up",
            3412,
            3489,
            "Climb to the prison.",
        ),
        1,
    ),
    (
        inspect(
            61606,
            "Temple stairs down",
            3411,
            3489,
            "Return downstairs.",
        ),
        1,
    ),
    (
        inspect(
            61606,
            "Temple stairs down",
            3411,
            3489,
            "Return downstairs.",
        ),
        2,
    ),
    (
        inspect(
            3463,
            "Cell door",
            3414,
            3489,
            "Use the iron key to free Drezel.",
        ),
        2,
    ),
    (
        inspect(
            30728,
            "Morytania coffin",
            3410,
            3487,
            "Pour blessed well water over the vampire's coffin.",
        ),
        2,
    ),
    (
        inspect(
            3444,
            "Monument gate",
            3405,
            9898,
            "The forced gate opens after agreeing to help Drezel.",
        ),
        0,
    ),
    (
        inspect(
            3493,
            "Tinderbox monument",
            3432,
            9901,
            "Replace the golden tinderbox with a tinderbox.",
        ),
        0,
    ),
    (
        inspect(
            3494,
            "Candle monument",
            3434,
            9901,
            "Replace the golden candle with a candle.",
        ),
        0,
    ),
    (
        inspect(
            3495,
            "Pot monument",
            3436,
            9901,
            "Replace the golden pot with an empty pot.",
        ),
        0,
    ),
    (
        inspect(
            3496,
            "Hammer monument",
            3438,
            9901,
            "Replace the golden hammer with a hammer.",
        ),
        0,
    ),
    (
        inspect(
            3497,
            "Feather monument",
            3432,
            9899,
            "Replace the golden feather with a feather.",
        ),
        0,
    ),
    (
        inspect(
            3498,
            "Needle monument",
            3434,
            9899,
            "Replace the golden needle with a needle.",
        ),
        0,
    ),
    (
        inspect(
            3499,
            "Key monument",
            3436,
            9899,
            "Replace the iron key with the monk's golden key.",
        ),
        0,
    ),
    (
        inspect(
            3485,
            "Well",
            3438,
            9896,
            "Fill an empty bucket with water from the Salve.",
        ),
        0,
    ),
    (
        inspect(
            3445,
            "Inner gate",
            3440,
            9892,
            "Find Drezel beyond the inner gate after freeing him.",
        ),
        0,
    ),
    (
        inspect(
            3443,
            "Holy barrier",
            3440,
            9887,
            "Pass to Morytania after restoring the Salve.",
        ),
        0,
    ),
    (
        inspect(
            30573,
            "Temple trapdoor",
            3425,
            3485,
            "Return beneath the temple.",
        ),
        0,
    ),
];
const STEPS: [Step; 19] = {
    let mut s = [ROALD; 19];
    s[10] = inspect(30707, "Temple door", 3406, 3488, "Knock at the temple door. The impostor asks you to kill the dog beneath the mausoleum to the north (3405,3506).");
    s[11] = ACTORS[1].0;
    s[12] = talk(648, "King Roald", 3222, 3473, "Tell King Roald you killed the guardian. Return to the temple after hearing what it really guarded.");
    s[13] = talk(7690, "Drezel", 3415, 3489, "Open the temple door and climb the stairs at 3412,3489 twice. Talk to Drezel on plane 2 and agree to help.");
    s[14] = inspect(3499, "Key monument", 3436, 9899, "Kill a temple Monk of Zamorak for a golden key. Go beneath the mausoleum, open the monument gate and exchange it for the monument's iron key. Use that iron key at Drezel's cell door on plane 2.");
    s[15] = talk(7690, "Drezel", 3415, 3489, "Fill an empty bucket at the underground well (3438,9896), ask Drezel upstairs to bless that water, then pour it on the coffin on plane 2.");
    s[16] = talk(7690, "Drezel", 3415, 3489, "Tell Drezel upstairs the vampire is trapped. He will meet you by the underground monument.");
    s[17] = talk(
        7707,
        "Drezel",
        3440,
        9895,
        "Meet Drezel beneath the temple and discuss how to cleanse the polluted Salve.",
    );
    s[18] = talk(7707, "Drezel", 3440, 9895, "Bring Drezel a total of 50 unnoted rune or pure essence in inventory batches. Rune essence is used first when carrying both kinds; speak again to hand over the other kind.");
    s
};
pub const QUEST: Adventure = quest(
    ID,
    "Priest in Peril",
    1,
    &[(PRAYER, 1406)],
    &[(2952, 1)],
    &STEPS,
);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn priest_in_peril_source_stages_and_definitions() {
        assert_eq!(super::super::find(ID).unwrap().steps.len(), 19);
        for stage in [0, 10, 11, 12, 13, 14, 15, 16, 17, 18] {
            assert!(!QUEST.steps[stage].text.is_empty());
        }
        for (s, _) in ACTORS {
            assert!(super::super::actor(s.id).is_some());
        }
        for (s, _) in OBJECTS {
            assert!(super::super::scenery(s.id).is_some());
        }
        for id in 2944..=2954 {
            assert!(super::super::item_label(id).is_some(), "{id}");
        }
        assert_eq!(QUEST.qp, 1);
        assert_eq!(QUEST.xp, [(PRAYER, 1406)]);
        assert_eq!(QUEST.items, [(2952, 1)]);
    }
}
