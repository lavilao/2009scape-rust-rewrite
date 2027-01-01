//! Nature Spirit, pinned 2009Scape 88f3482. Stages are original source values.
use super::*;
pub const ID: u8 = 40;
pub const DREZEL: Step = talk(7707, "Drezel", 3440, 9895, "Ask Drezel beneath the temple to look for Filliman Tarlock in Mort Myre. Complete The Restless Ghost and Priest in Peril first.");
pub const FILLIMAN: Step = talk(
    1050,
    "Filliman Tarlock",
    3440,
    3336,
    "Wear a ghostspeak amulet to understand Filliman's spirit.",
);
pub const SPIRIT: Step = talk(
    1051,
    "Nature Spirit",
    3440,
    9738,
    "Enter the grotto and speak to Filliman's transformed spirit on plane 1.",
);
/// Definition only: revealed ghasts are dynamically created with an owner.
pub const REVEALED: Step = defeat(
    1053,
    "Ghast",
    3420,
    3442,
    "Only the player who revealed this ghast may attack it.",
);
/// Definition only: do not spawn these alongside their unbloomed counterparts.
pub const TRANSFORMS: &[Step] = &[
    inspect(3509, "Fungi on log", 3447, 3401, "Pick a Mort Myre fungus."),
    inspect(3511, "Budding branch", 3448, 3401, "Pick a Mort Myre stem."),
    inspect(3513, "Blooming bush", 3447, 3403, "Pick a Mort Myre pear."),
];
pub const ACTORS: &[(Step, u8)] = &[
    (DREZEL, 0), (FILLIMAN, 0), (SPIRIT, 1),
    (talk(458,"Father Urhney",3148,3175,"Recover a lost ghostspeak amulet after The Restless Ghost. Withdraw a banked amulet first."),0),
    (talk(545, "Dommik", 3322, 3195, "Buy a sickle mould for 10 coins, then cast a silver bar at a furnace with level 18 Crafting."), 0),
    // These three positions are also in the pinned npc_spawns.json.
    (talk(1052, "Ghast", 3420, 3442, "Use one charged druid pouch charge to reveal an attackable ghast."), 0),
    (talk(1052, "Ghast", 3429, 3436, "Reveal a ghast with a charged druid pouch."), 0),
    (talk(1052, "Ghast", 3439, 3437, "Reveal a ghast with a charged druid pouch."), 0),
];
/// 62300 maps the original washing-bowl ground pickup to a native scenery click.
/// The bloom plants, furnace and silver rock use curated native placements.
pub const OBJECTS: &[(Step, u8)] = &[
    (inspect(62300, "Washing bowl", 3437, 3337, "Lift the washing bowl to find a mirror beneath it."), 0),
    (inspect(3517, "Grotto tree", 3440, 3337, "Search the knot in the tree for Filliman's journal."), 0),
    (inspect(3516, "Grotto entrance", 3439, 3337, "Enter after solving the three-stone ritual."), 0),
    (inspect(3527, "Nature stone", 3439, 3336, "Place a Mort Myre fungus on this stone."), 0),
    (inspect(3528, "Faith stone", 3440, 3335, "Stand exactly on this stone when asking Filliman to cast the ritual."), 0),
    (inspect(3529, "Spirit stone", 3441, 3336, "Place a used bloom spell on this stone."), 0),
    (inspect(3520, "Grotto altar", 3440, 9738, "Search to witness Filliman's final transformation."), 0),
    (inspect(3521, "Altar of nature", 3440, 9738, "Dip a replacement silver sickle in the grotto waters."), 1),
    (inspect(3525, "Grotto exit", 3442, 9733, "Return to the swamp."), 0),
    (inspect(3526, "Grotto exit", 3442, 9733, "Return to the swamp."), 1),
    (inspect(3506, "Swamp gate", 3444, 3457, "Start Nature Spirit before entering Mort Myre."), 0),
    (inspect(3508, "Rotting log", 3447, 3401, "Cast bloom nearby, then pick the fungus."), 0),
    (inspect(3510, "Rotting branch", 3448, 3401, "Cast bloom nearby, then pick the stem."), 0),
    (inspect(3512, "A small bush", 3447, 3403, "Cast bloom nearby, then pick the pear."), 0),
    (inspect(2100, "Silver rocks", 3298, 3290, "Mine silver with level 20 Mining and a pickaxe."), 0),
    (inspect(11009, "Furnace", 3225, 3199, "Smelt silver ore at level 20 Smithing, or cast a silver bar using a sickle mould at level 18 Crafting."), 0),
];
pub const ITEMS: &[(u16, &str)] = &[
    (2957, "Druid pouch (empty)"),
    (2958, "Druid pouch"),
    (2959, "Rotten food"),
    (2961, "Silver sickle"),
    (2963, "Silver sickle (b)"),
    (2964, "Washing bowl"),
    (2966, "Mirror"),
    (2967, "Journal"),
    (2968, "Druidic spell"),
    (2969, "A used spell"),
    (2970, "Mort Myre fungus"),
    (2972, "Mort Myre stem"),
    (2974, "Mort Myre pear"),
    (2976, "Sickle mould"),
    (442, "Silver ore"),
    (2355, "Silver bar"),
];
const STEPS: [Step; 76] = {
    let mut s = [DREZEL; 76];
    s[5] = talk(
        7707,
        "Drezel",
        3440,
        9895,
        "Drezel has given me three meat pies and three apple pies. Agree to look for Filliman.",
    );
    s[10] = FILLIMAN;
    s[15] = talk(
        1050,
        "Filliman Tarlock",
        3440,
        3336,
        "The apparition is a ghost. Wear the ghostspeak amulet and speak again.",
    );
    s[20] = inspect(62300, "Washing bowl", 3437, 3337, "Find the mirror beneath the washing bowl and show it to Filliman. He does not believe he is dead.");
    s[25] = inspect(
        3517,
        "Grotto tree",
        3440,
        3337,
        "Search the knot in the grotto tree. Give Filliman the journal.",
    );
    s[30] = talk(
        1050,
        "Filliman Tarlock",
        3440,
        3336,
        "Offer to help Filliman become a nature spirit.",
    );
    s[35] = talk(
        7707,
        "Drezel",
        3440,
        9895,
        "Ask Drezel to bless me before casting Filliman's bloom scroll.",
    );
    s[40] = talk(
        7707,
        "Drezel",
        3440,
        9895,
        "Finish speaking to Drezel after receiving his blessing.",
    );
    s[45] = talk(1050, "Filliman Tarlock", 3440, 3336, "Cast the bloom scroll near a rotting swamp plant with at least one Prayer point. Pick a fungus and show Filliman. Keep the used scroll.");
    s[50] = talk(1050, "Filliman Tarlock", 3440, 3336, "Place fungus on the nature stone (3439,3336) and the used scroll on the spirit stone (3441,3336). Stand exactly at 3440,3335 and ask Filliman to cast the ritual. I am the blessed person with faith.");
    s[55] = inspect(
        3520,
        "Grotto altar",
        3440,
        9738,
        "Enter the grotto, then search its altar to witness the transformation.",
    );
    s[60] = SPIRIT;
    s[65] = talk(1051, "Nature Spirit", 3440, 9738, "Bring an unblessed silver sickle in my inventory for the nature spirit to bless. Craft one with a silver bar, sickle mould, furnace and level 18 Crafting.");
    s[70] = talk(
        1051,
        "Nature Spirit",
        3440,
        9738,
        "Speak again to receive a druid pouch and learn to defeat ghasts.",
    );
    s[75] = talk(1051, "Nature Spirit", 3440, 9738, "Use the blessed sickle's bloom near swamp plants. Fill a pouch with three fungi, three stems or three pears (3, 6 or 9 charges). Reveal and kill three ghasts, then report to the nature spirit.");
    s
};
pub const QUEST: Adventure = quest(
    ID,
    "Nature Spirit",
    2,
    &[(CRAFTING, 3000), (HITPOINTS, 2000), (DEFENCE, 2000)],
    &[],
    &STEPS,
)
.gates(0, &[3, 204], &[]);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_definition_and_native_id() {
        assert_eq!(ID, 40);
        assert_eq!(super::super::find(ID).unwrap().steps.len(), 76);
        assert_eq!(super::super::actor(1053).unwrap().kind, Kind::Defeat);
        for id in [3509, 3511, 3513, 62300] {
            assert!(super::super::scenery(id).is_some());
        }
        for &(id, _) in ITEMS {
            assert!(super::super::item_label(id).is_some());
        }
        assert_eq!(QUEST.requires, [3, 204]);
        assert!(
            QUEST.skills.is_empty(),
            "18 Crafting is an advantage, not a start gate"
        );
        assert_eq!(QUEST.qp, 2);
        assert_eq!(
            QUEST.xp,
            [(CRAFTING, 3000), (HITPOINTS, 2000), (DEFENCE, 2000)]
        );
        assert!(
            QUEST.items.is_empty(),
            "sickle and pouch are earned before completion"
        );
        for stage in [0, 5, 10, 15, 20, 25, 30, 35, 40, 45, 50, 55, 60, 65, 70, 75] {
            assert!(!QUEST.steps[stage].text.is_empty());
        }
    }
}
