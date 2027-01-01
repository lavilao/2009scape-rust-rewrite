use super::*;
use rs2009_db::saves::{ItemStack, PlayerSave};
const U: &str = "ragbones";

#[test]
fn rag_bones_boiler_menu_is_at_original_map_anchor() {
    let mut w = world();
    start(&mut w);
    w.players.get_mut(U).unwrap().position = Position {
        x: 3359,
        y: 3505,
        plane: 0,
    };
    assert!(
        !w.object_action(U, 3359, 3505),
        "old native tile contains ground decoration"
    );
    assert!(w.object_action(U, 3360, 3505));
}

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
    p.add_item(995, 10000);
    p.add_item(1333, 1);
    for _ in 0..8 {
        p.add_item(1511, 1);
    }
    let slot = slot(&w, 1333);
    assert!(w.item_action(U, slot, packets::item_action::EQUIP));
    w
}
fn slot(w: &WorldState, id: u16) -> u8 {
    w.players[U]
        .inventory
        .iter()
        .position(|s| s.id == id && s.amount > 0)
        .unwrap() as u8
}
fn talk(w: &mut WorldState, id: u16) -> u16 {
    let n = w.npcs.iter().find(|n| n.npc_id == id && n.alive()).unwrap();
    let (index, pos) = (n.index, n.position);
    w.players.get_mut(U).unwrap().position = Position {
        x: pos.x - 1,
        ..pos
    };
    assert!(w.talk_to(U, index));
    index
}
fn handin(w: &mut WorldState) {
    talk(w, 3670);
    w.dialogue_choice(U, 0);
}
fn object(w: &mut WorldState) {
    let (_, pos) = sites(true).next().unwrap();
    w.players.get_mut(U).unwrap().position = Position {
        x: pos.x - 1,
        ..pos
    };
    assert!(w.object_action(U, pos.x, pos.y));
}
fn boiler(w: &mut WorldState, choice: u8) {
    object(w);
    w.dialogue_choice(U, choice);
}
fn relog(w: &mut WorldState) {
    w.logout_player(U).unwrap();
    w.login_player(U, "pw").unwrap();
}
fn mix(w: &mut WorldState, a: u16, b: u16) {
    assert!(w.use_item_on_item(U, slot(w, a), slot(w, b)));
}
fn buy(w: &mut WorldState, npc: u16, id: u16) {
    let index = talk(w, npc);
    assert!(w.shop_action(U, index, id, 1, true));
}
fn start(w: &mut WorldState) {
    handin(w);
    assert_eq!(w.players[U].stage(q::ID), 1);
}
fn supplies(w: &mut WorldState) {
    buy(w, 520, 1931);
    buy(w, 520, 590);
    for _ in 0..8 {
        buy(w, 3671, 7810);
    }
}
fn kill(w: &mut WorldState, id: u16) -> Position {
    let n = w.npcs.iter().find(|n| n.npc_id == id && n.alive()).unwrap();
    let (idx, pos) = (n.index, n.position);
    let p = w.players.get_mut(U).unwrap();
    p.position = Position {
        x: pos.x - 1,
        ..pos
    };
    p.current_hp = 99;

    assert!(w.attack_npc(U, idx));
    for _ in 0..400 {
        w.tick_count += 1;
        w.tick_players();
        w.tick_combat();
        // Production prepares the persistent impact FIFO after combat each tick.
        // A killed life cannot respawn until its final frame has been prepared.
        w.prepare_npc_impacts();
        if w.npcs.iter().find(|n| n.index == idx).unwrap().hp <= 0 {
            return pos;
        }
    }
    panic!("normal monster {id} survived");
}
fn collect(w: &mut WorldState, i: usize) {
    let b = q::BONES[i];
    for _ in 0..128 {
        let pos = kill(w, q::MONSTERS[i].id);
        if w.pickup_item(U, pos.x, pos.y, b.raw) {
            assert_eq!(w.players[U].inventory_count(b.raw), 1);
            return;
        }
        // Respawn normal enemies through their production respawn path.
        for _ in 0..17 {
            w.tick_count += 1;
            w.tick_npcs();
        }
    }
    panic!("one-in-four source roll never yielded {}", b.name);
}
fn cook(w: &mut WorldState, i: usize) {
    let b = q::BONES[i];
    mix(w, 7810, 1931);
    mix(w, b.raw, 7811);
    boiler(w, 0);
    boiler(w, 0);
    boiler(w, 0);
    assert_eq!(w.players[U].rag_and_bone_man.pot, Some(i as u8));
    for _ in 0..23 {
        w.tick_count += 1;
        w.rag_tick();
    }
    boiler(w, 0);
    assert_eq!(w.players[U].inventory_count(b.clean()), 1);
}
#[test]
fn rag_bones_public_route_eight_independent_normal_kills_boiling_relog_rewards_once() {
    route(1);
    route(3);
}
fn route(rate: u32) {
    let mut w = world();
    w.props.xp_rates_enabled = true;
    w.props.default_xp_rate = f64::from(rate);
    supplies(&mut w);
    // An unstarted player cannot operate the boiler or receive quest drops.
    object(&mut w);
    assert!(w.players[U].dialogue.is_none());
    for _ in 0..20 {
        w.rag_defeat(U, 100, tile(2567, 3440));
    }
    assert!(w.players[U].rag_trial.drops.is_empty());
    start(&mut w);
    let before = w.players[U].skills.xp;
    let qp = w.players[U].quest_points;
    // Reverse source order disproves the old ordered-kill progression.
    for i in (0..8).rev() {
        collect(&mut w, i);
        relog(&mut w);
        assert_eq!(w.players[U].inventory_count(q::BONES[i].raw), 1);
        cook(&mut w, i);
        relog(&mut w);
        handin(&mut w);
        assert_ne!(w.players[U].rag_and_bone_man.submitted & (1 << i), 0);
        relog(&mut w);
        assert_ne!(w.players[U].rag_and_bone_man.submitted & (1 << i), 0);
    }
    assert_eq!(w.players[U].stage(q::ID), 100);
    assert_eq!(w.players[U].rag_and_bone_man.submitted, 255);
    assert_eq!(w.players[U].quest_points, qp + 2);
    for s in [packets::skill_id::COOKING, packets::skill_id::PRAYER] {
        assert_eq!(w.players[U].skills.xp[s], before[s] + 500 * rate);
    }
    let earned = (w.players[U].quest_points, w.players[U].skills.xp);
    w.dialogue_choice(U, 0);
    handin(&mut w);
    relog(&mut w);
    handin(&mut w);
    assert_eq!((w.players[U].quest_points, w.players[U].skills.xp), earned);
}
#[test]
fn rag_bones_loaded_boiler_relog_timer_full_pack_and_no_premature_remove() {
    let mut w = world();
    supplies(&mut w);
    start(&mut w);
    collect(&mut w, 4);
    mix(&mut w, 7810, 1931);
    mix(&mut w, q::BONES[4].raw, 7811);
    boiler(&mut w, 0);
    boiler(&mut w, 0);
    relog(&mut w);
    assert_eq!(w.players[U].rag_and_bone_man.pot, Some(4));
    // Removing the unlit pot returns the exact vinegar specimen and keeps logs.
    boiler(&mut w, 1);
    assert_eq!(w.players[U].inventory_count(q::BONES[4].wet()), 1);
    boiler(&mut w, 0);
    boiler(&mut w, 0);
    for _ in 0..5 {
        w.rag_tick();
    }
    let remain = w.players[U].rag_and_bone_man.remaining;
    assert_eq!(remain, 18);
    relog(&mut w);
    assert_eq!(w.players[U].rag_and_bone_man.remaining, remain);
    object(&mut w);
    assert!(w.players[U].dialogue.is_none());
    for _ in 0..remain {
        w.rag_tick();
    }
    relog(&mut w);
    while w.players[U].inventory.len() < 27 {
        w.players.get_mut(U).unwrap().add_item(1965, 1);
    }
    let before = w.players[U].inventory.clone();
    boiler(&mut w, 0);
    assert_eq!(w.players[U].inventory, before);
    assert!(w.players[U].rag_and_bone_man.ready);
    // Need two free slots for the polished bone and its returned pot.
    w.players.get_mut(U).unwrap().inventory.pop();
    boiler(&mut w, 0);
    assert_eq!(w.players[U].inventory_count(q::BONES[4].clean()), 1);
    assert_eq!(w.players[U].inventory_count(1931), 1);
    assert!(!w.players[U].rag_and_bone_man.logs);
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].inventory_count(q::BONES[4].clean()), 1);
}
#[test]
fn rag_bones_owner_pickup_full_pack_stale_menu_movement_death_and_generation() {
    let mut w = world();
    supplies(&mut w);
    start(&mut w);
    collect(&mut w, 0);
    let raw = q::BONES[0].raw;
    let pos = w.players[U].position;
    let rawslot = slot(&w, raw);
    assert!(w.item_action(U, rawslot, packets::item_action::DROP));
    w.login_player("boneother", "pw").unwrap();
    w.players.get_mut("boneother").unwrap().position = pos;
    assert!(!w.pickup_item("boneother", pos.x, pos.y, raw));
    while w.players[U].inventory.len() < 28 {
        w.players.get_mut(U).unwrap().add_item(1965, 1);
    }
    assert!(!w.pickup_item(U, pos.x, pos.y, raw));
    assert_eq!(w.players[U].rag_trial.drops.len(), 1);
    w.players.get_mut(U).unwrap().inventory.pop();
    assert!(w.pickup_item(U, pos.x, pos.y, raw));
    assert!(!w.pickup_item(U, pos.x, pos.y, raw));
    w.players
        .get_mut(U)
        .unwrap()
        .inventory
        .retain(|s| s.id != 1965);
    cook(&mut w, 0);
    for mode in 0..4 {
        let idx = talk(&mut w, 3670);
        let before = w.players[U].rag_and_bone_man.clone();
        if mode == 0 {
            w.players.get_mut(U).unwrap().position.x += 1;
        }
        if mode == 1 {
            w.players.get_mut(U).unwrap().current_hp = 0;
        }
        if mode == 2 {
            *w.npc_generations.entry(idx).or_default() += 1;
        }
        if mode == 3 {
            w.players.get_mut(U).unwrap().quests.insert(q::ID, 2);
        }
        w.dialogue_choice(U, 0);
        assert_eq!(w.players[U].rag_and_bone_man, before);
        w.players.get_mut(U).unwrap().current_hp = 99;
    }
}
#[test]
fn rag_bones_legacy_migration_preserves_rewards_and_resets_unproven_stages() {
    for complete in [false, true] {
        let mut s = PlayerSave::default();
        s.quests.push((q::ID, if complete { 100 } else { 9 }));
        s.quest_points = 17;
        s.xp[7] = 1234;
        let items = s.inventory.clone();
        Player::migrate_rag_bones(&mut s);
        assert_eq!(
            (s.quest_points, s.xp[7], s.inventory.clone()),
            (17, 1234, items)
        );
        assert_eq!(
            s.quests.iter().find(|x| x.0 == q::ID).map(|x| x.1),
            if complete { Some(100) } else { None }
        );
        let once = s.clone();
        Player::migrate_rag_bones(&mut s);
        assert_eq!(s.rag_and_bone_man, once.rag_and_bone_man);
    }
}

#[test]
fn rag_bones_transactions_overflow_and_failed_recipe_leave_inputs_untouched() {
    let mut w = world();
    w.players.get_mut(U).unwrap().inventory = vec![
        ItemStack {
            id: 7810,
            amount: 2,
        },
        ItemStack {
            id: 1931,
            amount: 2,
        },
    ];
    while w.players[U].inventory.len() < 28 {
        w.players.get_mut(U).unwrap().add_item(1965, 1);
    }
    let before = w.players[U].inventory.clone();
    assert!(w.use_item_on_item(U, 0, 1));
    assert_eq!(w.players[U].inventory, before);
    w.players.get_mut(U).unwrap().inventory = vec![
        ItemStack {
            id: 995,
            amount: u32::MAX,
        },
        ItemStack {
            id: 1511,
            amount: 1,
        },
    ];
    let before = w.players[U].inventory.clone();
    assert!(!w.rag_exchange(U, &[(1511, 1)], &[(995, 1)]));
    assert_eq!(w.players[U].inventory, before);
    assert!(!w.use_item_on_item(U, 0, 0));
}
#[test]
fn rag_bones_death_loot_remains_owned() {
    let mut w = world();
    supplies(&mut w);
    start(&mut w);
    collect(&mut w, 0);
    cook(&mut w, 0);
    let id = q::BONES[0].clean();
    let old = w.players[U].position;
    // Guarantee the three protected slots have greater source value than the quest bone.
    let p = w.players.get_mut(U).unwrap();
    p.inventory.retain(|s| s.id == id);
    for _ in 0..4 {
        p.add_item(1931, 1);
    }
    w.kill_player(U);
    assert_eq!(w.players[U].inventory_count(id), 0);
    w.login_player("bonespy", "pw").unwrap();
    w.players.get_mut("bonespy").unwrap().position = old;
    assert!(!w.pickup_item("bonespy", old.x, old.y, id));
    w.players.get_mut(U).unwrap().position = old;
    assert!(w.pickup_item(U, old.x, old.y, id));
    assert_eq!(w.players[U].inventory_count(id), 1);
}

#[test]
fn rag_bones_monsters_keep_population_and_source_objective_spawns() {
    let w = world();
    for m in q::MONSTERS {
        assert!(w
            .npcs
            .iter()
            .any(|n| n.npc_id == m.id && n.spawn == tile(m.x, m.y)));
        for source in crate::npcdata::spawns().iter().filter(|n| n.npc_id == m.id) {
            assert!(w
                .npcs
                .iter()
                .any(|n| n.npc_id == m.id && n.spawn == source.position));
        }
    }
    assert_eq!(crate::npcdata::stats(106).unwrap().max_hp, 25);
    assert_eq!(crate::npcdata::stats(5168).unwrap().max_hp, 8);
    assert!(!sites(false).any(|(id, _)| q::BONES.iter().any(|b| b.npcs.contains(&id))));
}
