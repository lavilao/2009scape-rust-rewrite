//! RS2 skill system: the official XP curve and XP-rate handling.

use crate::{MAX_SKILL_XP, SKILL_COUNT};

/// Official RuneScape 2 cumulative XP required for a level (1..=99).
///
/// Anchor points: level 2 = 83, level 10 = 1154, level 99 = 13,034,431.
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

/// Inverse of [`xp_for_level`] (levels above 99 report 99).
pub fn level_for_xp(xp: u32) -> u8 {
    for lvl in (1..=99).rev() {
        if xp >= xp_for_level(lvl) {
            return lvl;
        }
    }
    1
}

/// Revision 581 Runecrafting probabilistic multiple-rune multiplier used in
/// 2009Scape: one guaranteed extra rune per `threshold_per_extra` levels,
/// plus a probabilistic extra when the remainder threshold is crossed.
pub fn runecraft_multiplier(level: u8, threshold_per_extra: u8, rng_roll: f64) -> u32 {
    if threshold_per_extra == 0 || level < threshold_per_extra {
        return 1;
    }
    let extra = (level as f64 / threshold_per_extra as f64).floor() as u32;
    let remainder = (level % threshold_per_extra) as f64 / threshold_per_extra as f64;
    1 + extra + if rng_roll < remainder { 1 } else { 0 }
}

/// A player's skill book: 24 (level, xp) pairs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillSet {
    pub xp: [u32; SKILL_COUNT],
    /// Cached levels (recomputed from XP on modification).
    levels: [u8; SKILL_COUNT],
}

impl Default for SkillSet {
    fn default() -> Self {
        let mut xp = [0u32; SKILL_COUNT];
        xp[3] = xp_for_level(10); // Hitpoints starts at level 10
        let levels = xp.map(level_for_xp);
        Self { xp, levels }
    }
}

impl SkillSet {
    pub fn from_xp(xp: [u32; SKILL_COUNT]) -> Self {
        let levels = xp.map(level_for_xp);
        Self { xp, levels }
    }

    pub fn levels(&self) -> &[u8; SKILL_COUNT] {
        &self.levels
    }

    pub(crate) fn boost_mastery(&mut self, skill: usize) -> bool {
        if self.levels[skill] != 99 {
            return false;
        }
        self.levels[skill] = 100;
        true
    }

    pub(crate) fn expire_mastery(&mut self, skill: usize) -> bool {
        if self.levels[skill] != 100 {
            return false;
        }
        self.levels[skill] = 99;
        true
    }

    pub fn total_level(&self) -> u32 {
        self.levels.iter().map(|&l| l.min(99) as u32).sum()
    }

    pub fn total_xp(&self) -> u64 {
        self.xp.iter().map(|&x| x as u64).sum()
    }

    /// Temporarily drains a skill level (disease, #75). Never lowers a level
    /// below 1 and never touches Hitpoints (skill 3).
    pub fn drain_level(&mut self, skill: usize, amount: u8) {
        if skill >= SKILL_COUNT || skill == 3 {
            return;
        }
        self.levels[skill] = self.levels[skill].saturating_sub(amount).max(1);
    }

    /// Adds XP (times the world's XP rate) and returns the amount actually
    /// gained. Returns the new level if the level-up crossed a boundary.
    pub fn add_xp(&mut self, skill: usize, base_xp: f64, xp_rate: f64) -> SkillGain {
        if skill >= SKILL_COUNT || base_xp <= 0.0 {
            return SkillGain::none(skill);
        }
        let gained = ((base_xp * xp_rate).round() as u32).max(1);
        let old_level = self.levels[skill];
        let before = self.xp[skill];
        let after = before.saturating_add(gained).min(MAX_SKILL_XP);
        self.xp[skill] = after;
        let new_level = if old_level == 100 {
            100
        } else {
            level_for_xp(after)
        };
        self.levels[skill] = new_level;
        SkillGain {
            skill,
            xp_gained: after - before,
            level_up: new_level > old_level,
            new_level,
        }
    }
}

/// Result of an `add_xp` call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkillGain {
    pub skill: usize,
    pub xp_gained: u32,
    pub level_up: bool,
    pub new_level: u8,
}

impl SkillGain {
    fn none(skill: usize) -> Self {
        Self {
            skill,
            xp_gained: 0,
            level_up: false,
            new_level: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xp_curve_anchor_points() {
        assert_eq!(xp_for_level(1), 0);
        assert_eq!(xp_for_level(2), 83);
        assert_eq!(xp_for_level(3), 174);
        assert_eq!(xp_for_level(10), 1154);
        assert_eq!(xp_for_level(50), 101_333);
        assert_eq!(xp_for_level(99), 13_034_431);
    }

    #[test]
    fn level_for_xp_inverts_curve() {
        assert_eq!(level_for_xp(0), 1);
        assert_eq!(level_for_xp(82), 1);
        assert_eq!(level_for_xp(83), 2);
        assert_eq!(level_for_xp(13_034_431), 99);
        assert_eq!(level_for_xp(u32::MAX), 99);
    }

    #[test]
    fn default_skillset_starts_at_hitpoints_10() {
        let s = SkillSet::default();
        assert_eq!(s.levels[3], 10);
        assert_eq!(s.xp[3], 1154);
        assert_eq!(s.levels[0], 1);
        assert_eq!(s.total_level(), 23 * 1 + 10);
    }

    #[test]
    fn add_xp_applies_world_rate() {
        let mut s = SkillSet::default();
        let gain = s.add_xp(0, 10.0, 5.0); // world rate x5
        assert_eq!(gain.xp_gained, 50);
        assert!(!gain.level_up);
    }

    #[test]
    fn add_xp_level_up_at_83() {
        let mut s = SkillSet::default();
        let gain = s.add_xp(0, 20.0, 5.0); // 100 xp -> level 2
        assert!(gain.level_up);
        assert_eq!(gain.new_level, 2);
    }

    #[test]
    fn add_xp_caps_at_max() {
        let mut s = SkillSet::default();
        let gain = s.add_xp(0, 1.0e9, 1.0);
        assert_eq!(s.xp[0], MAX_SKILL_XP);
        assert_eq!(s.levels[0], 99);
        assert_eq!(gain.new_level, 99);
    }

    #[test]
    fn runecraft_multiplier_matches_581_rule() {
        // level 0..threshold -> single rune
        assert_eq!(runecraft_multiplier(10, 11, 0.0), 1);
        // at exactly 2x threshold -> 3 (1 base + 2 guaranteed)
        assert_eq!(runecraft_multiplier(22, 11, 0.0), 3);
        // remainder roll below threshold fraction -> one extra
        assert_eq!(runecraft_multiplier(16, 11, 0.9), 2);
        // remainder roll above threshold fraction -> no extra
        assert_eq!(runecraft_multiplier(16, 11, 0.1), 3);
    }
}
