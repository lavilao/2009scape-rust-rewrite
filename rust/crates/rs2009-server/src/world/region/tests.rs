use super::super::{skill_id, ITEM_BRONZE_BAR, ITEM_COINS, ITEM_COPPER_ORE, ITEM_TIN_ORE};
use super::*;
const USER: &str = "visitor";
fn pos(x: u16, y: u16) -> Position {
    Position { x, y, plane: 0 }
}
fn world() -> WorldState {
    let mut w = WorldState::new(Default::default(), rs2009_db::Db::open_in_memory().unwrap());
    w.login_player(USER, "pw").unwrap();
    w
}
#[test]
fn walk_from_lumbridge_to_varrock_and_smelt() {
    let mut w = world();
    let p = w.players.get_mut(USER).unwrap();
    assert!(p.add_item(ITEM_COPPER_ORE, 1) && p.add_item(ITEM_TIN_ORE, 1));
    let start = p.skills.xp[skill_id::SMITHING];
    assert!(w.object_action(USER, 3187, 3426));
    assert_eq!(w.players[USER].count_item(ITEM_BRONZE_BAR), 0);
    for (x, y) in [
        (3222, 3260),
        (3222, 3310),
        (3212, 3360),
        (3212, 3410),
        (3187, 3425),
    ] {
        assert!(w.set_walk_target(USER, x, y, false));
        for _ in 0..60 {
            if w.players[USER].position == pos(x, y) {
                break;
            }
            w.tick_count += 1;
            w.tick_players()
        }
        assert_eq!(w.players[USER].position, pos(x, y));
    }
    assert!(w.object_action(USER, 3187, 3426));
    assert_eq!(w.players[USER].count_item(ITEM_BRONZE_BAR), 1);
    assert!(w.players[USER].skills.xp[skill_id::SMITHING] > start);
}
#[test]
fn every_service_has_an_unambiguous_tile_and_every_town_trades() {
    let mut w = world();
    for (id, p) in scenery() {
        let actual = w
            .objects
            .iter()
            .filter(|o| o.position == p)
            .map(|o| o.obj_id)
            .collect::<Vec<_>>();
        assert_eq!(actual, vec![id], "{p:?}");
        if id == ALTAR {
            let player = w.players.get_mut(USER).unwrap();
            player.position = pos(p.x - 1, p.y);
            player.prayer_points = 0;
            assert!(w.object_action(USER, p.x, p.y));
            assert!(w.players[USER].prayer_points > 0);
        }
    }
    for t in towns() {
        let (keeper, x, y) = t.merchant;
        let index = w
            .npcs
            .iter()
            .find(|n| n.npc_id == keeper && n.position == pos(x, y))
            .unwrap_or_else(|| panic!("missing merchant in {}", t.name))
            .index;
        let shop = crate::shops::shop_of_npc(keeper).unwrap();
        let item = crate::shops::shops()[shop]
            .items
            .iter()
            .find(|i| i.default_amount > 0 && i.item_id != ITEM_COINS)
            .unwrap()
            .item_id;
        let player = w.players.get_mut(USER).unwrap();
        player.position = pos(x - 1, y);
        player.shop_open = None;
        player.inventory.clear();
        assert!(player.add_item(ITEM_COINS, 1_000_000));
        assert!(w.talk_to(USER, index));
        assert_eq!(w.players[USER].shop_open, Some(shop), "{}", t.name);
        assert!(
            w.shop_action(USER, index, item, 1, true),
            "{} item {item}",
            t.name
        );
        assert_eq!(w.players[USER].count_item(item), 1);
        assert!(w.players[USER].count_item(ITEM_COINS) < 1_000_000);
    }
}

#[test]
fn draynor_merchant_matches_fortunatos_source_quest_spawn() {
    let town = towns().find(|t| t.name == "Draynor").unwrap();
    let (merchant, x, y) = town.merchant;
    let actor = rs2009_protocol::adventures::rag_and_bone_man::ACTORS
        .iter()
        .find(|(actor, _)| actor.id == merchant)
        .unwrap();
    assert_eq!((merchant, x, y), (3671, 3085, 3251));
    assert_eq!((x, y, 0), (actor.0.x, actor.0.y, actor.1));
}
#[test]
fn wilderness_boundaries_and_jewellery_charges() {
    for (y, lvl) in [
        (3519, 0),
        (3520, 1),
        (3679, 20),
        (3680, 21),
        (3759, 30),
        (3760, 31),
        (3968, 0),
    ] {
        assert_eq!(level(pos(3100, y)), lvl);
        assert_eq!(level(pos(3100, y + 6400)), lvl);
        assert_eq!(level(pos(2790, y)), 0);
    }
    let mut w = world();
    for (y, id, blocked, passes) in [
        (3679, 2552, 0, true),
        (3680, 2552, 0, false),
        (3759, 1712, 0, true),
        (3760, 1712, 0, false),
        (3759, 1712, 5, false),
    ] {
        let p = w.players.get_mut(USER).unwrap();
        p.inventory.clear();
        p.position = pos(3100, y);
        p.teleblock_ticks = blocked;
        assert!(p.add_item(id, 1));
        let family = crate::jewellery::family_index(id).unwrap();
        w.teleport_with_jewellery(USER, 0, family, 0);
        assert_eq!(w.players[USER].position != pos(3100, y), passes);
        assert_eq!(w.players[USER].inventory[0].id != id, passes);
    }
    let p = w.players.get_mut(USER).unwrap();
    p.teleblock_ticks = 0;
    p.position = pos(3100, 3680);
    w.chat(USER, "::home");
    assert_eq!(w.players[USER].position, pos(3100, 3680));
}
