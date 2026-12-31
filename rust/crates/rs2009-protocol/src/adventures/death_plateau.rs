//! Death Plateau, pinned 2009Scape 88f3482. Stages match the source quest,
//! including its unused gaps; the dedicated server owns transitions.
use super::*;
pub const ID: u8 = 20;
pub const COMBINATION: &str = "Red is north of Blue. Yellow is south of Purple. Green is north of Purple. Blue is west of Yellow. Purple is east of Red.";
pub const BALLS: [(u16, &str, u16, u16); 5] = [
    (3109, "Red", 2893, 3565),
    (3110, "Blue", 2893, 3564),
    (3111, "Yellow", 2893, 3561),
    (3112, "Purple", 2893, 3563),
    (3113, "Green", 2893, 3562),
];
/// Six plates: northwest, northeast, west, east, southwest, southeast.
pub const PLATES: [(u16, u16, u16); 6] = [
    (3676, 2894, 3564),
    (3676, 2895, 3564),
    (3677, 2894, 3563),
    (3677, 2895, 3563),
    (3676, 2894, 3562),
    (3676, 2895, 3562),
];
pub const SOLUTION: [u16; 6] = [0, 3113, 3109, 3112, 3110, 3111];
pub const DENULTH: Step = talk(
    1060,
    "Denulth",
    2898,
    3528,
    "Find another way up Death Plateau and recover the equipment-room combination.",
);
pub const EOHRIC: Step = talk(
    1080,
    "Eohric",
    2900,
    3567,
    "Ask Eohric upstairs in Burthorpe castle about last night's guard.",
);
pub const HAROLD: Step = talk(
    1078,
    "Harold",
    2905,
    3540,
    "Find Harold upstairs in the Toad and Chicken inn.",
);
pub const SABA: Step = talk(
    1070,
    "Saba",
    2269,
    4758,
    "Enter Saba's cave at 2858, 3577 and ask about another way up Death Plateau.",
);
pub const TENZING: Step = talk(
    1071,
    "Tenzing",
    2820,
    3554,
    "Tenzing needs ten bread, ten cooked trout and spiked boots, all together.",
);
pub const DUNSTAN: Step = talk(
    1082,
    "Dunstan",
    2919,
    3576,
    "Ask Dunstan to put new spikes on Tenzing's climbing boots.",
);
/// (description, plane), preserving original upstairs and cave NPC spawns.
pub const ACTORS: &[(Step, u8)] = &[
    (DENULTH, 0),
    (EOHRIC, 1),
    (HAROLD, 1),
    (SABA, 0),
    (TENZING, 0),
    (DUNSTAN, 0),
];
/// Native scenery/dialogue actions; all access routes retain a return trip.
pub const OBJECTS: &[(Step, u8)] = &[
    (
        inspect(
            3676,
            "Stone mechanism",
            2894,
            3564,
            "Choose a stone ball for this plate, or recover its ball.",
        ),
        0,
    ),
    (
        inspect(3676, "Stone mechanism", 2895, 3564, "Choose a stone ball."),
        0,
    ),
    (
        inspect(3677, "Stone mechanism", 2894, 3563, "Choose a stone ball."),
        0,
    ),
    (
        inspect(3677, "Stone mechanism", 2895, 3563, "Choose a stone ball."),
        0,
    ),
    (
        inspect(3676, "Stone mechanism", 2894, 3562, "Choose a stone ball."),
        0,
    ),
    (
        inspect(3676, "Stone mechanism", 2895, 3562, "Choose a stone ball."),
        0,
    ),
    (
        inspect(
            3743,
            "Equipment room door",
            2895,
            3567,
            "The door opens after the five balls are placed correctly.",
        ),
        0,
    ),
    (inspect(1568, "Stairs", 2899, 3563, "Climb to Eohric."), 0),
    (inspect(1569, "Stairs", 2899, 3563, "Return downstairs."), 1),
    (inspect(1568, "Stairs", 2899, 3539, "Climb to Harold."), 0),
    (inspect(1569, "Stairs", 2899, 3539, "Return downstairs."), 1),
    (
        inspect(
            3747,
            "Harold's door",
            2906,
            3543,
            "Knock before entering Harold's room.",
        ),
        1,
    ),
    (
        inspect(3735, "Saba's cave", 2858, 3577, "Enter the cave."),
        0,
    ),
    (
        inspect(
            32738,
            "Cave exit",
            2269,
            4751,
            "Return to the mountain path.",
        ),
        0,
    ),
    (
        inspect(
            3745,
            "Tenzing's door",
            2823,
            3555,
            "Explain that you need the sherpa's help.",
        ),
        0,
    ),
    (
        inspect(
            3745,
            "Tenzing's door",
            2820,
            3558,
            "Access requires all Tenzing's supplies.",
        ),
        0,
    ),
    (
        inspect(3730, "Stile", 2818, 3559, "Cross to the secret path."),
        0,
    ),
];
const STEPS: [Step; 27] = {
    let mut s = [DENULTH; 27];
    s[5] = EOHRIC;
    s[10] = HAROLD;
    s[11] = talk(
        1080,
        "Eohric",
        2900,
        3567,
        "Harold refuses to discuss the combination. Ask Eohric how to persuade him.",
    );
    s[12] =
        talk(1078, "Harold", 2905, 3540, "Bring Harold an Asgarnian ale.").trade(&[(1905, 1)], &[]);
    s[13] = talk(
        1078,
        "Harold",
        2905,
        3540,
        "Gamble until Harold cannot pay. A Blurberry Special guarantees your wins.",
    );
    s[14] = s[13];
    s[15] = talk(
        1078,
        "Harold",
        2905,
        3540,
        "Read Harold's IOU in your inventory: the combination is on its back.",
    );
    s[16] = inspect(3676, "Stone mechanism", 2894, 3564, "Read the combination. Pick up five coloured balls beside the mechanism, then place each on the correct plate. Leave northwest empty.");
    s[19] = SABA;
    s[20] = TENZING;
    s[21] = DUNSTAN;
    s[22] = talk(
        1060,
        "Denulth",
        2898,
        3528,
        "Ask Denulth to enlist Dunstan's son in the Imperial Guard.",
    );
    s[23] = talk(
        1082,
        "Dunstan",
        2919,
        3576,
        "Give Dunstan the certificate, then the climbing boots and an iron bar.",
    );
    s[24] = TENZING;
    s[25] = inspect(3730, "Secret path", 2866, 3609, "Use Tenzing's back door and stile, then follow the path to 2866, 3609 to check that the trolls have not found it.");
    s[26] = talk(
        1060,
        "Denulth",
        2898,
        3528,
        "The secret path is safe. Give Denulth the map and equipment-room combination.",
    )
    .trade(&[(3104, 1), (3102, 1)], &[]);
    s
};
pub const QUEST: Adventure = quest(
    ID,
    "Death Plateau",
    1,
    &[(ATTACK, 3000)],
    &[(3097, 1)],
    &STEPS,
);
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_plateau_stages_items_and_requirements() {
        assert!(QUEST.requires.is_empty() && QUEST.skills.is_empty());
        assert_eq!(QUEST.min_qp, 0);
        assert_eq!(QUEST.steps[26].take, &[(3104, 1), (3102, 1)]);
        assert_eq!(SOLUTION, [0, 3113, 3109, 3112, 3110, 3111]);
        assert_eq!(QUEST.xp, &[(ATTACK, 3000)]);
        assert_eq!(ACTORS[1].1, 1);
        assert_eq!(ACTORS[2].1, 1);
    }
}
