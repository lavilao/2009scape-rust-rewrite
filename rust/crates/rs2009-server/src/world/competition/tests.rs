use super::*;
use rs2009_db::{saves::load_save, Db};
const A: &str = "amber";
const B: &str = "blue";
fn world() -> WorldState {
    let mut w = WorldState::new(Default::default(), Db::open_in_memory().unwrap());
    for name in [A, B] {
        w.login_player(name, "pw").unwrap();
        let p = w.players.get_mut(name).unwrap();
        p.inventory.clear();
        p.add_item(ITEM_COINS, 1000);
    }
    w
}
fn board(w: &mut WorldState, name: &str, game: Game) {
    let (_, x, y) = game.board();
    w.players.get_mut(name).unwrap().position = p(x, y + 1);
    assert!(w.object_action(name, x, y));
    assert_eq!(
        w.players[name].dialogue,
        Some((game as u16, DIALOGUE, LOBBY))
    );
}
fn join(w: &mut WorldState, name: &str, game: Game) {
    board(w, name, game);
    w.dialogue_choice(name, 0);
    if game == Duel {
        w.dialogue_choice(name, 1);
    }
}
fn pair(w: &mut WorldState, game: Game) {
    for name in [A, B] {
        join(w, name, game);
    }
    assert_eq!(w.competitions.len(), 1);
    for name in [A, B] {
        assert_eq!(
            w.players[name].dialogue,
            Some((game as u16, DIALOGUE, REVIEW))
        );
        w.dialogue_choice(name, 1);
    }
    assert!(w.competitions[0].active);
}
fn current(w: &WorldState) -> String {
    let m = &w.competitions[0];
    m.names[m.turn].clone()
}
fn play(w: &mut WorldState, choice: u8) {
    w.tick_count += 1;
    let name = current(w);
    w.dialogue_choice(&name, choice);
}
fn coins(w: &WorldState, name: &str) -> u32 {
    pack_count(&w.players[name], ITEM_COINS)
}

#[test]
fn pest_loss_repair_victory_and_void_exchange() {
    let mut w = world();
    join(&mut w, A, Pest);
    for _ in 0..6 {
        play(&mut w, 0);
    }
    assert!(w.competitions.is_empty());
    assert_eq!(w.players[A].competition.commendations, 0);
    w.players.get_mut(A).unwrap().competition.commendations = 145;
    join(&mut w, A, Pest);
    for action in [0, 0, 1, 1, 4, 2, 2, 3, 3] {
        play(&mut w, action);
    }
    assert_eq!(w.players[A].competition.commendations, 150);
    board(&mut w, A, Pest);
    w.dialogue_choice(A, 1);
    w.dialogue_choice(A, 2);
    assert_eq!(w.players[A].count_item(8842), 1);
    assert!(w.item_defs.get(8842).unwrap().equipable);
    assert_eq!(w.players[A].competition.commendations, 0);
    board(&mut w, A, Pest);
    w.dialogue_choice(A, 1);
    w.dialogue_choice(A, 2);
    assert_eq!(w.players[A].count_item(8842), 1);
}
#[test]
fn assault_separate_persistent_honour_per_role() {
    let mut w = world();
    for role in 0..4 {
        board(&mut w, A, Assault);
        w.dialogue_choice(A, role);
        for _ in 0..5 {
            let Rules::Assault { call, .. } = w.competitions[0].rules else {
                panic!()
            };
            play(&mut w, call);
        }
    }
    w.logout_player(A).unwrap();
    w.login_player(A, "pw").unwrap();
    assert_eq!(w.players[A].competition.honour, [10; 4]);
}
#[test]
fn castle_barricades_catapults_capture_and_deferred_ticket_claim() {
    let mut w = world();
    pair(&mut w, Castle);
    let first = current(&w);
    let winner = if first == A { B } else { A };
    while w.players.get_mut(winner).unwrap().add_item(526, 1) {}
    // First crosses, second barricades, first clears it, second fires.
    for choice in [0, 1, 0, 2] {
        play(&mut w, choice);
    }
    let Rules::Castle { steps, .. } = w.competitions[0].rules else {
        panic!()
    };
    assert_eq!(steps, [0; 2]);
    // First wastes their shot, then both race for home.
    for choice in [2, 0, 0, 0, 0, 0, 0, 0] {
        play(&mut w, choice);
    }
    assert!(w.competitions.is_empty());
    assert_eq!(w.players[winner].competition.tickets, 2);
    w.players.get_mut(winner).unwrap().inventory.pop();
    board(&mut w, winner, Castle);
    board(&mut w, winner, Castle);
    assert_eq!(w.players[winner].count_item(TICKET), 2);
}
#[test]
fn clan_needs_opposing_channels_and_forbids_food() {
    let mut w = world();
    join(&mut w, A, Clan);
    assert!(w.competitions.is_empty());
    for n in [A, B] {
        w.players.get_mut(n).unwrap().social.channel = Some(n.into());
    }
    pair(&mut w, Clan);
    let first = current(&w);
    play(&mut w, 9);
    assert_eq!(w.competitions[0].moves, 0);
    assert_eq!(w.competitions[0].rules.view(0).1.len(), 4);
    for _ in 0..5 {
        play(&mut w, 3);
    }
    assert_eq!(w.players[&first].competition.clan_wins, 1);
}
#[test]
fn fist_swaps_roles_and_compares_charge() {
    let mut w = world();
    pair(&mut w, Fist);
    for _ in 0..2 {
        play(&mut w, 0);
        play(&mut w, 0);
    }
    assert_eq!(current(&w), B);
    for _ in 0..3 {
        play(&mut w, 1);
        play(&mut w, 1);
    }
    assert_eq!(w.players[A].count_item(TOKEN), 10);
    assert_eq!(w.players[B].count_item(TOKEN), 0);
}
#[test]
fn duel_cancels_before_consent_rechecks_coins_and_settles_logout_once() {
    let mut w = world();
    for n in [A, B] {
        join(&mut w, n, Duel);
    }
    w.dialogue_choice(A, 1);
    w.logout_player(B).unwrap();
    assert!(w.competitions.is_empty());
    assert_eq!(coins(&w, A), 1000);
    w.login_player(B, "pw").unwrap();
    for n in [A, B] {
        join(&mut w, n, Duel);
    }
    w.dialogue_choice(A, 1);
    remove_items(w.players.get_mut(A).unwrap(), ITEM_COINS, 950);
    w.dialogue_choice(B, 1);
    assert!(w.competitions.is_empty());
    assert_eq!(coins(&w, B), 1000);
    w.players.get_mut(A).unwrap().add_item(ITEM_COINS, 950);
    pair(&mut w, Duel);
    assert_eq!(coins(&w, A), 900);
    assert_eq!(coins(&w, B), 900);
    let saved = load_save(&w.db, w.players[A].uid).unwrap().unwrap();
    assert_eq!(saved.competition.purse, 100);
    assert_eq!(w.competitions[0].rules.view(0).1.len(), 2);
    w.logout_player(B).unwrap();
    assert_eq!(coins(&w, A), 1100);
    w.login_player(B, "pw").unwrap();
    assert_eq!(coins(&w, B), 900);
    w.logout_player(A).unwrap();
    w.login_player(A, "pw").unwrap();
    board(&mut w, A, Duel);
    assert_eq!(coins(&w, A), 1100);
    assert_eq!(w.players[A].competition.duels, 1);
}
#[test]
fn duel_combat_excludes_non_turns_and_pays_the_winner() {
    let mut w = world();
    pair(&mut w, Duel);
    let first = current(&w);
    let other = if first == A { B } else { A };
    w.dialogue_choice(other, 0);
    assert_eq!(w.competitions[0].moves, 0);
    assert!(w.request_trade(A, B));
    assert!(!w.accept_trade_request(B));
    for _ in 0..7 {
        play(&mut w, 0);
    }
    assert_eq!(coins(&w, &first), 1100);
    assert_eq!(coins(&w, other), 900);
    w.dialogue_choice(&first, 0);
    assert_eq!(coins(&w, &first), 1100);
}
#[test]
fn bounty_tracking_and_timeout_settle_the_opponents_deposit() {
    let mut w = world();
    pair(&mut w, Bounty);
    let winner = current(&w);
    for action in [1, 0, 2, 0, 0, 0, 0] {
        play(&mut w, action);
    }
    assert_eq!(coins(&w, &winner), 1100);
    assert_eq!(w.players[&winner].competition.bounties, 1);
    pair(&mut w, Bounty);
    let idle = current(&w);
    let before = coins(&w, &idle);
    w.tick_count += TIMEOUT;
    w.tick_competitions();
    assert_eq!(coins(&w, &idle), before);
    assert_eq!(coins(&w, A) + coins(&w, B), 2000);
    assert!(w.competitions.is_empty());
}

#[test]
fn duplicate_moves_do_not_extend_the_timer_and_refresh_cannot_cancel_an_opponents_prompt() {
    let mut w = world();
    join(&mut w, A, Pest);
    play(&mut w, 0);
    w.dialogue_choice(A, 0);
    assert_eq!(w.competitions[0].moves, 1);
    let deadline = w.competitions[0].deadline;
    w.tick_count = deadline;
    w.dialogue_choice(A, 0);
    assert!(w.competitions.is_empty());
    pair(&mut w, Duel);
    let turn = current(&w);
    let other = if turn == A { B } else { A };
    w.dialogue_choice(&turn, 2);
    w.dialogue_choice(other, 0);
    assert_eq!(
        w.players[&turn].dialogue,
        Some((Duel as u16, DIALOGUE, QUIT))
    );
    w.dialogue_choice(&turn, 1);
    assert_eq!(coins(&w, other), 1100);
}

#[test]
fn interrupted_duel_releases_each_original_deposit_once() {
    let mut w = world();
    pair(&mut w, Duel);
    // Drop the entire in-memory match without invoking logout or shutdown.
    let mut w = WorldState::new(Default::default(), w.db);
    for name in [A, B] {
        w.login_player(name, "pw").unwrap();
        assert_eq!(coins(&w, name), 900);
        board(&mut w, name, Duel);
        board(&mut w, name, Duel);
        assert_eq!(coins(&w, name), 1000);
        let save = load_save(&w.db, w.players[name].uid).unwrap().unwrap();
        assert_eq!(save.competition.purse, 0);
        assert_eq!(save.inventory, w.players[name].inventory);
    }
}

#[test]
fn deferred_purse_survives_restart_and_full_pack() {
    let mut w = world();
    pair(&mut w, Duel);
    // Deposit the remaining coins in the bank and fill all inventory slots.
    let p = w.players.get_mut(A).unwrap();
    p.bank.append(&mut p.inventory);
    while p.add_item(526, 1) {}
    w.logout_player(B).unwrap();
    let mut w = WorldState::new(Default::default(), w.db);
    w.login_player(A, "pw").unwrap();
    w.login_player(B, "pw").unwrap();
    assert_eq!(coins(&w, B), 900);
    assert_eq!(w.players[A].competition.duels, 1);
    board(&mut w, A, Duel);
    assert_eq!(w.players[A].competition.purse, 200);
    w.players.get_mut(A).unwrap().inventory.pop();
    board(&mut w, A, Duel);
    assert_eq!(coins(&w, A), 200);
    let mut w = WorldState::new(Default::default(), w.db);
    w.login_player(A, "pw").unwrap();
    board(&mut w, A, Duel);
    assert_eq!(coins(&w, A), 200);
}
