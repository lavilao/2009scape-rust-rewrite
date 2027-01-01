use super::*;
use rs2009_db::saves::{ItemStack, PlayerSave};
const U: &str = "digsitequest";
#[test]
fn digsite_reference_anchors_dispatch_menus_and_reject_old_curated_tiles() {
    let mut w = world();
    w.players.get_mut(U).unwrap().quests.insert(q::ID, 9);
    for (id, old, new) in [
        (2358, tile(3348, 3404), tile(3357, 3372)),
        (17303, tile(3359, 3338), tile(3354, 3332)),
        (2361, tile(3362, 9825), tile(3374, 3378)),
        (17296, tile(3359, 3383), tile(3364, 3378)),
        (2362, tile(3366, 9828), tile(3378, 9824)),
        (17367, tile(3367, 9747), tile(3373, 9746)),
    ] {
        assert!(!w.digsite_object(U, id, old));
        w.players.get_mut(U).unwrap().position = Position {
            x: new.x - 1,
            ..new
        };
        assert!(w.object_action(U, new.x, new.y));
        assert_eq!(
            w.players[U]
                .digsite_trial
                .menu
                .as_ref()
                .and_then(|m| m.object),
            Some((id, new))
        );
    }
}

fn world() -> WorldState {
    let mut w = WorldState::new(Default::default(), rs2009_db::Db::open_in_memory().unwrap());
    w.props.xp_rates_enabled = false;
    w.props.default_xp_rate = 1.0;
    w.login_player(U, "pw").unwrap();
    let p = w.players.get_mut(U).unwrap();
    p.inventory.clear();
    p.equipment.clear();
    p.skills = crate::skills::SkillSet::from_xp([500_000; 24]);
    p.current_hp = 99;
    w
}
fn give(w: &mut WorldState, id: u16) {
    assert!(w.players.get_mut(U).unwrap().add_item(id, 1));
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
    let (i, pos) = (n.index, n.position);
    w.players.get_mut(U).unwrap().position = Position {
        x: pos.x - 1,
        ..pos
    };
    assert!(w.talk_to(U, i), "talk {id}");
    i
}
fn talk(w: &mut WorldState, id: u16, c: u8) {
    actor(w, id);
    w.dialogue_choice(U, c);
}
fn object_open(w: &mut WorldState, id: u16) {
    let (_, pos) = sites(true).find(|(i, _)| *i == id).unwrap();
    w.players.get_mut(U).unwrap().position = Position {
        x: pos.x - 1,
        ..pos
    };
    assert!(w.object_action(U, pos.x, pos.y), "object {id}");
}
fn object(w: &mut WorldState, id: u16, c: u8) {
    object_open(w, id);
    w.dialogue_choice(U, c);
}
fn read(w: &mut WorldState, id: u16) {
    let slot = w.players[U]
        .inventory
        .iter()
        .position(|s| s.id == id)
        .unwrap();
    assert!(w.item_action(U, slot as u8, packets::item_action::READ));
}
fn pair(w: &mut WorldState, a: u16, b: u16) {
    let p = &w.players[U].inventory;
    let i = p.iter().position(|s| s.id == a).unwrap();
    let j = p.iter().position(|s| s.id == b).unwrap();
    assert!(w.use_item_on_item(U, i as u8, j as u8));
}
fn relog(w: &mut WorldState) {
    w.logout_player(U).unwrap();
    w.login_player(U, "pw").unwrap();
}
fn pickup(w: &mut WorldState, id: u16) {
    let g = w
        .ground_items
        .iter()
        .find(|g| g.item_id == id && g.position.y < 9900)
        .unwrap();
    let p = g.position;
    w.players.get_mut(U).unwrap().position = p;
    assert!(w.pickup_item(U, p.x, p.y, id));
}
fn buy(w: &mut WorldState, npc: u16, id: u16) {
    let n = w.npcs.iter().find(|n| n.npc_id == npc).unwrap();
    let (i, pos) = (n.index, n.position);
    w.players.get_mut(U).unwrap().position = Position {
        x: pos.x - 1,
        ..pos
    };
    assert!(w.talk_to(U, i));
    assert!(w.shop_action(U, i, id, 1, true), "buy {id} from {npc}");
}
fn exam(w: &mut WorldState, level: usize) {
    actor(w, 618);
    w.dialogue_choice(U, 0);
    for n in level * 3..level * 3 + 3 {
        w.dialogue_choice(U, q::CORRECT[n]);
    }
    assert_eq!(w.players[U].stage(29), level as u8 + 4);
}
fn qualify(w: &mut WorldState) {
    talk(w, 618, 0);
    assert_eq!(w.players[U].stage(29), 1);
    assert_eq!(w.players[U].inventory_count(682), 1);
    talk(w, 646, 0);
    assert_eq!(w.players[U].stage(29), 2);
    assert_eq!(w.players[U].inventory_count(683), 1);
    talk(w, 618, 0);
    assert_eq!(w.players[U].stage(29), 3);
    assert_eq!(w.players[U].inventory_count(683), 0);
}
fn students(w: &mut WorldState) {
    for id in [615, 617, 616] {
        talk(w, id, 0);
    }
}
fn pan(w: &mut WorldState) {
    ticks(w, 3);
    object(w, 2363, 0);
    read(w, 679);
}
fn study(w: &mut WorldState) {
    qualify(w);
    students(w);
    assert_eq!(w.players[U].digsite.students_requested, 7);
    talk(w, 613, 1);
    ticks(w, 3);
    talk(w, 613, 2);
    ticks(w, 3);
    object(w, 2358, 0);
    buy(w, 595, 712);
    talk(w, 620, 0);
    pickup(w, 677);
    pan(w);
    students(w);
    assert_eq!(w.players[U].digsite.answers, [7, 0, 0]);
    exam(w, 0);
    students(w);
    assert_eq!(w.players[U].digsite.answers, [7, 7, 0]);
    exam(w, 1);
    students(w);
    assert!(w.players[U].digsite.opal_requested);
    assert_eq!(w.players[U].digsite.answers[2], 5);
    pan(w);
    talk(w, 617, 0);
    assert_eq!(w.players[U].digsite.answers, [7, 7, 7]);
    exam(w, 2);
}
fn excavate(w: &mut WorldState) {
    ticks(w, 3);
    object(w, 2376, 0);
    assert_eq!(w.players[U].inventory_count(681), 1);
    talk(w, 619, 0);
    assert_eq!(w.players[U].stage(29), 7);
    talk(w, 613, 0);
    assert_eq!(w.players[U].stage(29), 8);
    ticks(w, 3);
    talk(w, 613, 3);
    ticks(w, 3);
    talk(w, 613, 3);
    object(w, 2350, 0);
    object(w, 2351, 0);
    assert_eq!(w.players[U].digsite.ropes, [true, true]);
    object(w, 2351, 1);
    assert_eq!(w.players[U].position, tile(3352, 9818));
    object(w, 2362, 0);
    assert_eq!(w.players[U].stage(29), 9);
    talk(w, 614, 0);
    object(w, 2361, 0);
    ticks(w, 3);
    object(w, 2361, 1);
    assert_eq!(w.players[U].inventory_count(700), 1);
    ticks(w, 3);
    object(w, 17303, 0);
    ticks(w, 3);
    object(w, 2375, 0);
    object(w, 17296, 0);
    object(w, 17296, 1);
    assert_eq!(w.players[U].inventory_count(702), 1);
    talk(w, 619, 2);
    talk(w, 619, 3);
    pair(w, 233, 973);
    pair(w, 701, 703);
    pair(w, 705, 704);
    pickup(w, 708);
    pair(w, 706, 708);
    assert_eq!(w.players[U].inventory_count(707), 1);
    object(w, 2362, 1);
    assert_eq!(w.players[U].stage(29), 10);
}
#[test]
fn digsite_public_complete_relog_exact_once_rewards() {
    let mut w = world();
    w.players.get_mut(U).unwrap().add_item(995, 10000);
    buy(&mut w, 587, 233);
    buy(&mut w, 587, 229);
    buy(&mut w, 520, 590);
    let mine = w.players[U].skills.xp[packets::skill_id::MINING];
    let herb = w.players[U].skills.xp[packets::skill_id::HERBLORE];
    let qp = w.players[U].quest_points;
    study(&mut w);
    let d = w.players[U].digsite.clone();
    relog(&mut w);
    assert_eq!(w.players[U].digsite, d);
    excavate(&mut w);
    relog(&mut w);
    assert_eq!(w.players[U].stage(29), 10);
    object(&mut w, 2362, 2);
    ticks(&mut w, 2);
    assert_eq!(w.players[U].stage(29), 10);
    ticks(&mut w, 1);
    assert_eq!(w.players[U].stage(29), 11);
    assert_eq!(w.players[U].position, tile(3366, 9766));
    object(&mut w, 17367, 0);
    read(&mut w, 699);
    talk(&mut w, 619, 1);
    assert_eq!(w.players[U].stage(29), 100);
    assert_eq!(w.players[U].quest_points, qp + 2);
    assert_eq!(
        w.players[U].skills.xp[packets::skill_id::MINING],
        mine + 15300
    );
    assert_eq!(
        w.players[U].skills.xp[packets::skill_id::HERBLORE],
        herb + 2000
    );
    assert_eq!(w.players[U].inventory_count(2357), 2);
    assert_eq!(w.players[U].inventory_count(699), 0);
    relog(&mut w);
    talk(&mut w, 619, 1);
    w.dialogue_choice(U, 1);
    assert_eq!(w.players[U].inventory_count(2357), 2);
    assert_eq!(w.players[U].quest_points, qp + 2);
    assert_eq!(
        w.players[U].skills.xp[packets::skill_id::MINING],
        mine + 15300
    );
}
#[test]
fn digsite_exam_gates_learning_each_question_wrong_and_duplicate_replies() {
    let mut w = world();
    qualify(&mut w);
    // Knowing the correct choices is insufficient until the source student flags are set.
    talk(&mut w, 618, 0);
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].stage(29), 3);
    assert!(w.players[U].dialogue.is_none());
    w.players.get_mut(U).unwrap().digsite.answers[0] = 7;
    actor(&mut w, 618);
    w.dialogue_choice(U, 0);
    w.dialogue_choice(U, 0);
    w.dialogue_choice(U, 1); // second answer wrong
    assert_eq!(w.players[U].stage(29), 3);
    assert_eq!(w.players[U].inventory_count(691), 0);
    exam(&mut w, 0);
    w.dialogue_choice(U, 1);
    assert_eq!(w.players[U].inventory_count(691), 1);
    assert_eq!(w.players[U].inventory_count(676), 1);
    talk(&mut w, 618, 0);
    w.dialogue_choice(U, q::CORRECT[3]);
    assert_eq!(w.players[U].stage(29), 4);
    assert_eq!(w.players[U].inventory_count(692), 0);
}
#[test]
fn digsite_skill_gates_and_backpack_only_supplies() {
    let mut w = world();
    for skill in [
        packets::skill_id::AGILITY,
        packets::skill_id::HERBLORE,
        packets::skill_id::THIEVING,
    ] {
        let xp = w.players[U].skills.xp[skill];
        w.players.get_mut(U).unwrap().skills.xp[skill] = 0;
        talk(&mut w, 618, 0);
        assert_eq!(w.players[U].stage(29), 0);
        w.players.get_mut(U).unwrap().skills.xp[skill] = xp;
    }
    qualify(&mut w);
    talk(&mut w, 615, 0);
    w.players
        .get_mut(U)
        .unwrap()
        .bank
        .push(ItemStack { id: 671, amount: 1 });
    talk(&mut w, 615, 0);
    assert_eq!(w.players[U].digsite.answers[0], 0);
    object(&mut w, 2363, 0);
    assert_eq!(w.players[U].inventory_count(679), 0);
    w.players.get_mut(U).unwrap().digsite.tea_given = true;
    w.players
        .get_mut(U)
        .unwrap()
        .bank
        .push(ItemStack { id: 677, amount: 1 });
    object(&mut w, 2363, 0);
    assert_eq!(w.players[U].inventory_count(679), 0);
    w.players.get_mut(U).unwrap().quests.insert(29, 6);
    w.players.get_mut(U).unwrap().bank.extend([
        ItemStack { id: 676, amount: 1 },
        ItemStack { id: 670, amount: 1 },
    ]);
    object(&mut w, 2376, 0);
    assert_eq!(w.players[U].inventory_count(681), 0);
    w.players.get_mut(U).unwrap().quests.insert(29, 9);
    give(&mut w, 701);
    give(&mut w, 703);
    w.players.get_mut(U).unwrap().skills.xp[packets::skill_id::HERBLORE] = 0;
    pair(&mut w, 701, 703);
    assert_eq!(w.players[U].inventory_count(701), 1);
    assert_eq!(w.players[U].inventory_count(705), 0);
}
#[test]
fn digsite_stale_moved_dead_replaced_stage_plane_and_consumed_menus() {
    let mut w = world();
    let i = actor(&mut w, 618);
    w.players.get_mut(U).unwrap().position.x += 1;
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].stage(29), 0);
    actor(&mut w, 618);
    w.players.get_mut(U).unwrap().current_hp = 0;
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].stage(29), 0);
    w.players.get_mut(U).unwrap().current_hp = 99;
    actor(&mut w, 618);
    *w.npc_generations.entry(i).or_insert(0) += 1;
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].stage(29), 0);
    actor(&mut w, 618);
    w.players.get_mut(U).unwrap().position.plane = 1;
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].stage(29), 0);
    actor(&mut w, 618);
    w.players.get_mut(U).unwrap().quests.insert(29, 1);
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].inventory_count(682), 0);
    w.players.get_mut(U).unwrap().quests.remove(&29);
    actor(&mut w, 618);
    object_open(&mut w, 17303);
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].stage(29), 0);
    object_open(&mut w, 2358);
    let pos = sites(true).find(|(id, _)| *id == 2358).unwrap().1;
    w.objects.retain(|o| o.obj_id != 2358 || o.position != pos);
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].inventory_count(673), 0);
}
#[test]
fn digsite_atomic_exam_panning_reward_and_unique_recovery_rollback() {
    let mut w = world();
    qualify(&mut w);
    w.players.get_mut(U).unwrap().digsite.answers[0] = 7;
    while w.players[U].inventory.len() < 27 {
        give(&mut w, 1965);
    }
    talk(&mut w, 618, 0);
    for a in [0, 2, 1] {
        w.dialogue_choice(U, a);
    }
    assert_eq!(w.players[U].stage(29), 3);
    assert_eq!(w.players[U].inventory_count(691), 0);
    assert_eq!(w.players[U].inventory_count(676), 0);
    w.players.get_mut(U).unwrap().inventory.clear();
    give(&mut w, 679);
    while w.players[U].inventory.len() < 28 {
        give(&mut w, 1965);
    }
    let before = w.players[U].inventory.clone();
    read(&mut w, 679);
    assert_eq!(w.players[U].inventory, before);
    assert_eq!(w.players[U].digsite.pans, 0);
    w.players.get_mut(U).unwrap().inventory.clear();
    give(&mut w, 699);
    while w.players[U].inventory.len() < 28 {
        give(&mut w, 1965);
    }
    w.players.get_mut(U).unwrap().quests.insert(29, 11);
    let qp = w.players[U].quest_points;
    let xp = w.players[U].skills.xp;
    talk(&mut w, 619, 1);
    assert_eq!(w.players[U].inventory_count(699), 1);
    assert_eq!(w.players[U].inventory_count(2357), 0);
    assert_eq!(w.players[U].stage(29), 11);
    assert_eq!(w.players[U].quest_points, qp);
    assert_eq!(w.players[U].skills.xp, xp);
    w.players.get_mut(U).unwrap().inventory.pop();
    talk(&mut w, 619, 1);
    assert_eq!(w.players[U].stage(29), 100);
    assert_eq!(w.players[U].inventory_count(2357), 2);
}
#[test]
fn digsite_ropes_permissions_blast_cancellation_and_sealed_cavern() {
    let mut w = world();
    object(&mut w, 2351, 1);
    assert!(!cavern(w.players[U].position));
    give(&mut w, 954);
    object(&mut w, 2351, 0);
    assert_eq!(w.players[U].inventory_count(954), 1);
    assert!(!w.players[U].digsite.ropes[1]);
    w.players.get_mut(U).unwrap().quests.insert(29, 8);
    object(&mut w, 2351, 1);
    assert!(!cavern(w.players[U].position));
    object(&mut w, 2351, 0);
    object(&mut w, 2351, 1);
    assert_eq!(w.players[U].position, tile(3352, 9818));
    object(&mut w, 2362, 0);
    assert_eq!(w.players[U].stage(29), 9);
    object(&mut w, 2362, 2);
    ticks(&mut w, 3);
    assert_eq!(w.players[U].stage(29), 9);
    w.players.get_mut(U).unwrap().quests.insert(29, 10);
    give(&mut w, 590);
    object(&mut w, 2362, 2);
    assert!(w.players[U].digsite_trial.blast.is_some());
    let pos = w.players[U].position;
    assert!(w.set_walk_target(U, pos.x - 1, pos.y, false));
    ticks(&mut w, 3);
    assert_eq!(w.players[U].stage(29), 10);
    object(&mut w, 2362, 2);
    give(&mut w, 4615);
    read(&mut w, 4615);
    ticks(&mut w, 3);
    assert_eq!(w.players[U].stage(29), 10, "Golem reading cancels the fuse");
    object(&mut w, 2362, 2);
    give(&mut w, 434);
    give(&mut w, 1929);
    pair(&mut w, 434, 1929);
    ticks(&mut w, 3);
    assert_eq!(w.players[U].stage(29), 10, "Golem recipes cancel the fuse");
    object(&mut w, 2362, 2);
    relog(&mut w);
    ticks(&mut w, 3);
    assert_eq!(w.players[U].stage(29), 10);
    object(&mut w, 2362, 2);
    w.players.get_mut(U).unwrap().inventory.clear();
    ticks(&mut w, 3);
    assert_eq!(w.players[U].stage(29), 10);
    w.players.get_mut(U).unwrap().position = tile(3340, 9739);
    w.set_walk_target(U, 3340, 9741, false);
    ticks(&mut w, 3);
    assert!(!altar(w.players[U].position));
}
#[test]
fn digsite_migration_preserves_completed_rewards_and_other_quest_fields() {
    for stage in [0, 1, 6, 10, 100] {
        let mut s = PlayerSave::default();
        s.quests = vec![(29, stage), (39, 35), (207, 100)];
        s.quest_points = 77;
        s.golem.source_stages = true;
        s.golem.notes_read = true;
        s.tribal_totem.source_stages = true;
        s.tribal_totem.door_unlocked = true;
        let p = Player::from_save(
            1,
            U,
            rs2009_db::accounts::Rights::Player,
            rs2009_db::accounts::IronManMode::None,
            &s,
            0,
        );
        assert_eq!(p.stage(29), if stage == 100 { 100 } else { 0 });
        assert_eq!(p.quest_points, 77);
        assert!(p.golem.notes_read);
        assert!(p.tribal_totem.door_unlocked);
        assert_eq!(p.stage(207), 100);
        assert!(p.digsite.source_stages);
    }
    let mut w = world();
    w.players.get_mut(U).unwrap().quests.insert(29, 5);
    w.players.get_mut(U).unwrap().digsite.answers = [7, 7, 5];
    relog(&mut w);
    assert_eq!(w.players[U].stage(29), 5);
    assert_eq!(w.players[U].digsite.answers, [7, 7, 5]);
}
#[test]
fn digsite_lost_letter_trowel_and_invitation_recover_without_duplicates() {
    let mut w = world();
    talk(&mut w, 618, 0);
    w.players.get_mut(U).unwrap().inventory.clear();
    talk(&mut w, 618, 0);
    assert_eq!(w.players[U].inventory_count(682), 1);
    talk(&mut w, 646, 0);
    w.players.get_mut(U).unwrap().inventory.clear();
    talk(&mut w, 646, 0);
    assert_eq!(w.players[U].inventory_count(683), 1);
    talk(&mut w, 618, 0);
    w.players.get_mut(U).unwrap().quests.insert(29, 4);
    talk(&mut w, 618, 1);
    talk(&mut w, 618, 1);
    assert_eq!(w.players[U].inventory_count(676), 1);
    w.players.get_mut(U).unwrap().quests.insert(29, 7);
    talk(&mut w, 619, 4);
    talk(&mut w, 619, 4);
    assert_eq!(w.players[U].inventory_count(696), 1);
}
#[test]
fn digsite_volatile_drops_use_original_damage_and_do_not_spawn_loot() {
    let mut w = world();
    for (id, damage) in [(702, 25), (703, 35), (705, 45), (706, 55), (707, 65)] {
        w.players.get_mut(U).unwrap().current_hp = 99;
        give(&mut w, id);
        let slot = w.players[U]
            .inventory
            .iter()
            .position(|s| s.id == id)
            .unwrap();
        assert!(w.item_action(U, slot as u8, packets::item_action::DROP));
        assert_eq!(w.players[U].current_hp, 99 - damage);
        assert_eq!(w.players[U].inventory_count(id), 0);
        assert!(!w.ground_items.iter().any(|g| g.item_id == id));
    }
}

#[test]
fn digsite_inventory_actions_cancel_pending_golem_gathering() {
    let mut w = world();
    w.players.get_mut(U).unwrap().golem.notes_read = true;
    let phoenix = w.npcs.iter().find(|n| n.npc_id == 1911).unwrap();
    let (index, pos) = (phoenix.index, phoenix.position);
    for recipe in [true, false] {
        w.players.get_mut(U).unwrap().position = Position {
            x: pos.x - 1,
            ..pos
        };
        assert!(w.talk_to(U, index));
        w.dialogue_choice(U, 0);
        assert_eq!(w.players[U].inventory_count(4621), 0);
        if recipe {
            give(&mut w, 233);
            give(&mut w, 973);
            pair(&mut w, 233, 973);
        } else {
            give(&mut w, 679);
            read(&mut w, 679);
        }
        ticks(&mut w, 3);
        assert_eq!(w.players[U].inventory_count(4621), 0);
    }
}

#[test]
fn digsite_post_blast_and_migrated_completion_allow_ropeless_physical_shafts() {
    let mut w = world();
    {
        let p = w.players.get_mut(U).unwrap();
        p.quests.insert(29, 100);
        p.digsite.source_stages = false;
    }
    relog(&mut w);
    assert_eq!(w.players[U].stage(29), 100);
    assert_eq!(w.players[U].digsite.ropes, [false, false]);
    for stage in [100, 11] {
        w.players.get_mut(U).unwrap().quests.insert(29, stage);
        for (winch, dest, rope, surface) in [
            (2350, tile(3369, 9763), 2353, tile(3354, 3417)),
            (2351, tile(3352, 9753), 2352, tile(3370, 3427)),
        ] {
            w.players.get_mut(U).unwrap().teleblock_ticks = 10;
            object(&mut w, winch, 1);
            assert_eq!(w.players[U].position, dest);
            assert_eq!(w.players[U].teleblock_ticks, 10);
            // Use the actual original rope beside this landing, with its source ID.
            let (_, rope_pos) = sites(true)
                .find(|(id, pos)| *id == rope && pos.y < 9800)
                .unwrap();
            assert!(w.object_action(U, rope_pos.x, rope_pos.y));
            w.dialogue_choice(U, 0);
            assert_eq!(w.players[U].position, surface, "climb {rope}");
            assert_eq!(w.players[U].teleblock_ticks, 10);
            assert_eq!(w.players[U].inventory_count(954), 0);
            assert_eq!(w.players[U].digsite.ropes, [false, false]);
        }
    }
}

#[test]
fn digsite_original_surface_and_cavern_pairs_keep_source_round_trip_destinations() {
    let mut w = world();
    for stage in [8, 11] {
        w.players.get_mut(U).unwrap().quests.insert(29, stage);
        w.players.get_mut(U).unwrap().digsite.ropes = [true, true];
        let cases = if stage == 8 {
            [
                (
                    2350,
                    tile(3369, 9827),
                    2353,
                    tile(3369, 9826),
                    tile(3354, 3417),
                ),
                (
                    2351,
                    tile(3352, 9818),
                    2352,
                    tile(3352, 9816),
                    tile(3370, 3427),
                ),
            ]
        } else {
            [
                (
                    2350,
                    tile(3369, 9763),
                    2353,
                    tile(3369, 9762),
                    tile(3354, 3417),
                ),
                (
                    2351,
                    tile(3352, 9753),
                    2352,
                    tile(3352, 9752),
                    tile(3370, 3427),
                ),
            ]
        };
        for (winch, landing, rope, rope_pos, surface) in cases {
            object(&mut w, winch, 1);
            assert_eq!(w.players[U].position, landing);
            let adjacent = tile(rope_pos.x, rope_pos.y + 1);
            if w.players[U].position != adjacent {
                assert!(w.set_walk_target(U, adjacent.x, adjacent.y, false));
                ticks(&mut w, 3);
            }
            assert_eq!(w.players[U].position, adjacent);
            assert!(w.object_action(U, rope_pos.x, rope_pos.y));
            assert_eq!(
                w.players[U]
                    .digsite_trial
                    .menu
                    .as_ref()
                    .and_then(|m| m.object),
                Some((rope, rope_pos))
            );
            w.dialogue_choice(U, 0);
            assert_eq!(w.players[U].position, surface);
        }
    }
}
