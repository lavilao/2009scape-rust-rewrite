use super::*;
const U: &str = "kandarinservices";
fn world() -> WorldState {
    let mut w = WorldState::new(Default::default(), rs2009_db::Db::open_in_memory().unwrap());
    w.login_player(U, "pw").unwrap();
    w.players.get_mut(U).unwrap().inventory.clear();
    w
}
fn give(w: &mut WorldState, id: u16, n: u32) {
    for _ in 0..if Player::stackable(id) { 1 } else { n } {
        assert!(w
            .players
            .get_mut(U)
            .unwrap()
            .add_item(id, if Player::stackable(id) { n } else { 1 }));
    }
}
fn complete(w: &mut WorldState, id: u8) {
    w.players
        .get_mut(U)
        .unwrap()
        .quests
        .insert(id, STAGE_COMPLETE);
}
fn talk(w: &mut WorldState, id: u16) {
    let n = w.npcs.iter().find(|n| n.npc_id == id && n.alive()).unwrap();
    let (index, pos) = (n.index, n.position);
    w.players.get_mut(U).unwrap().position = Position {
        x: pos.x - 1,
        ..pos
    };
    assert!(w.talk_to(U, index));
}
fn select(w: &mut WorldState, n: u8) {
    w.dialogue_choice(U, n);
}
fn relog(w: &mut WorldState) {
    w.logout_player(U).unwrap();
    w.login_player(U, "pw").unwrap();
}
fn sand(w: &WorldState) -> u32 {
    w.players[U]
        .bank
        .iter()
        .filter(|s| s.id == 1783)
        .map(|s| s.amount)
        .sum()
}
fn fill(w: &mut WorldState) {
    while w.players[U].inventory.len() < Player::INVENTORY_CAPACITY {
        give(w, 1965, 1);
    }
}
#[test]
fn bert_quest_gate_daily_delivery_replay_relogin_and_next_day() {
    let mut w = world();
    talk(&mut w, BERT.0);
    select(&mut w, 0);
    assert_eq!(sand(&w), 0);
    assert_eq!(w.players[U].activities.bert_next, 0);
    complete(&mut w, 62);
    fill(&mut w); // Service delivers to bank even when the pack is full.
    talk(&mut w, BERT.0);
    select(&mut w, 0);
    assert_eq!(sand(&w), 84);
    select(&mut w, 0);
    assert_eq!(sand(&w), 84);
    relog(&mut w);
    assert_eq!(w.players[U].activities.bert_next, (today() + 1) * 86_400);
    talk(&mut w, BERT.0);
    select(&mut w, 0);
    assert_eq!(sand(&w), 84);
    // Advance only the persisted fixture day, retaining the public action path.
    w.players.get_mut(U).unwrap().activities.bert_next = today() * 86_400;
    talk(&mut w, BERT.0);
    select(&mut w, 0);
    assert_eq!(sand(&w), 168);
}
#[test]
fn bert_full_bank_and_overflow_do_not_spend_daily_entitlement() {
    let mut w = world();
    complete(&mut w, 62);
    w.players.get_mut(U).unwrap().bank = (0..packets::BANK_CAPACITY)
        .map(|i| ItemStack {
            id: 20_000 + i as u16,
            amount: 1,
        })
        .collect();
    talk(&mut w, BERT.0);
    select(&mut w, 0);
    assert_eq!(w.players[U].activities.bert_next, 0);
    w.players.get_mut(U).unwrap().bank[0] = ItemStack {
        id: 1783,
        amount: u32::MAX - 83,
    };
    talk(&mut w, BERT.0);
    select(&mut w, 0);
    assert_eq!(w.players[U].activities.bert_next, 0);
    w.players.get_mut(U).unwrap().bank[0].amount = 1;
    talk(&mut w, BERT.0);
    select(&mut w, 0);
    assert_eq!(sand(&w), 85); // Existing bank stack works even with no free slot.
}
#[test]
fn four_staffs_charge_once_require_materials_and_survive_full_pack() {
    for (choice, &(basic, enchanted)) in STAFFS.iter().enumerate() {
        let mut w = world();
        give(&mut w, basic, 1);
        give(&mut w, 995, 80_000);
        talk(&mut w, THORMAC.0);
        select(&mut w, choice as u8);
        assert_eq!(w.players[U].count_item(enchanted), 0);
        complete(&mut w, 60);
        fill(&mut w);
        talk(&mut w, THORMAC.0);
        select(&mut w, choice as u8);
        assert_eq!(w.players[U].count_item(enchanted), 1);
        assert_eq!(w.players[U].count_item(basic), 0);
        assert_eq!(w.players[U].count_item(995), 40_000);
        select(&mut w, choice as u8);
        assert_eq!(w.players[U].count_item(995), 40_000);
        relog(&mut w);
        talk(&mut w, THORMAC.0);
        select(&mut w, choice as u8);
        assert_eq!(w.players[U].count_item(995), 40_000);
    }
}
#[test]
fn staff_insufficient_funds_invalid_choice_and_remote_reply_are_atomic() {
    let mut w = world();
    complete(&mut w, 60);
    give(&mut w, STAFFS[0].0, 1);
    give(&mut w, 995, 39_999);
    let original = w.players[U].inventory.clone();
    talk(&mut w, THORMAC.0);
    select(&mut w, 0);
    assert_eq!(w.players[U].inventory, original);
    give(&mut w, 995, 1);
    talk(&mut w, THORMAC.0);
    select(&mut w, 255);
    assert_eq!(w.players[U].count_item(STAFFS[0].1), 0);
    talk(&mut w, THORMAC.0);
    w.players.get_mut(U).unwrap().position = tile(3200, 3200);
    select(&mut w, 0);
    assert_eq!(w.players[U].count_item(995), 40_000);
    assert_eq!(w.players[U].count_item(STAFFS[0].1), 0);
}
#[test]
fn cannon_set_gate_space_funds_and_duplicate_reply() {
    let mut w = world();
    give(&mut w, 995, 1_500_000);
    talk(&mut w, NULODION.0);
    select(&mut w, 0);
    assert_eq!(w.players[U].count_item(6), 0);
    complete(&mut w, 64);
    fill(&mut w);
    let original = w.players[U].inventory.clone();
    talk(&mut w, NULODION.0);
    select(&mut w, 0);
    assert_eq!(w.players[U].inventory, original);
    w.players
        .get_mut(U)
        .unwrap()
        .inventory
        .retain(|s| s.id != 1965);
    talk(&mut w, NULODION.0);
    select(&mut w, 0);
    for id in PARTS {
        assert_eq!(w.players[U].count_item(id), 1);
    }
    assert_eq!(w.players[U].count_item(995), 750_000);
    select(&mut w, 0);
    assert_eq!(w.players[U].count_item(995), 750_000);
    relog(&mut w);
    for id in PARTS {
        assert_eq!(w.players[U].count_item(id), 1);
    }
    w.players.get_mut(U).unwrap().inventory.clear();
    give(&mut w, 995, 749_999);
    talk(&mut w, NULODION.0);
    select(&mut w, 0);
    assert_eq!(w.players[U].count_item(995), 749_999);
}
#[test]
fn cannon_individual_parts_share_shop_stock_price_and_restock() {
    let mut w = world();
    complete(&mut w, 64);
    give(&mut w, 995, 3_000_000);
    let shop = crate::shops::shop_of_npc(209).unwrap();
    for (choice, id) in PARTS.into_iter().enumerate() {
        let before = w.players[U].count_item(995);
        talk(&mut w, NULODION.0);
        select(&mut w, 1);
        select(&mut w, choice as u8);
        assert_eq!(w.players[U].count_item(id), 1);
        assert_eq!(before - w.players[U].count_item(995), 187_500);
        assert_eq!(w.shop_main_stock(shop, id), 4);
        select(&mut w, choice as u8);
        assert_eq!(w.players[U].count_item(id), 1);
    }
    let before = w.players[U].count_item(995);
    talk(&mut w, NULODION.0);
    select(&mut w, 1);
    select(&mut w, 0);
    assert_eq!(before - w.players[U].count_item(995), 198_750);
    w.shop_sold.insert((shop, 6), 5);
    talk(&mut w, NULODION.0);
    select(&mut w, 1);
    select(&mut w, 0);
    assert_eq!(w.players[U].count_item(6), 2);
    w.tick_count = 100;
    w.tick_shops();
    assert_eq!(w.shop_main_stock(shop, 6), 1);
}
#[test]
fn tunnel_and_west_gates_require_completed_quest_both_directions_and_relogin() {
    for &(id, x, y, dx, dy, quest) in &LINKS {
        let mut w = world();
        assert!(w
            .objects
            .iter()
            .any(|o| o.obj_id == id && o.position == tile(x, y)));
        let start = tile(x, y + 1);
        w.players.get_mut(U).unwrap().position = start;
        assert!(w.object_action(U, x, y));
        assert_eq!(w.players[U].position, start);
        w.players.get_mut(U).unwrap().quests.insert(quest, 1);
        assert!(w.object_action(U, x, y));
        assert_eq!(w.players[U].position, start);
        complete(&mut w, quest);
        relog(&mut w);
        w.players.get_mut(U).unwrap().position = start;
        assert!(w.object_action(U, x, y));
        assert_eq!(w.players[U].position, tile(dx, dy));
        // Replaying the source click cannot teleport us back or bypass proximity.
        w.object_action(U, x, y);
        assert_eq!(w.players[U].position, tile(dx, dy));
    }
}

#[test]
fn source_cannon_shop_cannot_bypass_gate_or_proximity() {
    let mut w = world();
    let shop = crate::shops::shop_of_npc(209).unwrap();
    let n = w
        .npcs
        .iter()
        .find(|n| n.npc_id == 209 && n.alive())
        .unwrap();
    let (index, pos) = (n.index, n.position);
    give(&mut w, 995, 1_000_000);
    // Simulate an already-open panel surviving a quest/proximity change.
    w.players.get_mut(U).unwrap().position = pos;
    w.players.get_mut(U).unwrap().shop_open = Some(shop);
    assert!(!w.shop_action(U, index, 6, 1, true));
    assert_eq!(w.players[U].count_item(6), 0);
    complete(&mut w, 64);
    w.players.get_mut(U).unwrap().position = tile(3200, 3200);
    assert!(!w.shop_action(U, index, 6, 1, true));
    assert_eq!(w.players[U].count_item(6), 0);
    w.players.get_mut(U).unwrap().position = pos;
    assert!(w.shop_action(U, index, 6, 1, true));
    assert_eq!(w.players[U].count_item(6), 1);
}

#[test]
fn cannon_part_failed_exchange_preserves_money_and_stock() {
    let mut w = world();
    complete(&mut w, 64);
    give(&mut w, 995, 187_499);
    let shop = crate::shops::shop_of_npc(209).unwrap();
    talk(&mut w, NULODION.0);
    select(&mut w, 1);
    select(&mut w, 0);
    assert_eq!(w.players[U].count_item(995), 187_499);
    assert_eq!(w.shop_main_stock(shop, 6), 5);
    give(&mut w, 995, 100_000);
    fill(&mut w);
    let before = w.players[U].inventory.clone();
    talk(&mut w, NULODION.0);
    select(&mut w, 1);
    select(&mut w, 0);
    assert_eq!(w.players[U].inventory, before);
    assert_eq!(w.shop_main_stock(shop, 6), 5);
}

#[test]
fn cannon_shop_panel_and_transaction_use_the_same_source_price() {
    let mut w = world();
    let shop = crate::shops::shop_of_npc(209).unwrap();
    let n = w
        .npcs
        .iter()
        .find(|n| n.npc_id == 209 && n.alive())
        .unwrap();
    let (index, pos) = (n.index, n.position);
    w.players.get_mut(U).unwrap().position = pos;
    w.open_shop(U, shop, index);
    assert_eq!(w.players[U].shop_open, None);
    complete(&mut w, 64);
    give(&mut w, 995, 1_000_000);
    w.open_shop(U, shop, index);
    let price = |w: &WorldState| {
        w.shop_entries(shop)
            .into_iter()
            .find(|e| e.item_id == 6)
            .unwrap()
            .price
    };
    assert_eq!(price(&w), 187_500);
    assert!(w.shop_action(U, index, 6, 1, true));
    assert_eq!(price(&w), 198_750);
    assert!(!w.shop_action(U, u16::MAX, 6, 1, true));
    assert_eq!(w.players[U].count_item(995), 812_500);
    assert!(w.shop_action(U, index, 6, 1, true));
    assert_eq!(w.players[U].count_item(995), 613_750);
}

#[test]
fn equipped_staff_is_not_consumable_for_enchantment() {
    let mut w = world();
    complete(&mut w, 60);
    give(&mut w, 995, 80_000);
    w.players.get_mut(U).unwrap().equipment.push(ItemStack {
        id: 1397,
        amount: 1,
    });
    talk(&mut w, THORMAC.0);
    select(&mut w, 0);
    assert_eq!(w.players[U].inventory_count(1405), 0);
    assert_eq!(w.players[U].inventory_count(995), 80_000);
    assert_eq!(
        w.players[U]
            .equipment
            .iter()
            .filter(|s| s.id == 1397)
            .count(),
        1
    );
}
