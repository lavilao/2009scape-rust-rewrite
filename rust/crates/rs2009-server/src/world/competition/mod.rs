//! Native board competitions. Each player has one seat at most. A dialogue
//! belongs to a specific board and phase and is consumed on every reply.
mod rewards;
mod rules;
#[cfg(test)]
mod tests;
use super::{chebyshev, p, pack_count, remove_items, Player, Position, WorldState, ITEM_COINS};
use rand::Rng;
use rs2009_protocol::{
    competition::{Game, Game::*, BOARDS, TICKET, TOKEN, VOID},
    packets::{self, DialogueView},
};
use rules::{Outcome, Rules, ROLES};

pub(super) const DIALOGUE: u8 = 233;
const LOBBY: u8 = 0;
const SHOP: u8 = 1;
const TERMS: u8 = 2;
const WAIT: u8 = 3;
const REVIEW: u8 = 4;
const PLAY: u8 = 5;
const QUIT: u8 = 6;
const TIMEOUT: u64 = 150;

pub(super) fn scenery() -> impl Iterator<Item = (u16, Position)> {
    BOARDS
        .into_iter()
        .map(|(game, _, x, y)| (game as u16, p(x, y)))
}
fn near(player: &Player, game: Game) -> bool {
    let (_, x, y) = game.board();
    player.position.plane == 0
        && player.tutorial_step.is_none()
        && chebyshev(&player.position, &p(x, y)) <= 1
}
fn terms(game: Game, mode: u8) -> (u32, &'static str) {
    match (game, mode) {
        (Bounty, _) => (100, "Target hunt"),
        (Duel, 1) => (100, "Melee only, no food"),
        (Duel, 2) => (1000, "All styles, no food"),
        (Clan, _) => (0, "All styles, no food"),
        _ => (0, "All styles, one meal"),
    }
}

pub(super) struct Match {
    game: Game,
    names: Vec<String>,
    mode: u8,
    rules: Rules,
    turn: usize,
    accepted: [bool; 2],
    active: bool,
    deadline: u64,
    // A duplicate click cannot complete another round in the same world tick.
    last_move: [Option<u64>; 2],
    moves: u8,
}
impl Match {
    fn seat(&self, name: &str) -> Option<usize> {
        self.names.iter().position(|n| n == name)
    }
    fn stake(&self) -> u32 {
        terms(self.game, self.mode).0
    }
    fn valid(&self, w: &WorldState, i: usize) -> bool {
        let name = &self.names[i];
        let Some(player) = w.players.get(name) else {
            return false;
        };
        if !near(player, self.game) || w.trade_index(name).is_some() {
            return false;
        }
        if self.game != Clan {
            return true;
        }
        let Some(clan) = &player.social.channel else {
            return false;
        };
        self.names.get(1 - i).is_none_or(|peer| {
            w.players
                .get(peer)
                .is_none_or(|p| p.social.channel.as_ref() != Some(clan))
        })
    }
}

impl WorldState {
    pub(super) fn match_index(&self, name: &str) -> Option<usize> {
        self.competitions
            .iter()
            .position(|m| m.seat(name).is_some())
    }
    fn board_menu(&mut self, name: &str, game: Game, page: u8, line: String, options: Vec<String>) {
        let player = self.players.get_mut(name).unwrap();
        player.dialogue = Some((game as u16, DIALOGUE, page));
        player.pending_fletch = None;
        player.pending_lamp = None;
        player.pending_jewellery = None;
        player.pending_book = None;
        player.pending_jossik = false;
        player.pending_farm = None;
        player.pending_travel = None;
        player.shop_open = None;
        self.send_to(
            name,
            &packets::encode_dialogue(&DialogueView {
                npc_index: game as u16,
                name: game.board().0.into(),
                line,
                options,
            }),
        );
    }
    pub(super) fn competition_board(&mut self, name: &str, id: u16) -> bool {
        let Some(game) = Game::from_id(id) else {
            return false;
        };
        if !near(&self.players[name], game) || self.trade_index(name).is_some() {
            self.message(name, "Stand next to the board and finish trading first.");
            return true;
        }
        if let Some(index) = self.match_index(name) {
            if self.competitions[index].game != game {
                self.message(name, "Leave your existing match first.");
            } else {
                let m = self.competitions.remove(index);
                self.show_match(&m, name);
                self.competitions.push(m);
            }
            return true;
        }
        self.claim_match(name);
        let c = self.players[name].competition;
        let (line, mut options) = match game {
            Pest => (
                format!("{} commendations. Protect the knight.", c.commendations),
                vec!["Fight four portals", "Void armour shop"],
            ),
            Assault => {
                let [a, d, h, c] = c.honour;
                (format!("Honour A {a} D {d} H {h} C {c}"), ROLES.to_vec())
            }
            Castle => (
                "Race for the flag. First capture wins.".into(),
                vec!["Join the flag race"],
            ),
            Clan => (
                format!("{} wins. One fighter per clan, no food.", c.clan_wins),
                vec!["Represent my clan"],
            ),
            Fist => (
                "Take turns hunting. Most charges wins.".into(),
                vec!["Join the hunt"],
            ),
            Duel => (
                format!("{} wins. Both must confirm the stake.", c.duels),
                vec!["Choose stake and rules"],
            ),
            Bounty => (
                format!("{} kills. Each hunter risks 100 coins.", c.bounties),
                vec!["Find a target"],
            ),
        };
        options.push("Leave");
        self.board_menu(
            name,
            game,
            LOBBY,
            line,
            options.into_iter().map(String::from).collect(),
        );
        true
    }
    pub(super) fn competition_choice(&mut self, name: &str, id: u16, page: u8, choice: u8) {
        self.players.get_mut(name).unwrap().dialogue = None;
        self.close_dialogue(name);
        let Some(game) = Game::from_id(id) else {
            return;
        };
        if !near(&self.players[name], game) || self.trade_index(name).is_some() {
            self.leave_competition(name);
            return;
        }
        if let Some(index) = self.match_index(name) {
            let mut m = self.competitions.remove(index);
            let seat = m.seat(name).unwrap();
            if game != m.game
                || self.tick_count >= m.deadline
                || !m.names.iter().enumerate().all(|(i, _)| m.valid(self, i))
            {
                self.competitions.push(m);
                self.tick_competitions();
                return;
            }
            match page {
                WAIT if choice == 0 && !m.active => {
                    self.forfeit(m, seat);
                    return;
                }
                WAIT if choice == 1 && m.active => {
                    self.confirm_forfeit(name, m);
                    return;
                }
                QUIT if choice == 1 && m.active => {
                    self.forfeit(m, seat);
                    return;
                }
                REVIEW if !m.active && m.names.len() == 2 => {
                    if choice != 1 {
                        self.forfeit(m, seat);
                        return;
                    }
                    m.accepted[seat] = true;
                    if m.accepted == [true; 2] {
                        if !self.reserve_match(&m) {
                            self.finish_match(m, Outcome::Draw);
                            return;
                        }
                        m.active = true;
                        m.turn = rand::thread_rng().gen_range(0..2);
                        if game == Fist {
                            m.turn = 0;
                        }
                        m.deadline = self.tick_count + TIMEOUT;
                    }
                }
                PLAY if m.active && seat == m.turn => {
                    let count = m.rules.view(seat).1.len();
                    if choice as usize == count {
                        self.confirm_forfeit(name, m);
                        return;
                    }
                    if (choice as usize) < count && m.last_move[seat] != Some(self.tick_count) {
                        m.last_move[seat] = Some(self.tick_count);
                        m.moves += 1;
                        m.deadline = self.tick_count + TIMEOUT;
                        let result = m.rules.play(&mut m.turn, choice as usize);
                        if !matches!(result, Outcome::Continue) {
                            self.finish_match(m, result);
                            return;
                        }
                        if m.moves >= 60 {
                            self.finish_match(m, Outcome::Draw);
                            return;
                        }
                    } else {
                        self.show_match(&m, name);
                        self.competitions.push(m);
                        return;
                    }
                }
                // Refreshing your own menu must never dismiss a confirmation
                // or a different dialogue on the other player's screen.
                _ => {
                    self.show_match(&m, name);
                    self.competitions.push(m);
                    return;
                }
            }
            self.resume_match(m);
            return;
        }
        match (game, page, choice) {
            (Pest, LOBBY, 1) => self.void_shop(name),
            (Pest, SHOP, _) => self.buy_void(name, choice),
            (Duel, LOBBY, 0) => self.board_menu(
                name,
                game,
                TERMS,
                "Select a stake per player.".into(),
                vec![
                    "Free, all styles, one meal".into(),
                    "100 coins, melee only, no food".into(),
                    "1000 coins, all styles, no food".into(),
                    "Cancel".into(),
                ],
            ),
            (Duel, TERMS, 0..=2) | (Assault, LOBBY, 0..=3) => self.enrol(name, game, choice),
            (_, LOBBY, 0) => self.enrol(name, game, if game == Clan { 2 } else { 0 }),
            _ => (),
        }
    }
    fn enrol(&mut self, name: &str, game: Game, mode: u8) {
        if game == Clan && self.players[name].social.channel.is_none() {
            self.message(name, "Join a clan channel first.");
            return;
        }
        if !self.can_stake(name, terms(game, mode).0) {
            self.message(name, "Check your coins, account mode and unclaimed purse.");
            return;
        }
        let solo = matches!(game, Pest | Assault);
        let waiting = self.competitions.iter().position(|m| {
            !solo
                && m.game == game
                && m.mode == mode
                && m.names.len() == 1
                && m.deadline > self.tick_count
                && m.valid(self, 0)
                && (game != Clan
                    || self.players[name].social.channel
                        != self.players[&m.names[0]].social.channel)
        });
        let m = if let Some(index) = waiting {
            let mut m = self.competitions.remove(index);
            m.names.push(name.to_string());
            m.deadline = self.tick_count + TIMEOUT;
            m
        } else {
            Match {
                game,
                names: vec![name.into()],
                mode,
                rules: Rules::new(game, mode),
                turn: 0,
                accepted: [false; 2],
                active: solo,
                deadline: self.tick_count + TIMEOUT,
                last_move: [None; 2],
                moves: 0,
            }
        };
        self.resume_match(m);
    }
    fn confirm_forfeit(&mut self, name: &str, m: Match) {
        self.board_menu(
            name,
            m.game,
            QUIT,
            "Forfeit and lose any stake?".into(),
            vec!["Keep playing".into(), "Forfeit".into()],
        );
        self.competitions.push(m);
    }
    fn show_match(&mut self, m: &Match, name: &str) {
        let i = m.seat(name).unwrap();
        let (page, line, options) = if m.active && m.turn == i {
            let (line, mut options) = m.rules.view(i);
            options.push("Forfeit");
            (PLAY, line, options)
        } else if let Some(other) = m.names.get(1 - i) {
            if m.active || m.accepted[i] {
                (
                    WAIT,
                    format!("Waiting for {other}."),
                    if m.active {
                        vec!["Refresh", "Forfeit"]
                    } else {
                        vec!["Cancel"]
                    },
                )
            } else {
                let (cost, rule) = terms(m.game, m.mode);
                let line = if matches!(m.game, Duel | Bounty | Clan) {
                    format!("{other} | {cost} gp each | {rule}")
                } else {
                    format!("Play against {other}?")
                };
                (REVIEW, line, vec!["Decline", "Accept"])
            }
        } else {
            (
                WAIT,
                "Looking for an opponent...".into(),
                vec!["Leave queue"],
            )
        };
        self.board_menu(
            name,
            m.game,
            page,
            line,
            options.into_iter().map(String::from).collect(),
        );
    }
    fn resume_match(&mut self, m: Match) {
        for name in &m.names {
            self.show_match(&m, name);
        }
        self.competitions.push(m);
    }
    pub(super) fn leave_competition(&mut self, name: &str) {
        if let Some(idx) = self.match_index(name) {
            let m = self.competitions.remove(idx);
            let i = m.seat(name).unwrap();
            self.forfeit(m, i);
        }
    }
    fn forfeit(&mut self, m: Match, i: usize) {
        let outcome = if !m.active {
            Outcome::Draw
        } else if m.names.len() == 1 {
            Outcome::Loss
        } else if !m.valid(self, 1 - i) {
            Outcome::Draw
        } else if m.stake() > 0 || m.moves >= 2 {
            Outcome::Win(1 - i)
        } else {
            Outcome::Draw
        };
        self.finish_match(m, outcome);
    }
    pub(super) fn tick_competitions(&mut self) {
        for idx in (0..self.competitions.len()).rev() {
            let m = &self.competitions[idx];
            let out = (0..m.names.len())
                .find(|&i| !m.valid(self, i))
                .or_else(|| (self.tick_count >= m.deadline).then_some(m.turn));
            if let Some(i) = out {
                let m = self.competitions.remove(idx);
                self.forfeit(m, i);
            }
        }
    }
}
