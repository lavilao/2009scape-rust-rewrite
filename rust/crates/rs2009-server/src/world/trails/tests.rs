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
#[test]
fn easy_anagram_and_dig_survive_logout_and_open_once() {
    assert_eq!(drop_for(100, 1), Some(EASY));
    assert_eq!(drop_for(100, 2), None);
    let mut w = world(&[EASY, SPADE]);
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    w.attach_session(USER, tx);
    click(&mut w, EASY, TRAIL);
    assert!(
        std::iter::from_fn(|| rx.try_recv().ok()).any(|f| f[0] == packets::OPCODE_DIALOGUE
            && packets::decode_dialogue(&f[1..])
                .unwrap()
                .line
                .contains("ORE MO"))
    );
    talk(&mut w, 639);
    click(&mut w, 2678, TRAIL);
    relog(&mut w);
    player(&mut w).position = p(3200, 3200);
    click(&mut w, SPADE, TRAIL);
    assert_eq!(player(&mut w).count_item(2678), 1);
    player(&mut w).position = p(3222, 3218);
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
fn medium_requires_the_emote_gear_and_an_in_range_uri_reply() {
    assert_eq!(drop_for(9, 2), Some(MEDIUM));
    let mut w = world(&[MEDIUM, 1351, SPADE]);
    click(&mut w, MEDIUM, TRAIL);
    w.trail_emote(USER, 863);
    assert!(player(&mut w).trails.encounter.is_none());
    click(&mut w, 1351, EQUIP);
    w.trail_emote(USER, 858);
    assert!(player(&mut w).trails.encounter.is_none());
    w.trail_emote(USER, 863);
    talk(&mut w, URI);
    player(&mut w).position = p(3000, 3000);
    w.dialogue_choice(USER, 0);
    assert_eq!(player(&mut w).count_item(MEDIUM), 1);
    talk(&mut w, URI);
    w.dialogue_choice(USER, 0);
    assert!(player(&mut w).encounter_index.is_none());
    click(&mut w, 2803, TRAIL);
    talk(&mut w, 278);
    click(&mut w, 2805, TRAIL);
    player(&mut w).position = p(3224, 3209);
    click(&mut w, SPADE, TRAIL);
    assert_eq!(player(&mut w).count_item(MEDIUM_CASKET), 1);
}
#[test]
fn hard_puzzle_and_combat_are_persistent_and_owner_only() {
    assert_eq!(drop_for(82, 3), Some(HARD));
    let mut w = world(&[HARD, 1265, SPADE]);
    click(&mut w, HARD, TRAIL);
    talk(&mut w, 758);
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
    click(&mut w, 2723, TRAIL);
    click(&mut w, 1265, EQUIP);
    player(&mut w).position = p(3209, 3217);
    w.trail_emote(USER, 858);
    talk(&mut w, URI);
    w.dialogue_choice(USER, 0);
    click(&mut w, 2725, TRAIL);
    player(&mut w).position = p(3256, 3225);
    click(&mut w, SPADE, TRAIL);
    click(&mut w, SPADE, TRAIL);
    assert_eq!(w.npcs.iter().filter(|n| n.npc_id == WIZARD).count(), 1);
    assert_eq!(player(&mut w).count_item(HARD_CASKET), 0);
    let index = player(&mut w).encounter_index.unwrap();
    w.login_player("other", "pw").unwrap();
    assert!(!w.attack_npc("other", index));
    assert!(w.attack_npc(USER, index));
    // Resolve deterministic lethal poison through the real NPC death tick.
    let uid = player(&mut w).uid;
    let n = w.npcs.iter_mut().find(|n| n.index == index).unwrap();
    n.hp = 1;
    n.poison_severity = 6;
    n.poison_ticks = 1;
    n.poison_owner = Some(uid);
    w.step_tick();
    assert!(!w.npcs.iter().any(|n| n.npc_id == WIZARD));
    relog(&mut w);
    click(&mut w, SPADE, TRAIL);
    assert_eq!(player(&mut w).count_item(HARD_CASKET), 1);
    assert!(!player(&mut w).trails.wizard_defeated);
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
