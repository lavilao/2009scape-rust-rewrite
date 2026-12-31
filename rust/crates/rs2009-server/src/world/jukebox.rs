//! Music discovery is authoritative for each character, including teleports.
use super::{Player, WorldState};
use rs2009_protocol::music_tracks::{
    self, mapped_area_track, QUEST_TRACKS, SCAPE_MAIN, TUTORIAL_MUSIC,
};
impl Player {
    pub(crate) fn discover_music(&mut self) -> bool {
        let n = self.unlocked_music.len();
        self.unlocked_music.extend([SCAPE_MAIN, TUTORIAL_MUSIC]);
        self.unlocked_music.extend(music_tracks::automatic_tracks());
        self.unlocked_music
            .extend(mapped_area_track(self.position.x, self.position.y));
        for &(quest, id) in QUEST_TRACKS {
            if self.quests.get(&quest) == Some(&crate::quests::STAGE_COMPLETE) {
                self.unlocked_music.insert(id);
            }
        }
        n != self.unlocked_music.len()
    }
}
impl WorldState {
    /// Event-based discoveries share the authoritative unlock snapshot.
    pub(super) fn discover_music_track(&mut self, user: &str, id: u16) {
        let Some(player) = self.players.get_mut(user) else {
            return;
        };
        if player.unlocked_music.insert(id) {
            let frame = music_tracks::frame(&player.unlocked_music);
            self.send_to(user, &frame);
        }
    }

    pub(super) fn tick_music(&mut self) {
        for (name, p) in &mut self.players {
            if p.discover_music() {
                if let Some(sender) = self.sessions.get(name) {
                    let _ = sender.send(music_tracks::frame(&p.unlocked_music));
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn visits_and_quest_unlocks_are_saved_and_sent_only_on_change() {
        let mut w = WorldState::new(Default::default(), rs2009_db::Db::open_in_memory().unwrap());
        let user = "music";
        w.login_player(user, "pw").unwrap();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        w.sessions.insert(user.into(), tx);
        w.tick_music();
        assert!(rx.try_recv().is_err());
        let p = w.players.get_mut(user).unwrap();
        p.position.x = 3280;
        p.position.y = 3200;
        p.quests.insert(31, crate::quests::STAGE_COMPLETE);
        w.tick_music();
        w.tick_music();
        let f = rx.try_recv().unwrap();
        assert_eq!(f[0], music_tracks::UNLOCKS);
        let mut expected = std::collections::BTreeSet::from([0, 36, 62, 76, 397, 398]);
        expected.extend(music_tracks::automatic_tracks());
        assert_eq!(music_tracks::decode(&f[1..]).unwrap(), expected);
        assert!(rx.try_recv().is_err());
        assert!(music_tracks::decode(&[1]).is_none());
        w.players.get_mut(user).unwrap().position = super::super::SPAWN;
        w.logout_player(user).unwrap();
        w.login_player(user, "pw").unwrap();
        assert_eq!(w.players[user].unlocked_music, expected);
    }

    #[test]
    fn login_grants_automatic_entries_and_tutorial_once() {
        let mut world =
            WorldState::new(Default::default(), rs2009_db::Db::open_in_memory().unwrap());
        world.login_player("automatic_music", "pw").unwrap();
        let player = world.players.get_mut("automatic_music").unwrap();
        for id in music_tracks::automatic_tracks().chain([SCAPE_MAIN, TUTORIAL_MUSIC]) {
            assert!(
                player.unlocked_music.contains(&id),
                "missing automatic track {id}"
            );
        }
        assert!(!player.unlocked_music.contains(&556));
        assert!(!player.discover_music());
    }

    #[test]
    fn native_quest_music_requires_completion_and_survives_relogin() {
        let mut world =
            WorldState::new(Default::default(), rs2009_db::Db::open_in_memory().unwrap());
        let user = "quest_music";
        world.login_player(user, "pw").unwrap();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        world.sessions.insert(user.into(), tx);
        let grants: &[(u8, &[u16])] = &[
            (30, &[420]),
            (33, &[565, 600, 602]),
            (34, &[250]),
            (46, &[216]),
        ];
        for &(quest, tracks) in grants {
            world.players.get_mut(user).unwrap().quests.insert(quest, 1);
            world.tick_music();
            assert!(rx.try_recv().is_err());
            assert!(tracks
                .iter()
                .all(|id| !world.players[user].unlocked_music.contains(id)));

            world
                .players
                .get_mut(user)
                .unwrap()
                .quests
                .insert(quest, crate::quests::STAGE_COMPLETE);
            world.tick_music();
            let snapshot = rx.try_recv().unwrap();
            assert_eq!(snapshot[0], music_tracks::UNLOCKS);
            assert_eq!(
                music_tracks::decode(&snapshot[1..]).unwrap(),
                world.players[user].unlocked_music
            );
            assert!(tracks
                .iter()
                .all(|id| world.players[user].unlocked_music.contains(id)));
            world.tick_music();
            assert!(rx.try_recv().is_err());
        }
        let expected = world.players[user].unlocked_music.clone();
        assert_eq!(world.players[user].to_save().unlocked_music, expected);
        world.logout_player(user).unwrap();
        world.login_player(user, "pw").unwrap();
        assert_eq!(world.players[user].unlocked_music, expected);
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        world.sessions.insert(user.into(), tx);
        world.tick_music();
        assert!(rx.try_recv().is_err());
    }
}
