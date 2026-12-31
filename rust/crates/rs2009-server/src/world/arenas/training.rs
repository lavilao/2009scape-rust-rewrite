use super::*;
use crate::world::{pack_count, remove_items};

// Room order matches the portals, the corresponding stations and the exits.
const LEVELS: [u8; 4] = [33, 21, 15, 7];
const ROOMS: [&str; 4] = ["Telekinetic", "Alchemist", "Graveyard", "Enchantment"];
// Original room associations from revision-530 enum unlock hints. Native
// rooms share a region, so region discovery cannot distinguish their themes.
const ROOM_TRACKS: [u16; 4] = [534, 535, 533, 541];
const SHAPES: [&str; 4] = ["Cube", "Cylinder", "Sphere", "Pyramid"];
const GOODS: [&str; 4] = ["Ring", "Boots", "Helm", "Shield"];
// Cost is paid from each balance. Wands are exchanged in the backpack.
const PRIZES: [(u16, u32, Option<u16>); 5] = [
    (6908, 1, None),
    (6910, 2, Some(6908)),
    (6912, 3, Some(6910)),
    (6914, 4, Some(6912)),
    (6889, 5, None),
];

// The guardian slides to the edge of the board or stops against the B2 wall.
// Number the tiles from A1 (0) eastwards, then northwards, to C3 (8).
fn pull(tile: u8, direction: u8) -> u8 {
    let (x, y) = (tile % 3, tile / 3);
    match direction {
        0 if x != 1 => 6 + x,
        1 if y != 1 => 3 * y + 2,
        2 if x != 1 => x,
        3 if y != 1 => 3 * y,
        _ => tile,
    }
}

#[cfg(test)]
mod music_tests {
    use super::*;
    use crate::skills::{xp_for_level, SkillSet};
    use rs2009_protocol::music_tracks;

    const USER: &str = "training_music";

    fn world() -> WorldState {
        let mut world =
            WorldState::new(Default::default(), rs2009_db::Db::open_in_memory().unwrap());
        world.login_player(USER, "pw").unwrap();
        world
    }

    fn beside_portal(world: &mut WorldState, room: u16) {
        let &(_, _, x, y) = site(PORTAL + room).unwrap();
        world.players.get_mut(USER).unwrap().position = p(x, y + 1);
    }

    #[test]
    fn training_music_success_sends_once_and_survives_relogin() {
        let mut world = world();
        world.players.get_mut(USER).unwrap().skills =
            SkillSet::from_xp([xp_for_level(33); crate::SKILL_COUNT]);
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        world.sessions.insert(USER.into(), tx);
        for (room, track) in [534, 535, 533, 541].into_iter().enumerate() {
            assert!(!world.players[USER].unlocked_music.contains(&track));
            beside_portal(&mut world, room as u16);
            assert!(world.arena_object(USER, PORTAL + room as u16));
            let &(_, _, x, y) = site(STATION + room as u16).unwrap();
            assert_eq!(world.players[USER].position, p(x, y + 1));
            let snapshots: Vec<_> = std::iter::from_fn(|| rx.try_recv().ok())
                .filter(|frame| frame[0] == music_tracks::UNLOCKS)
                .collect();
            assert_eq!(snapshots.len(), 1);
            assert_eq!(
                music_tracks::decode(&snapshots[0][1..]).unwrap(),
                world.players[USER].unlocked_music
            );
            assert!(world.players[USER].unlocked_music.contains(&track));

            beside_portal(&mut world, room as u16);
            assert!(world.arena_object(USER, PORTAL + room as u16));
            assert!(!std::iter::from_fn(|| rx.try_recv().ok())
                .any(|frame| frame[0] == music_tracks::UNLOCKS));
        }
        let expected = world.players[USER].unlocked_music.clone();
        assert_eq!(world.players[USER].to_save().unlocked_music, expected);
        world.logout_player(USER).unwrap();
        world.login_player(USER, "pw").unwrap();
        assert!([534, 535, 533, 541]
            .iter()
            .all(|id| world.players[USER].unlocked_music.contains(id)));
    }

    #[test]
    fn training_music_rejects_level_teleblock_and_distant_portal() {
        let mut world = world();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        world.sessions.insert(USER.into(), tx);
        let before = world.players[USER].unlocked_music.clone();
        for room in 0..4 {
            world.players.get_mut(USER).unwrap().skills = SkillSet::default();
            beside_portal(&mut world, room);
            let position = world.players[USER].position;
            assert!(world.arena_object(USER, PORTAL + room));
            assert_eq!(world.players[USER].position, position);

            let player = world.players.get_mut(USER).unwrap();
            player.skills = SkillSet::from_xp([xp_for_level(33); crate::SKILL_COUNT]);
            player.teleblock_ticks = 10;
            assert!(world.arena_object(USER, PORTAL + room));
            assert_eq!(world.players[USER].position, position);

            let player = world.players.get_mut(USER).unwrap();
            player.teleblock_ticks = 0;
            player.position = p(3200, 3200);
            assert!(world.arena_object(USER, PORTAL + room));
            assert_eq!(world.players[USER].position, p(3200, 3200));
            assert_eq!(world.players[USER].unlocked_music, before);
        }
        assert!(!std::iter::from_fn(|| rx.try_recv().ok())
            .any(|frame| frame[0] == music_tracks::UNLOCKS));
    }
}

impl WorldState {
    pub(super) fn training_site(&mut self, name: &str, id: u16) {
        let player = &self.players[name];
        match id {
            SHOP => {
                let [t, a, g, e] = player.arenas.pizazz;
                let options = PRIZES
                    .iter()
                    .map(|&(id, cost, prev)| {
                        let trade = prev
                            .map(|old| format!(" + {}", item(old).unwrap()))
                            .unwrap_or_default();
                        format!("{} ({cost} each{trade})", item(id).unwrap())
                    })
                    .collect();
                self.arena_menu(
                    name,
                    id,
                    0,
                    format!("Pizazz T {t} A {a} G {g} E {e}"),
                    options,
                );
            }
            PORTAL..STATION => {
                let room = id - PORTAL;
                let level = LEVELS[usize::from(room)];
                if player.skills.levels()[MAGIC] < level {
                    self.message(name, &format!("You need level {level} Magic to enter."));
                    return;
                }
                let &(_, _, x, y) = site(STATION + room).unwrap();
                self.teleport_player(
                    name,
                    x,
                    y + 1,
                    "Use the training station to the south. The exit is north.",
                );
                // Teleblock can reject the teleport. Discover only after arrival.
                if self.players[name].position == p(x, y + 1) {
                    self.discover_music_track(name, ROOM_TRACKS[usize::from(room)]);
                }
            }
            STATION..RETURN => {
                let room = usize::from(id - STATION);
                let level = LEVELS[room];
                if player.skills.levels()[MAGIC] < level {
                    self.message(
                        name,
                        &format!("You need level {level} Magic to practise here."),
                    );
                    return;
                }
                if self.tick_count < player.next_cast {
                    self.message(name, "Wait for your last spell to fade.");
                    return;
                }
                // The station provides practice supplies. Only credits and XP leave the room.
                let mut rng = rand::thread_rng();
                let answer: u8 = rng.gen_range(0..4);
                let (line, options) = match room {
                    0 => {
                        self.maze(name, [0, 1, 3][rng.gen_range(0..3)]);
                        return;
                    }
                    1 => {
                        let options = GOODS
                            .iter()
                            .enumerate()
                            .map(|(i, good)| {
                                let value = [30, 5, 10, 15][(4 + i - usize::from(answer)) % 4];
                                format!("Cast Low Alchemy on {good} ({value} coins)")
                            })
                            .collect();
                        ("Fill the coffer with 30 coins in one cast.".into(), options)
                    }
                    2 => {
                        let options = (1..=4)
                            .map(|n| format!("Convert {n} bones into bananas"))
                            .collect();
                        (
                            format!("Crate holds {}/8 bananas. Fill it exactly.", 7 - answer),
                            options,
                        )
                    }
                    _ => {
                        let options = SHAPES.iter().map(|s| format!("Enchant the {s}")).collect();
                        (
                            format!("Match the bonus shape: {}.", SHAPES[usize::from(answer)]),
                            options,
                        )
                    }
                };
                self.arena_menu(name, id, answer, line, options);
            }
            _ => {
                let &(_, _, x, y) = site(PORTAL + (id - RETURN)).unwrap();
                self.teleport_player(
                    name,
                    x,
                    y + 1,
                    "You return to the Mage Training Arena lobby.",
                );
            }
        }
    }

    fn maze(&mut self, name: &str, tile: u8) {
        let col = char::from(b'A' + tile % 3);
        let row = tile / 3 + 1;
        let options = [
            "North (+row)",
            "East (+letter)",
            "South (-row)",
            "West (-letter)",
        ]
        .map(String::from)
        .to_vec();
        self.arena_menu(
            name,
            STATION,
            tile,
            format!("Pull {col}{row} to C3. B2 is blocked. Board A1-C3."),
            options,
        );
    }

    pub(super) fn training_choice(&mut self, name: &str, id: u16, node: u8, choice: u8) {
        let room = usize::from(id - STATION);
        let player = self.players.get_mut(name).unwrap();
        if choice >= 4
            || player.skills.levels()[MAGIC] < LEVELS[room]
            || self.tick_count < player.next_cast
        {
            return;
        }
        if room == 0 {
            let next = pull(node, choice);
            if next != 8 {
                self.maze(name, next);
                return;
            }
        } else if choice != node {
            self.message(name, "The spell fizzles. Use the station to try again.");
            return;
        }
        player.next_cast = self.tick_count + 5;
        let balance = &mut player.arenas.pizazz[room];
        *balance = balance.saturating_add(1);
        let line = format!("{} pizazz +1. You have {balance}.", ROOMS[room]);
        self.play_sequence(name, [711, 9623, 722, 719][room]);
        self.award_xp(name, MAGIC, [43.0, 31.0, 25.0, 17.5][room]);
        self.message(name, &line);
    }

    pub(super) fn spend_points(&mut self, name: &str, choice: u8) {
        let Some(&(reward, cost, previous)) = PRIZES.get(usize::from(choice)) else {
            return;
        };
        // Legacy/traded items can occupy one slot with a quantity greater
        // than one. Only publish the wand exchange if its replacement fits.
        let mut player = self.players[name].clone();
        if player.arenas.pizazz.iter().any(|&p| p < cost) {
            self.message(name, &format!("You need {cost} pizazz from each room."));
            return;
        }
        if let Some(wand) = previous {
            if pack_count(&player, wand) == 0 {
                self.message(
                    name,
                    &format!("Bring your {} in your backpack.", item(wand).unwrap()),
                );
                return;
            }
            remove_items(&mut player, wand, 1);
        }
        if !player.add_item(reward, 1) {
            self.message(name, "Make room for your reward first.");
            return;
        }
        for points in &mut player.arenas.pizazz {
            *points -= cost;
        }
        if self.save_reward(name, player) {
            self.message(name, &format!("You buy a {}.", item(reward).unwrap()));
        }
    }
}
