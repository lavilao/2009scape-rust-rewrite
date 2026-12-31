use super::*;
use packets::item_action::{EAT, EQUIP, RUB, TRAIL};
use rs2009_db::Db;
const USER: &str = "trekker";
fn world(items: &[u16]) -> WorldState {
    let mut w = WorldState::new(
        rs2009_config::WorldProps::default(),
        Db::open_in_memory().unwrap(),
    );
    w.login_player(USER, "pw").unwrap();
    player(&mut w).inventory.clear();
    for &id in items {
        assert!(player(&mut w).add_item(id, 1));
    }
    w
}
fn player(w: &mut WorldState) -> &mut Player {
    w.players.get_mut(USER).unwrap()
}
fn relog(w: &mut WorldState) {
    assert!(w.logout_player(USER).unwrap());
    w.login_player(USER, "pw").unwrap();
}
fn click(w: &mut WorldState, id: u16, action: u8) {
    let slot = player(w).inventory.iter().position(|s| s.id == id).unwrap();
    assert!(w.item_action(USER, slot as u8, action));
}
fn talk(w: &mut WorldState, id: u16) {
    let npc = w.npcs.iter().find(|n| n.npc_id == id).unwrap();
    let (index, pos) = (npc.index, npc.position);
    player(w).position = pos;
    assert!(w.talk_to(USER, index));
}
fn equip(w: &mut WorldState, items: &[u16]) {
    for &id in items {
        click(w, id, EQUIP);
    }
}
fn defeat_wizard(w: &mut WorldState, npc: u16) {
    let index = player(w).encounter_index.unwrap();
    assert_eq!(
        w.npcs.iter().find(|n| n.index == index).unwrap().npc_id,
        npc
    );
    assert!(w.attack_npc(USER, index));
    // Resolve lethal poison through the ordinary NPC death tick.
    let uid = player(w).uid;
    let n = w.npcs.iter_mut().find(|n| n.index == index).unwrap();
    n.hp = 1;
    n.poison_severity = 6;
    n.poison_ticks = 1;
    n.poison_owner = Some(uid);
    w.step_tick();
    assert!(player(w).encounter_index.is_none());
}
#[test]
fn easy_original_emote_and_map_survive_logout_and_open_once() {
    assert_eq!(drop_for(100, 1), Some(EASY));
    assert_eq!(drop_for(100, 2), None);
    let mut w = world(&[EASY, SPADE]);
    player(&mut w).add_item(ITEM_COINS, 10_000);
    // Buy every required item through the real NPC shop interface.
    for (npc, items) in [(549, &[1133, 1075][..]), (546, &[1379][..])] {
        talk(&mut w, npc);
        let index = w.npcs.iter().find(|n| n.npc_id == npc).unwrap().index;
        for &item in items {
            assert!(w.shop_action(USER, index, item, 1, true));
            assert_eq!(player(&mut w).count_item(item), 1);
        }
    }
    // The original studded body requires 20 Defence and Ranged.
    for skill in [packets::skill_id::DEFENCE, packets::skill_id::RANGED] {
        player(&mut w)
            .skills
            .add_xp(skill, crate::skills::xp_for_level(20) as f64, 1.0);
    }
    // Keep reward assertions independent of the shopping wallet.
    player(&mut w).inventory.retain(|s| s.id != ITEM_COINS);
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    w.attach_session(USER, tx);
    click(&mut w, EASY, TRAIL);
    assert!(std::iter::from_fn(|| rx.try_recv().ok()).any(|f| {
        f[0] == packets::OPCODE_DIALOGUE
            && packets::decode_dialogue(&f[1..])
                .unwrap()
                .line
                .contains("Blow a raspberry at the monkey cage")
    }));
    player(&mut w).position = p(2600, 3280);
    equip(&mut w, &[1133, 1075]);
    w.trail_emote(USER, 2110);
    assert!(player(&mut w).trails.encounter.is_none());
    equip(&mut w, &[1379]);
    w.trail_emote(USER, 858);
    assert!(player(&mut w).trails.encounter.is_none());
    player(&mut w).position = p(2610, 3280);
    w.trail_emote(USER, 2110);
    assert!(player(&mut w).trails.encounter.is_none());
    player(&mut w).position = p(2600, 3280);
    w.trail_emote(USER, 2110);
    talk(&mut w, URI);
    w.dialogue_choice(USER, 0);
    click(&mut w, 2745, TRAIL);
    relog(&mut w);
    player(&mut w).position = p(3111, 3152);
    click(&mut w, SPADE, TRAIL);
    assert_eq!(player(&mut w).count_item(2745), 1);
    player(&mut w).position = p(3110, 3152);
    click(&mut w, SPADE, TRAIL);
    click(&mut w, SPADE, TRAIL);
    assert_eq!(player(&mut w).count_item(EASY_CASKET), 1);
    while player(&mut w).add_item(526, 1) {}
    let old = player(&mut w).inventory.clone();
    click(&mut w, EASY_CASKET, TRAIL);
    assert_eq!(player(&mut w).inventory, old);
    player(&mut w).inventory.pop();
    click(&mut w, EASY_CASKET, TRAIL);
    assert!((250..=500).contains(&player(&mut w).count_item(ITEM_COINS)));
    assert_eq!(player(&mut w).count_item(EASY_CASKET), 0);
    let prize = [2631, 2633, 2645]
        .into_iter()
        .find(|&id| player(&mut w).count_item(id) == 1)
        .unwrap();
    click(&mut w, prize, EQUIP);
    assert!(player(&mut w).equipment.iter().any(|s| s.id == prize));
    relog(&mut w);
    assert_eq!(player(&mut w).trails.completed, [1, 0, 0]);
}
#[test]
fn medium_original_anagram_and_second_uri_emote_are_persistent() {
    assert_eq!(drop_for(9, 2), Some(MEDIUM));
    let mut w = world(&[MEDIUM, SPADE]);
    player(&mut w).add_item(ITEM_COINS, 1000);
    talk(&mut w, 548);
    let index = w.npcs.iter().find(|n| n.npc_id == 548).unwrap().index;
    for item in [1757, 1061, 1059] {
        assert!(w.shop_action(USER, index, item, 1, true));
        assert_eq!(player(&mut w).count_item(item), 1);
    }
    player(&mut w).inventory.retain(|s| s.id != ITEM_COINS);
    click(&mut w, MEDIUM, TRAIL);
    talk(&mut w, 278); // The Cook does not solve AHA JAR.
    assert_eq!(player(&mut w).count_item(MEDIUM), 1);
    talk(&mut w, 962);
    click(&mut w, 2687, TRAIL);
    equip(&mut w, &[1757, 1061, 1059]);
    player(&mut w).position = p(3080, 3509);
    w.trail_emote(USER, 866); // Dancing before Uri arrives does not count.
    w.trail_emote(USER, 862);
    talk(&mut w, URI);
    w.dialogue_choice(USER, 0);
    assert_eq!(player(&mut w).count_item(2687), 1);
    w.trail_emote(USER, 866);
    relog(&mut w);
    assert_eq!(player(&mut w).trails.second_emote, Some(2687));
    talk(&mut w, URI);
    player(&mut w).position = p(3000, 3000);
    w.dialogue_choice(USER, 0);
    assert_eq!(player(&mut w).count_item(2687), 1);
    talk(&mut w, URI);
    w.dialogue_choice(USER, 0);
    assert!(player(&mut w).encounter_index.is_none());
    click(&mut w, 2813, TRAIL);
    player(&mut w).position = p(3184, 3150);
    click(&mut w, SPADE, TRAIL);
    assert_eq!(player(&mut w).count_item(MEDIUM_CASKET), 1);
    click(&mut w, MEDIUM_CASKET, TRAIL);
    assert!((750..=1500).contains(&player(&mut w).count_item(ITEM_COINS)));
    relog(&mut w);
    assert_eq!(player(&mut w).trails.completed, [0, 1, 0]);
}
#[test]
fn hard_original_coordinates_puzzle_and_owner_combat_survive_logout() {
    assert_eq!(drop_for(82, 3), Some(HARD));
    let mut w = world(&[HARD, SPADE]);
    click(&mut w, HARD, TRAIL);
    player(&mut w).position = p(3168, 3041);
    click(&mut w, SPADE, TRAIL);
    click(&mut w, SPADE, TRAIL);
    assert_eq!(w.npcs.iter().filter(|n| n.npc_id == WIZARD).count(), 1);
    let index = player(&mut w).encounter_index.unwrap();
    w.login_player("other", "pw").unwrap();
    assert!(!w.attack_npc("other", index));
    defeat_wizard(&mut w, WIZARD);
    relog(&mut w);
    assert_eq!(player(&mut w).trails.defeated_clue, Some(HARD));
    click(&mut w, SPADE, TRAIL);
    click(&mut w, PUZZLE, TRAIL);
    let board = player(&mut w).trails.puzzle.unwrap();
    assert_ne!(board, [1, 2, 3, 4, 5, 6, 7, 8, 0]);
    w.dialogue_choice(USER, 255);
    assert!(player(&mut w).dialogue.is_none());
    assert_eq!(player(&mut w).trails.puzzle, Some(board));
    player(&mut w).trails.puzzle = Some([1, 2, 3, 4, 5, 6, 0, 7, 8]);
    click(&mut w, PUZZLE, TRAIL);
    w.dialogue_choice(USER, 1);
    relog(&mut w);
    assert_eq!(
        player(&mut w).trails.puzzle,
        Some([1, 2, 3, 4, 5, 6, 7, 0, 8])
    );
    click(&mut w, PUZZLE, TRAIL);
    w.dialogue_choice(USER, 2);
    assert!(player(&mut w).dialogue.is_none());
    click(&mut w, 3530, TRAIL);
    player(&mut w).position = p(3091, 3571);
    click(&mut w, SPADE, TRAIL);
    assert_eq!(player(&mut w).count_item(HARD_CASKET), 0);
    assert_eq!(player(&mut w).trails.defeated_clue, None);
    defeat_wizard(&mut w, ZAMORAK_WIZARD);
    relog(&mut w);
    click(&mut w, SPADE, TRAIL);
    assert_eq!(player(&mut w).count_item(HARD_CASKET), 1);
    assert_eq!(player(&mut w).trails.defeated_clue, None);
    click(&mut w, HARD_CASKET, TRAIL);
    assert!((2000..=4000).contains(&player(&mut w).count_item(ITEM_COINS)));
    relog(&mut w);
    assert_eq!(player(&mut w).trails.completed, [0, 0, 1]);
}
#[test]
fn old_native_items_migrate_once_with_progress_and_unrelated_items_intact() {
    let mut w = world(&[
        2677, 2678, 2801, 2803, 2805, 2722, 2723, 2725, 2802, 2724, 526,
    ]);
    let p = player(&mut w);
    p.bank.push(rs2009_db::saves::ItemStack {
        id: 2802,
        amount: 2,
    });
    p.summoning.cargo.push(rs2009_db::saves::ItemStack {
        id: 2724,
        amount: 2,
    });
    p.summoning.cargo.push(rs2009_db::saves::ItemStack {
        id: 2357,
        amount: 1,
    });
    p.trails.catalog_version = 0;
    p.trails.read = Some(2725);
    p.trails.wizard_defeated = true;
    p.trails.puzzle = Some([1, 2, 3, 4, 5, 6, 7, 0, 8]);
    p.trails.completed = [2, 3, 4];
    p.trails.skill_ticks_left = 17;
    relog(&mut w);
    let p = player(&mut w);
    assert_eq!(
        p.inventory.iter().map(|s| s.id).collect::<Vec<_>>(),
        [
            EASY,
            2745,
            2687,
            MEDIUM,
            2813,
            HARD,
            3530,
            3530,
            MEDIUM_CASKET,
            HARD_CASKET,
            526
        ]
    );
    assert_eq!(p.bank[0].id, MEDIUM_CASKET);
    assert_eq!(p.bank[0].amount, 2);
    assert_eq!(p.summoning.cargo[0].id, HARD_CASKET);
    assert_eq!(p.summoning.cargo[0].amount, 2);
    assert_eq!(p.summoning.cargo[1].id, 2357);
    assert_eq!(p.trails.defeated_clue, Some(3530));
    assert_eq!(p.trails.read, Some(3530));
    assert_eq!(p.trails.puzzle, Some([1, 2, 3, 4, 5, 6, 7, 0, 8]));
    assert_eq!(p.trails.completed, [2, 3, 4]);
    assert_eq!(p.trails.skill_ticks_left, 17);
    // A source-backed clue with an old ID is never converted a second time.
    p.add_item(2677, 1);
    relog(&mut w);
    assert_eq!(player(&mut w).count_item(2677), 1);
}

#[test]
fn genie_reward_and_lamp_picker_dismiss_their_dialogues() {
    let mut w = world(&[]);
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    w.attach_session(USER, tx);
    w.start_encounter(USER, GENIE);
    talk(&mut w, GENIE);
    w.dialogue_choice(USER, 0);
    click(&mut w, crate::lamps::GENIE_LAMP, RUB);
    w.dialogue_choice(USER, 0);
    w.dialogue_choice(USER, 3);
    assert_eq!(player(&mut w).count_item(crate::lamps::GENIE_LAMP), 0);
    let names: Vec<_> = std::iter::from_fn(|| rx.try_recv().ok())
        .filter(|f| f[0] == packets::OPCODE_DIALOGUE)
        .map(|f| packets::decode_dialogue(&f[1..]).unwrap().name)
        .collect();
    assert_eq!(names, ["Genie", "", "Lamp", "Lamp", ""]);
    w.start_encounter(USER, LADY);
    talk(&mut w, LADY);
    player(&mut w).trails.encounter.as_mut().unwrap().ticks = 1;
    w.step_tick();
    assert!(player(&mut w).dialogue.is_none());
    assert!(
        std::iter::from_fn(|| rx.try_recv().ok()).any(|f| f[0] == packets::OPCODE_DIALOGUE
            && packets::decode_dialogue(&f[1..]).unwrap().name.is_empty())
    );
}
#[test]
fn gathering_timer_pauses_when_idle_and_restores_the_same_visitor() {
    let mut w = world(&[1351]);
    player(&mut w).trails.skill_ticks_left = 1;
    w.step_tick();
    relog(&mut w);
    assert_eq!(player(&mut w).trails.skill_ticks_left, 1);
    let tree = w
        .objects
        .iter()
        .find(|o| o.obj_id == crate::skilling::OBJECT_TREE && o.ready())
        .unwrap()
        .position;
    player(&mut w).position = p(tree.x, tree.y + 1);
    assert!(w.object_action(USER, tree.x, tree.y));
    w.step_tick();
    let e = player(&mut w).trails.encounter.unwrap();
    assert!(matches!(e.npc, GENIE | DWARF | LADY | CHICKEN | OLD_MAN));
    assert!(player(&mut w).skill_action.is_none());
    relog(&mut w);
    assert_eq!(player(&mut w).trails.encounter, Some(e));
    assert_eq!(w.npcs.iter().filter(|n| n.npc_id == e.npc).count(), 1);
    player(&mut w).trails.encounter.as_mut().unwrap().ticks = 1;
    w.step_tick();
    assert!(player(&mut w).trails.encounter.is_none());
    assert!(!w.npcs.iter().any(|n| n.npc_id == e.npc));
}
#[test]
fn sandwich_choice_rejects_wrong_food_other_players_and_duplicate_claims() {
    let mut w = world(&[]);
    w.start_encounter(USER, LADY);
    let index = player(&mut w).encounter_index.unwrap();
    let choice = player(&mut w).trails.encounter.unwrap().choice;
    w.login_player("other", "pw").unwrap();
    assert!(w.talk_to("other", index));
    w.dialogue_choice("other", choice);
    let item = SANDWICHES[choice as usize];
    assert_eq!(w.players["other"].count_item(item), 0);
    talk(&mut w, LADY);
    w.dialogue_choice(USER, (choice + 1) % 3);
    assert!(player(&mut w).inventory.is_empty());
    talk(&mut w, LADY);
    w.dialogue_choice(USER, choice);
    w.dialogue_choice(USER, choice);
    assert_eq!(player(&mut w).count_item(item), 1);
    assert!(!w.talk_to(USER, index));
    player(&mut w).current_hp = 1;
    click(&mut w, item, EAT);
    assert_eq!(player(&mut w).current_hp, 7);
}
#[test]
fn a_full_pack_keeps_the_visitor_and_never_gives_partial_rewards() {
    let mut w = world(&[526; 27]);
    w.start_encounter(USER, DWARF);
    talk(&mut w, DWARF);
    w.dialogue_choice(USER, 0);
    assert_eq!(player(&mut w).count_item(1917), 0);
    player(&mut w).inventory.pop();
    talk(&mut w, DWARF);
    w.dialogue_choice(USER, 0);
    assert_eq!(player(&mut w).count_item(1917), 1);
    assert_eq!(player(&mut w).count_item(1971), 1);
    player(&mut w).inventory.clear();
    for (id, item) in [(GENIE, 2528), (OLD_MAN, 995)] {
        w.start_encounter(USER, id);
        talk(&mut w, id);
        w.dialogue_choice(USER, 0);
        assert!(player(&mut w).count_item(item) > 0);
        assert!(player(&mut w).trails.encounter.is_none());
    }
}
