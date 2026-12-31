//! Activity labels shared by the native scene, inventory and server.
pub const LARXUS: u16 = 62300;
pub const JOBS: u16 = 62301;
pub const GUARD: u16 = 62302;
pub const KEEPER: u16 = 62303;
pub const SPRITE: u16 = 62304;
pub const BAR: u16 = 62310;
pub const PENGUIN: u16 = 62320;
pub const CHAMPION: u16 = 62330;
pub const QUALIFIER: u16 = 62340;
pub const HOLIDAY: u16 = 62350;
pub const STAR: u16 = 62360;
pub const CRATER: u16 = 62361;
pub const CAPE: u16 = 62490;
pub const DUST: u16 = 13727;
pub const CARD: u16 = 455;
pub const SCROLL: u16 = 6798;

// The bundled item table calls each of these simply "Champion scroll".
// One order for the invitation, opponent and completion flags.
pub const CHAMPIONS: [(&str, &str, &str); 10] = [
    (
        "Earth warrior",
        "Earth warrior champion",
        "Earth warrior scroll",
    ),
    ("Ghoul", "Ghoul champion", "Ghoul scroll"),
    ("Giant", "Giant champion", "Giant scroll"),
    ("Goblin", "Goblin champion", "Goblin scroll"),
    ("Hobgoblin", "Hobgoblin champion", "Hobgoblin scroll"),
    ("Imp", "Imp champion", "Imp scroll"),
    ("Jogre", "Jogre champion", "Jogre scroll"),
    (
        "Lesser demon",
        "Lesser demon champion",
        "Lesser demon scroll",
    ),
    ("Skeleton", "Skeleton champion", "Skeleton scroll"),
    ("Zombie", "Zombie champion", "Zombie scroll"),
];
pub const PUBS: [(&str, u16, u16, u32); 10] = [
    ("Blue Moon Inn", 3226, 3398, 50),
    ("Blurberry's Bar", 2480, 3490, 10),
    ("Jolly Boar Inn", 3277, 3487, 10),
    ("Rising Sun Inn", 2955, 3367, 70),
    ("Rusty Anchor Inn", 3045, 3255, 8),
    ("Karamja Spirits Bar", 2926, 3144, 7),
    ("Dead Man's Chest", 2794, 3155, 15),
    ("Flying Horse Inn", 2573, 3319, 12),
    ("Dragon Inn", 2554, 3079, 12),
    ("Forester's Arms", 2690, 3492, 18),
];
pub const AGENTS: [(&str, u16, u16); 10] = [
    ("Shivering bush", 3220, 3245),
    ("Waddling crate", 3210, 3422),
    ("Whistling barrel", 3033, 3207),
    ("Sneezing rock", 2961, 3385),
    ("Rustling sack", 3087, 3250),
    ("Marching cactus", 3288, 3180),
    ("Shuffling toadstool", 3503, 3483),
    ("Wobbling palm", 2812, 3100),
    ("Chirping snowman", 2663, 3683),
    ("Hopping stump", 2458, 3455),
];
pub const HOLIDAYS: [(&str, u16); 3] = [
    ("Santa", 10507),
    ("Easter Bunny", 1037),
    ("Grim Reaper", 11789),
];

pub fn npc(id: u16) -> Option<&'static str> {
    Some(match id {
        LARXUS => "Larxus",
        JOBS => "Lumbridge job steward",
        GUARD => "Barcrawl guard",
        KEEPER => "Penguin spotter",
        SPRITE => "Star sprite",
        BAR..PENGUIN => PUBS[usize::from(id - BAR)].0,
        PENGUIN..CHAMPION => AGENTS[usize::from(id - PENGUIN)].0,
        CHAMPION..QUALIFIER => CHAMPIONS[usize::from(id - CHAMPION)].1,
        QUALIFIER..HOLIDAY => CHAMPIONS[usize::from(id - QUALIFIER)].0,
        HOLIDAY..STAR => HOLIDAYS.get(usize::from(id - HOLIDAY))?.0,
        _ => return None,
    })
}
pub fn item(id: u16) -> Option<&'static str> {
    Some(match id {
        CAPE => "Champion's cape",
        DUST => "Stardust",
        CARD => "Barcrawl card",
        10507 => "Reindeer hat",
        1037 => "Bunny ears",
        11789 => "Grim reaper hood",
        445 => "Gold ore (noted)",
        _ => CHAMPIONS.get(usize::from(id.checked_sub(SCROLL)?))?.2,
    })
}
