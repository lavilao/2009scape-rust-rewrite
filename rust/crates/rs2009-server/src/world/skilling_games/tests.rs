use super::*;
use crate::skills::{xp_for_level, SkillSet};
use rs2009_db::{
    accounts::{IronManMode, Rights},
    Db,
};

const USER: &str = "artisan";
fn world() -> WorldState {
    let mut w = WorldState::new(Default::default(), Db::open_in_memory().unwrap());
    for (uid, name) in [USER, "mate", "idle"].into_iter().enumerate() {
        let mut pl = Player::from_save(
            uid as i64 + 1,
            name,
            Rights::Player,
            IronManMode::None,
            &Default::default(),
            0,
        );
        pl.inventory.clear();
        pl.skills = SkillSet::from_xp([xp_for_level(95); crate::SKILL_COUNT]);
        w.players.insert(name.into(), pl);
    }
    w
}
fn player(w: &mut WorldState) -> &mut Player {
    w.players.get_mut(USER).unwrap()
}
fn visit_as(w: &mut WorldState, user: &str, id: u16) {
    let &(_, _, x, y) = site(id).unwrap();
    w.tick_count += 3;
    w.players.get_mut(user).unwrap().position = p(x - 1, y);
    assert!(w.object_action(user, x, y));
}
fn visit(w: &mut WorldState, id: u16) {
    visit_as(w, USER, id)
}
fn answer(w: &mut WorldState) {
    let (_, kind, correct) = w.players[USER].dialogue.unwrap();
    assert_eq!(kind, DIALOGUE);
    w.dialogue_choice(USER, correct);
}
fn count(w: &WorldState, id: u16) -> u32 {
    pack_count(&w.players[USER], id)
}

#[test]
fn every_site_has_a_distinct_action_tile_and_transport_returns() {
    let mut w = world();
    for (id, pos) in scenery() {
        let objects: Vec<_> = w
            .objects
            .iter()
            .filter(|o| o.position == pos)
            .map(|o| o.obj_id)
            .collect();
        assert_eq!(objects, vec![id], "{pos:?}");
    }
    for id in [CART, FERRY] {
        visit(&mut w, id);
        assert!(adjacent(&w.players[USER], id + 1));
        visit(&mut w, id + 1);
        assert!(adjacent(&w.players[USER], id));
    }
}
#[test]
fn teams_share_goals_but_only_contributors_claim_and_only_once() {
    for (start, prize) in [(TRAWLER, 389), (BREW, 8951)] {
        let mut w = world();
        for user in [USER, "mate", "idle"] {
            visit_as(&mut w, user, start);
        }
        if start == BREW {
            visit(&mut w, BREW + 2);
            assert_eq!(w.crews[1].duties, [0; 3]);
        }
        for _ in 0..3 {
            visit(&mut w, start + 1);
            visit_as(&mut w, "mate", start + 2);
            visit(&mut w, start + 3);
        }
        for user in [USER, "mate", "idle"] {
            visit_as(&mut w, user, start);
        }
        assert_eq!(w.players["idle"].count_item(prize), 0);
        assert!(w.players["mate"].count_item(prize) > 0);
        let n = count(&w, prize);
        assert!(n > 0);
        visit(&mut w, start);
        assert_eq!(count(&w, prize), n);
        w.tick_count += 201;
        visit(&mut w, start);
        assert_eq!(w.crews[usize::from(start == BREW)].duties, [0; 3]);
    }
}
#[test]
fn furnace_checks_real_ore_levels_location_and_replayed_replies() {
    let mut w = world();
    player(&mut w).add_item(436, 1);
    visit(&mut w, FURNACE);
    w.dialogue_choice(USER, 0);
    assert_eq!(count(&w, 436), 1);
    player(&mut w).add_item(438, 1);
    visit(&mut w, FURNACE);
    player(&mut w).position = p(3200, 3200);
    w.dialogue_choice(USER, 0);
    assert_eq!(count(&w, 438), 1);
    visit(&mut w, FURNACE);
    w.dialogue_choice(USER, 0);
    assert_eq!(count(&w, 2349), 1);
    assert_eq!(count(&w, 438) + count(&w, 436), 0);
    player(&mut w).skills = SkillSet::default();
    player(&mut w).add_item(440, 1);
    visit(&mut w, FURNACE);
    w.dialogue_choice(USER, 2);
    assert_eq!(count(&w, 440), 1);
    player(&mut w).skills = SkillSet::from_xp([xp_for_level(95); crate::SKILL_COUNT]);
    let xp = w.players[USER].skills.xp[SMITHING];
    visit(&mut w, FURNACE);
    w.dialogue_choice(USER, 2);
    w.dialogue_choice(USER, 2);
    assert_eq!(count(&w, 440), 0);
    assert_eq!(count(&w, 2353), 1);
    assert!(w.players[USER].skills.xp[SMITHING] > xp);
    for (station, choice, ore, bar) in [
        (FURNACE, 1, 440, 2351),
        (FURNACE + 1, 0, 447, 2359),
        (FURNACE + 1, 1, 449, 2361),
        (FURNACE + 1, 2, 451, 2363),
    ] {
        player(&mut w).add_item(ore, 1);
        visit(&mut w, station);
        w.dialogue_choice(USER, choice);
        assert_eq!(count(&w, ore), 0);
        assert_eq!(count(&w, bar), 1);
    }
}
#[test]
fn gnome_dishes_and_pyramid_room_order() {
    let mut w = world();
    for (choice, food) in [2259, 2191, 2209, 2084].into_iter().enumerate() {
        visit(&mut w, KITCHEN);
        w.dialogue_choice(USER, choice as u8);
        let node = w.players[USER].dialogue.unwrap().2;
        w.dialogue_choice(USER, (node - 1) % 4);
        assert_eq!(count(&w, food), 1);
    }
    visit(&mut w, PYRAMID + 1);
    assert_eq!(w.players[USER].skilling_games.rooms, 0);
    for id in PYRAMID..GARDEN {
        visit(&mut w, id);
    }
    assert_eq!(w.players[USER].skilling_games.rooms, 8);
    assert_eq!(w.players[USER].inventory.len(), 12);
    w.tick_count += 500;
    visit(&mut w, PYRAMID);
    assert_eq!(w.players[USER].skilling_games.rooms, 1);
}
#[test]
fn seasonal_fruit_juice_and_vinesweeper_points() {
    let mut w = world();
    for _ in 0..2 {
        visit(&mut w, GARDEN + 3);
        answer(&mut w);
    }
    assert_eq!(count(&w, 10845), 2);
    visit(&mut w, PRESS);
    w.dialogue_choice(USER, 3);
    assert_eq!(count(&w, 10849), 1);
    let xp = w.players[USER].skills.xp[THIEVING];
    visit(&mut w, PRESS);
    w.dialogue_choice(USER, 3);
    assert_eq!(count(&w, 10849), 0);
    assert!(w.players[USER].skills.xp[THIEVING] > xp);
    let before = player(&mut w).skills.xp[FARMING];
    for _ in 0..4 {
        visit(&mut w, VINES);
        answer(&mut w);
    }
    let points = w.players[USER].activities.vine_points;
    assert!((4 * 95..4 * 4 * 95).contains(&points));
    let save = player(&mut w).to_save();
    *player(&mut w) = Player::from_save(1, USER, Rights::Player, IronManMode::None, &save, 0);
    assert_eq!(w.players[USER].activities.vine_points, points);
    visit(&mut w, VINE_SHOP);
    w.dialogue_choice(USER, 0);
    assert_eq!(count(&w, 5295), 0);
    assert_eq!(w.players[USER].activities.vine_points, points);
    visit(&mut w, VINE_SHOP);
    w.props.xp_rates_enabled = false;
    w.dialogue_choice(USER, 2);
    assert_eq!(w.players[USER].activities.vine_points, 0);
    assert_eq!(w.players[USER].skills.xp[FARMING] - before, points);
    player(&mut w).activities.vine_points = 5800;
    for (choice, seed) in [(0, 5295), (1, 5313)] {
        visit(&mut w, VINE_SHOP);
        w.dialogue_choice(USER, choice);
        assert_eq!(count(&w, seed), 1);
    }
    assert_eq!(w.players[USER].activities.vine_points, 0);
}
#[test]
fn recharge_accepts_mixed_artefacts_of_one_tier_once() {
    for (choice, amount) in [24, 12, 6].into_iter().enumerate() {
        let mut w = world();
        let kinds = ARTEFACTS[choice];
        player(&mut w).add_item(9050, 1);
        for i in 1..amount {
            assert!(player(&mut w).add_item(kinds[i % 3], 1));
        }
        let before = player(&mut w).inventory.clone();
        visit(&mut w, RECHARGE);
        w.dialogue_choice(USER, choice as u8);
        assert_eq!(player(&mut w).inventory, before);
        assert!(player(&mut w).add_item(kinds[0], 1));
        visit(&mut w, RECHARGE);
        w.dialogue_choice(USER, choice as u8);
        w.dialogue_choice(USER, choice as u8);
        assert_eq!(count(&w, 9044), 1);
        assert_eq!(w.players[USER].inventory.len(), 1);
    }
}
#[test]
fn orb_timeout_and_token_exchange() {
    let mut w = world();
    visit(&mut w, ORBS);
    w.tick_count += 101;
    answer(&mut w);
    assert_eq!(w.players[USER].skilling_games.orbs, 0);
    for _ in 0..6 {
        visit(&mut w, ORBS);
        answer(&mut w);
    }
    assert_eq!(count(&w, 13650), 100);
    player(&mut w).add_item(13650, 900);
    visit(&mut w, ORB_SHOP);
    assert_eq!(count(&w, 13650), 0);
    assert_eq!(count(&w, 13612), 1);
}
#[test]
fn beacons_need_logs_and_must_overlap() {
    let mut w = world();
    visit(&mut w, BEACON);
    assert_eq!(w.players[USER].skilling_games.lit[0], 0);
    player(&mut w).add_item(super::super::ITEM_TINDERBOX, 1);
    for id in BEACON..PURO {
        player(&mut w).add_item(1511, 20);
        visit(&mut w, id);
    }
    assert_eq!(count(&w, 1511), 0);
    visit(&mut w, BEACON_REWARDS);
    visit(&mut w, BEACON_REWARDS);
    for id in 13659..=13661 {
        assert_eq!(count(&w, id), 1);
    }
    player(&mut w).inventory.clear();
    w.tick_count += 3000;
    visit(&mut w, BEACON_REWARDS);
    assert!(w.players[USER].inventory.is_empty());
}
#[test]
fn puro_puro_and_mortton_trade_atomically() {
    let mut w = world();
    for (item, n) in [(11242, 3), (11244, 2), (11246, 1)] {
        player(&mut w).add_item(item, n);
    }
    visit(&mut w, PURO);
    w.dialogue_choice(USER, 0);
    assert_eq!(count(&w, 11259), 1);
    player(&mut w).add_item(1511, 2);
    player(&mut w).add_item(995, 20);
    visit(&mut w, TEMPLE);
    while player(&mut w).add_item(1511, 1) {}
    let before = w.players[USER].inventory.clone();
    visit(&mut w, FLAME);
    assert_eq!(w.players[USER].inventory, before);
    assert_eq!(w.players[USER].skilling_games.repairs, 1);
    player(&mut w).inventory.truncate(3);
    visit(&mut w, FLAME);
    assert_eq!(count(&w, 3432), 1);
    visit(&mut w, PYRE);
    assert_eq!(count(&w, 3450), 1);
    visit(&mut w, CHEST);
    assert_eq!(count(&w, 3450), 0);
    assert_eq!(count(&w, 562), 5);
}

#[test]
fn sceptre_spends_one_charge_per_successful_destination() {
    let mut w = world();
    player(&mut w).add_item(9044, 1);
    for expected in [9046, 9048, 9050] {
        assert!(w.item_action(USER, 0, packets::item_action::RUB));
        w.dialogue_choice(USER, 0);
        assert_eq!(count(&w, expected), 1);
        assert!(adjacent(&w.players[USER], PYRAMID));
    }
    assert_eq!(super::super::food_heal(391), 22);
    assert_eq!(super::super::raw_food(395).unwrap().0, 397);
}
