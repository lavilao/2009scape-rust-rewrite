use super::*;
const USER: &str = "plateau";
fn world() -> WorldState {
    let mut w = WorldState::new(Default::default(), rs2009_db::Db::open_in_memory().unwrap());
    w.login_player(USER, "pw").unwrap();
    w.props.xp_rates_enabled = false;
    w.props.default_xp_rate = 1.0;
    w.players.get_mut(USER).unwrap().inventory.clear();
    w
}
fn talk(w: &mut WorldState, id: u16, choice: u8) {
    let (s, plane) = d::ACTORS.iter().find(|(s, _)| s.id == id).unwrap();
    w.players.get_mut(USER).unwrap().position = Position {
        x: s.x - 1,
        y: s.y,
        plane: *plane,
    };
    let n = w
        .npcs
        .iter()
        .find(|n| {
            n.npc_id == id
                && n.spawn
                    == Position {
                        x: s.x,
                        y: s.y,
                        plane: *plane,
                    }
        })
        .unwrap();
    assert_eq!(n.wander_radius, 0);
    let index = n.index;
    assert!(w.talk_to(USER, index));
    w.dialogue_choice(USER, choice);
}
fn object(w: &mut WorldState, x: u16, y: u16, plane: u8) {
    w.players.get_mut(USER).unwrap().position = Position { x: x - 1, y, plane };
    assert!(w.object_action(USER, x, y));
}
fn give(w: &mut WorldState, id: u16, n: u32) {
    let p = w.players.get_mut(USER).unwrap();
    for _ in 0..n {
        assert!(p.add_item(id, 1));
    }
}
fn read(w: &mut WorldState, id: u16) {
    let slot = w.players[USER]
        .inventory
        .iter()
        .position(|s| s.id == id)
        .unwrap();
    assert!(w.item_action(USER, slot as u8, packets::item_action::CHECK));
}
fn stage(w: &WorldState) -> u8 {
    w.players[USER].stage(d::ID)
}
fn reconnect(w: &mut WorldState) {
    assert!(w.logout_player(USER).unwrap());
    w.login_player(USER, "pw").unwrap();
}
fn meet_harold(w: &mut WorldState) {
    talk(w, 1060, 0);
    assert_eq!(stage(w), 5);
    talk(w, 1080, 1);
    assert_eq!(stage(w), 5); // wrong subject
    talk(w, 1080, 0);
    assert_eq!(stage(w), 10);
    talk(w, 1078, 0);
    assert_eq!(stage(w), 11);
    talk(w, 1080, 0);
    assert_eq!(stage(w), 12);
    talk(w, 1078, 0);
    assert_eq!(stage(w), 12); // no ale
    give(w, 1905, 1);
    talk(w, 1078, 0);
    assert_eq!(stage(w), 13);
    assert_eq!(w.players[USER].count_item(1905), 0);
}
#[test]
fn death_plateau_full_original_progression_through_world_actions_and_reconnects() {
    let mut w = world();
    let attack = w.players[USER].skills.xp[packets::skill_id::ATTACK];
    let qp = w.players[USER].quest_points;
    // No skill, combat, prerequisite quest, or QP requirement exists in source.
    assert_eq!(qp, 0);
    meet_harold(&mut w);
    talk(&mut w, 1078, 1);
    assert_eq!(stage(&w), 13); // no cocktail
    give(&mut w, 2028, 1);
    talk(&mut w, 1078, 1);
    assert_eq!(stage(&w), 14);
    give(&mut w, 995, 500);
    talk(&mut w, 1078, 2); // choose gamble, then stake > original 200 bankroll
    w.dialogue_choice(USER, 2);
    assert_eq!(stage(&w), 15);
    assert_eq!(w.players[USER].count_item(995), 200);
    assert_eq!(w.players[USER].count_item(3103), 1);
    read(&mut w, 3103);
    assert_eq!(stage(&w), 16);
    assert_eq!(w.players[USER].count_item(3103), 0);
    assert_eq!(w.players[USER].count_item(3102), 1);
    object(&mut w, 2895, 3567, 0); // door stays locked
    assert_eq!(stage(&w), 16);
    for (ball, _, x, y) in d::BALLS {
        w.players.get_mut(USER).unwrap().position = tile(x - 1, y);
        assert!(w.pickup_item(USER, x, y, ball));
    }
    // Wrong plate placement consumes a real ball; clearing it returns that ball.
    object(&mut w, 2894, 3564, 0);
    w.dialogue_choice(USER, 0);
    assert_eq!(stage(&w), 16);
    assert_eq!(w.players[USER].count_item(3109), 0);
    reconnect(&mut w);
    assert_eq!(w.players[USER].death_plateau.balls[0], 3109);
    object(&mut w, 2894, 3564, 0);
    w.dialogue_choice(USER, 5);
    assert_eq!(w.players[USER].count_item(3109), 1);
    for (plate, ball) in d::SOLUTION.into_iter().enumerate().skip(1) {
        let (_, x, y) = d::PLATES[plate];
        object(&mut w, x, y, 0);
        let choice = d::BALLS.iter().position(|s| s.0 == ball).unwrap() as u8;
        w.dialogue_choice(USER, choice);
    }
    assert_eq!(stage(&w), 19);
    object(&mut w, 2895, 3567, 0);
    assert_eq!(w.players[USER].position, tile(2895, 3568));
    object(&mut w, 2858, 3577, 0);
    assert_eq!(w.players[USER].position, tile(2269, 4752));
    talk(&mut w, 1070, 0);
    assert_eq!(stage(&w), 19); // wrong subject
    talk(&mut w, 1070, 1);
    assert_eq!(stage(&w), 20);
    object(&mut w, 2269, 4751, 0);
    assert_eq!(w.players[USER].position, tile(2858, 3577));
    talk(&mut w, 1071, 1);
    assert_eq!(stage(&w), 20); // reject errand
    talk(&mut w, 1071, 0);
    assert_eq!(stage(&w), 21);
    talk(&mut w, 1082, 0);
    assert_eq!(stage(&w), 22);
    talk(&mut w, 1060, 0);
    assert_eq!(stage(&w), 23);
    assert_eq!(w.players[USER].count_item(3114), 1);
    talk(&mut w, 1082, 0);
    assert_eq!(stage(&w), 24);
    assert_eq!(w.players[USER].count_item(3114), 0);
    talk(&mut w, 1082, 0); // no iron bar: keep climbing boots
    assert_eq!(w.players[USER].count_item(3105), 1);
    give(&mut w, 2351, 1);
    talk(&mut w, 1082, 0);
    assert_eq!(w.players[USER].count_item(3105), 0);
    assert_eq!(w.players[USER].count_item(2351), 0);
    assert_eq!(w.players[USER].count_item(3107), 1);
    give(&mut w, 2309, 10);
    give(&mut w, 333, 9);
    let before = w.players[USER].inventory.clone();
    talk(&mut w, 1071, 0); // all 21 items must be present together
    assert_eq!(w.players[USER].inventory, before);
    assert_eq!(stage(&w), 24);
    give(&mut w, 333, 1);
    talk(&mut w, 1071, 0);
    assert_eq!(stage(&w), 25);
    for item in [3107, 2309, 333] {
        assert_eq!(w.players[USER].count_item(item), 0);
    }
    read(&mut w, 3104);
    talk(&mut w, 1060, 0);
    assert_eq!(stage(&w), 25); // cannot skip path check
    assert_eq!(w.players[USER].count_item(3104), 1);
    object(&mut w, 2820, 3558, 0);
    assert_eq!(w.players[USER].position, tile(2820, 3559));
    object(&mut w, 2818, 3559, 0);
    reconnect(&mut w);
    // Movement entry, not a manufactured final turn-in, certifies the path.
    w.players.get_mut(USER).unwrap().position = tile(2865, 3609);
    assert!(w.set_walk_target(USER, 2866, 3609, false));
    w.step_tick();
    assert_eq!(stage(&w), 26);
    reconnect(&mut w);
    talk(&mut w, 1060, 0);
    assert_eq!(stage(&w), STAGE_COMPLETE);
    let p = &w.players[USER];
    assert_eq!(p.quest_points, qp + 1);
    assert_eq!(p.skills.xp[packets::skill_id::ATTACK], attack + 3000);
    assert_eq!(p.count_item(3097), 1);
    assert_eq!(p.count_item(3102), 0);
    assert_eq!(p.count_item(3104), 0);
    let pack = p.inventory.clone();
    w.dialogue_choice(USER, 0);
    talk(&mut w, 1060, 0);
    assert_eq!(w.players[USER].inventory, pack);
    assert_eq!(w.players[USER].quest_points, qp + 1);
}
#[test]
fn death_plateau_wager_bankroll_uses_actual_dice_and_preserves_atomicity() {
    let mut w = world();
    meet_harold(&mut w);
    give(&mut w, 995, 1000);
    w.plateau_wager(USER, 1001, [1, 1, 5, 5]);
    assert_eq!(w.players[USER].count_item(995), 1000);
    w.plateau_wager(USER, 50, [5, 5, 1, 1]);
    assert_eq!(w.players[USER].count_item(995), 950);
    assert_eq!(w.players[USER].death_plateau.harold_money, 250);
    w.plateau_wager(USER, 100, [1, 1, 5, 5]);
    assert_eq!(w.players[USER].count_item(995), 1050);
    assert_eq!(w.players[USER].death_plateau.harold_money, 150);
    reconnect(&mut w);
    assert_eq!(w.players[USER].death_plateau.harold_money, 150);
    while w.players[USER].inventory.len() < 28 {
        give(&mut w, 526, 1);
    }
    let pack = w.players[USER].inventory.clone();
    w.plateau_wager(USER, 500, [1, 1, 5, 5]); // cannot receive the IOU
    assert_eq!(w.players[USER].inventory, pack);
    assert_eq!(w.players[USER].death_plateau.harold_money, 150);
    assert_eq!(stage(&w), 13);
    w.players.get_mut(USER).unwrap().inventory.pop();
    w.plateau_wager(USER, 500, [1, 1, 5, 5]);
    assert_eq!(stage(&w), 15);
}
#[test]
fn death_plateau_lost_props_planes_proximity_and_replies_are_validated() {
    let mut w = world();
    meet_harold(&mut w);
    w.players.get_mut(USER).unwrap().quests.insert(20, 23);
    give(&mut w, 3105, 1);
    talk(&mut w, 1060, 0);
    assert_eq!(w.players[USER].count_item(3114), 1);
    talk(&mut w, 1060, 0);
    assert_eq!(w.players[USER].count_item(3114), 1);
    // A banked prop is retained rather than duplicated.
    let p = w.players.get_mut(USER).unwrap();
    remove_items(p, 3114, 1);
    p.bank.push(rs2009_db::saves::ItemStack {
        id: 3114,
        amount: 1,
    });
    talk(&mut w, 1060, 0);
    assert_eq!(w.players[USER].count_item(3114), 0);
    talk(&mut w, 1082, 0);
    assert_eq!(stage(&w), 23);
    let (s, plane) = d::ACTORS[2];
    let npc = w.npcs.iter().find(|n| n.npc_id == s.id).unwrap().index;
    w.players.get_mut(USER).unwrap().position = tile(s.x, s.y);
    assert_eq!(plane, 1);
    assert!(!w.plateau_talk(USER, s.id, tile_on(s.x, s.y, plane), npc));
    // An opened dialogue cannot be completed remotely or with an invalid option.
    w.players.get_mut(USER).unwrap().quests.insert(20, 0);
    talk(&mut w, 1060, 255);
    assert_eq!(stage(&w), 0);
    let n = w.npcs.iter().find(|n| n.npc_id == 1060).unwrap().index;
    w.players.get_mut(USER).unwrap().position = tile(2897, 3528);
    assert!(w.talk_to(USER, n));
    w.players.get_mut(USER).unwrap().position = tile(3200, 3200);
    w.dialogue_choice(USER, 0);
    assert_eq!(stage(&w), 0);
}
#[test]
fn death_plateau_access_routes_return_and_doors_enforce_progress() {
    let mut w = world();
    for (x, y) in [(2899, 3563), (2899, 3539)] {
        object(&mut w, x, y, 0);
        assert_eq!(w.players[USER].position.plane, 1);
        object(&mut w, x, y, 1);
        assert_eq!(w.players[USER].position.plane, 0);
    }
    w.players.get_mut(USER).unwrap().quests.insert(20, 19);
    w.players.get_mut(USER).unwrap().position = tile(2824, 3555);
    assert!(w.object_action(USER, 2823, 3555));
    assert_eq!(w.players[USER].position, tile(2824, 3555));
    w.players.get_mut(USER).unwrap().quests.insert(20, 20);
    assert!(w.object_action(USER, 2823, 3555));
    assert_eq!(w.players[USER].position, tile(2822, 3555));
    object(&mut w, 2820, 3558, 0);
    assert_eq!(w.players[USER].position, tile(2819, 3558));
}
#[test]
fn death_plateau_claw_reward_unlock_checks_smithing_bars_and_hammer() {
    let mut w = world();
    object(&mut w, 3227, 3199, 0);
    assert!(w.players[USER].dialogue.is_none());
    w.players.get_mut(USER).unwrap().quests.insert(20, 100);
    give(&mut w, 2349, 2);
    object(&mut w, 3227, 3199, 0);
    w.dialogue_choice(USER, 0);
    assert_eq!(w.players[USER].count_item(3095), 0); // level gate
    w.players
        .get_mut(USER)
        .unwrap()
        .skills
        .add_xp(packets::skill_id::SMITHING, 2000.0, 1.0);
    object(&mut w, 3227, 3199, 0);
    w.dialogue_choice(USER, 0);
    assert_eq!(w.players[USER].count_item(3095), 0); // no hammer
    give(&mut w, 2347, 1);
    let xp = w.players[USER].skills.xp[packets::skill_id::SMITHING];
    object(&mut w, 3227, 3199, 0);
    w.dialogue_choice(USER, 0);
    assert_eq!(w.players[USER].count_item(3095), 1);
    assert_eq!(w.players[USER].count_item(2349), 0);
    assert_eq!(
        w.players[USER].skills.xp[packets::skill_id::SMITHING],
        xp + 25
    );
}

#[test]
fn death_plateau_legacy_stages_reset_without_changing_other_quests_or_completed_rewards() {
    use rs2009_db::accounts::{IronManMode, Rights};
    let mut save = rs2009_db::saves::PlayerSave::default();
    save.quests = vec![(20, 5), (25, 3)];
    let p = Player::from_save(1, USER, Rights::Player, IronManMode::None, &save, 0);
    assert_eq!(p.stage(20), 0);
    assert_eq!(p.stage(25), 3);
    assert!(p.death_plateau.source_stages);
    save.quests = vec![(20, 100)];
    save.quest_points = 1;
    let p = Player::from_save(1, USER, Rights::Player, IronManMode::None, &save, 0);
    assert_eq!(p.stage(20), 100);
    assert_eq!(p.quest_points, 1);
}

#[test]
fn death_plateau_boot_sale_is_atomic_repeatable_and_survives_relogin() {
    let mut w = world();
    let p = w.players.get_mut(USER).unwrap();
    p.quests.insert(d::ID, STAGE_COMPLETE);
    p.death_plateau.source_stages = true;
    give(&mut w, 995, 11);
    talk(&mut w, 1071, 0);
    assert_eq!(w.players[USER].count_item(995), 11);
    assert_eq!(w.players[USER].count_item(3105), 0);
    give(&mut w, 995, 2);
    while w.players[USER].inventory.len() < 28 {
        give(&mut w, 526, 1);
    }
    let full = w.players[USER].inventory.clone();
    talk(&mut w, 1071, 0);
    assert_eq!(w.players[USER].inventory, full);
    w.players.get_mut(USER).unwrap().inventory.pop();
    talk(&mut w, 1071, 1); // decline
    assert_eq!(w.players[USER].count_item(995), 13);
    talk(&mut w, 1071, 0);
    assert_eq!(w.players[USER].count_item(995), 1);
    assert_eq!(w.players[USER].count_item(3105), 1);
    let bought = w.players[USER].inventory.clone();
    w.dialogue_choice(USER, 0); // stale purchase cannot repeat
    assert_eq!(w.players[USER].inventory, bought);
    reconnect(&mut w);
    assert_eq!(stage(&w), STAGE_COMPLETE);
    assert_eq!(w.players[USER].count_item(3105), 1);
    w.players.get_mut(USER).unwrap().inventory.pop();
    give(&mut w, 995, 11);
    talk(&mut w, 1071, 0);
    assert_eq!(w.players[USER].count_item(995), 0);
    assert_eq!(w.players[USER].count_item(3105), 1);
    assert_eq!(stage(&w), STAGE_COMPLETE);
}

#[test]
fn death_plateau_boot_sale_preserves_pre_errand_progress_and_revalidates_location() {
    let mut w = world();
    give(&mut w, 995, 36);
    for progress in [0, 19] {
        w.players
            .get_mut(USER)
            .unwrap()
            .quests
            .insert(d::ID, progress);
        talk(&mut w, 1071, 0);
        assert_eq!(stage(&w), progress);
    }
    assert_eq!(w.players[USER].count_item(3105), 2);
    talk(&mut w, 1071, 255); // an invalid choice closes the offer
    let (s, plane) = d::ACTORS.iter().find(|(s, _)| s.id == 1071).unwrap();
    let npc = w.npcs.iter().find(|n| n.npc_id == 1071).unwrap().index;
    assert!(w.plateau_talk(USER, 1071, tile_on(s.x, s.y, *plane), npc));
    w.players.get_mut(USER).unwrap().position = tile(3200, 3200);
    w.dialogue_choice(USER, 0);
    assert_eq!(w.players[USER].count_item(995), 12);
    assert_eq!(w.players[USER].count_item(3105), 2);
}

#[test]
fn death_plateau_plate_and_anvil_replace_competing_item_menus() {
    let mut w = world();
    for smithing in [false, true] {
        for menu in 0..3 {
            let p = w.players.get_mut(USER).unwrap();
            p.inventory.clear();
            p.death_plateau.balls = [0; 6];
            p.quests
                .insert(d::ID, if smithing { STAGE_COMPLETE } else { 16 });
            give(&mut w, crate::lamps::GENIE_LAMP, 1);
            give(&mut w, 3109, 1);
            give(&mut w, 2349, 2);
            give(&mut w, 2347, 1);
            w.players.get_mut(USER).unwrap().skills.add_xp(
                packets::skill_id::SMITHING,
                2000.0,
                1.0,
            );
            match menu {
                0 => {
                    assert!(w.item_action(USER, 0, packets::item_action::RUB));
                    w.dialogue_choice(USER, 0); // Combat skill picker
                    assert!(w.players[USER].pending_lamp.is_some());
                }
                1 => w.players.get_mut(USER).unwrap().pending_fletch = Some(1511),
                2 => w.players.get_mut(USER).unwrap().pending_jewellery = Some((0, 0)),
                _ => unreachable!(),
            }
            if smithing {
                object(&mut w, 3227, 3199, 0);
            } else {
                object(&mut w, 2894, 3564, 0);
            }
            let p = &w.players[USER];
            assert!(p.pending_lamp.is_none());
            assert!(p.pending_fletch.is_none());
            assert!(p.pending_jewellery.is_none());
            let attack = p.skills.xp[packets::skill_id::ATTACK];
            let position = p.position;
            w.dialogue_choice(USER, 0);
            let p = &w.players[USER];
            assert_eq!(p.count_item(crate::lamps::GENIE_LAMP), 1);
            assert_eq!(p.skills.xp[packets::skill_id::ATTACK], attack);
            assert_eq!(p.position, position);
            if smithing {
                assert_eq!(p.count_item(3095), 1);
            } else {
                assert_eq!(p.death_plateau.balls[0], 3109);
            }
        }
    }
}
