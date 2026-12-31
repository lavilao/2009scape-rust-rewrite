//! Gertrude's Cat, pinned 2009Scape revision 88f3482.
use super::*;
pub const ID: u8 = 27;
pub const GERTRUDE: Step = talk(
    780,
    "Gertrude",
    3150,
    3413,
    "Help Gertrude find Fluffs, her missing cat, west of Varrock.",
);
pub const ACTORS: &[(Step,u8)] = &[
    (GERTRUDE,0),
    (talk(781,"Shilop",3221,3434,"Pay either son 100 coins to learn where Fluffs went."),0),
    (talk(783,"Wilough",3220,3434,"The boys' play area is the lumber yard beyond the Jolly Boar Inn."),0),
    (talk(2997,"Fluffs",3308,3511,"Fluffs is upstairs in the lumber yard. Try picking her up, then offer milk and a seasoned sardine."),1),
    (talk(767,"Mewing crate",3305,3505,"Search nearby crates for the missing kitten."),0),
];
// Scenery access tiles are curated because the source plugins only specify IDs.
pub const OBJECTS: &[(Step, u8)] = &[
    (
        inspect(
            31155,
            "Doogle bush",
            3152,
            3404,
            "Pick doogle leaves and use them on a raw sardine.",
        ),
        0,
    ),
    (
        inspect(
            31149,
            "Broken fence",
            3295,
            3498,
            "Squeeze under the broken lumber yard fence.",
        ),
        0,
    ),
    (
        inspect(
            2620,
            "Crate",
            3305,
            3506,
            "Search the lumber yard crates. Listen for kittens mewing, then search again.",
        ),
        0,
    ),
    (
        inspect(
            1747,
            "Lumber yard ladder",
            3309,
            3510,
            "Climb to Fluffs upstairs.",
        ),
        0,
    ),
    (
        inspect(
            1746,
            "Lumber yard ladder",
            3309,
            3510,
            "Climb down to search the crates.",
        ),
        1,
    ),
];
const STEPS: [Step; 61] = {
    let mut s = [GERTRUDE; 61];
    s[10]=talk(781,"Shilop or Wilough",3221,3434,"Speak to Shilop or Wilough in Varrock market. Pay 100 coins for the location of their secret play area.");
    s[20]=talk(2997,"Fluffs",3308,3511,"Go beyond the Jolly Boar Inn. Squeeze under the lumber yard fence at 3295,3498, climb the ladder at 3309,3510, then give Fluffs a bucket of milk.");
    s[30]=talk(2997,"Fluffs",3308,3511,"Fluffs is hungry. Pick doogle leaves behind Gertrude's house and use them on a raw sardine. Give Fluffs the seasoned sardine.");
    s[40]=inspect(2620,"Crates",3305,3506,"Fluffs is afraid to leave. Search the downstairs crates until you hear kittens mewing, then search again to find her kitten.");
    s[50]=talk(2997,"Fluffs",3308,3511,"Return the kitten to Fluffs upstairs. If lost, search the crates again. A kitten in your bank must be withdrawn first.");
    s[60] = GERTRUDE;
    s
};
pub const QUEST: Adventure = quest(
    ID,
    "Gertrude's Cat",
    1,
    &[(COOKING, 1525)],
    &[(1555, 1), (1897, 1), (2003, 1)],
    &STEPS,
);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_stages_and_real_actor_object_item_ids_are_registered() {
        assert_eq!(super::super::find(ID).unwrap().name, "Gertrude's Cat");
        for stage in [0, 10, 20, 30, 40, 50, 60] {
            assert!(!QUEST.steps[stage].text.is_empty());
        }
        for (s, _) in ACTORS {
            assert!(super::super::actor(s.id).is_some());
        }
        for (s, _) in OBJECTS {
            assert!(super::super::scenery(s.id).is_some());
        }
        for id in [1552, 1555, 1556, 1557, 1558, 1559, 1560, 1573, 13236] {
            assert!(super::super::item_label(id).is_some());
        }
        assert_eq!(QUEST.qp, 1);
        assert_eq!(QUEST.xp, [(COOKING, 1525)]);
    }
}
