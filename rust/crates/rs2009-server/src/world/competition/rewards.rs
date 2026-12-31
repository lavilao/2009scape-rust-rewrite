use super::*;
use rs2009_db::{accounts::IronManMode, saves::settle_match};
impl WorldState {
    // While a game is live its participants cannot open the lobby to claim a
    // deposit. A process restart forgets all matches, releasing both deposits.
    pub(super) fn can_stake(&self, name: &str, amount: u32) -> bool {
        let p = &self.players[name];
        amount == 0
            || (p.iron_man_mode == IronManMode::None
                && p.competition.purse == 0
                && pack_count(p, ITEM_COINS) >= amount)
    }
    pub(super) fn reserve_match(&mut self, m: &Match) -> bool {
        let stake = m.stake();
        if stake == 0 {
            return true;
        }
        if !m.names.iter().all(|name| self.can_stake(name, stake)) {
            return false;
        }
        let mut players = [
            self.players[&m.names[0]].clone(),
            self.players[&m.names[1]].clone(),
        ];
        for p in &mut players {
            remove_items(p, ITEM_COINS, stake);
            p.competition.purse = stake;
        }
        if players[0].uid == players[1].uid
            || settle_match(&self.db, players.each_ref().map(|p| (p.uid, p.to_save()))).is_err()
        {
            return false;
        }
        for (name, p) in m.names.iter().zip(players) {
            self.players.insert(name.clone(), p);
            self.send_item_panels(name);
        }
        true
    }
    fn transfer_match(&mut self, m: &Match, winner: usize) -> bool {
        let stake = m.stake();
        if stake == 0 {
            return true;
        }
        let Some(a) = self.players.get(&m.names[0]) else {
            return false;
        };
        let Some(b) = self.players.get(&m.names[1]) else {
            return false;
        };
        if a.competition.purse != stake || b.competition.purse != stake {
            return false;
        }
        let mut saves = [(a.uid, a.to_save()), (b.uid, b.to_save())];
        // Save the win and transfer together. The subsequent claim can be
        // retried from any board, including after a restart.
        let record = &mut saves[winner].1.competition;
        if m.game == Duel {
            record.duels = record.duels.saturating_add(1);
        } else {
            record.bounties = record.bounties.saturating_add(1);
        }
        saves[winner].1.competition.purse = stake * 2;
        saves[1 - winner].1.competition.purse = 0;
        if settle_match(&self.db, saves).is_err() {
            return false;
        }
        self.players
            .get_mut(&m.names[winner])
            .unwrap()
            .competition
            .purse = stake * 2;
        self.players
            .get_mut(&m.names[1 - winner])
            .unwrap()
            .competition
            .purse = 0;
        true
    }
    pub(super) fn finish_match(&mut self, m: Match, mut outcome: Outcome) {
        if let Outcome::Win(i) = outcome {
            if !self.transfer_match(&m, i) {
                outcome = Outcome::Draw;
            }
        }
        for (i, name) in m.names.iter().enumerate() {
            let Some(p) = self.players.get_mut(name) else {
                continue;
            };
            if matches!(p.dialogue, Some((_, DIALOGUE, _))) {
                p.dialogue = None;
                self.close_dialogue(name);
            }
            let c = &mut self.players.get_mut(name).unwrap().competition;
            let line = match outcome {
                Outcome::Win(winner) if i == winner => {
                    let (balance, quantity, reward) = match m.game {
                        Pest => (&mut c.commendations, 5, "commendations"),
                        Castle => (&mut c.tickets, 2, "Castle wars tickets"),
                        Fist => (&mut c.tokens, 10, "Fist of Guthix tokens"),
                        Clan => (&mut c.clan_wins, 1, "clan win"),
                        Assault => (&mut c.honour[m.mode as usize], 10, "role honour points"),
                        Duel => (&mut c.duels, 1, "duel win"),
                        Bounty => (&mut c.bounties, 1, "bounty kill"),
                    };
                    *balance = balance.saturating_add(quantity);
                    if m.stake() == 0 && self.save_player(name).is_err() {
                        self.message(
                            name,
                            "Your reward is pending a save. Revisit the board to collect it.",
                        );
                    }
                    format!("Victory! +{quantity} {reward}.")
                }
                Outcome::Win(_) | Outcome::Loss => "Defeat. The match has ended.".into(),
                _ => "The match ended without a winner. Deposits returned.".into(),
            };
            self.message(name, &line);
            self.claim_match(name);
        }
    }
    pub(super) fn claim_match(&mut self, name: &str) {
        if self.match_index(name).is_some() {
            return;
        }
        let c = self.players[name].competition;
        if c.purse == 0 && c.tickets == 0 && c.tokens == 0 {
            return;
        }
        let mut p = self.players[name].clone();
        let mut collected = Vec::new();
        for id in [ITEM_COINS, TICKET, TOKEN] {
            let amount = match id {
                ITEM_COINS => p.competition.purse,
                TICKET => p.competition.tickets,
                _ => p.competition.tokens,
            };
            if amount == 0 {
                continue;
            }
            if pack_count(&p, id).checked_add(amount).is_none() || !p.add_item(id, amount) {
                self.message(
                    name,
                    "Make room and open any competition board to collect your payout.",
                );
                continue;
            }
            match id {
                ITEM_COINS => p.competition.purse = 0,
                TICKET => p.competition.tickets = 0,
                _ => p.competition.tokens = 0,
            }
            collected.push((id, amount));
        }
        if collected.is_empty() || !self.save_reward(name, p) {
            return;
        }
        for (id, amount) in collected {
            self.message(
                name,
                &format!("You collect {amount} x {}.", super::super::item_name(id)),
            );
        }
    }
    /// Save the consumed claim and its inventory change before publishing
    /// either. Trade escrow is absent from to_save() and must not be lost.
    pub(in crate::world) fn save_reward(&mut self, name: &str, p: Player) -> bool {
        if self.trade_index(name).is_some() {
            self.message(name, "Finish trading before collecting rewards.");
            return false;
        }
        if rs2009_db::saves::store_save(&self.db, p.uid, &p.to_save()).is_err() {
            self.message(name, "Could not save your reward. Try again.");
            return false;
        }
        self.players.insert(name.into(), p);
        self.send_item_panels(name);
        true
    }
    pub(super) fn void_shop(&mut self, name: &str) {
        let points = self.players[name].competition.commendations;
        let mut options: Vec<_> = VOID
            .iter()
            .map(|(_, label, price)| format!("{label} ({price})"))
            .collect();
        options.push("Leave".into());
        self.board_menu(name, Pest, SHOP, format!("{points} commendations"), options);
    }
    pub(super) fn buy_void(&mut self, name: &str, choice: u8) {
        let Some(&(id, label, cost)) = VOID.get(usize::from(choice)) else {
            return;
        };
        let mut p = self.players[name].clone();
        if p.competition.commendations < cost {
            self.message(name, "You need more commendations.");
            return;
        }
        if !p.add_item(id, 1) {
            self.message(name, "Free a slot first.");
            return;
        }
        p.competition.commendations -= cost;
        if self.save_reward(name, p) {
            self.message(name, &format!("You buy the {label}."));
        }
    }
}
