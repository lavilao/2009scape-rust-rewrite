use super::*;
const U: &str = "witchquest";
fn world() -> WorldState {
    let mut w = WorldState::new(Default::default(), rs2009_db::Db::open_in_memory().unwrap());
    w.props.xp_rates_enabled = false;
    w.props.default_xp_rate = 1.0;
    w.login_player(U, "pw").unwrap();
    w.players.get_mut(U).unwrap().inventory.clear();
    w
}
fn give(w: &mut WorldState, id: u16) {
    assert!(w.players.get_mut(U).unwrap().add_item(id, 1));
}
fn object(w: &mut WorldState, id: u16) {
    let (s, plane) = q::OBJECTS.iter().find(|(s, _)| s.id == id).unwrap();
    w.players.get_mut(U).unwrap().position = Position {
        x: s.x + 1,
        y: s.y,
        plane: *plane,
    };
    assert!(w.object_action(U, s.x, s.y));
}
fn talk(w: &mut WorldState, id: u16, choice: u8) {
    let n = w.npcs.iter().find(|n| n.npc_id == id).unwrap();
    let index = n.index;
    w.players.get_mut(U).unwrap().position = Position {
        x: n.position.x - 1,
        ..n.position
    };
    assert!(w.talk_to(U, index));
    w.dialogue_choice(U, choice);
}
fn relog(w: &mut WorldState) {
    w.logout_player(U).unwrap();
    w.login_player(U, "pw").unwrap();
}
fn read(w: &mut WorldState) {
    let slot = w.players[U]
        .inventory
        .iter()
        .position(|i| i.id == 2408)
        .unwrap();
    assert!(w.item_action(U, slot as u8, packets::item_action::CHECK));
}
fn ball(w: &mut WorldState) -> bool {
    w.players.get_mut(U).unwrap().position = tile(2935, 3461);
    w.pickup_item(U, 2935, 3460, 2407)
}
fn start(w: &mut WorldState) {
    talk(w, 895, 0);
    assert_eq!(w.players[U].stage(24), 10);
}
fn security(w: &mut WorldState) {
    object(w, 2867);
    assert_eq!(w.players[U].count_item(2409), 1);
    // Enter from the source outside side of the front door.
    w.players.get_mut(U).unwrap().position = tile(2899, 3473);
    assert!(w.object_action(U, 2900, 3473));
    assert!(w.players[U].witch_house.house);
    w.players.get_mut(U).unwrap().position = tile(2903, 3471);
    assert!(w.pickup_item(U, 2903, 3471, 2408));
    read(w);
    object(w, 24672);
    assert_eq!(w.players[U].position.plane, 1);
    object(w, 24692);
    object(w, 24692);
    assert_eq!(w.players[U].count_item(1059), 1);
    let hp = w.players[U].current_hp;
    object(w, 2865);
    assert!(w.players[U].current_hp < hp);
    assert!(!w.players[U].witch_house.cellar);
    let slot = w.players[U]
        .inventory
        .iter()
        .position(|i| i.id == 1059)
        .unwrap();
    assert!(w.item_action(U, slot as u8, packets::item_action::EQUIP));
    object(w, 2865);
    object(w, 2869);
    assert_eq!(w.players[U].count_item(2410), 1);
    object(w, 24673);
    // Buy the external requirement through the existing real Wydin shop.
    assert!(w.players.get_mut(U).unwrap().add_item(995, 100));
    let merchant = w.npcs.iter().find(|n| n.npc_id == 557).unwrap();
    let index = merchant.index;
    w.players.get_mut(U).unwrap().position = merchant.position;
    assert!(w.talk_to(U, index));
    assert!(w.shop_action(U, index, 1985, 1, true));
    object(w, 15518);
    talk(w, 901, 0);
    assert!(w.players[U].witch_house.magnet_attached);
    object(w, 2862);
    assert!(w.players[U].witch_house.garden);
    assert!(!w.players[U].witch_house.magnet_attached);
    object(w, 2864);
    assert_eq!(w.players[U].count_item(2411), 1);
    w.players.get_mut(U).unwrap().position = tile(2933, 3463);
    assert!(w.object_action(U, 2934, 3463));
    assert!(w.players[U].witch_house.shed);
}
#[test]
fn witch_house_full_source_flow_private_four_forms_relog_and_reward_once() {
    let mut w = world();
    talk(&mut w, 895, 1);
    assert_eq!(w.players[U].stage(24), 0);
    start(&mut w);
    security(&mut w);
    assert!(!ball(&mut w));
    let old = w.players[U].witch_experiment.unwrap();
    assert_eq!(w.npcs.iter().find(|n| n.index == old).unwrap().npc_id, 897);
    w.login_player("stranger", "pw").unwrap();
    w.players.get_mut("stranger").unwrap().position = tile(2935, 3463);
    assert!(!w.attack_npc("stranger", old));
    // Unfinished form restarts on relog; defeated forms remain certified.
    relog(&mut w);
    assert!(w.players[U].witch_experiment.is_none());
    assert!(!ball(&mut w));
    for form in 0..4 {
        let index = w.players[U].witch_experiment.unwrap();
        assert_eq!(
            w.npcs.iter().find(|n| n.index == index).unwrap().npc_id,
            897 + form
        );
        let p = w.players.get_mut(U).unwrap();
        p.skills = crate::skills::SkillSet::from_xp([14_000_000; 24]);
        p.current_hp = 99;
        p.position = tile(2935, 3463);
        assert_eq!(
            w.npcs.iter().find(|n| n.index == index).unwrap().hp,
            21 + 10 * form as i16
        );
        assert!(w.attack_npc(U, index));
        for _ in 0..100 {
            w.step_tick();
            if w.players[U].witch_house.form > form as u8 {
                break;
            }
        }
        assert_eq!(w.players[U].witch_house.form, form as u8 + 1);
        if form == 1 {
            relog(&mut w);
            assert_eq!(w.players[U].witch_house.form, 2);
            assert!(!ball(&mut w));
        }
    }
    while w.players[U].inventory.len() < 28 {
        give(&mut w, 526);
    }
    assert!(!ball(&mut w));
    assert_eq!(w.players[U].count_item(2407), 0);
    w.players.get_mut(U).unwrap().inventory.pop();
    assert!(ball(&mut w));
    assert!(!ball(&mut w));
    relog(&mut w);
    let hp = w.players[U].skills.xp[packets::skill_id::HITPOINTS];
    talk(&mut w, 895, 0);
    assert_eq!(w.players[U].stage(24), 100);
    assert_eq!(w.players[U].quest_points, 4);
    assert_eq!(w.players[U].count_item(2407), 0);
    assert_eq!(
        w.players[U].skills.xp[packets::skill_id::HITPOINTS],
        hp + 6325
    );
    talk(&mut w, 895, 0);
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].quest_points, 4);
    relog(&mut w);
    talk(&mut w, 895, 0);
    assert_eq!(w.players[U].stage(24), 100);
    assert_eq!(w.players[U].quest_points, 4);
    assert_eq!(
        w.players[U].skills.xp[packets::skill_id::HITPOINTS],
        hp + 6325
    );
}
#[test]
fn witch_house_security_wrong_items_timeout_fountain_and_caught_retry() {
    let mut w = world();
    start(&mut w);
    object(&mut w, 2869);
    assert_eq!(w.players[U].count_item(2410), 0);
    w.players.get_mut(U).unwrap().witch_house.house = true;
    object(&mut w, 15518);
    assert_eq!(w.players[U].witch_mouse_until, 0);
    give(&mut w, 2410);
    talk(&mut w, 901, 0);
    assert_eq!(w.players[U].count_item(2410), 1);
    give(&mut w, 1985);
    object(&mut w, 15518);
    w.tick_count += 7;
    talk(&mut w, 901, 0);
    assert!(!w.players[U].witch_house.magnet_attached);
    assert_eq!(w.players[U].count_item(2410), 1);
    w.players.get_mut(U).unwrap().witch_house.garden = true;
    object(&mut w, 2864);
    assert_eq!(w.players[U].count_item(2411), 0);
    give(&mut w, 2409);
    give(&mut w, 2411);
    give(&mut w, 2407);
    w.players.get_mut(U).unwrap().position = tile(2905, 3463);
    w.tick_count = 0;
    w.witch_tick();
    assert_eq!(w.players[U].position, tile(2900, 3473));
    assert!(!w.players[U].witch_house.garden);
    for id in [2407, 2409, 2411] {
        assert_eq!(w.players[U].count_item(id), 0);
    }
    object(&mut w, 2867);
    assert_eq!(w.players[U].count_item(2409), 1);
    assert_eq!(w.players[U].stage(24), 10);
}
#[test]
fn witch_house_remote_replies_and_full_pack_do_not_advance() {
    let mut w = world();
    let index = w.npcs.iter().find(|n| n.npc_id == 895).unwrap().index;
    w.players.get_mut(U).unwrap().position = tile(2928, 3456);
    w.talk_to(U, index);
    w.players.get_mut(U).unwrap().position = tile(3200, 3200);
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].stage(24), 0);
    start(&mut w);
    while w.players[U].inventory.len() < 28 {
        give(&mut w, 526);
    }
    object(&mut w, 2867);
    assert_eq!(w.players[U].count_item(2409), 0);
    relog(&mut w);
    assert_eq!(w.players[U].stage(24), 10);
    assert!(w.players[U].witch_house.source_stages);
}
#[test]
fn witch_house_legacy_stages_migrate_and_opening_dialogue_replaces_pending_menus() {
    let mut save = rs2009_db::saves::PlayerSave::default();
    save.quests = vec![(24, 6), (25, 3)];
    let p = Player::from_save(
        1,
        U,
        rs2009_db::accounts::Rights::Player,
        rs2009_db::accounts::IronManMode::None,
        &save,
        0,
    );
    assert_eq!(p.stage(24), 0);
    assert_eq!(p.stage(25), 3);
    save.quests[0].1 = 100;
    let p = Player::from_save(
        1,
        U,
        rs2009_db::accounts::Rights::Player,
        rs2009_db::accounts::IronManMode::None,
        &save,
        0,
    );
    assert_eq!(p.stage(24), 100);
    let mut w = world();
    let p = w.players.get_mut(U).unwrap();
    p.pending_fletch = Some(1511);
    p.pending_lamp = Some((0, None));
    p.pending_jewellery = Some((0, 0));
    start(&mut w);
    let p = &w.players[U];
    assert!(
        p.pending_fletch.is_none() && p.pending_lamp.is_none() && p.pending_jewellery.is_none()
    );
}
