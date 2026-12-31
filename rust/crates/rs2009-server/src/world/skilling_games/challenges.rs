use super::*;

// Fruit, amount per glass, level, Osman XP, harvest XP.
const SEASONS: [(u16, u32, u8, f64, f64); 4] = [
    (10847, 5, 1, 350., 30.),
    (10844, 4, 25, 1350., 40.),
    (10846, 3, 45, 2350., 50.),
    (10845, 2, 65, 3000., 60.),
];
const SEASON_NAMES: [&str; 4] = ["Winter", "Spring", "Autumn", "Summer"];

fn plunder_reward(room: u8, roll: u32, material: f64, kind: usize) -> u16 {
    if roll == 0 {
        return 9050;
    }
    let divisor = f64::from(room + 1) * 210.;
    let tier = if material < divisor / 650. {
        2
    } else if material < divisor / 250. {
        1
    } else {
        0
    };
    ARTEFACTS[tier][kind]
}
impl WorldState {
    pub(super) fn challenge(&mut self, name: &str, id: u16, reply: Option<(u8, u8)>) -> Outcome {
        let player = &self.players[name];
        let levels = player.skills.levels();
        let progress = &player.skilling_games;
        let mut rng = rand::thread_rng();
        match id {
            PYRAMID..GARDEN => {
                let room = (id - PYRAMID) as u8;
                let need = 21 + room * 10;
                if levels[THIEVING] < need {
                    self.message(name, &format!("This room requires {need} Thieving."));
                    return Ok(());
                }
                let active = self.tick_count < progress.pyramid_end;
                if room != if active { progress.rooms } else { 0 } {
                    return Err(
                        "Search each room in order, starting at I. A run lasts five minutes.",
                    );
                }
                if player.inventory.len() >= Player::INVENTORY_CAPACITY {
                    return Err("Make room for an artefact first.");
                }
                // Revision 530 PlunderUtils.rollSceptre and getChestXp.
                let odds = [1500, 1350, 1250, 1150, 1000, 1000, 1000, 1000][room as usize];
                let loot = plunder_reward(
                    room,
                    rng.gen_range(0..odds),
                    rng.gen_range(0.0..1.0),
                    rng.gen_range(0..3),
                );
                self.game_trade(name, &[], &[(loot, 1)])?;
                let progress = &mut self.players.get_mut(name).unwrap().skilling_games;
                if room == 0 {
                    progress.pyramid_end = self.tick_count + 500;
                }
                progress.rooms = room + 1;
                let xp = [60., 90., 150., 215., 300., 450., 675., 825.][room as usize];
                self.game_xp(name, THIEVING, xp * 0.66);
                self.message(
                    name,
                    &format!("Room {}/8. You find a {}.", room + 1, item(loot).unwrap()),
                );
            }
            GARDEN..PRESS => {
                let (fruit, _, need, _, xp) = SEASONS[(id - GARDEN) as usize];
                if levels[THIEVING] < need {
                    self.message(name, &format!("You need {need} Thieving to enter."));
                    return Ok(());
                }
                let Some((safe, chosen)) = reply else {
                    let safe = rng.gen_range(0..3u8);
                    let hints = ["Centre and east", "East and west", "West and centre"];
                    self.game_menu(
                        name,
                        id,
                        safe,
                        format!(
                            "{} are patrolled. Which path leads safely to the tree?",
                            hints[safe as usize]
                        ),
                        &["West", "Centre", "East"],
                    );
                    return Ok(());
                };
                if chosen != safe {
                    return Err("A garden guardian catches you. Try a different path.");
                }
                self.game_trade(name, &[], &[(fruit, 1)])?;
                self.game_xp(name, FARMING, xp);
                self.message(
                    name,
                    "You slip past the guardians. Take the fruit to the press.",
                );
            }
            PRESS => {
                let Some((_, choice)) = reply else {
                    self.game_menu(name,id,0,"Choose a season. Squeeze 5, 4, 3 or 2 fruits, or trade a juice for Thieving XP.".into(),&SEASON_NAMES);
                    return Ok(());
                };
                let Some(&(fruit, n, _, xp, _)) = SEASONS.get(choice as usize) else {
                    return Ok(());
                };
                let juice = fruit + 4;
                if pack_count(player, juice) > 0 {
                    self.game_trade(name, &[(juice, 1)], &[])?;
                    self.game_xp(name, THIEVING, xp);
                    self.message(name, "Osman's courier accepts your juice.");
                } else {
                    self.game_trade(name, &[(fruit, n)], &[(juice, 1)])?;
                    self.message(
                        name,
                        "Press again to send the juice to Osman for Thieving XP.",
                    );
                }
            }
            VINES => {
                let Some((seed, flag)) = reply else {
                    // Of the three covered plots, the left clue touches A and B,
                    // the right one B and C. There is exactly one seed.
                    let seed = rng.gen_range(0..3u8);
                    self.game_menu(
                        name,
                        id,
                        seed,
                        format!(
                            "One seed. A+B = {}, B+C = {}. Flag its plot. Points {}.",
                            u8::from(seed != 2),
                            u8::from(seed != 0),
                            player.activities.vine_points
                        ),
                        &["Flag A", "Flag B", "Flag C"],
                    );
                    return Ok(());
                };
                if flag >= 3 {
                    return Ok(());
                }
                let level = u32::from(crate::skills::level_for_xp(player.skills.xp[FARMING]));
                let player = self.players.get_mut(name).unwrap();
                player.skilling_games.ready = self.tick_count + 2;
                let points = &mut player.activities.vine_points;
                if flag == seed {
                    let earned = rng.gen_range(level..4 * level);
                    *points = points.saturating_add(earned);
                    let total = *points;
                    self.message(
                        name,
                        &format!("Seed found! You gain {earned} points and now have {total}."),
                    );
                } else {
                    *points = points.saturating_sub(10);
                    return Err("No seed here. You lose up to 10 points.");
                }
            }
            ORBS => {
                if levels[RUNECRAFTING] < 50 {
                    return Err("You need 50 Runecrafting to channel orbs.");
                }
                let Some((correct, choice)) = reply else {
                    let status = &mut self.players.get_mut(name).unwrap().skilling_games;
                    if self.tick_count >= status.orb_end {
                        status.orb_end = self.tick_count + 100;
                        status.orbs = 0;
                    }
                    let step = status.orbs;
                    let correct = rng.gen_range(0..2u8);
                    let side = if correct == 0 {
                        "behind"
                    } else {
                        "in front of"
                    };
                    self.game_menu(name,id,correct,format!("Orb {step}/6. The altar lies {side} you, facing the orb. Move it to the altar."),&["Attract","Repel"]);
                    return Ok(());
                };
                if self.tick_count >= progress.orb_end {
                    return Err("Time ran out. Start a fresh orb round.");
                }
                if correct != choice {
                    return Err("The orb drifts away.");
                }
                let count = progress.orbs + 1;
                if count == 6 {
                    self.game_trade(name, &[], &[(13650, 100)])?;
                    self.players.get_mut(name).unwrap().skilling_games.orb_end = 0;
                    self.message(name, "Six orbs restored. You receive 100 guild tokens.");
                } else {
                    self.message(name, &format!("{count}/6 orbs restored."));
                }
                self.players.get_mut(name).unwrap().skilling_games.orbs = count;
                self.game_xp(name, RUNECRAFTING, 25.);
            }
            _ => unreachable!(),
        }
        Ok(())
    }
}

#[cfg(test)]
#[test]
fn sceptre_is_available_in_each_room() {
    for room in 0..8 {
        assert_eq!(plunder_reward(room, 0, 0., 0), 9050);
        assert_ne!(plunder_reward(room, 1, 0., 0), 9050);
    }
}
