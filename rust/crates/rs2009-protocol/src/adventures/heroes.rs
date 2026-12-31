//! Heroes' Quest, text reference 88f3482. Independent tasks share source stages 1..6.
//! Native solo heist performs both gang roles; see docs/heroes-quest.md.
use super::*;
pub const ID: u8 = 21;
pub const ACHIETTIES: Step = talk(796, "Achietties", 2903, 3511, "Bring an Entrana firebird feather, a cooked lava eel and a master thieves' armband. These tasks can be done in any order.");
pub const ACTORS: &[(Step, u8)] = &[
    (ACHIETTIES, 0),
    (talk(558, "Gerrant", 3013, 3225, "Mix my blamish slime with harralander potion, oil a fishing rod, then bait lava eels in Taverley dungeon."), 0),
    (talk(644, "Straven", 3247, 9781, "Tell Alfonse in Brimhaven the password: Gherkin."), 0),
    (talk(189, "Katrine", 3185, 3386, "Tell Grubor: Four leaved clover. Trobert has papers for Hartigen's black armour disguise."), 0),
    (talk(789, "Grubor", 2811, 3167, "What is the password?"), 0),
    (talk(1884, "Trobert", 2811, 3174, "Impersonate Hartigen with these papers and a black full helm, platebody and platelegs."), 0),
    (talk(788, "Garv", 2773, 3187, "Show your papers and wear Hartigen's black armour."), 0),
    (talk(792, "Grip", 2774, 3197, "Report for duty with your papers, ask about duties, and investigate the miscellaneous key."), 0),
    (talk(793, "Alfonse the waiter", 2790, 3189, "Gherkins? Speak to Charlie in the kitchen."), 0),
    (talk(794, "Charlie the cook", 2793, 3191, "The hidden wall leads to a locked side entrance. Bring Grip's miscellaneous key."), 0),
    (defeat(795, "Ice Queen", 2866, 9956, "Mine the White Wolf Mountain rock slide with level 50 Mining and a pickaxe; defeat the Ice Queen for ice gloves."), 0),
    (defeat(6108, "Entrana firebird", 2854, 3385, "Travel to Entrana without weapons or armour; defeat the firebird and wear ice gloves to take its feather."), 0),
    (talk(800, "Lava eel fishing spot", 2884, 9765, "Bait with an oily fishing rod and Fishing 53. Cook the raw eel with Cooking 53."), 0),
];
/// Source scenery IDs; shortened underground links are an explicit native adaptation.
pub const OBJECTS: &[(Step, u8)] = &[
    (inspect(61538, "H.A.M. hideout trapdoor", 3165, 3251, "Descend to H.A.M. members; their existing pickpocket table can supply grimy harralander."),0),
    (inspect(61539, "H.A.M. hideout ladder", 3165, 9617, "Return to the forest west of Lumbridge."),0),
    (
        inspect(
            2634,
            "Rock slide",
            2838,
            3518,
            "Mine through with level 50 Mining and a pickaxe.",
        ),
        0,
    ),
    (
        inspect(
            55,
            "Ice cavern ladder",
            2840,
            3517,
            "Follow the ice cavern route to the Ice Queen.",
        ),
        0,
    ),
    (
        inspect(
            56,
            "Ice cavern exit",
            2857,
            9958,
            "Return to White Wolf Mountain.",
        ),
        0,
    ),
    (
        inspect(
            2626,
            "Gang office door",
            2811,
            3168,
            "Tell Grubor the Black Arm password.",
        ),
        0,
    ),
    (
        inspect(
            2627,
            "Mansion front door",
            2774,
            3188,
            "Garv must approve your disguise first.",
        ),
        0,
    ),
    (
        inspect(
            2628,
            "Kitchen door",
            2792,
            3191,
            "Give Alfonse the Phoenix password.",
        ),
        0,
    ),
    (
        inspect(
            2629,
            "Kitchen wall",
            2793,
            3192,
            "Push the wall after speaking to Charlie.",
        ),
        0,
    ),
    (
        inspect(
            2622,
            "Mansion side door",
            2781,
            3197,
            "Unlock with Grip's miscellaneous key from the hidden kitchen route.",
        ),
        0,
    ),
    (
        inspect(
            2636,
            "Grip's drinks cupboard",
            2777,
            3198,
            "Open the cupboard to lure Grip; then use the hidden route and a ranged weapon.",
        ),
        0,
    ),
    (
        inspect(
            2621,
            "Treasure room door",
            2774,
            3199,
            "Unlock with Grip's key ring.",
        ),
        0,
    ),
    (
        inspect(
            2633,
            "Pete's treasure chest",
            2770,
            3200,
            "Search for two candlesticks after unlocking the treasure room.",
        ),
        0,
    ),
    (
        inspect(
            2624,
            "Heroes' Guild door",
            2902,
            3510,
            "Complete Heroes' Quest to enter the guild.",
        ),
        0,
    ),
    (
        inspect(2625, "Heroes' Guild exit", 2901, 3510, "Leave the guild."),
        0,
    ),
    (
        inspect(
            554,
            "Taverley dungeon ladder",
            2884,
            3397,
            "Descend into Taverley dungeon; the eel lava is south along the eastern passage.",
        ),
        0,
    ),
    (
        inspect(
            669,
            "Taverley dungeon exit",
            2884,
            9797,
            "Return to Taverley.",
        ),
        0,
    ),
    (
        inspect(
            61508,
            "Champions' Guild stairs",
            3191,
            3355,
            "Climb to Valaine's armour shop.",
        ),
        0,
    ),
    (
        inspect(
            61509,
            "Champions' Guild stairs down",
            3191,
            3355,
            "Return downstairs.",
        ),
        1,
    ),
    // Native passage restores the real Phoenix basement which otherwise has no access object.
    (
        inspect(
            61504,
            "Phoenix hideout stairs",
            3244,
            3382,
            "Descend to Straven.",
        ),
        0,
    ),
    (
        inspect(
            61505,
            "Phoenix hideout exit",
            3244,
            9782,
            "Return to Varrock.",
        ),
        0,
    ),
    (
        inspect(
            61506,
            "Entrana boat",
            3046,
            3235,
            "The monks allow ice gloves and fishing supplies, but no weapons or armour.",
        ),
        0,
    ),
    (
        inspect(
            61507,
            "Port Sarim boat",
            2834,
            3335,
            "Return to Port Sarim.",
        ),
        0,
    ),
];
const STEPS: [Step; 7] = {
    let mut s = [ACHIETTIES; 7];
    s[2] = talk(1884,"Trobert",2811,3174,"Both gang contacts are available in this solo adaptation. Learn Gherkin from Straven and Four leaved clover from Katrine; secure Hartigen's papers from Trobert.");
    s[3] = talk(
        788,
        "Garv",
        2773,
        3187,
        "Wear a black full helm, platebody and platelegs, carrying Hartigen's papers.",
    );
    s[4] = talk(792,"Grip",2774,3197,"Report with the papers for a miscellaneous key. Speak to Charlie via Alfonse. Lure Grip with his cupboard, unlock the hidden side door, and defeat him with ranged combat. Unlock the treasure room and take two candlesticks.");
    s[5] = talk(
        644,
        "Straven",
        3247,
        9781,
        "Exchange a stolen candlestick with Straven or Katrine for the master thieves' armband.",
    );
    s[6] = ACHIETTIES.trade(&[(1583, 1), (2149, 1), (1579, 1)], &[]);
    s
};
pub const QUEST: Adventure = quest(
    ID,
    "Heroes' Quest",
    1,
    &[
        (ATTACK, 3075),
        (DEFENCE, 3075),
        (STRENGTH, 3075),
        (HITPOINTS, 3075),
        (RANGED, 2075),
        (FISHING, 2725),
        (COOKING, 2825),
        (WOODCUTTING, 1575),
        (FIREMAKING, 1575),
        (SMITHING, 2725),
        (MINING, 2575),
        (HERBLORE, 1325),
    ],
    &[],
    &STEPS,
)
.gates(
    55,
    &[14, 28, 52, 18],
    &[(HERBLORE, 25), (MINING, 50), (FISHING, 53), (COOKING, 53)],
);
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn heroes_original_requirements_items_and_exact_rewards() {
        assert!(
            ITEMS.windows(2).all(|r| r[0].0 < r[1].0),
            "item label binary search requires a sorted unique catalog"
        );
        for id in [
            1577, 1579, 1580, 1581, 1582, 1583, 1584, 1585, 1586, 1588, 2148, 2149,
        ] {
            assert!(item_label(id).is_some(), "missing quest label {id}");
        }
        assert_eq!(QUEST.min_qp, 55);
        assert_eq!(QUEST.requires, &[14, 28, 52, 18]);
        assert_eq!(QUEST.xp.iter().map(|x| x.1).sum::<u32>(), 29_700);
        assert_eq!(QUEST.steps[6].take, &[(1583, 1), (2149, 1), (1579, 1)]);
        assert_eq!(QUEST.qp, 1);
        assert!(QUEST.items.is_empty());
        assert!(ACTORS.iter().any(|(s, _)| s.id == 6108));
    }
}
