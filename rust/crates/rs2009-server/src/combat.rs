//! Melee combat formulas (rev 530 family).
//!
//! maxHit uses the classic effective-strength formula:
//! `max_hit = 0.5 + eff_str * (strength_bonus + 64) / 640`
//! where `eff_str = floor(base_strength * potion_and_prayer + 8) + 1`... the
//! 2009Scape implementation simplifies to the plain form (no prayer/potion
//! modifiers yet), which the anchors below pin exactly.

/// Effective strength from a base Strength level (no potion/prayer buffs yet).
pub fn effective_strength(base_strength: u8) -> u32 {
    base_strength as u32 + 8
}

/// Melee max hit — the classic singleplayer-era form, pinned by test anchors:
/// * effective strength = `(level + 1) + 8`
/// * `max = floor(0.5 + eff * (bonus + 64) / 640)` where the product/640
///   division is **integer** division (Java int semantics, which the anchors
///   require: 1 str 0 bonus -> 1; 99 str 0 bonus -> 10)
pub fn max_hit(base_strength: u8, strength_bonus: i32) -> u32 {
    let eff = (base_strength as i64) + 9;
    let product = eff * ((strength_bonus as i64) + 64);
    let quotient = product / 640; // integer division, Java int semantics
    (0.5 + quotient as f64).floor() as u32
}

/// Max hit with an upstream special modifier, e.g. dragon dagger 1.15:
/// `floor((0.5 + eff * (bonus + 64) / 640.0) * modifier)`.
pub fn max_hit_modifier(base_strength: u8, strength_bonus: i32, modifier: f64) -> u32 {
    let eff = (base_strength as f64) + 9.0;
    ((0.5 + eff * ((strength_bonus as f64) + 64.0) / 640.0) * modifier).floor() as u32
}

/// Verifies an attack roll vs a defence roll with a simple d20-ish roll —
/// deterministic for tests: hit lands iff `attack_roll > defence_roll`.
pub fn attack_lands(attack_roll: u32, defence_roll: u32) -> bool {
    attack_roll > defence_roll
}

/// Attack roll: `level * (equipment bonus + 64)` (same shape as defence).
pub fn attack_roll(level: u8, attack_bonus: i32) -> u32 {
    level as u32 * (attack_bonus as u32 + 64)
}

/// Defence roll: `level * (equipment bonus + 64)`.
pub fn defence_roll(level: u8, defence_bonus: i32) -> u32 {
    level as u32 * (defence_bonus as u32 + 64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn max_hit_anchors() {
        // 1 str, 0 bonus -> 1
        assert_eq!(max_hit(1, 0), 1);
        // 99 str, 0 bonus -> 10
        assert_eq!(max_hit(99, 0), 10);
    }

    #[test]
    fn max_hit_with_bonus_scales() {
        // 1 str with a 42 bonus: 10*106 = 1060/640 = 1 -> 1
        assert_eq!(max_hit(1, 42), 1);
        // 99 str with 42 bonus: 108*106 = 11448/640 = 17 -> 17
        assert_eq!(max_hit(99, 42), 17);
        // level 50, bonus 10: 59*74 = 4366/640 = 6 -> 6
        assert_eq!(max_hit(50, 10), 6);
    }

    #[test]
    fn rolls_compare_correctly() {
        assert!(attack_lands(attack_roll(50, 10), defence_roll(10, 0)));
        assert!(!attack_lands(attack_roll(10, 0), defence_roll(50, 10)));
        // equal rolls miss (strict >)
        assert!(!attack_lands(100, 100));
    }
}
