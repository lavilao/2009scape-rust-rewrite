use super::*;
use rs2009_db::saves::{ItemStack, PlayerSave};
const U: &str = "tribaltotem";
fn world() -> WorldState {
    let mut w = WorldState::new(Default::default(), rs2009_db::Db::open_in_memory().unwrap());
    w.props.xp_rates_enabled = false;
    w.props.default_xp_rate = 1.0;
    w.login_player(U, "pw").unwrap();
    let p = w.players.get_mut(U).unwrap();
    p.inventory.clear();
    p.equipment.clear();
    p.skills = crate::skills::SkillSet::from_xp([500_000; 24]);
    p.current_hp = 99;
    w
}
fn actor(w: &mut WorldState, id: u16) -> u16 {
    let n = w
        .npcs
        .iter()
        .find(|n| n.npc_id == id && sites(false).any(|s| s == (id, n.spawn)))
        .unwrap();
    let (index, pos) = (n.index, n.position);
    w.players.get_mut(U).unwrap().position = Position {
        x: pos.x - 1,
        ..pos
    };
    assert!(w.talk_to(U, index));
    index
}
fn talk(w: &mut WorldState, id: u16) {
    actor(w, id);
    w.dialogue_choice(U, 0);
}
fn object(w: &mut WorldState, id: u16) {
    let (_, pos) = sites(true)
        .find(|(i, _)| *i == if id == 2710 { 2709 } else { id })
        .unwrap();
    w.players.get_mut(U).unwrap().position = Position {
        x: pos.x - 1,
        ..pos
    };
    assert!(w.object_action(U, pos.x, pos.y), "object {id}");
}
fn ticks(w: &mut WorldState, n: usize) {
    for _ in 0..n {
        w.step_tick();
    }
}
fn relog(w: &mut WorldState) {
    w.logout_player(U).unwrap();
    w.login_player(U, "pw").unwrap();
}
fn fill(w: &mut WorldState) {
    while w.players[U].inventory.len() < 28 {
        assert!(w.players.get_mut(U).unwrap().add_item(1965, 1));
    }
}
fn read(w: &mut WorldState) {
    let slot = w.players[U]
        .inventory
        .iter()
        .position(|s| s.id == 1856)
        .unwrap();
    assert!(w.item_action(U, slot as u8, packets::item_action::READ));
}
fn delivered(w: &mut WorldState) {
    talk(w, 846);
    assert_eq!(w.players[U].stage(q::ID), 10);
    object(w, 2708);
    assert_eq!(w.players[U].inventory_count(1858), 1);
    object(w, 2707);
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].stage(q::ID), 20);
    assert_eq!(w.players[U].inventory_count(1858), 0);
    talk(w, 843);
    assert_eq!(w.players[U].stage(q::ID), 25);
}
fn enter(w: &mut WorldState) {
    delivered(w);
    talk(w, 844);
    let pos = w.players[U].position;
    ticks(w, 2);
    assert_eq!(w.players[U].position, pos);
    ticks(w, 1);
    assert_eq!(w.players[U].position, tile(2642, 3321));
    assert_eq!(w.players[U].stage(q::ID), 30);
}
fn code(w: &mut WorldState, letters: [u8; 4]) {
    object(w, 2705);
    for (i, n) in letters.into_iter().enumerate() {
        w.dialogue_choice(U, i as u8);
        // Use reverse wrapping for the shortest sequence; this tests both directions.
        for _ in 0..if n > 13 { 26 - n } else { n } {
            w.dialogue_choice(U, if n > 13 { 0 } else { 1 });
        }
        w.dialogue_choice(U, 2);
    }
    w.dialogue_choice(U, 4);
}
fn recover(w: &mut WorldState) {
    code(w, [10, 20, 17, 19]);
    assert!(w.players[U].tribal_totem.door_unlocked);
    object(w, 2711);
    w.dialogue_choice(U, 0);
    assert!(w.players[U].tribal_totem.stairs_checked);
    object(w, 2711);
    w.dialogue_choice(U, 1);
    assert_eq!(
        w.players[U].position,
        Position {
            x: 2629,
            y: 3324,
            plane: 1
        }
    );
    object(w, 2709);
    assert!(w.objects.iter().any(|o| o.obj_id == 2710));
    object(w, 2710);
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].stage(q::ID), 35);
    assert_eq!(w.players[U].inventory_count(1857), 1);
}
#[test]
fn tribal_totem_public_source_route_relogin_and_once_only_rewards() {
    let mut w = world();
    let xp = w.players[U].skills.xp[packets::skill_id::THIEVING];
    let qp = w.players[U].quest_points;
    w.players.get_mut(U).unwrap().position = tile(2638, 3292);
    assert!(w.pickup_item(U, 2638, 3292, 1856));
    read(&mut w);
    for _ in 0..3 {
        w.dialogue_choice(U, 0);
    }
    assert!(!w.players[U].tribal_totem.book_read);
    w.dialogue_choice(U, 0);
    assert!(w.players[U].tribal_totem.book_read);
    talk(&mut w, 845);
    enter(&mut w);
    relog(&mut w);
    recover(&mut w);
    relog(&mut w);
    let s = &w.players[U].tribal_totem;
    assert!(s.book_read && s.door_unlocked && s.stairs_checked && s.chest_open);
    object(&mut w, 61672);
    assert_eq!(w.players[U].position.plane, 0);
    object(&mut w, 2706);
    assert_eq!(w.players[U].position, tile(2646, 3320));
    talk(&mut w, 846);
    assert_eq!(w.players[U].stage(q::ID), 100);
    assert_eq!(w.players[U].quest_points, qp + 1);
    assert_eq!(
        w.players[U].skills.xp[packets::skill_id::THIEVING],
        xp + 1775
    );
    assert_eq!(w.players[U].inventory_count(373), 5);
    assert_eq!(w.players[U].inventory_count(1857), 0);
    assert!(!w.players[U].tribal_totem.door_unlocked && !w.players[U].tribal_totem.stairs_checked);
    w.dialogue_choice(U, 0);
    talk(&mut w, 846);
    relog(&mut w);
    talk(&mut w, 846);
    object(&mut w, 2708);
    assert_eq!(w.players[U].stage(q::ID), 100);
    assert_eq!(w.players[U].quest_points, qp + 1);
    assert_eq!(w.players[U].inventory_count(373), 5);
    assert_eq!(w.players[U].inventory_count(1858), 0);
}
#[test]
fn tribal_totem_prerequisites_supply_capacity_backpack_and_regression_guards() {
    let mut w = world();
    w.players.get_mut(U).unwrap().skills.xp[packets::skill_id::THIEVING] = 0;
    talk(&mut w, 846);
    assert_eq!(w.players[U].stage(q::ID), 0);
    w.players.get_mut(U).unwrap().skills.xp[packets::skill_id::THIEVING] = 500_000;
    talk(&mut w, 846);
    fill(&mut w);
    object(&mut w, 2708);
    assert_eq!(w.players[U].inventory_count(1858), 0);
    assert_eq!(w.players[U].stage(q::ID), 10);
    w.players.get_mut(U).unwrap().inventory.clear();
    object(&mut w, 2708);
    object(&mut w, 2708);
    assert_eq!(w.players[U].inventory_count(1858), 1);
    let label = w.players.get_mut(U).unwrap().inventory.pop().unwrap();
    w.players.get_mut(U).unwrap().bank.push(label);
    object(&mut w, 2708);
    assert_eq!(w.players[U].inventory_count(1858), 0);
    object(&mut w, 2707);
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].stage(q::ID), 10);
    w.players.get_mut(U).unwrap().bank.clear();
    object(&mut w, 2708);
    object(&mut w, 2707);
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].stage(q::ID), 20);
    w.players.get_mut(U).unwrap().add_item(1858, 1);
    object(&mut w, 2707);
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].stage(q::ID), 20);
    assert_eq!(w.players[U].inventory_count(1858), 1);
}
#[test]
fn tribal_totem_reward_is_atomic_and_requires_carried_totem() {
    let mut w = world();
    enter(&mut w);
    recover(&mut w);
    fill(&mut w);
    let before = w.players[U].inventory.clone();
    let qp = w.players[U].quest_points;
    let xp = w.players[U].skills.xp;
    talk(&mut w, 846);
    assert_eq!(w.players[U].inventory, before);
    assert_eq!(w.players[U].stage(q::ID), 35);
    assert_eq!(w.players[U].quest_points, qp);
    assert_eq!(w.players[U].skills.xp, xp);
    let p = w.players.get_mut(U).unwrap();
    p.inventory.retain(|s| s.id != 1965);
    let totem = p.inventory.pop().unwrap();
    assert_eq!(totem.id, 1857);
    p.bank.push(totem);
    talk(&mut w, 846);
    assert_eq!(w.players[U].stage(q::ID), 35);
    assert_eq!(w.players[U].inventory_count(373), 0);
}
#[test]
fn tribal_totem_wrong_password_and_unchecked_stairs_fall_into_source_sewer() {
    let mut w = world();
    enter(&mut w);
    for letters in [
        [0, 0, 0, 0],
        [11, 20, 17, 19],
        [10, 21, 17, 19],
        [10, 20, 18, 19],
        [10, 20, 17, 20],
    ] {
        code(&mut w, letters);
        assert_eq!(w.players[U].position, tile(2641, 9721));
        assert!(!w.players[U].tribal_totem.door_unlocked);
        object(&mut w, 61673);
        assert_eq!(w.players[U].position, tile(2646, 3320));
        talk(&mut w, 844);
        ticks(&mut w, 3);
    }
    code(&mut w, [10, 20, 17, 19]);
    object(&mut w, 2711);
    w.dialogue_choice(U, 1);
    assert_eq!(w.players[U].position, tile(2641, 9721));
    w.players.get_mut(U).unwrap().skills.xp[packets::skill_id::THIEVING] = 0;
    object(&mut w, 2711);
    w.dialogue_choice(U, 0);
    assert!(!w.players[U].tribal_totem.stairs_checked);
}
#[test]
fn tribal_totem_pre_delivery_teleport_does_not_advance_and_stage35_does_not_regress() {
    let mut w = world();
    talk(&mut w, 846);
    talk(&mut w, 844);
    ticks(&mut w, 3);
    assert_eq!(w.players[U].position, tile(2649, 3272));
    assert_eq!(w.players[U].stage(q::ID), 10);
    object(&mut w, 2708);
    object(&mut w, 2707);
    w.dialogue_choice(U, 0);
    talk(&mut w, 843);
    talk(&mut w, 844);
    ticks(&mut w, 3);
    recover(&mut w);
    talk(&mut w, 844);
    ticks(&mut w, 3);
    assert_eq!(w.players[U].stage(q::ID), 35);
}
#[test]
fn tribal_totem_delayed_teleport_cancels_on_generation_movement_death_menu_and_logout() {
    let mut w = world();
    delivered(&mut w);
    let index = actor(&mut w, 844);
    w.dialogue_choice(U, 0);
    *w.npc_generations.entry(index).or_default() += 1;
    ticks(&mut w, 3);
    assert_eq!(w.players[U].stage(q::ID), 25);
    talk(&mut w, 844);
    let origin = w.players[U].position;
    w.set_walk_target(U, origin.x, origin.y + 1, false);
    ticks(&mut w, 3);
    assert_eq!(w.players[U].stage(q::ID), 25);
    talk(&mut w, 844);
    w.players.get_mut(U).unwrap().current_hp = 0;
    w.tribal_tick();
    assert!(w.players[U].tribal_trial.pending.is_none());
    w.players.get_mut(U).unwrap().current_hp = 99;
    talk(&mut w, 844);
    object(&mut w, 2708);
    ticks(&mut w, 3);
    assert_eq!(w.players[U].stage(q::ID), 25);
    talk(&mut w, 844);
    relog(&mut w);
    assert!(w.players[U].tribal_trial.pending.is_none());
    ticks(&mut w, 3);
    assert_eq!(w.players[U].stage(q::ID), 25);
}
#[test]
fn tribal_totem_stale_replies_reject_replaced_actor_range_plane_stage_and_objects() {
    let mut w = world();
    let index = actor(&mut w, 846);
    *w.npc_generations.entry(index).or_default() += 1;
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].stage(q::ID), 0);
    actor(&mut w, 846);
    w.players.get_mut(U).unwrap().position.plane = 1;
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].stage(q::ID), 0);
    actor(&mut w, 846);
    w.players.get_mut(U).unwrap().position.x -= 10;
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].stage(q::ID), 0);
    talk(&mut w, 846);
    object(&mut w, 2708);
    object(&mut w, 2707);
    w.players.get_mut(U).unwrap().quests.insert(q::ID, 25);
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].inventory_count(1858), 1);
    w.players.get_mut(U).unwrap().quests.insert(q::ID, 10);
    object(&mut w, 2707);
    w.objects.retain(|o| o.obj_id != 2707);
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].stage(q::ID), 10);
    assert_eq!(w.players[U].inventory_count(1858), 1);
    let pos = sites(true).find(|(i, _)| *i == 2708).unwrap().1;
    w.players.get_mut(U).unwrap().position = Position { plane: 1, ..pos };
    assert!(!w.tribal_object(U, 2708, pos) || w.players[U].inventory_count(1858) == 1);
}
#[test]
fn tribal_totem_book_requires_carried_copy_and_completion_and_rejects_stale_replies() {
    let mut w = world();
    w.players.get_mut(U).unwrap().add_item(1856, 1);
    read(&mut w);
    for _ in 0..3 {
        w.dialogue_choice(U, 0);
    }
    w.players.get_mut(U).unwrap().inventory.clear();
    w.dialogue_choice(U, 0);
    assert!(!w.players[U].tribal_totem.book_read);
    w.players.get_mut(U).unwrap().add_item(1856, 1);
    read(&mut w);
    w.dialogue_choice(U, 1);
    w.dialogue_choice(U, 0);
    assert!(!w.players[U].tribal_totem.book_read);
}
#[test]
fn tribal_totem_migration_preserves_completion_resets_partial_and_is_idempotent() {
    for stage in [0, 1, 5, 7, 100] {
        let mut s = PlayerSave::default();
        s.quests = vec![(39, stage), (40, 100), (207, 100)];
        s.quest_points = 12;
        s.position = tile(2642, 3321);
        for p in [&mut s.inventory, &mut s.bank, &mut s.equipment] {
            p.extend([
                ItemStack {
                    id: 1857,
                    amount: 1,
                },
                ItemStack {
                    id: 1858,
                    amount: 1,
                },
            ]);
        }
        Player::migrate_tribal_totem(&mut s);
        assert!(s.tribal_totem.source_stages);
        assert_eq!(s.quest_points, 12);
        assert!(s.quests.contains(&(40, 100)) && s.quests.contains(&(207, 100)));
        if stage == 100 {
            assert!(s.quests.contains(&(39, 100)));
            assert_eq!(s.position, tile(2642, 3321));
        } else {
            assert!(!s.quests.iter().any(|&(q, _)| q == 39));
            assert_eq!(s.position, tile(2646, 3320));
            assert!(!s
                .inventory
                .iter()
                .chain(&s.bank)
                .chain(&s.equipment)
                .any(|i| matches!(i.id, 1857 | 1858)));
        }
        s.tribal_totem.book_read = true;
        Player::migrate_tribal_totem(&mut s);
        assert!(s.tribal_totem.book_read);
    }
}
#[test]
fn tribal_totem_sealed_mansion_and_upstairs_cannot_be_walked_into() {
    let mut w = world();
    let p = w.players.get_mut(U).unwrap();
    p.position = tile(2645, 3321);
    assert!(!step_allowed(p, tile(2644, 3321)));
    p.quests.insert(q::ID, 35);
    assert!(step_allowed(p, tile(2644, 3321)));
    p.position = tile(2631, 3321);
    assert!(!step_allowed(p, tile(2630, 3321)));
    p.tribal_totem.door_unlocked = true;
    assert!(step_allowed(p, tile(2630, 3321)));
    assert!(!step_allowed(
        p,
        Position {
            x: 2629,
            y: 3324,
            plane: 1
        }
    ));
}

#[test]
fn tribal_totem_chest_capacity_and_banked_totem_do_not_advance_or_duplicate() {
    let mut w = world();
    enter(&mut w);
    code(&mut w, [10, 20, 17, 19]);
    object(&mut w, 2709);
    fill(&mut w);
    object(&mut w, 2710);
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].stage(q::ID), 30);
    assert_eq!(w.players[U].inventory_count(1857), 0);
    w.players.get_mut(U).unwrap().inventory.clear();
    object(&mut w, 2710);
    w.dialogue_choice(U, 0);
    let totem = w.players.get_mut(U).unwrap().inventory.pop().unwrap();
    w.players.get_mut(U).unwrap().bank.push(totem);
    object(&mut w, 2710);
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].inventory_count(1857), 0);
    assert_eq!(w.players[U].stage(q::ID), 35);
}

#[test]
fn tribal_totem_guide_respawns_on_connected_clients_without_expiring() {
    let mut w = world();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    assert!(w.attach_session(U, tx));
    w.players.get_mut(U).unwrap().position = tile(2638, 3292);
    assert!(w.pickup_item(U, 2638, 3292, 1856));
    while rx.try_recv().is_ok() {}
    w.tick_count = 149;
    w.step_tick();
    let expected = packets::encode_ground_item_spawn(&packets::GroundItemView {
        x: 2638,
        y: 3292,
        plane: 0,
        item_id: 1856,
        amount: 1,
    });
    let frames: Vec<_> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
    assert_eq!(frames.iter().filter(|f| **f == expected).count(), 1);
    let book = w.ground_items.iter().find(|g| g.item_id == 1856).unwrap();
    assert_eq!(book.despawn_at, u64::MAX);
    w.tick_count = 299;
    w.step_tick();
    assert!(!std::iter::from_fn(|| rx.try_recv().ok()).any(|f| f == expected));
    assert_eq!(
        w.ground_items.iter().filter(|g| g.item_id == 1856).count(),
        1
    );
}
