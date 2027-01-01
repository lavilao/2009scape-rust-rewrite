use super::*;
const U: &str = "lostcity";

fn world() -> WorldState {
    let mut w = WorldState::new(Default::default(), rs2009_db::Db::open_in_memory().unwrap());
    w.props.xp_rates_enabled = false;
    w.props.default_xp_rate = 1.0;
    w.login_player(U, "pw").unwrap();
    let p = w.players.get_mut(U).unwrap();
    p.inventory.clear();
    p.equipment.clear();
    w
}
fn give(w: &mut WorldState, id: u16) {
    assert!(w.players.get_mut(U).unwrap().add_item(id, 1));
}
fn levels(w: &mut WorldState, craft: u8, wood: u8) {
    let p = w.players.get_mut(U).unwrap();
    p.skills.xp[packets::skill_id::CRAFTING] = crate::skills::xp_for_level(craft);
    p.skills.xp[packets::skill_id::WOODCUTTING] = crate::skills::xp_for_level(wood);
    p.skills = crate::skills::SkillSet::from_xp(p.skills.xp);
}
fn object(w: &mut WorldState, id: u16, west: bool) {
    let (s, plane) = q::OBJECTS.iter().find(|(s, _)| s.id == id).unwrap();
    w.players.get_mut(U).unwrap().position = Position {
        x: if west { s.x - 1 } else { s.x + 1 },
        y: s.y,
        plane: *plane,
    };
    assert!(w.object_action(U, s.x, s.y));
}
fn talk(w: &mut WorldState, id: u16) {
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
}
fn start(w: &mut WorldState) {
    talk(w, 650);
    for option in [0, 0, 1, 0] {
        w.dialogue_choice(U, option);
    }
    assert_eq!(w.players[U].stage(q::ID), 10);
    give(w, 1351);
    object(w, 2409, true);
    talk(w, 654);
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].stage(q::ID), 20);
}
fn relog(w: &mut WorldState) {
    w.logout_player(U).unwrap();
    w.login_player(U, "pw").unwrap();
}
fn carve(w: &mut WorldState) {
    let a = w.players[U]
        .inventory
        .iter()
        .position(|s| s.id == 946)
        .unwrap();
    let b = w.players[U]
        .inventory
        .iter()
        .position(|s| s.id == 771)
        .unwrap();
    assert!(w.use_item_on_item(U, a as u8, b as u8));
}
#[test]
fn lost_city_source_route_real_combat_staff_and_single_reward() {
    let mut w = world();
    start(&mut w);
    levels(&mut w, 31, 36);
    // A hatchet is a weapon and must be banked before sailing.
    talk(&mut w, 657);
    w.dialogue_choice(U, 0);
    assert!(w.players[U].position.x > 3000);
    w.players.get_mut(U).unwrap().inventory.clear();
    give(&mut w, 946);
    talk(&mut w, 657);
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].position, tile(2834, 3334));
    w.players.get_mut(U).unwrap().prayer_points = 50;
    object(&mut w, 2408, true);
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].position, tile(2822, 9774));
    assert_eq!(w.players[U].prayer_points, 2);
    // The source dungeon zombies supply an axe. Seed that external drop here.
    give(&mut w, 1351);
    object(&mut w, 1292, true);
    let index = w.players[U].lost_spirit.unwrap();
    assert_eq!(w.npcs.iter().find(|n| n.index == index).unwrap().hp, 64);
    assert_eq!(crate::npcdata::stats(655).unwrap().defence, 45);
    w.login_player("stranger", "pw").unwrap();
    w.players.get_mut("stranger").unwrap().position = tile(2862, 9735);
    assert!(!w.attack_npc("stranger", index));
    {
        let p = w.players.get_mut(U).unwrap();
        p.skills = crate::skills::SkillSet::from_xp([14_000_000; 24]);
        p.current_hp = 99;
        p.position = tile(2861, 9735);
    }
    assert!(w.attack_npc(U, index));
    for _ in 0..160 {
        w.step_tick();
        if w.players[U].stage(q::ID) == 21 {
            break;
        }
    }
    assert_eq!(w.players[U].stage(q::ID), 21);
    assert!(w.npcs.iter().any(|n| n.index == index && !n.alive()));
    assert!(!w.npc_death_impacts_pending(index));
    w.step_tick();
    assert!(!w.npcs.iter().any(|n| n.index == index));
    relog(&mut w);
    assert_eq!(w.players[U].stage(q::ID), 21);
    let xp = w.players[U].skills.xp[packets::skill_id::WOODCUTTING];
    object(&mut w, 1292, true);
    assert_eq!(w.players[U].count_item(771), 1);
    assert_eq!(
        w.players[U].skills.xp[packets::skill_id::WOODCUTTING],
        xp + 25
    );
    carve(&mut w);
    assert_eq!(w.players[U].count_item(771), 0);
    assert_eq!(w.players[U].count_item(772), 1);
    object(&mut w, 2407, true);
    assert_eq!(w.players[U].position, tile(3208, 3764));
    // Merely carrying the staff does not activate the shed.
    object(&mut w, 2406, true);
    assert_eq!(w.players[U].stage(q::ID), 21);
    let slot = w.players[U]
        .inventory
        .iter()
        .position(|s| s.id == 772)
        .unwrap();
    assert!(w.item_action(U, slot as u8, packets::item_action::EQUIP));
    let qp = w.players[U].quest_points;
    object(&mut w, 2406, false);
    assert_eq!(w.players[U].stage(q::ID), 21);
    object(&mut w, 2406, true);
    assert_eq!(w.players[U].position, tile(2452, 4473));
    assert_eq!(w.players[U].stage(q::ID), 100);
    assert_eq!(w.players[U].quest_points, qp + 3);
    relog(&mut w);
    object(&mut w, 2406, true);
    assert_eq!(w.players[U].quest_points, qp + 3);
}
#[test]
fn lost_city_reveal_dialogue_range_and_stale_reply_guards() {
    let mut w = world();
    talk(&mut w, 650);
    w.dialogue_choice(U, 1);
    assert_eq!(w.players[U].stage(q::ID), 0);
    talk(&mut w, 654);
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].stage(q::ID), 0);
    talk(&mut w, 650);
    w.dialogue_choice(U, 0);
    w.dialogue_choice(U, 0);
    w.dialogue_choice(U, 1);
    w.players.get_mut(U).unwrap().position = tile(3200, 3200);
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].stage(q::ID), 0);
    start(&mut w);
    // Source stage 20 cannot be skipped by owning an unrelated staff.
    give(&mut w, 772);
    let slot = w.players[U]
        .inventory
        .iter()
        .position(|s| s.id == 772)
        .unwrap();
    assert!(w.item_action(U, slot as u8, packets::item_action::EQUIP));
    object(&mut w, 2406, true);
    assert_eq!(w.players[U].stage(q::ID), 20);
}
#[test]
fn lost_city_skill_gates_full_inventory_and_teleblock() {
    let mut w = world();
    w.players.get_mut(U).unwrap().quests.insert(q::ID, 21);
    give(&mut w, 1351);
    levels(&mut w, 30, 35);
    object(&mut w, 1292, true);
    assert_eq!(w.players[U].count_item(771), 0);
    levels(&mut w, 30, 36);
    object(&mut w, 1292, true);
    give(&mut w, 946);
    carve(&mut w);
    assert_eq!(w.players[U].count_item(771), 1);
    // An in-place branch replacement succeeds with a full pack.
    while w.players[U].inventory.len() < 28 {
        give(&mut w, 1925);
    }
    let before = w.players[U].inventory.clone();
    object(&mut w, 1292, true);
    assert_eq!(w.players[U].inventory, before);
    levels(&mut w, 31, 36);
    carve(&mut w);
    assert_eq!(w.players[U].count_item(772), 1);
    let slot = w.players[U]
        .inventory
        .iter()
        .position(|s| s.id == 772)
        .unwrap();
    assert!(w.item_action(U, slot as u8, packets::item_action::EQUIP));
    w.players.get_mut(U).unwrap().teleblock_ticks = 10;
    let qp = w.players[U].quest_points;
    object(&mut w, 2406, true);
    assert_eq!(w.players[U].stage(q::ID), 21);
    assert_eq!(w.players[U].quest_points, qp);
    assert_ne!(w.players[U].position, tile(2452, 4473));
}
#[test]
fn lost_city_guardian_logout_escape_and_poison_victory() {
    let mut w = world();
    start(&mut w);
    object(&mut w, 1292, true);
    let old = w.players[U].lost_spirit.unwrap();
    object(&mut w, 1292, true);
    assert_eq!(w.players[U].lost_spirit, Some(old));
    relog(&mut w);
    assert!(w.players[U].lost_spirit.is_none());
    assert!(!w.npcs.iter().any(|n| n.index == old));
    object(&mut w, 1292, true);
    let index = w.players[U].lost_spirit.unwrap();
    w.players.get_mut(U).unwrap().position = tile(2800, 9700);
    w.lost_tick();
    assert!(w.players[U].lost_spirit.is_none());
    assert!(!w.npcs.iter().any(|n| n.index == index));
    object(&mut w, 1292, true);
    let index = w.players[U].lost_spirit.unwrap();
    let uid = w.players[U].uid;
    let n = w.npcs.iter_mut().find(|n| n.index == index).unwrap();
    n.hp = 1;
    n.poison_owner = Some(uid);
    n.poison_severity = 6;
    n.poison_ticks = 1;
    w.step_tick();
    assert_eq!(w.players[U].stage(q::ID), 21);
    assert_eq!(w.players[U].lost_spirit, Some(index));
    assert!(!w.npc_death_impacts_pending(index));
    w.step_tick();
    assert!(w.players[U].lost_spirit.is_none());
}
#[test]
fn lost_city_entrana_uses_equipment_bonuses_exceptions_and_cannon_ban() {
    for id in [946, 556, 558, 10069, 1580, 2412, 542, 1927] {
        assert!(entrana_item_allowed(id), "allowed item {id}");
    }
    for id in [
        1351, 772, 1059, 11967, 6, 8, 10, 12, 10474, 13560, 12047, 12043, 12007,
    ] {
        assert!(!entrana_item_allowed(id), "banned item {id}");
    }
    let mut w = world();
    give(&mut w, 772);
    let slot = w.players[U]
        .inventory
        .iter()
        .position(|s| s.id == 772)
        .unwrap();
    assert!(w.item_action(U, slot as u8, packets::item_action::EQUIP));
    talk(&mut w, 657);
    w.dialogue_choice(U, 0);
    assert!(w.players[U].position.x > 3000);
    // Moving away after consenting cannot replay an old boarding menu.
    w.players.get_mut(U).unwrap().equipment.clear();
    talk(&mut w, 657);
    w.players.get_mut(U).unwrap().position = tile(3200, 3200);
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].position, tile(3200, 3200));
}
#[test]
fn lost_city_legacy_stage_migration_preserves_only_certified_progress() {
    let mut save = rs2009_db::saves::PlayerSave::default();
    save.quests = vec![(q::ID, 3)];
    let load = |s: &rs2009_db::saves::PlayerSave| {
        Player::from_save(
            1,
            U,
            rs2009_db::accounts::Rights::Player,
            rs2009_db::accounts::IronManMode::None,
            s,
            0,
        )
    };
    assert_eq!(load(&save).stage(q::ID), 0);
    save.quests = vec![(q::ID, 100)];
    assert_eq!(load(&save).stage(q::ID), 100);
    save.lost_city.source_stages = true;
    for stage in [10, 20, 21, 100] {
        save.quests = vec![(q::ID, stage)];
        assert_eq!(load(&save).stage(q::ID), stage);
    }
    save.quests = vec![(q::ID, 99)];
    assert_eq!(load(&save).stage(q::ID), 0);
}

#[test]
fn lost_city_entrana_blocks_familiars_and_allows_pets() {
    let mut w = world();
    give(&mut w, rs2009_protocol::summoning::WOLF.pouch);
    assert!(w.summon_item(U, 0));
    assert!(w.players[U].follower.is_some());
    assert!(w.players[U].inventory.is_empty());
    talk(&mut w, 657);
    w.dialogue_choice(U, 0);
    assert!(w.players[U].position.x > 3000);
    w.summon_command(U, Some("dismiss"), None);
    assert!(w.players[U].follower.is_none());
    assert!(w.summon_quest_kitten(U).is_ok());
    talk(&mut w, 657);
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].position, tile(2834, 3334));
    assert!(w.players[U].follower.as_ref().unwrap().is_pet());
    talk(&mut w, 658);
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].position, tile(3048, 3234));
}
