//! Revision-530 farming data adapted from 2009Scape 86f4fa95, Plantable.kt,
//! PatchType.kt, FarmingPatch.kt and Farmers.kt. Patch keys are save-stable varbits.
use super::Position;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Allotment,
    Hops,
    Flower,
    Herb,
    Bush,
    Tree,
    Fruit,
    Spirit,
    Mushroom,
    Belladonna,
    Cactus,
    Turnip,
    Calquat,
}
use Kind::*;
impl Kind {
    pub(super) fn minutes(self) -> u64 {
        match self {
            Allotment | Hops => 10,
            Herb | Bush => 20,
            Flower | Turnip => 5,
            Tree => 40,
            Fruit | Calquat => 160,
            Spirit => 295,
            Mushroom => 30,
            Belladonna => 80,
            Cactus => 60,
        }
    }
    pub(super) fn stock(self) -> u8 {
        match self {
            Fruit | Calquat => 6,
            Cactus => 3,
            Bush => 4,
            _ => 0,
        }
    }
    pub(super) fn waterable(self) -> bool {
        matches!(self, Allotment | Hops | Flower)
    }
    pub(super) fn sapling(self) -> bool {
        matches!(self, Tree | Fruit | Calquat | Spirit)
    }
}
#[derive(Clone, Copy, Debug)]
pub(super) struct Site {
    pub key: u16,
    pub obj: u16,
    pub tile: Position,
    pub kind: Kind,
    pub gardener: u16,
}
const fn site(key: u16, obj: u16, x: u16, y: u16, kind: Kind, gardener: u16) -> Site {
    Site {
        key,
        obj,
        tile: Position { x, y, plane: 0 },
        kind,
        gardener,
    }
}
// Interaction tiles near the corresponding gardeners and leprechauns in npc_spawns.json.
pub(super) const SITES: &[Site] = &[
    site(708, 8550, 3050, 3307, Allotment, 2323),
    site(709, 8551, 3059, 3304, Allotment, 2323),
    site(728, 7847, 3055, 3307, Flower, 0),
    site(780, 8150, 3058, 3311, Herb, 0),
    site(710, 8552, 2809, 3467, Allotment, 2324),
    site(711, 8553, 2809, 3462, Allotment, 2324),
    site(729, 7848, 2809, 3464, Flower, 0),
    site(781, 8151, 2813, 3463, Herb, 0),
    site(712, 8554, 2667, 3378, Allotment, 2325),
    site(713, 8555, 2667, 3371, Allotment, 2325),
    site(730, 7849, 2666, 3374, Flower, 0),
    site(782, 8152, 2670, 3374, Herb, 0),
    site(714, 8556, 3598, 3529, Allotment, 2326),
    site(715, 8557, 3603, 3525, Allotment, 2326),
    site(731, 7850, 3601, 3527, Flower, 0),
    site(783, 8153, 3604, 3531, Herb, 0),
    site(3402, 21950, 3797, 2837, Allotment, 0),
    site(2788, 18816, 2826, 3695, Herb, 0),
    site(700, 8388, 2936, 3438, Tree, 2339),
    site(701, 8389, 3005, 3373, Tree, 2340),
    site(702, 8390, 3228, 3459, Tree, 2341),
    site(703, 8391, 3193, 3231, Tree, 2342),
    site(2953, 19147, 2436, 3414, Tree, 1037),
    site(704, 7962, 2475, 3446, Fruit, 2343),
    site(705, 7963, 2489, 3180, Fruit, 2344),
    site(706, 7964, 2765, 3213, Fruit, 2330),
    site(707, 7965, 2860, 3433, Fruit, 2331),
    site(4317, 28919, 2346, 3163, Fruit, 2860),
    site(716, 8173, 2575, 3104, Hops, 2332),
    site(717, 8174, 2812, 3337, Hops, 2327),
    site(718, 8175, 3229, 3312, Hops, 2333),
    site(719, 8176, 2663, 3524, Hops, 2334),
    site(732, 7577, 3181, 3357, Bush, 2335),
    site(733, 7578, 2940, 3222, Bush, 2336),
    site(734, 7579, 2591, 3862, Bush, 2337),
    site(735, 7580, 2617, 3228, Bush, 2338),
    site(748, 7572, 3081, 3353, Belladonna, 0),
    site(746, 8337, 3449, 3475, Mushroom, 0),
    site(744, 7771, 3315, 3202, Cactus, 0),
    site(4291, 23760, 3087, 3357, Turnip, 0),
    site(726, 7807, 2796, 3101, Calquat, 8041),
    site(720, 8338, 3059, 3256, Spirit, 4560),
    site(722, 8382, 2612, 3856, Spirit, 4561),
    site(724, 8383, 2799, 3203, Spirit, 4562),
];
#[derive(Debug)]
pub(super) struct Crop {
    pub seed: u16,
    pub name: &'static str,
    pub kind: Kind,
    pub level: u8,
    pub stages: u8,
    pub plant: f64,
    pub harvest: f64,
    pub check: f64,
    pub produce: u16,
    pub fee: &'static [(u16, u32)],
    pub flower: u16,
}
impl Crop {
    pub(super) fn amount(&self) -> u32 {
        match self.kind {
            Allotment => 3,
            Hops if self.seed == 5306 => 3,
            Hops => 4,
            _ => 1,
        }
    }
}
pub(super) fn crop(seed: u16) -> Option<&'static Crop> {
    CROPS.iter().find(|c| c.seed == seed)
}
macro_rules! crop {
    ($seed:literal,$name:literal,$kind:ident,$level:literal,$stages:literal,$plant:literal,$harvest:literal,$check:literal,$produce:literal,$fee:expr,$flower:literal) => {
        Crop {
            seed: $seed,
            name: $name,
            kind: $kind,
            level: $level,
            stages: $stages,
            plant: $plant,
            harvest: $harvest,
            check: $check,
            produce: $produce,
            fee: $fee,
            flower: $flower,
        }
    };
}
// Seed, name, patch, level, stages, planting/harvest/check XP, produce, fee, protecting flower.
#[rustfmt::skip]
pub(super) const CROPS: &[Crop] = &[
    crop!(5096, "marigold seed", Flower, 2, 4, 8.5, 47.0, 0.0, 6010, &[], 0),
    crop!(5097, "rosemary seed", Flower, 11, 4, 12.0, 66.5, 0.0, 6014, &[], 0),
    crop!(5098, "nasturtium seed", Flower, 24, 4, 19.5, 111.0, 0.0, 6012, &[], 0),
    crop!(5099, "woad seed", Flower, 25, 4, 20.5, 115.5, 0.0, 1793, &[], 0),
    crop!(5100, "limpwurt seed", Flower, 26, 4, 21.5, 120.0, 0.0, 225, &[], 0),
    crop!(14589, "white lily seed", Flower, 52, 4, 42.0, 250.0, 0.0, 14583, &[], 0),
    crop!(6059, "scarecrow", Flower, 23, 0, 0.0, 0.0, 0.0, 6059, &[], 0),
    crop!(5318, "potato seed", Allotment, 1, 4, 8.0, 9.0, 0.0, 1942, &[(6032, 2)], 5096),
    crop!(5319, "onion seed", Allotment, 5, 4, 9.5, 10.5, 0.0, 1957, &[(5438, 1)], 5096),
    crop!(5324, "cabbage seed", Allotment, 7, 4, 10.0, 11.5, 0.0, 1965, &[(5458, 1)], 5097),
    crop!(5322, "tomato seed", Allotment, 12, 4, 12.5, 14.0, 0.0, 1982, &[(5478, 2)], 5096),
    crop!(5320, "sweetcorn seed", Allotment, 20, 6, 17.0, 19.0, 0.0, 5986, &[(5931, 10)], 6059),
    crop!(5323, "strawberry seed", Allotment, 31, 6, 26.0, 29.0, 0.0, 5504, &[(5386, 1)], 0),
    crop!(5321, "watermelon seed", Allotment, 47, 8, 48.5, 54.5, 0.0, 5982, &[(5970, 10)], 5098),
    crop!(5305, "barley seed", Hops, 3, 4, 8.5, 9.5, 0.0, 6006, &[(6032, 3)], 0),
    crop!(5307, "Hammerstone hop seed", Hops, 4, 4, 9.0, 10.0, 0.0, 5994, &[(6010, 1)], 0),
    crop!(5308, "Asgarnian hop seed", Hops, 8, 5, 10.9, 12.0, 0.0, 5996, &[(5458, 1)], 0),
    crop!(5306, "jute plant seed", Hops, 13, 5, 13.0, 14.5, 0.0, 5931, &[(6008, 6)], 0),
    crop!(5309, "Yanillian hop seed", Hops, 16, 6, 14.5, 16.0, 0.0, 5998, &[(5968, 1)], 0),
    crop!(5310, "Krandorian hop seed", Hops, 21, 7, 17.5, 19.5, 0.0, 6000, &[(5478, 3)], 0),
    crop!(5311, "Wildblood hop seed", Hops, 28, 8, 23.0, 26.0, 0.0, 6002, &[(6012, 1)], 0),
    crop!(5370, "oak sapling", Tree, 15, 4, 14.0, 0.0, 467.3, 6043, &[(5968, 1)], 0),
    crop!(5371, "willow sapling", Tree, 30, 6, 25.0, 0.0, 1456.5, 6045, &[(5386, 1)], 0),
    crop!(5372, "maple sapling", Tree, 45, 8, 45.0, 0.0, 3403.4, 6047, &[(5396, 1)], 0),
    crop!(5373, "yew sapling", Tree, 60, 10, 81.0, 0.0, 7069.9, 6049, &[(6016, 10)], 0),
    crop!(5374, "magic tree sapling", Tree, 75, 12, 145.5, 0.0, 13768.3, 6051, &[(5974, 25)], 0),
    crop!(5496, "apple tree sapling", Fruit, 27, 6, 22.0, 8.5, 1199.5, 1955, &[(5986, 9)], 0),
    crop!(5497, "banana tree sapling", Fruit, 33, 6, 28.0, 10.5, 1750.5, 1963, &[(5386, 4)], 0),
    crop!(5498, "orange tree sapling", Fruit, 39, 6, 35.5, 13.5, 2470.2, 2108, &[(5406, 3)], 0),
    crop!(5499, "curry tree sapling", Fruit, 42, 6, 40.0, 15.0, 2906.9, 5970, &[(5416, 5)], 0),
    crop!(5500, "pineapple plant", Fruit, 51, 6, 57.0, 21.5, 4605.7, 2114, &[(5982, 10)], 0),
    crop!(5501, "papaya tree sapling", Fruit, 57, 6, 72.0, 27.0, 6146.4, 5972, &[(2114, 10)], 0),
    crop!(5502, "palm tree sapling", Fruit, 68, 6, 110.5, 41.5, 10150.1, 5974, &[(5972, 15)], 0),
    crop!(5101, "redberry bush seed", Bush, 10, 5, 11.5, 4.5, 64.0, 1951, &[(5478, 4)], 0),
    crop!(5102, "cadavaberry bush seed", Bush, 22, 6, 18.0, 7.0, 102.5, 753, &[(5968, 3)], 0),
    crop!(5103, "dwellberry bush seed", Bush, 36, 7, 31.5, 12.0, 177.5, 2126, &[(5406, 3)], 0),
    crop!(5104, "jangerberry bush seed", Bush, 48, 8, 50.5, 19.0, 284.5, 247, &[(5982, 6)], 0),
    crop!(5105, "whiteberry bush seed", Bush, 59, 8, 78.0, 29.0, 437.5, 239, &[(6004, 8)], 0),
    crop!(5106, "poison ivy bush seed", Bush, 70, 8, 120.0, 45.0, 675.0, 6018, &[], 0),
    crop!(5291, "guam seed", Herb, 9, 4, 11.0, 12.5, 0.0, 199, &[], 0),
    crop!(5292, "marrentill seed", Herb, 14, 4, 13.5, 15.0, 0.0, 201, &[], 0),
    crop!(5293, "tarromin seed", Herb, 19, 4, 16.0, 18.0, 0.0, 203, &[], 0),
    crop!(5294, "harralander seed", Herb, 26, 4, 21.5, 24.0, 0.0, 205, &[], 0),
    crop!(5295, "ranarr seed", Herb, 32, 4, 27.0, 30.5, 0.0, 207, &[], 0),
    crop!(5298, "avantoe seed", Herb, 50, 4, 54.5, 61.5, 0.0, 211, &[], 0),
    crop!(5296, "toadflax seed", Herb, 38, 4, 34.0, 38.5, 0.0, 3049, &[], 0),
    crop!(5297, "irit seed", Herb, 44, 4, 43.0, 48.5, 0.0, 209, &[], 0),
    crop!(5299, "kwuarm seed", Herb, 56, 4, 69.0, 78.0, 0.0, 213, &[], 0),
    crop!(5300, "snapdragon seed", Herb, 62, 4, 87.5, 98.5, 0.0, 3051, &[], 0),
    crop!(5301, "cadantine seed", Herb, 67, 4, 106.5, 120.0, 0.0, 215, &[], 0),
    crop!(5302, "lantadyme seed", Herb, 73, 4, 134.5, 151.5, 0.0, 2485, &[], 0),
    crop!(5303, "dwarf weed seed", Herb, 79, 4, 170.5, 192.0, 0.0, 217, &[], 0),
    crop!(5304, "torstol seed", Herb, 85, 4, 199.5, 224.5, 0.0, 219, &[], 0),
    crop!(6311, "gout tuber", Herb, 29, 4, 105.0, 45.0, 0.0, 3261, &[], 0),
    crop!(12176, "spirit weed seed", Herb, 36, 4, 32.0, 36.0, 0.0, 12174, &[], 0),
    crop!(5281, "belladonna seed", Belladonna, 63, 4, 91.0, 128.0, 0.0, 2398, &[], 0),
    crop!(5282, "mushroom spore", Mushroom, 53, 6, 61.5, 57.7, 0.0, 6004, &[], 0),
    crop!(5280, "cactus seed", Cactus, 55, 7, 66.5, 25.0, 374.0, 6016, &[], 0),
    crop!(12148, "evil turnip seed", Turnip, 42, 1, 41.0, 46.0, 0.0, 12134, &[], 0),
    crop!(5503, "calquat tree sapling", Calquat, 72, 8, 130.5, 48.5, 12096.0, 5980, &[(6018, 8)], 0),
    crop!(5375, "spirit tree sapling", Spirit, 83, 12, 199.5, 0.0, 19301.0, 0, &[(4012, 5), (4014, 1), (9082, 1)], 0),
];
