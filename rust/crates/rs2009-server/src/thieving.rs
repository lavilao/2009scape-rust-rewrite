//! Thieving (#70).
//!
//! Ported from upstream `content/global/skill/thieving`:
//! `Pickpockets.kt` (NPC tables, success formula, stun damage),
//! `Stall.java` / `StallThiefPulse.java` (market stalls) and
//! `ThievableChestPlugin.java` (0776 chests, trap search).

use rand::Rng;
use rs2009_db::saves::Position;

/// One weighted loot row from a pickpocket table.
pub struct Loot {
    pub id: u16,
    pub min: u32,
    pub max: u32,
    pub weight: f64,
}

/// One NPC pickpocket family.
pub struct Pickpocket {
    pub name: &'static str,
    pub ids: &'static [u16],
    pub level: u8,
    /// Upstream low/high success constants (out of 256).
    pub low: f64,
    pub high: f64,
    pub xp: f64,
    pub stun_min: u8,
    pub stun_max: u8,
    /// Ticks the player is stunned on a failed attempt.
    pub stun_ticks: u64,
    pub loot: &'static [Loot],
}

const HAM_LOOT: &[Loot] = &[
    Loot {
        id: rs2009_protocol::trails::EASY,
        min: 1,
        max: 1,
        weight: 1.0,
    },
    Loot {
        id: 995,
        min: 1,
        max: 21,
        weight: 5.5,
    },
    Loot {
        id: 590,
        min: 1,
        max: 1,
        weight: 5.0,
    },
    Loot {
        id: 1511,
        min: 1,
        max: 1,
        weight: 7.0,
    },
    Loot {
        id: 1627,
        min: 1,
        max: 1,
        weight: 2.5,
    },
    Loot {
        id: 1625,
        min: 1,
        max: 1,
        weight: 2.5,
    },
    Loot {
        id: 321,
        min: 1,
        max: 1,
        weight: 7.0,
    },
    Loot {
        id: 2138,
        min: 1,
        max: 1,
        weight: 3.5,
    },
    Loot {
        id: 4304,
        min: 1,
        max: 1,
        weight: 0.25,
    },
    Loot {
        id: 4302,
        min: 1,
        max: 1,
        weight: 0.25,
    },
    Loot {
        id: 4306,
        min: 1,
        max: 1,
        weight: 0.25,
    },
    Loot {
        id: 4300,
        min: 1,
        max: 1,
        weight: 0.25,
    },
    Loot {
        id: 4298,
        min: 1,
        max: 1,
        weight: 0.25,
    },
    Loot {
        id: 4310,
        min: 1,
        max: 1,
        weight: 1.0,
    },
    Loot {
        id: 4308,
        min: 1,
        max: 1,
        weight: 1.0,
    },
    Loot {
        id: 1265,
        min: 1,
        max: 1,
        weight: 5.0,
    },
    Loot {
        id: 1267,
        min: 1,
        max: 1,
        weight: 5.0,
    },
    Loot {
        id: 1269,
        min: 1,
        max: 1,
        weight: 2.5,
    },
    Loot {
        id: 199,
        min: 1,
        max: 1,
        weight: 2.0,
    },
    Loot {
        id: 205,
        min: 1,
        max: 1,
        weight: 2.0,
    },
    Loot {
        id: 213,
        min: 1,
        max: 1,
        weight: 2.0,
    },
    Loot {
        id: 201,
        min: 1,
        max: 1,
        weight: 1.5,
    },
    Loot {
        id: 686,
        min: 1,
        max: 1,
        weight: 3.5,
    },
    Loot {
        id: 698,
        min: 1,
        max: 1,
        weight: 3.5,
    },
    Loot {
        id: 689,
        min: 1,
        max: 1,
        weight: 3.2,
    },
    Loot {
        id: 687,
        min: 1,
        max: 1,
        weight: 3.1,
    },
    Loot {
        id: 688,
        min: 1,
        max: 1,
        weight: 3.0,
    },
];

const MASTER_FARMER_LOOT: &[Loot] = &[
    Loot {
        id: 5318,
        min: 1,
        max: 3,
        weight: 50.0,
    },
    Loot {
        id: 5319,
        min: 1,
        max: 3,
        weight: 50.0,
    },
    Loot {
        id: 5324,
        min: 1,
        max: 3,
        weight: 50.0,
    },
    Loot {
        id: 5322,
        min: 1,
        max: 2,
        weight: 50.0,
    },
    Loot {
        id: 5320,
        min: 1,
        max: 2,
        weight: 50.0,
    },
    Loot {
        id: 5323,
        min: 1,
        max: 1,
        weight: 25.0,
    },
    Loot {
        id: 5321,
        min: 1,
        max: 1,
        weight: 8.0,
    },
    Loot {
        id: 5305,
        min: 1,
        max: 4,
        weight: 50.0,
    },
    Loot {
        id: 5307,
        min: 1,
        max: 3,
        weight: 50.0,
    },
    Loot {
        id: 5308,
        min: 1,
        max: 3,
        weight: 50.0,
    },
    Loot {
        id: 5306,
        min: 1,
        max: 3,
        weight: 50.0,
    },
    Loot {
        id: 5309,
        min: 1,
        max: 2,
        weight: 25.0,
    },
    Loot {
        id: 5310,
        min: 1,
        max: 2,
        weight: 25.0,
    },
    Loot {
        id: 5311,
        min: 1,
        max: 1,
        weight: 8.0,
    },
    Loot {
        id: 5096,
        min: 1,
        max: 1,
        weight: 50.0,
    },
    Loot {
        id: 5098,
        min: 1,
        max: 1,
        weight: 50.0,
    },
    Loot {
        id: 5097,
        min: 1,
        max: 1,
        weight: 50.0,
    },
    Loot {
        id: 5099,
        min: 1,
        max: 1,
        weight: 50.0,
    },
    Loot {
        id: 5100,
        min: 1,
        max: 1,
        weight: 25.0,
    },
    Loot {
        id: 5101,
        min: 1,
        max: 1,
        weight: 50.0,
    },
    Loot {
        id: 5102,
        min: 1,
        max: 1,
        weight: 50.0,
    },
    Loot {
        id: 5103,
        min: 1,
        max: 1,
        weight: 25.0,
    },
    Loot {
        id: 5104,
        min: 1,
        max: 1,
        weight: 25.0,
    },
    Loot {
        id: 5105,
        min: 1,
        max: 1,
        weight: 25.0,
    },
    Loot {
        id: 5291,
        min: 1,
        max: 1,
        weight: 50.0,
    },
    Loot {
        id: 5292,
        min: 1,
        max: 1,
        weight: 50.0,
    },
    Loot {
        id: 5293,
        min: 1,
        max: 1,
        weight: 50.0,
    },
    Loot {
        id: 5294,
        min: 1,
        max: 1,
        weight: 25.0,
    },
    Loot {
        id: 5295,
        min: 1,
        max: 1,
        weight: 8.0,
    },
    Loot {
        id: 5296,
        min: 1,
        max: 1,
        weight: 8.0,
    },
    Loot {
        id: 5297,
        min: 1,
        max: 1,
        weight: 8.0,
    },
    Loot {
        id: 5298,
        min: 1,
        max: 1,
        weight: 8.0,
    },
    Loot {
        id: 5299,
        min: 1,
        max: 1,
        weight: 8.0,
    },
    Loot {
        id: 5300,
        min: 1,
        max: 1,
        weight: 5.0,
    },
    Loot {
        id: 5301,
        min: 1,
        max: 1,
        weight: 8.0,
    },
    Loot {
        id: 5302,
        min: 1,
        max: 1,
        weight: 5.0,
    },
    Loot {
        id: 5303,
        min: 1,
        max: 1,
        weight: 5.0,
    },
    Loot {
        id: 5304,
        min: 1,
        max: 1,
        weight: 5.0,
    },
];

/// All upstream `Pickpockets.kt` families, in enum order.
pub const PICKPOCKETS: &[Pickpocket] = &[
    Pickpocket {
        name: "man",
        ids: &[
            1, 2, 3, 4, 5, 6, 16, 24, 25, 170, 1086, 2683, 2684, 3224, 3915, 3226, 3227, 5924, 5923,
        ],
        level: 1,
        low: 180.0,
        high: 240.0,
        xp: 8.0,
        stun_min: 1,
        stun_max: 1,
        stun_ticks: 5,
        loot: &[Loot {
            id: 995,
            min: 3,
            max: 3,
            weight: 1.0,
        }],
    },
    Pickpocket {
        name: "farmer",
        ids: &[7, 1757, 1758],
        level: 10,
        low: 180.0,
        high: 240.0,
        xp: 14.5,
        stun_min: 1,
        stun_max: 1,
        stun_ticks: 5,
        loot: &[
            Loot {
                id: 995,
                min: 9,
                max: 9,
                weight: 1.0,
            },
            Loot {
                id: 5318,
                min: 1,
                max: 1,
                weight: 1.0,
            },
        ],
    },
    Pickpocket {
        name: "male H.A.M. member",
        ids: &[1714],
        level: 20,
        low: 117.0,
        high: 240.0,
        xp: 22.5,
        stun_min: 1,
        stun_max: 3,
        stun_ticks: 4,
        loot: HAM_LOOT,
    },
    Pickpocket {
        name: "female H.A.M. member",
        ids: &[1715],
        level: 15,
        low: 135.0,
        high: 240.0,
        xp: 18.5,
        stun_min: 1,
        stun_max: 3,
        stun_ticks: 4,
        loot: HAM_LOOT,
    },
    Pickpocket {
        name: "warrior",
        ids: &[15, 18],
        level: 25,
        low: 84.0,
        high: 240.0,
        xp: 26.0,
        stun_min: 2,
        stun_max: 2,
        stun_ticks: 5,
        loot: &[Loot {
            id: 995,
            min: 18,
            max: 18,
            weight: 1.0,
        }],
    },
    Pickpocket {
        name: "rogue",
        ids: &[187, 2267, 2268, 2269, 8122],
        level: 32,
        low: 74.0,
        high: 240.0,
        xp: 35.5,
        stun_min: 2,
        stun_max: 2,
        stun_ticks: 5,
        loot: &[
            Loot {
                id: 995,
                min: 25,
                max: 40,
                weight: 5.0,
            },
            Loot {
                id: 1993,
                min: 1,
                max: 1,
                weight: 6.0,
            },
            Loot {
                id: 556,
                min: 8,
                max: 8,
                weight: 8.0,
            },
            Loot {
                id: 1523,
                min: 1,
                max: 1,
                weight: 5.0,
            },
            Loot {
                id: 1219,
                min: 1,
                max: 1,
                weight: 1.0,
            },
        ],
    },
    Pickpocket {
        name: "cave goblin",
        ids: &[
            5752, 5753, 5754, 5755, 5756, 5757, 5758, 5759, 5760, 5761, 5762, 5763, 5764, 5765,
            5766, 5767, 5768,
        ],
        level: 36,
        low: 72.0,
        high: 240.0,
        xp: 40.0,
        stun_min: 1,
        stun_max: 1,
        stun_ticks: 5,
        loot: &[
            Loot {
                id: 995,
                min: 30,
                max: 30,
                weight: 6.5,
            },
            Loot {
                id: 4522,
                min: 1,
                max: 1,
                weight: 0.5,
            },
            Loot {
                id: 4544,
                min: 1,
                max: 1,
                weight: 0.5,
            },
            Loot {
                id: 596,
                min: 1,
                max: 1,
                weight: 0.5,
            },
            Loot {
                id: 590,
                min: 1,
                max: 1,
                weight: 0.5,
            },
            Loot {
                id: 1939,
                min: 1,
                max: 1,
                weight: 0.5,
            },
            Loot {
                id: 441,
                min: 1,
                max: 4,
                weight: 0.25,
            },
        ],
    },
    Pickpocket {
        name: "master farmer",
        ids: &[2234, 2235, 3299],
        level: 38,
        low: 90.0,
        high: 240.0,
        xp: 43.0,
        stun_min: 3,
        stun_max: 3,
        stun_ticks: 5,
        loot: MASTER_FARMER_LOOT,
    },
    Pickpocket {
        name: "guard",
        ids: &[
            9, 32, 206, 296, 297, 298, 299, 344, 345, 346, 368, 678, 812, 2699, 2700, 2701, 2702,
            2703, 3228, 3229, 3230, 3231, 3232, 3233, 3241, 3407, 3408, 4307, 4308, 4309, 4310,
            4311, 5919, 5920,
        ],
        level: 40,
        low: 50.0,
        high: 240.0,
        xp: 46.5,
        stun_min: 2,
        stun_max: 2,
        stun_ticks: 5,
        loot: &[Loot {
            id: 995,
            min: 30,
            max: 30,
            weight: 1.0,
        }],
    },
    Pickpocket {
        name: "fremennik citizen",
        ids: &[1305, 1306, 1308, 1309, 1310, 1311, 1312, 1313, 1314, 2462],
        level: 45,
        low: 65.0,
        high: 240.0,
        xp: 65.0,
        stun_min: 2,
        stun_max: 2,
        stun_ticks: 5,
        loot: &[Loot {
            id: 995,
            min: 40,
            max: 40,
            weight: 1.0,
        }],
    },
    Pickpocket {
        name: "bearded bandit",
        ids: &[1880, 1881, 6174],
        level: 45,
        low: 50.0,
        high: 240.0,
        xp: 65.0,
        stun_min: 5,
        stun_max: 5,
        stun_ticks: 5,
        loot: &[
            Loot {
                id: 2446,
                min: 1,
                max: 1,
                weight: 1.0,
            },
            Loot {
                id: 1523,
                min: 1,
                max: 1,
                weight: 2.0,
            },
            Loot {
                id: 995,
                min: 1,
                max: 1,
                weight: 4.0,
            },
        ],
    },
    Pickpocket {
        name: "desert bandit",
        ids: &[1926, 1921],
        level: 53,
        low: 50.0,
        high: 240.0,
        xp: 79.5,
        stun_min: 3,
        stun_max: 3,
        stun_ticks: 5,
        loot: &[
            Loot {
                id: 995,
                min: 1,
                max: 50,
                weight: 3.0,
            },
            Loot {
                id: 2446,
                min: 1,
                max: 1,
                weight: 1.0,
            },
            Loot {
                id: 1523,
                min: 1,
                max: 1,
                weight: 1.0,
            },
        ],
    },
    Pickpocket {
        name: "knight of Ardougne",
        ids: &[23, 26],
        level: 55,
        low: 50.0,
        high: 240.0,
        xp: 84.3,
        stun_min: 3,
        stun_max: 3,
        stun_ticks: 5,
        loot: &[Loot {
            id: 995,
            min: 50,
            max: 50,
            weight: 1.0,
        }],
    },
    Pickpocket {
        name: "watchman",
        ids: &[34],
        level: 65,
        low: 50.0,
        high: 240.0,
        xp: 137.5,
        stun_min: 3,
        stun_max: 3,
        stun_ticks: 5,
        loot: &[
            Loot {
                id: 995,
                min: 60,
                max: 60,
                weight: 1.0,
            },
            Loot {
                id: 2309,
                min: 1,
                max: 1,
                weight: 1.0,
            },
        ],
    },
    Pickpocket {
        name: "menaphite thug",
        ids: &[1905],
        level: 65,
        low: 50.0,
        high: 240.0,
        xp: 137.5,
        stun_min: 5,
        stun_max: 5,
        stun_ticks: 5,
        loot: &[Loot {
            id: 995,
            min: 60,
            max: 60,
            weight: 1.0,
        }],
    },
    Pickpocket {
        name: "paladin",
        ids: &[20, 2256],
        level: 70,
        low: 50.0,
        high: 150.0,
        xp: 151.75,
        stun_min: 3,
        stun_max: 3,
        stun_ticks: 5,
        loot: &[
            Loot {
                id: 995,
                min: 80,
                max: 80,
                weight: 1.0,
            },
            Loot {
                id: 562,
                min: 2,
                max: 2,
                weight: 1.0,
            },
        ],
    },
    Pickpocket {
        name: "gnome",
        ids: &[
            66, 67, 68, 159, 160, 161, 168, 169, 2249, 2250, 2251, 2371, 2649, 2650, 6002, 6004,
        ],
        level: 75,
        low: 8.0,
        high: 120.0,
        xp: 198.5,
        stun_min: 1,
        stun_max: 1,
        stun_ticks: 5,
        loot: &[
            Loot {
                id: 995,
                min: 300,
                max: 300,
                weight: 2.5,
            },
            Loot {
                id: 557,
                min: 1,
                max: 1,
                weight: 3.5,
            },
            Loot {
                id: 445,
                min: 1,
                max: 1,
                weight: 1.0,
            },
            Loot {
                id: 569,
                min: 1,
                max: 1,
                weight: 5.0,
            },
            Loot {
                id: 2150,
                min: 1,
                max: 1,
                weight: 8.0,
            },
            Loot {
                id: 2162,
                min: 1,
                max: 1,
                weight: 9.0,
            },
        ],
    },
    Pickpocket {
        name: "hero",
        ids: &[21],
        level: 80,
        low: 6.0,
        high: 100.0,
        xp: 273.3,
        stun_min: 6,
        stun_max: 6,
        stun_ticks: 4,
        loot: &[
            Loot {
                id: 995,
                min: 200,
                max: 300,
                weight: 1.5,
            },
            Loot {
                id: 560,
                min: 2,
                max: 2,
                weight: 1.0,
            },
            Loot {
                id: 565,
                min: 1,
                max: 1,
                weight: 0.5,
            },
            Loot {
                id: 569,
                min: 1,
                max: 1,
                weight: 2.5,
            },
            Loot {
                id: 1601,
                min: 1,
                max: 1,
                weight: 2.0,
            },
            Loot {
                id: 444,
                min: 1,
                max: 1,
                weight: 1.5,
            },
            Loot {
                id: 1993,
                min: 1,
                max: 1,
                weight: 3.0,
            },
        ],
    },
];

/// Finds the pickpocket family for an NPC id.
pub fn pickpocket_for(npc_id: u16) -> Option<&'static Pickpocket> {
    PICKPOCKETS.iter().find(|p| p.ids.contains(&npc_id))
}

/// True when the NPC has a "Pickpocket" option (used by the client menu).
pub fn is_pickpocketable(npc_id: u16) -> bool {
    pickpocket_for(npc_id).is_some()
}

/// Upstream `RandomFunction.getSkillSuccessChance` as a 0..1 fraction.
pub fn success_chance(low: f64, high: f64, level: u8) -> f64 {
    let level = level as f64;
    let value =
        (low * ((99.0 - level) / 98.0)).floor() + (high * ((level - 1.0) / 98.0)).floor() + 1.0;
    (value / 256.0).clamp(0.0, 1.0)
}

/// Rolls one weighted loot row: returns (item id, amount).
pub fn roll_loot<R: Rng + ?Sized>(loot: &[Loot], rng: &mut R) -> (u16, u32) {
    let total: f64 = loot.iter().map(|l| l.weight).sum();
    let mut pick = rng.gen_range(0.0..total.max(f64::EPSILON));
    let mut chosen = &loot[0];
    for row in loot {
        if pick < row.weight {
            chosen = row;
            break;
        }
        pick -= row.weight;
    }
    let lo = chosen.min.min(chosen.max);
    let hi = chosen.min.max(chosen.max);
    let amount = if lo == hi { lo } else { rng.gen_range(lo..=hi) };
    (chosen.id, amount)
}

/// One market stall from upstream `Stall.java`.
pub struct Stall {
    pub name: &'static str,
    /// Display name used in the "You steal a X from the <display>." line.
    pub display: &'static str,
    pub full: &'static [u16],
    pub empty: &'static [u16],
    pub level: u8,
    pub rewards: &'static [u16],
    pub xp: f64,
    /// Ticks the stall stays empty.
    pub delay: u64,
    pub msg_item: &'static str,
}

pub const STALLS: &[Stall] = &[
    Stall {
        name: "VEGETABLE_STALL",
        display: "vegetable stall",
        full: &[4706, 4708],
        empty: &[634],
        level: 2,
        rewards: &[1957, 1965, 1942, 1982, 1550],
        xp: 10.0,
        delay: 4,
        msg_item: "vegetables",
    },
    Stall {
        name: "BAKER_STALL",
        display: "baker stall",
        full: &[2561, 6163, 34384],
        empty: &[634, 6984, 34381],
        level: 5,
        rewards: &[1891, 2309, 1901],
        xp: 16.0,
        delay: 4,
        msg_item: "pastries",
    },
    Stall {
        name: "CRAFTING_STALL",
        display: "crafting stall",
        full: &[4874, 6166],
        empty: &[4797, 6984],
        level: 5,
        rewards: &[1592, 1597, 1755],
        xp: 16.0,
        delay: 12,
        msg_item: "crafting supplies",
    },
    Stall {
        name: "TEA_STALL",
        display: "tea stall",
        full: &[635, 6574],
        empty: &[634, 6573],
        level: 5,
        rewards: &[712],
        xp: 16.0,
        delay: 12,
        msg_item: "tea",
    },
    Stall {
        name: "SILK_STALL",
        display: "silk stall",
        full: &[34383, 2560],
        empty: &[34381, 634],
        level: 20,
        rewards: &[950],
        xp: 24.0,
        delay: 13,
        msg_item: "silk",
    },
    Stall {
        name: "WINE_STALL",
        display: "wine stall",
        full: &[14011],
        empty: &[634],
        level: 22,
        rewards: &[1935, 1937, 1993, 7919],
        xp: 27.0,
        delay: 27,
        msg_item: "wine",
    },
    Stall {
        name: "MARKET_SEED_STALL",
        display: "market seed stall",
        full: &[7053],
        empty: &[634],
        level: 27,
        rewards: &[5096, 5097, 5101, 5318, 5319, 5324],
        xp: 10.0,
        delay: 19,
        msg_item: "seeds",
    },
    Stall {
        name: "FUR_STALL",
        display: "fur stall",
        full: &[34387, 2563, 4278],
        empty: &[34381, 634, 634],
        level: 35,
        rewards: &[6814, 958],
        xp: 36.0,
        delay: 25,
        msg_item: "fur",
    },
    Stall {
        name: "FISH_STALL",
        display: "fish stall",
        full: &[4277, 4705, 4707],
        empty: &[634, 634, 634],
        level: 42,
        rewards: &[331, 359, 377],
        xp: 42.0,
        delay: 27,
        msg_item: "fish",
    },
    Stall {
        name: "CROSSBOW_STALL",
        display: "crossbow stall",
        full: &[17031],
        empty: &[6984],
        level: 49,
        rewards: &[877, 9420, 9440],
        xp: 52.0,
        delay: 19,
        msg_item: "equipment",
    },
    Stall {
        name: "SILVER_STALL",
        display: "silver stall",
        full: &[2565, 6164, 34382],
        empty: &[634, 6984, 34381],
        level: 50,
        rewards: &[442],
        xp: 54.0,
        delay: 50,
        msg_item: "jewellery",
    },
    Stall {
        name: "SPICE_STALL",
        display: "spice stall",
        full: &[34386, 6166],
        empty: &[34381, 6984],
        level: 65,
        rewards: &[2007],
        xp: 81.0,
        delay: 134,
        msg_item: "spices",
    },
    Stall {
        name: "GEM_STALL",
        display: "gem stall",
        full: &[2562, 6162, 34385],
        empty: &[634, 6984, 34381],
        level: 75,
        rewards: &[1623, 1605, 1603, 1601],
        xp: 160.0,
        delay: 300,
        msg_item: "gems",
    },
    Stall {
        name: "SCIMITAR_STALL",
        display: "scimitar stall",
        full: &[4878],
        empty: &[4797],
        level: 65,
        rewards: &[1323],
        xp: 100.0,
        delay: 134,
        msg_item: "equipment",
    },
    Stall {
        name: "MAGIC_STALL",
        display: "magic stall",
        full: &[4877],
        empty: &[4797],
        level: 65,
        rewards: &[556, 557, 554, 555, 563],
        xp: 100.0,
        delay: 134,
        msg_item: "equipment",
    },
    Stall {
        name: "GENERAL_STALL",
        display: "general stall",
        full: &[4876],
        empty: &[4797],
        level: 5,
        rewards: &[1931, 2347, 590],
        xp: 16.0,
        delay: 12,
        msg_item: "goods",
    },
    Stall {
        name: "FOOD_STALL",
        display: "food stall",
        full: &[4875],
        empty: &[4797],
        level: 5,
        rewards: &[1963],
        xp: 16.0,
        delay: 12,
        msg_item: "food",
    },
    Stall {
        name: "CANDLES",
        display: "candles stall",
        full: &[19127],
        empty: &[19127],
        level: 20,
        rewards: &[36],
        xp: 20.0,
        delay: 0,
        msg_item: "candles",
    },
];

/// Finds a stall by its full object id.
pub fn stall_for(obj_id: u16) -> Option<&'static Stall> {
    STALLS.iter().find(|s| s.full.contains(&obj_id))
}

/// The empty object id for a full stall id.
pub fn empty_stall_id(stall: &Stall, full_id: u16) -> u16 {
    stall
        .full
        .iter()
        .position(|id| *id == full_id)
        .and_then(|idx| stall.empty.get(idx).copied())
        .unwrap_or(stall.empty[0])
}

/// One thievable chest from upstream `ThievableChestPlugin.Chest`.
pub struct Chest {
    pub obj_id: u16,
    pub level: u8,
    pub xp: f64,
    pub rewards: &'static [(u16, u32)],
    /// Ticks before the chest refills (upstream `respawn`).
    pub respawn: u64,
}

/// The open-chest object id used while a chest is looted.
pub const OPEN_CHEST_ID: u16 = 2574;

pub const CHESTS: &[Chest] = &[
    Chest {
        obj_id: 2566,
        level: 13,
        xp: 7.8,
        rewards: &[(995, 10)],
        respawn: 7,
    },
    Chest {
        obj_id: 2567,
        level: 28,
        xp: 25.0,
        rewards: &[(995, 3), (561, 1)],
        respawn: 8,
    },
    Chest {
        obj_id: 2568,
        level: 43,
        xp: 125.0,
        rewards: &[(995, 50)],
        respawn: 55,
    },
    Chest {
        obj_id: 2573,
        level: 47,
        xp: 150.0,
        rewards: &[(41, 5)],
        respawn: 210,
    },
    Chest {
        obj_id: 2569,
        level: 59,
        xp: 250.0,
        rewards: &[(995, 500), (565, 2)],
        respawn: 135,
    },
    Chest {
        obj_id: 2570,
        level: 72,
        xp: 500.0,
        rewards: &[(995, 1000), (383, 1), (449, 1), (1623, 1)],
        respawn: 120,
    },
];

/// Finds a thievable chest by object id.
pub fn chest_for(obj_id: u16) -> Option<&'static Chest> {
    CHESTS.iter().find(|c| c.obj_id == obj_id)
}

/// Seeded stalls and chests so the player can try thieving in the world.
/// The stalls sit in Draynor market; two chests sit by the Draynor road.
/// (True cache-driven placements are part of #104.)
pub fn seeded_objects() -> Vec<(u16, Position)> {
    let at = |x, y| Position { x, y, plane: 0 };
    let mut out = vec![
        (4706, at(3081, 3251)),  // vegetable stall
        (2561, at(3081, 3246)),  // baker stall
        (2560, at(3084, 3253)),  // silk stall
        (2563, at(3088, 3253)),  // fur stall
        (2562, at(3090, 3250)),  // gem stall
        (14011, at(3090, 3246)), // wine stall
        (7053, at(3086, 3246)),  // market seed stall
        (2565, at(3086, 3250)),  // silver stall
        (4874, at(3084, 3249)),  // crafting stall
        (635, at(3082, 3254)),   // tea stall
        (2566, at(3102, 3249)),  // 10 coin chest
        (2567, at(3102, 3251)),  // nature rune chest
    ];
    out.sort_by_key(|(_, p)| (p.x, p.y));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_cover_the_upstream_families() {
        assert_eq!(PICKPOCKETS.len(), 18);
        // Man: ids, level 1, 8 XP, 3 coins, stun 1 damage for 5 ticks
        let man = pickpocket_for(1).expect("Man id 1");
        assert_eq!(man.name, "man");
        assert_eq!(man.level, 1);
        assert_eq!(man.xp, 8.0);
        assert_eq!(man.stun_ticks, 5);
        assert_eq!((man.stun_min, man.stun_max), (1, 1));
        assert_eq!(man.loot.len(), 1);
        assert_eq!(man.loot[0].id, 995);
        assert_eq!((man.loot[0].min, man.loot[0].max), (3, 3));
        assert!(pickpocket_for(2).is_some());
        assert!(pickpocket_for(6).is_some());
        assert!(pickpocket_for(5923).is_some());
        // other families
        assert_eq!(pickpocket_for(7).unwrap().level, 10);
        assert_eq!(pickpocket_for(1714).unwrap().xp, 22.5);
        assert_eq!(pickpocket_for(1715).unwrap().level, 15);
        assert_eq!(pickpocket_for(1715).unwrap().xp, 18.5);
        assert_eq!(pickpocket_for(18).unwrap().xp, 26.0);
        assert_eq!(pickpocket_for(187).unwrap().xp, 35.5);
        assert_eq!(pickpocket_for(5752).unwrap().xp, 40.0);
        assert_eq!(pickpocket_for(5768).unwrap().level, 36);
        assert_eq!(pickpocket_for(2234).unwrap().xp, 43.0);
        assert_eq!(pickpocket_for(3299).unwrap().level, 38);
        assert_eq!(pickpocket_for(9).unwrap().level, 40);
        assert_eq!(pickpocket_for(1305).unwrap().xp, 65.0);
        assert_eq!(pickpocket_for(1880).unwrap().xp, 65.0);
        assert_eq!(pickpocket_for(1926).unwrap().xp, 79.5);
        assert_eq!(pickpocket_for(23).unwrap().xp, 84.3);
        assert_eq!(pickpocket_for(34).unwrap().xp, 137.5);
        assert_eq!(pickpocket_for(1905).unwrap().stun_max, 5);
        assert_eq!(pickpocket_for(20).unwrap().xp, 151.75);
        assert_eq!(pickpocket_for(66).unwrap().xp, 198.5);
        assert_eq!(pickpocket_for(21).unwrap().xp, 273.3);
        assert!(pickpocket_for(0).is_none());
        assert!(!is_pickpocketable(0));
        assert!(is_pickpocketable(1));
        // Pickpockets.kt appends a single easy clue to the 26 ordinary rows.
        for npc in [1714, 1715] {
            let loot = pickpocket_for(npc).unwrap().loot;
            assert_eq!(loot.len(), 27);
            let mut clues = loot
                .iter()
                .filter(|row| row.id == rs2009_protocol::trails::EASY);
            let clue = clues.next().unwrap();
            assert_eq!((clue.min, clue.max, clue.weight), (1, 1, 1.0));
            assert!(clues.next().is_none());
        }
        // master farmer has all 38 seed rows
        assert_eq!(pickpocket_for(2234).unwrap().loot.len(), 38);
    }

    #[test]
    fn success_chance_matches_upstream_formula() {
        // Man at level 1: floor(180*98/98)+0+1 = 181 -> 181/256
        let lvl1 = success_chance(180.0, 240.0, 1);
        assert!((lvl1 - 181.0 / 256.0).abs() < 1e-9);
        // Man at level 99: 0 + floor(240*98/98)+1 = 241 -> 241/256
        let lvl99 = success_chance(180.0, 240.0, 99);
        assert!((lvl99 - 241.0 / 256.0).abs() < 1e-9);
        assert!(lvl99 > lvl1);
        // Guard at 40: floor(50*59/98)=30 + floor(240*39/98)=95 + 1 = 126
        let guard = success_chance(50.0, 240.0, 40);
        assert!((guard - 126.0 / 256.0).abs() < 1e-9);
        // Hero at 80: floor(6*19/98)=1 + floor(100*79/98)=80 + 1 = 82
        let hero = success_chance(6.0, 100.0, 80);
        assert!((hero - 82.0 / 256.0).abs() < 1e-9);
        // bounds
        assert!((0.0..=1.0).contains(&success_chance(0.0, 0.0, 1)));
    }

    #[test]
    fn loot_rolls_inside_the_table_and_range() {
        let man = pickpocket_for(1).unwrap();
        let mut rng = rand::thread_rng();
        for _ in 0..10 {
            let (id, amount) = roll_loot(man.loot, &mut rng);
            assert_eq!((id, amount), (995, 3));
        }
        // Rogue coins 25..40 and Gourmet? Farmer seeds: every row reachable.
        let rogue = pickpocket_for(187).unwrap();
        let ids: Vec<u16> = rogue.loot.iter().map(|l| l.id).collect();
        for _ in 0..200 {
            let (id, amount) = roll_loot(rogue.loot, &mut rng);
            assert!(ids.contains(&id), "unexpected rogue loot {id}");
            if id == 995 {
                assert!((25..=40).contains(&amount));
            } else {
                assert!(amount >= 1);
            }
        }
    }

    #[test]
    fn stalls_cover_the_upstream_table() {
        assert_eq!(STALLS.len(), 18);
        let veg = stall_for(4706).expect("vegetable stall");
        assert_eq!(veg.level, 2);
        assert_eq!(veg.xp, 10.0);
        assert_eq!(veg.delay, 4);
        assert_eq!(veg.rewards, &[1957, 1965, 1942, 1982, 1550]);
        assert_eq!(empty_stall_id(veg, 4706), 634);
        assert_eq!(empty_stall_id(veg, 4708), 634);
        let gem = stall_for(2562).unwrap();
        assert_eq!(gem.level, 75);
        assert_eq!(gem.xp, 160.0);
        assert_eq!(empty_stall_id(gem, 6162), 6984);
        assert_eq!(empty_stall_id(gem, 34385), 34381);
        assert!(stall_for(9999).is_none());
        // every stall has at least one full and one empty object id
        for stall in STALLS {
            assert!(!stall.full.is_empty(), "{}", stall.name);
            assert!(!stall.empty.is_empty(), "{}", stall.name);
        }
    }

    #[test]
    fn chests_cover_the_upstream_table() {
        assert_eq!(CHESTS.len(), 6);
        let c = chest_for(2566).expect("10 coin chest");
        assert_eq!(c.level, 13);
        assert_eq!(c.xp, 7.8);
        assert_eq!(c.rewards, &[(995, 10)]);
        assert_eq!(c.respawn, 7);
        let nature = chest_for(2567).unwrap();
        assert_eq!(nature.level, 28);
        assert_eq!(nature.rewards, &[(995, 3), (561, 1)]);
        let paladin = chest_for(2570).unwrap();
        assert_eq!(paladin.level, 72);
        assert_eq!(paladin.xp, 500.0);
        assert_eq!(paladin.rewards.len(), 4);
        assert!(chest_for(2565).is_none());
        assert_eq!(OPEN_CHEST_ID, 2574);
    }

    #[test]
    fn seeded_objects_have_unique_tiles_and_real_ids() {
        let seeds = seeded_objects();
        assert!(seeds.len() >= 12);
        let mut tiles: Vec<(u16, u16)> = seeds.iter().map(|(_, p)| (p.x, p.y)).collect();
        tiles.sort();
        tiles.dedup();
        assert_eq!(tiles.len(), seeds.len());
        assert!(seeds.iter().any(|(id, p)| *id == 4706 && p.x == 3081));
        assert!(seeds.iter().any(|(id, _)| stall_for(*id).is_some()));
        assert!(seeds.iter().any(|(id, _)| chest_for(*id).is_some()));
    }
}
