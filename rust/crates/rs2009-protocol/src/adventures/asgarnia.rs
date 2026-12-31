//! Asgarnian adventure catalog. Death Plateau, Heroes' Quest and Witch's House
//! have dedicated source-backed state machines.
use super::*;

const DEATH_PLATEAU: u8 = 20;

const fn denulth(text: &'static str) -> Step {
    talk(1060, "Denulth", 2898, 3528, text)
}
const fn tiffy(text: &'static str) -> Step {
    talk(2290, "Sir Tiffy Cashien", 2997, 3373, text)
}
pub(super) const QUESTS: &[Adventure] = &[
    super::death_plateau::QUEST,
    super::heroes::QUEST,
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
    super::witch_house::QUEST,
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
            if matches!(q.id, DEATH_PLATEAU | 21 | 24) {
                continue;
            }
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
        let dunstan = &super::super::death_plateau::DUNSTAN;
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
