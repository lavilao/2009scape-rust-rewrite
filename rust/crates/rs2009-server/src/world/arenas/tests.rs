use super::*;
use crate::skills::{xp_for_level, SkillSet};
use rs2009_db::Db;
const USER: &str = "challenger";

fn world() -> WorldState {
    let mut w = WorldState::new(Default::default(), Db::open_in_memory().unwrap());
    w.login_player(USER, "pw").unwrap();
    let player = player(&mut w);
    player.inventory.clear();
    player.skills = SkillSet::from_xp([xp_for_level(85); crate::SKILL_COUNT]);
    player.current_hp = player.max_hp();
    w
}
fn player(w: &mut WorldState) -> &mut Player {
    w.players.get_mut(USER).unwrap()
}
fn relog(w: &mut WorldState) {
    assert!(w.logout_player(USER).unwrap());
    w.login_player(USER, "pw").unwrap();
}
fn click(w: &mut WorldState, id: u16) {
    let &(_, _, x, y) = site(id).unwrap();
    assert!(w.object_action(USER, x, y));
}
fn visit(w: &mut WorldState, id: u16) {
    let &(_, _, x, y) = site(id).unwrap();
    player(w).position = p(x, y + 1);
    click(w, id);
}
fn defeat(w: &mut WorldState, id: u16) {
    let index = player(w).encounter_index.unwrap();
    assert!(w.attack_npc(USER, index));
    let uid = player(w).uid;
    let n = w.npcs.iter_mut().find(|n| n.index == index).unwrap();
    assert_eq!(n.npc_id, id);
    // Finish with a deterministic poison tick, exercising the death/despawn route.
    n.hp = 1;
    n.poison_ticks = 1;
    n.poison_severity = 6;
    n.poison_owner = Some(uid);
    w.step_tick();
    assert!(player(w).encounter_index.is_none());
    assert!(!w.npcs.iter().any(|n| n.index == index));
}

#[test]
fn barrows_owned_fights_one_armour_per_run_and_no_lost_full_pack_reward() {
    let mut w = world();
    w.login_player("outsider", "pw").unwrap();
    click(&mut w, CRYPT);
    assert!(player(&mut w).encounter_index.is_none());
    visit(&mut w, CHEST);
    assert!(player(&mut w).inventory.is_empty());
    for (i, id) in BROTHERS.into_iter().enumerate() {
        let door = CRYPT + i as u16;
        visit(&mut w, door);
        visit(&mut w, door);
        if i == 2 {
            relog(&mut w);
        }
        let index = player(&mut w).encounter_index.unwrap();
        assert!(!w.attack_npc("outsider", index));
        assert_eq!(w.npcs.iter().filter(|n| n.npc_id == id).count(), 1);
        defeat(&mut w, id);
        visit(&mut w, door);
        assert!(player(&mut w).encounter_index.is_none());
        assert_eq!(player(&mut w).arenas.crypts.count_ones(), i as u32 + 1);
    }
    relog(&mut w);
    while player(&mut w).add_item(526, 1) {}
    visit(&mut w, CHEST);
    assert_eq!(player(&mut w).arenas.crypts, ALL_CRYPTS);
    player(&mut w).inventory.clear();
    visit(&mut w, CHEST);
    let loot = player(&mut w).inventory.clone();
    assert_eq!(loot.len(), 2);
    assert!(SETS.iter().any(|s| s[..3].contains(&loot[0].id)));
    assert_eq!(player(&mut w).arenas.crypts, 0);
    visit(&mut w, CHEST);
    assert_eq!(player(&mut w).inventory, loot);
    assert!(w.item_action(USER, 0, packets::item_action::EQUIP));
    assert!(player(&mut w)
        .equipment
        .iter()
        .any(|stack| stack.id == loot[0].id));
    visit(&mut w, CRYPT);
    assert!(player(&mut w).encounter_index.is_some());
}

#[test]
fn kolodion_gates_statues_and_each_pair_once() {
    let mut w = world();
    let skills = std::mem::take(&mut player(&mut w).skills);
    visit(&mut w, CHALLENGE);
    visit(&mut w, ALTAR);
    assert!(player(&mut w).encounter_index.is_none());
    assert!(player(&mut w).dialogue.is_none());
    player(&mut w).skills = skills;
    visit(&mut w, CHALLENGE);
    defeat(&mut w, KOLODION);
    relog(&mut w);
    while player(&mut w).add_item(526, 1) {}
    player(&mut w).inventory.pop();
    visit(&mut w, ALTAR);
    w.dialogue_choice(USER, 0);
    assert_eq!(player(&mut w).arenas.gods, 0);
    player(&mut w).inventory.clear();
    for (i, (cape, staff)) in GODS.into_iter().enumerate() {
        for _ in 0..2 {
            visit(&mut w, ALTAR);
            w.dialogue_choice(USER, i as u8);
            relog(&mut w);
        }
        for id in [cape, staff] {
            assert_eq!(player(&mut w).count_item(id), 1);
            assert!(w.item_defs.get(id).unwrap().equipable);
        }
    }
}

fn train(w: &mut WorldState, room: u16) {
    visit(w, PORTAL + room);
    click(w, STATION + room);
    let (id, _, state) = player(w).dialogue.unwrap();
    assert_eq!(id, STATION + room);
    if room == 0 {
        // A2 slides north then east. A1 and B1 slide east then north.
        let first = u8::from(state != 3);
        w.dialogue_choice(USER, first);
        w.dialogue_choice(USER, 1 - first);
    } else {
        w.dialogue_choice(USER, state);
    }
    assert!(player(w).dialogue.is_none());
    click(w, RETURN + room);
    let &(_, _, x, y) = site(PORTAL + room).unwrap();
    assert_eq!(player(w).position, p(x, y + 1));
    for _ in 0..5 {
        w.step_tick();
    }
}

#[test]
fn all_four_rooms_pay_persistent_points_for_wand_and_book() {
    let mut w = world();
    let before = player(&mut w).skills.xp[MAGIC];
    for room in 0..4 {
        train(&mut w, room);
    }
    assert!(player(&mut w).skills.xp[MAGIC] > before);
    relog(&mut w);
    assert_eq!(player(&mut w).arenas.pizazz, [1; 4]);
    visit(&mut w, SHOP);
    w.dialogue_choice(USER, 0);
    assert_eq!(player(&mut w).count_item(6908), 1);
    assert_eq!(player(&mut w).arenas.pizazz, [0; 4]);
    for room in 0..4 {
        for _ in 0..5 {
            train(&mut w, room);
        }
    }
    visit(&mut w, SHOP);
    w.dialogue_choice(USER, 4);
    assert_eq!(player(&mut w).count_item(6889), 1);
    assert_eq!(player(&mut w).arenas.pizazz, [0; 4]);
    for _ in 0..2 {
        assert!(w.item_action(USER, 0, packets::item_action::EQUIP));
    }
    assert_eq!(player(&mut w).equipment.len(), 2);
}

#[test]
fn stale_choices_wrong_answers_missing_wands_and_full_packs_do_not_pay_or_spend() {
    let mut w = world();
    visit(&mut w, STATION + 2);
    let answer = player(&mut w).dialogue.unwrap().2;
    w.dialogue_choice(USER, (answer + 1) % 4);
    w.dialogue_choice(USER, answer);
    assert_eq!(player(&mut w).arenas.pizazz, [0; 4]);
    player(&mut w).arenas.pizazz = [5; 4];
    visit(&mut w, SHOP);
    player(&mut w).position = p(3200, 3200);
    w.dialogue_choice(USER, 0);
    visit(&mut w, SHOP);
    w.dialogue_choice(USER, 1);
    while player(&mut w).add_item(526, 1) {}
    visit(&mut w, SHOP);
    w.dialogue_choice(USER, 4);
    assert_eq!(player(&mut w).arenas.pizazz, [5; 4]);
    player(&mut w).inventory.pop();
    visit(&mut w, SHOP);
    w.dialogue_choice(USER, 0);
    visit(&mut w, SHOP);
    w.dialogue_choice(USER, 1);
    assert_eq!(player(&mut w).arenas.pizazz, [2; 4]);
    assert_eq!(player(&mut w).count_item(6908), 0);
    assert_eq!(player(&mut w).count_item(6910), 1);
}

#[test]
fn wand_exchange_is_atomic_with_a_full_pack_and_multiple_wands_in_one_slot() {
    let mut w = world();
    let p = player(&mut w);
    p.arenas.pizazz = [2; 4];
    p.add_item(6908, 2);
    while p.add_item(526, 1) {}
    visit(&mut w, SHOP);
    w.dialogue_choice(USER, 1);
    assert_eq!(player(&mut w).count_item(6908), 2);
    assert_eq!(player(&mut w).arenas.pizazz, [2; 4]);
    player(&mut w).inventory.pop();
    visit(&mut w, SHOP);
    w.dialogue_choice(USER, 1);
    let mut w = WorldState::new(Default::default(), w.db);
    w.login_player(USER, "pw").unwrap();
    assert_eq!(player(&mut w).count_item(6908), 1);
    assert_eq!(player(&mut w).count_item(6910), 1);
    assert_eq!(player(&mut w).arenas.pizazz, [0; 4]);
}
