//! Seven independent source attributes; private journal snapshot, no fixed reward.
use super::*;
pub const ID: u8 = 68;
pub const ROD: usize = 0;
pub const FIST: usize = 1;
pub const HERBLORE: usize = 2;
pub const SPEAR: usize = 3;
pub const HASTA: usize = 4;
pub const BOW: usize = 5;
pub const PYRE: usize = 6;
pub const NAMES: [&str; 7] = [
    "Heavy rod fishing",
    "Barehand fishing",
    "Potion mixes",
    "Spears",
    "Hastas",
    "Bow fires",
    "Pyre ships",
];
pub const TASKS: [&str; 7] = [
    "Catch a leaping fish with the heavy rod (48 Fishing, 15 Strength/Agility).",
    "Catch a tuna, swordfish or shark without carrying/equipping a harpoon (55/70/96 Fishing, 35/50/76 Strength).",
    "Make an attack mix (2) using roe/caviar and attack potion (2); bring it to Otto (4 Herblore).",
    "Meet Otto's spear prerequisites (15 Agility, 30 Cooking, 65 Fishing, Jungle Potion and 6 QP), then forge a spear with hammer, matching bar and logs.",
    "After reporting your spear, learn to forge a hasta at the same anvil. Making one permits equipping hastas.",
    "Use a strung ordinary bow on oak logs (35 Firemaking).",
    "Construct a pyre ship with chewed bones, logs, an axe and tinderbox/bow. Mangled bones do not complete training.",
];
// Source IDs; explicit native placements, documented in the source ledger.
pub const ACTORS: &[(Step, u8)] = &[
    (
        talk(
            2725,
            "Otto Godblessed",
            2500,
            3488,
            "Choose a training topic or report a demonstration.",
        ),
        0,
    ),
    (
        talk(
            2722,
            "Leaping fishing spot",
            2504,
            3494,
            "Fish with a heavy rod and bait.",
        ),
        0,
    ),
    (
        talk(
            312,
            "Tuna and swordfish spot",
            2925,
            3176,
            "Harpoon, or use your hands after Otto's lesson.",
        ),
        0,
    ),
    (
        talk(
            313,
            "Shark fishing spot",
            2603,
            3422,
            "Harpoon, or use your hands after Otto's lesson.",
        ),
        0,
    ),
    (
        defeat(
            5363,
            "Mithril dragon",
            1770,
            5355,
            "Chewed bones are an uncommon source drop.",
        ),
        1,
    ),
];
pub const OBJECTS: &[(Step, u8)] = &[
    (
        inspect(
            25268,
            "Barbarian bed",
            2498,
            3487,
            "Search for a heavy rod after starting rod training.",
        ),
        0,
    ),
    (
        inspect(
            25349,
            "Barbarian anvil",
            2503,
            3486,
            "Forge one spear or hasta with matching logs and bar.",
        ),
        0,
    ),
    (
        inspect(
            25286,
            "Pyre site",
            2503,
            3498,
            "Construct a ceremonial ship.",
        ),
        0,
    ),
    (
        inspect(
            25274,
            "Whirlpool",
            2511,
            3516,
            "Dive into the Ancient Cavern after beginning pyre training.",
        ),
        0,
    ),
    (
        inspect(
            25216,
            "Cavern log",
            1763,
            5366,
            "Ride the log out of the cavern.",
        ),
        1,
    ),
];
const STEPS: &[Step] = &[talk(
    2725,
    "Otto Godblessed",
    2500,
    3488,
    "Choose a training topic or report a demonstration.",
)];
pub const QUEST: Adventure = quest(ID, "Barbarian Training", 0, &[], &[], STEPS);
/// Private extension; 136/137/138 remain assigned to the prior quest snapshots.
pub const OPCODE_VIEW: u8 = 139;
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct View {
    pub stages: [u8; 7],
    pub prayer_bonus: u32,
    pub spear_rejected: bool,
}
impl View {
    pub fn encode(self) -> Vec<u8> {
        let mut v = vec![OPCODE_VIEW];
        v.extend(self.stages);
        v.extend(self.prayer_bonus.to_be_bytes());
        v.push(u8::from(self.spear_rejected));
        v
    }
    pub fn decode(v: &[u8]) -> Option<Self> {
        if v.len() != 12 || v[..7].iter().any(|&s| s > 3) || v[11] > 1 {
            return None;
        }
        Some(Self {
            stages: v[..7].try_into().ok()?,
            prayer_bonus: u32::from_be_bytes(v[7..11].try_into().ok()?),
            spear_rejected: v[11] != 0,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn barbarian_catalog_and_strict_snapshot() {
        assert!(
            QUEST.skills.is_empty()
                && QUEST.requires.is_empty()
                && QUEST.items.is_empty()
                && QUEST.xp.is_empty()
        );
        assert_eq!(QUEST.qp, 0);
        let view = View {
            stages: [0, 1, 2, 3, 1, 2, 3],
            prayer_bonus: 257,
            spear_rejected: true,
        };
        assert_eq!(View::decode(&view.encode()[1..]), Some(view));
        for v in [
            vec![],
            vec![0; 11],
            vec![0; 13],
            {
                let mut v = vec![0; 12];
                v[0] = 4;
                v
            },
            {
                let mut v = vec![0; 12];
                v[11] = 2;
                v
            },
        ] {
            assert!(View::decode(&v).is_none());
        }
    }
}
