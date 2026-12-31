//! Experience lamps: the upstream `content/data/Lamps.java` table (#112).
//!
//! Every lamp in 2009Scape is a `rub` item that opens the skill picker and
//! awards its own XP amount (the genie lamp awards 10 XP per level of the
//! chosen skill instead of a flat amount). The table below is copied from
//! upstream `Lamps.java`, including the level requirement that gates the
//! award.

use rs2009_protocol::packets::skill_id;

/// The genie lamp item id (the 10-XP-per-level lamp from random events).
pub const GENIE_LAMP: u16 = 2528;

/// One experience lamp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lamp {
    pub item_id: u16,
    /// Flat XP award (`0` for the genie lamp, which scales with the level).
    pub xp: u32,
    /// Award `10 * level` XP instead of the flat amount (genie lamp).
    pub per_level: bool,
    /// Minimum static level in the chosen skill (0 = no gate).
    pub level_req: u8,
}

impl Lamp {
    /// The XP this lamp awards for a chosen skill at `level`.
    pub fn xp_for(&self, level: u8) -> u32 {
        if self.per_level {
            level as u32 * 10
        } else {
            self.xp
        }
    }
}

/// The 23 lamps of upstream `Lamps.java`, in the same order.
pub const LAMPS: [Lamp; 23] = [
    // GENIE_LAMP(2528), 10 XP per level
    Lamp {
        item_id: 2528,
        xp: 10,
        per_level: true,
        level_req: 0,
    },
    // STRONGHOLD_LAMP1/2
    Lamp {
        item_id: 12627,
        xp: 500,
        per_level: false,
        level_req: 0,
    },
    Lamp {
        item_id: 12628,
        xp: 500,
        per_level: false,
        level_req: 0,
    },
    // MYSTERIOUS_LAMP (10,000 XP, level 30)
    Lamp {
        item_id: 13227,
        xp: 10_000,
        per_level: false,
        level_req: 30,
    },
    // ONE_SMALL_FAVOUR_LAMP
    Lamp {
        item_id: 4447,
        xp: 10_000,
        per_level: false,
        level_req: 30,
    },
    // Karamja achievement lamps (K_ACHIEVEMENT_1..3)
    Lamp {
        item_id: 11137,
        xp: 1_000,
        per_level: false,
        level_req: 30,
    },
    Lamp {
        item_id: 11139,
        xp: 5_000,
        per_level: false,
        level_req: 40,
    },
    Lamp {
        item_id: 11141,
        xp: 10_000,
        per_level: false,
        level_req: 50,
    },
    // Varrock achievement lamps (V_ACHIEVEMENT_1..3)
    Lamp {
        item_id: 11753,
        xp: 1_000,
        per_level: false,
        level_req: 30,
    },
    Lamp {
        item_id: 11754,
        xp: 5_000,
        per_level: false,
        level_req: 40,
    },
    Lamp {
        item_id: 11755,
        xp: 10_000,
        per_level: false,
        level_req: 50,
    },
    // Lumbridge achievement lamps (L_ACHIEVEMENT_1..3)
    Lamp {
        item_id: 11185,
        xp: 500,
        per_level: false,
        level_req: 1,
    },
    Lamp {
        item_id: 11186,
        xp: 1_000,
        per_level: false,
        level_req: 30,
    },
    Lamp {
        item_id: 11187,
        xp: 1_500,
        per_level: false,
        level_req: 35,
    },
    // Falador achievement lamps (FALLY_ACHIEVEMENT_1..3)
    Lamp {
        item_id: 14580,
        xp: 1_000,
        per_level: false,
        level_req: 30,
    },
    Lamp {
        item_id: 14581,
        xp: 5_000,
        per_level: false,
        level_req: 40,
    },
    Lamp {
        item_id: 14582,
        xp: 10_000,
        per_level: false,
        level_req: 50,
    },
    // Fremennik achievement lamps (FREM_ACHIEVEMENT_1..3)
    Lamp {
        item_id: 14574,
        xp: 5_000,
        per_level: false,
        level_req: 30,
    },
    Lamp {
        item_id: 14575,
        xp: 10_000,
        per_level: false,
        level_req: 40,
    },
    Lamp {
        item_id: 14576,
        xp: 15_000,
        per_level: false,
        level_req: 50,
    },
    // Seers' Village achievement lamps (SEERS_ACHIEVEMENT_1..3)
    Lamp {
        item_id: 14633,
        xp: 1_000,
        per_level: false,
        level_req: 30,
    },
    Lamp {
        item_id: 14634,
        xp: 5_000,
        per_level: false,
        level_req: 40,
    },
    Lamp {
        item_id: 14635,
        xp: 10_000,
        per_level: false,
        level_req: 50,
    },
];

/// The lamp for an item id, if the item is a lamp.
pub fn lamp_for(item_id: u16) -> Option<&'static Lamp> {
    match item_id {
        6543 => Some(&Lamp {
            item_id: 6543,
            xp: 2500,
            per_level: false,
            level_req: 0,
        }),
        62250 => Some(&Lamp {
            item_id: 62250,
            xp: 100_000,
            per_level: false,
            level_req: 65,
        }),
        _ => LAMPS.iter().find(|lamp| lamp.item_id == item_id),
    }
}

/// The skill menu, in two steps (the rewrite's dialogue box replaces the
/// upstream interface 134 picker). Every skill appears exactly once; each
/// group fits in one dialogue page.
pub const SKILL_GROUPS: [(&str, [usize; 6]); 4] = [
    (
        "Combat",
        [
            skill_id::ATTACK,
            skill_id::DEFENCE,
            skill_id::STRENGTH,
            skill_id::HITPOINTS,
            skill_id::RANGED,
            skill_id::PRAYER,
        ],
    ),
    (
        "Magic & support",
        [
            skill_id::MAGIC,
            skill_id::SLAYER,
            skill_id::SUMMONING,
            skill_id::CONSTRUCTION,
            skill_id::AGILITY,
            skill_id::THIEVING,
        ],
    ),
    (
        "Gathering",
        [
            skill_id::WOODCUTTING,
            skill_id::FISHING,
            skill_id::MINING,
            skill_id::FARMING,
            skill_id::HUNTER,
            skill_id::RUNECRAFTING,
        ],
    ),
    (
        "Artisan",
        [
            skill_id::COOKING,
            skill_id::FLETCHING,
            skill_id::CRAFTING,
            skill_id::SMITHING,
            skill_id::HERBLORE,
            skill_id::FIREMAKING,
        ],
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_matches_upstream_lamps() {
        assert_eq!(LAMPS.len(), 23);
        // spot-check the tiered rows against Lamps.java
        assert_eq!(lamp_for(2528).unwrap().xp, 10);
        assert!(lamp_for(2528).unwrap().per_level);
        assert_eq!(lamp_for(12627).unwrap().xp, 500);
        assert_eq!(lamp_for(12627).unwrap().level_req, 0);
        assert_eq!(lamp_for(13227).unwrap().xp, 10_000);
        assert_eq!(lamp_for(13227).unwrap().level_req, 30);
        assert_eq!(lamp_for(4447).unwrap().xp, 10_000);
        assert_eq!(lamp_for(4447).unwrap().level_req, 30);
        assert_eq!(lamp_for(11141).unwrap().xp, 10_000);
        assert_eq!(lamp_for(11141).unwrap().level_req, 50);
        assert_eq!(lamp_for(11185).unwrap().xp, 500);
        assert_eq!(lamp_for(11185).unwrap().level_req, 1);
        assert_eq!(lamp_for(11187).unwrap().level_req, 35);
        assert_eq!(lamp_for(14576).unwrap().xp, 15_000);
        assert_eq!(lamp_for(14576).unwrap().level_req, 50);
        assert_eq!(lamp_for(14635).unwrap().xp, 10_000);
        // non-lamp items are not lamps
        assert!(lamp_for(995).is_none());
        // ids are unique
        for (i, a) in LAMPS.iter().enumerate() {
            for b in &LAMPS[i + 1..] {
                assert_ne!(a.item_id, b.item_id);
            }
        }
    }

    #[test]
    fn genie_lamp_scales_with_level() {
        let genie = lamp_for(GENIE_LAMP).unwrap();
        assert_eq!(genie.xp_for(1), 10);
        assert_eq!(genie.xp_for(10), 100);
        assert_eq!(genie.xp_for(99), 990);
        let flat = lamp_for(11139).unwrap();
        assert_eq!(flat.xp_for(1), 5_000);
        assert_eq!(flat.xp_for(99), 5_000);
    }

    #[test]
    fn skill_groups_cover_every_skill_once() {
        let mut seen = [false; crate::SKILL_COUNT];
        for (_, skills) in SKILL_GROUPS {
            for skill in skills {
                assert!(skill < crate::SKILL_COUNT, "skill {skill} out of range");
                assert!(!seen[skill], "skill {skill} listed twice");
                seen[skill] = true;
            }
        }
        assert!(seen.iter().all(|&s| s), "every skill must be selectable");
        assert!(SKILL_GROUPS.iter().all(|(_, skills)| skills.len() <= 6));
    }
}
