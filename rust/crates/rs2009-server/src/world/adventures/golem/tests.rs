use super::*;
use rs2009_db::saves::{ItemStack, PlayerSave};
const U: &str = "golemquest";

fn world() -> WorldState {
    let mut w = WorldState::new(Default::default(), rs2009_db::Db::open_in_memory().unwrap());
    w.props.xp_rates_enabled = false;
    w.props.default_xp_rate = 1.0;
    w.login_player(U, "pw").unwrap();
    let p = w.players.get_mut(U).unwrap();
    p.inventory.clear();
    p.equipment.clear();
    p.skills = crate::skills::SkillSet::from_xp([14_000_000; 24]);
    p.current_hp = 99;
    w
}
fn give(w: &mut WorldState, id: u16) {
    assert!(w.players.get_mut(U).unwrap().add_item(id, 1));
}
fn fill(w: &mut WorldState) {
    while w.players[U].inventory.len() < Player::INVENTORY_CAPACITY {
        give(w, 1965);
    }
}
fn ticks(w: &mut WorldState, n: usize) {
    for _ in 0..n {
        w.step_tick();
    }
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
    let (id, pos) = sites(true).find(|(i, _)| *i == id).unwrap();
    w.players.get_mut(U).unwrap().position = Position {
        x: pos.x - 1,
        ..pos
    };
    assert!(w.object_action(U, pos.x, pos.y), "object {id}");
}
fn read(w: &mut WorldState, id: u16) {
    let slot = w.players[U]
        .inventory
        .iter()
        .position(|s| s.id == id)
        .unwrap();
    assert!(w.item_action(U, slot as u8, packets::item_action::READ));
}
fn combine(w: &mut WorldState, a: u16, b: u16) {
    let pack = &w.players[U].inventory;
    let i = pack.iter().position(|s| s.id == a).unwrap();
    let j = pack.iter().position(|s| s.id == b).unwrap();
    assert!(w.use_item_on_item(U, i as u8, j as u8));
}
fn buy(w: &mut WorldState, npc: u16, item: u16) {
    let n = w.npcs.iter().find(|n| n.npc_id == npc).unwrap();
    let (index, pos) = (n.index, n.position);
    w.players.get_mut(U).unwrap().position = Position {
        x: pos.x - 1,
        ..pos
    };
    assert!(w.talk_to(U, index));
    assert!(
        w.shop_action(U, index, item, 1, true),
        "buy {item} from {npc}"
    );
}
fn pickup(w: &mut WorldState, id: u16) {
    let g = w.ground_items.iter().find(|g| g.item_id == id).unwrap();
    let pos = g.position;
    w.players.get_mut(U).unwrap().position = pos;
    assert!(w.pickup_item(U, pos.x, pos.y, id));
}
fn relog(w: &mut WorldState) {
    w.logout_player(U).unwrap();
    w.login_player(U, "pw").unwrap();
}
fn notes(w: &mut WorldState) {
    pickup(w, 4615);
    read(w, 4615);
    object(w, 35226);
    read(w, 4616);
    for _ in 0..9 {
        w.dialogue_choice(U, 0);
    }
    assert!(!w.players[U].golem.notes_read);
    w.dialogue_choice(U, 0);
    assert!(w.players[U].golem.notes_read);
}
fn open_portal(w: &mut WorldState) {
    talk(w, 646);
    assert_eq!(w.players[U].inventory_count(4617), 1);
    object(w, 61670);
    assert_eq!(w.players[U].position.plane, 1);
    object(w, 24627);
    object(w, 61671);
    object(w, 34978);
    assert_eq!(w.players[U].position, tile(2722, 4886));
    object(w, 6309);
    assert!(w.players[U].golem.statuette_placed);
    // Each source rotation is binary. Use the public objects to set the
    // randomized puzzle, and verify it persists through a relog midway.
    for (i, target) in [1, 1, 0, 0].into_iter().enumerate() {
        if w.players[U].golem.rotations[i] != target {
            object(w, 6303 + i as u16);
        }
        if i == 1 {
            relog(w);
        }
    }
    assert!(w.players[U].golem.door_open);
    object(w, 6364);
    assert_eq!(w.players[U].stage(q::ID), 4);
    assert!(w.players[U].golem.seen_demon);
}

#[test]
fn full_public_route_ordinary_supplies_recipes_relog_and_reward_once() {
    let mut w = world();
    actor(&mut w, 1907);
    w.dialogue_choice(U, 1);
    assert_eq!(w.players[U].stage(q::ID), 0);
    talk(&mut w, 1907);
    assert_eq!(w.players[U].stage(q::ID), 1);
    assert!(w.players.get_mut(U).unwrap().add_item(995, 100_000));
    buy(&mut w, 594, 1265);
    buy(&mut w, 836, 1925);
    for used in 1..=4 {
        object(&mut w, 2108);
        ticks(&mut w, 3);
        assert_eq!(w.players[U].inventory_count(434), 1);
        object(&mut w, 879);
        w.dialogue_choice(U, 0);
        combine(&mut w, 434, 1929);
        talk(&mut w, 1907);
        assert_eq!(w.players[U].golem.clay_used, used);
        ticks(&mut w, 1); // let the ordinary clay seam replenish
        if used == 2 {
            relog(&mut w);
        }
    }
    assert_eq!(w.players[U].stage(q::ID), 2);
    talk(&mut w, 1907);
    assert_eq!(w.players[U].stage(q::ID), 3);
    notes(&mut w);
    open_portal(&mut w);
    buy(&mut w, 836, 2347);
    buy(&mut w, 520, 1755);
    object(&mut w, 6301);
    for id in [1607, 1605, 1603] {
        assert_eq!(w.players[U].inventory_count(id), 2);
    }
    object(&mut w, 6301);
    assert_eq!(w.players[U].inventory_count(1603), 2);
    object(&mut w, 6282);
    pickup(&mut w, 4619);
    object(&mut w, 6372);
    for stage in 5..=7 {
        talk(&mut w, 1907);
        assert_eq!(w.players[U].stage(q::ID), stage);
    }
    buy(&mut w, 587, 233);
    buy(&mut w, 587, 229);
    buy(&mut w, 1862, 970);
    object(&mut w, 6311);
    ticks(&mut w, 1);
    assert_eq!(w.players[U].inventory_count(4620), 1);
    combine(&mut w, 233, 4620);
    talk(&mut w, 1911);
    ticks(&mut w, 2);
    assert_eq!(w.players[U].inventory_count(4621), 0);
    ticks(&mut w, 1);
    combine(&mut w, 4621, 4622);
    assert_eq!(w.players[U].inventory_count(4622), 1);
    combine(&mut w, 970, 4623);
    assert_eq!(w.players[U].inventory_count(4623), 1);
    assert_eq!(w.players[U].inventory_count(970), 0);
    talk(&mut w, 1907);
    assert_eq!(w.players[U].stage(q::ID), 8);
    relog(&mut w);
    let qp = w.players[U].quest_points;
    let craft = w.players[U].skills.xp[packets::skill_id::CRAFTING];
    let theft = w.players[U].skills.xp[packets::skill_id::THIEVING];
    let index = actor(&mut w, 1907);
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].stage(q::ID), 100);
    assert_eq!(w.players[U].quest_points, qp + 1);
    assert_eq!(
        w.players[U].skills.xp[packets::skill_id::CRAFTING],
        craft + 1000
    );
    assert_eq!(
        w.players[U].skills.xp[packets::skill_id::THIEVING],
        theft + 1000
    );
    assert_eq!(w.players[U].inventory_count(4624), 1);
    w.golem_reply(U, index, 8, 0);
    relog(&mut w);
    talk(&mut w, 1907);
    assert_eq!(w.players[U].quest_points, qp + 1);
    assert!(w.players[U].golem.gems_taken && w.players[U].golem.notes_read);
}

#[test]
fn requirements_backpack_only_repairs_and_stale_actor_generation() {
    let mut w = world();
    w.players.get_mut(U).unwrap().skills = crate::skills::SkillSet::from_xp([0; 24]);
    talk(&mut w, 1907);
    assert_eq!(w.players[U].stage(q::ID), 0);
    w.players.get_mut(U).unwrap().skills = crate::skills::SkillSet::from_xp([14_000_000; 24]);
    let index = actor(&mut w, 1907);
    w.players.get_mut(U).unwrap().position.plane = 1;
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].stage(q::ID), 0);
    actor(&mut w, 1907);
    *w.npc_generations.entry(index).or_default() += 1;
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].stage(q::ID), 0);
    talk(&mut w, 1907);
    let p = w.players.get_mut(U).unwrap();
    p.bank.push(ItemStack {
        id: 1761,
        amount: 4,
    });
    p.equipment.push(ItemStack {
        id: 1761,
        amount: 4,
    });
    talk(&mut w, 1907);
    assert_eq!(w.players[U].golem.clay_used, 0);
    give(&mut w, 1761);
    talk(&mut w, 1907);
    assert_eq!(w.players[U].golem.clay_used, 1);
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].golem.clay_used, 1);
}

#[test]
fn notes_require_all_pages_and_lost_book_movement_or_replaced_menu_invalidates_reply() {
    let mut w = world();
    object(&mut w, 35226);
    assert_eq!(w.players[U].inventory_count(4616), 0);
    pickup(&mut w, 4615);
    read(&mut w, 4615);
    object(&mut w, 35226);
    read(&mut w, 4616);
    w.dialogue_choice(U, 1);
    assert!(!w.players[U].golem.notes_read);
    read(&mut w, 4616);
    for _ in 0..9 {
        w.dialogue_choice(U, 0);
    }
    w.players.get_mut(U).unwrap().position.x += 1;
    w.dialogue_choice(U, 0);
    assert!(!w.players[U].golem.notes_read);
    read(&mut w, 4616);
    for _ in 0..9 {
        w.dialogue_choice(U, 0);
    }
    remove_items(w.players.get_mut(U).unwrap(), 4616, 1);
    w.dialogue_choice(U, 0);
    assert!(!w.players[U].golem.notes_read);
    object(&mut w, 35226);
    give(&mut w, 1925);
    object(&mut w, 879);
    // Replacing a notes dialogue with a fountain action cannot certify it.
    read(&mut w, 4616);
    for _ in 0..9 {
        w.dialogue_choice(U, 0);
    }
    object(&mut w, 879);
    w.golem_reply(U, u16::MAX, 209, 0);
    assert!(!w.players[U].golem.notes_read);
}

#[test]
fn atomic_recipes_missing_vial_tool_and_unknown_instructions() {
    let mut w = world();
    for id in [4620, 233] {
        give(&mut w, id);
    }
    combine(&mut w, 233, 4620);
    assert_eq!(w.players[U].inventory_count(4620), 1);
    w.players
        .get_mut(U)
        .unwrap()
        .equipment
        .push(ItemStack { id: 229, amount: 1 });
    combine(&mut w, 4620, 233);
    assert_eq!(w.players[U].inventory_count(4622), 0);
    give(&mut w, 229);
    fill(&mut w);
    combine(&mut w, 4620, 233);
    assert_eq!(w.players[U].inventory_count(4622), 1);
    assert_eq!(w.players[U].inventory_count(233), 1);
    let before = w.players[U].inventory.clone();
    assert!(!w.golem_exchange(U, &[], &[(4624, 2)]));
    assert_eq!(w.players[U].inventory, before);
    w.players.get_mut(U).unwrap().inventory.clear();
    give(&mut w, 970);
    give(&mut w, 4623);
    combine(&mut w, 970, 4623);
    assert_eq!(w.players[U].inventory_count(970), 1);
    assert_eq!(w.players[U].inventory_count(4624), 0);
    // A tool existing only in equipment cannot authorize a direct recipe call.
    w.players.get_mut(U).unwrap().inventory.clear();
    give(&mut w, 4620);
    give(&mut w, 229);
    w.players
        .get_mut(U)
        .unwrap()
        .equipment
        .push(ItemStack { id: 233, amount: 1 });
    assert!(w.golem_items(U, 233, 4620));
    assert_eq!(w.players[U].inventory_count(4620), 1);
}

#[test]
fn delayed_gathering_cancels_on_movement_death_relog_and_npc_replacement() {
    let mut w = world();
    talk(&mut w, 1911);
    ticks(&mut w, 3);
    assert_eq!(w.players[U].inventory_count(4621), 0);
    notes(&mut w);
    let index = actor(&mut w, 1911);
    w.dialogue_choice(U, 0);
    *w.npc_generations.entry(index).or_default() += 1;
    ticks(&mut w, 3);
    assert_eq!(w.players[U].inventory_count(4621), 0);
    talk(&mut w, 1911);
    w.players.get_mut(U).unwrap().position.x -= 1;
    ticks(&mut w, 3);
    assert_eq!(w.players[U].inventory_count(4621), 0);
    talk(&mut w, 1911);
    relog(&mut w);
    ticks(&mut w, 3);
    assert_eq!(w.players[U].inventory_count(4621), 0);
    object(&mut w, 6311);
    w.players.get_mut(U).unwrap().current_hp = 0;
    ticks(&mut w, 1);
    assert_eq!(w.players[U].inventory_count(4620), 0);
    w.players.get_mut(U).unwrap().current_hp = 99;
    fill(&mut w);
    object(&mut w, 6311);
    ticks(&mut w, 1);
    assert_eq!(w.players[U].inventory_count(4620), 0);
    assert!(w.objects.iter().find(|o| o.obj_id == 6311).unwrap().ready());
    w.players.get_mut(U).unwrap().inventory.clear();
    ticks(&mut w, 3);
    object(&mut w, 6311);
    ticks(&mut w, 1);
    assert_eq!(w.players[U].inventory_count(4620), 1);
    let mushroom = w.objects.iter().find(|o| o.obj_id == 6311).unwrap();
    assert_eq!(mushroom.respawn_at, Some(w.tick_count + 30));
    let (_, pos) = sites(true).find(|(id, _)| *id == 6311).unwrap();
    // The generic object router may reject an already depleted object before
    // invoking a quest hook; either route must leave its reward unchanged.
    w.object_action(U, pos.x, pos.y);
    ticks(&mut w, 1);
    assert_eq!(w.players[U].inventory_count(4620), 1);
}

#[test]
fn implement_program_and_museum_require_carried_items_without_skipping_stages() {
    let mut w = world();
    object(&mut w, 24627);
    assert_eq!(w.players[U].inventory_count(4618), 0);
    talk(&mut w, 646);
    fill(&mut w);
    object(&mut w, 24627);
    assert_eq!(w.players[U].inventory_count(4618), 0);
    w.players.get_mut(U).unwrap().inventory.pop();
    object(&mut w, 24627);
    assert_eq!(w.players[U].inventory_count(4618), 1);
    object(&mut w, 24627);
    assert_eq!(w.players[U].inventory_count(4618), 1);
    w.players.get_mut(U).unwrap().inventory.clear();
    let p = w.players.get_mut(U).unwrap();
    p.quests.insert(q::ID, 7);
    p.golem.source_stages = true;
    p.bank.push(ItemStack {
        id: 4619,
        amount: 1,
    });
    p.equipment.push(ItemStack {
        id: 4624,
        amount: 1,
    });
    talk(&mut w, 1907);
    assert_eq!(w.players[U].stage(q::ID), 7);
    give(&mut w, 4619);
    talk(&mut w, 1907);
    assert_eq!(w.players[U].stage(q::ID), 7);
    w.players.get_mut(U).unwrap().golem.notes_read = true;
    talk(&mut w, 1907);
    assert_eq!(w.players[U].stage(q::ID), 8);
    talk(&mut w, 1907);
    assert_eq!(w.players[U].stage(q::ID), 8);
    assert_eq!(w.players[U].quest_points, 0);
    give(&mut w, 4624);
    talk(&mut w, 1907);
    assert_eq!(w.players[U].stage(q::ID), 100);
    assert_eq!(w.players[U].quest_points, 1);
}

#[test]
fn puzzle_requires_placed_statuette_sealed_chamber_and_throne_atomic_once() {
    for bits in 0..16 {
        let rotations = std::array::from_fn(|i| (bits >> i) & 1);
        assert!(!rotations_solved(rotations, false));
        assert_eq!(rotations_solved(rotations, true), rotations == [1, 1, 0, 0]);
    }
    let mut w = world();
    let p = w.players.get_mut(U).unwrap();
    p.position = tile(2722, 4910);
    assert!(!step_allowed(p, tile(2722, 4911)));
    p.golem.door_open = true;
    assert!(step_allowed(p, tile(2722, 4911)));
    assert!(!step_allowed(p, tile(3552, 4948)));
    object(&mut w, 6301);
    assert!(!w.players[U].golem.gems_taken);
    give(&mut w, 2347);
    give(&mut w, 1755);
    fill(&mut w);
    for _ in 0..5 {
        w.players.get_mut(U).unwrap().inventory.pop();
    }
    object(&mut w, 6301);
    assert!(!w.players[U].golem.gems_taken);
    w.players.get_mut(U).unwrap().inventory.pop();
    object(&mut w, 6301);
    assert!(w.players[U].golem.gems_taken);
    for id in [1607, 1605, 1603] {
        assert_eq!(w.players[U].inventory_count(id), 2);
    }
    relog(&mut w);
    object(&mut w, 6301);
    for id in [1607, 1605, 1603] {
        assert_eq!(w.players[U].inventory_count(id), 2);
    }
}

#[test]
fn old_partial_reset_once_old_complete_preserved_and_native_flags_persist() {
    for stage in [0, 1, 4, 8, 9, 100] {
        let mut save = PlayerSave::default();
        save.quests.push((q::ID, stage));
        let p = Player::from_save(
            1,
            U,
            rs2009_db::accounts::Rights::Player,
            rs2009_db::accounts::IronManMode::None,
            &save,
            0,
        );
        assert_eq!(p.stage(q::ID), if stage == 100 { 100 } else { 0 });
        assert!(p.golem.source_stages);
    }
    let mut w = world();
    let p = w.players.get_mut(U).unwrap();
    p.quests.insert(q::ID, 7);
    p.golem.source_stages = true;
    p.golem.clay_used = 4;
    p.golem.letter_read = true;
    p.golem.notes_read = true;
    p.golem.statuette_placed = true;
    p.golem.rotations = [1, 1, 0, 0];
    p.golem.rotations_initialized = true;
    p.golem.door_open = true;
    p.golem.seen_demon = true;
    p.golem.gems_taken = true;
    relog(&mut w);
    assert_eq!(w.players[U].stage(q::ID), 7);
    let s = &w.players[U].golem;
    assert_eq!(s.clay_used, 4);
    assert!(s.letter_read && s.notes_read && s.statuette_placed);
    assert_eq!(s.rotations, [1, 1, 0, 0]);
    assert!(s.rotations_initialized && s.door_open && s.seen_demon && s.gems_taken);
}

#[test]
fn combat_pursuit_cannot_enter_the_sealed_golem_chamber() {
    let mut w = world();
    w.terrain = None;
    let start = tile(2703, 4915);
    w.players.get_mut(U).unwrap().position = start;
    assert!(!w.players[U].golem.door_open);
    let npc = w
        .npcs
        .iter_mut()
        .find(|n| n.position == tile(2713, 4907))
        .unwrap();
    npc.wander_radius = 0;
    npc.wander_cooldown = 200;
    let index = npc.index;
    assert!(w.attack_npc(U, index));
    for _ in 0..12 {
        w.step_tick();
        assert!(!portal_chamber(w.players[U].position));
    }
    assert_eq!(w.players[U].position, start);
    assert!(w.players[U].combat_target.is_none());
}

#[test]
fn opening_trade_cancels_both_players_delayed_golem_gathering() {
    let mut w = world();
    notes(&mut w);
    let index = actor(&mut w, 1911);
    w.dialogue_choice(U, 0);
    assert!(w.players[U].golem_trial.pending.is_some());
    let peer = "golempeer";
    w.login_player(peer, "pw").unwrap();
    let position = w.players[U].position;
    let p = w.players.get_mut(peer).unwrap();
    p.position = position;
    p.golem.notes_read = true;
    p.tutorial_step = None;
    assert!(w.talk_to(peer, index));
    w.dialogue_choice(peer, 0);
    assert!(w.players[peer].golem_trial.pending.is_some());
    assert!(w.request_trade(U, peer));
    assert!(w.accept_trade_request(peer));
    assert!(w.players[U].golem_trial.pending.is_none());
    assert!(w.players[peer].golem_trial.pending.is_none());
    ticks(&mut w, 3);
    assert_eq!(w.players[U].inventory_count(4621), 0);
    assert_eq!(w.players[peer].inventory_count(4621), 0);
}

#[test]
fn curator_keeps_digsite_reference_before_and_after_golem() {
    let mut w = world();
    let index = w.npcs.iter().find(|n| n.npc_id == 646).unwrap().index;
    let pos = w.npcs.iter().find(|n| n.index == index).unwrap().position;
    for golem_stage in [0, 3, 100] {
        let p = w.players.get_mut(U).unwrap();
        p.quests.insert(207, golem_stage);
        p.quests.insert(29, 1);
        p.position = pos;
        assert!(p.add_item(682, 1));
        assert!(w.talk_to(U, index));
        w.dialogue_choice(U, 0);
        assert_eq!(w.players[U].stage(29), 2);
        assert_eq!(w.players[U].stage(207), golem_stage);
        // Source curator pickpocketing is available at every Golem stage.
        {
            assert!(w.talk_to(U, index));
            assert_eq!(w.players[U].dialogue, Some((index, 207, 100)));
            w.dialogue_choice(U, 0);
            assert_eq!(w.players[U].inventory_count(4617), 1);
            assert_eq!(w.players[U].stage(29), 2);
        }
    }
}
