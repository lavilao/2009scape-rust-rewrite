use super::*;
const U: &str = "gertrudequest";
fn world() -> WorldState {
    let mut w = WorldState::new(Default::default(), rs2009_db::Db::open_in_memory().unwrap());
    w.props.xp_rates_enabled = false;
    w.props.default_xp_rate = 1.0;
    w.login_player(U, "pw").unwrap();
    w.players.get_mut(U).unwrap().inventory.clear();
    w
}
fn give(w: &mut WorldState, id: u16, n: u32) {
    assert!(w.players.get_mut(U).unwrap().add_item(id, n));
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
fn object(w: &mut WorldState, id: u16) {
    let (s, plane) = q::OBJECTS.iter().find(|(s, _)| s.id == id).unwrap();
    w.players.get_mut(U).unwrap().position = Position {
        x: s.x + 1,
        y: s.y,
        plane: *plane,
    };
    assert!(w.object_action(U, s.x, s.y));
}
fn relog(w: &mut WorldState) {
    w.logout_player(U).unwrap();
    w.login_player(U, "pw").unwrap();
}
fn combine(w: &mut WorldState, a: u16, b: u16) {
    let pack = &w.players[U].inventory;
    let a = pack.iter().position(|s| s.id == a).unwrap() as u8;
    let b = pack.iter().position(|s| s.id == b).unwrap() as u8;
    assert!(w.use_item_on_item(U, a, b));
}
fn fill(w: &mut WorldState) {
    while w.players[U].inventory.len() < Player::INVENTORY_CAPACITY {
        give(w, 1965, 1);
    }
}
fn kittens(w: &WorldState) -> u32 {
    w.players[U]
        .inventory
        .iter()
        .chain(&w.players[U].bank)
        .filter(|s| (1555..=1560).contains(&s.id))
        .map(|s| s.amount)
        .sum()
}
#[test]
fn full_source_flow_real_hooks_relog_and_single_reward() {
    let mut w = world();
    talk(&mut w, 780, 1);
    assert_eq!(w.players[U].stage(27), 0);
    talk(&mut w, 780, 0);
    assert_eq!(w.players[U].stage(27), 10);
    talk(&mut w, 781, 0);
    assert_eq!(w.players[U].stage(27), 10);
    give(&mut w, 995, 100);
    talk(&mut w, 783, 0);
    assert_eq!(w.players[U].stage(27), 20);
    assert_eq!(w.players[U].count_item(995), 0);
    object(&mut w, 31149);
    assert_eq!(w.players[U].position, tile(3295, 3498));
    w.players.get_mut(U).unwrap().position = tile(3295, 3498);
    assert!(w.object_action(U, 3295, 3498));
    assert_eq!(w.players[U].position, tile(3296, 3498));
    object(&mut w, 1747);
    assert_eq!(w.players[U].position.plane, 1);
    talk(&mut w, 2997, 0);
    assert_eq!(w.players[U].stage(27), 20);
    give(&mut w, 1927, 1);
    fill(&mut w);
    talk(&mut w, 2997, 0);
    assert_eq!(w.players[U].stage(27), 30);
    assert_eq!(w.players[U].count_item(1927), 0);
    assert_eq!(w.players[U].count_item(1925), 1);
    // Full pack exchanged the milk for its empty bucket atomically.
    w.players
        .get_mut(U)
        .unwrap()
        .inventory
        .retain(|s| s.id != 1965);
    object(&mut w, 31155);
    give(&mut w, 327, 1);
    combine(&mut w, 327, 1573);
    assert_eq!(w.players[U].count_item(1552), 1);
    relog(&mut w);
    assert_eq!(w.players[U].stage(27), 30);
    talk(&mut w, 2997, 0);
    assert_eq!(w.players[U].stage(27), 40);
    object(&mut w, 1746);
    assert_eq!(w.players[U].position.plane, 0);
    for _ in 0..200 {
        object(&mut w, 2620);
        if w.players[U].stage(27) == 50 {
            break;
        }
    }
    assert_eq!(w.players[U].stage(27), 50);
    assert_eq!(w.players[U].count_item(13236), 1);
    relog(&mut w);
    assert_eq!(w.players[U].stage(27), 50);
    assert!(w.players[U].gertrude.kitten_heard);
    talk(&mut w, 2997, 0);
    assert_eq!(w.players[U].stage(27), 60);
    assert_eq!(w.players[U].count_item(13236), 0);
    relog(&mut w);
    let qp = w.players[U].quest_points;
    let xp = w.players[U].skills.xp[packets::skill_id::COOKING];
    talk(&mut w, 780, 0);
    assert_eq!(w.players[U].stage(27), 100);
    assert_eq!(w.players[U].quest_points, qp + 1);
    assert_eq!(
        w.players[U].skills.xp[packets::skill_id::COOKING],
        xp + 1525
    );
    assert!(w.players[U].follower.as_ref().is_some_and(|f| f.is_pet()));
    assert_eq!(w.players[U].summoning.cat, Some(Default::default()));
    assert_eq!(kittens(&w), 0);
    assert_eq!(w.players[U].count_item(1897), 1);
    assert_eq!(w.players[U].count_item(2003), 1);
    give(&mut w, 995, 200);
    talk(&mut w, 780, 0);
    assert_eq!(w.players[U].count_item(995), 200);
    assert_eq!(w.players[U].quest_points, qp + 1);
    assert_eq!(
        w.players[U].skills.xp[packets::skill_id::COOKING],
        xp + 1525
    );
}
#[test]
fn crate_recovers_loss_but_never_duplicates_inventory_or_banked_kitten() {
    let mut w = world();
    w.gertrude_stage(U, 40);
    w.players.get_mut(U).unwrap().gertrude.kitten_heard = true;
    fill(&mut w);
    object(&mut w, 2620);
    assert_eq!(w.players[U].stage(27), 40);
    assert!(!w.players[U].owns(13236));
    w.players.get_mut(U).unwrap().inventory.clear();
    // The source also allows searching the mewing-crate NPC.
    talk(&mut w, 767, 0);
    assert_eq!(w.players[U].stage(27), 50);
    object(&mut w, 2620);
    assert_eq!(w.players[U].count_item(13236), 1);
    remove_items(w.players.get_mut(U).unwrap(), 13236, 1);
    w.players.get_mut(U).unwrap().bank.push(ItemStack {
        id: 13236,
        amount: 1,
    });
    object(&mut w, 2620);
    assert_eq!(w.players[U].stage(27), 50);
    assert_eq!(w.players[U].count_item(13236), 0);
    talk(&mut w, 2997, 0);
    assert_eq!(w.players[U].stage(27), 50);
    w.players.get_mut(U).unwrap().bank.clear();
    object(&mut w, 2620);
    assert_eq!(w.players[U].stage(27), 50);
    assert_eq!(w.players[U].count_item(13236), 1);
}
#[test]
fn full_pack_completion_summons_or_banks_kitten_and_drops_food() {
    for occupied in [false, true] {
        let mut w = world();
        w.gertrude_stage(U, 60);
        if occupied {
            w.players.get_mut(U).unwrap().summoning.dog = Some(Default::default());
            w.summon_command(U, Some("dog"), None);
            assert!(w.players[U].follower.is_some());
        }
        fill(&mut w);
        talk(&mut w, 780, 0);
        assert_eq!(w.players[U].stage(27), 100);
        assert_eq!(w.players[U].skills.xp[packets::skill_id::COOKING], 1525);
        assert!(w.ground_items.iter().any(|g| g.item_id == 1897));
        assert!(w.ground_items.iter().any(|g| g.item_id == 2003));
        if occupied {
            assert_eq!(kittens(&w), 1);
            assert!(w.players[U]
                .bank
                .iter()
                .any(|s| (1555..=1560).contains(&s.id)));
            assert!(w.players[U].summoning.cat.is_none());
        } else {
            assert!(w.players[U].summoning.cat.is_some());
            assert_eq!(kittens(&w), 0);
        }
    }
}
#[test]
fn replacements_check_all_kitten_colours_inventory_bank_and_pet_and_cost_once() {
    let mut w = world();
    w.gertrude_stage(U, 100);
    give(&mut w, 995, 500);
    for id in 1555..=1560 {
        give(&mut w, id, 1);
        talk(&mut w, 780, 0);
        assert_eq!(w.players[U].count_item(995), 500);
        remove_items(w.players.get_mut(U).unwrap(), id, 1);
        w.players
            .get_mut(U)
            .unwrap()
            .bank
            .push(ItemStack { id, amount: 1 });
        talk(&mut w, 780, 0);
        assert_eq!(w.players[U].count_item(995), 500);
        w.players.get_mut(U).unwrap().bank.clear();
    }
    w.players.get_mut(U).unwrap().summoning.cat = Some(Default::default());
    w.summon_command(U, Some("cat"), None);
    talk(&mut w, 780, 0);
    assert_eq!(w.players[U].count_item(995), 500);
    w.dismiss_follower(U);
    // Current summoning retains a dismissed pet in the save, also protected.
    talk(&mut w, 780, 0);
    assert_eq!(w.players[U].count_item(995), 500);
    w.players
        .get_mut(U)
        .unwrap()
        .summoning
        .cat
        .as_mut()
        .unwrap()
        .age = 18000;
    talk(&mut w, 780, 0);
    assert_eq!(w.players[U].count_item(995), 400);
    assert!(w.players[U].follower.is_some());
    assert_eq!(w.players[U].summoning.cat.unwrap().age, 0);
    talk(&mut w, 780, 0);
    assert_eq!(w.players[U].count_item(995), 400);
}
#[test]
fn occupied_follower_reward_item_can_be_summoned_later() {
    let mut w = world();
    w.gertrude_stage(U, 60);
    w.players.get_mut(U).unwrap().summoning.dog = Some(Default::default());
    w.summon_command(U, Some("dog"), None);
    talk(&mut w, 780, 0);
    assert_eq!(kittens(&w), 1);
    let slot = w.players[U]
        .inventory
        .iter()
        .position(|s| (1555..=1560).contains(&s.id))
        .unwrap() as u8;
    assert!(w.item_action(U, slot, packets::item_action::SUMMON));
    assert_eq!(kittens(&w), 1);
    w.dismiss_follower(U);
    assert!(w.item_action(U, slot, packets::item_action::SUMMON));
    assert_eq!(kittens(&w), 0);
    assert_eq!(w.players[U].summoning.cat, Some(Default::default()));
    assert!(w.players[U].follower.is_some());
}
#[test]
fn wrong_stage_remote_replies_and_replayed_dialogues_cannot_advance() {
    let mut w = world();
    give(&mut w, 1927, 1);
    give(&mut w, 1552, 1);
    give(&mut w, 13236, 1);
    talk(&mut w, 2997, 0);
    assert_eq!(w.players[U].stage(27), 0);
    talk(&mut w, 780, 0);
    give(&mut w, 995, 100);
    let n = w.npcs.iter().find(|n| n.npc_id == 781).unwrap();
    let (index, pos) = (n.index, n.position);
    w.players.get_mut(U).unwrap().position = pos;
    assert!(w.talk_to(U, index));
    w.players.get_mut(U).unwrap().position = tile(3200, 3200);
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].stage(27), 10);
    assert_eq!(w.players[U].count_item(995), 100);
    talk(&mut w, 781, 0);
    w.gertrude_reply(U, index, 10, 0);
    assert_eq!(w.players[U].stage(27), 20);
    assert_eq!(w.players[U].count_item(995), 0);
    assert_eq!(w.players[U].count_item(1927), 1);
    assert_eq!(w.players[U].count_item(1552), 1);
    assert_eq!(w.players[U].count_item(13236), 1);
}
#[test]
fn source_migration_resets_condensed_progress_preserves_completion_and_defaults() {
    let w = world();
    for stage in [0, 1, 2, 3, 4, 5, 6, 100] {
        let mut save = w.players[U].to_save();
        save.quests = vec![(27, stage)];
        save.gertrude = Default::default();
        let p = Player::from_save(
            1,
            U,
            rs2009_db::accounts::Rights::Player,
            rs2009_db::accounts::IronManMode::None,
            &save,
            0,
        );
        assert_eq!(p.stage(27), if stage == 100 { 100 } else { 0 });
        assert!(p.gertrude.source_stages);
    }
}
