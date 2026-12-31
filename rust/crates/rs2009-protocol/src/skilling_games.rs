//! The index of a site plus TRAWLER is its native object id. All sites use plane 0.
pub const TRAWLER: u16 = 62500;
pub const BREW: u16 = 62504;
pub const KITCHEN: u16 = 62508;
pub const PYRAMID: u16 = 62509;
pub const GARDEN: u16 = 62517;
pub const PRESS: u16 = 62521;
pub const VINES: u16 = 62522;
pub const ORBS: u16 = 62523;
pub const FURNACE: u16 = 62524;
pub const BEACON: u16 = 62526;
pub const PURO: u16 = 62540;
pub const TEMPLE: u16 = 62541;
pub const FLAME: u16 = 62542;
pub const PYRE: u16 = 62543;
pub const CHEST: u16 = 62544;
pub const BREW_SHOP: u16 = 62545;
pub const ORB_SHOP: u16 = 62546;
pub const BEACON_REWARDS: u16 = 62547;
pub const VINE_SHOP: u16 = 62548;
pub const CART: u16 = 62549;
pub const CART_BACK: u16 = 62550;
pub const FERRY: u16 = 62551;
pub const FERRY_BACK: u16 = 62552;
pub const RECHARGE: u16 = 62553;

pub type Site = (&'static str, &'static str, u16, u16);
pub const SITES: &[Site] = &[
    ("Fishing Trawler", "Board", 2671, 3169),
    ("Leaking hull", "Patch", 2674, 3168),
    ("Flooded hold", "Bail", 2674, 3170),
    ("Trawler net", "Mend", 2671, 3172),
    ("Trouble Brewing", "Join", 3681, 2957),
    ("Brewing hopper", "Load", 3684, 2957),
    ("Copper boiler", "Stoke", 3684, 2960),
    ("Rum still", "Bottle", 3681, 2960),
    ("Gnome kitchen", "Cook", 2448, 3502),
    ("Plunder room I", "Search", 3288, 2801),
    ("Plunder room II", "Search", 3288, 2804),
    ("Plunder room III", "Search", 3291, 2804),
    ("Plunder room IV", "Search", 3291, 2801),
    ("Plunder room V", "Search", 3291, 2798),
    ("Plunder room VI", "Search", 3288, 2798),
    ("Plunder room VII", "Search", 3285, 2798),
    ("Plunder room VIII", "Search", 3285, 2801),
    ("Winter garden", "Sneak", 3320, 3140),
    ("Spring garden", "Sneak", 3324, 3140),
    ("Autumn garden", "Sneak", 3324, 3144),
    ("Summer garden", "Sneak", 3320, 3144),
    ("Sq'irk press", "Squeeze", 3322, 3142),
    ("Vinesweeper", "Inspect", 3053, 3308),
    ("Great Orb Project", "Channel", 3106, 3161),
    ("Blast Furnace", "Smelt", 2937, 10198),
    ("Blast Furnace alloys", "Smelt", 2940, 10198),
    ("River Salve beacon", "Light", 3396, 3464),
    ("Rag and Bone beacon", "Light", 3343, 3510),
    ("Jolly Boar beacon", "Light", 3278, 3525),
    ("Varrock Palace beacon", "Light", 3236, 3527),
    ("Grand Exchange beacon", "Light", 3170, 3536),
    ("Edgeville beacon", "Light", 3087, 3516),
    ("Monastery beacon", "Light", 3034, 3518),
    ("Goblin Village beacon", "Light", 2968, 3516),
    ("Burthorpe beacon", "Light", 2940, 3565),
    ("Death Plateau beacon", "Light", 2944, 3622),
    ("Trollheim beacon", "Light", 2939, 3680),
    ("God Wars beacon", "Light", 2937, 3773),
    ("Wilderness temple beacon", "Light", 2946, 3836),
    ("Frozen Waste beacon", "Light", 2964, 3931),
    ("Elnock's exchange", "Trade", 2594, 4319),
    ("Mort'ton temple", "Repair", 3494, 3297),
    ("Sacred flame", "Sanctify", 3497, 3297),
    ("Shade pyre", "Burn", 3497, 3294),
    ("Bronze shade chest", "Unlock", 3494, 3294),
    ("Naval outfitter", "Trade", 3679, 2957),
    ("Guild token exchange", "Trade", 3109, 3161),
    ("Beacon keeper", "Claim", 3393, 3464),
    ("Seed exchange", "Trade", 3056, 3308),
    ("Keldagrim cart", "Ride", 2828, 3485),
    ("Mountain cart", "Return", 2937, 10195),
    ("Brewers' ferry", "Sail", 3048, 3231),
    ("Port Sarim ferry", "Return", 3678, 2960),
    ("Sceptre shrine", "Recharge", 3286, 2801),
];
pub fn site(id: u16) -> Option<&'static Site> {
    SITES.get(usize::from(id.checked_sub(TRAWLER)?))
}

pub fn item(id: u16) -> Option<&'static str> {
    Some(match id {
        317 => "Raw shrimps",
        389 => "Raw manta ray",
        391 => "Manta ray",
        394 => "Burnt manta ray",
        395 => "Raw sea turtle",
        397 => "Sea turtle",
        400 => "Burnt sea turtle",
        436 => "Copper ore",
        438 => "Tin ore",
        440 => "Iron ore",
        447 => "Mithril ore",
        449 => "Adamantite ore",
        451 => "Runite ore",
        1511 => "Logs",
        2084 => "Fruit blast",
        2191 => "Worm hole",
        2209 => "Chocchip crunchies",
        2259 => "Cheese+tom batta",
        2349 => "Bronze bar",
        2351 => "Iron bar",
        2353 => "Steel bar",
        2359 => "Mithril bar",
        2361 => "Adamantite bar",
        2363 => "Runite bar",
        3396 => "Loar remains",
        3424 => "Olive oil(3)",
        3432 => "Sacred oil(3)",
        3436 => "Sacred oil(1)",
        3450 => "Bronze key red",
        5295 => "Ranarr seed",
        5313 => "Willow seed",
        8951 => "Pieces of eight",
        8952 => "Blue naval shirt",
        9026 => "Ivory comb",
        9028 => "Golden scarab",
        9030 => "Stone scarab",
        9032 => "Pottery scarab",
        9034 => "Golden statuette",
        9036 => "Pottery statuette",
        9038 => "Stone statuette",
        9040 => "Gold seal",
        9042 => "Stone seal",
        9044 => "Pharaoh's sceptre (3)",
        9046 => "Pharaoh's sceptre (2)",
        9048 => "Pharaoh's sceptre (1)",
        9050 => "Pharaoh's sceptre (empty)",
        10844 => "Spring sq'irk",
        10845 => "Summer sq'irk",
        10846 => "Autumn sq'irk",
        10847 => "Winter sq'irk",
        10848 => "Spring sq'irkjuice",
        10849 => "Summer sq'irkjuice",
        10850 => "Autumn sq'irkjuice",
        10851 => "Winter sq'irkjuice",
        11258 => "Jar generator",
        11259 => "Magic butterfly net",
        13612 => "Runecrafter hat",
        13650 => "Runecrafting guild token",
        13659 => "Ring of fire",
        13660 => "Flame gloves",
        13661 => "Inferno adze",
        _ => return None,
    })
}
