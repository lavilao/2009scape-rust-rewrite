//! Capes of accomplishment shared by the native shop, equipment and emotes.
use crate::packets::skill_id as skill;

/// Right-click a master independently of their quest, trade or Slayer dialogue.
pub const OPEN_SHOP: u8 = 122;
pub fn open_shop(index: u16) -> Vec<u8> {
    let [hi, lo] = index.to_be_bytes();
    vec![OPEN_SHOP, hi, lo]
}

pub const DIARY: u16 = 61300;
pub const MAX: u16 = 61302;
pub const WILFRED: u16 = 61304;
pub const TWIGGY: u16 = 61305;
pub const MAX_MASTER: u16 = 61306;

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Requirement {
    Skill(usize),
    Quest,
    Diaries,
    Max,
}

#[derive(Debug, Copy, Clone)]
pub struct Cape {
    pub requirement: Requirement,
    pub master: u16,
    pub seller: &'static str,
    pub base: u16,
    pub sequence: u16,
    pub name: &'static str,
    pub hood_name: &'static str,
    pub trim_name: Option<&'static str>,
}

impl Cape {
    pub fn trimmed(self) -> Option<u16> {
        self.trim_name.map(|_| self.base + 1)
    }
    pub fn hood(self) -> u16 {
        self.base + if self.trim_name.is_some() { 2 } else { 1 }
    }
    pub fn price(self) -> u32 {
        if self.requirement == Requirement::Max {
            2_376_000
        } else {
            99_000
        }
    }
    pub fn label(self, id: u16) -> Option<&'static str> {
        if id == self.base {
            Some(self.name)
        } else if id == self.hood() {
            Some(self.hood_name)
        } else if self.trimmed() == Some(id) {
            self.trim_name
        } else {
            None
        }
    }
}

macro_rules! skill_cape {
    ($skill:ident, $name:literal, $master:literal, $npc:expr, $item:literal, $sequence:literal) => {
        Cape {
            requirement: Requirement::Skill(skill::$skill),
            seller: $master,
            master: $npc,
            base: $item,
            sequence: $sequence,
            name: concat!($name, " cape"),
            hood_name: concat!($name, " hood"),
            trim_name: Some(concat!($name, " cape(t)")),
        }
    };
}

// Item order in the 530 configs is different from the skill indices on the wire.
#[rustfmt::skip]
pub const CAPES: [Cape; skill::COUNT + 3] = [
    skill_cape!(ATTACK, "Attack", "Ajjat", 4288, 9747, 4959),
    skill_cape!(STRENGTH, "Strength", "Sloane", 4297, 9750, 4981),
    skill_cape!(DEFENCE, "Defence", "Harlan", 705, 9753, 4961),
    skill_cape!(RANGED, "Ranging", "Armour salesman", 682, 9756, 4973),
    skill_cape!(PRAYER, "Prayer", "Brother Jered", 802, 9759, 4979),
    skill_cape!(MAGIC, "Magic", "Robe Store owner", 1658, 9762, 4939),
    skill_cape!(RUNECRAFTING, "Runecraft", "Aubury", 553, 9765, 4947),
    skill_cape!(HITPOINTS, "Hitpoints", "Surgeon General Tafani", 961, 9768, 4971),
    skill_cape!(AGILITY, "Agility", "Cap'n Izzy No-Beard", 437, 9771, 4977),
    skill_cape!(HERBLORE, "Herblore", "Kaqemeex", 455, 9774, 4969),
    skill_cape!(THIEVING, "Thieving", "Martin Thwait", 2270, 9777, 4965),
    skill_cape!(CRAFTING, "Crafting", "Master Crafter", 805, 9780, 4949),
    skill_cape!(FLETCHING, "Fletching", "Hickton", 575, 9783, 4937),
    skill_cape!(SLAYER, "Slayer", "Duradel", 8275, 9786, 4967),
    skill_cape!(CONSTRUCTION, "Construction", "Estate agent", 4247, 9789, 4953),
    skill_cape!(MINING, "Mining", "Dwarf", 3295, 9792, 4941),
    skill_cape!(SMITHING, "Smithing", "Thurgo", 604, 9795, 4943),
    skill_cape!(FISHING, "Fishing", "Master fisher", 308, 9798, 4951),
    skill_cape!(COOKING, "Cooking", "Head chef", 847, 9801, 4955),
    skill_cape!(FIREMAKING, "Firemaking", "Ignatius Vulcan", 4946, 9804, 4975),
    skill_cape!(WOODCUTTING, "Woodcutting", "Wilfred", WILFRED, 9807, 4957),
    skill_cape!(FARMING, "Farming", "Martin the Master Gardener", 3299, 9810, 4963),
    skill_cape!(HUNTER, "Hunter", "Hunting expert", 5113, 9948, 5158),
    skill_cape!(SUMMONING, "Summoning", "Pikkupstix", 6971, 12169, 8525),
    Cape { requirement: Requirement::Quest, master: 3820, seller: "Wise Old Man", base: 9813, sequence: 4945, name: "Quest point cape", hood_name: "Quest point hood", trim_name: None },
    // Native additions use distinct gestures already supported by the client.
    Cape { requirement: Requirement::Diaries, master: TWIGGY, seller: "Twiggy O'Korn", base: DIARY, sequence: 9990, name: "Diary cape", hood_name: "Diary hood", trim_name: None },
    Cape { requirement: Requirement::Max, master: MAX_MASTER, seller: "Max", base: MAX, sequence: 11044, name: "Max cape", hood_name: "Max hood", trim_name: None },
];

pub fn master(npc: u16) -> Option<&'static Cape> {
    CAPES.iter().find(|c| c.master == npc)
}
pub fn item(id: u16) -> Option<&'static Cape> {
    CAPES.iter().find(|c| (c.base..=c.hood()).contains(&id))
}
pub fn worn(id: u16) -> Option<&'static Cape> {
    item(id).filter(|c| c.hood() != id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    #[test]
    fn capes_cover_every_skill_and_hoods_cannot_emote() {
        let mut skills = HashSet::new();
        let mut items = HashSet::new();
        let mut sequences = HashSet::new();
        for c in CAPES {
            assert_eq!(master(c.master).unwrap().base, c.base);
            assert!(sequences.insert(c.sequence));
            assert!(worn(c.hood()).is_none());
            for id in c.base..=c.hood() {
                assert!(items.insert(id));
                assert!(item(id).unwrap().label(id).is_some());
            }
            if let Requirement::Skill(s) = c.requirement {
                assert!(s < skill::COUNT && skills.insert(s));
                assert_eq!(worn(c.trimmed().unwrap()).unwrap().sequence, c.sequence);
            } else {
                assert_eq!(c.trimmed(), None);
            }
        }
        assert_eq!(skills.len(), skill::COUNT);
        assert_eq!(open_shop(0x1234), [OPEN_SHOP, 0x12, 0x34]);
    }
}
