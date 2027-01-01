use super::*;
use rs2009_db::saves::{ItemStack, PlayerSave};
const U: &str = "tearsquest";
fn world() -> WorldState {
    let mut w = WorldState::new(Default::default(), rs2009_db::Db::open_in_memory().unwrap());
    w.props.xp_rates_enabled = false;
    w.props.default_xp_rate = 1.0;
    w.login_player(U, "pw").unwrap();
    let p = w.players.get_mut(U).unwrap();
    p.inventory.clear();
    p.equipment.clear();
    p.skills = crate::skills::SkillSet::from_xp([14_000_000; 24]);
    p.quest_points = 43;
    p.current_hp = 99;
    w
}
fn give(w: &mut WorldState, id: u16) {
    assert!(w.players.get_mut(U).unwrap().add_item(id, 1));
}
fn object(w: &mut WorldState, id: u16) {
    let (s, z) = q::OBJECTS.iter().find(|(s, _)| s.id == id).unwrap();
    w.players.get_mut(U).unwrap().position = Position {
        x: s.x - 1,
        y: s.y,
        plane: *z,
    };
    assert!(w.object_action(U, s.x, s.y), "object {id}");
}
fn recipe(w: &mut WorldState, a: u16, b: u16) {
    let p = &w.players[U];
    let i = p.inventory.iter().position(|s| s.id == a).unwrap();
    let j = p.inventory.iter().position(|s| s.id == b).unwrap();
    assert!(w.use_item_on_item(U, i as u8, j as u8));
}
fn creature(w: &mut WorldState, south: bool) {
    let n = w
        .npcs
        .iter()
        .find(|n| {
            n.npc_id == 2021
                && (n.spawn.y < 9516) == south
                && sites(false).any(|site| site == (2021, n.spawn))
        })
        .unwrap();
    let (i, pos) = (n.index, n.position);
    w.players.get_mut(U).unwrap().position = Position {
        x: pos.x - 1,
        ..pos
    };
    assert!(w.talk_to(U, i));
}
fn tick(w: &mut WorldState) {
    w.tick_count += 1;
    w.tears_tick();
}
fn relog(w: &mut WorldState) {
    w.logout_player(U).unwrap();
    w.login_player(U, "pw").unwrap();
}
#[test]
fn tears_public_route_recipes_planes_recovery_and_single_reward() {
    let mut w = world();
    give(&mut w, 954);
    object(&mut w, 5947);
    assert_eq!(w.players[U].position.plane, 0);
    assert!(w.players[U].tears_of_guthix.rope_attached);
    object(&mut w, 32944);
    assert_eq!(w.players[U].position.plane, 2);
    object(&mut w, 31302);
    w.dialogue_choice(U, 1);
    assert_eq!(w.players[U].stage(31), 0);
    object(&mut w, 31302);
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].stage(31), 1);
    relog(&mut w);
    assert_eq!(w.players[U].stage(31), 1);
    creature(&mut w, false);
    assert!(w.players[U].position.y > 9516);
    for id in [1623, 1755, 4544, 1939, 590, 1265] {
        give(&mut w, id);
    }
    recipe(&mut w, 1755, 1623);
    recipe(&mut w, 1607, 4544);
    assert_eq!(pack(&w.players[U], 4700), 1);
    object(&mut w, 5909);
    assert!(w.players[U].tears_of_guthix.oil_ready);
    relog(&mut w);
    assert!(w.players[U].tears_of_guthix.oil_ready);
    object(&mut w, 5909);
    assert_eq!(pack(&w.players[U], 4701), 1);
    assert!(!w.players[U].tears_of_guthix.oil_ready);
    recipe(&mut w, 590, 4701);
    creature(&mut w, false);
    assert_eq!(
        w.players[U].position,
        Position {
            x: 3229,
            y: 9504,
            plane: 2
        }
    );
    object(&mut w, 6669);
    assert_eq!(pack(&w.players[U], 4703), 1);
    object(&mut w, 6669);
    assert_eq!(pack(&w.players[U], 4703), 1);
    recipe(&mut w, 1755, 4703);
    assert_eq!(pack(&w.players[U], 4704), 1);
    creature(&mut w, true);
    assert_eq!(
        w.players[U].position,
        Position {
            x: 3228,
            y: 9527,
            plane: 2
        }
    );
    let xp = w.players[U].skills.xp[packets::skill_id::CRAFTING];
    object(&mut w, 31302);
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].stage(31), 100);
    assert_eq!(w.players[U].quest_points, 44);
    assert_eq!(
        w.players[U].skills.xp[packets::skill_id::CRAFTING],
        xp + 1000
    );
    assert_eq!(pack(&w.players[U], 4704), 0);
    w.tears_reply(U, u16::MAX, 1, 0);
    assert_eq!(w.players[U].quest_points, 44);
    relog(&mut w);
    assert_eq!(w.players[U].stage(31), 100);
    object(&mut w, 31302);
    w.dialogue_choice(U, 0);
    assert_eq!(w.tears_view(U).unwrap().0, 59);
    assert!(w.tears_locked(U));
    let before = total_xp(&w.players[U]);
    relog(&mut w);
    assert!(w.players[U].tears_session.is_none());
    assert_eq!(w.players[U].position, outside());
    assert_eq!(total_xp(&w.players[U]), before);
    assert!(w.players[U].tears_of_guthix.last_played.is_none());
}
#[test]
fn tears_requirements_stale_dialogue_missing_tool_and_atomic_full_pack() {
    let mut w = world();
    w.players.get_mut(U).unwrap().quest_points = 42;
    object(&mut w, 31302);
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].stage(31), 0);
    w.players.get_mut(U).unwrap().quest_points = 43;
    object(&mut w, 31302);
    w.players.get_mut(U).unwrap().position.plane = 0;
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].stage(31), 0);
    object(&mut w, 6669);
    assert_eq!(pack(&w.players[U], 4703), 0);
    give(&mut w, 1275);
    w.players.get_mut(U).unwrap().skills.xp[packets::skill_id::MINING] =
        crate::skills::xp_for_level(20);
    w.players.get_mut(U).unwrap().skills = crate::skills::SkillSet::from_xp(w.players[U].skills.xp);
    object(&mut w, 6669);
    assert_eq!(pack(&w.players[U], 4703), 0);
    give(&mut w, 1265);
    object(&mut w, 6669);
    assert_eq!(pack(&w.players[U], 4703), 1);
    give(&mut w, 1607);
    give(&mut w, 4548);
    while w.players[U].inventory.len() < 28 {
        give(&mut w, 1965);
    }
    recipe(&mut w, 1607, 4548);
    assert_eq!(pack(&w.players[U], 4701), 1);
    assert_eq!(pack(&w.players[U], 4542), 1);
    let before = w.players[U].inventory.clone();
    assert!(!w.tears_exchange(U, &[], &[(4704, 1)]));
    assert_eq!(w.players[U].inventory, before);
}
#[test]
fn tears_timed_stream_scoring_movement_drinking_snapshot_and_no_replay() {
    let mut w = world();
    w.players.get_mut(U).unwrap().quests.insert(31, 100);
    object(&mut w, 31302);
    w.dialogue_choice(U, 0);
    for _ in 0..15 {
        tick(&mut w);
    }
    assert!(!w.tears_locked(U));
    assert_eq!(w.tears_view(U).unwrap().0, 43);
    // Public object action selects a blue stream. Hold the global tick inside
    // its current period so the +1/-1 assertions isolate source scoring.
    w.tick_count = 24;
    let states = walls(24);
    let blue = states.iter().position(|&s| s == 1).unwrap();
    let (x, y) = q::WALLS[blue];
    w.players.get_mut(U).unwrap().position = Position {
        x: x - 1,
        y,
        plane: 2,
    };
    let id = wall_id(blue, 1);
    assert!(w.tears_object(U, id, Position { x, y, plane: 2 }));
    tick(&mut w);
    assert_eq!(w.tears_view(U).unwrap().1, 1);
    w.tears_moved(U);
    tick(&mut w);
    assert_eq!(w.tears_view(U).unwrap().1, 1);
    let green = states.iter().position(|&s| s == 2).unwrap();
    let (x, y) = q::WALLS[green];
    w.players.get_mut(U).unwrap().position = Position {
        x: x - 1,
        y,
        plane: 2,
    };
    assert!(w.tears_object(U, wall_id(green, 2), Position { x, y, plane: 2 }));
    tick(&mut w);
    tick(&mut w);
    assert_eq!(w.tears_view(U).unwrap().1, 0);
    {
        let p = w.players.get_mut(U).unwrap();
        let s = p.tears_session.as_mut().unwrap();
        s.tears = 10;
        s.ticks_remaining = 0;
    }
    tick(&mut w);
    assert_eq!(w.players[U].position, outside());
    assert!(w.tears_locked(U));
    let before = w.players[U].skills.xp[packets::skill_id::COOKING];
    for _ in 0..22 {
        tick(&mut w);
    }
    assert!(w.players[U].tears_session.is_none());
    assert_eq!(
        w.players[U].skills.xp[packets::skill_id::COOKING],
        before + 600
    );
    assert_eq!(
        w.players[U].tears_of_guthix.previous_xp,
        total_xp(&w.players[U])
    );
    let now = w.players[U].tears_of_guthix.last_played.unwrap();
    let total = total_xp(&w.players[U]);
    w.tears_reward(U, now + 1);
    assert_eq!(total_xp(&w.players[U]), total);
    w.tears_start(U, now + 6 * 86400);
    assert!(w.players[U].tears_session.is_none());
    w.players.get_mut(U).unwrap().quest_points += 1;
    w.tears_start(U, now + 6 * 86400 - 1);
    assert!(w.players[U].tears_session.is_none());
    w.tears_start(U, now + 6 * 86400);
    assert!(w.players[U].tears_session.is_some());
}
#[test]
fn tears_handsfree_and_original_reward_exclusions() {
    let mut w = world();
    let p = w.players.get_mut(U).unwrap();
    p.quests.insert(31, 100);
    p.equipment.push(ItemStack {
        id: 1277,
        amount: 1,
    });
    w.tears_start(U, 1);
    assert!(w.players[U].tears_session.is_none());
    let p = w.players.get_mut(U).unwrap();
    p.equipment.clear();
    p.skills = crate::skills::SkillSet::from_xp([100; 24]);
    for s in [
        packets::skill_id::HERBLORE,
        packets::skill_id::RUNECRAFTING,
        packets::skill_id::CONSTRUCTION,
        packets::skill_id::SUMMONING,
    ] {
        p.skills.xp[s] = 0;
    }
    w.tears_start(U, 1);
    let p = w.players.get_mut(U).unwrap();
    p.position = outside();
    let s = p.tears_session.as_mut().unwrap();
    s.phase = Phase::Drinking;
    s.tears = 2;
    w.tears_reward(U, 100);
    assert!(w.players[U].skills.xp[packets::skill_id::COOKING] > 100);
    for s in [
        packets::skill_id::HERBLORE,
        packets::skill_id::RUNECRAFTING,
        packets::skill_id::CONSTRUCTION,
        packets::skill_id::SUMMONING,
    ] {
        assert_eq!(w.players[U].skills.xp[s], 0);
    }
}
#[test]
fn tears_save_migration_once_and_persistent_supply_state() {
    for stage in [0, 1, 2, 5, 100] {
        let mut save = PlayerSave::default();
        save.quests.push((31, stage));
        let p = Player::from_save(
            1,
            "oldtears",
            rs2009_db::accounts::Rights::Player,
            rs2009_db::accounts::IronManMode::None,
            &save,
            1,
        );
        assert_eq!(p.stage(31), if stage == 100 { 100 } else { 0 });
        assert!(p.tears_of_guthix.source_stages);
    }
    let mut w = world();
    let p = w.players.get_mut(U).unwrap();
    p.quests.insert(31, 1);
    p.tears_of_guthix.source_stages = true;
    p.tears_of_guthix.oil_ready = true;
    p.tears_of_guthix.rope_attached = true;
    p.tears_of_guthix.last_played = Some(100);
    p.tears_of_guthix.previous_xp = 456;
    p.tears_of_guthix.previous_qp = 43;
    relog(&mut w);
    assert_eq!(w.players[U].stage(31), 1);
    let d = &w.players[U].tears_of_guthix;
    assert!(d.oil_ready && d.rope_attached);
    assert_eq!(d.last_played, Some(100));
    assert_eq!(d.previous_xp, 456);
    assert_eq!(d.previous_qp, 43);
}

#[test]
fn tears_ordinary_frame_tools_full_pack_and_tar_respawn_boundary() {
    let mut w = world();
    give(&mut w, 2353);
    assert!(w.tears_smith(U));
    assert_eq!(pack(&w.players[U], 4544), 0);
    give(&mut w, 2347);
    w.players.get_mut(U).unwrap().skills.xp[packets::skill_id::SMITHING] =
        crate::skills::xp_for_level(48);
    w.players.get_mut(U).unwrap().skills = crate::skills::SkillSet::from_xp(w.players[U].skills.xp);
    assert!(w.tears_smith(U));
    assert_eq!(pack(&w.players[U], 4544), 0);
    w.players.get_mut(U).unwrap().skills.xp[packets::skill_id::SMITHING] =
        crate::skills::xp_for_level(49);
    w.players.get_mut(U).unwrap().skills = crate::skills::SkillSet::from_xp(w.players[U].skills.xp);
    while w.players[U].inventory.len() < 28 {
        give(&mut w, 1965);
    }
    assert!(w.tears_smith(U));
    assert_eq!(pack(&w.players[U], 4544), 1);
    assert_eq!(pack(&w.players[U], 2353), 0);
    let (x, y) = q::TAR[0];
    let pos = Position { x, y, plane: 0 };
    w.ground_items
        .retain(|g| g.item_id != 1939 || g.position != pos);
    w.tick_count = 100;
    w.tears_tar_tick();
    w.tick_count = 249;
    w.tears_tar_tick();
    assert!(!w
        .ground_items
        .iter()
        .any(|g| g.item_id == 1939 && g.position == pos));
    w.tick_count = 250;
    w.tears_tar_tick();
    assert_eq!(
        w.ground_items
            .iter()
            .filter(|g| g.item_id == 1939 && g.position == pos)
            .count(),
        1
    );
    w.tears_tar_tick();
    assert_eq!(
        w.ground_items
            .iter()
            .filter(|g| g.item_id == 1939 && g.position == pos)
            .count(),
        1
    );
}
#[test]
fn tears_native_boundaries_require_creature_and_story_entry() {
    let mut w = world();
    let p = w.players.get_mut(U).unwrap();
    p.position = Position {
        x: 3228,
        y: 9517,
        plane: 2,
    };
    assert!(!step_allowed(
        p,
        Position {
            x: 3228,
            y: 9516,
            plane: 2
        }
    ));
    p.position = Position {
        x: 3228,
        y: 9516,
        plane: 2,
    };
    assert!(!step_allowed(
        p,
        Position {
            x: 3228,
            y: 9517,
            plane: 2
        }
    ));
    p.position = outside();
    assert!(!step_allowed(
        p,
        Position {
            x: 3253,
            y: 9516,
            plane: 2
        }
    ));
    assert!(step_allowed(
        p,
        Position {
            x: 3250,
            y: 9516,
            plane: 2
        }
    ));
}

#[test]
fn tears_active_session_rejects_inventory_bank_combat_and_teleport_packets() {
    let mut w = world();
    give(&mut w, 1277);
    w.players.get_mut(U).unwrap().quests.insert(31, 100);
    object(&mut w, 31302);
    w.dialogue_choice(U, 0);
    assert!(w.players[U].tears_session.is_some());
    let before = w.players[U].inventory.clone();
    let pos = w.players[U].position;
    assert!(!w.item_action(U, 0, 0));
    assert!(!w.use_item_on_item(U, 0, 1));
    assert!(!w.bank_action(U, 0, 0));
    assert!(!w.attack_npc(U, 0));
    assert!(!w.trade_action(U, 0, 0, 1));
    assert!(!w.set_walk_target(U, 3258, 9517, false));
    w.teleport_player_plane(U, 3222, 3218, 0, "teleport");
    assert_eq!(w.players[U].position, pos);
    assert_eq!(w.players[U].inventory, before);
    w.kill_player(U);
    assert!(w.players[U].tears_session.is_none());
    assert!(w.players[U].tears_of_guthix.last_played.is_none());
}
