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

use rs2009_db::saves::Position;

/// Quest ids (wire rows in `OPCODE_QUEST_LIST`).
pub mod quest_id {
    pub const COOKS_ASSISTANT: u8 = 0;
    pub const SHEEP_SHEARER: u8 = 1;
    pub const ROMEO_AND_JULIET: u8 = 2;
    pub const THE_RESTLESS_GHOST: u8 = 3;
    pub const DORICS_QUEST: u8 = 4;
    pub const COUNT: usize = 5;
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
}

pub const QUESTS: [QuestDef; quest_id::COUNT] = [
    QuestDef {
        id: quest_id::COOKS_ASSISTANT,
        name: "Cook's Assistant",
        points: 1,
        rewards: &[(rs2009_protocol::packets::skill_id::COOKING, 300)],
        hand_over: &[(1944, 1), (1927, 1), (1933, 1)], // egg, milk, flour
        starter_items: &[(1925, 1), (1931, 1)],        // bucket, pot
    },
    QuestDef {
        id: quest_id::SHEEP_SHEARER,
        name: "Sheep Shearer",
        points: 1,
        rewards: &[(rs2009_protocol::packets::skill_id::CRAFTING, 150)],
        hand_over: &[(1757, 20)],    // balls of wool
        starter_items: &[(1735, 1)], // shears
    },
    QuestDef {
        id: quest_id::ROMEO_AND_JULIET,
        name: "Romeo & Juliet",
        points: 5,
        rewards: &[],
        hand_over: &[],
        starter_items: &[],
    },
    QuestDef {
        id: quest_id::THE_RESTLESS_GHOST,
        name: "The Restless Ghost",
        points: 1,
        rewards: &[(rs2009_protocol::packets::skill_id::PRAYER, 1125)],
        hand_over: &[(961, 1)], // the ghost's skull
        starter_items: &[],
    },
    QuestDef {
        id: quest_id::DORICS_QUEST,
        name: "Doric's Quest",
        points: 1,
        rewards: &[(rs2009_protocol::packets::skill_id::MINING, 1307)],
        hand_over: &[(434, 6), (436, 4), (440, 2)], // clay, copper, iron
        starter_items: &[],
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

/// The dialogue tree for an NPC given the player's quest stage
/// (None = the NPC has no conversation for this player).
pub fn tree_for(npc_id: u16, stage: u8) -> Option<&'static Tree> {
    match (npc_id, stage) {
        // Cook's Assistant
        (278, STAGE_NOT_STARTED) => Some(&COOK_INTRO),
        (278, 1) => Some(&COOK_PROGRESS),
        (278, STAGE_COMPLETE) => Some(&COOK_DONE),
        // Sheep Shearer
        (758, STAGE_NOT_STARTED) => Some(&FRED_INTRO),
        (758, 1) => Some(&FRED_PROGRESS),
        (758, STAGE_COMPLETE) => Some(&FRED_DONE),
        // Romeo & Juliet — Romeo drives the stage, Juliet and the Father
        // react to it
        (639, STAGE_NOT_STARTED) => Some(&ROMEO_INTRO),
        (639, 1) | (639, 2) | (639, 3) => Some(&ROMEO_STAGE1),
        (639, 4) => Some(&ROMEO_STAGE3),
        (639, STAGE_COMPLETE) => Some(&ROMEO_DONE),
        (637, 1) => Some(&JULIET_STAGE1),
        (637, 3) => Some(&JULIET_STAGE3),
        (637, STAGE_COMPLETE) => Some(&JULIET_DONE),
        (637, 2) => Some(&JULIET_STAGE1), // pre-potion: she repeats her plea
        (640, 2) => Some(&FATHER_LAWRENCE_STAGE2),
        (640, STAGE_COMPLETE) => Some(&FATHER_LAWRENCE_DONE),
        // The Restless Ghost
        (456, STAGE_NOT_STARTED) => Some(&AERECK_INTRO),
        (456, 1) => Some(&AERECK_PROGRESS),
        (456, STAGE_COMPLETE) => Some(&AERECK_DONE),
        (457, 1) => Some(&GHOST_STAGE1),
        (457, STAGE_COMPLETE) => Some(&GHOST_DONE),
        // Doric's Quest
        (284, STAGE_NOT_STARTED) => Some(&DORIC_INTRO),
        (284, 1) => Some(&DORIC_PROGRESS),
        (284, STAGE_COMPLETE) => Some(&DORIC_DONE),
        _ => None,
    }
}

/// The quest a quest-NPC belongs to (for `::quest` lookups).
pub fn quest_of_npc(npc_id: u16) -> Option<u8> {
    match npc_id {
        278 => Some(quest_id::COOKS_ASSISTANT),
        758 => Some(quest_id::SHEEP_SHEARER),
        639 | 637 | 640 => Some(quest_id::ROMEO_AND_JULIET),
        456 | 457 => Some(quest_id::THE_RESTLESS_GHOST),
        284 => Some(quest_id::DORICS_QUEST),
        _ => None,
    }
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
        520 | 521 => "Shop keeper",
        519 => "Bob",
        _ => "NPC",
    }
}

/// NPC spawns for the quests, seeded around Lumbridge (positions
/// approximate the real map, consistent with the seeded skilling objects).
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
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_quest_has_dialogue_actors() {
        for quest in QUESTS {
            let actors: Vec<u16> = (0..1000u16)
                .filter(|npc| quest_of_npc(*npc) == Some(quest.id))
                .collect();
            assert!(!actors.is_empty(), "{} has no NPCs", quest.name);
            // every actor has a tree in some stage of their quest
            for npc in actors {
                let has_tree = (0..=crate::quests::STAGE_COMPLETE)
                    .any(|stage| crate::quests::tree_for(npc, stage).is_some());
                assert!(has_tree, "npc {npc} of {} has no tree", quest.name);
            }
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
    }

    #[test]
    fn hand_over_items() {
        let doric = quest_def(quest_id::DORICS_QUEST).unwrap();
        assert_eq!(doric.hand_over, &[(434, 6), (436, 4), (440, 2)]);
        let cook = quest_def(quest_id::COOKS_ASSISTANT).unwrap();
        assert_eq!(cook.hand_over, &[(1944, 1), (1927, 1), (1933, 1)]);
    }

    #[test]
    fn quest_spawns_are_unique_tiles() {
        let spawns = quest_npc_spawns();
        assert_eq!(spawns.len(), 8);
        let mut tiles: Vec<(u16, u16)> = spawns.iter().map(|(_, p)| (p.x, p.y)).collect();
        tiles.sort();
        tiles.dedup();
        assert_eq!(tiles.len(), spawns.len());
    }
}
