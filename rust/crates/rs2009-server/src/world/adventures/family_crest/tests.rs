use super::*;
use rs2009_protocol::magic::SPELLS;
fn spell(name: &str) -> Spell {
    *SPELLS.iter().find(|s| s.name == name).unwrap()
}
#[test]
fn all_lever_combinations_match_original_four_doors() {
    for mask in 0..8 {
        let (a, s, b) = (mask & 1 != 0, mask & 2 != 0, mask & 4 != 0);
        assert_eq!(door_allowed(2431, mask, false), !a && (s || b));
        assert_eq!(door_allowed(2430, mask, false), a && b && !s);
        assert_eq!(door_allowed(2427, mask, false), a && !s);
        assert_eq!(door_allowed(2429, mask, false), a && s);
        assert!(door_allowed(2430, mask, true));
    }
}
#[test]
fn ordinary_puzzle_route_opens_gold_chamber_without_skipping_a_room() {
    let mut mask = 0;
    assert!(!door_allowed(2430, mask, false));
    mask ^= 1; // outside northA up
    assert!(door_allowed(2427, mask, false)); // south room via west door
    mask ^= 2; // south up
    assert!(door_allowed(2429, mask, false)); // leave via east door
    mask ^= 1; // outside northA down
    assert!(door_allowed(2431, mask, false));
    mask ^= 4; // northB up
    assert!(door_allowed(2431, mask, false)); // back outside
    mask ^= 1;
    assert!(door_allowed(2429, mask, false));
    mask ^= 2;
    assert!(door_allowed(2427, mask, false));
    assert!(door_allowed(2430, mask, false));
}
#[test]
fn chronozon_requires_positive_blast_impacts_and_blocks_lethal_fourth_element() {
    let mut mask = 0;
    assert_eq!(checked_damage(&mut mask, 60, None, false, 1), 0);
    assert_eq!(
        checked_damage(&mut mask, 60, Some(spell("Wind Blast")), true, 0),
        0
    );
    assert_eq!(mask, 0);
    assert_eq!(
        checked_damage(&mut mask, 60, Some(spell("Fire Bolt")), true, 2),
        2
    );
    assert_eq!(mask, 0);
    for (name, bit) in [("Wind Blast", 1), ("Water Blast", 2), ("Earth Blast", 4)] {
        assert_eq!(checked_damage(&mut mask, 60, Some(spell(name)), true, 1), 1);
        assert_ne!(mask & bit, 0);
    }
    assert_eq!(mask, 7);
    assert_eq!(
        checked_damage(&mut mask, 2, Some(spell("Fire Blast")), true, 2),
        0
    );
    assert_eq!(mask, 7);
    assert_eq!(
        checked_damage(&mut mask, 2, Some(spell("Fire Blast")), true, 1),
        1
    );
    assert_eq!(mask, 15);
    assert_eq!(checked_damage(&mut mask, 1, None, false, 5), 1);
    assert_eq!(checked_damage(&mut mask, 0, None, false, 5), 0);
}
#[test]
fn different_demons_have_independent_unpersisted_blast_counters() {
    let mut a = Encounter::default();
    let mut b = Encounter::default();
    checked_damage(&mut a.mask, 60, Some(spell("Wind Blast")), true, 1);
    assert_eq!((a.mask, b.mask), (1, 0));
    checked_damage(&mut b.mask, 60, Some(spell("Fire Blast")), true, 1);
    assert_eq!((a.mask, b.mask), (1, 8));
    assert_eq!(Encounter::default().mask, 0);
}
#[test]
fn gem_supply_comes_from_ordinary_ore_rolls_and_not_free_quest_items() {
    use supplies::mining_gem;
    for miss in 1..282 {
        assert_eq!(mining_gem(miss, 24), None);
    }
    let gems: Vec<_> = (0..29).map(|r| mining_gem(0, r).unwrap()).collect();
    assert_eq!(gems.iter().filter(|&&id| id == 1623).count(), 16);
    assert_eq!(gems.iter().filter(|&&id| id == 1621).count(), 8);
    assert_eq!(gems.iter().filter(|&&id| id == 1619).count(), 4);
    assert_eq!(gems.iter().filter(|&&id| id == 1617).count(), 1);
    assert!(!gems.contains(&773) && !gems.contains(&774) && !gems.contains(&782));
}
#[test]
fn source_catalog_and_real_stock_do_not_add_hidden_quest_requirements() {
    assert_eq!(q::QUEST.qp, 1);
    assert!(q::QUEST.xp.is_empty());
    assert!(q::QUEST.requires.is_empty());
    assert_eq!(q::QUEST.items, &[(778, 1)]);
    assert_eq!(q::FISH.len(), 5);
    for (owner, fish) in [(5487, 329), (5487, 361), (4293, 365), (793, 373)] {
        let shop = crate::shops::shop_of_npc(owner).unwrap();
        assert!(
            crate::shops::shops()[shop]
                .item(fish)
                .unwrap()
                .default_amount
                > 0
        );
        assert!(crate::npcdata::spawns().iter().any(|n| n.npc_id == owner));
    }
    let shop = crate::shops::shop_of_npc(545).unwrap();
    for item in [1755, 1592, 1597] {
        assert!(
            crate::shops::shops()[shop]
                .item(item)
                .unwrap()
                .default_amount
                > 0
        );
    }
    let shop = crate::shops::shop_of_npc(560).unwrap();
    assert!(
        crate::shops::shops()[shop]
            .item(175)
            .unwrap()
            .default_amount
            > 0
    );
    let shop = crate::shops::shop_of_npc(553).unwrap();
    for rune in [560, 554, 555, 556, 557] {
        assert!(
            crate::shops::shops()[shop]
                .item(rune)
                .unwrap()
                .default_amount
                > 0
        );
    }
}

fn world() -> WorldState {
    let mut w = WorldState::new(Default::default(), rs2009_db::Db::open_in_memory().unwrap());
    w.props.xp_rates_enabled = false;
    w.props.default_xp_rate = 1.0;
    for user in ["crest_a", "crest_b"] {
        w.login_player(user, "pw").unwrap();
        let p = w.players.get_mut(user).unwrap();
        p.skills = crate::skills::SkillSet::from_xp([14_000_000; 24]);
        p.current_hp = 99;
    }
    w
}
fn conversation(w: &mut WorldState, user: &str, id: u16, choice: u8) {
    let n = w.npcs.iter().find(|n| n.npc_id == id && n.alive()).unwrap();
    let (index, pos) = (n.index, n.position);
    w.players.get_mut(user).unwrap().position = Position {
        x: pos.x - 1,
        ..pos
    };
    assert!(w.talk_to(user, index));
    if let Some((i, quest, _)) = w.players[user].dialogue {
        if i == index && quest == q::ID {
            w.dialogue_choice(user, choice);
        }
    }
}
#[test]
fn two_owners_private_drops_same_tile_are_independent_and_cannot_be_stolen() {
    let mut w = world();
    let pos = tile(3086, 9936);
    // Start two real dynamic encounters. No crest item is inserted in inventory.
    for user in ["crest_a", "crest_b"] {
        let p = w.players.get_mut(user).unwrap();
        p.position = pos;
        p.quests.insert(q::ID, 19);
    }
    w.family_tick();
    let a = w.players["crest_a"].crest_trial.npc.unwrap();
    let b = w.players["crest_b"].crest_trial.npc.unwrap();
    assert_ne!(a, b);
    assert!(!w.family_can_attack("crest_b", a));
    for user in ["crest_a", "crest_b"] {
        let index = w.players[user].crest_trial.npc.unwrap();
        for name in ["Wind Blast", "Water Blast", "Earth Blast", "Fire Blast"] {
            let damage = w.family_impact(user, index, Some(spell(name)), 1, true);
            assert_eq!(damage, 1);
            w.npcs.iter_mut().find(|n| n.index == index).unwrap().hp -= damage as i16;
        }
        let damage = w.family_impact(user, index, None, 100, false);
        w.npcs.iter_mut().find(|n| n.index == index).unwrap().hp -= damage as i16;
        assert!(w.family_defeat(user, 667, pos, index));
        if user == "crest_a" {
            assert_eq!(w.family_pickup("crest_b", pos.x, pos.y, 781), Some(false));
        }
    }
    assert!(!w.ground_items.iter().any(|g| g.item_id == 781));
    assert_eq!(w.family_pickup("crest_a", pos.x, pos.y, 781), Some(true));
    assert!(w.players["crest_b"].crest_trial.drop.is_some());
    assert_eq!(w.family_pickup("crest_a", pos.x, pos.y, 781), Some(false));
    assert_eq!(w.family_pickup("crest_b", pos.x, pos.y, 781), Some(true));
    for user in ["crest_a", "crest_b"] {
        assert_eq!(w.players[user].count_item(781), 1);
        assert_eq!(w.players[user].stage(q::ID), 20);
    }
}
#[test]
fn private_loot_expires_and_stale_encounters_cannot_be_claimed_after_logout_cleanup() {
    let mut w = world();
    let pos = tile(3086, 9936);
    let p = w.players.get_mut("crest_a").unwrap();
    p.position = pos;
    p.quests.insert(q::ID, 20);
    p.crest_trial.drop = Some((pos, 5));
    w.tick_count = 5;
    assert_eq!(w.family_pickup("crest_a", pos.x, pos.y, 781), Some(false));
    w.family_tick();
    assert!(w.players["crest_a"].crest_trial.drop.is_none());
    w.family_cleanup("crest_a");
    assert_eq!(w.family_pickup("crest_a", pos.x, pos.y, 781), Some(false));
}
#[test]
fn start_decline_and_missing_fish_do_not_advance_or_mint_parts() {
    let mut w = world();
    conversation(&mut w, "crest_a", 8171, 1);
    assert_eq!(w.players["crest_a"].stage(q::ID), 0);
    conversation(&mut w, "crest_a", 8171, 0);
    assert_eq!(w.players["crest_a"].stage(q::ID), 10);
    conversation(&mut w, "crest_a", 666, 0);
    assert_eq!(w.players["crest_a"].stage(q::ID), 11);
    conversation(&mut w, "crest_a", 666, 0);
    assert_eq!(w.players["crest_a"].stage(q::ID), 11);
    assert!(!w.players["crest_a"].owns(780));
}
#[test]
fn normal_shop_antipoison_loses_exactly_one_dose_and_cannot_be_reused_out_of_stage() {
    let mut w = world();
    let user = "crest_a";
    // Ordinary wallet funding; the potion is bought through normal shop accounting.
    w.players.get_mut(user).unwrap().add_item(995, 1000);
    let n = w.npcs.iter().find(|n| n.npc_id == 560).unwrap();
    let (index, pos) = (n.index, n.position);
    w.players.get_mut(user).unwrap().position = pos;
    let shop = crate::shops::shop_of_npc(560).unwrap();
    w.open_shop(user, shop, index);
    assert!(w.shop_action(user, index, 175, 1, true));
    assert_eq!(w.players[user].count_item(175), 1);
    w.players.get_mut(user).unwrap().quests.insert(q::ID, 17);
    conversation(&mut w, user, 668, 0);
    assert_eq!(w.players[user].stage(q::ID), 18);
    assert_eq!(w.players[user].count_item(175), 0);
    assert_eq!(w.players[user].count_item(177), 1);
    // A stale reply after the cured menu cannot drink a second dose.
    let (index, node) = {
        let p = &w.players[user];
        let (i, _, n) = p.dialogue.unwrap();
        (i, n)
    };
    w.family_reply(user, index, node, 0);
    assert_eq!(w.players[user].stage(q::ID), 19);
    w.family_reply(user, index, 17, 0);
    assert_eq!(w.players[user].count_item(177), 1);
}

#[test]
fn saved_completion_recovers_remembered_gauntlets_and_charges_only_later_changes() {
    let mut w = world();
    let user = "crest_a";
    // This is a completed legacy save, not a reward item injected into a pack.
    w.players.get_mut(user).unwrap().quests.insert(q::ID, 100);
    w.players.get_mut(user).unwrap().family_crest.gauntlets = 778;
    conversation(&mut w, user, 8171, 0);
    assert_eq!(w.players[user].count_item(778), 1);
    let points = w.players[user].quest_points;
    conversation(&mut w, user, 666, 0);
    assert_eq!(w.players[user].count_item(775), 1);
    assert_eq!(w.players[user].family_crest.gauntlets, 775);
    // Insufficient coins leaves the original enchanted pair intact.
    conversation(&mut w, user, 663, 0);
    assert_eq!(w.players[user].count_item(775), 1);
    assert_eq!(w.players[user].count_item(776), 0);
    w.players.get_mut(user).unwrap().add_item(995, 25_000);
    let coins = w.players[user].count_item(995);
    conversation(&mut w, user, 663, 0);
    assert_eq!(w.players[user].count_item(995), coins - 25_000);
    assert_eq!(w.players[user].count_item(776), 1);
    assert_eq!(w.players[user].family_crest.gauntlets, 776);
    assert_eq!(w.players[user].quest_points, points);
    // Banked gauntlets count as owned and do not qualify for conversion.
    let p = w.players.get_mut(user).unwrap();
    let pair = p
        .inventory
        .remove(p.inventory.iter().position(|s| s.id == 776).unwrap());
    p.bank.push(pair);
    conversation(&mut w, user, 8171, 0);
    assert_eq!(w.players[user].count_item(776), 0);
    conversation(&mut w, user, 668, 0);
    assert_eq!(w.players[user].count_item(777), 0);
    w.logout_player(user).unwrap();
    w.login_player(user, "pw").unwrap();
    assert_eq!(w.players[user].stage(q::ID), 100);
    assert_eq!(w.players[user].family_crest.gauntlets, 776);
    assert_eq!(w.players[user].quest_points, points);
    conversation(&mut w, user, 8171, 0);
    assert_eq!(w.players[user].count_item(776), 0);
    // A genuinely lost pair recovers its saved enchantment without another fee.
    w.players
        .get_mut(user)
        .unwrap()
        .bank
        .retain(|s| s.id != 776);
    conversation(&mut w, user, 8171, 0);
    assert_eq!(w.players[user].count_item(776), 1);
    assert_eq!(w.players[user].quest_points, points);
}

#[test]
fn family_fragment_recovery_at_stage_twenty_checks_the_bank_and_survives_relogin() {
    let mut w = world();
    let user = "crest_a";
    // A saved post-combat stage has already earned both brothers' fragments.
    w.players.get_mut(user).unwrap().quests.insert(q::ID, 20);
    conversation(&mut w, user, 666, 0);
    conversation(&mut w, user, 663, 0);
    assert_eq!(w.players[user].count_item(780), 1);
    assert_eq!(w.players[user].count_item(779), 1);
    let p = w.players.get_mut(user).unwrap();
    let part = p
        .inventory
        .remove(p.inventory.iter().position(|s| s.id == 780).unwrap());
    p.bank.push(part);
    conversation(&mut w, user, 666, 0);
    conversation(&mut w, user, 663, 0);
    assert_eq!(w.players[user].count_item(780), 0);
    assert_eq!(w.players[user].count_item(779), 1);
    w.logout_player(user).unwrap();
    w.login_player(user, "pw").unwrap();
    assert_eq!(w.players[user].stage(q::ID), 20);
    conversation(&mut w, user, 666, 0);
    assert_eq!(w.players[user].count_item(780), 0);
    assert!(w.players[user].owns(780));
    assert_eq!(w.players[user].quest_points, 0);
}

#[test]
fn gauntlet_effects_apply_only_to_the_source_products() {
    let mut w = world();
    let user = "crest_a";
    w.players.get_mut(user).unwrap().quests.insert(q::ID, 100);
    w.players.get_mut(user).unwrap().family_crest.gauntlets = 776;
    conversation(&mut w, user, 8171, 0);
    let p = w.players.get_mut(user).unwrap();
    let pair = p
        .inventory
        .remove(p.inventory.iter().position(|s| s.id == 776).unwrap());
    p.equipment.push(pair);
    assert_eq!(supplies::gold_xp(p, 2357, 22.5), 56.2);
    assert_eq!(supplies::gold_xp(p, 2365, 22.5), 22.5);
    assert_eq!(supplies::cooking_curve(p, 371), None);
    p.equipment.clear();
    p.family_crest.gauntlets = 775;
    conversation(&mut w, user, 8171, 0);
    let p = w.players.get_mut(user).unwrap();
    let pair = p
        .inventory
        .remove(p.inventory.iter().position(|s| s.id == 775).unwrap());
    p.equipment.push(pair);
    assert_eq!(supplies::cooking_curve(p, 371), Some((30, 310)));
    assert_eq!(supplies::cooking_curve(p, 377), Some((55, 368)));
    assert_eq!(supplies::cooking_curve(p, 7944), Some((24, 290)));
    assert_eq!(supplies::cooking_curve(p, 383), Some((15, 270)));
    assert_eq!(supplies::cooking_curve(p, 317), None);
}

#[test]
fn gold_ore_is_mined_and_smelts_at_an_ordinary_furnace_without_item_injection() {
    let mut w = world();
    let user = "crest_a";
    // PlayerSave's ordinary starter pickaxe is sufficient; no ore is seeded.
    let pos = tile(3292, 3294);
    w.players.get_mut(user).unwrap().position = tile(3291, 3294);
    assert!(w.family_object(user, 2098, pos));
    assert_eq!(w.players[user].count_item(444), 1);
    let furnace = w
        .objects
        .iter()
        .find(|o| o.obj_id == crate::world::OBJECT_FURNACE && o.position.plane == 0)
        .unwrap()
        .position;
    w.players.get_mut(user).unwrap().position = Position {
        x: furnace.x - 1,
        ..furnace
    };
    assert!(w.family_furnace(user));
    w.family_reply(user, u16::MAX, 110, 0);
    assert_eq!(w.players[user].count_item(2357), 0);
    w.tick_count += 1;
    w.family_tick();
    assert_eq!(w.players[user].count_item(2357), 0);
    w.tick_count += 1;
    w.family_tick();
    assert_eq!(w.players[user].count_item(444), 0);
    assert_eq!(w.players[user].count_item(2357), 1);
    w.players.get_mut(user).unwrap().position = tile(3291, 3294);
    w.tick_count += 4;
    w.family_object(user, 2098, pos);
    assert_eq!(w.players[user].count_item(444), 1);
    w.players.get_mut(user).unwrap().position = Position {
        x: furnace.x - 1,
        ..furnace
    };
    w.family_furnace(user);
    w.family_reply(user, u16::MAX, 110, 0);
    w.players.get_mut(user).unwrap().position = tile(3291, 3294);
    w.tick_count += 1;
    w.family_tick();
    assert!(w.players[user].crest_trial.smelt_due.is_none());
    assert_eq!(w.players[user].count_item(444), 1);
}

fn buy(w: &mut WorldState, user: &str, owner: u16, item: u16, amount: u32) {
    let n = w
        .npcs
        .iter()
        .find(|n| n.npc_id == owner && n.alive())
        .unwrap();
    let (index, pos) = (n.index, n.position);
    w.players.get_mut(user).unwrap().position = pos;
    w.open_shop(user, crate::shops::shop_of_npc(owner).unwrap(), index);
    let before = w.players[user].count_item(item);
    let mut remaining = amount;
    while remaining > 0 {
        let quantity = remaining.min(10);
        assert!(
            w.shop_action(user, index, item, quantity, true),
            "buy {item} from {owner}"
        );
        remaining -= quantity;
    }
    assert_eq!(w.players[user].count_item(item), before + amount);
}
fn click(w: &mut WorldState, user: &str, id: u16, plane: u8) {
    let (s, _) = q::OBJECTS
        .iter()
        .find(|(s, z)| s.id == id && *z == plane)
        .unwrap();
    let pos = Position {
        x: s.x,
        y: s.y,
        plane,
    };
    w.players.get_mut(user).unwrap().position = Position {
        x: pos.x - 1,
        ..pos
    };
    assert!(w.object_action(user, pos.x, pos.y), "object {id}");
}
fn furnace_choice(w: &mut WorldState, user: &str, choice: u8) {
    let pos = w
        .objects
        .iter()
        .find(|o| o.obj_id == crate::world::OBJECT_FURNACE && o.position.plane == 0)
        .unwrap()
        .position;
    w.players.get_mut(user).unwrap().position = Position {
        x: pos.x - 1,
        ..pos
    };
    assert!(w.object_action(user, pos.x, pos.y));
    assert_eq!(w.players[user].dialogue, Some((u16::MAX, q::ID, 110)));
    w.dialogue_choice(user, choice);
    w.tick_count += 2;
    w.family_tick();
}
fn recipe(w: &mut WorldState, user: &str, first: u16, second: u16) {
    let inventory = &w.players[user].inventory;
    let used = inventory.iter().position(|s| s.id == first).unwrap() as u8;
    let target = inventory.iter().position(|s| s.id == second).unwrap() as u8;
    assert!(w.use_item_on_item(user, used, target));
}
#[test]
fn entire_source_route_with_shop_fishing_mining_supplies_and_delayed_blast_combat() {
    let mut w = world();
    let user = "crest_a";
    // Fund an ordinary wallet; all quest items and hand-in supplies must come
    // from their real gathering, shop, production, combat and dialogue handlers.
    w.players.get_mut(user).unwrap().add_item(995, 100_000);
    conversation(&mut w, user, 8171, 0);
    conversation(&mut w, user, 666, 0);
    for (owner, fish) in [(5487, 329), (5487, 361), (4293, 365), (793, 373)] {
        buy(&mut w, user, owner, fish, 1);
    }
    w.players.get_mut(user).unwrap().position = tile(3241, 3242);
    assert!(w.object_action(user, 3242, 3242));
    for _ in 0..200 {
        w.tick_count += 1;
        w.tick_skilling();
        if w.players[user].count_item(317) > 0 {
            break;
        }
    }
    assert_eq!(w.players[user].count_item(317), 1);
    let range = w
        .objects
        .iter()
        .find(|o| o.obj_id == crate::world::OBJECT_RANGE)
        .unwrap()
        .position;
    w.players.get_mut(user).unwrap().position = Position {
        x: range.x - 1,
        ..range
    };
    let slot = w.players[user]
        .inventory
        .iter()
        .position(|s| s.id == 317)
        .unwrap() as u8;
    assert!(w.item_action(user, slot, packets::item_action::COOK));
    conversation(&mut w, user, 666, 0);
    assert_eq!(w.players[user].stage(q::ID), 12);
    assert_eq!(w.players[user].count_item(780), 1);
    conversation(&mut w, user, 540, 0);
    conversation(&mut w, user, 663, 0);
    click(&mut w, user, 61482, 0);
    conversation(&mut w, user, 665, 0);
    assert_eq!(w.players[user].stage(q::ID), 15);
    buy(&mut w, user, 545, 1755, 1);
    buy(&mut w, user, 545, 1592, 1);
    buy(&mut w, user, 545, 1597, 1);
    // Baseline gem discovery is genuinely random. The large bound makes absence
    // astronomically unlikely; it does not replace the production mechanism.
    for _ in 0..200_000 {
        if w.players[user].count_item(1619) >= 2 {
            break;
        }
        w.tick_count += 4;
        click(&mut w, user, 2098, 0);
        assert_eq!(
            w.players[user].count_item(444),
            1,
            "ordinary rock must produce ore before rolling for gems"
        );
        // Discard ordinary ore/non-ruby finds to keep mining, never add items.
        w.players
            .get_mut(user)
            .unwrap()
            .inventory
            .retain(|s| !matches!(s.id, 444 | 1623 | 1621 | 1617));
    }
    assert_eq!(w.players[user].count_item(1619), 2);
    recipe(&mut w, user, 1755, 1619);
    recipe(&mut w, user, 1619, 1755);
    assert_eq!(w.players[user].count_item(1603), 2);
    click(&mut w, user, 61480, 0);
    for id in [
        2421, 2427, 2423, 2429, 2421, 2431, 2425, 2431, 2421, 2429, 2423, 2427, 2430,
    ] {
        click(&mut w, user, id, 0);
    }
    assert_eq!(w.players[user].crest_trial.room, 3);
    let (rock, _) = q::OBJECTS.iter().find(|(s, _)| s.id == 2099).unwrap();
    for _ in 0..2 {
        w.tick_count += 4;
        w.players.get_mut(user).unwrap().position = tile(rock.x - 1, rock.y);
        assert!(w.object_action(user, rock.x, rock.y));
    }
    assert_eq!(w.players[user].count_item(446), 2);
    furnace_choice(&mut w, user, 0);
    furnace_choice(&mut w, user, 0);
    assert_eq!(w.players[user].count_item(2365), 2);
    furnace_choice(&mut w, user, 1);
    furnace_choice(&mut w, user, 2);
    assert_eq!(w.players[user].count_item(773), 1);
    assert_eq!(w.players[user].count_item(774), 1);
    conversation(&mut w, user, 663, 0);
    assert_eq!(w.players[user].stage(q::ID), 16);
    click(&mut w, user, 61484, 0);
    conversation(&mut w, user, 668, 0);
    buy(&mut w, user, 560, 175, 1);
    conversation(&mut w, user, 668, 0);
    conversation(&mut w, user, 668, 0);
    assert_eq!(w.players[user].stage(q::ID), 19);
    for rune in [560, 554, 555, 556, 557] {
        buy(&mut w, user, 553, rune, 100);
    }
    w.players.get_mut(user).unwrap().position = tile(3080, 9936);
    w.family_tick();
    let index = w.players[user].crest_trial.npc.unwrap();
    for (name, bit) in [
        ("Wind Blast", 1),
        ("Water Blast", 2),
        ("Earth Blast", 4),
        ("Fire Blast", 8),
    ] {
        let spell = SPELLS.iter().position(|s| s.name == name).unwrap() as u8;
        w.players.get_mut(user).unwrap().spell = spell;
        assert!(w.attack_npc(user, index));
        for _ in 0..500 {
            w.tick_count += 1;
            w.tick_players();
            w.tick_combat();
            w.family_tick();
            if w.players[user].crest_trial.mask & bit != 0 {
                break;
            }
        }
        assert_ne!(
            w.players[user].crest_trial.mask & bit,
            0,
            "{name} did not land: player HP {}, target {:?}, NPC HP {}, mask {}, death runes {}, position {:?}",
            w.players[user].current_hp,
            w.players[user].combat_target,
            w.npcs.iter().find(|n| n.index == index).unwrap().hp,
            w.players[user].crest_trial.mask,
            w.players[user].count_item(560),
            w.players[user].position
        );
    }
    for _ in 0..1000 {
        w.tick_count += 1;
        w.tick_players();
        w.tick_combat();
        w.family_tick();
        if w.players[user].stage(q::ID) == 20 {
            break;
        }
    }
    assert_eq!(w.players[user].stage(q::ID), 20);
    let (pos, _) = w.players[user].crest_trial.drop.unwrap();
    w.players.get_mut(user).unwrap().position = pos;
    assert!(w.pickup_item(user, pos.x, pos.y, 781));
    recipe(&mut w, user, 779, 780);
    assert_eq!(w.players[user].count_item(782), 1);
    let points = w.players[user].quest_points;
    conversation(&mut w, user, 8171, 0);
    assert_eq!(w.players[user].stage(q::ID), 100);
    assert_eq!(w.players[user].quest_points, points + 1);
    assert_eq!(w.players[user].count_item(778), 1);
    conversation(&mut w, user, 8171, 0);
    assert_eq!(w.players[user].quest_points, points + 1);
}

#[test]
fn chronozon_regeneration_recovers_a_lethal_missing_blast_at_the_original_boundary() {
    let mut w = world();
    let user = "crest_a";
    let p = w.players.get_mut(user).unwrap();
    p.position = tile(3080, 9936);
    p.quests.insert(q::ID, 19);
    w.family_tick();
    let index = w.players[user].crest_trial.npc.unwrap();
    w.npcs.iter_mut().find(|n| n.index == index).unwrap().hp = 1;
    w.players.get_mut(user).unwrap().crest_trial.mask = 7;
    let due = w.players[user].crest_trial.next_heal;
    w.tick_count = due - 1;
    w.family_tick();
    assert_eq!(w.npcs.iter().find(|n| n.index == index).unwrap().hp, 1);
    assert_eq!(
        w.family_impact(user, index, Some(spell("Fire Blast")), 1, true),
        0
    );
    assert_eq!(w.players[user].crest_trial.mask, 7);
    w.tick_count += 1;
    w.family_tick();
    assert_eq!(w.npcs.iter().find(|n| n.index == index).unwrap().hp, 2);
    assert_eq!(w.players[user].crest_trial.next_heal, due + 101);
    assert_eq!(
        w.family_impact(user, index, Some(spell("Fire Blast")), 1, true),
        1
    );
    assert_eq!(w.players[user].crest_trial.mask, 15);
    assert_eq!(w.family_impact(user, index, None, 2, false), 2);
}
