//! Player model — the live in-memory counterpart of `rs2009_db::PlayerSave`.

use crate::skills::SkillSet;
use rs2009_db::accounts::{IronManMode, Rights};
use rs2009_db::saves::{Appearance, ItemStack, PlayerSave, Position};

/// A logged-in player.
#[derive(Debug, Clone)]
pub struct Player {
    pub uid: i64,
    pub username: String,
    pub rights: Rights,
    pub iron_man_mode: IronManMode,
    pub position: Position,
    pub appearance: Appearance,
    pub skills: SkillSet,
    pub inventory: Vec<ItemStack>,
    pub equipment: Vec<ItemStack>,
    pub bank: Vec<ItemStack>,
    /// Run energy 0..100.
    pub run_energy: u8,
    /// True once the session handshake has completed (used by net).
    pub online_since_tick: u64,
}

impl Player {
    /// Builds a live player from a persisted save.
    pub fn from_save(
        uid: i64,
        username: &str,
        rights: Rights,
        iron_man_mode: IronManMode,
        save: &PlayerSave,
        tick: u64,
    ) -> Self {
        let xp = save.xp.map(|x| x.max(0) as u32);
        Self {
            uid,
            username: username.to_string(),
            rights,
            iron_man_mode,
            position: save.position,
            appearance: save.appearance.clone(),
            skills: SkillSet::from_xp(xp),
            inventory: save.inventory.clone(),
            equipment: save.equipment.clone(),
            bank: save.bank.clone(),
            run_energy: save.run_energy,
            online_since_tick: tick,
        }
    }

    /// Serializes back to a save (for persistence on logout/shutdown).
    pub fn to_save(&self) -> PlayerSave {
        PlayerSave {
            position: self.position,
            appearance: self.appearance.clone(),
            levels: *self.skills.levels(),
            xp: self.skills.xp.map(|x| x.min(i32::MAX as u32) as i32),
            inventory: self.inventory.clone(),
            equipment: self.equipment.clone(),
            bank: self.bank.clone(),
            run_energy: self.run_energy,
        }
    }

    /// Strength bonus from equipment (item-set placeholder: +0 for now; item
    /// definitions land with the item system).
    pub fn strength_bonus(&self) -> i32 {
        // TODO(#4): item definition table bonus lookup
        let _ = &self.equipment;
        0
    }

    /// Consumes run energy for a distance. 1 energy per tile run is the
    /// classic approximation (doubled when carrying weight — not modelled).
    pub fn drain_run_energy(&mut self, tiles: usize) {
        self.run_energy = self.run_energy.saturating_sub(tiles as u8);
    }

    /// Full tick regen every N ticks.
    pub fn energy_tick(&mut self, tick: u64) {
        if tick % 30 == 0 && self.run_energy < 100 {
            self.run_energy += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rs2009_db::saves::PlayerSave as DbSave;

    fn save() -> DbSave {
        DbSave::default()
    }

    #[test]
    fn round_trips_through_save() {
        let mut s = save();
        s.position = Position {
            x: 3000,
            y: 3000,
            plane: 2,
        };
        s.run_energy = 55;
        let p = Player::from_save(1, "tester", Rights::Player, IronManMode::None, &s, 0);
        assert_eq!(p.position.plane, 2);
        assert_eq!(p.run_energy, 55);
        let back = p.to_save();
        assert_eq!(back.position, s.position);
        assert_eq!(back.run_energy, 55);
        assert_eq!(back.levels[3], 10);
    }

    #[test]
    fn energy_drains_and_regen() {
        let mut p = Player::from_save(1, "t", Rights::Player, IronManMode::None, &save(), 0);
        p.drain_run_energy(30);
        assert_eq!(p.run_energy, 70);
        for tick in 1..91 {
            p.energy_tick(tick);
        }
        assert_eq!(p.run_energy, 73, "+1 per 30 ticks (30, 60, 90)");
    }

    #[test]
    fn strength_bonus_defaults_zero() {
        let p = Player::from_save(1, "t", Rights::Player, IronManMode::None, &save(), 0);
        assert_eq!(p.strength_bonus(), 0);
    }
}
