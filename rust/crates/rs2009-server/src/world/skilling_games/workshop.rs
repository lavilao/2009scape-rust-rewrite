use super::*;

// Ingredient, minimum Smithing, product and XP. The blast furnace supplies fuel.
const SMELTS: [(u16, u8, u16, f64); 6] = [
    (436, 1, 2349, 6.2),
    (440, 15, 2351, 12.5),
    (440, 30, 2353, 17.5),
    (447, 50, 2359, 30.),
    (449, 70, 2361, 37.5),
    (451, 85, 2363, 50.),
];
// AFUBeacon base reward by site and AFUTimer bonus by simultaneous count.
const BEACONS: [(u8, f64); 14] = [
    (43, 216.2),
    (43, 235.8),
    (48, 193.8),
    (53, 178.5),
    (59, 194.3),
    (62, 86.7),
    (68, 224.4),
    (72, 194.8),
    (76, 195.3),
    (79, 249.9),
    (83, 201.),
    (87, 255.),
    (89, 198.9),
    (92, 147.9),
];
const BONUS: [f64; 14] = [
    608.4, 1622.4, 1987.4, 2149.6, 2149.6, 2514.6, 2555.2, 2758., 2839.1, 3041.9, 3123., 3244.7,
    3366.4, 4867.4,
];

impl WorldState {
    pub(super) fn game_station(&mut self, name: &str, id: u16, reply: Option<(u8, u8)>) -> Outcome {
        let player = &self.players[name];
        let levels = player.skills.levels();
        match id {
            KITCHEN => {
                let dishes = [
                    (2259, 29, 150.),
                    (2191, 30, 154.),
                    (2209, 16, 100.),
                    (2084, 6, 50.),
                ];
                let Some((node, answer)) = reply else {
                    self.game_menu(
                        name,
                        id,
                        0,
                        "Use the training pantry. Choose a dish and match its ingredients.".into(),
                        &[
                            "Cheese+tom batta",
                            "Worm hole bowl",
                            "Chocchip crunchies",
                            "Fruit blast cocktail",
                        ],
                    );
                    return Ok(());
                };
                if node == 0 {
                    let Some(&(food, need, _)) = dishes.get(answer as usize) else {
                        return Ok(());
                    };
                    if levels[COOKING] < need {
                        self.message(name, &format!("You need {need} Cooking for this dish."));
                        return Ok(());
                    }
                    let extras = [
                        "Tomato and cheese",
                        "King worms",
                        "Chocolate chips",
                        "Pineapple and lime",
                    ];
                    let shift = rand::thread_rng().gen_range(0..4u8);
                    let mut choices = extras;
                    choices.rotate_right(shift.into());
                    self.game_menu(
                        name,
                        id,
                        1 + answer * 4 + (answer + shift) % 4,
                        format!("Which ingredients finish the {}?", item(food).unwrap()),
                        &choices,
                    );
                    return Ok(());
                }
                if answer != (node - 1) % 4 {
                    return Err("Wrong ingredients. The chef sets a fresh tray out.");
                }
                let (food, _, xp) = dishes[((node - 1) / 4) as usize];
                self.game_trade(name, &[], &[(food, 1)])?;
                self.game_xp(name, COOKING, xp);
                self.message(name, &format!("You prepare a {}.", item(food).unwrap()));
            }
            FURNACE..BEACON => {
                let Some((_, choice)) = reply else {
                    let options = if id == FURNACE {
                        [
                            "Bronze (copper + tin)",
                            "Iron (iron ore)",
                            "Steel (iron ore)",
                        ]
                    } else {
                        ["Mithril", "Adamantite", "Runite"]
                    };
                    self.game_menu(
                        name,
                        id,
                        0,
                        "Bring the ore. The furnace supplies the coal.".into(),
                        &options,
                    );
                    return Ok(());
                };
                if choice >= 3 {
                    return Ok(());
                }
                let (ore, need, bar, xp) = SMELTS[(id - FURNACE) as usize * 3 + choice as usize];
                if levels[SMITHING] < need {
                    self.message(name, &format!("You need {need} Smithing for this bar."));
                    return Ok(());
                }
                let materials = [(ore, 1), (438, 1)];
                self.game_trade(
                    name,
                    &materials[..if ore == 436 { 2 } else { 1 }],
                    &[(bar, 1)],
                )?;
                self.game_xp(name, SMITHING, xp);
                self.message(name, &format!("You collect a {}.", item(bar).unwrap()));
            }
            BEACON..PURO => {
                let ix = (id - BEACON) as usize;
                let (need, base) = BEACONS[ix];
                if levels[FIREMAKING] < need {
                    self.message(
                        name,
                        &format!("You need {need} Firemaking to light this beacon."),
                    );
                    return Ok(());
                }
                if player.skilling_games.lit[ix] > self.tick_count {
                    return Err("This beacon is still burning.");
                }
                if pack_count(player, super::super::ITEM_TINDERBOX) == 0 {
                    return Err("Bring a tinderbox to light this beacon.");
                }
                self.game_trade(name, &[(1511, 20)], &[])?;
                let lit = &mut self.players.get_mut(name).unwrap().skilling_games.lit;
                lit[ix] = self.tick_count + 3000;
                let count = lit.iter().filter(|&&end| end > self.tick_count).count();
                self.game_xp(name, FIREMAKING, base + BONUS[count - 1]);
                self.message(
                    name,
                    &format!(
                        "{count}/14 beacons alight. Visit the keeper for rewards at 6, 10 or 14."
                    ),
                );
            }
            BEACON_REWARDS => {
                let count = player
                    .skilling_games
                    .lit
                    .iter()
                    .filter(|&&end| end > self.tick_count)
                    .count();
                let prize = match count {
                    14 => 13661,
                    10..=13 => 13660,
                    6..=9 => 13659,
                    _ => return Err("Light at least six beacons at once."),
                };
                let owns = |id| player.count_item(id) > 0 || player.bank.iter().any(|s| s.id == id);
                let rewards: Vec<_> = (13659..=prize)
                    .filter(|&id| !owns(id))
                    .map(|id| (id, 1))
                    .collect();
                if rewards.is_empty() {
                    return Err("You already have the rewards for this many beacons.");
                }
                self.game_trade(name, &[], &rewards)?;
                self.message(name, "The keeper hands over your firemaking equipment.");
            }
            PURO => {
                let Some((_, choice)) = reply else {
                    self.game_menu(
                        name,
                        id,
                        0,
                        "Exchange filled jars for a magic net or jar generator.".into(),
                        &[
                            "3 gourmet, 2 earth, 1 essence",
                            "3 essence, 2 eclectic, 1 nature",
                        ],
                    );
                    return Ok(());
                };
                let (first, prize) = match choice {
                    0 => (11242, 11259),
                    1 => (11246, 11258),
                    _ => return Ok(()),
                };
                if prize == 11258
                    && (player.count_item(prize) > 0 || player.bank.iter().any(|s| s.id == prize))
                {
                    return Err("You already have a jar generator.");
                }
                self.game_trade(
                    name,
                    &[(first, 3), (first + 2, 2), (first + 4, 1)],
                    &[(prize, 1)],
                )?;
                self.message(
                    name,
                    &format!("Elnock hands you a {}.", item(prize).unwrap()),
                );
            }
            TEMPLE => {
                if levels[CRAFTING] < 20 {
                    return Err("You need 20 Crafting to repair the temple.");
                }
                self.game_trade(name, &[(1511, 1)], &[])?;
                let progress = &mut self.players.get_mut(name).unwrap().skilling_games;
                progress.repairs = progress.repairs.saturating_add(1);
                self.game_xp(name, CRAFTING, 20.);
                self.message(
                    name,
                    "The wall holds. Sanctify oil at the flame for 10 coins.",
                );
            }
            FLAME => {
                if player.skilling_games.repairs == 0 {
                    return Err("Repair the temple before using its flame.");
                }
                let cost = if pack_count(player, 3424) > 0 {
                    (3424, 1)
                } else {
                    (995, 10)
                };
                self.game_trade(name, &[cost], &[(3432, 1), (3396, 1)])?;
                self.players.get_mut(name).unwrap().skilling_games.repairs -= 1;
                self.message(
                    name,
                    "You bless the oil. Take a log and the fallen shade's remains to the pyre.",
                );
            }
            PYRE => {
                if levels[FIREMAKING] < 5 {
                    return Err("You need 5 Firemaking for a funeral pyre.");
                }
                self.game_trade(
                    name,
                    &[(1511, 1), (3432, 1), (3396, 1)],
                    &[(3436, 1), (3450, 1)],
                )?;
                // Ordinary pyre logs give 10 XP to prepare and 50 XP to burn.
                self.game_xp(name, FIREMAKING, 60.);
                self.game_xp(name, PRAYER, 25.);
                self.message(
                    name,
                    "The shade is at rest. A bronze key appears on the stone.",
                );
            }
            CHEST => {
                self.game_trade(name, &[(3450, 1)], &[(995, 100), (562, 5)])?;
                self.message(name, "You find 100 coins and five chaos runes.");
            }
            BREW_SHOP => self.game_trade(name, &[(8951, 100)], &[(8952, 1)])?,
            ORB_SHOP => self.game_trade(name, &[(13650, 1000)], &[(13612, 1)])?,
            RECHARGE => {
                let Some((_, choice)) = reply else {
                    self.game_menu(
                        name,
                        id,
                        0,
                        "Recharge a depleted sceptre using your plunder.".into(),
                        &[
                            "24 clay artefacts",
                            "12 stone artefacts",
                            "6 gold artefacts",
                        ],
                    );
                    return Ok(());
                };
                let (mut amount, kinds) = match choice {
                    0 => (24, ARTEFACTS[0]),
                    1 => (12, ARTEFACTS[1]),
                    2 => (6, ARTEFACTS[2]),
                    _ => return Ok(()),
                };
                let Some(id) = [9050, 9048, 9046]
                    .into_iter()
                    .find(|&id| pack_count(player, id) > 0)
                else {
                    return Err("Bring a partially charged or empty sceptre in your pack.");
                };
                let mut take = vec![(id, 1)];
                for kind in kinds {
                    let n = amount.min(pack_count(player, kind));
                    if n > 0 {
                        take.push((kind, n));
                        amount -= n;
                    }
                }
                if amount > 0 {
                    return Err("Bring enough artefacts of that material.");
                }
                self.game_trade(name, &take, &[(9044, 1)])?;
                self.message(name, "The sceptre now has three charges.");
            }
            VINE_SHOP => {
                let points = player.activities.vine_points;
                let Some((_, choice)) = reply else {
                    self.game_menu(
                        name,
                        id,
                        0,
                        format!(
                            "You have {points} points. Choose a seed or convert all points to XP."
                        ),
                        &[
                            "Ranarr seed (4000)",
                            "Willow seed (1800)",
                            "All points for Farming XP",
                        ],
                    );
                    return Ok(());
                };
                let (id, cost) = match choice {
                    0 => (5295, 4000),
                    1 => (5313, 1800),
                    2 if points > 0 => {
                        let level =
                            f64::from(crate::skills::level_for_xp(player.skills.xp[FARMING]));
                        let xp = f64::from(points) / ((40. - level) / 5.).max(1.);
                        self.players.get_mut(name).unwrap().activities.vine_points = 0;
                        self.game_xp(name, FARMING, xp);
                        self.message(name, "You exchange your points for Farming XP.");
                        return Ok(());
                    }
                    2 => return Err("Flag more seeds first."),
                    _ => return Ok(()),
                };
                if points < cost {
                    return Err("Flag more seeds first.");
                }
                self.game_trade(name, &[], &[(id, 1)])?;
                self.players.get_mut(name).unwrap().activities.vine_points -= cost;
            }
            _ => unreachable!(),
        }
        Ok(())
    }
}
