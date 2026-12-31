//! Native skilling games. Timed rounds run on world ticks. A player owns
//! their contribution, while the trawler and distillery share crew progress.
mod challenges;
#[cfg(test)]
mod tests;
mod workshop;

use super::{chebyshev, p, pack_count, remove_items, Player, Position, WorldState};
use rand::Rng;
use rs2009_protocol::{
    packets::{self, skill_id::*, DialogueView},
    skilling_games::*,
};

pub(super) const DIALOGUE: u8 = 232;

#[derive(Debug, Clone, Copy, Default)]
struct Ticket {
    round: u64,
    score: u8,
    claimed: bool,
}
#[derive(Debug, Clone, Default)]
pub(crate) struct Progress {
    tickets: [Ticket; 2],
    ready: u64,
    pyramid_end: u64,
    rooms: u8,
    orb_end: u64,
    orbs: u8,
    lit: [u64; 14],
    repairs: u8,
}
#[derive(Default)]
pub(super) struct Crew {
    end: u64,
    duties: [u8; 3],
}

pub(super) fn scenery() -> impl Iterator<Item = (u16, Position)> {
    SITES
        .iter()
        .enumerate()
        .map(|(i, &(_, _, x, y))| (TRAWLER + i as u16, p(x, y)))
}

fn adjacent(player: &Player, id: u16) -> bool {
    site(id).is_some_and(|&(_, _, x, y)| {
        player.tutorial_step.is_none()
            && player.position.plane == 0
            && chebyshev(&player.position, &p(x, y)) <= 1
    })
}

// PlunderData uses the same material sets for loot and recharge payment.
const ARTEFACTS: [[u16; 3]; 3] = [[9026, 9032, 9036], [9030, 9038, 9042], [9028, 9034, 9040]];

type Outcome = Result<(), &'static str>;
impl WorldState {
    pub(super) fn skilling_game_object(&mut self, name: &str, id: u16) -> bool {
        if site(id).is_none() {
            return false;
        }
        let player = self.players.get_mut(name).unwrap();
        if matches!(player.dialogue, Some((_, DIALOGUE, _))) {
            player.dialogue = None;
            self.close_dialogue(name);
        }
        self.skilling_interaction(name, id, None);
        true
    }

    pub(super) fn skilling_game_choice(&mut self, name: &str, id: u16, node: u8, choice: u8) {
        self.players.get_mut(name).unwrap().dialogue = None;
        self.close_dialogue(name);
        self.skilling_interaction(name, id, Some((node, choice)));
    }

    fn skilling_interaction(&mut self, name: &str, id: u16, reply: Option<(u8, u8)>) {
        if !adjacent(&self.players[name], id) {
            self.message(name, "Stand next to the activity first.");
            return;
        }
        if self.tick_count < self.players[name].skilling_games.ready {
            self.message(name, "Finish your last action first.");
            return;
        }
        let result = match id {
            TRAWLER..KITCHEN => self.crew_game(name, id),
            KITCHEN => self.game_station(name, id, reply),
            PYRAMID..FURNACE => self.challenge(name, id, reply),
            CART..=FERRY_BACK => {
                let (_, _, x, y) = *site(if id % 2 == 1 { id + 1 } else { id - 1 }).unwrap();
                self.teleport_player(name, x, y + 1, "You arrive at the other end of the route.");
                Ok(())
            }
            _ => self.game_station(name, id, reply),
        };
        if let Err(msg) = result {
            self.message(name, msg);
        }
    }

    fn game_menu(&mut self, name: &str, id: u16, node: u8, line: String, options: &[&str]) {
        let player = self.players.get_mut(name).unwrap();
        player.pending_fletch = None;
        player.pending_lamp = None;
        player.pending_jewellery = None;
        player.pending_book = None;
        player.pending_jossik = false;
        player.shop_open = None;
        player.dialogue = Some((id, DIALOGUE, node));
        self.send_to(
            name,
            &packets::encode_dialogue(&DialogueView {
                npc_index: id,
                name: site(id).unwrap().0.into(),
                line,
                options: options.iter().map(|s| s.to_string()).collect(),
            }),
        );
    }

    fn game_xp(&mut self, name: &str, skill: usize, xp: f64) {
        self.award_xp(name, skill, xp);
        self.players.get_mut(name).unwrap().skilling_games.ready = self.tick_count + 2;
    }

    // Stage the complete inventory exchange before mutating any points or timers.
    fn game_trade(&mut self, name: &str, take: &[(u16, u32)], give: &[(u16, u32)]) -> Outcome {
        let player = self.players.get_mut(name).unwrap();
        let before = player.inventory.clone();
        for &(id, n) in take {
            if pack_count(player, id) < n {
                player.inventory = before;
                let label = self.item_defs.name(id);
                self.message(name, &format!("Bring {n} x {label} in your pack."));
                return Err("No supplies were spent.");
            }
            remove_items(player, id, n);
        }
        for &(id, n) in give {
            if (Player::stackable(id) && pack_count(player, id).checked_add(n).is_none())
                || !player.add_item(id, n)
            {
                player.inventory = before;
                return Err("Make room in your pack and try again.");
            }
        }
        self.send_item_panels(name);
        Ok(())
    }

    fn crew_game(&mut self, name: &str, id: u16) -> Outcome {
        let game = usize::from(id >= BREW);
        let trawler = game == 0;
        let duty = (id - TRAWLER) % 4;
        let now = self.tick_count;
        let player = self.players.get_mut(name).unwrap();
        if !trawler && player.skills.levels()[COOKING] < 40 {
            return Err("You need 40 Cooking to join the brewers.");
        }
        let crew = &mut self.crews[game];
        let ticket = &mut player.skilling_games.tickets[game];
        if now >= crew.end {
            if duty != 0 {
                return Err("The round has ended. Join a new crew at the start.");
            }
            *crew = Crew {
                end: now + 200,
                duties: [0; 3],
            };
        }
        let complete = crew.duties == [3; 3];
        if ticket.round != crew.end {
            if duty != 0 {
                return Err("Join the crew at the start first.");
            }
            if complete {
                return Err("This crew has finished. Wait for the next round.");
            }
            *ticket = Ticket {
                round: crew.end,
                ..Default::default()
            };
        }
        if ticket.claimed {
            return Err("You already collected your share of this round.");
        }
        if complete && duty == 0 {
            let score = ticket.score;
            if score == 0 {
                return Err("Only working crew members earn a share.");
            }
            let level = player.skills.levels()[FISHING];
            let fish = match level {
                81.. => 389,
                79.. => 395,
                _ => 317,
            };
            let (item, n, skill) = if trawler {
                (fish, 1, FISHING)
            } else {
                (8951, 10 + u32::from(score), COOKING)
            };
            self.game_trade(name, &[], &[(item, n)])?;
            self.players.get_mut(name).unwrap().skilling_games.tickets[game].claimed = true;
            self.game_xp(name, skill, 30. * f64::from(score));
            self.message(
                name,
                &format!(
                    "Your share for {score} tasks is {n} x {}.",
                    self.item_defs.name(item)
                ),
            );
            return Ok(());
        }
        if duty > 0 {
            let i = usize::from(duty - 1);
            if crew.duties[i] >= 3 {
                return Err("This job is done. Check the crew board.");
            }
            if !trawler && i > 0 && crew.duties[i - 1] <= crew.duties[i] {
                return Err("Load the hopper, stoke the boiler, then bottle each batch.");
            }
            crew.duties[i] += 1;
            ticket.score += 1;
            player.skilling_games.ready = now + 3;
        }
        let [a, b, c] = crew.duties;
        let tasks = if trawler {
            "Patch, bail, mend"
        } else {
            "Load, stoke, bottle"
        };
        let status = format!(
            "{tasks} to 3 each. Crew {a}/{b}/{c}. You {}. {}s left. Return to start for pay.",
            ticket.score,
            (crew.end - now) * 3 / 5
        );
        let round = crew.end;
        for (member, p) in &self.players {
            let t = p.skilling_games.tickets[game];
            if t.round == round && !t.claimed && member != name {
                self.message(
                    member,
                    &format!(
                        "{tasks} to 3 each. Crew {a}/{b}/{c}. Your score {}.",
                        t.score
                    ),
                );
            }
        }
        self.message(name, &status);
        Ok(())
    }
}
