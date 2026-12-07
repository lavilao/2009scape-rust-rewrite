//! Player model — the live in-memory counterpart of `rs2009_db::PlayerSave`.

use crate::skills::SkillSet;
use crate::world::chebyshev;
use rs2009_db::accounts::{IronManMode, Rights};
use rs2009_db::saves::{Appearance, ItemStack, PlayerSave, Position};
use rs2009_protocol::packets::skill_id;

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
    /// Walk destination chosen by the player (click-to-walk).
    pub walk_target: Option<Position>,
    /// Whether the current walk uses the run speed.
    pub running: bool,
    /// Current hitpoints (regenerates; max from the Hitpoints level).
    pub current_hp: i32,
    /// NPC world index being meleed.
    pub combat_target: Option<u16>,
    /// Ticks until the next player swing (4-tick attack speed).
    pub combat_cooldown: u8,
    /// Ticks until the NPC retaliates again.
    pub npc_hit_cooldown: u8,
    /// Last energy value pushed to the client (255 = never sent).
    pub last_sent_energy: u8,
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
        let mut player = Self {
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
            walk_target: None,
            running: false,
            current_hp: 0,
            combat_target: None,
            combat_cooldown: 0,
            npc_hit_cooldown: 0,
            last_sent_energy: 255,
        };
        player.current_hp = player.max_hp();
        player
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

    /// Max hitpoints from the Hitpoints level.
    pub fn max_hp(&self) -> i32 {
        self.skills.levels()[skill_id::HITPOINTS] as i32
    }

    /// One greedy step toward `target` (combat chase). Returns the new
    /// position when a step was possible.
    pub fn chase_step(&self, target: &Position) -> Option<Position> {
        let dx = (target.x as i32 - self.position.x as i32).clamp(-1, 1);
        let dy = (target.y as i32 - self.position.y as i32).clamp(-1, 1);
        if dx == 0 && dy == 0 {
            return None;
        }
        let _ = chebyshev(&self.position, target);
        Some(Position {
            x: (self.position.x as i32 + dx) as u16,
            y: (self.position.y as i32 + dy) as u16,
            plane: self.position.plane,
        })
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
