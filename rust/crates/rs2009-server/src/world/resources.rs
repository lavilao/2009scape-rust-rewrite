//! Current resource levels shared by login snapshots and incremental updates.
use super::{packets, skill_id, Player, WorldState};

const SKILLS: [usize; 2] = [skill_id::HITPOINTS, skill_id::PRAYER];
pub(super) type Snapshot = [(u8, u32); 2];

impl Player {
    pub(crate) fn visible_skill_level(&self, skill: usize) -> u8 {
        match skill {
            skill_id::HITPOINTS => self.current_hp.clamp(0, 255) as u8,
            skill_id::PRAYER => self.prayer_points,
            _ => self.skills.levels()[skill],
        }
    }
}

impl WorldState {
    pub(super) fn stream_resources(&mut self) {
        for (name, player) in &self.players {
            let Some(sender) = self.sessions.get(name) else {
                continue;
            };
            // The RT4 adapter already streams these values in its panel snapshot.
            if self.rt4_sessions.contains(name) {
                continue;
            }
            let current =
                SKILLS.map(|skill| (player.visible_skill_level(skill), player.skills.xp[skill]));
            let previous = self.resources_sent.get(name);
            for (index, &skill) in SKILLS.iter().enumerate() {
                if previous.is_some_and(|old| old[index] == current[index]) {
                    continue;
                }
                let (level, xp) = current[index];
                let _ = sender.send(packets::encode_skill_update(skill, level, xp as i32));
            }
            self.resources_sent.insert(name.clone(), current);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::mpsc;

    fn sample() -> (WorldState, mpsc::UnboundedReceiver<Vec<u8>>) {
        let mut world =
            WorldState::new(Default::default(), rs2009_db::Db::open_in_memory().unwrap());
        world.login_player("resources", "pw").unwrap();
        let (sender, receiver) = mpsc::unbounded_channel();
        assert!(world.attach_session("resources", sender));
        (world, receiver)
    }

    fn skills(receiver: &mut mpsc::UnboundedReceiver<Vec<u8>>) -> Vec<Vec<u8>> {
        std::iter::from_fn(|| receiver.try_recv().ok())
            .filter(|frame| frame.first() == Some(&packets::OPCODE_SKILLS))
            .collect()
    }

    #[test]
    fn damage_healing_and_prayer_changes_stream_without_xp_changes() {
        let (mut world, mut receiver) = sample();
        world.stream_resources();
        assert_eq!(skills(&mut receiver).len(), 2);
        world.stream_resources();
        assert!(skills(&mut receiver).is_empty());
        let player = world.players.get_mut("resources").unwrap();
        player.current_hp = 4;
        player.prayer_points = 0;
        let hp_xp = player.skills.xp[skill_id::HITPOINTS];
        let prayer_xp = player.skills.xp[skill_id::PRAYER];
        world.stream_resources();
        assert_eq!(
            skills(&mut receiver),
            vec![
                packets::encode_skill_update(skill_id::HITPOINTS, 4, hp_xp as i32),
                packets::encode_skill_update(skill_id::PRAYER, 0, prayer_xp as i32),
            ]
        );
        world.players.get_mut("resources").unwrap().current_hp = 7;
        world.stream_resources();
        assert_eq!(
            skills(&mut receiver),
            vec![packets::encode_skill_update(
                skill_id::HITPOINTS,
                7,
                hp_xp as i32
            ),]
        );
    }

    #[test]
    fn tick_streams_prayer_drain_and_stops_at_zero() {
        let (mut world, mut receiver) = sample();
        let player = world.players.get_mut("resources").unwrap();
        player.prayer_points = 1;
        player.active_prayers = 1;
        world.stream_resources();
        skills(&mut receiver);
        world.tick_count = 5;
        world.step_tick();
        let player = &world.players["resources"];
        assert_eq!(player.prayer_points, 0);
        assert_eq!(player.active_prayers, 0);
        assert!(
            skills(&mut receiver).contains(&packets::encode_skill_update(
                skill_id::PRAYER,
                0,
                player.skills.xp[skill_id::PRAYER] as i32,
            ))
        );
    }

    #[test]
    fn reattach_resets_snapshot_and_rt4_uses_its_own_stream() {
        let (mut world, mut receiver) = sample();
        world.stream_resources();
        assert_eq!(skills(&mut receiver).len(), 2);
        world.detach_session("resources");
        assert!(!world.resources_sent.contains_key("resources"));
        let (sender, mut replacement) = mpsc::unbounded_channel();
        world.attach_session("resources", sender);
        world.stream_resources();
        assert_eq!(skills(&mut replacement).len(), 2);
        let (sender, mut rt4) = mpsc::unbounded_channel();
        world.attach_rt4("resources", sender);
        world.stream_resources();
        assert!(skills(&mut rt4).is_empty());
    }

    #[test]
    fn xp_rewards_keep_drained_resources_visible_immediately() {
        let (mut world, mut receiver) = sample();
        let player = world.players.get_mut("resources").unwrap();
        player.current_hp = 3;
        player.prayer_points = 0;
        for skill in SKILLS {
            world.award_xp("resources", skill, 100.0);
            let player = &world.players["resources"];
            assert_eq!(
                skills(&mut receiver),
                vec![packets::encode_skill_update(
                    skill,
                    player.visible_skill_level(skill),
                    player.skills.xp[skill] as i32,
                )]
            );
        }
        assert_eq!(world.players["resources"].current_hp, 3);
        assert_eq!(world.players["resources"].prayer_points, 0);
    }

    #[test]
    fn visible_levels_clamp_health_and_preserve_base_xp() {
        let (mut world, _) = sample();
        let player = world.players.get_mut("resources").unwrap();
        let xp = player.skills.xp;
        player.current_hp = -5;
        assert_eq!(player.visible_skill_level(skill_id::HITPOINTS), 0);
        player.current_hp = 1000;
        assert_eq!(player.visible_skill_level(skill_id::HITPOINTS), 255);
        player.prayer_points = 0;
        assert_eq!(player.visible_skill_level(skill_id::PRAYER), 0);
        assert_eq!(
            player.visible_skill_level(skill_id::ATTACK),
            player.skills.levels()[skill_id::ATTACK]
        );
        assert_eq!(player.skills.xp, xp);
    }
}
