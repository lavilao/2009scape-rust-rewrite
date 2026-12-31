use super::*;
use rs2009_db::saves::{ItemStack, PlayerSave};
const U: &str = "priestquest";
fn world() -> WorldState {
    let mut w = WorldState::new(Default::default(), rs2009_db::Db::open_in_memory().unwrap());
    w.props.xp_rates_enabled = false;
    w.props.default_xp_rate = 1.0;
    w.login_player(U, "pw").unwrap();
    let p = w.players.get_mut(U).unwrap();
    p.inventory.clear();
    p.skills = crate::skills::SkillSet::from_xp([14_000_000; 24]);
    p.current_hp = 99;
    w
}
fn give(w: &mut WorldState, id: u16, n: u32) {
    for _ in 0..n {
        assert!(w.players.get_mut(U).unwrap().add_item(id, 1));
    }
}
fn talk(w: &mut WorldState, id: u16, choice: u8) {
    let n = w.npcs.iter().find(|n| n.npc_id == id && n.alive()).unwrap();
    let (index, pos) = (n.index, n.position);
    w.players.get_mut(U).unwrap().position = Position {
        x: pos.x - 1,
        ..pos
    };
    assert!(w.talk_to(U, index));
    w.dialogue_choice(U, choice);
}
fn object(w: &mut WorldState, id: u16, plane: u8) {
    let (s, _) = q::OBJECTS
        .iter()
        .find(|(s, z)| s.id == id && *z == plane)
        .unwrap();
    w.players.get_mut(U).unwrap().position = Position {
        x: s.x - 1,
        y: s.y,
        plane,
    };
    assert!(w.object_action(U, s.x, s.y), "object {id} plane {plane}");
}
fn relog(w: &mut WorldState) {
    w.logout_player(U).unwrap();
    w.login_player(U, "pw").unwrap();
}
fn kill(w: &mut WorldState, id: u16, moved: bool) -> Position {
    let n = w
        .npcs
        .iter_mut()
        .find(|n| n.npc_id == id && n.alive())
        .unwrap();
    if moved {
        n.position.x += 1;
    }
    n.hp = 1;
    let (index, pos) = (n.index, n.position);
    let p = w.players.get_mut(U).unwrap();
    p.position = Position {
        x: pos.x - 1,
        ..pos
    };
    p.combat_cooldown = 0;
    assert!(w.attack_npc(U, index), "attack {id}");
    for _ in 0..200 {
        w.tick_count += 1;
        w.tick_players();
        w.tick_combat();
        if !w.npcs.iter().find(|n| n.index == index).unwrap().alive() {
            return pos;
        }
    }
    panic!("NPC {id} did not die");
}
fn fill(w: &mut WorldState) {
    while w.players[U].inventory.len() < 28 {
        give(w, 1965, 1);
    }
}

#[test]
fn priest_in_peril_public_original_route_combat_items_essence_relog_and_exactly_once_rewards() {
    let mut w = world();
    talk(&mut w, 648, 1);
    assert_eq!(w.players[U].stage(q::ID), 0);
    talk(&mut w, 648, 0);
    assert_eq!(w.players[U].stage(q::ID), 10);
    object(&mut w, 30571, 0);
    assert_eq!(w.players[U].position, tile(3405, 9906));
    let guardian = w.npcs.iter().find(|n| n.npc_id == 7711).unwrap().index;
    w.players.get_mut(U).unwrap().position = tile(3404, 9902);
    assert!(!w.attack_npc(U, guardian));
    object(&mut w, 30575, 0);
    assert_eq!(w.players[U].position, tile(3405, 3506));
    object(&mut w, 30707, 0);
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].stage(q::ID), 11);
    relog(&mut w);
    assert_eq!(w.players[U].stage(q::ID), 11);
    object(&mut w, 30571, 0);
    kill(&mut w, 7711, true);
    assert_eq!(w.players[U].stage(q::ID), 12);
    talk(&mut w, 648, 0);
    assert_eq!(w.players[U].stage(q::ID), 13);
    object(&mut w, 30707, 0);
    assert_eq!(w.players[U].position, tile(3407, 3488));
    object(&mut w, 61605, 0);
    assert_eq!(w.players[U].position.plane, 1);
    object(&mut w, 61605, 1);
    assert_eq!(w.players[U].position.plane, 2);
    talk(&mut w, 7690, 0);
    assert_eq!(w.players[U].stage(q::ID), 14);
    object(&mut w, 61606, 2);
    assert_eq!(w.players[U].position.plane, 1);
    object(&mut w, 61606, 1);
    assert_eq!(w.players[U].position.plane, 0);
    let drop = kill(&mut w, 1046, true);
    assert!(w
        .ground_items
        .iter()
        .any(|i| i.item_id == 2944 && i.position == drop));
    w.players.get_mut(U).unwrap().position = drop;
    assert!(w.pickup_item(U, drop.x, drop.y, 2944));
    assert_eq!(w.players[U].count_item(2944), 1);
    object(&mut w, 30571, 0);
    object(&mut w, 3444, 0);
    assert_eq!(w.players[U].position, tile(3405, 9897));
    object(&mut w, 3499, 0);
    assert_eq!(w.players[U].count_item(2944), 0);
    assert_eq!(w.players[U].count_item(2945), 1);
    relog(&mut w);
    assert!(w.players[U].priest_in_peril.key_taken);
    object(&mut w, 3463, 2);
    assert_eq!(w.players[U].stage(q::ID), 15);
    assert_eq!(w.players[U].count_item(2945), 0);
    give(&mut w, 1925, 1);
    object(&mut w, 3485, 0);
    assert_eq!(w.players[U].count_item(2953), 1);
    talk(&mut w, 7690, 0);
    assert_eq!(w.players[U].count_item(2953), 0);
    assert_eq!(w.players[U].count_item(2954), 1);
    object(&mut w, 30728, 2);
    assert_eq!(w.players[U].stage(q::ID), 16);
    assert_eq!(w.players[U].count_item(1925), 1);
    talk(&mut w, 7690, 0);
    assert_eq!(w.players[U].stage(q::ID), 17);
    object(&mut w, 3445, 0);
    talk(&mut w, 7707, 0);
    assert_eq!(w.players[U].stage(q::ID), 18);
    assert_eq!(w.players[U].priest_in_peril.essence_remaining, 50);
    w.players.get_mut(U).unwrap().inventory.clear();
    give(&mut w, 1436, 28);
    assert!(!w.players.get_mut(U).unwrap().add_item(1436, 1));
    assert_eq!(w.players[U].inventory.len(), 28);
    talk(&mut w, 7707, 0);
    assert_eq!(w.players[U].priest_in_peril.essence_remaining, 22);
    relog(&mut w);
    assert_eq!(w.players[U].priest_in_peril.essence_remaining, 22);
    give(&mut w, 1436, 9);
    give(&mut w, 7936, 15);
    talk(&mut w, 7707, 0);
    assert_eq!(w.players[U].priest_in_peril.essence_remaining, 13);
    assert_eq!(w.players[U].count_item(7936), 15);
    let qp = w.players[U].quest_points;
    let xp = w.players[U].skills.xp[packets::skill_id::PRAYER];
    talk(&mut w, 7707, 0);
    assert_eq!(w.players[U].stage(q::ID), 100);
    assert_eq!(w.players[U].count_item(7936), 2, "excess is not consumed");
    assert_eq!(w.players[U].count_item(2952), 1);
    assert_eq!(w.players[U].quest_points, qp + 1);
    assert_eq!(w.players[U].skills.xp[packets::skill_id::PRAYER], xp + 1406);
    w.dialogue_choice(U, 0);
    relog(&mut w);
    talk(&mut w, 7707, 0);
    assert_eq!(w.players[U].quest_points, qp + 1);
    assert_eq!(w.players[U].skills.xp[packets::skill_id::PRAYER], xp + 1406);
    assert_eq!(w.players[U].count_item(2952), 1);
    object(&mut w, 3443, 0);
    assert_eq!(w.players[U].position, tile(3425, 3485));
    object(&mut w, 30573, 0);
    assert_eq!(w.players[U].position, tile(3440, 9887));
}

#[test]
fn priest_in_peril_no_condensed_bypass_wrong_keys_water_and_missing_requirements() {
    let mut w = world();
    give(&mut w, 2944, 1);
    give(&mut w, 2945, 1);
    give(&mut w, 2954, 1);
    for stage in [0, 10, 11, 12, 13] {
        w.priest_stage(U, stage);
        object(&mut w, 3463, 2);
        object(&mut w, 30728, 2);
        object(&mut w, 3499, 0);
        assert_eq!(w.players[U].stage(q::ID), stage);
    }
    w.priest_stage(U, 14);
    w.players
        .get_mut(U)
        .unwrap()
        .inventory
        .retain(|s| s.id != 2945);
    object(&mut w, 3463, 2);
    assert_eq!(w.players[U].stage(q::ID), 14, "golden key cannot open cell");
    assert_eq!(w.players[U].count_item(2944), 1);
    object(&mut w, 3499, 0);
    assert_eq!(w.players[U].count_item(2945), 1);
    object(&mut w, 3463, 2);
    w.players.get_mut(U).unwrap().inventory.clear();
    give(&mut w, 1929, 1); // Ordinary water is not Salve water.
    talk(&mut w, 7690, 0);
    assert_eq!(w.players[U].count_item(2954), 0);
    object(&mut w, 30728, 2);
    assert_eq!(w.players[U].stage(q::ID), 15);
    give(&mut w, 1925, 1);
    object(&mut w, 3485, 0);
    object(&mut w, 30728, 2);
    assert_eq!(
        w.players[U].count_item(2953),
        1,
        "unblessed water is not consumed"
    );
    assert_eq!(w.players[U].stage(q::ID), 15);
    talk(&mut w, 7690, 0);
    object(&mut w, 30728, 2);
    assert_eq!(w.players[U].stage(q::ID), 16);
    object(&mut w, 3443, 0);
    assert_ne!(w.players[U].position, tile(3425, 3485));
}

#[test]
fn priest_in_peril_monument_substitutions_once_atomic_fullpack_and_bank_key_recovery() {
    let mut w = world();
    w.priest_stage(U, 14);
    for (id, ordinary, golden) in [
        (3493, 590, 2946),
        (3494, 36, 2947),
        (3495, 1931, 2948),
        (3496, 2347, 2949),
        (3497, 314, 2950),
        (3498, 1733, 2951),
    ] {
        object(&mut w, id, 0);
        assert_eq!(w.players[U].count_item(golden), 0);
        give(&mut w, ordinary, 1);
        object(&mut w, id, 0);
        assert_eq!(w.players[U].count_item(golden), 1);
        give(&mut w, ordinary, 1);
        object(&mut w, id, 0);
        assert_eq!(w.players[U].count_item(golden), 1);
        assert_eq!(w.players[U].count_item(ordinary), 1);
    }
    relog(&mut w);
    assert_eq!(w.players[U].priest_in_peril.monuments, 63);
    w.players.get_mut(U).unwrap().inventory.clear();
    give(&mut w, 2944, 1);
    fill(&mut w);
    object(&mut w, 3499, 0);
    assert_eq!(w.players[U].inventory.len(), 28);
    assert_eq!(w.players[U].count_item(2945), 1);
    let p = w.players.get_mut(U).unwrap();
    p.inventory.retain(|s| s.id != 2945);
    p.bank.push(ItemStack {
        id: 2945,
        amount: 1,
    });
    p.inventory.retain(|s| s.id != 1965);
    give(&mut w, 2944, 1);
    object(&mut w, 3499, 0);
    assert_eq!(
        w.players[U].count_item(2944),
        1,
        "banked key blocks replacement"
    );
    assert_eq!(w.players[U].count_item(2945), 0);
    w.players.get_mut(U).unwrap().bank.clear();
    object(&mut w, 3499, 0);
    assert_eq!(
        w.players[U].count_item(2945),
        1,
        "lost key can be recovered"
    );
    w.players.get_mut(U).unwrap().inventory.clear();
    // A stacked feather keeps its inventory slot; the failed exchange rolls back.
    w.players.get_mut(U).unwrap().priest_in_peril.monuments &= !(1 << 4);
    give(&mut w, 314, 2);
    fill(&mut w);
    object(&mut w, 3497, 0);
    assert_eq!(w.players[U].count_item(314), 2);
    assert_eq!(w.players[U].priest_in_peril.monuments & (1 << 4), 0);
}

#[test]
fn priest_in_peril_essence_inventory_only_types_partial_fullpack_and_no_replay() {
    let mut w = world();
    w.priest_stage(U, 18);
    w.players.get_mut(U).unwrap().bank.push(ItemStack {
        id: 1436,
        amount: 50,
    });
    give(&mut w, 1437, 1); // noted essence is not accepted
    talk(&mut w, 7707, 0);
    assert_eq!(w.players[U].priest_in_peril.essence_remaining, 50);
    w.players.get_mut(U).unwrap().inventory.clear();
    give(&mut w, 7936, 1);
    fill(&mut w);
    talk(&mut w, 7707, 0);
    assert_eq!(w.players[U].priest_in_peril.essence_remaining, 49);
    assert_eq!(w.players[U].count_item(7936), 0);
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].priest_in_peril.essence_remaining, 49);
    let p = w.players.get_mut(U).unwrap();
    p.inventory.clear();
    p.priest_in_peril.essence_remaining = 1;
    give(&mut w, 1436, 1);
    fill(&mut w);
    talk(&mut w, 7707, 0);
    assert_eq!(w.players[U].stage(q::ID), 100);
    assert_eq!(
        w.players[U].inventory.len(),
        28,
        "last essence slot becomes Wolfbane"
    );
    assert_eq!(w.players[U].count_item(2952), 1);
    assert_eq!(
        w.players[U]
            .bank
            .iter()
            .find(|s| s.id == 1436)
            .unwrap()
            .amount,
        50
    );
}

#[test]
fn priest_in_peril_dialogue_revalidates_range_plane_stage_death_and_npc_generation() {
    let mut w = world();
    for mode in 0..6 {
        w.priest_stage(U, 0);
        let n = w.npcs.iter().find(|n| n.npc_id == 648).unwrap();
        let (index, pos) = (n.index, n.position);
        w.players.get_mut(U).unwrap().position = Position {
            x: pos.x - 1,
            ..pos
        };
        w.talk_to(U, index);
        match mode {
            0 => w.players.get_mut(U).unwrap().position.x += 30,
            1 => w.players.get_mut(U).unwrap().position.plane = 1,
            2 => {
                w.players.get_mut(U).unwrap().quests.insert(q::ID, 13);
            }
            3 => {
                w.npcs
                    .iter_mut()
                    .find(|n| n.index == index)
                    .unwrap()
                    .respawn_at = Some(w.tick_count + 10)
            }
            4 => {
                *w.npc_generations.entry(index).or_default() += 1;
            }
            _ => w.players.get_mut(U).unwrap().tutorial_step = Some(1),
        }
        w.dialogue_choice(U, 0);
        assert_eq!(w.players[U].stage(q::ID), if mode == 2 { 13 } else { 0 });
        w.players.get_mut(U).unwrap().tutorial_step = None;
        w.npcs
            .iter_mut()
            .find(|n| n.index == index)
            .unwrap()
            .respawn_at = None;
    }
    w.priest_stage(U, 10);
    object(&mut w, 30707, 0);
    w.players.get_mut(U).unwrap().position.plane = 1;
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].stage(q::ID), 10);
    object(&mut w, 30707, 0);
    w.dialogue_choice(U, 0);
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].stage(q::ID), 11);
    let inventory = w.players[U].inventory.clone();
    assert!(w.priest_object(U, 3499, tile(3436, 9899)));
    assert_eq!(
        w.players[U].inventory, inventory,
        "distant object cannot consume items"
    );
    w.priest_stage(U, 0);
    w.players.get_mut(U).unwrap().quests.insert(35, 7);
    talk(&mut w, 648, 0);
    assert_eq!(
        w.players[U].stage(35),
        8,
        "Roald retains the active garden conversation"
    );
    assert_eq!(w.players[U].stage(q::ID), 0);
}

#[test]
fn priest_in_peril_guardian_stage_plane_and_swing_checks() {
    let mut w = world();
    let index = w.npcs.iter().find(|n| n.npc_id == 7711).unwrap().index;
    for stage in [0, 10, 12, 13, 14, 15, 16, 17, 18, 100] {
        w.priest_stage(U, stage);
        w.players.get_mut(U).unwrap().position = tile(3404, 9902);
        assert!(!w.attack_npc(U, index), "stage {stage}");
    }
    w.priest_stage(U, 11);
    w.players.get_mut(U).unwrap().position = tile(3404, 9902);
    assert!(w.attack_npc(U, index));
    let before = w.npcs.iter().find(|n| n.index == index).unwrap().hp;
    w.priest_stage(U, 13);
    w.tick_count += 20;
    w.tick_combat();
    assert_eq!(w.npcs.iter().find(|n| n.index == index).unwrap().hp, before);
    w.priest_stage(U, 11);
    w.players.get_mut(U).unwrap().position.plane = 1;
    assert!(!w.attack_npc(U, index));
    let n = w.npcs.iter().find(|n| n.index == index).unwrap();
    assert!(!guardian_attack_allowed(&w.players[U], n.position));
    // A projectile accepted in stage 11 must not land after the caster's
    // stage, plane or distance becomes invalid. A valid impact still lands.
    let spell = rs2009_protocol::magic::SPELLS
        .iter()
        .find(|s| s.name == "Wind Strike")
        .copied()
        .unwrap();
    for mode in 0..4 {
        w.priest_stage(U, if mode == 0 { 13 } else { 11 });
        let p = w.players.get_mut(U).unwrap();
        p.position = Position {
            x: if mode == 2 { 3440 } else { 3404 },
            y: 9902,
            plane: if mode == 1 { 1 } else { 0 },
        };
        p.combat_target = None;
        let hp = w.npcs.iter().find(|n| n.index == index).unwrap().hp;
        w.spell_hits.push(crate::world::magic::PendingHit {
            caster: U.into(),
            caster_uid: w.players[U].uid,
            target: index,
            generation: w.npc_generations.get(&index).copied().unwrap_or(0),
            spell,
            damage: 1,
            at: w.tick_count,
        });
        w.tick_combat();
        assert_eq!(
            w.npcs.iter().find(|n| n.index == index).unwrap().hp,
            hp - if mode == 3 { 1 } else { 0 }
        );
    }
}

#[test]
fn priest_in_peril_migration_resets_incomplete_once_preserves_completed_and_source_batches() {
    let save = PlayerSave::default();
    for stage in [1, 8, 10, 18, 100] {
        let mut old = save.clone();
        old.quests.push((q::ID, stage));
        old.quest_points = 42;
        let p = Player::from_save(
            1,
            U,
            rs2009_db::accounts::Rights::Player,
            rs2009_db::accounts::IronManMode::None,
            &old,
            0,
        );
        assert_eq!(p.stage(q::ID), if stage == 100 { 100 } else { 0 });
        assert_eq!(p.quest_points, 42);
        assert!(p.priest_in_peril.source_stages);
    }
    let mut w = world();
    w.priest_stage(U, 18);
    w.players
        .get_mut(U)
        .unwrap()
        .priest_in_peril
        .essence_remaining = 23;
    relog(&mut w);
    assert_eq!(w.players[U].stage(q::ID), 18);
    assert_eq!(w.players[U].priest_in_peril.essence_remaining, 23);
    let mut save = w.players[U].to_save();
    save.quests.retain(|&(id, _)| id != q::ID);
    save.quests.push((q::ID, 9));
    let p = Player::from_save(
        1,
        U,
        rs2009_db::accounts::Rights::Player,
        rs2009_db::accounts::IronManMode::None,
        &save,
        0,
    );
    assert_eq!(p.stage(q::ID), 0, "invalid source stage is rejected");
}
