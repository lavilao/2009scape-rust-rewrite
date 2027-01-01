//! Curse of Zaros: pinned 88f3482 source NPCs, paths and individual clothing.
use super::*;
pub const ID: u8 = 26;
pub const CLOTHING: [u16; 6] = [6107, 6110, 6106, 6108, 6109, 6111];
pub const NAMES: [&str; 6] = [
    "Valdez", "Rennard", "Kharrim", "Lennissa", "Dhalak", "Viggora",
];
pub const STORIES: [&str; 6] = [
    "Valdez found the Staff of Armadyl in an abandoned temple. Rennard attacked him on the way to Entrana and stole it.",
    "Rennard hired Kharrim to find a buyer for the stolen god-weapon. Kharrim brought General Zamorak to the tavern to buy it.",
    "Kharrim arranged the sale to Zamorak. Lucien suspected a Saradominist spy called Lennissa among the followers.",
    "Lennissa feared discovery by Lucien. She told her superior Dhalak about the staff instead of reporting directly to Saradomin.",
    "Dhalak concealed the staff's power to help Zamorak rebel against the Empty Lord. Seek the swordsman Viggora who fought beside Zamorak.",
    "Viggora fought beside Zamorak. The staff impaled both Zamorak and the Empty Lord, whose power passed to Zamorak. The fading god cursed those involved. His name was Zaros; Viggora knows no cure.",
];
#[rustfmt::skip]
pub const ACTORS: &[(Step, u8)] = &[
    (talk(2381,"Valdez",2555,3444,STORIES[0]),0),
    (talk(2382,"Rennard",3022,3946,STORIES[1]),0),
    (talk(2383,"Rennard",3034,3701,STORIES[1]),0),
    (talk(2384,"Rennard",3162,2982,STORIES[1]),0),
    (talk(2388,"Kharrim",2950,3820,STORIES[2]),0),
    (talk(2389,"Kharrim",3218,3677,STORIES[2]),0),
    (talk(2390,"Kharrim",3068,3858,STORIES[2]),0),
    (talk(2391,"Lennissa",2850,3348,STORIES[3]),0),
    (talk(2392,"Lennissa",3044,3204,STORIES[3]),0),
    (talk(2393,"Lennissa",2396,3481,STORIES[3]),0),
    (talk(2385,"Dhalak",3112,3158,STORIES[4]),0),
    (talk(2386,"Dhalak",3052,3496,STORIES[4]),1),
    (talk(2387,"Dhalak",3053,3378,STORIES[4]),1),
    (talk(2394,"Viggora",3294,3934,STORIES[5]),1),
    (talk(2395,"Viggora",3448,3550,STORIES[5]),1),
    (talk(2396,"Viggora",3119,9996,STORIES[5]),0),
    (talk(801,"Abbot Langley",3058,3485,"Join the order with 31 Prayer to use the monastery ladder."),0),
];
/// (conversation bit index, selected path); Valdez has no path restriction.
pub const fn ghost(id: u16) -> Option<(usize, u8)> {
    match id {
        2381 => Some((0, 0)),
        2382..=2384 => Some((1, (id - 2381) as u8)),
        2388..=2390 => Some((2, (id - 2387) as u8)),
        2391..=2393 => Some((3, (id - 2390) as u8)),
        2385..=2387 => Some((4, (id - 2384) as u8)),
        2394..=2396 => Some((5, (id - 2393) as u8)),
        _ => None,
    }
}
pub fn actor_for(witness: usize, path: u8) -> &'static (Step, u8) {
    ACTORS
        .iter()
        .find(|(s, _)| {
            ghost(s.id).is_some_and(|(i, p)| i == witness && (i == 0 || p == path.clamp(1, 3)))
        })
        .unwrap_or(&ACTORS[0])
}
pub fn objective(path: u8, spoken: u8) -> &'static Step {
    &actor_for((0..6).find(|i| spoken & (1 << i) == 0).unwrap_or(5), path).0
}
/// Native stairs stand in for cache geometry; source NPC coordinates are exact.
#[rustfmt::skip]
pub const OBJECTS: &[(Step,u8)] = &[
    (inspect(62470,"Monastery ladder up",3057,3483,"Join Abbot Langley's order (31 Prayer), then climb upstairs."),0),
    (inspect(62471,"Monastery ladder down",3057,3483,"Return to the monastery ground floor."),1),
    (inspect(62472,"Party room stairs up",3051,3377,"Climb to the party room upper floor."),0),
    (inspect(62473,"Party room stairs down",3051,3377,"Return to the party room ground floor."),1),
    (inspect(62474,"Rogues' Castle stairs up",3293,3933,"Climb to the castle upper floor."),0),
    (inspect(62475,"Rogues' Castle stairs down",3293,3933,"Return to the castle ground floor."),1),
];
const STEPS: &[Step] = &[
    ACTORS[0].0,
    ACTORS[1].0,
    ACTORS[4].0,
    ACTORS[7].0,
    ACTORS[10].0,
    ACTORS[13].0,
];
pub const QUEST: Adventure = quest(ID, "Curse of Zaros", 0, &[], &[], STEPS);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn curse_of_zaros_source_paths_and_individual_rewards() {
        assert_eq!(CLOTHING, [6107, 6110, 6106, 6108, 6109, 6111]);
        assert!(QUEST.requires.is_empty() && QUEST.items.is_empty() && QUEST.xp.is_empty());
        assert_eq!(QUEST.qp, 0);
        for path in 1..=3 {
            for i in 1..6 {
                assert_eq!(ghost(actor_for(i, path).0.id), Some((i, path)));
            }
        }
        assert_eq!(actor_for(4, 2).1, 1);
        assert_eq!(actor_for(5, 3).0.y, 9996);
        assert_eq!(objective(3, 7).id, 2393);
    }
}
