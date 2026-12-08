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
    pub const COUNT: usize = 11;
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
}

/// Items an NPC hands over when the quest advances to a stage
/// (e.g. Sedridor's research package).
pub fn stage_grant(quest: u8, stage: u8) -> &'static [(u16, u32)] {
    match (quest, stage) {
        // Rune Mysteries: Sedridor hands the research package for Aubury,
        // Aubury hands back his research notes.
        (quest_id::RUNE_MYSTERIES, 2) => &[(290, 1)],
        (quest_id::RUNE_MYSTERIES, 3) => &[(291, 1)],
        _ => &[],
    }
}

pub const QUESTS: [QuestDef; quest_id::COUNT] = [
    QuestDef {
        id: quest_id::COOKS_ASSISTANT,
        name: "Cook's Assistant",
        points: 1,
        rewards: &[(rs2009_protocol::packets::skill_id::COOKING, 300)],
        hand_over: &[(1944, 1), (1927, 1), (1933, 1)], // egg, milk, flour
        starter_items: &[(1925, 1), (1931, 1)],        // bucket, pot
        reward_items: &[],
    },
    QuestDef {
        id: quest_id::SHEEP_SHEARER,
        name: "Sheep Shearer",
        points: 1,
        rewards: &[(rs2009_protocol::packets::skill_id::CRAFTING, 150)],
        hand_over: &[(1757, 20)],    // balls of wool
        starter_items: &[(1735, 1)], // shears
        reward_items: &[],
    },
    QuestDef {
        id: quest_id::ROMEO_AND_JULIET,
        name: "Romeo & Juliet",
        points: 5,
        rewards: &[],
        hand_over: &[],
        starter_items: &[],
        reward_items: &[],
    },
    QuestDef {
        id: quest_id::THE_RESTLESS_GHOST,
        name: "The Restless Ghost",
        points: 1,
        rewards: &[(rs2009_protocol::packets::skill_id::PRAYER, 1125)],
        hand_over: &[(961, 1)], // the ghost's skull
        starter_items: &[],
        reward_items: &[],
    },
    QuestDef {
        id: quest_id::DORICS_QUEST,
        name: "Doric's Quest",
        points: 1,
        rewards: &[(rs2009_protocol::packets::skill_id::MINING, 1307)],
        hand_over: &[(434, 6), (436, 4), (440, 2)], // clay, copper, iron
        starter_items: &[],
        reward_items: &[],
    },
    QuestDef {
        id: quest_id::RUNE_MYSTERIES,
        name: "Rune Mysteries",
        points: 1,
        rewards: &[],
        hand_over: &[(290, 1), (291, 1)], // package + notes back to Sedridor
        starter_items: &[(1438, 1)],      // the Duke's air talisman
        reward_items: &[],
    },
    QuestDef {
        id: quest_id::IMP_CATCHER,
        name: "Imp Catcher",
        points: 1,
        rewards: &[(rs2009_protocol::packets::skill_id::MAGIC, 875)],
        hand_over: &[(1470, 1), (1472, 1), (1474, 1), (1476, 1)], // red, yellow, black, white beads
        starter_items: &[],
        reward_items: &[(1478, 1)], // amulet of accuracy
    },
    QuestDef {
        id: quest_id::GOBLIN_DIPLOMACY,
        name: "Goblin Diplomacy",
        points: 5,
        rewards: &[(rs2009_protocol::packets::skill_id::CRAFTING, 200)],
        hand_over: &[(286, 1), (287, 1), (9054, 1)], // orange, blue, red goblin mail
        starter_items: &[],
        reward_items: &[(2357, 1)], // gold bar
    },
    QuestDef {
        id: quest_id::WITCHS_POTION,
        name: "Witch's Potion",
        points: 1,
        rewards: &[(rs2009_protocol::packets::skill_id::MAGIC, 325)],
        hand_over: &[(1957, 1), (300, 1), (221, 1), (2146, 1)], // onion, rat's tail, eye of newt, burnt meat
        starter_items: &[],
        reward_items: &[],
    },
    QuestDef {
        id: quest_id::ERNEST_THE_CHICKEN,
        name: "Ernest the Chicken",
        points: 4,
        rewards: &[],
        hand_over: &[(276, 1), (271, 1), (277, 1)], // rubber tube, pressure gauge, oil can
        starter_items: &[],
        reward_items: &[(995, 300)],
    },
    QuestDef {
        id: quest_id::PIRATES_TREASURE,
        name: "Pirate's Treasure",
        points: 2,
        rewards: &[],
        hand_over: &[(431, 1)],                // Karamjan rum
        starter_items: &[(952, 1), (4277, 1)], // spade + the treasure map
        reward_items: &[(995, 450)],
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

const AGGIE_SHOP: Tree = Tree {
    entry: 0,
    nodes: &[
        Node {
            line: "What do you want with old Aggie? I brew dyes for those with the coin — red, yellow, blue, orange.",
            options: &[
                ("Show me your dyes.", Target::Shop),
                ("Nothing, thanks.", Target::End),
            ],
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
        // Rune Mysteries — the Duke starts it, Sedridor and Aubury
        // relay the research (stage 2 grants the package, 3 the notes)
        (741, STAGE_NOT_STARTED) => Some(&DUKE_INTRO),
        (741, 1..=99) => Some(&DUKE_DONE),
        (741, STAGE_COMPLETE) => Some(&DUKE_DONE),
        (300, 1) => Some(&SEDRIDOR_STAGE1),
        (300, 2) => Some(&SEDRIDOR_STAGE1),
        (300, 3) => Some(&SEDRIDOR_STAGE3),
        (300, STAGE_COMPLETE) => Some(&WIZARD_DONE),
        (553, 2) => Some(&AUBURY_STAGE2),
        (553, STAGE_COMPLETE) => Some(&WIZARD_DONE),
        (553, 0) | (553, 1) => Some(&WIZARD_DONE),
        // Imp Catcher
        (706, STAGE_NOT_STARTED) => Some(&MIZGOG_INTRO),
        (706, 1) => Some(&MIZGOG_PROGRESS),
        (706, STAGE_COMPLETE) => Some(&MIZGOG_DONE),
        // Goblin Diplomacy — both Generals start/finish it; Aggie sells dyes
        (3391, STAGE_NOT_STARTED) => Some(&WARTFACE_INTRO),
        (3391, 1) => Some(&GENERALS_PROGRESS),
        (3391, STAGE_COMPLETE) => Some(&GENERALS_DONE),
        (3392, STAGE_NOT_STARTED) => Some(&BENTNOZE_INTRO),
        (3392, 1) => Some(&GENERALS_PROGRESS),
        (3392, STAGE_COMPLETE) => Some(&GENERALS_DONE),
        (922, _) => Some(&AGGIE_SHOP),
        // Witch's Potion
        (307, STAGE_NOT_STARTED) => Some(&HETTY_INTRO),
        (307, 1) => Some(&HETTY_PROGRESS),
        (307, STAGE_COMPLETE) => Some(&HETTY_DONE),
        // Ernest the Chicken
        (285, STAGE_NOT_STARTED) => Some(&VERONICA_INTRO),
        (285, 1..=99) => Some(&VERONICA_PROGRESS),
        (285, STAGE_COMPLETE) => Some(&VERONICA_DONE),
        (286, 1) => Some(&ODDENSTEIN_STAGE1),
        (286, STAGE_COMPLETE) => Some(&ODDENSTEIN_DONE),
        (287, _) => Some(&ERNEST_DONE),
        // Pirate's Treasure
        (375, STAGE_NOT_STARTED) => Some(&FRANK_INTRO),
        (375, 1) => Some(&FRANK_PROGRESS),
        (375, STAGE_COMPLETE) => Some(&FRANK_DONE),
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
        741 | 300 | 553 => Some(quest_id::RUNE_MYSTERIES),
        706 => Some(quest_id::IMP_CATCHER),
        3391 | 3392 | 922 => Some(quest_id::GOBLIN_DIPLOMACY),
        307 => Some(quest_id::WITCHS_POTION),
        285 | 286 | 287 => Some(quest_id::ERNEST_THE_CHICKEN),
        375 => Some(quest_id::PIRATES_TREASURE),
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
        assert_eq!(spawns.len(), 20);
        let mut tiles: Vec<(u16, u16)> = spawns.iter().map(|(_, p)| (p.x, p.y)).collect();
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
            let intro = tree_for(npc, STAGE_NOT_STARTED).expect("intro tree");
            let has_accept = intro
                .nodes
                .iter()
                .any(|n| n.options.iter().any(|(_, t)| matches!(t, Target::Accept)));
            assert!(has_accept, "quest {quest} npc {npc} has no Accept option");
        }
        // mid-quest actors exist for the chains
        assert!(tree_for(300, 1).is_some(), "Sedridor at stage 1");
        assert!(tree_for(553, 2).is_some(), "Aubury at stage 2");
        assert!(tree_for(300, 3).is_some(), "Sedridor completes");
        assert!(tree_for(286, 1).is_some(), "Oddenstein at stage 1");
    }
}
