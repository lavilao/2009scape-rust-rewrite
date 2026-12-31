use super::*;
use crate::skills::xp_for_level;
use data::tile;
use packets::item_action::{LAY_TRAP, RELEASE};
use rs2009_db::Db;

const USER: &str = "trapper";
const CHIN: Position = tile(2323, 3538);

fn world(level: u8) -> WorldState {
    let mut w = WorldState::new(
        rs2009_config::WorldProps::default(),
        Db::open_in_memory().unwrap(),
    );
    w.props.xp_rates_enabled = false;
    w.login_player(USER, "pw").unwrap();
    player(&mut w).inventory.clear();
    w.add_player_xp(USER, HUNTER, xp_for_level(level).into());
    w
}

fn player(w: &mut WorldState) -> &mut Player {
    w.players.get_mut(USER).unwrap()
}

fn visit(w: &mut WorldState, id: u16) -> u16 {
    let npc = w.npcs.iter().find(|n| n.npc_id == id && n.alive()).unwrap();
    let (pos, index) = (npc.position, npc.index);
    player(w).position = pos;
    index
}

fn object(w: &WorldState, pos: Position) -> Option<u16> {
    w.objects
        .iter()
        .find(|o| o.position == pos)
        .map(|o| o.obj_id)
}

fn arrive(w: &mut WorldState, pos: Position) {
    player(w).position = pos;
    assert!(w.object_action(USER, pos.x, pos.y));
}

fn fill_pack(w: &mut WorldState) {
    while player(w).add_item(526, 1) {}
}

#[test]
fn box_captures_one_chinchompa_and_only_the_owner_can_claim_198_xp_once() {
    let mut w = world(53);
    let start = xp_for_level(53);
    player(&mut w).position = CHIN;
    player(&mut w).add_item(10008, 1);
    assert!(w.item_action(USER, 0, LAY_TRAP));
    assert_eq!(object(&w, CHIN), Some(19187));
    assert_eq!(pack_count(&w.players[USER], 10008), 0);
    w.tick_count = HUNT_TICKS - 1;
    w.hunt_rolls(|| panic!("rolled early"));
    w.tick_count += 1;
    w.hunt_rolls(|| 49);
    assert_eq!(object(&w, CHIN), Some(19189));
    assert_eq!(
        w.npcs
            .iter()
            .filter(|n| n.npc_id == 5079 && !n.alive())
            .count(),
        1
    );
    w.login_player("other", "pw").unwrap();
    w.players.get_mut("other").unwrap().position = CHIN;
    assert!(w.object_action("other", CHIN.x, CHIN.y));
    assert_eq!(pack_count(&w.players["other"], 10033), 0);
    assert_eq!(w.players["other"].skills.xp[HUNTER], 0);
    fill_pack(&mut w);
    player(&mut w).inventory.pop(); // only space for the reusable tool
    arrive(&mut w, CHIN);
    assert_eq!(object(&w, CHIN), Some(19189));
    assert_eq!(pack_count(&w.players[USER], 10008), 0);
    assert_eq!(w.players[USER].skills.xp[HUNTER], start);
    player(&mut w).inventory.pop();
    arrive(&mut w, CHIN);
    assert_eq!(object(&w, CHIN), None);
    w.object_action(USER, CHIN.x, CHIN.y);
    assert_eq!(pack_count(&w.players[USER], 10008), 1);
    assert_eq!(pack_count(&w.players[USER], 10033), 1);
    assert_eq!(w.players[USER].skills.xp[HUNTER], start + 198);
    w.tick_count += RESPAWN_TICKS;
    w.tick_npcs();
    assert!(w
        .npcs
        .iter()
        .filter(|n| n.npc_id == 5079)
        .all(|n| n.alive()));
}

#[test]
fn box_requires_level_and_habitat_then_collapses_without_xp_or_lost_gear() {
    let mut w = world(52);
    player(&mut w).add_item(10008, 1);
    player(&mut w).position = CHIN;
    assert!(w.item_action(USER, 0, LAY_TRAP));
    assert_eq!(object(&w, CHIN), None);
    w.add_player_xp(USER, HUNTER, (xp_for_level(53) - xp_for_level(52)).into());
    player(&mut w).position = tile(3222, 3218);
    assert!(w.item_action(USER, 0, LAY_TRAP));
    assert!(w.players[USER].hunt.traps.is_empty());
    player(&mut w).position = CHIN;
    assert!(w.item_action(USER, 0, LAY_TRAP));
    w.tick_count += HUNT_TICKS;
    w.hunt_rolls(|| 50);
    assert_eq!(object(&w, CHIN), Some(19192));
    arrive(&mut w, CHIN);
    assert_eq!(pack_count(&w.players[USER], 10008), 1);
    assert_eq!(pack_count(&w.players[USER], 10033), 0);
    assert_eq!(w.players[USER].skills.xp[HUNTER], xp_for_level(53));
    assert!(w
        .npcs
        .iter()
        .filter(|n| n.npc_id == 5079)
        .all(|n| n.alive()));
}

#[test]
fn reusable_net_and_rope_survive_logout_full_pack_and_expiration() {
    let mut w = world(29);
    let site = tile(3536, 3448);
    player(&mut w).add_item(303, 1);
    arrive(&mut w, site);
    assert_eq!(object(&w, site), Some(19679));
    player(&mut w).add_item(954, 1);
    arrive(&mut w, site);
    assert_eq!(object(&w, site), Some(19678));
    fill_pack(&mut w);
    w.logout_player(USER).unwrap();
    assert_eq!(object(&w, site), Some(19679));
    w.login_player(USER, "pw").unwrap();
    assert_eq!(w.players[USER].hunt.returns(), vec![303, 954]);
    player(&mut w).inventory.clear();
    w.chat(USER, "::hunter");
    w.chat(USER, "::hunter");
    for tool in [303, 954] {
        assert_eq!(pack_count(&w.players[USER], tool), 1);
    }
    arrive(&mut w, site);
    w.tick_count += HUNT_TICKS;
    w.hunt_rolls(|| 99);
    w.tick_count += ABANDON_TICKS;
    w.hunt_rolls(|| panic!("rerolled a collapsed trap"));
    assert_eq!(object(&w, site), Some(19679));
    assert!(w.players[USER].hunt.returns().is_empty());
    for tool in [303, 954] {
        assert!(w.pickup_item(USER, site.x, site.y, tool));
    }
}

#[test]
fn fixed_sites_have_live_prey_hunter_actions_and_restorable_scenery() {
    let mut w = world(70);
    for &(base, pos, id) in SITES {
        let target = prey(id).unwrap();
        assert_eq!(object(&w, pos), Some(base));
        if target.method == Method::Deadfall {
            player(&mut w).add_item(946, 1);
            arrive(&mut w, pos);
            assert_eq!(object(&w, pos), Some(base));
            player(&mut w).add_item(1511, 1);
        }
        for &tool in target.method.tools() {
            player(&mut w).add_item(tool, 1);
        }
        let start = w.players[USER].skills.xp[HUNTER];
        arrive(&mut w, pos);
        let [armed, full, collapsed] = states(id);
        assert_eq!(object(&w, pos), Some(armed));
        assert!(hunter::trap_label(collapsed).is_some());
        w.tick_count += HUNT_TICKS;
        w.hunt_rolls(|| 0);
        assert_eq!(object(&w, pos), Some(full), "No live prey at {pos:?}");
        arrive(&mut w, pos);
        assert_eq!(object(&w, pos), Some(base));
        assert_eq!(pack_count(&w.players[USER], target.product), 1);
        assert_eq!(w.players[USER].skills.xp[HUNTER], start + target.xp as u32);
        for &tool in target.method.tools() {
            assert_eq!(pack_count(&w.players[USER], tool), 1);
        }
        if target.method == Method::Deadfall {
            assert_eq!(pack_count(&w.players[USER], 946), 1);
            assert_eq!(pack_count(&w.players[USER], 1511), 0);
        }
        player(&mut w).inventory.clear();
    }
}

#[test]
fn beginner_snare_limit_and_shop_supplies() {
    let mut w = world(1);
    player(&mut w).add_item(995, 10000);
    let aleck = visit(&mut w, 5110);
    assert!(w.talk_to(USER, aleck));
    assert!(w.shop_action(USER, aleck, 10006, 2, true));
    let site = tile(2603, 2892);
    player(&mut w).position = site;
    assert!(w.item_action(USER, 1, LAY_TRAP));
    player(&mut w).position.x += 1;
    assert!(w.item_action(USER, 1, LAY_TRAP));
    assert_eq!(w.players[USER].hunt.traps.len(), 1);
    w.tick_count += HUNT_TICKS;
    w.hunt_rolls(|| 0);
    arrive(&mut w, site);
    for (item, count) in [(10006, 2), (9978, 1), (526, 1), (10088, 8)] {
        assert_eq!(pack_count(&w.players[USER], item), count);
    }
    assert_eq!(w.players[USER].skills.xp[HUNTER], 34);
}

#[test]
fn falcon_requires_rental_and_returns_when_leaving_the_enclosure() {
    let mut w = world(43);
    let victim = visit(&mut w, 5098);
    let target = prey(5098).unwrap();
    assert!(w.talk_to(USER, victim));
    assert_eq!(pack_count(&w.players[USER], 10125), 0);
    let matthias = visit(&mut w, MATTHIAS);
    player(&mut w).add_item(995, 499);
    assert!(w.talk_to(USER, matthias));
    assert!(!w.players[USER].hunt.falcon);
    player(&mut w).add_item(995, 1);
    assert!(w.talk_to(USER, matthias));
    assert!(w.players[USER].hunt.falcon);
    assert_eq!(pack_count(&w.players[USER], 995), 0);
    visit(&mut w, 5098);
    w.direct_catch(USER, victim, target, 0);
    assert_eq!(pack_count(&w.players[USER], 10125), 1);
    assert_eq!(pack_count(&w.players[USER], 526), 1);
    assert_eq!(w.players[USER].skills.xp[HUNTER], xp_for_level(43) + 104);
    player(&mut w).position = CHIN;
    w.tick_hunter();
    assert!(!w.players[USER].hunt.falcon);
}

#[test]
fn butterfly_catch_fills_only_one_jar_and_never_loses_a_stack() {
    let mut w = world(15);
    let idx = visit(&mut w, 5085);
    let target = prey(5085).unwrap();
    player(&mut w).add_item(10012, 10);
    assert!(w.talk_to(USER, idx)); // missing net
    player(&mut w).add_item(10010, 1);
    fill_pack(&mut w);
    w.direct_catch(USER, idx, target, 0);
    assert_eq!(pack_count(&w.players[USER], 10012), 10);
    assert_eq!(w.players[USER].skills.xp[HUNTER], xp_for_level(15));
    player(&mut w).inventory.pop();
    w.tick_count += 3;
    w.direct_catch(USER, idx, target, 0);
    assert_eq!(pack_count(&w.players[USER], 10020), 1);
    assert_eq!(pack_count(&w.players[USER], 10012), 9);
    assert_eq!(w.players[USER].skills.xp[HUNTER], xp_for_level(15) + 24);
    assert!(w.item_action(USER, 27, RELEASE));
    assert_eq!(pack_count(&w.players[USER], 10012), 10);
    assert_eq!(pack_count(&w.players[USER], 10020), 0);
}

#[test]
fn puro_portal_jar_vendor_and_renewable_impling_catches() {
    let mut w = world(17);
    arrive(&mut w, tile(3160, 3296));
    assert_eq!(w.players[USER].position, tile(2591, 4320));
    for id in 6055..=6064 {
        assert!(w.npcs.iter().any(|n| n.npc_id == id));
        assert_eq!(hunter::filled_jar(prey(id).unwrap().product), Some(11260));
    }
    let elnock = visit(&mut w, ELNOCK);
    player(&mut w).add_item(995, 1);
    assert!(w.talk_to(USER, elnock));
    assert_eq!(pack_count(&w.players[USER], 995), 0);
    player(&mut w).add_item(11259, 1);
    fill_pack(&mut w);
    let idx = visit(&mut w, 6055);
    let target = prey(6055).unwrap();
    w.direct_catch(USER, idx, target, 99);
    assert_eq!(pack_count(&w.players[USER], 11260), 1);
    w.tick_count += 3;
    w.direct_catch(USER, idx, target, 0);
    assert_eq!(pack_count(&w.players[USER], 11238), 1);
    assert_eq!(pack_count(&w.players[USER], 11260), 0);
    assert_eq!(w.players[USER].skills.xp[HUNTER], xp_for_level(17) + 18);
    assert!(w.item_action(USER, 0, RELEASE));
    arrive(&mut w, tile(2592, 4320));
    assert_eq!(w.players[USER].position, tile(3160, 3297));
    let wild = visit(&mut w, 1028);
    w.tick_count += 3;
    w.direct_catch(USER, wild, prey(1028).unwrap(), 0);
    assert_eq!(pack_count(&w.players[USER], 11238), 1);
    assert_eq!(
        w.players[USER].skills.xp[HUNTER],
        xp_for_level(17) + 18 + 20
    );
}
