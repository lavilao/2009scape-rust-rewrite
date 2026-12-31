//! Quest framework + the first five F2P quests, with real 2009 rewards.
//!
//! Design: every quest is a small dialogue state machine keyed by
//! `(npc_id, stage)`. Talking to an NPC finds the tree for the player's
//! current stage; options advance nodes, accept the quest, or complete it
//! when the item requirements are in the pack. Progress and quest points
//! live on the player save (persisted).
//!
//! Rewards verified against the 2009-era quest tables:
//! * Cook's Assistant — 1 QP, 300 Cooking XP
//! * Sheep Shearer — 1 QP, 150 Crafting XP, 60 coins
//! * Romeo & Juliet — 5 QP
//! * The Restless Ghost — 1 QP, 1125 Prayer XP
//! * Doric's Quest — 1 QP, 1307 Mining XP (15 Mining to mine the iron)
//! * Rune Mysteries — 1 QP, the Duke's air talisman
//! * Imp Catcher — 1 QP, 875 Magic XP, amulet of accuracy
//! * Goblin Diplomacy — 5 QP, 200 Crafting XP, a gold bar
//! * Witch's Potion — 1 QP, 325 Magic XP
//! * Ernest the Chicken — 4 QP, 300 coins
//! * Pirate's Treasure — 2 QP, the 450-coin treasure
//!
//! Batch 3 (#58) — the requirement-gated F2P classics, ids verified
//! against the real 530 cache definitions (scan_quest_npcs):
//! * Myths of the White Lands — 1 QP, the yeti's antique lamp (500 XP)
//! * Black Knights' Fortress — 3 QP, 2500 coins (12 QP to start)
//! * Vampire Slayer — 3 QP, 4825 Attack XP
//! * Shield of Arrav — 1 QP, 1200 coins from the museum
//! * Demon Slayer — 3 QP, Silverlight
//! * The Knight's Sword — 1 QP, 12725 Smithing XP (10 Mining)
//! * Prince Ali Rescue — 3 QP, 700 coins
//! * Dragon Slayer — 2 QP, 18650 Strength + 18650 Defence XP
//!   (33 QP to enter the Champions' Guild)
//!
//! The Blood Pact is deliberately not shipped: it is 2010 content
//! (Xenia and the Lumbridge Catacombs are absent from the rev-530
//! cache), so the Java 2009Scape does not have it either.

use rs2009_db::saves::Position;

/// Quest ids (wire rows in `OPCODE_QUEST_LIST`).
pub mod quest_id {
    pub const COOKS_ASSISTANT: u8 = 0;
    pub const SHEEP_SHEARER: u8 = 1;
    pub const ROMEO_AND_JULIET: u8 = 2;
    pub const THE_RESTLESS_GHOST: u8 = 3;
    pub const DORICS_QUEST: u8 = 4;
    pub const RUNE_MYSTERIES: u8 = 5;
    pub const IMP_CATCHER: u8 = 6;
    pub const GOBLIN_DIPLOMACY: u8 = 7;
    pub const WITCHS_POTION: u8 = 8;
    pub const ERNEST_THE_CHICKEN: u8 = 9;
    pub const PIRATES_TREASURE: u8 = 10;
    // batch 3 (#58)
    pub const MYTHS_OF_WHITE_LANDS: u8 = 11;
    pub const BLACK_KNIGHTS_FORTRESS: u8 = 12;
    pub const VAMPIRE_SLAYER: u8 = 13;
    pub const SHIELD_OF_ARRAV: u8 = 14;
    pub const DEMON_SLAYER: u8 = 15;
    pub const THE_KNIGHTS_SWORD: u8 = 16;
    pub const PRINCE_ALI_RESCUE: u8 = 17;
    pub const DRAGON_SLAYER: u8 = 18;
    pub const COUNT: usize = 19;

    // Stable save keys for gated travel. Add the quest rows when their
    // regional packages land. A missing stage never grants travel access.
    pub const THE_GRAND_TREE: u8 = 200;
    pub const TREE_GNOME_VILLAGE: u8 = 201;
    pub const ONE_SMALL_FAVOUR: u8 = 202;
    pub const CABIN_FEVER: u8 = 203;
    pub const PRIEST_IN_PERIL: u8 = 204;
    pub const REGICIDE: u8 = 205;
    pub const LUNAR_DIPLOMACY: u8 = 206;
    pub const THE_GOLEM: u8 = 207;
    pub const THE_TOURIST_TRAP: u8 = 208;
    pub const ICTHLARINS_LITTLE_HELPER: u8 = 209;
    pub const PLAGUE_CITY: u8 = 210;
    pub const WATCHTOWER: u8 = 211;
    pub const DESERT_TREASURE: u8 = 212;
}

/// Quest stage sentinels.
pub const STAGE_NOT_STARTED: u8 = 0;
pub const STAGE_COMPLETE: u8 = 100;

/// One quest definition.
pub struct QuestDef {
    pub id: u8,
    pub name: &'static str,
    pub points: u16,
    /// (skill id, xp) rewards granted on completion.
    pub rewards: &'static [(usize, u32)],
    /// Items handed over on completion: (item id, amount).
    pub hand_over: &'static [(u16, u32)],
    /// Items granted on acceptance (tools the NPC hands out).
    pub starter_items: &'static [(u16, u32)],
    /// Items granted as the completion reward (coins, gold bar...).
    pub reward_items: &'static [(u16, u32)],
    /// Quest points required to start (0 = none).
    pub req_qp: u16,
    /// (skill id, level) required to start (empty = none).
    pub req_skills: &'static [(usize, u32)],
}

/// The unmet requirement blocking a quest start, with the real numbers
/// (QP gates: Black Knights' Fortress 12, Dragon Slayer 33 — the
/// Champions' Guild; skill gates: 10 Mining for The Knight's Sword,
/// the blurite mining level).
pub fn requirement_failure(def: &QuestDef, quest_points: u16, levels: &[u8]) -> Option<String> {
    if def.req_qp > 0 && quest_points < def.req_qp {
        return Some(format!(
            "You need {} quest points to start this quest. (You have {}.)",
            def.req_qp, quest_points
        ));
    }
    for &(skill, level) in def.req_skills {
        if levels.get(skill).copied().unwrap_or(0) < level as u8 {
            return Some(format!(
                "You need a level of {} in {} to start this quest.",
                level,
                crate::SKILL_NAMES
                    .get(skill)
                    .copied()
                    .unwrap_or("the skill")
            ));
        }
    }
    None
}

/// Items an NPC hands over when the quest advances to a stage
/// (e.g. Sedridor's research package).
pub fn stage_grant(quest: u8, stage: u8) -> &'static [(u16, u32)] {
    match (quest, stage) {
        // Rune Mysteries: Sedridor hands the research package for Aubury,
        // Aubury hands back his research notes.
        (quest_id::RUNE_MYSTERIES, 2) => &[(290, 1)],
        (quest_id::RUNE_MYSTERIES, 3) => &[(291, 1)],
        // Vampire Slayer: Dr Harlow's stake (after the beer).
        (quest_id::VAMPIRE_SLAYER, 2) => &[(1549, 1)],
        // Demon Slayer: Sir Prysin assembles Silverlight from the keys.
        (quest_id::DEMON_SLAYER, 4) => &[(2402, 1)],
        // The Knight's Sword: the portrait, then Thurgo's blurite sword.
        (quest_id::THE_KNIGHTS_SWORD, 2) => &[(666, 1)],
        (quest_id::THE_KNIGHTS_SWORD, 3) => &[(667, 1)],
        // Prince Ali Rescue: Ned's wig and rope, then Keli's bone key.
        (quest_id::PRINCE_ALI_RESCUE, 4) => &[(2419, 1), (954, 1)],
        (quest_id::PRINCE_ALI_RESCUE, 6) => &[(605, 1)],
        // Dragon Slayer: the Duke's anti-dragon shield, the Oracle's and
        // Wormbrain's map parts.
        (quest_id::DRAGON_SLAYER, 2) => &[(1540, 1)],
        (quest_id::DRAGON_SLAYER, 3) => &[(1536, 1)],
        (quest_id::DRAGON_SLAYER, 5) => &[(1537, 1)],
        _ => &[],
    }
}

/// Items consumed when a quest advances to a stage (the real hand-ins
/// gating the mid-quest steps; the `Advance` option refuses without them).
pub fn stage_consume(quest: u8, stage: u8) -> &'static [(u16, u32)] {
    match (quest, stage) {
        // Black Knights' Fortress: the cabbage spoils the cauldron.
        (quest_id::BLACK_KNIGHTS_FORTRESS, 2) => &[(1965, 1)],
        // Vampire Slayer: Harlow's memory needs a beer.
        (quest_id::VAMPIRE_SLAYER, 2) => &[(1917, 1)],
        // Shield of Arrav: Baraek's information fee.
        (quest_id::SHIELD_OF_ARRAV, 2) => &[(995, 10)],
        // Demon Slayer: Traiborn's 25 bones for his key.
        (quest_id::DEMON_SLAYER, 2) => &[(526, 25)],
        // The Knight's Sword: blurite ore and two iron bars for the sword.
        (quest_id::THE_KNIGHTS_SWORD, 3) => &[(668, 1), (2351, 2)],
        // Prince Ali Rescue: wool + onions to Ned, 3 beers to Joe,
        // the rope on Keli, the disguise on the prince.
        (quest_id::PRINCE_ALI_RESCUE, 4) => &[(1737, 3), (1957, 2)],
        (quest_id::PRINCE_ALI_RESCUE, 5) => &[(1917, 3)],
        (quest_id::PRINCE_ALI_RESCUE, 6) => &[(954, 1)],
        (quest_id::PRINCE_ALI_RESCUE, 7) => &[(2419, 1), (1013, 1)],
        // Dragon Slayer: the Oracle's riddle items, Wormbrain's fee,
        // the ship, planks and 90 steel nails for the Lady Lumbridge.
        (quest_id::DRAGON_SLAYER, 3) => &[(1791, 1), (1907, 1), (301, 1), (950, 1)],
        (quest_id::DRAGON_SLAYER, 5) => &[(995, 10_000)],
        (quest_id::DRAGON_SLAYER, 6) => &[
            (995, 2000),
            (960, 3),
            (1539, 90),
            (1536, 1),
            (1535, 1),
            (1537, 1),
        ],
        _ => &[],
    }
}

/// Items granted when a quest's guard NPC is killed (the Dragon Slayer
/// map pieces): `(npc_id, quest, stage_when, stage_after, items, teleport)`
/// — the optional teleport fires after the kill (the ship ride back from
/// Crandor).
pub const QUEST_KILL_ADVANCE: &[(u16, u8, u8, u8, &[(u16, u32)], Option<Position>)] = &[
    // Count Draynor is destroyed once the stake is carried.
    (757, quest_id::VAMPIRE_SLAYER, 2, 3, &[], None),
    // Delrith is banished with Silverlight.
    (879, quest_id::DEMON_SLAYER, 4, 5, &[], None),
    // Melzar the Mad drops his map part.
    (753, quest_id::DRAGON_SLAYER, 3, 4, &[(1535, 1)], None),
    // Elvarg falls; the player sails home with the news.
    (
        742,
        quest_id::DRAGON_SLAYER,
        7,
        8,
        &[],
        Some(CRANDOR_RETURN),
    ),
];

/// The sailing step: advancing to this quest stage moves the player
/// (Klarense's voyage to Crandor).
pub fn stage_teleport(quest: u8, stage: u8) -> Option<Position> {
    match (quest, stage) {
        (quest_id::DRAGON_SLAYER, 7) => Some(CRANDOR_LANDING),
        _ => None,
    }
}

/// Where the Lady Lumbridge lands after Klarense fixes her up
/// (Crandor shore, tile verified walkable on the 530 collision map) —
/// and where Elvarg waits (the island's crater side).
pub const CRANDOR_LANDING: Position = Position {
    x: 2855,
    y: 3275,
    plane: 0,
};
/// The Port Sarim dock where the ship returns after the dragon falls
/// (walkable tile on the docks).
pub const CRANDOR_RETURN: Position = Position {
    x: 3033,
    y: 3214,
    plane: 0,
};
pub const ELVARG_SPAWN: Position = Position {
    x: 2852,
    y: 3268,
    plane: 0,
};

pub const QUESTS: [QuestDef; quest_id::COUNT] = [
    QuestDef {
        id: quest_id::COOKS_ASSISTANT,
        name: "Cook's Assistant",
        points: 1,
        rewards: &[(rs2009_protocol::packets::skill_id::COOKING, 300)],
        hand_over: &[(1944, 1), (1927, 1), (1933, 1)], // egg, milk, flour
        starter_items: &[(1925, 1), (1931, 1)],        // bucket, pot
        reward_items: &[],
        req_qp: 0,
        req_skills: &[],
    },
    QuestDef {
        id: quest_id::SHEEP_SHEARER,
        name: "Sheep Shearer",
        points: 1,
        rewards: &[(rs2009_protocol::packets::skill_id::CRAFTING, 150)],
        hand_over: &[(1757, 20)],    // balls of wool
        starter_items: &[(1735, 1)], // shears
        reward_items: &[],
        req_qp: 0,
        req_skills: &[],
    },
    QuestDef {
        id: quest_id::ROMEO_AND_JULIET,
        name: "Romeo & Juliet",
        points: 5,
        rewards: &[],
        hand_over: &[],
        starter_items: &[],
        reward_items: &[],
        req_qp: 0,
        req_skills: &[],
    },
    QuestDef {
        id: quest_id::THE_RESTLESS_GHOST,
        name: "The Restless Ghost",
        points: 1,
        rewards: &[(rs2009_protocol::packets::skill_id::PRAYER, 1125)],
        hand_over: &[(961, 1)], // the ghost's skull
        starter_items: &[],
        reward_items: &[],
        req_qp: 0,
        req_skills: &[],
    },
    QuestDef {
        id: quest_id::DORICS_QUEST,
        name: "Doric's Quest",
        points: 1,
        rewards: &[(rs2009_protocol::packets::skill_id::MINING, 1307)],
        hand_over: &[(434, 6), (436, 4), (440, 2)], // clay, copper, iron
        starter_items: &[],
        reward_items: &[],
        req_qp: 0,
        req_skills: &[],
    },
    QuestDef {
        id: quest_id::RUNE_MYSTERIES,
        name: "Rune Mysteries",
        points: 1,
        rewards: &[],
        hand_over: &[(290, 1), (291, 1)], // package + notes back to Sedridor
        starter_items: &[(1438, 1)],      // the Duke's air talisman
        reward_items: &[],
        req_qp: 0,
        req_skills: &[],
    },
    QuestDef {
        id: quest_id::IMP_CATCHER,
        name: "Imp Catcher",
        points: 1,
        rewards: &[(rs2009_protocol::packets::skill_id::MAGIC, 875)],
        hand_over: &[(1470, 1), (1472, 1), (1474, 1), (1476, 1)], // red, yellow, black, white beads
        starter_items: &[],
        reward_items: &[(1478, 1)], // amulet of accuracy
        req_qp: 0,
        req_skills: &[],
    },
    QuestDef {
        id: quest_id::GOBLIN_DIPLOMACY,
        name: "Goblin Diplomacy",
        points: 5,
        rewards: &[(rs2009_protocol::packets::skill_id::CRAFTING, 200)],
        hand_over: &[(286, 1), (287, 1), (9054, 1)], // orange, blue, red goblin mail
        starter_items: &[],
        reward_items: &[(2357, 1)], // gold bar
        req_qp: 0,
        req_skills: &[],
    },
    QuestDef {
        id: quest_id::WITCHS_POTION,
        name: "Witch's Potion",
        points: 1,
        rewards: &[(rs2009_protocol::packets::skill_id::MAGIC, 325)],
        hand_over: &[(1957, 1), (300, 1), (221, 1), (2146, 1)], // onion, rat's tail, eye of newt, burnt meat
        starter_items: &[],
        reward_items: &[],
        req_qp: 0,
        req_skills: &[],
    },
    QuestDef {
        id: quest_id::ERNEST_THE_CHICKEN,
        name: "Ernest the Chicken",
        points: 4,
        rewards: &[],
        hand_over: &[(276, 1), (271, 1), (277, 1)], // rubber tube, pressure gauge, oil can
        starter_items: &[],
        reward_items: &[(995, 300)],
        req_qp: 0,
        req_skills: &[],
    },
    QuestDef {
        id: quest_id::PIRATES_TREASURE,
        name: "Pirate's Treasure",
        points: 2,
        rewards: &[],
        hand_over: &[(431, 1)],                // Karamjan rum
        starter_items: &[(952, 1), (4277, 1)], // spade + the treasure map
        reward_items: &[(995, 450)],
        req_qp: 0,
        req_skills: &[],
    },
    // ---- batch 3 (#58) ----------------------------------------------------------
    QuestDef {
        id: quest_id::MYTHS_OF_WHITE_LANDS,
        name: "Myths of the White Lands",
        points: 1,
        rewards: &[], // the antique lamp is the reward (rub for XP)
        hand_over: &[],
        starter_items: &[],
        reward_items: &[],
        req_qp: 0,
        req_skills: &[],
    },
    QuestDef {
        id: quest_id::BLACK_KNIGHTS_FORTRESS,
        name: "Black Knights' Fortress",
        points: 3,
        rewards: &[],
        hand_over: &[],
        starter_items: &[],
        reward_items: &[(995, 2500)],
        req_qp: 12,
        req_skills: &[],
    },
    QuestDef {
        id: quest_id::VAMPIRE_SLAYER,
        name: "Vampire Slayer",
        points: 3,
        rewards: &[(rs2009_protocol::packets::skill_id::ATTACK, 4825)],
        hand_over: &[(1549, 1)], // the stake is spent on the vampire
        starter_items: &[],
        reward_items: &[],
        req_qp: 0,
        req_skills: &[],
    },
    QuestDef {
        id: quest_id::SHIELD_OF_ARRAV,
        name: "Shield of Arrav",
        points: 1,
        rewards: &[],
        hand_over: &[(763, 1)], // the broken shield half
        starter_items: &[],
        reward_items: &[(995, 1200)],
        req_qp: 0,
        req_skills: &[],
    },
    QuestDef {
        id: quest_id::DEMON_SLAYER,
        name: "Demon Slayer",
        points: 3,
        rewards: &[],
        hand_over: &[],
        starter_items: &[],
        reward_items: &[], // Silverlight is handed by Sir Prysin (kept)
        req_qp: 0,
        req_skills: &[],
    },
    QuestDef {
        id: quest_id::THE_KNIGHTS_SWORD,
        name: "The Knight's Sword",
        points: 1,
        rewards: &[(rs2009_protocol::packets::skill_id::SMITHING, 12725)],
        hand_over: &[(667, 1)], // the blurite sword, delivered
        starter_items: &[],
        reward_items: &[],
        req_qp: 0,
        req_skills: &[(rs2009_protocol::packets::skill_id::MINING, 10)],
    },
    QuestDef {
        id: quest_id::PRINCE_ALI_RESCUE,
        name: "Prince Ali Rescue",
        points: 3,
        rewards: &[],
        hand_over: &[],
        starter_items: &[],
        reward_items: &[(995, 700)],
        req_qp: 0,
        req_skills: &[],
    },
    QuestDef {
        id: quest_id::DRAGON_SLAYER,
        name: "Dragon Slayer",
        points: 2,
        rewards: &[
            (rs2009_protocol::packets::skill_id::STRENGTH, 18650),
            (rs2009_protocol::packets::skill_id::DEFENCE, 18650),
        ],
        hand_over: &[],
        starter_items: &[],
        reward_items: &[],
        req_qp: 33, // the Champions' Guild door
        req_skills: &[],
    },
];

pub fn quest_def(id: u8) -> Option<&'static QuestDef> {
    QUESTS.iter().find(|q| q.id == id)
}

// ---- dialogue trees ---------------------------------------------------------

/// Where an option leads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// Show another node of the same tree.
    Node(u8),
    /// Close the dialogue.
    End,
    /// Accept the quest (stage → 1) and close.
    Accept,
    /// Try to complete the quest (checks items); close either way.
    Complete,
    /// Move the quest to a stage (multi-NPC chains) and close.
    Advance(u8),
    /// Open the NPC's shop.
    Shop,
    /// Special: the sheep-shearing hint.
    Shear,
    /// Special: teleport the player to the Rune Essence mine (#59 —
    /// Sedridor/Aubury after Rune Mysteries).
    EssenceMine,
    /// Special: Aggie brews a dye from her real ingredients (#109):
    /// 0 red, 1 yellow, 2 blue.
    AggieDye(u8),
    /// Special: Aggie's fine for calling her a witch (#109).
    AggieFine,
}

/// One dialogue node: a speaker line plus up to four options.
pub struct Node {
    pub line: &'static str,
    /// (label, target) pairs; empty = "Click here to continue".
    pub options: &'static [(&'static str, Target)],
}

/// A dialogue tree for one (npc, stage) pair.
pub struct Tree {
    pub nodes: &'static [Node],
    pub entry: u8,
}

impl Tree {
    pub fn node(&self, id: u8) -> Option<&'static Node> {
        self.nodes.get(id as usize)
    }
}

// ---- Cook's Assistant (Cook 278) ---------------------------------------------

const COOK_INTRO: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "What am I to do? The Duke's birthday and I've lost the ingredients for his cake!",
            options: &[
                ("What's wrong?", Target::Node(1)),
                ("Sorry, I'm too busy.", Target::End),
            ],
        },
        Node {
            line: "I need a bucket of milk, an egg and a pot of flour. Could you get them for me?",
            options: &[
                ("I'll get them for you.", Target::Node(2)),
                ("No, I'm too busy.", Target::End),
            ],
        },
        Node {
            line: "Oh thank you! Here, take this bucket and pot. The cow field and chicken pen are east, the mill is north.",
            options: &[("I'm on my way.", Target::Accept)],
        },
    ],
};

const COOK_PROGRESS: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "Do you have my milk, egg and flour yet?",
        options: &[("Here you go.", Target::Complete)],
    }],
};

const COOK_DONE: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "Thanks to you the Duke had his birthday cake. The kitchen is yours whenever you need it!",
        options: &[("Glad to help.", Target::End)],
    }],
};

// ---- Sheep Shearer (Fred the Farmer 758) -------------------------------------

const FRED_INTRO: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "What are you doing on my land? You're not one of those sheep-stealers, are you?",
            options: &[
                ("I'm looking for a quest.", Target::Node(1)),
                ("I'm lost.", Target::End),
            ],
        },
        Node {
            line: "A quest? I suppose you could help me. Bring me 20 balls of wool and I'll pay you. Take my shears.",
            options: &[
                ("I'll do it.", Target::Accept),
                ("Not for you.", Target::End),
            ],
        },
    ],
};

const FRED_PROGRESS: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "How are you getting on with my wool?",
            options: &[
                ("Here's the wool.", Target::Complete),
                ("How do I get wool?", Target::Node(1)),
            ],
        },
        Node {
            line:
                "Shear the sheep around the pen with the shears I gave you, then bring me the wool.",
            options: &[("I'll get shearing.", Target::End)],
        },
    ],
};

const FRED_DONE: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line:
            "That wool will fetch a fine price at the market. You're welcome on my land any time.",
        options: &[("See you around.", Target::End)],
    }],
};

// ---- Romeo & Juliet (Romeo 639, Juliet 637, Father Lawrence 640) --------------

const ROMEO_INTRO: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "Juliet... my dear Juliet... she has been taken from me! Have you seen her?",
            options: &[
                ("Yes, I've seen her.", Target::Node(1)),
                ("Who is Juliet?", Target::Node(2)),
            ],
        },
        Node {
            line: "Then please, tell her I still love her! She lives in the big house west of the castle.",
            options: &[("I'll talk to her.", Target::Accept)],
        },
        Node {
            line: "Juliet, daughter of the Capulets, my one true love! Her father has locked her away.",
            options: &[("I will find her.", Target::Accept)],
        },
    ],
};

const ROMEO_STAGE1: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "Did you talk to Juliet? What did she say? Oh, speak with Father Lawrence too — he has helped us before.",
        options: &[("I'm working on it.", Target::End)],
    }],
};

// (Romeo repeats his plea until the chain reaches stage 4.)

const ROMEO_STAGE3: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "The potion! Did Juliet drink it? We will be together at last!",
            options: &[("She drank it. It's done.", Target::Node(1))],
        },
        Node {
            line: "At last! My Juliet! Thank you, friend, you have given me back my life!",
            options: &[("Congratulations.", Target::Complete)],
        },
    ],
};

const ROMEO_DONE: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "Juliet and I are together again. I owe you everything!",
        options: &[("Happy endings.", Target::End)],
    }],
};

const JULIET_STAGE1: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "Have you seen Romeo? He is my one true love, but our families are at war.",
            options: &[
                ("Romeo still loves you.", Target::Node(1)),
                ("Get over him.", Target::End),
            ],
        },
        Node {
            line: "Oh happy day! Please tell Father Lawrence I need him — he knows our plight. Then tell Romeo.",
            options: &[("I'll speak with them.", Target::Node(2)),
            ],
        },
        Node {
            line: "Thank you kind friend. With the Father's help we may yet be together.",
            options: &[("Farewell.", Target::Advance(2))],
        },
    ],
};

const JULIET_STAGE3: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "Father Lawrence gave you the potion? Then I shall drink it and sleep, so we can be together!",
            options: &[("Drink it, then.", Target::Node(1))],
        },
        Node {
            line: "*Juliet drinks the potion* ...I feel... sleepy... tell Romeo to come to me...",
            options: &[("Sleep well.", Target::Node(2))],
        },
        Node {
            line: "Zzz...",
            options: &[("(She is asleep. Go tell Romeo.)", Target::Advance(4))],
        },
    ],
};

const JULIET_DONE: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "Romeo and I are together at last. Thank you, friend!",
        options: &[("Farewell.", Target::End)],
    }],
};

const FATHER_LAWRENCE_STAGE2: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "Ah, young love. Romeo and Juliet... I have watched them for years, poor children.",
            options: &[
                ("Can you help them?", Target::Node(1)),
            ],
        },
        Node {
            line: "Take this cadava potion to Juliet. It will make her sleep, so her father will believe her dead. Then Romeo can claim her.",
            options: &[("I'll take it to her.", Target::Advance(3))],
        },
    ],
};

const FATHER_LAWRENCE_DONE: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "The young lovers are reunited. Love always finds a way.",
        options: &[("Good on you.", Target::End)],
    }],
};

// ---- The Restless Ghost (Father Aereck 456, Ghost 457) -------------------------

const AERECK_INTRO: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "Hello friend. What brings you to this holy place?",
            options: &[
                ("You look worried.", Target::Node(1)),
                ("Nothing.", Target::End),
            ],
        },
        Node {
            line: "A ghost haunts the graveyard south of the church, restlessly. Speak to it — perhaps you can put it to rest.",
            options: &[
                ("I'll talk to it.", Target::Accept),
                ("Ghosts? No thanks.", Target::End),
            ],
        },
    ],
};

const AERECK_PROGRESS: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "The graveyard lies south of the church. The poor soul cannot rest — help it find peace.",
        options: &[("I'm on it.", Target::End)],
    }],
};

const AERECK_DONE: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "Thank you for freeing that poor soul. Saradomin be with you.",
        options: &[("Farewell.", Target::End)],
    }],
};

const GHOST_STAGE1: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "Woooo... I am doomed to wander these graves... my rest is disturbed...",
            options: &[
                ("What disturbs your rest?", Target::Node(1)),
                ("Rest in peace.", Target::End),
            ],
        },
        Node {
            line: "My bones lie in an unmarked grave... I cannot find my skull... find it and bury it, so I may rest...",
            options: &[
                ("Where is your skull?", Target::Node(2)),
                ("I have your skull.", Target::Complete),
                ("I will look for it.", Target::End),
            ],
        },
        Node {
            line: "It was stolen by a warlock... but it fell in the graveyard... look east of the coffins...",
            options: &[("I'll find it.", Target::End)],
        },
    ],
};

const GHOST_DONE: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "(The grave is quiet now. The ghost has found its rest.)",
        options: &[("Peace at last.", Target::End)],
    }],
};

// ---- Doric's Quest (Doric 284) --------------------------------------------------

const DORIC_INTRO: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "Hello traveller! You may use my anvils if you like, but I need a favour first.",
            options: &[
                ("What do you need?", Target::Node(1)),
                ("Not interested.", Target::End),
            ],
        },
        Node {
            line: "I need 6 clay, 4 copper ore and 2 iron ore. You'll need a pickaxe and 15 Mining for the iron.",
            options: &[
                ("I'll get your ores.", Target::Accept),
                ("Too much work.", Target::End),
            ],
        },
    ],
};

const DORIC_PROGRESS: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "Do you have my 6 clay, 4 copper and 2 iron ore?",
            options: &[
                ("Here you are.", Target::Complete),
                ("Where do I mine?", Target::Node(1)),
            ],
        },
        Node {
            line: "Clay and copper are in the mine south-east of here. Iron you'll find there too, if you can mine it.",
            options: &[("I'll get mining.", Target::End)],
        },
    ],
};

const DORIC_DONE: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "My anvils are yours to use, friend. Happy smithing!",
        options: &[("Thanks.", Target::End)],
    }],
};

// ---- Rune Mysteries (Duke Horacio 741, Sedridor 300, Aubury 553) -------------

const DUKE_INTRO: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "Ah, hello. I'm the Duke of Lumbridge. I have a task for an adventurer — a matter of secret magical research.",
            options: &[
                ("What is it?", Target::Node(1)),
                ("Not today, Your Grace.", Target::End),
            ],
        },
        Node {
            line: "While cleaning the library we found a strange talisman. The wizards' order wants it studied. Will you take it to Sedridor, the head wizard? He is camped to the south, by the swamps.",
            options: &[
                ("I'll take it to him.", Target::Accept),
                ("Too far a walk.", Target::End),
            ],
        },
    ],
};

const DUKE_DONE: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "The wizards tell me you delivered the talisman. Splendid work — the secrets of runestones are safe with them.",
        options: &[("Anything for the Duke.", Target::End)],
    }],
};

const SEDRIDOR_STAGE1: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "That talisman! It is a key to the runecrafting altars. Take this research package to my colleague Aubury in Varrock... he keeps a stall here in the swamp while he studies.",
            options: &[
                ("Give him the package.", Target::Node(1)),
                ("Tell me about runecrafting.", Target::Node(2)),
            ],
        },
        Node {
            line: "Aubury runs the rune stall just east of here. Ask him about my research — he will know what to send back.",
            options: &[("On my way.", Target::Advance(2))],
        },
        Node {
            line: "Runestones grow on no tree, adventurer. They are crafted at hidden altars — but that knowledge is the very thing we research.",
            options: &[("I'll deliver the package.", Target::Node(1))],
        },
    ],
};

const AUBURY_STAGE2: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "Ah, Sedridor's package! Let me look... yes, yes. Here — take these research notes back to him. Tell him the findings are... surprising.",
            options: &[("I'll take the notes.", Target::Advance(3))],
        },
    ],
};

const SEDRIDOR_STAGE3: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "You're back! Do you have Aubury's notes?",
            options: &[
                ("Here they are.", Target::Complete),
                ("What will you do now?", Target::Node(1)),
            ],
        },
        Node {
            line: "With the talisman and these notes, we can find the air altar. Runecrafting may return to the world! Hand me the notes, won't you?",
            options: &[("Here they are.", Target::Complete)],
        },
    ],
};

const WIZARD_DONE: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "The research continues, thanks to you. One day I will show you the altars myself.",
        options: &[("I'll be back.", Target::End)],
    }],
};

// After Rune Mysteries: Sedridor teleports you to the Rune Essence mine
// (the same service the real head wizard offers from stage 3 onwards).
const SEDRIDOR_RC_DONE: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "The talisman's secret is safe with us, adventurer. Shall I cast the essence teleport for you?",
            options: &[
                (
                    "Yes — send me to the Rune Essence mine.",
                    Target::EssenceMine,
                ),
                ("I'll be back.", Target::End),
            ],
        },
    ],
};

// ---- Imp Catcher (Wizard Mizgog 706) -------------------------------------------

const MIZGOG_INTRO: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "Help! Help! Those wretched imps have broken into my study and stolen my four magical beads!",
            options: &[
                ("Which beads?", Target::Node(1)),
                ("Sounds like your problem.", Target::End),
            ],
        },
        Node {
            line: "A red, a yellow, a black and a white bead — my summoning focus! The imps scattered them and carry them around the town. Kill imps until you find all four?",
            options: &[
                ("I'll get your beads.", Target::Accept),
                ("I'm no imp hunter.", Target::End),
            ],
        },
    ],
};

const MIZGOG_PROGRESS: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "Do you have my beads? A red, a yellow, a black and a white one?",
            options: &[
                ("Yes, here they are.", Target::Complete),
                ("Where are the imps?", Target::Node(1)),
            ],
        },
        Node {
            line: "Imps sneak about the church and the road south. They teleport when scared, but they always carry their stolen trinkets.",
            options: &[("I'll hunt them.", Target::End)],
        },
    ],
};

const MIZGOG_DONE: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "My beads! My focus is whole again. Take this amulet — a small token of a wizard's gratitude.",
        options: &[("Pleasure doing business.", Target::End)],
    }],
};

// ---- Goblin Diplomacy (Generals 3391/3392, Aggie the witch 922) ----------------

const WARTFACE_INTRO: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "(General Wartface bellows) GREEN is the colour of the goblin people! That Bentnoze fool wants... ugh. Who are you, human?",
            options: &[
                ("What is this argument?", Target::Node(1)),
                ("Just passing by.", Target::End),
            ],
        },
        Node {
            line: "The village can't decide what colour our armour should be! Bring us brown... no, bring ORANGE armour, BLUE armour and RED armour, and we shall settle it. Aggie the witch dyes things in the swamp.",
            options: &[
                ("I'll sort out your armour.", Target::Accept),
                ("Goblin fashion is not my business.", Target::End),
            ],
        },
    ],
};

const BENTNOZE_INTRO: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "(General Bentnoze scowls) No human decides goblin colours! But... Wartface is right that we argue too much. Bring the armours and we shall see.",
            options: &[
                ("What armours?", Target::Node(1)),
                ("Goodbye.", Target::End),
            ],
        },
        Node {
            line: "Orange, blue and red goblin mail! Goblins wear mail — you can take it from the little ones, if you're strong enough. Aggie the witch dyes mail in the swamp.",
            options: &[
                ("I'll bring the mail.", Target::Accept),
                ("Find another courier.", Target::End),
            ],
        },
    ],
};

const GENERALS_PROGRESS: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "You have the three dyed goblin mail? ORANGE, BLUE and RED?",
            options: &[
                ("Here, choose your colour!", Target::Complete),
                ("How do I dye the mail?", Target::Node(1)),
            ],
        },
        Node {
            line: "Take goblin mail from the goblins, buy dye from Aggie in the swamp, and rub the dye on the mail. Even a human can manage that!",
            options: &[("Working on it.", Target::End)],
        },
    ],
};

const GENERALS_DONE: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "The village has its colours — even if the Generals still argue about them. Have this gold bar for your trouble.",
        options: &[("Happy to help.", Target::End)],
    }],
};

/// Aggie's real dye dialogue (upstream `AggieDialogue.java`): she brews
/// red, yellow and blue dye from the ingredients the player brings.
const AGGIE_TREE: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "What can I help you with?",
            options: &[
                ("What could you make for me?", Target::Node(1)),
                ("Cool, do you turn people into frogs?", Target::Node(2)),
                ("You mad old witch, you can't help me.", Target::Node(3)),
                ("Can you make dyes for me please?", Target::Node(4)),
            ],
        },
        Node {
            line: "I mostly make what I find pretty. I sometimes make dye for the women's clothes to brighten the place up. I can make red, yellow and blue dyes. If you'd like some, just bring me the appropriate ingredients.",
            options: &[("Okay, thanks.", Target::End)],
        },
        Node {
            line: "Oh, not for years, but if you meet a talking chicken, you have probably met the professor in the manor north of here. A few years ago it was flying fish. That machine is a menace.",
            options: &[("Interesting.", Target::End)],
        },
        Node {
            line: "Oh, you like to call a witch names do you?",
            options: &[
                ("Please don't turn me into a frog!", Target::AggieFine),
                ("I'll be going.", Target::End),
            ],
        },
        Node {
            line: "What sort of dye would you like? Red, yellow or blue?",
            options: &[
                ("What do you need to make a red dye?", Target::Node(5)),
                ("What do you need to make yellow dye?", Target::Node(6)),
                ("What do you need to make blue dye?", Target::Node(7)),
            ],
        },
        Node {
            line: "3 lots of redberries and 5 coins to you.",
            options: &[("Okay, make me some red dye please.", Target::AggieDye(0))],
        },
        Node {
            line: "Yellow is a strange colour to get, comes from onion skins. I need 2 onions and 5 coins to make yellow dye.",
            options: &[("Okay, make me some yellow dye please.", Target::AggieDye(1))],
        },
        Node {
            line: "2 woad leaves and 5 coins to you.",
            options: &[("Okay, make me some blue dye please.", Target::AggieDye(2))],
        },
    ],
};

// ---- Witch's Potion (Hetty 307) --------------------------------------------------

const HETTY_INTRO: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "Hello, deary. I'm Hetty. I'm brewing a potion to unlock your hidden magical depths. Interested?",
            options: &[
                ("Yes! What's in it?", Target::Node(1)),
                ("Not today.", Target::End),
            ],
        },
        Node {
            line: "It needs four things: an onion, a rat's tail, a burnt piece of meat and an eye of newt. Bring them all to my cauldron.",
            options: &[
                ("I'll bring them.", Target::Accept),
                ("Ugh, no.", Target::End),
            ],
        },
    ],
};

const HETTY_PROGRESS: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "Do you have my ingredients? An onion, a rat's tail, burnt meat and an eye of newt.",
            options: &[
                ("Here they are.", Target::Complete),
                ("Where do I find them?", Target::Node(1)),
            ],
        },
        Node {
            line: "Onions grow at the farm, rats run about the castle, meat burns on a campfire — kill a cow and cook it badly — and the general store sells eyes of newt.",
            options: &[("I'll gather them.", Target::End)],
        },
    ],
};

const HETTY_DONE: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "Drink deep, deary! You'll be throwing fireballs before you know it.",
        options: &[("Farewell, Hetty.", Target::End)],
    }],
};

// ---- Ernest the Chicken (Veronica 285, Professor Oddenstein 286, Ernest 287) ----

const VERONICA_INTRO: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "Can you help me? I was chatting to Ernest and he went into that old manor house. That was an hour ago — and the house looks... haunted!",
            options: &[
                ("I'll look for him.", Target::Node(1)),
                ("Too spooky for me.", Target::End),
            ],
        },
        Node {
            line: "Thank you! Talk to Professor Oddenstein inside — he was tinkering with that machine of his when Ernest arrived.",
            options: &[("Consider it done.", Target::Accept)],
        },
    ],
};

const VERONICA_PROGRESS: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "Ernest is still in there! The Professor says the machine broke — you'll have to help fix it.",
        options: &[("I'm on it.", Target::End)],
    }],
};

const VERONICA_DONE: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "Ernest! You found him! Oh, thank you, kind adventurer!",
        options: &[("All in a day's work.", Target::End)],
    }],
};

const ODDENSTEIN_STAGE1: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "Ah, visitors! My transmutation machine has broken down — and young Ernest got caught in the malfunction. He is... currently a chicken.",
            options: &[
                ("How do I fix it?", Target::Node(1)),
                ("A chicken?!", Target::Node(1)),
            ],
        },
        Node {
            line: "I need three parts: a rubber tube, a pressure gauge and an oil can. They are scattered around the swamp grounds. Bring them and I'll have Ernest human again in a jiffy.",
            options: &[
                ("I'll find the parts.", Target::End),
                ("I have the parts.", Target::Complete),
            ],
        },
    ],
};

const ODDENSTEIN_DONE: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "The machine hums beautifully! Ernest is back to his old self — Veronica can stop fretting.",
        options: &[("Glad to help science.", Target::End)],
    }],
};

const ERNEST_DONE: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "Thank goodness! Being a chicken was rather undignified. Veronica must be worried sick — do give her my regards!",
        options: &[("Will do.", Target::End)],
    }],
};

// ---- Pirate's Treasure (Redbeard Frank 375) --------------------------------------

const FRANK_INTRO: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "Arr, matey! I be Redbeard Frank. The crew of a fine pirate ship knows where buried treasure lies... if ye fetch me a bottle of Karamjan rum.",
            options: &[
                ("Where do I get rum?", Target::Node(1)),
                ("I don't run errands for pirates.", Target::End),
            ],
        },
        Node {
            line: "The pirates camp by the river east of here, and they never share their rum willingly... Here, take my spade and this map — the treasure is buried under the great oak by the farm.",
            options: &[
                ("I'll get your rum.", Target::Accept),
                ("I only bury things. Not dig.", Target::End),
            ],
        },
    ],
};

const FRANK_PROGRESS: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "Arr, where's me rum? Ye can't trade with pirates without it!",
            options: &[
                ("Here's your bottle.", Target::Complete),
                ("Where are the pirates?", Target::Node(1)),
            ],
        },
        Node {
            line: "The crew drinks by the river to the east. They're a rough lot — but their rum is the real thing.",
            options: &[("I'll go 'negotiate'.", Target::End)],
        },
    ],
};

const FRANK_DONE: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "Yarr! Ye dug up me old crew's treasure — fair earnings, friend o' mine. Spend it on somethin' salty!",
        options: &[("Thanks, Frank.", Target::End)],
    }],
};

// ---- Myths of the White Lands (Explorer Jack 7969, snow imp, yeti) -----------

const JACK_INTRO: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "Explorer Jack, at your service! Word is there's riches beyond counting up in the Land of Snow, past Ice Mountain.",
            options: &[
                ("What kind of riches?", Target::Node(1)),
                ("Too cold for me.", Target::End),
            ],
        },
        Node {
            line: "That's the mystery! The snow imps that wander the mountain top know where a great yeti keeps his hoard. Find proof of the hoard and I'll make it worth your while!",
            options: &[
                ("I'll find it.", Target::Accept),
                ("Find it yourself.", Target::End),
            ],
        },
    ],
};

const JACK_MID: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "The imps camp at the top of Ice Mountain, north-west of here. Mind the yeti — they say he's the size of a house!",
        options: &[("I'm on my way.", Target::End)],
    }],
};

const SNOW_IMP: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "Brrr! A human! On our mountain! What d'you want, eh? The yeti's shiny? He guards it fierce, he does!",
            options: &[
                ("I want to see the hoard.", Target::Node(1)),
                ("Just passing through.", Target::End),
            ],
        },
        Node {
            line: "Hmph! The big furball guards an old lamp what the imps gave him. Tell him the imps sent you — maybe he won't eat you!",
            options: &[("I'll go talk to him.", Target::End)],
        },
    ],
};

const YETI: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "RAAAWR! ... You small. Not food. The imps say you want the old glowy lamp. Fine — it not even good for eating. Take it and go!",
        options: &[("Thank you, big fella.", Target::Advance(2))],
    }],
};

const JACK_DONE: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "The yeti's own lamp! Splendid — proof of the Land of Snow itself! Keep it, adventurer; rub it and see what the imps magic'd inside!",
        options: &[("An antique lamp! Nice.", Target::Complete)],
    }],
};

// ---- Black Knights' Fortress (Sir Amik Varze 608, the witch 611) -------------

const AMIK_INTRO: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "Greetings, adventurer. The Black Knights up at their fortress have been shipping in supplies for weeks. Falador fears a new weapon.",
            options: &[
                ("What kind of weapon?", Target::Node(1)),
                ("Not my problem.", Target::End),
            ],
        },
        Node {
            line: "That's what I need you to find out! Infiltrate the fortress, learn their secret — and spoil it. The witch brews something in the cauldron room. I'm counting on you.",
            options: &[
                ("I'll do it.", Target::Accept),
                ("I'm no spy.", Target::End),
            ],
        },
    ],
};

const AMIK_MID: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "The fortress sits on the mountain north-east of here. The witch's cauldron is deep inside — bring back proof of the plot!",
        options: &[("I'm working on it.", Target::End)],
    }],
};

const BKF_WITCH: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "Eh? You're not one of my knights! This cauldron is the secret weapon, it is — an invincibility potion for the whole Black Knight army!",
            options: &[
                ("(Drop a cabbage into the cauldron.)", Target::Advance(2)),
                ("Nice cauldron.", Target::End),
            ],
        },
    ],
};

const BKF_WITCH_DONE: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "My potion! Ruined! Cabbage in the cauldron — I HATE cabbage! The masters will have my head!",
        options: &[("Mission accomplished.", Target::End)],
    }],
};

const AMIK_DONE: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "The witch's invincibility potion, spoiled by a cabbage?! Ha! Falador owes you, adventurer. Take this reward from the treasury.",
        options: &[("Glad to help.", Target::Complete)],
    }],
};

// ---- Vampire Slayer (Morgan 755, Dr Harlow 756, Count Draynor 757) ------------

const MORGAN_INTRO: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "Please, adventurer — help us! A vampire has taken up residence in the manor north-east of the village. My wife is sick with fear!",
            options: &[
                ("What can I do?", Target::Node(1)),
                ("Vampires? Goodbye.", Target::End),
            ],
        },
        Node {
            line: "Seek out Dr Harlow at the Blue Moon Inn in Varrock. He spent his life hunting the undead — if anyone knows how to kill a vampire, it's him.",
            options: &[
                ("I'll find him.", Target::Accept),
                ("Find him yourself.", Target::End),
            ],
        },
    ],
};

const MORGAN_MID: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "Dr Harlow drinks at the Blue Moon Inn in Varrock. And... the vampire sleeps in the manor basement by day. Be careful.",
        options: &[("I'm on it.", Target::End)],
    }],
};

const HARLOW_STAGE1: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "A vampire, eh? I could tell you how to deal with it... but my throat's awfully dry. Buy me a beer and my memory might return.",
            options: &[
                ("Here's a beer.", Target::Advance(2)),
                ("Goodbye, drunkard.", Target::End),
            ],
        },
    ],
};

const HARLOW_MID: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "A stake through the heart — that's the way. Take this one; I kept it from my hunting days. Garlic weakens them, too. Now leave an old man to his beer!",
        options: &[("Thanks, Harlow.", Target::End)],
    }],
};

const MORGAN_STAKE: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "Is it true? Do you carry a stake? The vampire must be destroyed — plunge it through his heart in the manor basement!",
        options: &[("I will end this.", Target::End)],
    }],
};

const MORGAN_DONE: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "The vampire is destroyed! You've saved our village, adventurer. We will never forget you!",
        options: &[("All in a day's work.", Target::Complete)],
    }],
};

// ---- Shield of Arrav (Reldo 2660, Baraek 547, Straven 644, Curator 646) ------

const RELDO_INTRO: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "The Shield of Arrav! Yes, I've read the old chronicles. Arrav's shield was split in two after the great battle with the zombie horde — half is lost, and gangs stole the other.",
            options: &[
                ("Which gangs?", Target::Node(1)),
                ("Boring. Goodbye.", Target::End),
            ],
        },
        Node {
            line: "The Phoenix Gang and the Black Arm Gang — both operate out of Varrock. Baraek in the square sells information... for a price. Find the shield half and the museum will pay handsomely!",
            options: &[
                ("I'll find it.", Target::Accept),
                ("Not my kind of work.", Target::End),
            ],
        },
    ],
};

const RELDO_MID: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "Talk to Baraek in the square — 10 coins buys his tongue. Then try the Phoenix Gang's Straven; his lot warred with the Black Arms over the shield for years.",
        options: &[("I'm on it.", Target::End)],
    }],
};

const BARAEK_STAGE1: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "The Phoenix Gang? Ha! You're asking the wrong man... though for 10 coins my memory might improve.",
            options: &[
                ("Here's 10 coins.", Target::Advance(2)),
                ("Goodbye, extortionist.", Target::End),
            ],
        },
    ],
};

const BARAEK_AFTER: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "I told you all I know! The Phoenix Gang's hideout is in the south-east of the city. Now scram before people see us talking.",
        options: &[("Fine, fine.", Target::End)],
    }],
};

const STRAVEN_STAGE2: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "Keep walking, stranger. This is Phoenix business... unless you're here about the shield. The Black Arms keep a half in their hideout, north of here.",
            options: &[
                ("I'll retrieve the half.", Target::End),
                ("I know nothing.", Target::End),
            ],
        },
    ],
};

const CURATOR_STAGE2: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "Is that... a half of the Shield of Arrav?! The museum has sought it for decades! Hand it over and the bounty is yours — 1200 coins!",
            options: &[
                ("Here is the shield half.", Target::Complete),
                ("I'll think about it.", Target::End),
            ],
        },
    ],
};

const RELDO_DONE: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "So the museum finally has Arrav's shield! The chronicles will remember your name, adventurer.",
        options: &[("Happy to help.", Target::End)],
    }],
};

// ---- Demon Slayer (Aris 882, Prysin 883, Rovin 884, Traiborn 881, Delrith) ---

const ARIS_INTRO: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "Come closer, child... I see a dark destiny about you. The demon Delrith returns to this world — he was banished 150 years ago, but the stone circle's magic stirs again!",
            options: &[
                ("How can he be stopped?", Target::Node(1)),
                ("Nice tent.", Target::End),
            ],
        },
        Node {
            line: "Only the enchanted sword Silverlight can harm him. It rests with Sir Prysin in the palace. Gather three keys, and hurry — Varrock itself hangs in the balance!",
            options: &[
                ("I'll find the keys.", Target::Accept),
                ("I'm no demon slayer.", Target::End),
            ],
        },
    ],
};

const PRYSIN_STAGE1: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "Silverlight? Yes, my great-grandfather Wally banished Delrith with it. I keep it locked in a case... but the keys! Captain Rovin holds one, wizard Traiborn has another, and the third is lost with the case.",
        options: &[("I'll find the keys.", Target::End)],
    }],
};

const TRAIBORN_STAGE1: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "Keys? I had a key once... or was it a teacup? Such a nice teacup. Bring me 25 bones and I'll surely remember where I put it.",
            options: &[
                ("Here are 25 bones.", Target::Advance(2)),
                ("I'll come back later.", Target::End),
            ],
        },
    ],
};

const TRAIBORN_AFTER: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "Bones, yes, lovely bones! The key, the key... here it is! Take it before I forget again. Now, about that teacup...",
        options: &[("Thank you, wizard.", Target::End)],
    }],
};

const ROVIN_STAGE2: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "Prysin's key? He lost it and blamed me for years! I keep the spare in my armoury, and frankly I'm tired of hearing about it. Take it — and stay sharp out there.",
        options: &[("Thank you, Captain.", Target::Advance(3))],
    }],
};

const PRYSIN_STAGE3: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "Both keys?! Then the case can open at last. Silverlight — forged to Wally's measure. May it serve you better than my memory served me.",
        options: &[("I'll take Silverlight.", Target::Advance(4))],
    }],
};

const ARIS_FINAL: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "Delrith is banished! The dark destiny is broken, child! You have a great future ahead of you — I can see it in the stars!",
        options: &[("The stars don't lie.", Target::Complete)],
    }],
};

const ARIS_DONE: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "You have saved Varrock from the demon, child. The fortune-tellers of old spoke of such a one as you.",
        options: &[("Farewell.", Target::End)],
    }],
};

// ---- The Knight's Sword (Squire 606, Thurgo 604, Sir Vyvin 605) --------------

const SQUIRE_INTRO: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "Oh dear, oh dear... Sir Vyvin's ceremonial sword! It was my duty to polish it, and I've LOST it! He'll have me dismissed from the White Knights!",
            options: &[
                ("Maybe I can help.", Target::Node(1)),
                ("Sounds like your problem.", Target::End),
            ],
        },
        Node {
            line: "It was forged of blurite by the Imcando dwarves! Only master smith Thurgo could remake it — he lives on the Mudskipper Point peninsula, south of Port Sarim. The blurite needs a proper miner, though.",
            options: &[
                ("I'll speak with Thurgo.", Target::Accept),
                ("Dwarves? Goodbye.", Target::End),
            ],
        },
    ],
};

const SQUIRE_MID: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "Thurgo's hut is on the peninsula south of Port Sarim. Bring him a picture of the sword — Sir Vyvin has the portrait in his quarters. Oh, thank you, thank you!",
        options: &[("I'm on it.", Target::End)],
    }],
};

const THURGO_STAGE1: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "An Imcando sword, is it? I can forge blurite like my fathers before me — but I'd need to see what it looked like. A picture, a portrait, anything!",
        options: &[("I'll find the portrait.", Target::End)],
    }],
};

const VYVIN_STAGE1: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "The portrait of the ceremonial sword? It hangs in my quarters... Very well — the squire's blunder should not cost the realm its history. Take it to your dwarf.",
        options: &[("Thank you, sir.", Target::Advance(2))],
    }],
};

const THURGO_STAGE2: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "That's the one! Aye, I can forge this. Bring me two iron bars and blurite ore — there's a blurite rock right by my hut, if you can swing a pickaxe.",
            options: &[
                ("Here they are.", Target::Advance(3)),
                ("I'll come back.", Target::End),
            ],
        },
    ],
};

const THURGO_AFTER: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "A fine blade, even if I say so myself. The blurite takes the edge like nothing else. Take it to your knight before he cries himself a moat!",
        options: &[("Thank you, Thurgo.", Target::End)],
    }],
};

const SQUIRE_FINAL: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "The sword! You found it! I mean — you MADE it! Sir Vyvin will never know the difference. You've saved my commission, adventurer!",
        options: &[("My pleasure.", Target::Complete)],
    }],
};

// ---- Prince Ali Rescue (Hassan 923, Osman 924, Leela 915, Ned 743,
//      Lady Keli 919, Joe 916) --------------------------------------------------

const HASSAN_INTRO: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "Stop! Have you heard the news? Prince Ali, the Emir's son, has been KIDNAPPED by Lady Keli! She hides him in a jail east of Draynor. The Emir is most displeased.",
            options: &[
                ("How can I help?", Target::Node(1)),
                ("Sounds expensive. Goodbye.", Target::End),
            ],
        },
        Node {
            line: "Speak with Osman, the spymaster, here at the palace. He has a plan — he just needs someone foolish enough to carry it out.",
            options: &[
                ("I'll talk to Osman.", Target::Accept),
                ("Not today.", Target::End),
            ],
        },
    ],
};

const OSMAN_STAGE1: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "The prince is held in Keli's jail. To free him you'll need a disguise — a wig and a lady's skirt — plus rope to bind Keli, and beer for the guard Joe. My daughter Leela has the details.",
        options: &[("I'll talk to Leela.", Target::Advance(2))],
    }],
};

const LEELA_STAGE2: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "Ned in Draynor weaves wigs and rope — he'll want three balls of wool and two onions for the yellow dye. The skirt you can buy at the general store.",
            options: &[("Wool, onions, skirt. Got it.", Target::Advance(3))],
        },
    ],
};

const NED_STAGE3: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "A wig and rope, is it? Wool's the thing — three balls of it, and two onions for the yellow. Ned's weaves never unravel, that's a promise!",
            options: &[
                ("Here's the wool and onions.", Target::Advance(4)),
                ("I'll come back.", Target::End),
            ],
        },
    ],
};

const NED_AFTER: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "The rope's the finest this side of the sea, and the wig... well, no one will know the prince under THAT. Good luck with the jailbreak!",
        options: &[("Thank you, Ned.", Target::End)],
    }],
};

const JOE_STAGE4: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "Guards like me aren't allowed to drink on duty... but it's SO boring watching that door... and no one ever checks...",
            options: &[
                ("Here's some beer.", Target::Advance(5)),
                ("Stay sober, friend.", Target::End),
            ],
        },
    ],
};

const KELI_STAGE5: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "You again! I've got my eye on you... Joe? JOE?! That man is USELESS! Now, what were you sneaking around my jail for?",
            options: &[
                ("(Tie her up with the rope.)", Target::Advance(6)),
                ("Nothing at all. Bye!", Target::End),
            ],
        },
    ],
};

const KELI_TIED: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "(Lady Keli is tied up and furious.) The prince's cell is behind her desk. The bone key from her pocket fits the lock.",
            options: &[
                ("(Unlock the cell and hand over the disguise.)", Target::Advance(7)),
                ("I'll wait a moment.", Target::End),
            ],
        },
    ],
};

const HASSAN_FINAL: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "The prince is FREE! Lady Keli's jail stands empty! The Emir rewards you most generously — 700 coins from the palace treasury!",
        options: &[("A pleasure doing business.", Target::Complete)],
    }],
};

// ---- Dragon Slayer (Oziach 747, Duke 741, Oracle 746, Klarense 744,
//      Melzar 753, Wormbrain 745, Elvarg 742) ----------------------------------

const OZIACH_INTRO: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "Ach, another one after a rune platebody! Ye think the Champions' Guild hands them out to just any shield-bearer with 33 quest points?",
            options: &[
                ("I am ready for the test.", Target::Node(1)),
                ("Goodbye, grump.", Target::End),
            ],
        },
        Node {
            line: "The test is Elvarg, the dragon of Crandor island! Slay her and platebody rights are yers. Ye'll need three map pieces, a ship, and the Duke of Lumbridge's anti-dragon shield — or you're dragon food, laddie!",
            options: &[
                ("I'll slay the dragon.", Target::Accept),
                ("Maybe not.", Target::End),
            ],
        },
    ],
};

const OZIACH_MID: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "The Duke of Lumbridge guards the anti-dragon shield. Melzar the Mad, the Oracle's mountain and the goblin Wormbrain each hold a map piece. Klarense at Port Sarim sells the only ship that can cross the reefs!",
        options: &[("I'm working on it.", Target::End)],
    }],
};

const DUKE_DS: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "The Champions' Guild sent you after Elvarg? Then take this — the shield of my grandfather. Anti-dragon, they call it. Wear it, or her fire will cook you in your boots.",
        options: &[("Thank you, Duke.", Target::Advance(2))],
    }],
};

const ORACLE_STAGE2: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "The door to the map answers only to the old riddle: a bowl unfired, a wizard's bomb of mind, a pot for lobsters and cloth of silk. Bring them to the mountain.",
            options: &[
                ("Here they are.", Target::Advance(3)),
                ("A riddle? Fine.", Target::End),
            ],
        },
    ],
};

const WORMBRAIN_STAGE4: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "Hee hee! Wormbrain has the map piece, Wormbrain does! Goblins are cleverer than adventurers... Pay Wormbrain 10,000 coins and maybe it's yours.",
            options: &[
                ("Here's 10,000 coins.", Target::Advance(5)),
                ("Never, goblin.", Target::End),
            ],
        },
    ],
};

const KLARENSE_STAGE5: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "The Lady Lumbridge? She's the only ship what can cross Crandor's reefs — and she's mine. 2,000 coins, plus three planks and ninety steel nails to patch her hull, and your map pieces to plot the course.",
            options: &[
                ("Here's everything. She's mine.", Target::Advance(6)),
                ("Too rich for me.", Target::End),
            ],
        },
    ],
};

const KLARENSE_SAIL: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "The hull's patched and the course is set! Climb aboard, and mind the reefs — and the dragon. Good luck, adventurer. You'll need it!",
            options: &[("Set sail for Crandor!", Target::Advance(7))],
        },
    ],
};

const OZIACH_FINAL: Tree = Tree {
    entry: 0,
    nodes: &[Node {
        line: "Yer ship made it back... and the dragon's dead?! Aye, ye've earned platebody rights, dragon slayer! Wear those scars with pride, laddie!",
        options: &[("Elvarg is slain.", Target::Complete)],
    }],
};

/// The dialogue tree for an NPC in one quest given the player's stage in
/// THAT quest (None = the NPC has no conversation for this player).
pub fn tree_for(quest: u8, npc_id: u16, stage: u8) -> Option<&'static Tree> {
    match (quest, npc_id, stage) {
        // Cook's Assistant
        (quest_id::COOKS_ASSISTANT, 278, STAGE_NOT_STARTED) => Some(&COOK_INTRO),
        (quest_id::COOKS_ASSISTANT, 278, 1) => Some(&COOK_PROGRESS),
        (quest_id::COOKS_ASSISTANT, 278, STAGE_COMPLETE) => Some(&COOK_DONE),
        // Sheep Shearer
        (quest_id::SHEEP_SHEARER, 758, STAGE_NOT_STARTED) => Some(&FRED_INTRO),
        (quest_id::SHEEP_SHEARER, 758, 1) => Some(&FRED_PROGRESS),
        (quest_id::SHEEP_SHEARER, 758, STAGE_COMPLETE) => Some(&FRED_DONE),
        // Romeo & Juliet — Romeo drives the stage, Juliet and the Father
        // react to it
        (quest_id::ROMEO_AND_JULIET, 639, STAGE_NOT_STARTED) => Some(&ROMEO_INTRO),
        (quest_id::ROMEO_AND_JULIET, 639, 1)
        | (quest_id::ROMEO_AND_JULIET, 639, 2)
        | (quest_id::ROMEO_AND_JULIET, 639, 3) => Some(&ROMEO_STAGE1),
        (quest_id::ROMEO_AND_JULIET, 639, 4) => Some(&ROMEO_STAGE3),
        (quest_id::ROMEO_AND_JULIET, 639, STAGE_COMPLETE) => Some(&ROMEO_DONE),
        (quest_id::ROMEO_AND_JULIET, 637, 1) => Some(&JULIET_STAGE1),
        (quest_id::ROMEO_AND_JULIET, 637, 3) => Some(&JULIET_STAGE3),
        (quest_id::ROMEO_AND_JULIET, 637, STAGE_COMPLETE) => Some(&JULIET_DONE),
        // pre-potion: she repeats her plea
        (quest_id::ROMEO_AND_JULIET, 637, 2) => Some(&JULIET_STAGE1),
        (quest_id::ROMEO_AND_JULIET, 640, 2) => Some(&FATHER_LAWRENCE_STAGE2),
        (quest_id::ROMEO_AND_JULIET, 640, STAGE_COMPLETE) => Some(&FATHER_LAWRENCE_DONE),
        // The Restless Ghost
        (quest_id::THE_RESTLESS_GHOST, 456, STAGE_NOT_STARTED) => Some(&AERECK_INTRO),
        (quest_id::THE_RESTLESS_GHOST, 456, 1) => Some(&AERECK_PROGRESS),
        (quest_id::THE_RESTLESS_GHOST, 456, STAGE_COMPLETE) => Some(&AERECK_DONE),
        (quest_id::THE_RESTLESS_GHOST, 457, 1) => Some(&GHOST_STAGE1),
        (quest_id::THE_RESTLESS_GHOST, 457, STAGE_COMPLETE) => Some(&GHOST_DONE),
        // Doric's Quest
        (quest_id::DORICS_QUEST, 284, STAGE_NOT_STARTED) => Some(&DORIC_INTRO),
        (quest_id::DORICS_QUEST, 284, 1) => Some(&DORIC_PROGRESS),
        (quest_id::DORICS_QUEST, 284, STAGE_COMPLETE) => Some(&DORIC_DONE),
        // Rune Mysteries — the Duke starts it, Sedridor and Aubury
        // relay the research (stage 2 grants the package, 3 the notes)
        (quest_id::RUNE_MYSTERIES, 741, STAGE_NOT_STARTED) => Some(&DUKE_INTRO),
        (quest_id::RUNE_MYSTERIES, 741, 1..=99) => Some(&DUKE_DONE),
        (quest_id::RUNE_MYSTERIES, 741, STAGE_COMPLETE) => Some(&DUKE_DONE),
        (quest_id::RUNE_MYSTERIES, 300, 1) => Some(&SEDRIDOR_STAGE1),
        (quest_id::RUNE_MYSTERIES, 300, 2) => Some(&SEDRIDOR_STAGE1),
        (quest_id::RUNE_MYSTERIES, 300, 3) => Some(&SEDRIDOR_STAGE3),
        (quest_id::RUNE_MYSTERIES, 300, STAGE_COMPLETE) => Some(&SEDRIDOR_RC_DONE),
        (quest_id::RUNE_MYSTERIES, 553, 2) => Some(&AUBURY_STAGE2),
        (quest_id::RUNE_MYSTERIES, 553, STAGE_COMPLETE) => Some(&WIZARD_DONE),
        (quest_id::RUNE_MYSTERIES, 553, 0) | (quest_id::RUNE_MYSTERIES, 553, 1) => {
            Some(&WIZARD_DONE)
        }
        // Imp Catcher
        (quest_id::IMP_CATCHER, 706, STAGE_NOT_STARTED) => Some(&MIZGOG_INTRO),
        (quest_id::IMP_CATCHER, 706, 1) => Some(&MIZGOG_PROGRESS),
        (quest_id::IMP_CATCHER, 706, STAGE_COMPLETE) => Some(&MIZGOG_DONE),
        // Goblin Diplomacy — both Generals start/finish it; Aggie brews dyes
        (quest_id::GOBLIN_DIPLOMACY, 3391, STAGE_NOT_STARTED) => Some(&WARTFACE_INTRO),
        (quest_id::GOBLIN_DIPLOMACY, 3391, 1) => Some(&GENERALS_PROGRESS),
        (quest_id::GOBLIN_DIPLOMACY, 3391, STAGE_COMPLETE) => Some(&GENERALS_DONE),
        (quest_id::GOBLIN_DIPLOMACY, 3392, STAGE_NOT_STARTED) => Some(&BENTNOZE_INTRO),
        (quest_id::GOBLIN_DIPLOMACY, 3392, 1) => Some(&GENERALS_PROGRESS),
        (quest_id::GOBLIN_DIPLOMACY, 3392, STAGE_COMPLETE) => Some(&GENERALS_DONE),
        (quest_id::GOBLIN_DIPLOMACY, 922, _) => Some(&AGGIE_TREE),
        // Witch's Potion
        (quest_id::WITCHS_POTION, 307, STAGE_NOT_STARTED) => Some(&HETTY_INTRO),
        (quest_id::WITCHS_POTION, 307, 1) => Some(&HETTY_PROGRESS),
        (quest_id::WITCHS_POTION, 307, STAGE_COMPLETE) => Some(&HETTY_DONE),
        // Ernest the Chicken
        (quest_id::ERNEST_THE_CHICKEN, 285, STAGE_NOT_STARTED) => Some(&VERONICA_INTRO),
        (quest_id::ERNEST_THE_CHICKEN, 285, 1..=99) => Some(&VERONICA_PROGRESS),
        (quest_id::ERNEST_THE_CHICKEN, 285, STAGE_COMPLETE) => Some(&VERONICA_DONE),
        (quest_id::ERNEST_THE_CHICKEN, 286, 1) => Some(&ODDENSTEIN_STAGE1),
        (quest_id::ERNEST_THE_CHICKEN, 286, STAGE_COMPLETE) => Some(&ODDENSTEIN_DONE),
        (quest_id::ERNEST_THE_CHICKEN, 287, _) => Some(&ERNEST_DONE),
        // Pirate's Treasure
        (quest_id::PIRATES_TREASURE, 375, STAGE_NOT_STARTED) => Some(&FRANK_INTRO),
        (quest_id::PIRATES_TREASURE, 375, 1) => Some(&FRANK_PROGRESS),
        (quest_id::PIRATES_TREASURE, 375, STAGE_COMPLETE) => Some(&FRANK_DONE),
        // ---- batch 3 (#58) -------------------------------------------------------
        // Myths of the White Lands — Jack starts it, the imp points the
        // way, the yeti hands over the lamp.
        (quest_id::MYTHS_OF_WHITE_LANDS, 7969, STAGE_NOT_STARTED) => Some(&JACK_INTRO),
        (quest_id::MYTHS_OF_WHITE_LANDS, 7969, 1) => Some(&JACK_MID),
        (quest_id::MYTHS_OF_WHITE_LANDS, 6739, 1) => Some(&SNOW_IMP),
        (quest_id::MYTHS_OF_WHITE_LANDS, 8515, 1) => Some(&YETI),
        (quest_id::MYTHS_OF_WHITE_LANDS, 7969, 2..=99) => Some(&JACK_DONE),
        (quest_id::MYTHS_OF_WHITE_LANDS, 7969, STAGE_COMPLETE) => Some(&JACK_DONE),
        // Black Knights' Fortress — Amik commissions, the witch's cauldron
        // is the target (the cabbage is consumed on the sabotage).
        (quest_id::BLACK_KNIGHTS_FORTRESS, 608, STAGE_NOT_STARTED) => Some(&AMIK_INTRO),
        (quest_id::BLACK_KNIGHTS_FORTRESS, 608, 1) => Some(&AMIK_MID),
        (quest_id::BLACK_KNIGHTS_FORTRESS, 611, 1) => Some(&BKF_WITCH),
        (quest_id::BLACK_KNIGHTS_FORTRESS, 611, 2..=99) => Some(&BKF_WITCH_DONE),
        (quest_id::BLACK_KNIGHTS_FORTRESS, 611, STAGE_COMPLETE) => Some(&BKF_WITCH_DONE),
        (quest_id::BLACK_KNIGHTS_FORTRESS, 608, 2) => Some(&AMIK_DONE),
        (quest_id::BLACK_KNIGHTS_FORTRESS, 608, STAGE_COMPLETE) => Some(&AMIK_DONE),
        // Vampire Slayer — Morgan sends you to Harlow (beer → stake),
        // Count Draynor's death advances the journal.
        (quest_id::VAMPIRE_SLAYER, 755, STAGE_NOT_STARTED) => Some(&MORGAN_INTRO),
        (quest_id::VAMPIRE_SLAYER, 755, 1) => Some(&MORGAN_MID),
        (quest_id::VAMPIRE_SLAYER, 755, 2) => Some(&MORGAN_STAKE),
        (quest_id::VAMPIRE_SLAYER, 755, 3..=99) => Some(&MORGAN_DONE),
        (quest_id::VAMPIRE_SLAYER, 755, STAGE_COMPLETE) => Some(&MORGAN_DONE),
        (quest_id::VAMPIRE_SLAYER, 756, 1) => Some(&HARLOW_STAGE1),
        (quest_id::VAMPIRE_SLAYER, 756, 2..=99) => Some(&HARLOW_MID),
        (quest_id::VAMPIRE_SLAYER, 756, STAGE_COMPLETE) => Some(&HARLOW_MID),
        (quest_id::VAMPIRE_SLAYER, 756, 0) => Some(&HARLOW_STAGE1),
        // Shield of Arrav — Reldo the scholar, Baraek sells the lead,
        // Straven points at the Black Arms, the Curator pays.
        (quest_id::SHIELD_OF_ARRAV, 2660, STAGE_NOT_STARTED) => Some(&RELDO_INTRO),
        (quest_id::SHIELD_OF_ARRAV, 2660, 1) => Some(&RELDO_MID),
        (quest_id::SHIELD_OF_ARRAV, 2660, 2..=99) => Some(&RELDO_DONE),
        (quest_id::SHIELD_OF_ARRAV, 2660, STAGE_COMPLETE) => Some(&RELDO_DONE),
        (quest_id::SHIELD_OF_ARRAV, 547, 1) => Some(&BARAEK_STAGE1),
        (quest_id::SHIELD_OF_ARRAV, 547, 2..=99) => Some(&BARAEK_AFTER),
        (quest_id::SHIELD_OF_ARRAV, 547, STAGE_COMPLETE) => Some(&BARAEK_AFTER),
        (quest_id::SHIELD_OF_ARRAV, 547, 0) => Some(&BARAEK_STAGE1),
        (quest_id::SHIELD_OF_ARRAV, 644, 2..=99) => Some(&STRAVEN_STAGE2),
        (quest_id::SHIELD_OF_ARRAV, 644, STAGE_COMPLETE) => Some(&STRAVEN_STAGE2),
        (quest_id::SHIELD_OF_ARRAV, 646, 2..=99) => Some(&CURATOR_STAGE2),
        (quest_id::SHIELD_OF_ARRAV, 646, STAGE_COMPLETE) => Some(&RELDO_DONE),
        // Demon Slayer — Aris foresees it, Traiborn wants bones, Rovin
        // yields his key, Prysin assembles Silverlight, Delrith falls.
        (quest_id::DEMON_SLAYER, 882, STAGE_NOT_STARTED) => Some(&ARIS_INTRO),
        (quest_id::DEMON_SLAYER, 882, 1..=4) => Some(&ARIS_INTRO),
        (quest_id::DEMON_SLAYER, 883, 1..=2) => Some(&PRYSIN_STAGE1),
        (quest_id::DEMON_SLAYER, 883, 3) => Some(&PRYSIN_STAGE3),
        (quest_id::DEMON_SLAYER, 883, 4..=99) => Some(&PRYSIN_STAGE3),
        (quest_id::DEMON_SLAYER, 883, STAGE_COMPLETE) => Some(&PRYSIN_STAGE3),
        (quest_id::DEMON_SLAYER, 881, 1) => Some(&TRAIBORN_STAGE1),
        (quest_id::DEMON_SLAYER, 881, 2..=99) => Some(&TRAIBORN_AFTER),
        (quest_id::DEMON_SLAYER, 881, STAGE_COMPLETE) => Some(&TRAIBORN_AFTER),
        (quest_id::DEMON_SLAYER, 881, 0) => Some(&TRAIBORN_STAGE1),
        (quest_id::DEMON_SLAYER, 884, 2) => Some(&ROVIN_STAGE2),
        (quest_id::DEMON_SLAYER, 884, 3..=99) => Some(&ROVIN_STAGE2),
        (quest_id::DEMON_SLAYER, 884, STAGE_COMPLETE) => Some(&ROVIN_STAGE2),
        (quest_id::DEMON_SLAYER, 882, 5..=99) => Some(&ARIS_FINAL),
        (quest_id::DEMON_SLAYER, 882, STAGE_COMPLETE) => Some(&ARIS_DONE),
        // The Knight's Sword — the Squire's blunder, Vyvin's portrait,
        // Thurgo's blurite.
        (quest_id::THE_KNIGHTS_SWORD, 606, STAGE_NOT_STARTED) => Some(&SQUIRE_INTRO),
        (quest_id::THE_KNIGHTS_SWORD, 606, 1..=2) => Some(&SQUIRE_MID),
        (quest_id::THE_KNIGHTS_SWORD, 606, 3..=99) => Some(&SQUIRE_FINAL),
        (quest_id::THE_KNIGHTS_SWORD, 606, STAGE_COMPLETE) => Some(&SQUIRE_FINAL),
        (quest_id::THE_KNIGHTS_SWORD, 604, 1) => Some(&THURGO_STAGE1),
        (quest_id::THE_KNIGHTS_SWORD, 604, 2) => Some(&THURGO_STAGE2),
        (quest_id::THE_KNIGHTS_SWORD, 604, 3..=99) => Some(&THURGO_AFTER),
        (quest_id::THE_KNIGHTS_SWORD, 604, STAGE_COMPLETE) => Some(&THURGO_AFTER),
        (quest_id::THE_KNIGHTS_SWORD, 604, 0) => Some(&THURGO_STAGE1),
        (quest_id::THE_KNIGHTS_SWORD, 605, 1) => Some(&VYVIN_STAGE1),
        (quest_id::THE_KNIGHTS_SWORD, 605, 2..=99) => Some(&THURGO_AFTER),
        (quest_id::THE_KNIGHTS_SWORD, 605, STAGE_COMPLETE) => Some(&THURGO_AFTER),
        // Prince Ali Rescue — the palace chain, Ned's weaving, Keli's jail.
        (quest_id::PRINCE_ALI_RESCUE, 923, STAGE_NOT_STARTED) => Some(&HASSAN_INTRO),
        (quest_id::PRINCE_ALI_RESCUE, 923, 1..=6) => Some(&HASSAN_INTRO),
        (quest_id::PRINCE_ALI_RESCUE, 923, 7..=99) => Some(&HASSAN_FINAL),
        (quest_id::PRINCE_ALI_RESCUE, 923, STAGE_COMPLETE) => Some(&HASSAN_FINAL),
        (quest_id::PRINCE_ALI_RESCUE, 924, 1) => Some(&OSMAN_STAGE1),
        (quest_id::PRINCE_ALI_RESCUE, 924, 2..=99) => Some(&OSMAN_STAGE1),
        (quest_id::PRINCE_ALI_RESCUE, 924, STAGE_COMPLETE) => Some(&OSMAN_STAGE1),
        (quest_id::PRINCE_ALI_RESCUE, 915, 2) => Some(&LEELA_STAGE2),
        (quest_id::PRINCE_ALI_RESCUE, 915, 3..=99) => Some(&LEELA_STAGE2),
        (quest_id::PRINCE_ALI_RESCUE, 915, STAGE_COMPLETE) => Some(&LEELA_STAGE2),
        (quest_id::PRINCE_ALI_RESCUE, 743, 3) => Some(&NED_STAGE3),
        (quest_id::PRINCE_ALI_RESCUE, 743, 4..=99) => Some(&NED_AFTER),
        (quest_id::PRINCE_ALI_RESCUE, 743, STAGE_COMPLETE) => Some(&NED_AFTER),
        (quest_id::PRINCE_ALI_RESCUE, 916, 4) => Some(&JOE_STAGE4),
        (quest_id::PRINCE_ALI_RESCUE, 916, 5..=99) => Some(&JOE_STAGE4),
        (quest_id::PRINCE_ALI_RESCUE, 916, STAGE_COMPLETE) => Some(&JOE_STAGE4),
        (quest_id::PRINCE_ALI_RESCUE, 919, 5) => Some(&KELI_STAGE5),
        (quest_id::PRINCE_ALI_RESCUE, 919, 6) => Some(&KELI_TIED),
        (quest_id::PRINCE_ALI_RESCUE, 919, 7..=99) => Some(&KELI_TIED),
        (quest_id::PRINCE_ALI_RESCUE, 919, STAGE_COMPLETE) => Some(&KELI_TIED),
        // Dragon Slayer — Oziach's test, the Duke's shield, the Oracle's
        // riddle, Wormbrain's fee, Klarense's ship, Elvarg's crater.
        (quest_id::DRAGON_SLAYER, 747, STAGE_NOT_STARTED) => Some(&OZIACH_INTRO),
        (quest_id::DRAGON_SLAYER, 747, 1..=6) => Some(&OZIACH_MID),
        (quest_id::DRAGON_SLAYER, 747, 7..=99) => Some(&OZIACH_FINAL),
        (quest_id::DRAGON_SLAYER, 747, STAGE_COMPLETE) => Some(&OZIACH_FINAL),
        (quest_id::DRAGON_SLAYER, 741, 1) => Some(&DUKE_DS),
        (quest_id::DRAGON_SLAYER, 746, 2) => Some(&ORACLE_STAGE2),
        (quest_id::DRAGON_SLAYER, 746, 3..=99) => Some(&ORACLE_STAGE2),
        (quest_id::DRAGON_SLAYER, 746, STAGE_COMPLETE) => Some(&ORACLE_STAGE2),
        (quest_id::DRAGON_SLAYER, 745, 4) => Some(&WORMBRAIN_STAGE4),
        (quest_id::DRAGON_SLAYER, 745, 5..=99) => Some(&WORMBRAIN_STAGE4),
        (quest_id::DRAGON_SLAYER, 745, STAGE_COMPLETE) => Some(&WORMBRAIN_STAGE4),
        (quest_id::DRAGON_SLAYER, 744, 5) => Some(&KLARENSE_STAGE5),
        (quest_id::DRAGON_SLAYER, 744, 6) => Some(&KLARENSE_SAIL),
        (quest_id::DRAGON_SLAYER, 744, 7..=99) => Some(&KLARENSE_SAIL),
        (quest_id::DRAGON_SLAYER, 744, STAGE_COMPLETE) => Some(&KLARENSE_SAIL),
        _ => None,
    }
}

/// Every quest an NPC takes part in (talk_to tries each in order).
/// Multi-quest actors: Duke Horacio (Rune Mysteries + Dragon Slayer).
pub fn actor_quests(npc_id: u16) -> &'static [u8] {
    match npc_id {
        278 => &[quest_id::COOKS_ASSISTANT],
        758 => &[quest_id::SHEEP_SHEARER],
        639 | 637 | 640 => &[quest_id::ROMEO_AND_JULIET],
        456 | 457 => &[quest_id::THE_RESTLESS_GHOST],
        284 => &[quest_id::DORICS_QUEST],
        741 => &[quest_id::RUNE_MYSTERIES, quest_id::DRAGON_SLAYER],
        300 | 553 => &[quest_id::RUNE_MYSTERIES],
        706 => &[quest_id::IMP_CATCHER],
        3391 | 3392 | 922 => &[quest_id::GOBLIN_DIPLOMACY],
        307 => &[quest_id::WITCHS_POTION],
        285 | 286 | 287 => &[quest_id::ERNEST_THE_CHICKEN],
        375 => &[quest_id::PIRATES_TREASURE],
        7969 | 6739 | 8515 => &[quest_id::MYTHS_OF_WHITE_LANDS],
        608 | 611 => &[quest_id::BLACK_KNIGHTS_FORTRESS],
        755 | 756 => &[quest_id::VAMPIRE_SLAYER],
        2660 | 547 | 644 | 646 => &[quest_id::SHIELD_OF_ARRAV],
        882 | 883 | 884 | 881 => &[quest_id::DEMON_SLAYER],
        606 | 604 | 605 => &[quest_id::THE_KNIGHTS_SWORD],
        923 | 924 | 915 | 743 | 916 | 919 => &[quest_id::PRINCE_ALI_RESCUE],
        747 | 746 | 745 | 744 => &[quest_id::DRAGON_SLAYER],
        _ => &[],
    }
}

/// The quest a quest-NPC belongs to (for `::quest` lookups): the first
/// of [`actor_quests`].
pub fn quest_of_npc(npc_id: u16) -> Option<u8> {
    actor_quests(npc_id).first().copied()
}

/// Display label for a dialogue NPC (ids verified in the 530 cache defs).
pub fn npc_label(npc_id: u16) -> &'static str {
    match npc_id {
        278 => "Cook",
        758 => "Fred the Farmer",
        639 => "Romeo",
        637 => "Juliet",
        640 => "Father Lawrence",
        456 => "Father Aereck",
        457 => "Restless ghost",
        284 => "Doric",
        741 => "Duke Horacio",
        300 => "Sedridor",
        553 => "Aubury",
        706 => "Wizard Mizgog",
        3391 => "General Wartface",
        3392 => "General Bentnoze",
        922 => "Aggie",
        307 => "Hetty",
        285 => "Veronica",
        286 => "Prof. Oddenstein",
        287 => "Ernest",
        375 => "Redbeard Frank",
        520 | 521 => "Shop keeper",
        519 => "Bob",
        // batch 3 (ids + names verified against the 530 cache defs)
        7969 => "Explorer Jack",
        6739 => "Snow imp",
        8515 => "Yeti",
        608 => "Sir Amik Varze",
        611 => "Witch",
        755 => "Morgan",
        756 => "Dr Harlow",
        757 => "Count Draynor",
        2660 => "Reldo",
        547 => "Baraek",
        644 => "Straven",
        646 => "Curator Haig Halen",
        882 => "Gypsy Aris",
        883 => "Sir Prysin",
        884 => "Captain Rovin",
        881 => "Wizard Traiborn",
        879 => "Delrith",
        606 => "Squire",
        604 => "Thurgo",
        605 => "Sir Vyvin",
        923 => "Hassan",
        924 => "Osman",
        915 => "Leela",
        743 => "Ned",
        919 => "Lady Keli",
        916 => "Joe",
        747 => "Oziach",
        746 => "Oracle",
        745 => "Wormbrain",
        744 => "Klarense",
        742 => "Elvarg",
        753 => "Melzar the Mad",
        _ => "NPC",
    }
}

/// NPC spawns for the quests. Batches 1-2 seed around Lumbridge
/// (positions approximate the real map, consistent with the seeded
/// skilling objects). Batch 3 (#58) places its NPCs at the real
/// world locations — coordinates from the upstream Java spawn list
/// where it has them, otherwise on walkable tiles verified against
/// the real 530 collision map (probe_spawn_tiles).
pub fn quest_npc_spawns() -> Vec<(u16, Position)> {
    vec![
        // Cook — castle kitchen (ground floor, west wing)
        (
            278,
            Position {
                x: 3209,
                y: 3217,
                plane: 0,
            },
        ),
        // Fred the Farmer — sheep pen south-east
        (
            758,
            Position {
                x: 3226,
                y: 3203,
                plane: 0,
            },
        ),
        // Romeo — castle courtyard
        (
            639,
            Position {
                x: 3221,
                y: 3224,
                plane: 0,
            },
        ),
        // Juliet — front of the big house west of the castle
        (
            637,
            Position {
                x: 3211,
                y: 3230,
                plane: 0,
            },
        ),
        // Father Lawrence — by the church north-east
        (
            640,
            Position {
                x: 3231,
                y: 3246,
                plane: 0,
            },
        ),
        // Father Aereck — church
        (
            456,
            Position {
                x: 3243,
                y: 3206,
                plane: 0,
            },
        ),
        // Restless ghost — graveyard south of the church
        (
            457,
            Position {
                x: 3243,
                y: 3196,
                plane: 0,
            },
        ),
        // Doric — near the mine
        (
            284,
            Position {
                x: 3233,
                y: 3199,
                plane: 0,
            },
        ),
        // Rune Mysteries — Duke Horacio in the castle, the wizards
        // camped south by the swamps (Sedridor, Aubury, Mizgog)
        (
            741,
            Position {
                x: 3213,
                y: 3221,
                plane: 0,
            },
        ),
        (
            300,
            Position {
                x: 3209,
                y: 3162,
                plane: 0,
            },
        ),
        (
            553,
            Position {
                x: 3215,
                y: 3161,
                plane: 0,
            },
        ),
        (
            706,
            Position {
                x: 3212,
                y: 3159,
                plane: 0,
            },
        ),
        // Goblin Diplomacy — the Generals by the goblin house,
        // Aggie the witch in the swamp
        (
            3391,
            Position {
                x: 3245,
                y: 3224,
                plane: 0,
            },
        ),
        (
            3392,
            Position {
                x: 3248,
                y: 3222,
                plane: 0,
            },
        ),
        (
            922,
            Position {
                x: 3232,
                y: 3160,
                plane: 0,
            },
        ),
        // Witch's Potion — Hetty's hut, swamp south-east
        (
            307,
            Position {
                x: 3238,
                y: 3157,
                plane: 0,
            },
        ),
        // Ernest the Chicken — Veronica and Oddenstein by the old
        // grounds north of the sheep pen
        (
            285,
            Position {
                x: 3225,
                y: 3208,
                plane: 0,
            },
        ),
        (
            286,
            Position {
                x: 3222,
                y: 3205,
                plane: 0,
            },
        ),
        (
            287,
            Position {
                x: 3220,
                y: 3207,
                plane: 0,
            },
        ),
        // Pirate's Treasure — Redbeard Frank by the river bank
        (
            375,
            Position {
                x: 3253,
                y: 3226,
                plane: 0,
            },
        ),
        // ---- batch 3 (#58): real world locations ------------------------
        // Myths of the White Lands — Explorer Jack west of the Lumbridge
        // general store (upstream spawn), the snow imp and yeti on Ice
        // Mountain, at the Oracle's side.
        (
            7969,
            Position {
                x: 3205,
                y: 3240,
                plane: 0,
            },
        ),
        (
            6739,
            Position {
                x: 3006,
                y: 3505,
                plane: 0,
            },
        ),
        (
            8515,
            Position {
                x: 3008,
                y: 3506,
                plane: 0,
            },
        ),
        // Black Knights' Fortress — Sir Amik Varze in Falador castle, the
        // witch brewing by the fortress (north of the city).
        (
            608,
            Position {
                x: 2965,
                y: 3338,
                plane: 0,
            },
        ),
        (
            611,
            Position {
                x: 3012,
                y: 3350,
                plane: 0,
            },
        ),
        // Vampire Slayer — Morgan in Draynor (upstream: Harlow at the Blue
        // Moon Inn), the Count in the manor grounds.
        (
            755,
            Position {
                x: 3090,
                y: 3270,
                plane: 0,
            },
        ),
        (
            756,
            Position {
                x: 3222,
                y: 3398,
                plane: 0,
            },
        ),
        (
            757,
            Position {
                x: 3110,
                y: 3350,
                plane: 0,
            },
        ),
        // Shield of Arrav — Reldo in the castle library, Baraek in the
        // square, Straven at the Phoenix hideout, the Curator at the
        // Varrock museum (upstream spawn).
        (
            2660,
            Position {
                x: 3210,
                y: 3493,
                plane: 0,
            },
        ),
        (
            547,
            Position {
                x: 3206,
                y: 3425,
                plane: 0,
            },
        ),
        (
            644,
            Position {
                x: 3245,
                y: 3409,
                plane: 0,
            },
        ),
        (
            646,
            Position {
                x: 3257,
                y: 3447,
                plane: 0,
            },
        ),
        // Demon Slayer — Aris by her tent (upstream), Prysin and Rovin in
        // the palace, Traiborn in the Wizards' Tower, Delrith at the stone
        // circle.
        (
            882,
            Position {
                x: 3204,
                y: 3423,
                plane: 0,
            },
        ),
        (
            883,
            Position {
                x: 3206,
                y: 3497,
                plane: 0,
            },
        ),
        (
            884,
            Position {
                x: 3204,
                y: 3495,
                plane: 2,
            },
        ),
        (
            881,
            Position {
                x: 3112,
                y: 3160,
                plane: 0,
            },
        ),
        (
            879,
            Position {
                x: 3288,
                y: 3388,
                plane: 0,
            },
        ),
        // The Knight's Sword — the Squire in Falador castle (upstream),
        // Sir Vyvin above him, Thurgo on the Mudskipper Point peninsula.
        (
            606,
            Position {
                x: 2974,
                y: 3343,
                plane: 0,
            },
        ),
        (
            605,
            Position {
                x: 2976,
                y: 3344,
                plane: 1,
            },
        ),
        (
            604,
            Position {
                x: 2998,
                y: 3130,
                plane: 0,
            },
        ),
        // Prince Ali Rescue — Hassan in the Al Kharid palace (upstream),
        // Osman, Leela and the Draynor crew.
        (
            923,
            Position {
                x: 3302,
                y: 3163,
                plane: 0,
            },
        ),
        (
            924,
            Position {
                x: 3286,
                y: 3173,
                plane: 0,
            },
        ),
        (
            915,
            Position {
                x: 3300,
                y: 3180,
                plane: 0,
            },
        ),
        (
            743,
            Position {
                x: 3096,
                y: 3259,
                plane: 0,
            },
        ),
        (
            919,
            Position {
                x: 3118,
                y: 3252,
                plane: 0,
            },
        ),
        (
            916,
            Position {
                x: 3122,
                y: 3253,
                plane: 0,
            },
        ),
        // Dragon Slayer — Oziach at the Champions' Guild, the Oracle on
        // Ice Mountain, Wormbrain in the Port Sarim jail, Klarense on the
        // docks, Melzar at his maze and Elvarg on Crandor.
        (
            747,
            Position {
                x: 3188,
                y: 3360,
                plane: 0,
            },
        ),
        (
            746,
            Position {
                x: 3008,
                y: 3505,
                plane: 0,
            },
        ),
        (
            745,
            Position {
                x: 3033,
                y: 3249,
                plane: 0,
            },
        ),
        (
            744,
            Position {
                x: 3033,
                y: 3214,
                plane: 0,
            },
        ),
        (
            753,
            Position {
                x: 2930,
                y: 3205,
                plane: 0,
            },
        ),
        (
            742,
            Position {
                x: 2852,
                y: 3268,
                plane: 0,
            },
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_quest_has_dialogue_actors() {
        for quest in QUESTS {
            let actors: Vec<u16> = (0..20_000u16)
                .filter(|npc| actor_quests(*npc).contains(&quest.id))
                .collect();
            assert!(!actors.is_empty(), "{} has no NPCs", quest.name);
            // every actor has a tree in some stage of their quest
            for npc in actors {
                let has_tree = (0..=crate::quests::STAGE_COMPLETE)
                    .any(|stage| crate::quests::tree_for(quest.id, npc, stage).is_some());
                assert!(has_tree, "npc {npc} of {} has no tree", quest.name);
            }
        }
    }

    #[test]
    fn batch3_rewards_match_the_tables() {
        use rs2009_protocol::packets::skill_id;
        assert_eq!(QUESTS[quest_id::MYTHS_OF_WHITE_LANDS as usize].points, 1);
        assert_eq!(QUESTS[quest_id::BLACK_KNIGHTS_FORTRESS as usize].points, 3);
        assert_eq!(
            QUESTS[quest_id::BLACK_KNIGHTS_FORTRESS as usize].reward_items,
            &[(995, 2500)]
        );
        assert_eq!(
            QUESTS[quest_id::VAMPIRE_SLAYER as usize].rewards,
            &[(skill_id::ATTACK, 4825)]
        );
        assert_eq!(
            QUESTS[quest_id::SHIELD_OF_ARRAV as usize].reward_items,
            &[(995, 1200)]
        );
        assert_eq!(
            QUESTS[quest_id::SHIELD_OF_ARRAV as usize].hand_over,
            &[(763, 1)]
        );
        assert_eq!(QUESTS[quest_id::DEMON_SLAYER as usize].points, 3);
        assert_eq!(
            QUESTS[quest_id::THE_KNIGHTS_SWORD as usize].rewards,
            &[(skill_id::SMITHING, 12725)]
        );
        assert_eq!(QUESTS[quest_id::PRINCE_ALI_RESCUE as usize].points, 3);
        assert_eq!(
            QUESTS[quest_id::PRINCE_ALI_RESCUE as usize].reward_items,
            &[(995, 700)]
        );
        assert_eq!(QUESTS[quest_id::DRAGON_SLAYER as usize].points, 2);
        assert_eq!(
            QUESTS[quest_id::DRAGON_SLAYER as usize].rewards,
            &[(skill_id::STRENGTH, 18650), (skill_id::DEFENCE, 18650)]
        );
    }

    #[test]
    fn requirement_gates() {
        let bkf = quest_def(quest_id::BLACK_KNIGHTS_FORTRESS).unwrap();
        assert!(requirement_failure(bkf, 11, &[1; 24]).is_some());
        assert!(requirement_failure(bkf, 12, &[1; 24]).is_none());
        let ds = quest_def(quest_id::DRAGON_SLAYER).unwrap();
        assert!(requirement_failure(ds, 32, &[1; 24]).is_some());
        assert!(requirement_failure(ds, 33, &[1; 24]).is_none());
        let ks = quest_def(quest_id::THE_KNIGHTS_SWORD).unwrap();
        let mut low = [1u8; 24];
        assert!(requirement_failure(ks, 0, &low).is_some());
        low[rs2009_protocol::packets::skill_id::MINING] = 10;
        assert!(requirement_failure(ks, 0, &low).is_none());
        // no false gates on the ungated quests
        let myths = quest_def(quest_id::MYTHS_OF_WHITE_LANDS).unwrap();
        assert!(requirement_failure(myths, 0, &[1; 24]).is_none());
    }

    #[test]
    fn batch3_stage_tables() {
        // grants
        assert_eq!(stage_grant(quest_id::VAMPIRE_SLAYER, 2), &[(1549, 1)]);
        assert_eq!(stage_grant(quest_id::DEMON_SLAYER, 4), &[(2402, 1)]);
        assert_eq!(stage_grant(quest_id::THE_KNIGHTS_SWORD, 2), &[(666, 1)]);
        assert_eq!(stage_grant(quest_id::THE_KNIGHTS_SWORD, 3), &[(667, 1)]);
        assert_eq!(
            stage_grant(quest_id::PRINCE_ALI_RESCUE, 4),
            &[(2419, 1), (954, 1)]
        );
        assert_eq!(stage_grant(quest_id::PRINCE_ALI_RESCUE, 6), &[(605, 1)]);
        assert_eq!(stage_grant(quest_id::DRAGON_SLAYER, 2), &[(1540, 1)]);
        assert_eq!(stage_grant(quest_id::DRAGON_SLAYER, 3), &[(1536, 1)]);
        assert_eq!(stage_grant(quest_id::DRAGON_SLAYER, 5), &[(1537, 1)]);
        // batch-3 stage tables
        assert_eq!(stage_consume(quest_id::VAMPIRE_SLAYER, 2), &[(1917, 1)]);
        assert_eq!(stage_consume(quest_id::SHIELD_OF_ARRAV, 2), &[(995, 10)]);
        assert_eq!(
            stage_consume(quest_id::BLACK_KNIGHTS_FORTRESS, 2),
            &[(1965, 1)]
        );
        assert_eq!(stage_consume(quest_id::DEMON_SLAYER, 2), &[(526, 25)]);
        assert_eq!(
            stage_consume(quest_id::THE_KNIGHTS_SWORD, 3),
            &[(668, 1), (2351, 2)]
        );
        assert_eq!(stage_consume(quest_id::PRINCE_ALI_RESCUE, 5), &[(1917, 3)]);
        assert_eq!(
            stage_consume(quest_id::DRAGON_SLAYER, 3),
            &[(1791, 1), (1907, 1), (301, 1), (950, 1)]
        );
        assert_eq!(stage_consume(quest_id::DRAGON_SLAYER, 5), &[(995, 10_000)]);
        assert_eq!(
            stage_consume(quest_id::DRAGON_SLAYER, 6),
            &[
                (995, 2000),
                (960, 3),
                (1539, 90),
                (1536, 1),
                (1535, 1),
                (1537, 1)
            ]
        );
        // the sailing teleport
        assert!(stage_teleport(quest_id::DRAGON_SLAYER, 7).is_some());
        assert!(stage_teleport(quest_id::DRAGON_SLAYER, 6).is_none());
    }

    #[test]
    fn kill_advance_table_is_consistent() {
        for (npc, quest, from, to, _, teleport) in QUEST_KILL_ADVANCE {
            assert!(quest_def(*quest).is_some(), "quest {quest} exists");
            assert!(*from < *to, "kill advances go forward");
            assert!(*to < STAGE_COMPLETE, "kill advances stay in progress");
            // the actor exists in the quest's actor list or is a pure
            // combat guard
            let is_actor = actor_quests(*npc).contains(quest);
            let combat_guard = matches!(npc, 757 | 879 | 753 | 742);
            assert!(
                is_actor || combat_guard,
                "npc {npc} of quest {quest} is an actor or guard"
            );
            if npc == &742 {
                assert!(teleport.is_some(), "Elvarg's death sails you home");
            }
        }
        // the guarded spawns exist on the map
        assert!(quest_npc_spawns().iter().any(|(id, _)| *id == 757));
        assert!(quest_npc_spawns().iter().any(|(id, _)| *id == 879));
        assert!(quest_npc_spawns().iter().any(|(id, _)| *id == 742));
    }

    #[test]
    fn batch3_actors_reach_their_stages() {
        // every batch-3 quest starts (Accept) and completes (Complete)
        for (npc, quest) in [
            (7969, quest_id::MYTHS_OF_WHITE_LANDS),
            (608, quest_id::BLACK_KNIGHTS_FORTRESS),
            (755, quest_id::VAMPIRE_SLAYER),
            (2660, quest_id::SHIELD_OF_ARRAV),
            (882, quest_id::DEMON_SLAYER),
            (606, quest_id::THE_KNIGHTS_SWORD),
            (923, quest_id::PRINCE_ALI_RESCUE),
            (747, quest_id::DRAGON_SLAYER),
        ] {
            let intro = tree_for(quest, npc, STAGE_NOT_STARTED).expect("intro tree");
            let mut has_accept = false;
            walk_nodes(quest, intro, &mut |n| {
                has_accept |= n.options.iter().any(|(_, t)| matches!(t, Target::Accept));
            });
            assert!(has_accept, "quest {quest} npc {npc} has no Accept");
        }
        // and finishes somewhere
        for (npc, quest) in [
            (7969, quest_id::MYTHS_OF_WHITE_LANDS),
            (608, quest_id::BLACK_KNIGHTS_FORTRESS),
            (755, quest_id::VAMPIRE_SLAYER),
            (646, quest_id::SHIELD_OF_ARRAV),
            (882, quest_id::DEMON_SLAYER),
            (606, quest_id::THE_KNIGHTS_SWORD),
            (923, quest_id::PRINCE_ALI_RESCUE),
            (747, quest_id::DRAGON_SLAYER),
        ] {
            let has_complete = (1..=99).any(|stage| {
                tree_for(quest, npc, stage).is_some_and(|t| {
                    t.nodes.iter().any(|n| {
                        n.options
                            .iter()
                            .any(|(_, tg)| matches!(tg, Target::Complete))
                    })
                })
            }) || tree_for(quest, npc, STAGE_COMPLETE).is_some_and(|t| {
                t.nodes.iter().any(|n| {
                    n.options
                        .iter()
                        .any(|(_, tg)| matches!(tg, Target::Complete))
                })
            });
            assert!(has_complete, "quest {quest} npc {npc} never completes");
        }
    }

    /// Visits a tree's nodes depth-1 (the trees are linear).
    fn walk_nodes(_quest: u8, tree: &Tree, f: &mut dyn FnMut(&Node)) {
        for node in tree.nodes {
            f(node);
        }
    }

    #[test]
    fn rewards_match_the_2009_tables() {
        assert_eq!(
            QUESTS[quest_id::COOKS_ASSISTANT as usize].rewards,
            &[(rs2009_protocol::packets::skill_id::COOKING, 300)]
        );
        assert_eq!(QUESTS[quest_id::SHEEP_SHEARER as usize].points, 1);
        assert_eq!(QUESTS[quest_id::ROMEO_AND_JULIET as usize].points, 5);
        assert_eq!(
            QUESTS[quest_id::THE_RESTLESS_GHOST as usize].rewards,
            &[(rs2009_protocol::packets::skill_id::PRAYER, 1125)]
        );
        assert_eq!(
            QUESTS[quest_id::DORICS_QUEST as usize].rewards,
            &[(rs2009_protocol::packets::skill_id::MINING, 1307)]
        );
        // batch 2 — the 2009 quest tables
        assert_eq!(QUESTS[quest_id::RUNE_MYSTERIES as usize].points, 1);
        assert_eq!(
            QUESTS[quest_id::IMP_CATCHER as usize].rewards,
            &[(rs2009_protocol::packets::skill_id::MAGIC, 875)]
        );
        assert_eq!(
            QUESTS[quest_id::IMP_CATCHER as usize].reward_items,
            &[(1478, 1)] // amulet of accuracy
        );
        assert_eq!(QUESTS[quest_id::GOBLIN_DIPLOMACY as usize].points, 5);
        assert_eq!(
            QUESTS[quest_id::GOBLIN_DIPLOMACY as usize].rewards,
            &[(rs2009_protocol::packets::skill_id::CRAFTING, 200)]
        );
        assert_eq!(
            QUESTS[quest_id::GOBLIN_DIPLOMACY as usize].reward_items,
            &[(2357, 1)] // gold bar
        );
        assert_eq!(
            QUESTS[quest_id::WITCHS_POTION as usize].rewards,
            &[(rs2009_protocol::packets::skill_id::MAGIC, 325)]
        );
        assert_eq!(QUESTS[quest_id::ERNEST_THE_CHICKEN as usize].points, 4);
        assert_eq!(
            QUESTS[quest_id::ERNEST_THE_CHICKEN as usize].reward_items,
            &[(995, 300)]
        );
        assert_eq!(QUESTS[quest_id::PIRATES_TREASURE as usize].points, 2);
        assert_eq!(
            QUESTS[quest_id::PIRATES_TREASURE as usize].reward_items,
            &[(995, 450)]
        );
    }

    #[test]
    fn hand_over_items() {
        let doric = quest_def(quest_id::DORICS_QUEST).unwrap();
        assert_eq!(doric.hand_over, &[(434, 6), (436, 4), (440, 2)]);
        let cook = quest_def(quest_id::COOKS_ASSISTANT).unwrap();
        assert_eq!(cook.hand_over, &[(1944, 1), (1927, 1), (1933, 1)]);
        // batch 2 hand-ins
        let mizgog = quest_def(quest_id::IMP_CATCHER).unwrap();
        assert_eq!(
            mizgog.hand_over,
            &[(1470, 1), (1472, 1), (1474, 1), (1476, 1)]
        );
        let generals = quest_def(quest_id::GOBLIN_DIPLOMACY).unwrap();
        assert_eq!(generals.hand_over, &[(286, 1), (287, 1), (9054, 1)]);
        let hetty = quest_def(quest_id::WITCHS_POTION).unwrap();
        assert_eq!(hetty.hand_over, &[(1957, 1), (300, 1), (221, 1), (2146, 1)]);
        let oddenstein = quest_def(quest_id::ERNEST_THE_CHICKEN).unwrap();
        assert_eq!(oddenstein.hand_over, &[(276, 1), (271, 1), (277, 1)]);
        let frank = quest_def(quest_id::PIRATES_TREASURE).unwrap();
        assert_eq!(frank.hand_over, &[(431, 1)]);
    }

    #[test]
    fn quest_spawns_are_unique_tiles() {
        let spawns = quest_npc_spawns();
        assert_eq!(spawns.len(), 52); // 20 (batches 1-2) + 32 (batch 3)
        let mut tiles: Vec<(u16, u16, u8)> =
            spawns.iter().map(|(_, p)| (p.x, p.y, p.plane)).collect();
        tiles.sort();
        tiles.dedup();
        assert_eq!(tiles.len(), spawns.len());
    }

    #[test]
    fn rune_mysteries_stage_grants() {
        assert_eq!(stage_grant(quest_id::RUNE_MYSTERIES, 2), &[(290, 1)]);
        assert_eq!(stage_grant(quest_id::RUNE_MYSTERIES, 3), &[(291, 1)]);
        assert!(stage_grant(quest_id::RUNE_MYSTERIES, 1).is_empty());
        assert!(stage_grant(quest_id::IMP_CATCHER, 2).is_empty());
    }

    #[test]
    fn batch2_quest_actors_reach_their_stages() {
        // every batch-2 quest can be started (stage 0 tree with Accept)
        // and finished (stage 1 tree with Complete)
        for (npc, quest) in [
            (741, quest_id::RUNE_MYSTERIES),
            (706, quest_id::IMP_CATCHER),
            (3391, quest_id::GOBLIN_DIPLOMACY),
            (307, quest_id::WITCHS_POTION),
            (285, quest_id::ERNEST_THE_CHICKEN),
            (375, quest_id::PIRATES_TREASURE),
        ] {
            let intro = tree_for(quest, npc, STAGE_NOT_STARTED).expect("intro tree");
            let has_accept = intro
                .nodes
                .iter()
                .any(|n| n.options.iter().any(|(_, t)| matches!(t, Target::Accept)));
            assert!(has_accept, "quest {quest} npc {npc} has no Accept option");
        }
        // mid-quest actors exist for the chains
        assert!(
            tree_for(quest_id::RUNE_MYSTERIES, 300, 1).is_some(),
            "Sedridor at stage 1"
        );
        assert!(
            tree_for(quest_id::RUNE_MYSTERIES, 553, 2).is_some(),
            "Aubury at stage 2"
        );
        assert!(
            tree_for(quest_id::RUNE_MYSTERIES, 300, 3).is_some(),
            "Sedridor completes"
        );
        assert!(
            tree_for(quest_id::ERNEST_THE_CHICKEN, 286, 1).is_some(),
            "Oddenstein at stage 1"
        );
    }
}
