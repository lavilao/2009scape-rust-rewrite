//! Lost City from 2009Scape 88f3482. Stages are 0, 10, 20, 21, 100.
use super::*;
pub const ID: u8 = 28;
pub const WARRIOR: Step = talk(
    650,
    "Warrior",
    3148,
    3205,
    "Ask the adventurers about Zanaris and discover that a leprechaun hides in a nearby tree.",
);
pub const ACTORS: &[(Step, u8)] = &[
    (WARRIOR, 0),
    (talk(654,"Shamus",3138,3211,"Chop Shamus's tree with an axe, then ask him about Zanaris. The swamp shed opens only with an equipped dramen staff, carved from Entrana's dramen tree."),0),
    (talk(657,"Monk of Entrana",3048,3236,"The monks sail to Entrana after checking your inventory and equipment for weapons and armour."),0),
    (talk(658,"Monk of Entrana",2832,3336,"Sail back to Port Sarim."),0),
    (talk(656,"Cave monk",2822,3374,"The dungeon ladder only goes down. Prayer is drained to two points. Its magic door exits to the Wilderness."),0),
];
pub const OBJECTS: &[(Step,u8)] = &[
    (inspect(2409,"Tree",3138,3210,"Chop the tree with a usable axe to reveal Shamus."),0),
    (inspect(2408,"Dungeon ladder",2821,3374,"Listen to the cave monk before entering the one way dungeon."),0),
    (inspect(1292,"Dramen tree",2861,9734,"Defeat the level 101 Tree Spirit, then cut dramen branches with level 36 Woodcutting and an axe."),0),
    (inspect(2407,"Magic door",2871,9752,"This one way exit leads to level 32 Wilderness at 3208,3764."),0),
    (inspect(2406,"Swamp shed door",3202,3169,"Enter from the west with a dramen staff equipped to reach Zanaris."),0),
];
pub const SPIRIT: Step = defeat(
    655,
    "Tree Spirit",
    2862,
    9734,
    "Defeat the level 101 Tree Spirit guarding Entrana's dramen tree.",
);
const STEPS: [Step; 22] = {
    let mut steps = [WARRIOR; 22];
    steps[10] = ACTORS[1].0;
    steps[20] = OBJECTS[2].0;
    steps[21] = inspect(2406,"Swamp shed door",3202,3169,"The Tree Spirit is defeated. Cut a dramen branch with level 36 Woodcutting, use a knife on it with level 31 Crafting, equip the staff, and enter the swamp shed from the west.");
    steps
};
pub const QUEST: Adventure = quest(ID, "Lost City", 3, &[], &[], &STEPS);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lost_city_catalog_preserves_original_stages_and_all_interactions() {
        assert_eq!(super::super::find(ID).unwrap().name, "Lost City");
        assert_eq!(QUEST.qp, 3);
        assert!(QUEST.xp.is_empty());
        assert!(
            QUEST.skills.is_empty(),
            "skills gate actions, not starting dialogue"
        );
        for (stage, id) in [(0, 650), (10, 654), (20, 1292), (21, 2406)] {
            assert_eq!(QUEST.steps[stage].id, id);
        }
        for (step, _) in ACTORS {
            assert!(super::super::actor(step.id).is_some());
        }
        for (step, _) in OBJECTS {
            assert!(super::super::scenery(step.id).is_some());
        }
        assert_eq!(super::super::actor(655).unwrap().kind, Kind::Defeat);
    }
}
