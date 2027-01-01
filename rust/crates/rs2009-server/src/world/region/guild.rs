//! WarriorsGuild.java at 88f3482b, accepted door actions unlock metadata ID634.
use super::{Position, WorldState};
use rs2009_protocol::music_tracks::WARRIORS_GUILD_TRACK;
use rs2009_protocol::packets::skill_id;

const ENTRY: Position = Position {
    x: 2837,
    y: 3549,
    plane: 0,
};
pub(super) fn scenery() -> impl Iterator<Item = (u16, Position)> {
    std::iter::once((1530, ENTRY))
}

impl WorldState {
    pub(super) fn warriors_guild_door(&mut self, user: &str, id: u16, pos: Position) -> bool {
        if id != 15653 && (id != 1530 || pos != ENTRY) {
            return false;
        }
        let Some(player) = self.players.get(user) else {
            return true;
        };
        if player.tutorial_step.is_some()
            || player.current_hp <= 0
            || player.position.plane != pos.plane
            || super::super::chebyshev(&player.position, &pos) > 1
            || !self
                .objects
                .iter()
                .any(|o| o.obj_id == id && o.position == pos && o.ready())
        {
            return true;
        }
        let attack = crate::skills::level_for_xp(player.skills.xp[skill_id::ATTACK]);
        let strength = crate::skills::level_for_xp(player.skills.xp[skill_id::STRENGTH]);
        if u16::from(attack) + u16::from(strength) < 130 && attack != 99 && strength != 99 {
            self.message(user, "You need a combined Attack and Strength level of 130, or level 99 in either skill, to enter.");
            return true;
        }
        if self.toggle_door(user, pos.x, pos.y, pos.plane) {
            self.discover_music_track(user, WARRIORS_GUILD_TRACK);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skills::{xp_for_level, SkillSet};
    const USER: &str = "guildvisitor";
    fn world() -> WorldState {
        let mut world =
            WorldState::new(Default::default(), rs2009_db::Db::open_in_memory().unwrap());
        world.login_player(USER, "pw").unwrap();
        let player = world.players.get_mut(USER).unwrap();
        player.tutorial_step = None;
        player.position = Position {
            x: ENTRY.x - 1,
            ..ENTRY
        };
        world
    }
    fn levels(world: &mut WorldState, attack: u8, strength: u8) {
        let player = world.players.get_mut(USER).unwrap();
        player.skills.xp[skill_id::ATTACK] = xp_for_level(attack);
        player.skills.xp[skill_id::STRENGTH] = xp_for_level(strength);
        player.skills = SkillSet::from_xp(player.skills.xp);
    }
    #[test]
    fn guild_public_door_grants_once_after_source_gate_and_persists() {
        let mut world = world();
        levels(&mut world, 65, 64);
        assert!(world.object_action(USER, ENTRY.x, ENTRY.y));
        assert!(!world.players[USER]
            .unlocked_music
            .contains(&WARRIORS_GUILD_TRACK));
        assert!(!world.doors.contains_key(&(ENTRY.x, ENTRY.y, 0)));
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        world.sessions.insert(USER.into(), tx);
        levels(&mut world, 65, 65);
        assert!(world.object_action(USER, ENTRY.x, ENTRY.y));
        assert!(world.doors[&(ENTRY.x, ENTRY.y, 0)].open);
        let frames: Vec<_> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
        assert_eq!(
            frames
                .iter()
                .filter(|f| f[0] == rs2009_protocol::music_tracks::UNLOCKS)
                .count(),
            1
        );
        assert!(world.object_action(USER, ENTRY.x, ENTRY.y));
        let frames: Vec<_> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
        assert!(!frames
            .iter()
            .any(|f| f[0] == rs2009_protocol::music_tracks::UNLOCKS));
        world.logout_player(USER).unwrap();
        world.login_player(USER, "pw").unwrap();
        assert!(world.players[USER]
            .unlocked_music
            .contains(&WARRIORS_GUILD_TRACK));
    }
    #[test]
    fn guild_accepts_either_99_and_rejects_invalid_interactions() {
        let mut world = world();
        for (attack, strength) in [(99, 1), (1, 99)] {
            levels(&mut world, attack, strength);
            if attack == 99 {
                assert!(world
                    .players
                    .get_mut(USER)
                    .unwrap()
                    .skills
                    .boost_mastery(skill_id::ATTACK));
            } else {
                world
                    .players
                    .get_mut(USER)
                    .unwrap()
                    .skills
                    .drain_level(skill_id::STRENGTH, 98);
            }
            world
                .players
                .get_mut(USER)
                .unwrap()
                .unlocked_music
                .remove(&WARRIORS_GUILD_TRACK);
            assert!(world.object_action(USER, ENTRY.x, ENTRY.y));
            assert!(world
                .players
                .get_mut(USER)
                .unwrap()
                .unlocked_music
                .remove(&WARRIORS_GUILD_TRACK));
        }
        let wrong = Position {
            x: ENTRY.x + 2,
            ..ENTRY
        };
        assert!(!world.warriors_guild_door(USER, 1530, wrong));
        assert!(!world.warriors_guild_door(USER, 1531, ENTRY));
        for position in [
            Position {
                x: ENTRY.x - 5,
                ..ENTRY
            },
            Position { plane: 1, ..ENTRY },
        ] {
            world.players.get_mut(USER).unwrap().position = position;
            assert!(world.warriors_guild_door(USER, 1530, ENTRY));
            assert!(!world.players[USER]
                .unlocked_music
                .contains(&WARRIORS_GUILD_TRACK));
        }
        world.players.get_mut(USER).unwrap().position = Position {
            x: ENTRY.x - 1,
            ..ENTRY
        };
        world.objects.retain(|o| o.position != ENTRY);
        assert!(world.warriors_guild_door(USER, 1530, ENTRY));
        assert!(!world.players[USER]
            .unlocked_music
            .contains(&WARRIORS_GUILD_TRACK));
    }
}
