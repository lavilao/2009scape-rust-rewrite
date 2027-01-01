use super::*;
use rs2009_db::saves::{ItemStack, PlayerSave};
const U: &str = "junglequest";
fn world() -> WorldState {
    let mut w = WorldState::new(Default::default(), rs2009_db::Db::open_in_memory().unwrap());
    w.props.xp_rates_enabled = false;
    w.props.default_xp_rate = 1.0;
    w.login_player(U, "pw").unwrap();
    let p = w.players.get_mut(U).unwrap();
    p.inventory.clear();
    p.equipment.clear();
    p.bank.clear();
    p.skills = crate::skills::SkillSet::from_xp([14_000_000; 24]);
    p.current_hp = 99;
    p.quests.insert(19, STAGE_COMPLETE);
    w
}
fn actor(w: &WorldState) -> (u16, Position) {
    let n = w
        .npcs
        .iter()
        .find(|n| n.npc_id == 740 && n.alive())
        .unwrap();
    (n.index, n.position)
}
fn talk(w: &mut WorldState, choice: u8) {
    let (index, pos) = actor(w);
    w.players.get_mut(U).unwrap().position = Position {
        x: pos.x - 1,
        ..pos
    };
    assert!(w.talk_to(U, index));
    w.dialogue_choice(U, choice);
}
fn object(w: &mut WorldState, id: u16) {
    let (s, z) = q::OBJECTS.iter().find(|(s, _)| s.id == id).unwrap();
    w.players.get_mut(U).unwrap().position = Position {
        x: s.x - 1,
        y: s.y,
        plane: *z,
    };
    assert!(w.object_action(U, s.x, s.y));
}
fn search(w: &mut WorldState, herb: usize, success: bool) {
    object(w, q::HERBS[herb].object.id);
    if q::HERBS[herb].chance {
        assert!(w.players[U].jungle_search.is_some());
        w.tick_count += q::SEARCH_TICKS;
        w.jungle_tick_with(|| success);
    }
}
fn give(w: &mut WorldState, id: u16) {
    assert!(w.players.get_mut(U).unwrap().add_item(id, 1));
}
fn relog(w: &mut WorldState) {
    w.logout_player(U).unwrap();
    w.login_player(U, "pw").unwrap();
}
fn clean(w: &mut WorldState, id: u16) {
    let slot = w.players[U]
        .inventory
        .iter()
        .position(|i| i.id == id)
        .unwrap() as u8;
    assert!(w.item_action(U, slot, packets::item_action::CLEAN));
}
#[test]
fn jungle_potion_original_route_public_actions_relog_and_exactly_once_rewards() {
    let mut w = world();
    let qp = w.players[U].quest_points;
    let start_xp = w.players[U].skills.xp[packets::skill_id::HERBLORE];
    talk(&mut w, 1);
    assert_eq!(w.players[U].stage(38), 0);
    talk(&mut w, 0);
    assert_eq!(w.players[U].stage(38), 1);
    for (i, h) in q::HERBS.iter().enumerate() {
        if i == 4 {
            object(&mut w, 2584);
            w.dialogue_choice(U, 1);
            assert_eq!(w.players[U].position.y, 3120);
            object(&mut w, 2584);
            w.dialogue_choice(U, 0);
            assert_eq!(w.players[U].position, tile(2830, 9523));
        }
        search(&mut w, i, true);
        assert_eq!(w.players[U].stage(38), h.requested + 1);
        assert_eq!(pack(&w.players[U], h.grimy), 1);
        talk(&mut w, 0);
        assert_eq!(w.players[U].stage(38), h.requested + 1); // grimy rejected
        clean(&mut w, h.grimy);
        assert_eq!(pack(&w.players[U], h.clean), 1);
        if i == 4 {
            object(&mut w, 2585);
            assert_eq!(w.players[U].position, tile(2823, 3120));
        }
        talk(&mut w, 0);
        assert_eq!(w.players[U].stage(38), h.requested + 2);
        assert_eq!(pack(&w.players[U], h.clean), 0);
        relog(&mut w);
        assert_eq!(w.players[U].stage(38), h.requested + 2);
    }
    assert_eq!(w.players[U].quest_points, qp);
    let before = w.players[U].skills.xp[packets::skill_id::HERBLORE];
    // Native integer XP rounds each source 2.5 cleaning award to 3.
    assert_eq!(before - start_xp, 15);
    talk(&mut w, 0);
    assert_eq!(w.players[U].stage(38), STAGE_COMPLETE);
    assert_eq!(w.players[U].quest_points, qp + 1);
    assert_eq!(
        w.players[U].skills.xp[packets::skill_id::HERBLORE] - before,
        775
    );
    w.dialogue_choice(U, 0);
    talk(&mut w, 0);
    relog(&mut w);
    talk(&mut w, 0);
    assert_eq!(w.players[U].quest_points, qp + 1);
    assert_eq!(
        w.players[U].skills.xp[packets::skill_id::HERBLORE] - before,
        775
    );
    assert!(w.players[U].inventory.is_empty());
}
#[test]
fn jungle_potion_personal_picking_order_backpack_inputs_and_recovery() {
    let mut w = world();
    talk(&mut w, 0);
    // Supplying a clean herb does not certify having personally gathered it.
    give(&mut w, 1526);
    talk(&mut w, 0);
    assert_eq!(pack(&w.players[U], 1526), 1);
    assert_eq!(w.players[U].stage(38), 1);
    for h in &q::HERBS[1..] {
        object(&mut w, h.object.id);
        assert_eq!(pack(&w.players[U], h.grimy), 0);
    }
    search(&mut w, 0, true);
    w.players.get_mut(U).unwrap().inventory.clear();
    w.players.get_mut(U).unwrap().bank.push(ItemStack {
        id: 1526,
        amount: 1,
    });
    w.players.get_mut(U).unwrap().equipment.push(ItemStack {
        id: 1526,
        amount: 1,
    });
    talk(&mut w, 0);
    assert_eq!(w.players[U].stage(38), 2);
    let at = w
        .objects
        .iter()
        .find(|o| o.restore_id == Some(2575))
        .unwrap()
        .respawn_at
        .unwrap();
    w.tick_count = at;
    w.tick_objects();
    search(&mut w, 0, true);
    clean(&mut w, 1525);
    talk(&mut w, 0);
    assert_eq!(w.players[U].stage(38), 3);
    assert_eq!(w.players[U].bank[0].id, 1526);
    assert_eq!(w.players[U].equipment[0].id, 1526);
    // Previously supplied plants remain available after advancing.
    w.tick_count += 80;
    w.tick_objects();
    search(&mut w, 0, true);
    assert_eq!(w.players[U].stage(38), 3);
    clean(&mut w, 1525);
    talk(&mut w, 3);
    assert_eq!(pack(&w.players[U], 1526), 0);
    assert!((1..=4).contains(&pack(&w.players[U], 995)));
    assert_eq!(w.players[U].stage(38), 3);
}
#[test]
fn jungle_potion_search_is_delayed_single_roll_and_global_eighty_tick_regrowth() {
    let mut w = world();
    talk(&mut w, 0);
    object(&mut w, 2575);
    w.jungle_tick_with(|| panic!("roll before due tick"));
    assert_eq!(pack(&w.players[U], 1525), 0);
    w.tick_count += 1;
    let mut rolls = 0;
    w.jungle_tick_with(|| {
        rolls += 1;
        false
    });
    assert_eq!(rolls, 1);
    assert_eq!(w.players[U].stage(38), 1);
    assert_eq!(pack(&w.players[U], 1525), 0);
    w.jungle_tick_with(|| panic!("automatic retry"));
    search(&mut w, 0, true);
    let harvested = w.tick_count;
    let plant = w
        .objects
        .iter()
        .find(|o| o.restore_id == Some(2575))
        .unwrap();
    assert_eq!(plant.obj_id, 2576);
    assert_eq!(plant.respawn_at, Some(harvested + 80));
    object(&mut w, 2575);
    assert!(w.players[U].jungle_search.is_none());
    assert_eq!(pack(&w.players[U], 1525), 1);
    relog(&mut w);
    object(&mut w, 2575);
    assert!(w.players[U].jungle_search.is_none());
    w.tick_count = harvested + 79;
    w.tick_objects();
    assert!(!w
        .objects
        .iter()
        .find(|o| o.position == tile(2762, 3074))
        .unwrap()
        .ready());
    w.tick_count += 1;
    w.tick_objects();
    assert!(w.objects.iter().any(|o| o.obj_id == 2575 && o.ready()));
    search(&mut w, 0, true);
    assert_eq!(pack(&w.players[U], 1525), 2);
}
#[test]
fn jungle_potion_stale_searches_cannot_pay_after_walk_plane_death_stage_replacement_or_relog() {
    let mut w = world();
    talk(&mut w, 0);
    for case in 0..7 {
        let p = w.players.get_mut(U).unwrap();
        p.current_hp = 99;
        p.tutorial_step = None;
        p.quests.insert(38, 1);
        object(&mut w, 2575);
        match case {
            0 => {
                assert!(w.set_walk_target(U, 2762, 3073, false));
            }
            1 => w.players.get_mut(U).unwrap().position.plane = 1,
            2 => w.players.get_mut(U).unwrap().current_hp = 0,
            3 => {
                w.players.get_mut(U).unwrap().quests.insert(38, 3);
            }
            4 => {
                let o = w.objects.iter_mut().find(|o| o.obj_id == 2575).unwrap();
                o.obj_id = 2576;
            }
            5 => relog(&mut w),
            6 => w.players.get_mut(U).unwrap().tutorial_step = Some(1),
            _ => unreachable!(),
        }
        w.tick_count += 1;
        w.jungle_tick_with(|| true);
        assert_eq!(pack(&w.players[U], 1525), 0, "case {case}");
        if case == 4 {
            w.objects
                .iter_mut()
                .find(|o| o.position == tile(2762, 3074))
                .unwrap()
                .obj_id = 2575;
        }
    }
}
#[test]
fn jungle_potion_dialogues_validate_stage_npc_generation_liveness_plane_and_range() {
    let mut w = world();
    for case in 0..7 {
        let (index, pos) = actor(&w);
        let p = w.players.get_mut(U).unwrap();
        p.current_hp = 99;
        p.tutorial_step = None;
        p.quests.remove(&38);
        p.position = pos;
        assert!(w.talk_to(U, index));
        match case {
            0 => w.players.get_mut(U).unwrap().position.x += 10,
            1 => w.players.get_mut(U).unwrap().position.plane = 1,
            2 => {
                *w.npc_generations.entry(index).or_default() += 1;
            }
            3 => w.players.get_mut(U).unwrap().current_hp = 0,
            4 => w.players.get_mut(U).unwrap().tutorial_step = Some(1),
            5 => {
                w.players.get_mut(U).unwrap().quests.insert(38, 3);
            }
            6 => {
                w.npcs
                    .iter_mut()
                    .find(|n| n.index == index)
                    .unwrap()
                    .respawn_at = Some(w.tick_count + 10);
            }
            _ => unreachable!(),
        }
        w.dialogue_choice(U, 0);
        assert_eq!(
            w.players[U].stage(38),
            if case == 5 { 3 } else { 0 },
            "case {case}"
        );
        if case == 6 {
            w.npcs
                .iter_mut()
                .find(|n| n.index == index)
                .unwrap()
                .respawn_at = None;
        }
    }
}
#[test]
fn jungle_potion_full_pack_does_not_deplete_or_certify_gathering_and_trade_rolls_back() {
    let mut w = world();
    w.players.get_mut(U).unwrap().quests.insert(38, 3);
    for _ in 0..28 {
        give(&mut w, 1965);
    }
    object(&mut w, 2577);
    assert_eq!(w.players[U].stage(38), 3);
    assert!(w.objects.iter().any(|o| o.obj_id == 2577 && o.ready()));
    assert_eq!(w.players[U].inventory.len(), 28);
    // Malformed/oversized old packs must still roll back a failed transaction.
    let p = w.players.get_mut(U).unwrap();
    p.inventory.push(ItemStack {
        id: 1526,
        amount: 1,
    });
    let before = p.inventory.clone();
    talk(&mut w, 3);
    assert_eq!(w.players[U].inventory, before);
    assert_eq!(w.players[U].stage(38), 3);
}
#[test]
fn jungle_potion_cleaning_requires_druidic_ritual_and_dynamic_level_three() {
    let mut w = world();
    give(&mut w, 1525);
    w.players.get_mut(U).unwrap().quests.remove(&19);
    clean(&mut w, 1525);
    assert_eq!(pack(&w.players[U], 1525), 1);
    let p = w.players.get_mut(U).unwrap();
    p.quests.insert(19, 100);
    p.skills = crate::skills::SkillSet::from_xp([0; 24]);
    clean(&mut w, 1525);
    assert_eq!(pack(&w.players[U], 1525), 1);
    w.players.get_mut(U).unwrap().skills = crate::skills::SkillSet::from_xp([250; 24]);
    clean(&mut w, 1525);
    assert_eq!(pack(&w.players[U], 1526), 1);
}
#[test]
fn jungle_potion_one_time_legacy_migration_preserves_completion_and_source_progress() {
    use rs2009_db::accounts::{IronManMode, Rights};
    for stage in [0, 1, 2, 5, 10, 11, 100] {
        let mut s = PlayerSave::default();
        s.quests = vec![(38, stage), (40, 100)];
        s.quest_points = 27;
        let p = Player::from_save(1, U, Rights::Player, IronManMode::None, &s, 0);
        assert_eq!(p.stage(38), if stage == 100 { 100 } else { 0 });
        assert_eq!(p.quest_points, 27);
        assert_eq!(p.stage(40), 100);
        assert!(p.jungle_potion.source_stages);
        let mut saved = p.to_save();
        saved.quests.retain(|(id, _)| *id != 38);
        saved.quests.push((38, 8));
        let loaded = Player::from_save(1, U, Rights::Player, IronManMode::None, &saved, 10);
        assert_eq!(loaded.stage(38), 8);
        assert!(loaded.jungle_search.is_none());
    }
}
#[test]
fn jungle_potion_cave_confirmation_rejects_remote_plane_and_changed_objects() {
    let mut w = world();
    for case in 0..3 {
        object(&mut w, 2584);
        match case {
            0 => w.players.get_mut(U).unwrap().position.x += 3,
            1 => w.players.get_mut(U).unwrap().position.plane = 1,
            _ => {
                w.objects
                    .iter_mut()
                    .find(|o| o.obj_id == 2584)
                    .unwrap()
                    .obj_id = 2583
            }
        }
        w.dialogue_choice(U, 0);
        assert_ne!(w.players[U].position, tile(2830, 9523));
    }
}

#[test]
fn jungle_potion_item_interactions_cancel_search_before_quest_dispatch() {
    let mut w = world();
    for interaction in 0..3 {
        let p = w.players.get_mut(U).unwrap();
        p.inventory.clear();
        p.quests.insert(38, 1);
        object(&mut w, 2575);
        assert!(w.players[U].jungle_search.is_some());
        match interaction {
            0 => {
                give(&mut w, 4616);
                assert!(w.item_action(U, 0, packets::item_action::READ));
                assert_eq!(w.players[U].dialogue, Some((u16::MAX, 207, 200)));
            }
            1 => {
                give(&mut w, 2967);
                assert!(w.item_action(U, 0, packets::item_action::CHECK));
            }
            2 => {
                give(&mut w, 227);
                give(&mut w, 249);
                assert!(w.use_item_on_item(U, 0, 1));
                assert_eq!(pack(&w.players[U], 91), 1);
            }
            _ => unreachable!(),
        }
        assert!(w.players[U].jungle_search.is_none());
        w.tick_count += q::SEARCH_TICKS;
        w.jungle_tick_with(|| true);
        assert_eq!(pack(&w.players[U], 1525), 0, "interaction {interaction}");
        assert_eq!(w.players[U].stage(38), 1);
        assert!(w.objects.iter().any(|o| o.obj_id == 2575 && o.ready()));
    }
}
#[test]
fn jungle_potion_accepted_trade_cancels_search_for_both_participants() {
    let mut w = world();
    const OTHER: &str = "jungletrader";
    w.login_player(OTHER, "pw").unwrap();
    w.players.get_mut(U).unwrap().quests.insert(38, 1);
    object(&mut w, 2575);
    let position = w.players[U].position;
    let p = w.players.get_mut(OTHER).unwrap();
    p.tutorial_step = None;
    p.quests.insert(38, 1);
    p.position = position;
    p.inventory.clear();
    assert!(w.object_action(OTHER, 2762, 3074));
    assert!(w.players[U].jungle_search.is_some());
    assert!(w.players[OTHER].jungle_search.is_some());
    assert!(w.request_trade(U, OTHER));
    assert!(w.accept_trade_request(OTHER));
    assert!(w.trade_index(U).is_some());
    for user in [U, OTHER] {
        assert!(w.players[user].jungle_search.is_none());
    }
    w.tick_count += q::SEARCH_TICKS;
    w.jungle_tick_with(|| true);
    for user in [U, OTHER] {
        assert_eq!(pack(&w.players[user], 1525), 0);
        assert_eq!(w.players[user].stage(38), 1);
    }
    assert!(w.objects.iter().any(|o| o.obj_id == 2575 && o.ready()));
}
