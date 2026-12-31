//! Surface routes for the five Asgarnian adventures. Scenery records discoveries
//! as stages so the player cannot lose a key, map or ball between objectives.
use super::*;

const DEATH_PLATEAU: u8 = 20;
const SHIELD_HALF: Items = &[(765, 1)];
const HARRALANDER: Items = &[(255, 1)];

const fn denulth(text: &'static str) -> Step {
    talk(1060, "Denulth", 2898, 3528, text)
}
const fn achietties(text: &'static str) -> Step {
    talk(796, "Achietties", 2898, 3510, text)
}
const fn tiffy(text: &'static str) -> Step {
    talk(2290, "Sir Tiffy Cashien", 2997, 3373, text)
}
const fn boy(text: &'static str) -> Step {
    talk(895, "Boy", 2929, 3456, text)
}

pub(super) const QUESTS: &[Adventure] = &[
    quest(
        DEATH_PLATEAU,
        "Death Plateau",
        1,
        &[(ATTACK, 3_000)],
        &[(3097, 1)],
        &[
            denulth("Find our patrol map in the armoury. The guard lost the combination."),
            inspect(
                61500,
                "Guard's IOU",
                2904,
                3538,
                "The guard owes three ales. He drew red, gold and blue stones on the back.",
            ),
            talk(
                1073,
                "Archer",
                2900,
                3549,
                "Gold goes last. Blue goes just before red. Which order opens the armoury?",
            )
            .puzzle(
                &["Red, blue, gold", "Gold, blue, red", "Blue, red, gold"],
                2,
            ),
            inspect(
                61501,
                "Stone mechanism",
                2898,
                3561,
                "The lock opens. A sketch warns of ice on a goat track. Find Dunstan.",
            ),
            talk(
                1082,
                "Dunstan",
                2919,
                3576,
                "I'll fit studs to the boots. Look for Tenzing's cairn west of town.",
            ),
            inspect(
                61502,
                "Tenzing's cairn",
                2823,
                3556,
                "A map marks a narrow ridge. Follow the white stones uphill.",
            ),
            inspect(
                61503,
                "White trail marker",
                2835,
                3580,
                "The ridge hides you from the trolls. You sketch a bend above the stream.",
            ),
            denulth("That turn was the missing piece! Take these steel claws."),
        ],
    ),
    quest(
        21,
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
        &[
            achietties("Recover a shield fragment from the guild chest. Who earned its crest?"),
            inspect(
                61504,
                "Guild practice chest",
                2894,
                3508,
                "A stain hides the lettering on the back of the broken shield.",
            )
            .trade(&[], SHIELD_HALF),
            inspect(
                61505,
                "Druid's drying rack",
                2919,
                3487,
                "Harralander cleans old bronze. You pick a fresh leaf from the rack.",
            )
            .trade(&[], HARRALANDER),
            inspect(
                61506,
                "Guild mortar",
                2903,
                3506,
                "You polish the shield with the leaf. A candle, a feather, then an eel!",
            )
            .trade(HARRALANDER, &[]),
            achietties("Leave the shield here. Find the thief's mark on the candlestick.")
                .trade(SHIELD_HALF, &[]),
            inspect(
                61507,
                "Training strongbox",
                2891,
                3512,
                "A candlestick opens the box. A thief's armband bears the shield's crest.",
            ),
            inspect(
                61508,
                "Firebird roost",
                2869,
                3502,
                "With ice gloves you lift a fiery feather. It bears the same crest.",
            ),
            inspect(
                61509,
                "Volcanic pool",
                2878,
                3489,
                "An oily rod snags a lava eel. The handle names the guild's founder.",
            ),
            achietties("Our founder earned all three marks. Which order was on the shield?")
                .puzzle(
                    &[
                        "Feather, eel, candle",
                        "Candle, feather, eel",
                        "Eel, candle, feather",
                    ],
                    1,
                ),
            achietties("You've followed our founder's trail. Sign the guild register, hero."),
        ],
    )
    .gates(
        55,
        &[14, 28, 52, 18],
        &[(HERBLORE, 25), (MINING, 50), (FISHING, 53), (COOKING, 53)],
    ),
    quest(
        22,
        "Recruitment Drive",
        1,
        &[(PRAYER, 1000), (HERBLORE, 1000), (AGILITY, 1000)],
        &[(5574, 1)],
        &[
            tiffy("A Black Knight slipped into our ranks. Check the roster and armour stand."),
            inspect(
                61510,
                "Watch roster",
                2989,
                3369,
                "Ash took the east gate. Birch took the west. Cedar guarded the well.",
            ),
            inspect(
                61511,
                "Armour stand",
                2982,
                3355,
                "A black glove holds a key and wet paint. Only the west gate was painted.",
            ),
            tiffy("The Black Knight brushed the fresh paint while on duty. Who was it?")
                .puzzle(&["Ash", "Birch", "Cedar"], 1),
            inspect(
                61512,
                "Sealed dispatch",
                2994,
                3379,
                "Report two hours after the third bell. The tower rings once per hour.",
            ),
            tiffy("Which bell should the patrol listen for?")
                .puzzle(&["Third", "Fourth", "Fifth", "Sixth"], 2),
            tiffy("We caught the messenger. Take your Initiate sallet, recruit!"),
        ],
    ),
    quest(
        23,
        "Troll Stronghold",
        1,
        &[],
        &[(13227, 2)],
        &[
            denulth("Trolls took Godric and Eadgar. Their champion guards the road north."),
            inspect(
                61513,
                "Abandoned pack",
                2862,
                3583,
                "A torn patrol list confirms their names. Footprints lead to the ring.",
            ),
            defeat(
                1125,
                "Dad",
                2916,
                3610,
                "Defeat the champion in the fighting ring to get past the sentries.",
            ),
            inspect(
                61514,
                "Stronghold lookout",
                2893,
                3624,
                "The general holds two prisoners on the west ledge. He carries both keys.",
            ),
            defeat(
                1115,
                "Troll general",
                2869,
                3629,
                "Defeat the general on the ledge and recover the two cell keys.",
            ),
            inspect(
                61515,
                "Godric's cell",
                2861,
                3634,
                "Godric limps away. He says Eadgar is still in the next cell.",
            ),
            inspect(
                61516,
                "Eadgar's cell",
                2857,
                3634,
                "You free Eadgar. He shows you the safe route to Trollheim.",
            ),
            talk(
                1082,
                "Dunstan",
                2919,
                3576,
                "Godric is safe and sound! Please accept these two family heirlooms as my thanks.",
            ),
        ],
    )
    .gates(0, &[DEATH_PLATEAU], &[(AGILITY, 15)]),
    quest(
        24,
        "Witch's House",
        4,
        &[(HITPOINTS, 6_325)],
        &[],
        &[
            boy("The witch locked my ball in her shed. Something inside is bouncing it!"),
            inspect(
                61517,
                "Loose flowerpot",
                2901,
                3454,
                "A key under the pot opens the front door of the haunted house.",
            ),
            inspect(
                61518,
                "Whispering diary",
                2903,
                3460,
                "Pages turn by themselves. One describes a magnetic latch and a mouse.",
            ),
            inspect(
                61519,
                "Mouse hole",
                2907,
                3462,
                "A mouse drags a magnet wrapped in cheese past the latch. The door opens.",
            ),
            inspect(
                61520,
                "Garden fountain",
                2911,
                3466,
                "You find a key in the fountain. A creature rushes out of the shed.",
            ),
            defeat(
                897,
                "Witch's experiment",
                2915,
                3467,
                "Stop the creature at the shed door.",
            ),
            defeat(
                898,
                "Witch's experiment",
                2917,
                3467,
                "Defeat its spider form beside the shed.",
            ),
            defeat(
                899,
                "Witch's experiment",
                2919,
                3467,
                "Face the bear that bursts out of the web.",
            ),
            defeat(
                900,
                "Witch's experiment",
                2921,
                3467,
                "Defeat the final wolf form by the garden wall.",
            ),
            inspect(
                61521,
                "Garden shed",
                2916,
                3469,
                "The bouncing stops. You find the boy's ball behind an overturned bucket.",
            ),
            boy("That's my ball! Those bite marks are new. I'll move the goalposts."),
        ],
    ),
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    #[test]
    fn asgarnia_journal_stages_have_reachable_targets_and_consistent_rewards() {
        let mut scenery = BTreeSet::new();
        let mut tiles = BTreeSet::new();
        let mut actors = BTreeMap::new();
        let mut points = 0;
        for (i, q) in QUESTS.iter().enumerate() {
            assert_eq!(q.id, 20 + i as u8);
            assert_eq!(q.qp, [1, 1, 1, 1, 4][i]);
            assert!(q
                .requires
                .iter()
                .all(|id| super::super::find(*id).is_some() || *id < 19));
            assert_eq!(q.steps[0].kind, Kind::Talk);
            assert_eq!(q.steps.last().unwrap().kind, Kind::Talk);
            assert!(q.steps.len() < 100);
            points += q.qp;
            for s in q.steps {
                assert!(!s.text.is_empty());
                if !s.answers.is_empty() {
                    assert_eq!(s.kind, Kind::Talk);
                    assert!((2..=4).contains(&s.answers.len()));
                    assert!(s.correct < s.answers.len());
                }
                let tile = (s.x, s.y);
                if s.kind == Kind::Inspect {
                    assert!((61500..61540).contains(&s.id));
                    assert!(scenery.insert(s.id) && tiles.insert(tile));
                } else if let Some(old) = actors.insert(s.id, (s.label, tile)) {
                    assert_eq!(old, (s.label, tile));
                } else {
                    assert!(tiles.insert(tile));
                }
            }
        }
        assert_eq!(points, 8);
        assert_eq!(QUESTS[0].xp, &[(ATTACK, 3_000)]);
        assert_eq!(QUESTS[0].items, &[(3097, 1)]);
        let dunstan = &QUESTS[0].steps[4];
        assert_eq!((dunstan.id, dunstan.x, dunstan.y), (1082, 2919, 3576));
        assert_eq!(QUESTS[1].xp.iter().map(|v| v.1).sum::<u32>(), 29_700);
        assert_eq!(
            QUESTS[2].xp,
            &[(PRAYER, 1000), (HERBLORE, 1000), (AGILITY, 1000)]
        );
        assert_eq!(QUESTS[2].items, &[(5574, 1)]);
        assert_eq!(QUESTS[3].requires, &[DEATH_PLATEAU]);
        assert_eq!(QUESTS[3].items, &[(13227, 2)]);
        assert_eq!(QUESTS[4].xp, &[(HITPOINTS, 6_325)]);
    }

    #[test]
    fn asgarnia_hero_supplies_are_available_before_their_hand_ins() {
        let q = &QUESTS[1];
        assert_eq!(q.min_qp, 55);
        assert_eq!(q.requires, &[14, 28, 52, 18]);
        let mut pack = BTreeMap::<u16, u32>::new();
        let mut hand_ins = vec![];
        for s in q.steps {
            for &(item, amount) in s.take {
                let stack = pack.get_mut(&item).expect("supply must be obtainable");
                *stack = stack.checked_sub(amount).expect("insufficient supplies");
                hand_ins.push(item);
            }
            for &(item, amount) in s.give {
                *pack.entry(item).or_default() += amount;
            }
        }
        assert_eq!(hand_ins, [255, 765]);
        assert!(pack.values().all(|&n| n == 0));
    }

    #[test]
    fn asgarnia_recruitment_clues_and_combat_forms_stay_in_order() {
        let answers: Vec<_> = QUESTS[2]
            .steps
            .iter()
            .filter(|s| !s.answers.is_empty())
            .map(|s| s.answers[s.correct])
            .collect();
        assert_eq!(answers, ["Birch", "Fifth"]);
        let fights = |q: &Adventure| {
            q.steps
                .iter()
                .filter(|s| s.kind == Kind::Defeat)
                .map(|s| s.id)
                .collect::<Vec<_>>()
        };
        assert_eq!(fights(&QUESTS[3]), [1125, 1115]);
        assert_eq!(fights(&QUESTS[4]), [897, 898, 899, 900]);
    }
}
