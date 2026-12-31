//! Troll Stronghold, pinned 2009Scape 88f3482. The server owns original stages.
use super::*;
pub const ID: u8 = 23;
pub const DENULTH: Step = super::death_plateau::DENULTH;
pub const DUNSTAN: Step = super::death_plateau::DUNSTAN;
pub const DAD: Step = defeat(
    1125,
    "Dad",
    2911,
    3612,
    "Accept Dad's challenge, fight him until he surrenders, then let him live or finish the fight.",
);
pub const GENERAL: Step = defeat(1115, "Troll general", 2831, 10086, "Defeat a Troll general upstairs for the prison key (3135), then use the prison door downstairs.");
pub const TWIG: Step = defeat(
    1128,
    "Twig",
    2832,
    10079,
    "Defeat Twig for cell key 1 (3136), or pickpocket him with level 30 Thieving.",
);
pub const BERRY: Step = defeat(
    1129,
    "Berry",
    2832,
    10083,
    "Defeat Berry for cell key 2 (3137), or pickpocket him with level 30 Thieving.",
);
pub const ACTORS: &[(Step, u8)] = &[
    (DENULTH, 0),
    (DUNSTAN, 0),
    (DAD, 0),
    (GENERAL, 2),
    (defeat(1116, "Troll general", 2822, 10073, GENERAL.text), 2),
    (defeat(1117, "Troll general", 2829, 10100, GENERAL.text), 2),
    (TWIG, 0),
    (BERRY, 0),
    (
        talk(
            1113,
            "Eadgar",
            2829,
            10083,
            "Use Twig's key on Eadgar's cell door.",
        ),
        0,
    ),
    (
        talk(
            1114,
            "Godric",
            2827,
            10077,
            "Use Berry's key on Godric's cell door.",
        ),
        0,
    ),
];
// Curated door/ladder tiles retain original IDs and floor destinations. See docs.
pub const OBJECTS: &[(Step, u8)] = &[
    (
        inspect(
            3748,
            "Rocks",
            2857,
            3612,
            "Wear climbing boots and climb over with level 15 Agility.",
        ),
        0,
    ),
    (
        inspect(
            3782,
            "Arena entrance",
            2897,
            3618,
            "Start Troll Stronghold, then enter Dad's arena.",
        ),
        0,
    ),
    (
        inspect(
            3785,
            "Arena exit",
            2923,
            3618,
            "Defeat Dad before continuing north.",
        ),
        0,
    ),
    (
        inspect(
            3757,
            "Cave entrance",
            2904,
            3643,
            "Pass through the mountain cave.",
        ),
        0,
    ),
    (
        inspect(
            3758,
            "Cave exit",
            2907,
            10019,
            "Return to the arena side of the mountain.",
        ),
        0,
    ),
    (
        inspect(
            3758,
            "Cave exit",
            2906,
            10036,
            "Leave the cave north of the mountain.",
        ),
        0,
    ),
    (
        inspect(
            3757,
            "Cave entrance",
            2907,
            3652,
            "Return through the mountain cave.",
        ),
        0,
    ),
    (
        inspect(
            3759,
            "Stronghold entrance",
            2893,
            3671,
            "Enter the Troll Stronghold.",
        ),
        0,
    ),
    (
        inspect(
            32738,
            "Stronghold exit",
            2892,
            10072,
            "Leave the Troll Stronghold.",
        ),
        0,
    ),
    (
        inspect(
            18834,
            "Stronghold ladder up",
            2831,
            10070,
            "Climb upstairs to the Troll generals.",
        ),
        0,
    ),
    (
        inspect(
            18833,
            "Stronghold ladder down",
            2831,
            10070,
            "Return to the stronghold entrance floor.",
        ),
        2,
    ),
    (
        inspect(
            3780,
            "Prison door",
            2831,
            10064,
            "Unlock with the Troll general's prison key.",
        ),
        0,
    ),
    (
        inspect(
            3765,
            "Eadgar's cell door",
            2831,
            10082,
            "Unlock with Twig's cell key 1.",
        ),
        0,
    ),
    (
        inspect(
            3767,
            "Godric's cell door",
            2831,
            10078,
            "Unlock with Berry's cell key 2.",
        ),
        0,
    ),
    (
        inspect(
            3761,
            "Prison exit",
            2824,
            10049,
            "Escape through the secret exit.",
        ),
        0,
    ),
    (
        inspect(
            3762,
            "Secret door",
            2827,
            3646,
            "Re-enter the prison after unlocking it.",
        ),
        0,
    ),
];
const fn journal() -> [Step; 12] {
    let mut s = [DENULTH; 12];
    s[0] = talk(1060,"Denulth",2898,3528,"After Death Plateau, offer to rescue Dunstan's son Godric. Level 15 Agility and climbing boots are needed on the route; level 30 Thieving is optional.");
    s[1] = inspect(3748,"Rocks",2857,3612,"Buy climbing boots from Tenzing for 12 coins, wear them, cross the rocks at 2857,3612, then enter Dad's arena at 2897,3618.");
    s[2] = s[1];
    s[3] = DAD;
    s[4] = DAD;
    s[5] = GENERAL;
    s[6] = GENERAL;
    s[7] = GENERAL;
    s[8] = inspect(3765,"Prison cells",2831,10082,"Rescue both prisoners: Twig carries Eadgar's key; Berry carries Godric's. Fight them or pickpocket with level 30 Thieving.");
    s[9] = inspect(
        3767,
        "Godric's cell",
        2831,
        10078,
        "Eadgar is safe. Use Berry's cell key 2 to rescue Godric.",
    );
    s[10] = inspect(
        3765,
        "Eadgar's cell",
        2831,
        10082,
        "Godric is safe. Use Twig's cell key 1 to rescue Eadgar.",
    );
    s[11] = talk(1082,"Dunstan",2919,3576,"Both prisoners are safe. Return to Dunstan for 1 quest point and two lamps, each granting 10,000 XP in a skill of level 30 or above.");
    s
}
pub const STAGES: [Step; 12] = journal();
pub const QUEST: Adventure =
    quest(ID, "Troll Stronghold", 1, &[], &[(13227, 2)], &STAGES).gates(0, &[20], &[(AGILITY, 15)]);
