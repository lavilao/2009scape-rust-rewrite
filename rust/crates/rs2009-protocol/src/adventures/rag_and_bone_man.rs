//! Original Rag and Bone Man at pinned 88f3482. See docs/quests/rag-and-bone-man.md.
use super::*;
pub const ID: u8 = 36;
pub const OPCODE_VIEW: u8 = 141;
#[derive(Debug, Clone, Copy)]
pub struct Bone {
    pub name: &'static str,
    pub raw: u16,
    pub npcs: &'static [u16],
}
impl Bone {
    pub const fn wet(self) -> u16 {
        self.raw + 1
    }
    pub const fn clean(self) -> u16 {
        self.raw + 2
    }
}
pub const BONES: [Bone; 8] = [
    Bone {
        name: "Goblin skull",
        raw: 7812,
        npcs: &[
            100, 101, 102, 1769, 1770, 1771, 1772, 1773, 1774, 1775, 1776, 2274, 2275, 2276, 2277,
            2278, 2279, 2280, 2281, 2678, 2679, 2680, 2681, 3264, 3265, 3266, 3267, 3726, 4261,
            4262, 4263, 4264, 4265, 4266, 4267, 4268, 4269, 4270, 4271, 4272, 4273, 4274, 4275,
            4276, 4407, 4408, 4409, 4410, 4411, 4412, 444, 445, 4479, 4480, 4481, 4482, 4483, 4484,
            4485, 4486, 4487, 4488, 4489, 4490, 4491, 4492, 4499, 4633, 4634, 4635, 4636, 4637,
            5855, 5856, 6125, 6126, 6132, 6133, 6279, 6280, 6281, 6282, 6283, 6284, 6402, 6403,
            6404, 6405, 6406, 6407, 6408, 6409, 6410, 6411, 6412, 6413, 6414, 6415, 6416, 6417,
            6418, 6419, 6420, 6421, 6422, 6423, 6424, 6425, 6426, 6427, 6428, 6429, 6430, 6431,
            6432, 6433, 6434, 6435, 6436, 6437, 6438, 6439, 6440, 6441, 6442, 6443, 6444, 6445,
            6446, 6447, 6448, 6449, 6450, 6451, 6452, 6453, 6454, 6455, 6456, 6457, 6458, 6459,
            6460, 6461, 6462, 6463, 6464, 6465, 6466, 6467, 6490, 6491, 6492, 6493, 6494, 6495,
            7964, 7965,
        ],
    },
    Bone {
        name: "Bear ribs",
        raw: 7815,
        npcs: &[105, 106, 1195, 1196, 1197, 1326, 1327],
    },
    Bone {
        name: "Big frog leg",
        raw: 7908,
        npcs: &[1829],
    },
    Bone {
        name: "Ram skull",
        raw: 7818,
        npcs: &[3672, 3673, 5168, 5169, 5170],
    },
    Bone {
        name: "Unicorn bone",
        raw: 7821,
        npcs: &[89, 987, 133],
    },
    Bone {
        name: "Monkey paw",
        raw: 7854,
        npcs: &[
            132, 1463, 1464, 1487, 2301, 2302, 2303, 4344, 4363, 5852, 5853, 6943, 7211, 7213,
            7215, 7217, 7219, 7221, 7223, 7225, 7227, 1465, 1466, 1467,
        ],
    },
    Bone {
        name: "Giant rat bone",
        raw: 7824,
        npcs: &[
            4395, 446, 4922, 4923, 4924, 4925, 4926, 4927, 4942, 4943, 4944, 4945, 86, 87, 950,
        ],
    },
    Bone {
        name: "Giant bat wing",
        raw: 7827,
        npcs: &[78, 1005, 2482, 2483, 2484, 2485, 2486, 2487, 2488, 3711],
    },
];
pub fn bone_item(id: u16) -> Option<usize> {
    BONES.iter().position(|b| (b.raw..=b.clean()).contains(&id))
}
pub fn item_name(id: u16) -> Option<&'static str> {
    match id {
        7810 => Some("Jug of vinegar"),
        7811 => Some("Pot of vinegar"),
        _ => bone_item(id).map(|i| {
            if id == BONES[i].wet() {
                "Bone in vinegar"
            } else {
                BONES[i].name
            }
        }),
    }
}
pub const ACTORS: &[(Step, u8)] = &[
    (
        talk(
            3670,
            "Odd Old Man",
            3361,
            3505,
            "Help collect eight whole bones. Boil each in vinegar before handing it in.",
        ),
        0,
    ),
    (
        talk(
            3671,
            "Fortunato",
            3085,
            3251,
            "Buy jugs of vinegar from Fortunato's Fine Wine.",
        ),
        0,
    ),
];
// Original map base 14004 at (3360,3505,0) selects these states with varbit 2046.
// Native uses the state-zero model and one contextual menu.
pub const OBJECTS: &[(Step, u8)] = &[(
    inspect(
        14006,
        "Pot boiler",
        3360,
        3505,
        "Add logs, place a bone in vinegar, light with a tinderbox, then remove the polished bone.",
    ),
    0,
)];
pub const MONSTERS: &[Step] = &[
    defeat(
        100,
        "Goblin",
        2567,
        3440,
        "Collect an unbroken bone: each eligible kill has a one-in-four chance.",
    ),
    defeat(
        106,
        "Black bear",
        2968,
        3480,
        "Collect an unbroken bone: each eligible kill has a one-in-four chance.",
    ),
    defeat(
        1829,
        "Big frog",
        3221,
        9558,
        "Collect an unbroken bone: each eligible kill has a one-in-four chance.",
    ),
    defeat(
        5168,
        "Ram",
        3209,
        3259,
        "Collect an unbroken bone: each eligible kill has a one-in-four chance.",
    ),
    defeat(
        89,
        "Unicorn",
        3289,
        3349,
        "Collect an unbroken bone: each eligible kill has a one-in-four chance.",
    ),
    defeat(
        132,
        "Monkey",
        2867,
        3163,
        "Collect an unbroken bone: each eligible kill has a one-in-four chance.",
    ),
    defeat(
        87,
        "Giant rat",
        3242,
        3530,
        "Collect an unbroken bone: each eligible kill has a one-in-four chance.",
    ),
    defeat(
        78,
        "Giant bat",
        2585,
        3479,
        "Collect an unbroken bone: each eligible kill has a one-in-four chance.",
    ),
];
const STEPS: &[Step] = &[
    ACTORS[0].0,
    MONSTERS[0],
    MONSTERS[1],
    MONSTERS[2],
    MONSTERS[3],
    MONSTERS[4],
    MONSTERS[5],
    MONSTERS[6],
    MONSTERS[7],
    OBJECTS[0].0,
    ACTORS[0].0,
];
pub const QUEST: Adventure = quest(
    ID,
    "Rag and Bone Man",
    2,
    &[(COOKING, 500), (PRAYER, 500)],
    &[],
    STEPS,
);
/// Independent submissions plus personal boiler: 0 empty, 1 logs, 2 loaded,
/// 3 boiling, 4 ready. A pot index of 255 means none.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct View {
    pub submitted: u8,
    pub boiler: u8,
    pub pot: Option<u8>,
    pub remaining: u8,
}
impl View {
    pub fn encode(self) -> Vec<u8> {
        vec![
            OPCODE_VIEW,
            self.submitted,
            self.boiler,
            self.pot.unwrap_or(255),
            self.remaining,
        ]
    }
    pub fn decode(p: &[u8]) -> Option<Self> {
        if p.len() != 4 || p[1] > 4 || (p[2] != 255 && p[2] >= 8) || p[3] > 23 {
            return None;
        }
        let pot = if p[2] == 255 { None } else { Some(p[2]) };
        if (p[1] >= 2) != pot.is_some() || (p[1] == 3) != (p[3] > 0) {
            return None;
        }
        Some(Self {
            submitted: p[0],
            boiler: p[1],
            pot,
            remaining: p[3],
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rag_bones_catalog_and_snapshot() {
        assert_eq!(QUEST.qp, 2);
        for i in 0..8 {
            for id in BONES[i].raw..=BONES[i].clean() {
                assert_eq!(bone_item(id), Some(i));
                assert!(item_name(id).is_some());
            }
        }
        for boiler in 0..5 {
            let v = View {
                submitted: 173,
                boiler,
                pot: if boiler >= 2 { Some(5) } else { None },
                remaining: if boiler == 3 { 23 } else { 0 },
            };
            assert_eq!(View::decode(&v.encode()[1..]), Some(v));
        }
        for bad in [
            &[][..],
            &[0, 5, 255, 0],
            &[0, 2, 8, 0],
            &[0, 0, 1, 0],
            &[0, 3, 1, 0],
            &[0, 4, 1, 1],
        ] {
            assert!(View::decode(bad).is_none());
        }
    }
}
