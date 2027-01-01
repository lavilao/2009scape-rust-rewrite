//! Pure original activity rules, kept independent of UI and transport.
use super::*;
use rand::{seq::SliceRandom, SeedableRng};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Phase {
    Entering,
    Collecting,
    Drinking,
}
#[derive(Clone, Debug)]
pub(crate) struct Session {
    pub(super) phase: Phase,
    pub(crate) ticks_remaining: u16,
    pub(crate) tears: u16,
    pub(super) collecting: Option<usize>,
    pub(super) last_position: Position,
    pub(super) transition_at: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Eligibility {
    pub days: u64,
    pub xp: u64,
    pub qp: u16,
}
impl Eligibility {
    pub fn ready(self) -> bool {
        self.days == 0 && (self.xp == 0 || self.qp == 0)
    }
}
pub(super) fn eligibility(
    last: Option<u64>,
    old_xp: u64,
    old_qp: u16,
    now: u64,
    xp: u64,
    qp: u16,
) -> Eligibility {
    // Missing snapshots mean the player has never played, as in source defaults.
    let Some(last) = last else {
        return Eligibility {
            days: 0,
            xp: 0,
            qp: 0,
        };
    };
    Eligibility {
        days: 6u64.saturating_sub(now.saturating_sub(last) / 86400),
        xp: 100_000u64.saturating_sub(xp.saturating_sub(old_xp)),
        qp: 1u16.saturating_sub(qp.saturating_sub(old_qp)),
    }
}
pub(super) fn total_xp(p: &Player) -> u64 {
    p.skills.xp.iter().map(|&v| u64::from(v)).sum()
}
pub(super) fn reward_skill(xp: &[u32; 24], eligible: impl Fn(usize) -> bool) -> usize {
    *q::REWARD_ORDER
        .iter()
        .filter(|&&s| eligible(s))
        .min_by_key(|&&s| xp[s])
        .expect("Cooking is always eligible")
}
pub(super) fn xp_per_tear(level: u8) -> f64 {
    if level >= 30 {
        60.0
    } else {
        10.0 + f64::from(level.saturating_sub(1)) * 1.724137
    }
}
pub(super) fn walls(tick: u64) -> [u8; 9] {
    if tick < q::WALL_PERIOD {
        return [0, 2, 1, 2, 1, 0, 0, 2, 1];
    }
    // One global arrangement per world-tick period, shared by every player.
    let mut states = [0, 0, 0, 1, 1, 1, 2, 2, 2];
    states.shuffle(&mut rand::rngs::StdRng::seed_from_u64(
        tick / q::WALL_PERIOD ^ 0x7465617273,
    ));
    states
}
pub(super) fn wall_id(index: usize, state: u8) -> u16 {
    match (index < 5, state) {
        (true, 1) => 6661,
        (true, 2) => 6662,
        (true, _) => 6663,
        (false, 1) => 6665,
        (false, 2) => 6666,
        (false, _) => 6667,
    }
}
pub(super) fn inside(pos: Position) -> bool {
    pos.plane == 2 && (3253..=3262).contains(&pos.x) && (9513..=9522).contains(&pos.y)
}
pub(super) fn outside() -> Position {
    Position {
        x: 3251,
        y: 9516,
        plane: 2,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_six_days_and_either_progress_gate() {
        assert!(!eligibility(Some(100), 100, 43, 100 + 6 * 86400 - 1, 100100, 43).ready());
        assert!(eligibility(Some(100), 100, 43, 100 + 6 * 86400, 100100, 43).ready());
        assert!(!eligibility(Some(100), 100, 43, 100 + 6 * 86400, 100099, 43).ready());
        assert!(eligibility(Some(100), 100, 43, 100 + 6 * 86400, 100, 44).ready());
        assert!(eligibility(None, 0, 0, 0, 0, 0).ready());
    }
    #[test]
    fn source_formula_ties_and_wall_period() {
        assert_eq!(xp_per_tear(1), 10.0);
        assert_eq!(xp_per_tear(30), 60.0);
        assert!((xp_per_tear(29) - 58.275836).abs() < 0.000001);
        assert_eq!(reward_skill(&[0; 24], |_| true), packets::skill_id::COOKING);
        assert_eq!(
            reward_skill(&[0; 24], |s| s != packets::skill_id::COOKING),
            packets::skill_id::CRAFTING
        );
        for tick in 0..120 {
            let w = walls(tick);
            for state in 0..3 {
                assert_eq!(w.iter().filter(|&&s| s == state).count(), 3);
            }
            assert_eq!(w, walls(tick / 12 * 12));
        }
    }
}
