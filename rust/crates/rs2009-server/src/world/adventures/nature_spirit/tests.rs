use super::*;
use rs2009_db::saves::{ItemStack, PlayerSave};
const U: &str = "naturequest";
fn world() -> WorldState {
    let mut w = WorldState::new(Default::default(), rs2009_db::Db::open_in_memory().unwrap());
    w.props.xp_rates_enabled = false;
    w.props.default_xp_rate = 1.0;
    w.login_player(U, "pw").unwrap();
    let p = w.players.get_mut(U).unwrap();
    p.inventory.clear();
    p.skills = crate::skills::SkillSet::from_xp([14_000_000; 24]);
    p.current_hp = 99;
    p.prayer_points = 99;
    p.quests.insert(3, 100);
    p.quests.insert(204, 100);
    w
}
fn give(w: &mut WorldState, id: u16, n: u32) {
    for _ in 0..n {
        assert!(w.players.get_mut(U).unwrap().add_item(id, 1));
    }
}
fn stage(w: &WorldState) -> u8 {
    w.players[U].stage(q::ID)
}
fn talk(w: &mut WorldState, id: u16, choice: u8) {
    let n = w.npcs.iter().find(|n| n.npc_id == id && n.alive()).unwrap();
    let (index, pos) = (n.index, n.position);
    w.players.get_mut(U).unwrap().position = Position {
        x: pos.x - 1,
        ..pos
    };
    assert!(w.talk_to(U, index), "talk {id}");
    w.dialogue_choice(U, choice);
}
fn object(w: &mut WorldState, id: u16, z: u8) {
    let (s, _) = q::OBJECTS
        .iter()
        .find(|(s, p)| s.id == id && *p == z)
        .unwrap();
    w.players.get_mut(U).unwrap().position = Position {
        x: s.x - 1,
        y: s.y,
        plane: z,
    };
    assert!(w.object_action(U, s.x, s.y), "object {id}");
}
fn check(w: &mut WorldState, id: u16) {
    let slot = w.players[U]
        .inventory
        .iter()
        .position(|s| s.id == id)
        .unwrap() as u8;
    assert!(w.item_action(U, slot, packets::item_action::CHECK));
}
fn relog(w: &mut WorldState) {
    w.logout_player(U).unwrap();
    w.login_player(U, "pw").unwrap();
}
fn equip_amulet(w: &mut WorldState) {
    talk(w, 458, 0);
    let slot = w.players[U]
        .inventory
        .iter()
        .position(|s| s.id == 552)
        .unwrap() as u8;
    assert!(w.item_action(U, slot, packets::item_action::EQUIP));
}
fn bloom(w: &mut WorldState, scroll: bool) {
    w.players.get_mut(U).unwrap().position = tile(3447, 3402);
    check(w, if scroll { 2968 } else { 2963 });
}
fn harvest(w: &mut WorldState, base: u16) {
    let (s, z) = q::OBJECTS.iter().find(|(s, _)| s.id == base).unwrap();
    w.players.get_mut(U).unwrap().position = Position {
        x: s.x - 1,
        y: s.y,
        plane: *z,
    };
    assert!(w.object_action(U, s.x, s.y));
}
fn reveal(w: &mut WorldState) -> (u16, u64) {
    talk(w, 1052, 0);
    w.players[U].nature_spirit_ghast.unwrap()
}
fn kill(w: &mut WorldState, index: u16) {
    let n = w.npcs.iter_mut().find(|n| n.index == index).unwrap();
    n.hp = 1;
    let pos = n.position;
    let p = w.players.get_mut(U).unwrap();
    p.position = Position {
        x: pos.x - 1,
        ..pos
    };
    p.combat_cooldown = 0;
    assert!(w.attack_npc(U, index));
    for _ in 0..200 {
        w.tick_count += 1;
        w.tick_players();
        w.tick_combat();
        w.prepare_npc_impacts();
        if w.players[U].nature_spirit_ghast.is_none() {
            return;
        }
    }
    panic!("ghast did not die");
}

#[test]
fn nature_spirit_public_original_route_supplies_relog_combat_and_once_rewards() {
    let mut w = world();
    talk(&mut w, 7707, 1);
    assert_eq!(stage(&w), 0);
    talk(&mut w, 7707, 0);
    assert_eq!(stage(&w), 5);
    assert_eq!(w.players[U].inventory_count(2327), 3);
    assert_eq!(w.players[U].inventory_count(2323), 3);
    relog(&mut w);
    talk(&mut w, 7707, 0);
    assert_eq!(stage(&w), 10);
    talk(&mut w, 1050, 0);
    assert_eq!(stage(&w), 15);
    talk(&mut w, 1050, 0);
    assert_eq!(stage(&w), 15, "amulet must be worn");
    equip_amulet(&mut w);
    talk(&mut w, 1050, 0);
    assert_eq!(stage(&w), 20);
    object(&mut w, 62300, 0);
    assert_eq!(w.players[U].inventory_count(2966), 1);
    talk(&mut w, 1050, 0);
    assert_eq!(stage(&w), 25);
    assert_eq!(
        w.players[U].inventory_count(2966),
        1,
        "source retains mirror"
    );
    object(&mut w, 3517, 0);
    check(&mut w, 2967);
    talk(&mut w, 1050, 0);
    assert_eq!(stage(&w), 30);
    assert_eq!(w.players[U].inventory_count(2967), 0);
    talk(&mut w, 1050, 0);
    assert_eq!(stage(&w), 35);
    let scroll = w.players[U].inventory_count(2968);
    bloom(&mut w, true);
    assert_eq!(
        w.players[U].inventory_count(2968),
        scroll,
        "blessing is required"
    );
    talk(&mut w, 7707, 0);
    assert_eq!(stage(&w), 40);
    talk(&mut w, 7707, 0);
    assert_eq!(stage(&w), 45);
    bloom(&mut w, true);
    assert_eq!(w.players[U].inventory_count(2969), 1);
    harvest(&mut w, 3508);
    talk(&mut w, 1050, 0);
    assert_eq!(stage(&w), 50);
    object(&mut w, 3527, 0);
    w.dialogue_choice(U, 0);
    object(&mut w, 3529, 0);
    w.dialogue_choice(U, 0);
    relog(&mut w);
    assert!(w.players[U].nature_spirit.fungus_placed);
    assert!(w.players[U].nature_spirit.card_placed);
    talk(&mut w, 1050, 0);
    assert_eq!(stage(&w), 50, "faith requires exact tile");
    let index = w.npcs.iter().find(|n| n.npc_id == 1050).unwrap().index;
    w.players.get_mut(U).unwrap().position = tile(3440, 3335);
    assert!(w.talk_to(U, index));
    w.dialogue_choice(U, 0);
    assert_eq!(stage(&w), 55);
    object(&mut w, 3516, 0);
    assert_eq!(w.players[U].position.plane, 0);
    object(&mut w, 3520, 0);
    w.dialogue_choice(U, 0);
    assert_eq!(stage(&w), 60);
    assert_eq!(w.players[U].position.plane, 1);
    talk(&mut w, 1051, 0);
    assert_eq!(stage(&w), 65);
    // The normal source mould and silver recipe work before any reward handout.
    give(&mut w, 995, 10);
    talk(&mut w, 545, 0);
    assert_eq!(w.players[U].inventory_count(2976), 1);
    give(&mut w, 1265, 1);
    object(&mut w, 2100, 0);
    assert_eq!(w.players[U].inventory_count(442), 1);
    object(&mut w, 11009, 0);
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].inventory_count(2355), 1);
    object(&mut w, 11009, 0);
    w.dialogue_choice(U, 2);
    assert_eq!(w.players[U].inventory_count(2961), 1);
    talk(&mut w, 1051, 0);
    assert_eq!(stage(&w), 70);
    assert_eq!(w.players[U].inventory_count(2963), 1);
    talk(&mut w, 1051, 0);
    assert_eq!(stage(&w), 75);
    for _ in 0..3 {
        bloom(&mut w, false);
        harvest(&mut w, 3508);
    }
    check(&mut w, 2957);
    assert_eq!(w.players[U].inventory_count(2958), 3);
    for killed in 1..=3 {
        let (index, _) = reveal(&mut w);
        kill(&mut w, index);
        assert_eq!(w.players[U].nature_spirit.ghasts_killed, killed);
        relog(&mut w);
    }
    assert_eq!(w.players[U].inventory_count(2958), 0);
    assert_eq!(w.players[U].inventory_count(2957), 1);
    let qp = w.players[U].quest_points;
    let xp = w.players[U].skills.xp;
    talk(&mut w, 1051, 0);
    assert_eq!(stage(&w), 100);
    assert_eq!(w.players[U].quest_points, qp + 2);
    for &(skill, amount) in q::QUEST.xp {
        assert_eq!(w.players[U].skills.xp[skill] - xp[skill], amount);
    }
    let after = w.players[U].skills.xp;
    talk(&mut w, 1051, 0);
    relog(&mut w);
    talk(&mut w, 1051, 0);
    assert_eq!(w.players[U].skills.xp, after);
    assert_eq!(w.players[U].quest_points, qp + 2);
}

#[test]
fn nature_spirit_legacy_migration_preserves_completed_and_resets_partial_only_once() {
    for stage in [0, 1, 5, 10, 11, 75, 100] {
        let mut s = PlayerSave::default();
        s.quests.push((q::ID, stage));
        s.quest_points = 9;
        s.inventory.push(ItemStack {
            id: 2968,
            amount: 1,
        });
        Player::migrate_nature_spirit(&mut s);
        assert!(s.nature_spirit.source_stages);
        assert_eq!(s.quest_points, 9);
        assert_eq!(
            s.quests.iter().find(|q| q.0 == 40).map_or(0, |q| q.1),
            if stage == 100 { 100 } else { 0 }
        );
        assert_eq!(
            s.nature_spirit.ghasts_killed,
            if stage == 100 { 3 } else { 0 }
        );
        s.quests.retain(|q| q.0 != 40);
        s.quests.push((40, 50));
        s.nature_spirit.card_placed = true;
        Player::migrate_nature_spirit(&mut s);
        assert!(s.nature_spirit.card_placed);
        assert!(s.quests.contains(&(40, 50)));
        let json = serde_json::to_string(&s).unwrap();
        let saved: PlayerSave = serde_json::from_str(&json).unwrap();
        assert_eq!(saved.nature_spirit, s.nature_spirit);
    }
}

#[test]
fn nature_spirit_full_pack_rollback_worn_inputs_and_source_charge_values() {
    let mut w = world();
    while w.players[U].inventory.len() < 28 {
        give(&mut w, 1965, 1);
    }
    talk(&mut w, 7707, 0);
    assert_eq!(stage(&w), 0);
    assert_eq!(w.players[U].inventory_count(2327), 0);
    w.players.get_mut(U).unwrap().inventory.truncate(23);
    talk(&mut w, 7707, 0);
    assert_eq!(stage(&w), 0, "six rewards require six free spaces");
    assert_eq!(w.players[U].inventory.len(), 23);
    assert_eq!(w.players[U].inventory_count(2327), 0);
    w.players.get_mut(U).unwrap().inventory.clear();
    w.nature_spirit_stage(U, 65);
    w.players.get_mut(U).unwrap().equipment.push(ItemStack {
        id: 2961,
        amount: 1,
    });
    talk(&mut w, 1051, 0);
    assert_eq!(stage(&w), 65);
    assert_eq!(w.players[U].inventory_count(2963), 0);
    assert_eq!(w.players[U].count_item(2961), 1);
    for (ingredient, charges) in [(2970, 3), (2972, 6), (2974, 9)] {
        let p = w.players.get_mut(U).unwrap();
        p.inventory.clear();
        p.quests.insert(q::ID, 75);
        give(&mut w, 2957, 1);
        give(&mut w, ingredient, 3);
        check(&mut w, 2957);
        assert_eq!(w.players[U].inventory_count(2958), charges);
        assert_eq!(w.players[U].inventory_count(ingredient), 0);
    }
    assert!(
        !w.nature_spirit_items(U, 590, 1511),
        "unrelated recipes always fall through"
    );
}

#[test]
fn nature_spirit_replies_revalidate_generation_range_plane_stage_death_and_amuletequip() {
    for mode in 0..6 {
        let mut w = world();
        w.nature_spirit_stage(U, 20);
        equip_amulet(&mut w);
        give(&mut w, 2966, 1);
        let n = w.npcs.iter().find(|n| n.npc_id == 1050).unwrap();
        let (index, pos) = (n.index, n.position);
        w.players.get_mut(U).unwrap().position = tile(pos.x - 1, pos.y);
        assert!(w.talk_to(U, index));
        match mode {
            0 => *w.npc_generations.entry(index).or_default() += 1,
            1 => w.players.get_mut(U).unwrap().position.x += 20,
            2 => w.players.get_mut(U).unwrap().position.plane = 1,
            3 => {
                w.players.get_mut(U).unwrap().quests.insert(q::ID, 25);
            }
            4 => w.players.get_mut(U).unwrap().current_hp = 0,
            _ => w.players.get_mut(U).unwrap().equipment.clear(),
        }
        w.dialogue_choice(U, 0);
        assert_eq!(stage(&w), if mode == 3 { 25 } else { 20 });
    }
}

#[test]
fn nature_spirit_owned_ghasts_reject_foreign_stale_swings_impacts_kills_and_reused_indices() {
    let mut w = world();
    w.nature_spirit_stage(U, 75);
    give(&mut w, 2958, 3);
    w.login_player("intruder", "pw").unwrap();
    let (index, generation) = reveal(&mut w);
    let pos = w.npcs.iter().find(|n| n.index == index).unwrap().position;
    {
        let p = w.players.get_mut("intruder").unwrap();
        p.position = tile(pos.x - 1, pos.y);
        p.quests.insert(q::ID, 75);
    }
    assert!(!w.attack_npc("intruder", index));
    assert!(w.nature_spirit_can_attack(U, index));
    w.players.get_mut(U).unwrap().position.plane = 1;
    let hp = w.npcs.iter().find(|n| n.index == index).unwrap().hp;
    w.players.get_mut(U).unwrap().combat_target = Some(index);
    w.tick_count += 10;
    w.tick_combat();
    assert_eq!(w.npcs.iter().find(|n| n.index == index).unwrap().hp, hp);
    let spell = rs2009_protocol::magic::SPELLS
        .iter()
        .find(|s| s.name == "Wind Strike")
        .copied()
        .unwrap();
    w.spell_hits.push(crate::world::magic::PendingHit {
        caster: U.into(),
        caster_uid: w.players[U].uid,
        target: index,
        generation,
        spell,
        damage: 45,
        at: w.tick_count,
    });
    w.tick_combat();
    assert_eq!(w.npcs.iter().find(|n| n.index == index).unwrap().hp, hp);
    w.players.get_mut(U).unwrap().position = tile(pos.x - 1, pos.y);
    // A stale delayed projectile with a still-live owner must also be blocked.
    *w.npc_generations.entry(index).or_default() += 1;
    assert!(!w.nature_spirit_can_attack(U, index));
    w.npcs.iter_mut().find(|n| n.index == index).unwrap().hp = 0;
    assert!(w.nature_spirit_defeat("intruder", 1053, pos, index, generation));
    assert_eq!(w.players[U].nature_spirit.ghasts_killed, 0);
    // Old runtime token cannot delete a replacement NPC at this index.
    w.npcs.iter_mut().find(|n| n.index == index).unwrap().hp = 45;
    w.nature_spirit_cleanup(U);
    assert!(w.npcs.iter().any(|n| n.index == index));
    // Valid death credit requires exactly the captured death generation and is replay safe.
    w.players.get_mut(U).unwrap().nature_spirit_ghast = Some((index, generation + 1));
    w.npcs.iter_mut().find(|n| n.index == index).unwrap().hp = 0;
    *w.npc_generations.entry(index).or_default() += 1;
    assert!(w.nature_spirit_defeat(U, 1053, pos, index, generation + 1));
    assert_eq!(w.players[U].nature_spirit.ghasts_killed, 1);
    assert!(w.nature_spirit_defeat(U, 1053, pos, index, generation + 1));
    assert_eq!(w.players[U].nature_spirit.ghasts_killed, 1);
}

#[test]
fn nature_spirit_start_requirements_and_object_replies_cannot_be_bypassed() {
    let mut w = world();
    w.players.get_mut(U).unwrap().quests.remove(&3);
    talk(&mut w, 7707, 0);
    assert_eq!(stage(&w), 0);
    assert_eq!(w.players[U].inventory_count(2327), 0);
    w.players.get_mut(U).unwrap().quests.insert(3, 100);
    // The grotto cannot be entered before the complete ritual.
    object(&mut w, 3516, 0);
    assert_eq!(w.players[U].position.plane, 0);
    w.nature_spirit_stage(U, 50);
    give(&mut w, 2970, 1);
    object(&mut w, 3527, 0);
    w.players.get_mut(U).unwrap().position.x += 10;
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].inventory_count(2970), 1);
    assert!(!w.players[U].nature_spirit.fungus_placed);
    object(&mut w, 3527, 0);
    w.dialogue_choice(U, 0);
    assert!(w.players[U].nature_spirit.fungus_placed);
    give(&mut w, 2970, 1);
    object(&mut w, 3527, 0);
    w.dialogue_choice(U, 0);
    assert_eq!(
        w.players[U].inventory_count(2970),
        1,
        "placed components are not consumed twice"
    );
    w.nature_spirit_stage(U, 55);
    object(&mut w, 3516, 0);
    object(&mut w, 3520, 0);
    w.players.get_mut(U).unwrap().current_hp = 0;
    w.dialogue_choice(U, 0);
    assert_eq!(stage(&w), 55);
}

#[test]
fn nature_spirit_bloom_no_prayer_failed_location_bank_recovery_and_last_charge_fullpack() {
    let mut w = world();
    w.nature_spirit_stage(U, 45);
    give(&mut w, 2968, 1);
    w.players.get_mut(U).unwrap().prayer_points = 0;
    bloom(&mut w, true);
    assert_eq!(w.players[U].inventory_count(2968), 1);
    assert_eq!(w.players[U].inventory_count(2969), 0);
    w.players.get_mut(U).unwrap().prayer_points = 20;
    w.players.get_mut(U).unwrap().position = tile(3420, 3340);
    check(&mut w, 2968);
    assert_eq!(w.players[U].inventory_count(2968), 1);
    assert!((17..=19).contains(&w.players[U].prayer_points));
    let spell = w.players.get_mut(U).unwrap().inventory.pop().unwrap();
    w.players.get_mut(U).unwrap().bank.push(spell);
    equip_amulet(&mut w);
    talk(&mut w, 1050, 2);
    assert_eq!(
        w.players[U].inventory_count(2968),
        0,
        "banked scroll prevents duplicate recovery"
    );
    w.players.get_mut(U).unwrap().bank.clear();
    talk(&mut w, 1050, 2);
    assert_eq!(w.players[U].inventory_count(2968), 1);
    let p = w.players.get_mut(U).unwrap();
    p.inventory.clear();
    p.quests.insert(q::ID, 75);
    give(&mut w, 2958, 1);
    while w.players[U].inventory.len() < 28 {
        give(&mut w, 1965, 1);
    }
    let (index, _) = reveal(&mut w);
    assert_eq!(w.players[U].inventory_count(2957), 1);
    assert_eq!(
        w.players[U].inventory.len(),
        28,
        "last charge frees the empty pouch's slot"
    );
    w.players.get_mut(U).unwrap().position = tile(3200, 3200);
    w.nature_spirit_tick();
    assert!(w.players[U].nature_spirit_ghast.is_none());
    assert!(w.npcs.iter().any(|n| n.index == index && !n.alive()));
    w.prepare_npc_impacts();
    w.step_tick();
    assert!(!w.npcs.iter().any(|n| n.index == index));
    assert_eq!(w.players[U].inventory_count(2958), 0);
}

#[test]
fn nature_spirit_rewards_obey_world_rate_and_do_not_replay() {
    let mut w = world();
    w.props.xp_rates_enabled = true;
    w.props.default_xp_rate = 2.0;
    w.nature_spirit_stage(U, 75);
    w.players.get_mut(U).unwrap().nature_spirit.ghasts_killed = 3;
    let before = w.players[U].skills.xp;
    talk(&mut w, 1051, 0);
    for &(skill, xp) in q::QUEST.xp {
        assert_eq!(w.players[U].skills.xp[skill] - before[skill], xp * 2);
    }
    let after = w.players[U].skills.xp;
    talk(&mut w, 1051, 0);
    assert_eq!(w.players[U].skills.xp, after);
}

#[test]
fn nature_spirit_poison_death_keeps_real_index_generation_and_owner_credit() {
    let mut w = world();
    w.nature_spirit_stage(U, 75);
    give(&mut w, 2958, 1);
    let (index, _) = reveal(&mut w);
    let uid = w.players[U].uid;
    let prayer = w.players[U].skills.xp[packets::skill_id::PRAYER];
    let n = w.npcs.iter_mut().find(|n| n.index == index).unwrap();
    n.hp = 1;
    n.poison_severity = 60;
    n.poison_ticks = 1;
    n.poison_owner = Some(uid);
    w.tick_npcs();
    assert_eq!(w.players[U].nature_spirit.ghasts_killed, 1);
    assert_eq!(
        w.players[U].skills.xp[packets::skill_id::PRAYER],
        prayer + 30
    );
    assert!(w.players[U].nature_spirit_ghast.is_none());
    assert!(w.npcs.iter().any(|n| n.index == index && !n.alive()));
    w.prepare_npc_impacts();
    w.step_tick();
    assert!(!w.npcs.iter().any(|n| n.index == index));
}

#[test]
fn nature_spirit_supply_menus_preserve_normal_shop_and_furnace_operations() {
    let mut w = world();
    give(&mut w, 995, 100);
    talk(&mut w, 545, 2);
    let shop = crate::shops::shop_of_npc(545).unwrap();
    assert_eq!(w.players[U].shop_open, Some(shop));
    let npc = w
        .npcs
        .iter()
        .find(|n| n.npc_id == 545 && n.alive())
        .unwrap()
        .index;
    assert!(w.shop_action(U, npc, 1755, 1, true));
    assert_eq!(w.players[U].inventory_count(1755), 1);
    give(&mut w, 442, 1);
    give(&mut w, 436, 1);
    give(&mut w, 438, 1);
    object(&mut w, 11009, 0);
    w.dialogue_choice(U, 4);
    assert_eq!(w.players[U].inventory_count(2349), 1);
    assert_eq!(w.players[U].inventory_count(442), 1);
    give(&mut w, 444, 1);
    object(&mut w, 11009, 0);
    w.dialogue_choice(U, 3);
    assert_eq!(
        w.players[U].dialogue.map(|(_, q, n)| (q, n)),
        Some((32, 110))
    );
    w.dialogue_choice(U, 0);
    w.step_tick();
    w.step_tick();
    assert_eq!(w.players[U].inventory_count(2357), 1);
    assert_eq!(w.players[U].inventory_count(442), 1);
}
