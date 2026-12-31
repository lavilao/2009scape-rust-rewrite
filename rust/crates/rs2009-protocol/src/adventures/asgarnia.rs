//! Asgarnian adventures use dedicated source-backed state machines.
use super::*;

#[cfg(test)]
const DEATH_PLATEAU: u8 = 20;

pub(super) const QUESTS: &[Adventure] = &[
    super::death_plateau::QUEST,
    super::heroes::QUEST,
    super::recruitment_drive::QUEST,
    super::troll_stronghold::QUEST,
    super::witch_house::QUEST,
    super::recruitment_drive::DRUIDIC,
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
            assert_eq!(q.id, [20, 21, 22, 23, 24, 19][i]);
            assert_eq!(q.qp, [1, 1, 1, 1, 4, 4][i]);
            assert!(q
                .requires
                .iter()
                .all(|id| super::super::find(*id).is_some() || *id < 19));
            assert_eq!(q.steps[0].kind, Kind::Talk);
            assert_eq!(q.steps.last().unwrap().kind, Kind::Talk);
            assert!(q.steps.len() <= 100);
            points += q.qp;
            if matches!(q.id, DEATH_PLATEAU | 21 | 23 | 24) {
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
        assert_eq!(points, 12);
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
        assert_eq!(QUESTS[2].requires, &[12, 19]);
        assert_eq!(QUESTS[2].steps.len(), 4);
        let fights = |q: &Adventure| {
            q.steps
                .iter()
                .filter(|s| s.kind == Kind::Defeat)
                .map(|s| s.id)
                .collect::<Vec<_>>()
        };
        assert_eq!(super::super::troll_stronghold::DAD.id, 1125);
        assert_eq!(super::super::troll_stronghold::GENERAL.id, 1115);
        assert_eq!(fights(&QUESTS[4]), [897, 898, 899, 900]);
    }
}
