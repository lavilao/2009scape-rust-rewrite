//! Tribal Totem, pinned source stages. See docs/quests/tribal-totem.md.
use super::*;
pub const ID: u8 = 39;
pub const ACTORS: &[(Step, u8)] = &[
    (
        talk(
            846,
            "Kangai Mau",
            2787,
            3184,
            "Recover the Rantuki tribal totem from Lord Handelmort.",
        ),
        0,
    ),
    (
        talk(
            843,
            "R.P.D.T. employee",
            2644,
            3274,
            "Ask for delivery of the labelled crate.",
        ),
        0,
    ),
    (
        talk(
            843,
            "R.P.D.T. employee",
            2644,
            3276,
            "Ask for delivery of the labelled crate.",
        ),
        0,
    ),
    (
        talk(
            843,
            "R.P.D.T. employee",
            2647,
            3271,
            "Ask for delivery of the labelled crate.",
        ),
        0,
    ),
    (
        talk(
            844,
            "Wizard Cromperty",
            2683,
            3323,
            "Teleport to the experimental block.",
        ),
        0,
    ),
    (
        talk(845, "Horacio", 2635, 3311, "Ask about mansion security."),
        0,
    ),
];
// Source scenery identities, curated native placements (cache geometry unavailable).
pub const OBJECTS: &[(Step, u8)] = &[
    (
        inspect(
            2708,
            "Handelmort's crate",
            2648,
            3277,
            "Peel off the address label.",
        ),
        0,
    ),
    (
        inspect(
            2707,
            "Teleport block crate",
            2648,
            3270,
            "Apply the carried address label.",
        ),
        0,
    ),
    (
        inspect(
            2706,
            "Mansion front door",
            2645,
            3320,
            "Locked until the totem has been recovered.",
        ),
        0,
    ),
    (
        inspect(
            2705,
            "Combination door",
            2631,
            3321,
            "Four independent A-Z letters protect this door.",
        ),
        0,
    ),
    (
        inspect(
            2711,
            "Trapped stairs",
            2629,
            3323,
            "Investigate before climbing.",
        ),
        0,
    ),
    (
        inspect(
            2709,
            "Totem chest",
            2644,
            3323,
            "Open the chest, then search it.",
        ),
        1,
    ),
    (
        inspect(
            2710,
            "Open totem chest",
            2644,
            3323,
            "Search the open chest for the totem.",
        ),
        1,
    ),
    (
        inspect(
            61672,
            "Mansion stairs down",
            2629,
            3325,
            "Return downstairs.",
        ),
        1,
    ),
    (
        inspect(61673, "Sewer ladder", 2641, 9720, "Climb out of the sewer."),
        0,
    ),
];
const STEPS: &[Step] = &[
    ACTORS[0].0,
    OBJECTS[0].0,
    OBJECTS[1].0,
    ACTORS[1].0,
    ACTORS[4].0,
    OBJECTS[3].0,
    OBJECTS[4].0,
    OBJECTS[5].0,
    talk(846, "Kangai Mau", 2787, 3184, "Return the tribal totem.").trade(&[(1857, 1)], &[]),
];
pub const QUEST: Adventure = quest(
    ID,
    "Tribal Totem",
    1,
    &[(THIEVING, 1775)],
    &[(373, 5)],
    STEPS,
)
.gates(0, &[], &[(THIEVING, 21)]);

/// Private native journal snapshot; bits: book, door, stairs, chest.
pub const OPCODE_VIEW: u8 = 136;
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct View {
    pub book_read: bool,
    pub door_unlocked: bool,
    pub stairs_checked: bool,
    pub chest_open: bool,
}
impl View {
    pub fn encode(self) -> Vec<u8> {
        vec![
            OPCODE_VIEW,
            u8::from(self.book_read)
                | u8::from(self.door_unlocked) << 1
                | u8::from(self.stairs_checked) << 2
                | u8::from(self.chest_open) << 3,
        ]
    }
    pub fn decode(p: &[u8]) -> Option<Self> {
        if p.len() != 1 || p[0] > 15 {
            return None;
        }
        Some(Self {
            book_read: p[0] & 1 != 0,
            door_unlocked: p[0] & 2 != 0,
            stairs_checked: p[0] & 4 != 0,
            chest_open: p[0] & 8 != 0,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tribal_totem_catalog_and_view() {
        assert_eq!(QUEST.qp, 1);
        assert_eq!(QUEST.xp, &[(THIEVING, 1775)]);
        assert_eq!(QUEST.items, &[(373, 5)]);
        assert_eq!(QUEST.skills, &[(THIEVING, 21)]);
        for bits in 0..16 {
            let v = View::decode(&[bits]).unwrap();
            assert_eq!(v.encode(), vec![136, bits]);
        }
        for bad in [&[][..], &[16], &[0, 0]] {
            assert!(View::decode(bad).is_none());
        }
    }
}
