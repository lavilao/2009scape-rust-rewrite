use super::*;
const U: &str = "heroes";
fn world() -> WorldState {
    let mut w = WorldState::new(Default::default(), rs2009_db::Db::open_in_memory().unwrap());
    w.props.xp_rates_enabled = false;
    w.props.default_xp_rate = 1.0;
    w.login_player(U, "pw").unwrap();
    let p = w.players.get_mut(U).unwrap();
    p.inventory.clear();
    p.equipment.clear();
    // Pre-existing account qualifications are fixtures; quest 21 itself is never staged.
    p.skills = crate::skills::SkillSet::from_xp([14_000_000; 24]);
    p.current_hp = 99;
    p.quest_points = 55;
    for &id in q::QUEST.requires {
        p.quests.insert(id, STAGE_COMPLETE);
    }
    assert!(p.add_item(995, 200_000));
    w
}
fn actor(w: &WorldState, id: u16) -> u16 {
    let (s, plane) = q::ACTORS.iter().find(|(s, _)| s.id == id).unwrap();
    w.npcs
        .iter()
        .find(|n| {
            n.npc_id == id
                && n.spawn
                    == Position {
                        x: s.x,
                        y: s.y,
                        plane: *plane,
                    }
        })
        .unwrap()
        .index
}
fn talk(w: &mut WorldState, id: u16, choice: u8) {
    let index = actor(w, id);
    let pos = w.npcs.iter().find(|n| n.index == index).unwrap().position;
    w.players.get_mut(U).unwrap().position = pos;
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
fn equip(w: &mut WorldState, id: u16) {
    let slot = w.players[U]
        .inventory
        .iter()
        .position(|s| s.id == id)
        .unwrap();
    assert!(w.item_action(U, slot as u8, packets::item_action::EQUIP));
}
fn buy(w: &mut WorldState, npc: u16, item: u16, n: u32) {
    let merchant = w.npcs.iter().find(|a| a.npc_id == npc).unwrap();
    let index = merchant.index;
    w.players.get_mut(U).unwrap().position = merchant.position;
    assert!(w.talk_to(U, index));
    if npc == 558 {
        w.dialogue_choice(U, 1);
    }
    for _ in 0..n.div_ceil(10) {
        assert!(
            w.shop_action(U, index, item, n.min(10), true),
            "buy {item} from {npc}"
        );
    }
    assert!(
        carried(&w.players[U], item) >= n,
        "missing purchase {item} from {npc}: need {n}, have {}",
        carried(&w.players[U], item)
    );
}
fn pair(w: &mut WorldState, a: u16, b: u16) {
    let slots = |id| {
        w.players[U]
            .inventory
            .iter()
            .position(|s| s.id == id)
            .unwrap() as u8
    };
    let (a, b) = (slots(a), slots(b));
    assert!(w.use_item_on_item(U, a, b));
}
fn relog(w: &mut WorldState) {
    w.logout_player(U).unwrap();
    w.login_player(U, "pw").unwrap();
}
fn kill(w: &mut WorldState, id: u16) {
    let index = actor(w, id);
    let pos = w.npcs.iter().find(|n| n.index == index).unwrap().position;
    let p = w.players.get_mut(U).unwrap();
    p.position = if id == 792 {
        tile(2780, 3197)
    } else {
        Position {
            x: pos.x + 1,
            ..pos
        }
    };
    p.current_hp = 99;
    assert!(w.attack_npc(U, index), "attack {id}");
    // Exercise normal combat, damage, kill credit and loot callbacks. The Ice
    // Queen can legitimately defeat an unarmed player on unlucky damage rolls,
    // so use food bought before entering her cavern through the normal action.
    for _ in 0..600 {
        if w.players[U].current_hp < 90 {
            if let Some(slot) = w.players[U].inventory.iter().position(|s| s.id == 329) {
                assert!(w.item_action(U, slot as u8, packets::item_action::EAT));
            }
        }
        w.step_tick();
        if !w.npcs.iter().find(|n| n.index == index).unwrap().alive() {
            return;
        }
    }
    let n = w.npcs.iter().find(|n| n.index == index).unwrap();
    panic!(
        "failed to defeat {id}: npc hp {} pos {:?}; player hp {} pos {:?} target {:?} xp {:?}",
        n.hp,
        n.position,
        w.players[U].current_hp,
        w.players[U].position,
        w.players[U].combat_target,
        w.players[U].skills.xp
    );
}
fn pickup(w: &mut WorldState, item: u16) {
    let pos = w
        .ground_items
        .iter()
        .find(|g| g.item_id == item)
        .expect("real combat drop")
        .position;
    w.players.get_mut(U).unwrap().position = pos;
    assert!(w.pickup_item(U, pos.x, pos.y, item));
}
fn start(w: &mut WorldState) {
    talk(w, 796, 0);
    assert_eq!(w.players[U].stage(q::ID), 1);
}
fn feather(w: &mut WorldState) {
    buy(w, 5487, 329, 20);
    buy(w, 519, 1265, 1);
    object(w, 2634);
    assert!(w.players[U].heroes.rock_mined);
    object(w, 55);
    assert_eq!(w.players[U].position, tile(2857, 9957));
    kill(w, 795);
    pickup(w, 1580);
    object(w, 56);
    // Entrana requires putting ALL combat gear in the bank, including the pickaxe.
    let p = w.players.get_mut(U).unwrap();
    let bag = std::mem::take(&mut p.inventory);
    for s in bag {
        if s.id == 1580 || s.id == 995 {
            p.inventory.push(s);
        } else {
            p.bank.push(s);
        }
    }
    object(w, 61506);
    assert_eq!(w.players[U].position, tile(2834, 3334));
    kill(w, 6108);
    let pos = w
        .ground_items
        .iter()
        .find(|g| g.item_id == 1583)
        .unwrap()
        .position;
    w.players.get_mut(U).unwrap().position = pos;
    assert!(!w.pickup_item(U, pos.x, pos.y, 1583));
    assert_eq!(carried(&w.players[U], 1583), 0);
    equip(w, 1580);
    pickup(w, 1583);
    object(w, 61507);
}
fn eel(w: &mut WorldState) {
    talk(w, 558, 0);
    assert_eq!(carried(&w.players[U], 1581), 1);
    buy(w, 558, 307, 1);
    buy(w, 558, 313, 5);
    buy(w, 590, 227, 1);
    // H.A.M. pickpocket table contains grimy harralander: use the real public action.
    object(w, 61538);
    assert_eq!(w.players[U].position, tile(3165, 9618));
    let member = w.npcs.iter().find(|n| n.npc_id == 1714).unwrap();
    let index = member.index;
    let pos = member.position;
    for _ in 0..4000 {
        if carried(&w.players[U], 205) > 0 {
            break;
        }
        let p = w.players.get_mut(U).unwrap();
        p.position = pos;
        p.current_hp = 99;
        p.combat_target = None;
        // Discard incidental thieving loot to keep room for the herb.
        p.inventory
            .retain(|s| matches!(s.id, 995 | 1581 | 307 | 313 | 227 | 205 | 1583));
        w.tick_count += 5;
        assert!(w.pickpocket(U, index));
    }
    let slot = w.players[U]
        .inventory
        .iter()
        .position(|s| s.id == 205)
        .expect("harralander obtainable from existing H.A.M. table");
    assert!(w.item_action(U, slot as u8, packets::item_action::CLEAN));
    object(w, 61539);
    pair(w, 227, 255);
    assert_eq!(carried(&w.players[U], 97), 1);
    pair(w, 97, 1581);
    assert_eq!(carried(&w.players[U], 1582), 1);
    pair(w, 307, 1582);
    assert_eq!(carried(&w.players[U], 1585), 1);
    assert_eq!(carried(&w.players[U], 229), 1);
    object(w, 554);
    talk(w, 800, 0);
    assert_eq!(carried(&w.players[U], 2148), 1);
    object(w, 669);
    let range = w
        .objects
        .iter()
        .find(|o| o.obj_id == crate::world::OBJECT_RANGE)
        .unwrap()
        .position;
    w.players.get_mut(U).unwrap().position = range;
    assert!(w.object_action(U, range.x, range.y));
    assert_eq!(carried(&w.players[U], 2149), 1);
}
fn heist(w: &mut WorldState) {
    object(w, 61504);
    talk(w, 644, 0);
    object(w, 61505);
    talk(w, 189, 0);
    talk(w, 789, 0);
    assert!(!w.players[U].heroes.grubor);
    talk(w, 789, 1);
    object(w, 2626);
    talk(w, 1884, 0);
    assert_eq!(w.players[U].stage(q::ID), 3);
    talk(w, 788, 0);
    assert!(!w.players[U].heroes.garv);
    object(w, 61508);
    assert_eq!(w.players[U].position.plane, 1);
    buy(w, 536, 1165, 1);
    object(w, 61509);
    buy(w, 542, 1077, 1);
    buy(w, 549, 1125, 1);
    for id in [1165, 1125, 1077] {
        equip(w, id);
    }
    talk(w, 788, 0);
    assert_eq!(w.players[U].stage(q::ID), 4);
    object(w, 2627);
    talk(w, 792, 0);
    assert_eq!(carried(&w.players[U], 1584), 0);
    assert_eq!(carried(&w.players[U], 1586), 1);
    object(w, 2636);
    talk(w, 793, 0);
    object(w, 2628);
    talk(w, 794, 0);
    object(w, 2629);
    object(w, 2622);
    assert!(w.players[U].heroes.side_door);
    relog(w);
    assert!(w.players[U].heroes.cupboard && w.players[U].heroes.side_door);
    let index = actor(w, 792);
    assert!(!w.attack_npc(U, index), "ranged weapon required");
    buy(w, 550, 841, 1);
    buy(w, 550, 882, 200);
    equip(w, 841);
    equip(w, 882);
    // A bow with autocast selected still produces magic, which cannot bypass
    // the source ranged requirement, including changes after an attack click.
    w.players.get_mut(U).unwrap().position = tile(2780, 3197);
    w.players.get_mut(U).unwrap().spell = 0;
    assert!(!w.attack_npc(U, index));
    w.players.get_mut(U).unwrap().spell = u8::MAX;
    assert!(w.attack_npc(U, index));
    let hp = w.npcs.iter().find(|n| n.index == index).unwrap().hp;
    w.players.get_mut(U).unwrap().spell = 0;
    w.step_tick();
    assert_eq!(w.npcs.iter().find(|n| n.index == index).unwrap().hp, hp);
    assert_eq!(w.players[U].combat_target, None);
    w.players.get_mut(U).unwrap().spell = u8::MAX;
    kill(w, 792);
    pickup(w, 1588);
    object(w, 2621);
    // Two candlesticks need TWO slots, and a failed search must not set stage 5.
    while w.players[U].inventory.len() < 27 {
        assert!(w.players.get_mut(U).unwrap().add_item(526, 1));
    }
    let before = w.players[U].inventory.clone();
    object(w, 2633);
    assert_eq!(w.players[U].inventory, before);
    assert_eq!(w.players[U].stage(q::ID), 4);
    w.players.get_mut(U).unwrap().inventory.pop();
    object(w, 2633);
    assert_eq!(carried(&w.players[U], 1577), 2);
    assert_eq!(w.players[U].stage(q::ID), 5);
    talk(w, 644, 0);
    assert_eq!(carried(&w.players[U], 1579), 1);
    assert_eq!(carried(&w.players[U], 1577), 1);
    assert_eq!(w.players[U].stage(q::ID), 6);
    w.players
        .get_mut(U)
        .unwrap()
        .inventory
        .retain(|s| s.id != 526);
}
#[test]
fn heroes_original_public_flow_independent_tasks_resume_and_exact_reward_once() {
    let mut w = world();
    object(&mut w, 2624);
    assert_ne!(w.players[U].position, tile(2900, 3510));
    start(&mut w);
    feather(&mut w);
    assert_eq!(w.players[U].stage(q::ID), 1);
    relog(&mut w);
    eel(&mut w);
    assert_eq!(w.players[U].stage(q::ID), 1);
    heist(&mut w);
    relog(&mut w);
    let before = w.players[U].skills.xp;
    let qp = w.players[U].quest_points;
    talk(&mut w, 796, 0);
    assert_eq!(w.players[U].stage(q::ID), 100);
    assert_eq!(w.players[U].quest_points, qp + 1);
    for &(skill, xp) in q::QUEST.xp {
        assert_eq!(w.players[U].skills.xp[skill], before[skill] + xp);
    }
    for id in [1583, 2149, 1579] {
        assert_eq!(carried(&w.players[U], id), 0);
    }
    let rewarded = w.players[U].skills.xp;
    talk(&mut w, 796, 0);
    w.dialogue_choice(U, 0);
    relog(&mut w);
    talk(&mut w, 796, 0);
    assert_eq!(w.players[U].skills.xp, rewarded);
    assert_eq!(w.players[U].quest_points, qp + 1);
    object(&mut w, 2624);
    assert_eq!(w.players[U].position, tile(2900, 3510));
    object(&mut w, 2625);
    assert_eq!(w.players[U].position, tile(2903, 3510));
}
#[test]
fn heroes_prerequisites_full_inventory_and_stale_remote_dialogue_do_not_advance() {
    let mut w = world();
    w.players.get_mut(U).unwrap().quest_points = 54;
    talk(&mut w, 796, 0);
    assert_eq!(w.players[U].stage(q::ID), 0);
    w.players.get_mut(U).unwrap().quest_points = 55;
    for &id in q::QUEST.requires {
        w.players.get_mut(U).unwrap().quests.remove(&id);
        talk(&mut w, 796, 0);
        assert_eq!(w.players[U].stage(q::ID), 0);
        w.players.get_mut(U).unwrap().quests.insert(id, 100);
    }
    for &(skill, _) in q::QUEST.skills {
        let xp = w.players[U].skills.xp[skill];
        w.players.get_mut(U).unwrap().skills.xp[skill] = 0;
        talk(&mut w, 796, 0);
        assert_eq!(w.players[U].stage(q::ID), 0);
        w.players.get_mut(U).unwrap().skills.xp[skill] = xp;
    }
    let index = actor(&w, 796);
    w.players.get_mut(U).unwrap().position = tile(2903, 3511);
    w.talk_to(U, index);
    w.players.get_mut(U).unwrap().position = tile(3200, 3200);
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].stage(q::ID), 0);
    start(&mut w);
    while w.players[U].inventory.len() < 28 {
        w.players.get_mut(U).unwrap().add_item(526, 1);
    }
    let before = w.players[U].inventory.clone();
    talk(&mut w, 558, 0);
    assert_eq!(w.players[U].inventory, before);
    assert_eq!(carried(&w.players[U], 1581), 0);
    relog(&mut w);
    assert_eq!(w.players[U].stage(q::ID), 1);
    w.players.get_mut(U).unwrap().inventory.pop();
    talk(&mut w, 558, 0);
    assert_eq!(carried(&w.players[U], 1581), 1);
    // Talking to a guard, entering a side room or opening a chest cannot skip the heist.
    object(&mut w, 2633);
    talk(&mut w, 792, 0);
    assert_eq!(w.players[U].stage(q::ID), 1);
    assert!(!w.players[U].heroes.grip_papers);
}
#[test]
fn heroes_legacy_progress_is_not_mistaken_for_original_and_completion_is_preserved() {
    let mut save = rs2009_db::saves::PlayerSave::default();
    save.quests = vec![(21, 6)];
    let load = |s: &rs2009_db::saves::PlayerSave| {
        Player::from_save(
            1,
            U,
            rs2009_db::accounts::Rights::Player,
            rs2009_db::accounts::IronManMode::None,
            s,
            0,
        )
    };
    assert_eq!(load(&save).stage(21), 0);
    save.quests[0].1 = 100;
    assert_eq!(load(&save).stage(21), 100);
    save.quests[0].1 = 4;
    save.heroes.source_stages = true;
    save.heroes.side_door = true;
    assert!(load(&save).heroes.side_door);
    assert_eq!(load(&save).stage(21), 4);
}

#[test]
fn heroes_earned_supplies_do_not_duplicate_and_trade_rolls_back_all_outputs() {
    let mut w = world();
    start(&mut w);
    talk(&mut w, 558, 0);
    talk(&mut w, 558, 0);
    assert_eq!(carried(&w.players[U], 1581), 1);
    let p = w.players.get_mut(U).unwrap();
    p.inventory.clear();
    // A deliberately stacked nonstackable fixture frees only one slot. The
    // two-output crafting exchange must restore its entire input on failure.
    p.inventory.push(rs2009_db::saves::ItemStack {
        id: 1582,
        amount: 2,
    });
    p.inventory
        .push(rs2009_db::saves::ItemStack { id: 307, amount: 1 });
    while p.inventory.len() < 28 {
        p.add_item(526, 1);
    }
    let before = p.inventory.clone();
    pair(&mut w, 1582, 307);
    assert_eq!(w.players[U].inventory, before);
    assert_eq!(carried(&w.players[U], 1585), 0);
}

#[test]
fn heroes_completed_players_can_recover_lost_ice_gloves_without_quest_rewards() {
    let mut w = world();
    // A previously completed save may have no new auxiliary route flags.
    w.players
        .get_mut(U)
        .unwrap()
        .quests
        .insert(q::ID, STAGE_COMPLETE);
    let qp = w.players[U].quest_points;
    buy(&mut w, 5487, 329, 20);
    buy(&mut w, 519, 1265, 1);
    object(&mut w, 2634);
    object(&mut w, 55);
    kill(&mut w, 795);
    pickup(&mut w, 1580);
    assert_eq!(carried(&w.players[U], 1580), 1);
    // Finishing the quest also keeps Gerrant's replacement slime, oily rod
    // crafting and ordinary lava-eel fishing/cooking available.
    eel(&mut w);
    assert_eq!(carried(&w.players[U], 2149), 1);
    assert_eq!(w.players[U].stage(q::ID), STAGE_COMPLETE);
    assert_eq!(w.players[U].quest_points, qp);
}
