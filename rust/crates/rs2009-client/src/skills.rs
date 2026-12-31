//! Client-side skill book (issue #90): the 24 rev-530 skills, the official
//! XP curve and the classic 3x8 stats grid order with the real icon sprites.

/// One skill row of the stats grid.
#[derive(Debug, Clone, Copy)]
pub struct SkillRow {
    /// Protocol skill id (`rs2009_protocol::packets::skill_id`).
    pub id: usize,
    pub name: &'static str,
    /// Index-8 sprite pack id for the skill icon.
    pub icon: u16,
}

/// The classic stats-tab grid order (row-major, 3 columns x 8 rows).
/// Icon sprites 197..=220 follow the same display order.
pub const SKILLS: [SkillRow; 24] = [
    SkillRow {
        id: 0,
        name: "Attack",
        icon: 197,
    },
    SkillRow {
        id: 3,
        name: "Hitpoints",
        icon: 198,
    },
    SkillRow {
        id: 14,
        name: "Mining",
        icon: 199,
    },
    SkillRow {
        id: 2,
        name: "Strength",
        icon: 200,
    },
    SkillRow {
        id: 16,
        name: "Agility",
        icon: 201,
    },
    SkillRow {
        id: 13,
        name: "Smithing",
        icon: 202,
    },
    SkillRow {
        id: 1,
        name: "Defence",
        icon: 203,
    },
    SkillRow {
        id: 15,
        name: "Herblore",
        icon: 204,
    },
    SkillRow {
        id: 10,
        name: "Fishing",
        icon: 205,
    },
    SkillRow {
        id: 4,
        name: "Ranged",
        icon: 206,
    },
    SkillRow {
        id: 17,
        name: "Thieving",
        icon: 207,
    },
    SkillRow {
        id: 7,
        name: "Cooking",
        icon: 208,
    },
    SkillRow {
        id: 5,
        name: "Prayer",
        icon: 209,
    },
    SkillRow {
        id: 12,
        name: "Crafting",
        icon: 210,
    },
    SkillRow {
        id: 11,
        name: "Firemaking",
        icon: 211,
    },
    SkillRow {
        id: 6,
        name: "Magic",
        icon: 212,
    },
    SkillRow {
        id: 9,
        name: "Fletching",
        icon: 213,
    },
    SkillRow {
        id: 8,
        name: "Woodcutting",
        icon: 214,
    },
    SkillRow {
        id: 20,
        name: "Runecrafting",
        icon: 215,
    },
    SkillRow {
        id: 18,
        name: "Slayer",
        icon: 216,
    },
    SkillRow {
        id: 19,
        name: "Farming",
        icon: 217,
    },
    SkillRow {
        id: 21,
        name: "Construction",
        icon: 218,
    },
    SkillRow {
        id: 22,
        name: "Hunter",
        icon: 219,
    },
    SkillRow {
        id: 23,
        name: "Summoning",
        icon: 220,
    },
];

/// A skill's live level and XP, as sent by the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkillState {
    pub level: u8,
    pub xp: i32,
}

impl SkillState {
    /// A restored prayer point or a stat boost is not an XP milestone.
    pub(crate) fn gained_level(&self, level: u8, xp: i32) -> bool {
        if !(2..=99).contains(&level) || self.level >= level || self.xp >= xp {
            return false;
        }
        let threshold = xp_for_level(level) as i32;
        self.xp < threshold && xp >= threshold
    }
}

#[test]
fn recovery_and_boosts_do_not_announce_levels() {
    let drained = SkillState { level: 3, xp: 388 };
    assert!(!drained.gained_level(5, 388));
    assert!(!drained.gained_level(5, 389));
    assert!(!drained.gained_level(6, 390));
    assert!(drained.gained_level(6, 512));
}

impl Default for SkillState {
    fn default() -> Self {
        Self { level: 1, xp: 0 }
    }
}

/// Official RuneScape 2 cumulative XP required for a level (1..=99).
pub fn xp_for_level(level: u8) -> u32 {
    if level <= 1 {
        return 0;
    }
    let clamped = level.min(99) as f64;
    let mut points = 0.0;
    for l in 1..(clamped as u32) {
        let lf = l as f64;
        points += (lf + 300.0 * 2.0_f64.powf(lf / 7.0)).floor();
    }
    (points / 4.0).floor() as u32
}

/// XP still needed for the next level (0 at 99).
pub fn xp_to_next(level: u8, xp: i32) -> u32 {
    if level >= 99 {
        return 0;
    }
    let next = xp_for_level(level + 1);
    next.saturating_sub(xp.max(0) as u32)
}

/// The default skill book: level 1 everywhere, Hitpoints at 10.
pub fn default_skills() -> [SkillState; 24] {
    let mut skills = [SkillState::default(); 24];
    skills[3] = SkillState {
        level: 10,
        xp: xp_for_level(10) as i32,
    };
    skills
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xp_curve_anchors_match_the_game() {
        assert_eq!(xp_for_level(1), 0);
        assert_eq!(xp_for_level(2), 83);
        assert_eq!(xp_for_level(10), 1154);
        assert_eq!(xp_for_level(99), 13_034_431);
        assert_eq!(xp_to_next(1, 0), 83);
        assert_eq!(xp_to_next(99, 13_034_431), 0);
    }

    #[test]
    fn display_grid_covers_every_skill_once() {
        let mut ids: Vec<usize> = SKILLS.iter().map(|r| r.id).collect();
        ids.sort_unstable();
        assert_eq!(ids, (0..24).collect::<Vec<_>>());
        let mut icons: Vec<u16> = SKILLS.iter().map(|r| r.icon).collect();
        icons.sort_unstable();
        assert_eq!(icons, (197..=220).collect::<Vec<_>>());
    }

    #[test]
    fn default_book_starts_at_hitpoints_ten() {
        let skills = default_skills();
        assert_eq!(skills[3].level, 10);
        assert_eq!(skills[0].level, 1);
        let total: u32 = skills.iter().map(|s| s.level as u32).sum();
        assert_eq!(total, 33);
    }
}
