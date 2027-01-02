use super::{region, summoning, Player, WorldState};

impl WorldState {
    /// PlayerFlags530.Appearance on the existing ordinary world.
    pub(crate) fn appearance_combat_levels(player: &Player) -> (u8, u8) {
        let total = player.skills.combat_level(true);
        let current = if region::level(player.position) > 0 && !summoning::using_summoning(player) {
            player.skills.combat_level(false)
        } else {
            total
        };
        (current, total)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skills::SkillSet;
    use rs2009_db::{saves::ItemStack, Db};
    use rs2009_protocol::summoning::{FAMILIARS, POUCH, SHARDS};

    #[test]
    fn wilderness_splits_combat_until_a_supported_pouch_is_carried() {
        let mut world = WorldState::new(Default::default(), Db::open_in_memory().unwrap());
        world.login_player("fighter", "pw").unwrap();
        let player = world.players.get_mut("fighter").unwrap();
        player.skills = SkillSet::from_xp([crate::MAX_SKILL_XP; crate::SKILL_COUNT]);
        player.inventory.clear();
        assert_eq!(WorldState::appearance_combat_levels(player), (138, 138));
        player.position = super::super::p(3200, 3600);
        assert_eq!(WorldState::appearance_combat_levels(player), (126, 138));
        for id in [POUCH, SHARDS, FAMILIARS[0].scroll] {
            player.inventory = vec![ItemStack { id, amount: 1 }];
            assert_eq!(WorldState::appearance_combat_levels(player), (126, 138));
        }
        for familiar in FAMILIARS {
            player.inventory = vec![ItemStack {
                id: familiar.pouch,
                amount: 0,
            }];
            assert_eq!(WorldState::appearance_combat_levels(player), (126, 138));
            player.inventory[0].amount = 1;
            assert_eq!(WorldState::appearance_combat_levels(player), (138, 138));
        }
        player.inventory.clear();
        player.position = super::super::p(3200, 10000);
        assert_eq!(WorldState::appearance_combat_levels(player), (126, 138));
        player.position.x = 2800;
        assert_eq!(WorldState::appearance_combat_levels(player), (138, 138));
    }
}
