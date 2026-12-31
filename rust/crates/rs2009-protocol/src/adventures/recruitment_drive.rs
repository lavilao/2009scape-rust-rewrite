//! Recruitment Drive, pinned 2009Scape 88f3482. Dedicated server state machine.
use super::*;
pub const ID: u8 = 22;
pub const DRUIDIC_ID: u8 = 19;
pub const AMIK: Step = talk(608, "Sir Amik Varze", 2962, 3337, "Speak to Sir Amik Varze on Falador Castle's second floor after Black Knights' Fortress and Druidic Ritual.");
pub const TIFFY: Step = talk(
    2290,
    "Sir Tiffy Cashien",
    2997,
    3373,
    "Bank everything, including equipment, then ask Tiffy in Falador Park to begin the trials.",
);
pub const ACTORS: &[(Step, u8)] = &[
    (AMIK,2),(TIFFY,0),
    (talk(2282,"Sir Spishyus",2488,4973,"Transport fox, chicken and grain safely, carrying one across the bridge at a time."),0),
    (talk(2283,"Lady Table",2458,4980,"Study the displayed statues; identify the statue added after ten seconds."),0),
    (talk(2284,"Sir Kuam Ferentse",2457,4966,"Defeat Sir Leye. No man may defeat him."),0),
    (talk(2286,"Sir Tinley",2476,4958,"Patience. Wait without moving or speaking again."),0),
    (talk(2287,"Sir Ren Itchood",2443,4956,"The first letters of the four lines conceal the door's word."),0),
    (talk(2288,"Miss Cheevers",2469,4941,"Search the room. Read the notes, open the stone door and make a bronze key."),0),
    (talk(2289,"Ms Hynn Terprett",2451,4939,"Answer a riddle with care."),0),
    (talk(2676,"Makeover Mage",2914,3322,"Change your appearance for 3,000 coins, or redeem a makeover voucher. Remove equipment first."),0),
    (talk(455,"Kaqemeex",2925,3485,"Help the druids purify the stone circle."),0),
    (talk(454,"Sanfew",2899,3430,"Bring beef, bear meat, rat meat and chicken enchanted in the Cauldron of Thunder."),1),
];
/// (examiner id, entry x/y, success door, quit portal, door x/y, portal x/y).
pub const ROOMS: [(u16, u16, u16, u16, u16, u16, u16, u16, u16); 7] = [
    (2282, 2489, 4972, 7274, 7272, 2473, 4974, 2489, 4975),
    (2283, 2459, 4979, 7302, 7288, 2462, 4977, 2459, 4982),
    (2284, 2456, 4964, 7317, 7315, 2462, 4966, 2455, 4967),
    (2286, 2474, 4958, 7320, 7318, 2478, 4958, 2474, 4960),
    (2287, 2440, 4956, 7323, 7321, 2445, 4956, 2440, 4959),
    (2288, 2468, 4940, 7326, 7324, 2479, 4940, 2468, 4943),
    (2289, 2451, 4936, 7354, 7352, 2453, 4939, 2449, 4936),
];
pub const STATUES: [u16; 12] = [
    7308, 7307, 7306, 7305, 7304, 7303, 7312, 7313, 7314, 7311, 7310, 7309,
];
pub const STATUE_NAMES: [&str; 12] = [
    "Bronze mace",
    "Bronze axe",
    "Bronze sword",
    "Bronze halberd",
    "Silver mace",
    "Silver axe",
    "Silver sword",
    "Silver halberd",
    "Gold mace",
    "Gold axe",
    "Gold sword",
    "Gold halberd",
];
/// Curated clickable sites within the source rooms. Source scenery IDs retained.
pub const OBJECTS: &[(Step, u8)] = &[
    (
        inspect(
            1568,
            "Castle stairs",
            2960,
            3338,
            "Climb to Sir Amik Varze.",
        ),
        0,
    ),
    (
        inspect(
            1568,
            "Castle stairs",
            2960,
            3338,
            "Climb to the second floor.",
        ),
        1,
    ),
    (
        inspect(1569, "Castle stairs", 2960, 3338, "Return downstairs."),
        2,
    ),
    (
        inspect(1569, "Castle stairs", 2960, 3339, "Return downstairs."),
        1,
    ),
    (
        inspect(
            7286,
            "Precarious bridge",
            2483,
            4972,
            "Cross carrying at most one charge.",
        ),
        0,
    ),
    (
        inspect(
            7287,
            "Precarious bridge",
            2477,
            4972,
            "Cross carrying at most one charge.",
        ),
        0,
    ),
    (
        inspect(
            7277,
            "Fox",
            2486,
            4971,
            "Pick up or put down the fox on this bank.",
        ),
        0,
    ),
    (
        inspect(
            7281,
            "Chicken",
            2486,
            4972,
            "Pick up or put down the chicken on this bank.",
        ),
        0,
    ),
    (
        inspect(
            7284,
            "Grain",
            2486,
            4973,
            "Pick up or put down the grain on this bank.",
        ),
        0,
    ),
    (
        inspect(
            7277,
            "Fox",
            2475,
            4971,
            "Pick up or put down the fox on this bank.",
        ),
        0,
    ),
    (
        inspect(
            7281,
            "Chicken",
            2475,
            4972,
            "Pick up or put down the chicken on this bank.",
        ),
        0,
    ),
    (
        inspect(
            7284,
            "Grain",
            2475,
            4973,
            "Pick up or put down the grain on this bank.",
        ),
        0,
    ),
    (
        inspect(
            7328,
            "Alchemical notes bookshelf",
            2468,
            4942,
            "Search for alchemical notes.",
        ),
        0,
    ),
    (
        inspect(7327, "Old bookshelf", 2470, 4943, "Search for a magnet."),
        0,
    ),
    (
        inspect(7329, "Old bookshelf", 2471, 4943, "Search for a knife."),
        0,
    ),
    (
        inspect(
            7333,
            "Shelves: acetic acid and liquid",
            2468,
            4938,
            "Take laboratory supplies.",
        ),
        0,
    ),
    (
        inspect(
            7334,
            "Shelves: cupric sulphate",
            2469,
            4937,
            "Take laboratory supplies.",
        ),
        0,
    ),
    (
        inspect(
            7335,
            "Shelves: gypsum",
            2470,
            4937,
            "Take laboratory supplies.",
        ),
        0,
    ),
    (
        inspect(
            7336,
            "Shelves: sodium chloride",
            2471,
            4937,
            "Take laboratory supplies.",
        ),
        0,
    ),
    (
        inspect(
            7337,
            "Shelves: nitrous oxide",
            2472,
            4937,
            "Take laboratory supplies.",
        ),
        0,
    ),
    (
        inspect(
            7338,
            "Shelves: tin ore powder",
            2473,
            4937,
            "Take laboratory supplies.",
        ),
        0,
    ),
    (
        inspect(
            7339,
            "Shelves: cupric ore powder",
            2474,
            4937,
            "Take laboratory supplies.",
        ),
        0,
    ),
    (
        inspect(
            7340,
            "Shelves: three vials of liquid",
            2475,
            4937,
            "Take laboratory supplies.",
        ),
        0,
    ),
    (
        inspect(7347, "Crate: tin", 2476, 4943, "Search the crate."),
        0,
    ),
    (
        inspect(7348, "Crate: chisel", 2476, 4937, "Search the crate."),
        0,
    ),
    (
        inspect(7349, "Crate: bronze wire", 2475, 4943, "Search the crate."),
        0,
    ),
    (
        inspect(
            7350,
            "Chest: shears",
            2474,
            4943,
            "Open and search the chest.",
        ),
        0,
    ),
    (
        inspect(7331, "Spade", 2472, 4943, "Take the metal spade."),
        0,
    ),
    (
        inspect(
            7346,
            "Chained key",
            2473,
            4943,
            "Press a wet gypsum tin onto the key.",
        ),
        0,
    ),
    (
        inspect(
            7332,
            "Bunsen burner",
            2476,
            4939,
            "Heat the spade or cast bronze in the prepared tin.",
        ),
        0,
    ),
    (
        inspect(
            7343,
            "Stone door",
            2477,
            4940,
            "Fit a handle, add reagents, then pull the spade.",
        ),
        0,
    ),
    (
        inspect(1738, "Herblorist stairs", 2898, 3429, "Climb to Sanfew."),
        0,
    ),
    (
        inspect(1739, "Herblorist stairs", 2898, 3429, "Return downstairs."),
        1,
    ),
    (
        inspect(
            1759,
            "Taverley dungeon ladder",
            2884,
            3397,
            "Descend to the dungeon.",
        ),
        0,
    ),
    (
        inspect(
            1755,
            "Dungeon exit ladder",
            2884,
            9797,
            "Return to Taverley.",
        ),
        0,
    ),
    (
        inspect(
            2143,
            "Cauldron chamber gate",
            2890,
            9808,
            "Enter the Cauldron of Thunder chamber.",
        ),
        0,
    ),
    (
        inspect(
            2142,
            "Cauldron of Thunder",
            2892,
            9810,
            "Enchant raw beef, bear meat, rat meat and chicken for Sanfew.",
        ),
        0,
    ),
];
/// Labels and sites for native menus even when cache object names are unavailable.
pub const EXTRA_OBJECTS: [Step; 26] = extra_objects();
const fn extra_objects() -> [Step; 26] {
    let mut rows = [inspect(
        7274,
        "Trial exit door",
        2473,
        4974,
        "Complete this room before opening its exit.",
    ); 26];
    let mut i = 0;
    while i < 7 {
        let r = ROOMS[i];
        rows[i * 2] = inspect(
            r.3,
            "Trial exit door",
            r.5,
            r.6,
            "Complete this room before opening its exit.",
        );
        rows[i * 2 + 1] = inspect(
            r.4,
            "Quit trial portal",
            r.7,
            r.8,
            "Return to Tiffy and reset the five-room attempt.",
        );
        i += 1;
    }
    i = 0;
    while i < 12 {
        rows[14 + i] = inspect(
            STATUES[i],
            STATUE_NAMES[i],
            2460 + (i % 4) as u16,
            4980 + (i / 4) as u16,
            "Touch the statue you think was added.",
        );
        i += 1;
    }
    rows
}
pub const QUEST: Adventure = quest(ID,"Recruitment Drive",1,&[(PRAYER,1000),(HERBLORE,1000),(AGILITY,1000)],&[(5574,1)],&[
    AMIK, TIFFY,
    talk(2290,"Sir Tiffy Cashien",2997,3373,"Pass five distinct trials selected from seven. Talk to each room's examiner, solve the puzzle, then open its exit door. Quit portals return to Tiffy and reset the attempt. Bank everything before retrying."),
    talk(2290,"Sir Tiffy Cashien",2997,3373,"All five trials passed. Return to Tiffy to join the Temple Knights and claim your reward."),
]).gates(0,&[12,DRUIDIC_ID],&[]);
const fn druid_steps() -> [Step; 100] {
    let kaq = talk(
        455,
        "Kaqemeex",
        2925,
        3485,
        "Speak to Kaqemeex in the druids' circle north of Taverley.",
    );
    let san = talk(
        454,
        "Sanfew",
        2899,
        3430,
        "Speak to Sanfew upstairs in the Taverley herblore shop.",
    );
    let mut s = [kaq; 100];
    s[10] = san;
    s[20] = talk(454,"Sanfew",2899,3430,"Place raw beef, raw bear meat, raw rat meat and raw chicken in the Cauldron of Thunder (Taverley dungeon), then bring all four enchanted meats to Sanfew.");
    s[99] = talk(
        455,
        "Kaqemeex",
        2925,
        3485,
        "Sanfew has the four enchanted meats. Speak to Kaqemeex for your reward.",
    );
    s
}
pub const DRUIDIC: Adventure = quest(
    DRUIDIC_ID,
    "Druidic Ritual",
    4,
    &[(HERBLORE, 250)],
    &[],
    &druid_steps(),
);
