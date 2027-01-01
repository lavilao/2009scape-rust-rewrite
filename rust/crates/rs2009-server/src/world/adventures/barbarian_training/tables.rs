//! Values transcribed from the pinned text source; see source ledger.
use super::*;
pub(super) const BOWS: &[u16] = &[841, 839, 843, 845, 849, 847, 853, 851, 857, 855, 861, 859];
pub(super) const BAITS: &[u16] = &[11334, 314, 313, 11324, 11326];
#[derive(Clone, Copy)]
pub(super) struct Fish {
    pub id: u16,
    pub fishing: u8,
    pub strength: u8,
    pub ordinary: u8,
    pub xp: f64,
    pub extra: f64,
    pub low: f64,
    pub high: f64,
}
pub(super) const FISH: [Fish; 6] = [
    Fish {
        id: 11328,
        fishing: 48,
        strength: 15,
        ordinary: 48,
        xp: 50.,
        extra: 5.,
        low: 0.43,
        high: 0.35,
    },
    Fish {
        id: 11330,
        fishing: 58,
        strength: 30,
        ordinary: 58,
        xp: 70.,
        extra: 6.,
        low: 0.25,
        high: 0.28,
    },
    Fish {
        id: 11332,
        fishing: 70,
        strength: 45,
        ordinary: 70,
        xp: 80.,
        extra: 7.,
        low: 0.19,
        high: 0.25,
    },
    Fish {
        id: 359,
        fishing: 55,
        strength: 35,
        ordinary: 35,
        xp: 80.,
        extra: 8.,
        low: 0.109,
        high: 0.205,
    },
    Fish {
        id: 371,
        fishing: 70,
        strength: 50,
        ordinary: 50,
        xp: 100.,
        extra: 10.,
        low: 0.105,
        high: 0.191,
    },
    Fish {
        id: 383,
        fishing: 96,
        strength: 76,
        ordinary: 76,
        xp: 110.,
        extra: 11.,
        low: 0.121,
        high: 0.16,
    },
];
#[derive(Clone, Copy)]
pub(super) struct Smith {
    pub bar: u16,
    pub log: u16,
    pub spear: u16,
    pub hasta: u16,
    pub level: u8,
    pub xp: f64,
}
pub(super) const SMITH: [Smith; 6] = [
    Smith {
        bar: 2349,
        log: 1511,
        spear: 1237,
        hasta: 11367,
        level: 5,
        xp: 25.,
    },
    Smith {
        bar: 2351,
        log: 1521,
        spear: 1239,
        hasta: 11369,
        level: 20,
        xp: 50.,
    },
    Smith {
        bar: 2353,
        log: 1519,
        spear: 1241,
        hasta: 11371,
        level: 35,
        xp: 75.,
    },
    Smith {
        bar: 2359,
        log: 1517,
        spear: 1243,
        hasta: 11373,
        level: 55,
        xp: 100.,
    },
    Smith {
        bar: 2361,
        log: 1515,
        spear: 1245,
        hasta: 11375,
        level: 75,
        xp: 125.,
    },
    Smith {
        bar: 2363,
        log: 1513,
        spear: 1247,
        hasta: 11377,
        level: 90,
        xp: 150.,
    },
];
#[derive(Clone, Copy)]
pub(super) struct BowLog {
    pub id: u16,
    pub level: u8,
    pub xp: f64,
    pub life: u64,
}
pub(super) const BOW_LOGS: &[BowLog] = &[
    BowLog {
        id: 1511,
        level: 21,
        xp: 40.,
        life: 180,
    },
    BowLog {
        id: 2862,
        level: 21,
        xp: 40.,
        life: 180,
    },
    BowLog {
        id: 1521,
        level: 35,
        xp: 60.,
        life: 200,
    },
    BowLog {
        id: 1519,
        level: 50,
        xp: 90.,
        life: 250,
    },
    BowLog {
        id: 6333,
        level: 55,
        xp: 105.,
        life: 300,
    },
    BowLog {
        id: 10810,
        level: 62,
        xp: 125.,
        life: 500,
    },
    BowLog {
        id: 1517,
        level: 65,
        xp: 135.,
        life: 300,
    },
    BowLog {
        id: 6332,
        level: 70,
        xp: 157.5,
        life: 300,
    },
    BowLog {
        id: 12581,
        level: 78,
        xp: 193.5,
        life: 300,
    },
    BowLog {
        id: 1515,
        level: 80,
        xp: 202.5,
        life: 400,
    },
    BowLog {
        id: 1513,
        level: 95,
        xp: 303.8,
        life: 450,
    },
    BowLog {
        id: 10329,
        level: 21,
        xp: 50.,
        life: 200,
    },
    BowLog {
        id: 10328,
        level: 21,
        xp: 50.,
        life: 200,
    },
    BowLog {
        id: 7406,
        level: 21,
        xp: 50.,
        life: 200,
    },
    BowLog {
        id: 7405,
        level: 21,
        xp: 50.,
        life: 200,
    },
    BowLog {
        id: 7404,
        level: 21,
        xp: 50.,
        life: 200,
    },
];
#[derive(Clone, Copy)]
pub(super) struct PyreLog {
    pub id: u16,
    pub craft: f64,
    pub fire: f64,
    pub charges: u32,
}
// Source LogType.level is declared but never checked by PyreSiteListener.
pub(super) const LOGS: &[PyreLog] = &[
    PyreLog {
        id: 1511,
        craft: 10.,
        fire: 40.,
        charges: 1,
    },
    PyreLog {
        id: 2862,
        craft: 10.,
        fire: 40.,
        charges: 1,
    },
    PyreLog {
        id: 1521,
        craft: 15.,
        fire: 60.,
        charges: 2,
    },
    PyreLog {
        id: 1519,
        craft: 22.5,
        fire: 90.,
        charges: 2,
    },
    PyreLog {
        id: 6333,
        craft: 26.2,
        fire: 105.,
        charges: 3,
    },
    PyreLog {
        id: 10810,
        craft: 31.2,
        fire: 125.,
        charges: 3,
    },
    PyreLog {
        id: 1517,
        craft: 33.7,
        fire: 135.,
        charges: 3,
    },
    PyreLog {
        id: 6332,
        craft: 39.3,
        fire: 157.5,
        charges: 4,
    },
    PyreLog {
        id: 12581,
        craft: 48.4,
        fire: 193.5,
        charges: 4,
    },
    PyreLog {
        id: 1515,
        craft: 50.6,
        fire: 202.5,
        charges: 4,
    },
    PyreLog {
        id: 1513,
        craft: 75.9,
        fire: 303.8,
        charges: 5,
    },
];
#[derive(Clone, Copy)]
pub(super) struct Mix {
    pub input: u16,
    pub output: u16,
    pub level: u8,
    pub xp: f64,
    pub roe: bool,
}
pub(super) const MIXES: &[Mix] = &[
    Mix {
        input: 123,
        output: 11429,
        level: 4,
        xp: 8.0,
        roe: true,
    },
    Mix {
        input: 177,
        output: 11433,
        level: 6,
        xp: 12.0,
        roe: true,
    },
    Mix {
        input: 4846,
        output: 11437,
        level: 9,
        xp: 14.0,
        roe: true,
    },
    Mix {
        input: 117,
        output: 11443,
        level: 14,
        xp: 17.0,
        roe: true,
    },
    Mix {
        input: 129,
        output: 11449,
        level: 24,
        xp: 21.0,
        roe: true,
    },
    Mix {
        input: 3012,
        output: 11453,
        level: 29,
        xp: 23.0,
        roe: false,
    },
    Mix {
        input: 135,
        output: 11457,
        level: 33,
        xp: 25.0,
        roe: false,
    },
    Mix {
        input: 3036,
        output: 11461,
        level: 37,
        xp: 27.0,
        roe: false,
    },
    Mix {
        input: 9743,
        output: 11445,
        level: 40,
        xp: 28.0,
        roe: false,
    },
    Mix {
        input: 141,
        output: 11465,
        level: 42,
        xp: 29.0,
        roe: false,
    },
    Mix {
        input: 147,
        output: 11469,
        level: 47,
        xp: 33.0,
        roe: false,
    },
    Mix {
        input: 183,
        output: 11473,
        level: 51,
        xp: 35.0,
        roe: false,
    },
    Mix {
        input: 153,
        output: 11477,
        level: 53,
        xp: 38.0,
        roe: false,
    },
    Mix {
        input: 3020,
        output: 11481,
        level: 56,
        xp: 42.0,
        roe: false,
    },
    Mix {
        input: 10002,
        output: 11517,
        level: 58,
        xp: 40.0,
        roe: false,
    },
    Mix {
        input: 159,
        output: 11485,
        level: 59,
        xp: 42.0,
        roe: false,
    },
    Mix {
        input: 9023,
        output: 11489,
        level: 61,
        xp: 43.0,
        roe: false,
    },
    Mix {
        input: 3028,
        output: 11493,
        level: 67,
        xp: 48.0,
        roe: false,
    },
    Mix {
        input: 165,
        output: 11497,
        level: 71,
        xp: 50.0,
        roe: false,
    },
    Mix {
        input: 5947,
        output: 11501,
        level: 74,
        xp: 52.0,
        roe: false,
    },
    Mix {
        input: 2456,
        output: 11505,
        level: 75,
        xp: 53.0,
        roe: false,
    },
    Mix {
        input: 171,
        output: 11509,
        level: 80,
        xp: 54.0,
        roe: false,
    },
    Mix {
        input: 3044,
        output: 11513,
        level: 83,
        xp: 57.0,
        roe: false,
    },
    Mix {
        input: 191,
        output: 11521,
        level: 85,
        xp: 58.0,
        roe: false,
    },
];
pub(super) fn has_axe(p: &Player) -> bool {
    [
        (1351, 1),
        (1349, 1),
        (1353, 6),
        (1361, 6),
        (1355, 21),
        (1357, 31),
        (1359, 41),
        (6739, 61),
    ]
    .iter()
    .any(|&(id, level)| {
        p.visible_skill_level(WOODCUTTING) >= level
            && p.inventory
                .iter()
                .chain(&p.equipment)
                .any(|s| s.id == id && s.amount > 0)
    })
}
/// Source chance weights total 256, after an independent 1/256 full-helm roll.
pub(super) const PYRE_REWARDS: &[(u16, u32, u32, u32)] = &[
    (100, 2, 2, 16),
    (11507, 1, 1, 8),
    (11505, 1, 1, 8),
    (11477, 1, 1, 8),
    (11467, 1, 1, 8),
    (11465, 1, 1, 8),
    (11473, 1, 1, 8),
    (11471, 1, 1, 8),
    (11469, 1, 1, 8),
    (11499, 1, 1, 8),
    (11497, 1, 1, 8),
    (11487, 1, 1, 8),
    (11485, 1, 1, 8),
    (560, 8, 15, 36),
    (565, 4, 7, 20),
    (9145, 5, 5, 12),
    (867, 20, 20, 12),
    (816, 20, 20, 12),
    (9144, 10, 10, 12),
    (892, 10, 10, 12),
    (1602, 2, 2, 16),
    (9419, 2, 2, 12),
];
pub(super) fn pyre_reward(rng: &mut impl rand::Rng) -> (u16, u32) {
    if rng.gen_ratio(1, 256) {
        return (11335, 1);
    }
    let mut roll = rng.gen_range(0..PYRE_REWARDS.iter().map(|r| r.3).sum::<u32>());
    for &(id, min, max, weight) in PYRE_REWARDS {
        if roll < weight {
            return (id, rng.gen_range(min..=max));
        }
        roll -= weight;
    }
    unreachable!()
}
const DRAGON_MAIN: &[(u16, u32, u32, f64)] = &[
    (810, 20, 20, 8.0),
    (1373, 1, 1, 50.0),
    (1432, 1, 1, 50.0),
    (1147, 1, 1, 25.0),
    (1163, 1, 1, 25.0),
    (811, 14, 14, 50.0),
    (830, 8, 12, 50.0),
    (9144, 10, 27, 25.0),
    (868, 8, 18, 25.0),
    (892, 8, 8, 25.0),
    (565, 27, 27, 25.0),
    (566, 10, 10, 8.0),
    (11429, 1, 1, 25.0),
    (11443, 1, 1, 25.0),
    (11457, 1, 1, 25.0),
    (11465, 1, 1, 25.0),
    (995, 600, 3000, 75.0),
    (385, 1, 6, 25.0),
    (11341, 1, 1, 1.0),
    (12070, 1, 1, 25.0),
    (11338, 1, 1, 25.0),
    (2363, 2, 2, 8.0),
    (31, 1, 1, 8.0),
    (11286, 1, 1, 0.07580995),
    (11335, 1, 1, 0.02369060939),
    (0, 1, 1, 100.0),
    (11342, 1, 1, 1.0),
    (11343, 1, 1, 1.0),
    (11344, 1, 1, 1.0),
    (11345, 1, 1, 1.0),
    (11346, 1, 1, 1.0),
    (11347, 1, 1, 1.0),
    (11348, 1, 1, 1.0),
    (11349, 1, 1, 1.0),
    (11350, 1, 1, 1.0),
    (11351, 1, 1, 1.0),
    (11352, 1, 1, 1.0),
    (11353, 1, 1, 1.0),
    (11354, 1, 1, 1.0),
    (11355, 1, 1, 1.0),
    (11356, 1, 1, 1.0),
    (11357, 1, 1, 1.0),
    (11358, 1, 1, 1.0),
    (11359, 1, 1, 1.0),
    (11360, 1, 1, 1.0),
    (11361, 1, 1, 1.0),
    (11362, 1, 1, 1.0),
    (11363, 1, 1, 1.0),
    (11364, 1, 1, 1.0),
    (11365, 1, 1, 1.0),
    (11366, 1, 1, 1.0),
];
const DRAGON_CHARMS: &[(u16, u32, u32, f64)] = &[
    (0, 4, 4, 9.0422),
    (12158, 4, 4, 19.2257),
    (12159, 4, 4, 48.7929),
    (12160, 4, 4, 19.3398),
    (12163, 4, 4, 3.5993),
];
fn weighted(table: &[(u16, u32, u32, f64)], rng: &mut impl rand::Rng) -> Option<(u16, u32)> {
    let mut roll = rng.gen_range(0.0..table.iter().map(|r| r.3).sum::<f64>());
    for &(id, min, max, weight) in table {
        roll -= weight;
        if roll <= 0.0 {
            return (id != 0).then(|| (id, rng.gen_range(min..=max)));
        }
    }
    None
}
pub(in crate::world) fn dragon_drops(rng: &mut impl rand::Rng) -> Vec<(u16, u32)> {
    let mut drops = vec![(536, 1), (2359, 3)];
    for table in [DRAGON_CHARMS, DRAGON_MAIN] {
        if let Some(item) = weighted(table, rng) {
            drops.push(item);
        }
    }
    drops
}

/// Source Consumables.java dose families for the 24 supported mixes.
pub(super) const DOSES: &[[u16; 4]] = &[
    [113, 115, 117, 119],
    [2428, 121, 123, 125],
    [2432, 133, 135, 137],
    [2444, 169, 171, 173],
    [3040, 3042, 3044, 3046],
    [2440, 157, 159, 161],
    [2436, 145, 147, 149],
    [2442, 163, 165, 167],
    [2446, 175, 177, 179],
    [5943, 5945, 5947, 5949],
    [2448, 181, 183, 185],
    [4842, 4844, 4846, 4848],
    [3032, 3034, 3036, 3038],
    [9998, 10000, 10002, 10004],
    [2430, 127, 129, 131],
    [9739, 9741, 9743, 9745],
    [3008, 3010, 3012, 3014],
    [2438, 151, 153, 155],
    [2434, 139, 141, 143],
    [3024, 3026, 3028, 3030],
    [2450, 189, 191, 193],
    [2452, 2454, 2456, 2458],
    [9021, 9022, 9023, 9024],
    [3016, 3018, 3020, 3022],
];
