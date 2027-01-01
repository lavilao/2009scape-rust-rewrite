use super::*;
use rs2009_db::saves::{ItemStack, PlayerSave};
const U: &str = "zarosquest";
fn world() -> WorldState {
    let mut w = WorldState::new(Default::default(), rs2009_db::Db::open_in_memory().unwrap());
    w.login_player(U, "pw").unwrap();
    let p = w.players.get_mut(U).unwrap();
    p.inventory.clear();
    p.equipment.clear();
    p.quests.remove(&212);
    p.skills = crate::skills::SkillSet::from_xp([14_000_000; 24]);
    p.current_hp = 99;
    wear(&mut w, 4657);
    wear(&mut w, 552);
    w
}
fn wear(w: &mut WorldState, id: u16) {
    let p = w.players.get_mut(U).unwrap();
    if p.inventory_count(id) == 0 {
        assert!(p.add_item(id, 1));
    }
    let slot = p.inventory.iter().position(|s| s.id == id).unwrap() as u8;
    assert!(
        w.item_action(U, slot, packets::item_action::EQUIP),
        "equip {id}"
    );
}
fn actor(w: &mut WorldState, id: u16) -> u16 {
    let n = w.npcs.iter().find(|n| n.npc_id == id && n.alive()).unwrap();
    let (index, pos) = (n.index, n.position);
    w.players.get_mut(U).unwrap().position = Position {
        x: pos.x - 1,
        ..pos
    };
    index
}
fn talk(w: &mut WorldState, id: u16, choice: u8) {
    let index = actor(w, id);
    assert!(w.talk_to(U, index));
    w.dialogue_choice(U, choice);
}
fn relog(w: &mut WorldState) {
    w.logout_player(U).unwrap();
    w.login_player(U, "pw").unwrap();
}
fn mask(w: &WorldState) -> u8 {
    w.players[U].curse_of_zaros.spoken
}
fn stage(w: &WorldState) -> u8 {
    w.players[U].stage(q::ID)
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
#[test]
fn curse_of_zaros_public_all_three_paths_individual_clothing_relogs_and_once_rewards() {
    for path in 1..=3 {
        let mut w = world();
        let xp = w.players[U].skills.xp;
        let qp = w.players[U].quest_points;
        talk(&mut w, 2381, 1);
        assert_eq!(mask(&w), 0);
        assert_eq!(w.players[U].curse_of_zaros.path, 0);
        talk(&mut w, 2381, 0);
        assert!((1..=3).contains(&w.players[U].curse_of_zaros.path));
        assert_eq!(w.players[U].inventory_count(6107), 1);
        assert_eq!(
            w.players[U].inventory.len(),
            1,
            "each ghost rewards one item"
        );
        // Cover each random branch deterministically after exercising random assignment.
        w.players.get_mut(U).unwrap().curse_of_zaros.path = path;
        relog(&mut w);
        assert_eq!(w.players[U].curse_of_zaros.path, path);
        if path == 2 {
            talk(&mut w, 801, 0);
            object(&mut w, 62470);
            assert_eq!(w.players[U].position.plane, 1);
            object(&mut w, 62471);
        }
        for i in 1..6 {
            let id = q::actor_for(i, path).0.id;
            talk(&mut w, id, 0);
            assert_eq!(mask(&w), (1 << (i + 1)) - 1);
            assert_eq!(w.players[U].inventory_count(q::CLOTHING[i]), 1);
            relog(&mut w);
            talk(&mut w, id, 0);
            assert_eq!(w.players[U].inventory_count(q::CLOTHING[i]), 1);
        }
        assert_eq!(stage(&w), 100);
        assert_eq!(w.players[U].skills.xp, xp);
        assert_eq!(w.players[U].quest_points, qp);
        for id in q::CLOTHING {
            wear(&mut w, id);
        }
        let path_before = w.players[U].curse_of_zaros.path;
        talk(&mut w, 2381, 0);
        assert_eq!(w.players[U].curse_of_zaros.path, path_before);
        assert_eq!(
            w.players[U].inventory_count(6107),
            0,
            "worn clothing prevents replacement"
        );
        relog(&mut w);
        assert_eq!(stage(&w), 100);
        assert_eq!(mask(&w), 63);
    }
}
#[test]
fn curse_of_zaros_source_flags_allow_out_of_order_after_valdez_and_reject_other_paths() {
    let mut w = world();
    for id in [2382, 2388, 2391, 2385, 2394] {
        talk(&mut w, id, 0);
        assert_eq!(mask(&w), 0);
    }
    talk(&mut w, 2381, 0);
    let path = w.players[U].curse_of_zaros.path;
    let wrong = if path == 3 { 1 } else { path + 1 };
    for i in 1..6 {
        talk(&mut w, q::actor_for(i, wrong).0.id, 0);
        assert_eq!(mask(&w), 1);
    }
    talk(&mut w, q::actor_for(5, path).0.id, 0);
    assert_eq!(mask(&w), 33);
    assert_ne!(stage(&w), 100);
    relog(&mut w);
    assert_eq!(mask(&w), 33);
    assert_eq!(stage(&w), 1);
    for i in 1..5 {
        talk(&mut w, q::actor_for(i, path).0.id, 0);
    }
    assert_eq!(mask(&w), 63);
    assert_eq!(stage(&w), 100);
}
#[test]
fn curse_of_zaros_equipment_must_be_worn_at_both_click_and_reply() {
    for missing in [4657, 552] {
        let mut w = world();
        let p = w.players.get_mut(U).unwrap();
        p.equipment.retain(|s| s.id != missing);
        assert!(p.add_item(missing, 1));
        talk(&mut w, 2381, 0);
        assert_eq!(mask(&w), 0, "inventory is insufficient");
        wear(&mut w, missing);
        let index = actor(&mut w, 2381);
        assert!(w.talk_to(U, index));
        w.players
            .get_mut(U)
            .unwrap()
            .equipment
            .retain(|s| s.id != missing);
        w.dialogue_choice(U, 0);
        assert_eq!(mask(&w), 0);
        assert_eq!(w.players[U].inventory_count(6107), 0);
    }
    let mut w = world();
    w.players
        .get_mut(U)
        .unwrap()
        .equipment
        .retain(|s| s.id != 552);
    wear(&mut w, 4250);
    talk(&mut w, 2381, 0);
    assert_eq!(mask(&w), 1);
}
#[test]
fn curse_of_zaros_inventory_failure_is_atomic_and_does_not_assign_path() {
    let mut w = world();
    for _ in 0..28 {
        assert!(w.players.get_mut(U).unwrap().add_item(229, 1));
    }
    let before = w.players[U].inventory.clone();
    talk(&mut w, 2381, 0);
    assert_eq!(w.players[U].inventory, before);
    assert_eq!(mask(&w), 0);
    assert_eq!(w.players[U].curse_of_zaros.path, 0);
    w.players.get_mut(U).unwrap().inventory.pop();
    talk(&mut w, 2381, 0);
    assert_eq!(mask(&w), 1);
    let path = w.players[U].curse_of_zaros.path;
    talk(&mut w, q::actor_for(1, path).0.id, 0);
    assert_eq!(mask(&w), 1);
    assert_eq!(w.players[U].inventory_count(6110), 0);
    w.players.get_mut(U).unwrap().inventory.pop();
    talk(&mut w, q::actor_for(1, path).0.id, 0);
    assert_eq!(mask(&w), 3);
}
#[test]
fn curse_of_zaros_replacement_matches_source_inventory_equipment_but_not_bank_rule() {
    let mut w = world();
    talk(&mut w, 2381, 0);
    let path = w.players[U].curse_of_zaros.path;
    for i in 1..6 {
        talk(&mut w, q::actor_for(i, path).0.id, 0);
    }
    for i in 0..6 {
        let id = q::CLOTHING[i];
        let npc = q::actor_for(i, path).0.id;
        talk(&mut w, npc, 0);
        assert_eq!(w.players[U].inventory_count(id), 1);
        let p = w.players.get_mut(U).unwrap();
        p.inventory.retain(|s| s.id != id);
        p.bank.push(ItemStack { id, amount: 1 });
        talk(&mut w, npc, 0);
        assert_eq!(
            w.players[U].inventory_count(id),
            1,
            "bank deliberately does not block source replacement"
        );
        talk(&mut w, npc, 0);
        assert_eq!(w.players[U].inventory_count(id), 1);
        w.players
            .get_mut(U)
            .unwrap()
            .inventory
            .retain(|s| s.id != id);
        let index = actor(&mut w, npc);
        assert!(w.talk_to(U, index));
        let p = w.players.get_mut(U).unwrap();
        p.inventory.push(ItemStack { id, amount: 1 });
        w.dialogue_choice(U, 0);
        assert_eq!(
            w.players[U].inventory_count(id),
            1,
            "recheck ownership at acceptance"
        );
    }
    assert_eq!(stage(&w), 100);
    assert_eq!(w.players[U].curse_of_zaros.path, path);
}
#[test]
fn curse_of_zaros_stale_dead_moved_wrong_plane_actor_generation_and_invalid_choices() {
    for case in 0..9 {
        let mut w = world();
        let index = actor(&mut w, 2381);
        assert!(w.talk_to(U, index));
        match case {
            0 => w.players.get_mut(U).unwrap().position.x += 8,
            1 => w.players.get_mut(U).unwrap().position.plane = 1,
            2 => w.players.get_mut(U).unwrap().current_hp = 0,
            3 => {
                w.npcs
                    .iter_mut()
                    .find(|n| n.index == index)
                    .unwrap()
                    .respawn_at = Some(u64::MAX)
            }
            4 => w.npcs.iter_mut().find(|n| n.index == index).unwrap().npc_id = 2382,
            5 => {
                *w.npc_generations.entry(index).or_default() += 1;
            }
            6 => w.players.get_mut(U).unwrap().tutorial_step = Some(0),
            7 => w.players.get_mut(U).unwrap().dialogue = None,
            8 => w.players.get_mut(U).unwrap().curse_of_zaros.path = 3,
            _ => unreachable!(),
        }
        w.dialogue_choice(U, 0);
        assert_eq!(mask(&w), 0, "case {case}");
        assert_eq!(w.players[U].inventory_count(6107), 0);
    }
    let mut w = world();
    talk(&mut w, 2381, 255);
    assert_eq!(mask(&w), 0);
    let index = actor(&mut w, 2381);
    assert!(w.talk_to(U, index));
    w.dialogue_choice(U, 0);
    let count = w.players[U].inventory_count(6107);
    w.curse_reply(U, index, 0, 0);
    assert_eq!(w.players[U].inventory_count(6107), count);
}
#[test]
fn curse_of_zaros_relog_drops_pending_dialogue_and_preserves_native_flags() {
    let mut w = world();
    let index = actor(&mut w, 2381);
    assert!(w.talk_to(U, index));
    relog(&mut w);
    w.dialogue_choice(U, 0);
    assert_eq!(mask(&w), 0);
    assert!(w.players[U].curse_menu.is_none());
    talk(&mut w, 2381, 0);
    let saved = w.players[U].curse_of_zaros.clone();
    relog(&mut w);
    assert_eq!(w.players[U].curse_of_zaros, saved);
}
#[test]
fn curse_of_zaros_legacy_complete_is_preserved_partial_is_deliberately_reset_once() {
    use rs2009_db::accounts::{IronManMode, Rights};
    for old in [0, 1, 2, 3, 4, 5, 100] {
        let mut save = PlayerSave::default();
        save.quests = vec![(26, old)];
        save.quest_points = 42;
        save.inventory = vec![ItemStack {
            id: 6107,
            amount: 1,
        }];
        let p = Player::from_save(1, U, Rights::Player, IronManMode::None, &save, 0);
        assert_eq!(p.stage(26), if old == 100 { 100 } else { 0 });
        assert_eq!(p.curse_of_zaros.spoken, if old == 100 { 63 } else { 0 });
        assert_eq!(p.quest_points, 42);
        assert_eq!(p.inventory_count(6107), 1);
        assert!(p.curse_of_zaros.source_stages);
        let mut saved = save.clone();
        saved.curse_of_zaros = p.curse_of_zaros.clone();
        saved.quests = vec![(26, p.stage(26))];
        if old != 100 {
            saved.curse_of_zaros.path = 2;
            saved.curse_of_zaros.spoken = 5;
            saved.quests = vec![(26, 1)];
        }
        let again = Player::from_save(1, U, Rights::Player, IronManMode::None, &saved, 0);
        assert_eq!(again.curse_of_zaros, saved.curse_of_zaros);
    }
}
#[test]
fn curse_of_zaros_monastery_source_membership_and_native_floor_access() {
    let mut w = world();
    w.players.get_mut(U).unwrap().skills.xp[packets::skill_id::PRAYER] = 0;
    object(&mut w, 62470);
    assert_eq!(w.players[U].position.plane, 0);
    talk(&mut w, 801, 0);
    assert!(!w.players[U].curse_of_zaros.monastery_joined);
    w.players.get_mut(U).unwrap().skills.xp[packets::skill_id::PRAYER] =
        crate::skills::xp_for_level(31);
    talk(&mut w, 801, 0);
    assert!(w.players[U].curse_of_zaros.monastery_joined);
    relog(&mut w);
    object(&mut w, 62470);
    assert_eq!(w.players[U].position.plane, 1);
    object(&mut w, 62471);
    assert_eq!(w.players[U].position.plane, 0);
    for id in [62472, 62474] {
        object(&mut w, id);
        assert_eq!(w.players[U].position.plane, 1);
        object(&mut w, id + 1);
        assert_eq!(w.players[U].position.plane, 0);
    }
}
#[test]
fn curse_of_zaros_all_source_actor_sites_spawn_exactly_once_and_old_actors_removed() {
    let w = world();
    for (s, z) in q::ACTORS {
        let ns: Vec<_> = w.npcs.iter().filter(|n| n.npc_id == s.id).collect();
        assert_eq!(ns.len(), 1, "id {}", s.id);
        assert_eq!(
            ns[0].spawn,
            Position {
                x: s.x,
                y: s.y,
                plane: *z
            }
        );
    }
    assert!(!w.npcs.iter().any(|n| (61584..=61589).contains(&n.npc_id)));
}

#[test]
fn curse_of_zaros_trade_and_replaced_menu_invalidate_pending_reward() {
    let mut w = world();
    w.login_player("trader", "pw").unwrap();
    let index = actor(&mut w, 2381);
    let pos = w.players[U].position;
    w.players.get_mut("trader").unwrap().position = Position {
        x: pos.x,
        y: pos.y - 1,
        ..pos
    };
    assert!(w.talk_to(U, index));
    assert!(w.request_trade(U, "trader"));
    assert!(w.accept_trade_request("trader"));
    w.curse_reply(U, index, 0, 0);
    assert_eq!(mask(&w), 0);
    w.cancel_trade_for(U, "test");
    assert!(w.talk_to(U, index));
    talk(&mut w, 801, 1);
    w.curse_reply(U, index, 0, 0);
    assert_eq!(mask(&w), 0);
}

#[test]
fn curse_of_zaros_distant_stair_clicks_walk_then_climb_all_six_controls() {
    let mut w = world();
    w.players
        .get_mut(U)
        .unwrap()
        .curse_of_zaros
        .monastery_joined = true;
    let dir = std::env::temp_dir().join(format!("rs2009-curse-stairs-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main_file_cache.dat2"), []).unwrap();
    for (s, z) in q::OBJECTS {
        let from = Position {
            x: s.x - 3,
            y: s.y,
            plane: *z,
        };
        w.terrain = Some(crate::movement::TerrainMap::open_test_region(&dir, from));
        w.players.get_mut(U).unwrap().position = from;
        w.players.get_mut(U).unwrap().teleblock_ticks = 10;
        w.teleport_player_plane(U, s.x - 1, s.y, 1 - z, "spell");
        assert_eq!(
            w.players[U].position, from,
            "Tele Block must still reject spells"
        );
        assert!(w.object_action(U, s.x, s.y));
        assert_eq!(w.players[U].position, from, "premature teleport {}", s.id);
        assert!(
            !w.players[U].walk_path.is_empty(),
            "no approach for {}",
            s.id
        );
        for _ in 0..5 {
            w.step_tick();
        }
        assert_eq!(w.players[U].position.plane, 1 - z, "stairs {}", s.id);
        assert_eq!(w.players[U].position.x, s.x - 1);
        assert!(
            w.players[U].teleblock_ticks > 0,
            "physical stairs preserve the timer"
        );
    }
    std::fs::remove_dir_all(dir).unwrap();
}
