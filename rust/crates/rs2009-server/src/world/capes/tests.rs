use super::*;
use crate::skills::SkillSet;
use packets::item_action::EQUIP;
use rs2009_db::{saves::ItemStack, Db};
const USER: &str = "master";

fn world() -> WorldState {
    let mut w = WorldState::new(
        rs2009_config::WorldProps::default(),
        Db::open_in_memory().unwrap(),
    );
    w.props.xp_rates_enabled = false;
    w.login_player(USER, "pw").unwrap();
    player(&mut w).inventory.clear();
    w
}
fn player(w: &mut WorldState) -> &mut Player {
    w.players.get_mut(USER).unwrap()
}
fn visit(w: &mut WorldState, id: u16) -> u16 {
    let n = w
        .npcs
        .iter()
        .find(|n| n.npc_id == id && n.alive() && n.position.plane == 0)
        .expect("missing cape master");
    let (index, position) = (n.index, n.position);
    player(w).position = position;
    index
}

#[test]
fn every_skill_has_a_live_master_and_an_independent_level_gate() {
    let mut w = world();
    assert_eq!(crate::skills::xp_for_level(99), LEVEL_99);
    for c in capes::CAPES {
        assert!(super::super::is_talkable(c.master));
        let index = visit(&mut w, c.master);
        let Requirement::Skill(skill) = c.requirement else {
            continue;
        };
        let mut xp = [0; skill_id::COUNT];
        xp[skill] = LEVEL_99 - 1;
        let p = player(&mut w);
        p.skills = SkillSet::from_xp(xp);
        p.inventory.clear();
        p.equipment.clear();
        p.add_item(ITEM_COINS, c.price());
        assert!(w.cape_shop(USER, index));
        assert!(player(&mut w).shop_open.is_none());
        w.add_player_xp(USER, skill, 1.0).unwrap();
        assert!(w.cape_shop(USER, index));
        assert!(!w.shop_action(USER, index, c.trimmed().unwrap(), 1, true));
        assert!(w.shop_action(USER, index, c.base, 1, true));
        assert_eq!(player(&mut w).count_item(ITEM_COINS), 0);
        assert!(w.item_action(USER, 0, EQUIP));
        assert!(w.item_action(USER, 0, EQUIP));
        assert_eq!(player(&mut w).equipment[0].id, c.base);
        assert_eq!(player(&mut w).equipment[1].id, c.hood());
        assert!(!w.cape_perk(USER, 0));
        w.trail_emote(USER, c.sequence);
        assert_eq!(player(&mut w).skills.levels()[skill], 100);
        assert!(!w.cape_perk(USER, c.sequence));
        w.add_player_xp(USER, skill, 1.0).unwrap();
        assert_eq!(player(&mut w).skills.levels()[skill], 100);
        w.tick_count += PERK_TICKS;
        w.tick_capes();
        assert_eq!(player(&mut w).skills.levels()[skill], 99);
        assert_eq!(player(&mut w).skills.xp[skill], LEVEL_99 + 1);
    }
}

#[test]
fn all_masters_can_be_visited_on_foot_and_sell_the_final_variant() {
    let mut w = world();
    let p = player(&mut w);
    p.skills = SkillSet::from_xp([LEVEL_99; skill_id::COUNT]);
    p.quest_points = 270;
    p.diaries.tasks.extend(0..48);
    let mut here = p.position;
    for c in capes::CAPES {
        let npc = w
            .npcs
            .iter()
            .find(|n| n.npc_id == c.master && n.position.plane == 0)
            .unwrap_or_else(|| panic!("missing ground-level {}", c.seller));
        let (index, pos) = (npc.index, npc.position);
        let destination = ground(pos.x - 1, pos.y);
        // Follow the native walk commands on the default, cache-free map.
        while here != destination {
            let step = |from: u16, to: u16| to.clamp(from - 32, from + 32);
            let next = ground(step(here.x, destination.x), step(here.y, destination.y));
            assert!(
                w.set_walk_target(USER, next.x, next.y, false),
                "{}",
                c.seller
            );
            for _ in 0..32 {
                w.tick_count += 1;
                w.tick_players();
                if w.players[USER].position == next {
                    break;
                }
            }
            here = w.players[USER].position;
            assert_eq!(here, next, "{}", c.seller);
        }
        let p = player(&mut w);
        p.inventory.clear();
        p.equipment.clear();
        assert!(p.add_item(ITEM_COINS, c.price()));
        assert!(w.cape_shop(USER, index));
        let item = c.trimmed().unwrap_or(c.base);
        if item != c.base {
            assert!(!w.shop_action(USER, index, c.base, 1, true));
        }
        assert!(w.shop_action(USER, index, item, 1, true), "{}", c.seller);
        assert!(w.item_action(USER, 0, EQUIP));
        assert!(w.item_action(USER, 0, EQUIP));
        assert_eq!(w.players[USER].equipment[0].id, item);
        assert_eq!(w.players[USER].equipment[1].id, c.hood());
        assert!(w.players[USER].inventory.is_empty());
        assert!(w.cape_perk(USER, c.sequence));
        w.tick_count += PERK_TICKS;
        w.tick_capes();
    }
}

#[test]
fn shop_packet_names_the_bundle_and_buy_revalidates_space_money_npc_and_position() {
    let mut w = world();
    let index = visit(&mut w, 4288);
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    w.attach_session(USER, tx);
    w.add_player_xp(USER, skill_id::ATTACK, LEVEL_99.into());
    assert!(w.talk_to(USER, index));
    let (npc, entries) = loop {
        let f = rx.try_recv().expect("missing shop frame");
        if f[0] == packets::OPCODE_SHOP {
            break packets::decode_shop(&f[1..]).unwrap();
        }
    };
    assert_eq!(npc, index);
    assert_eq!(entries.len(), 1);
    assert_eq!((entries[0].item_id, entries[0].price), (9747, 99000));
    assert!(!w.shop_action(USER, index, 9747, 1, true));
    let p = player(&mut w);
    p.add_item(ITEM_COINS, 99000);
    while p.add_item(526, 1) {}
    let before = p.inventory.clone();
    assert!(!w.shop_action(USER, index, 9747, 1, true));
    assert_eq!(player(&mut w).inventory, before);
    player(&mut w).inventory.pop();
    assert!(!w.shop_action(USER, index, 9749, 1, true));
    assert!(!w.shop_action(USER, index, 9747, 10, true));
    assert!(!w.shop_action(USER, index + 1, 9747, 1, true));
    player(&mut w).position.x += 5;
    assert!(!w.shop_action(USER, index, 9747, 1, true));
    player(&mut w).position.x -= 5;
    assert!(w.shop_action(USER, index, 9747, 1, true));
}

#[test]
fn second_mastery_trims_equipped_banked_and_carried_items_even_when_drained() {
    let mut w = world();
    w.add_player_xp(USER, skill_id::ATTACK, LEVEL_99.into());
    let p = player(&mut w);
    p.skills.drain_level(skill_id::ATTACK, 5);
    p.add_item(9747, 1);
    p.add_item(9749, 1);
    p.equipment.push(ItemStack {
        id: 9747,
        amount: 1,
    });
    p.bank.push(ItemStack {
        id: 9747,
        amount: 2,
    });
    p.bank_settings.assigned.insert(9747, 2);
    w.add_player_xp(USER, skill_id::SUMMONING, LEVEL_99.into());
    let p = player(&mut w);
    assert_eq!(p.count_item(9748), 2);
    assert_eq!(p.count_item(9749), 1);
    assert_eq!(
        p.bank.last().unwrap(),
        &ItemStack {
            id: 9748,
            amount: 2
        }
    );
    assert_eq!(p.bank_settings.assigned.get(&9748), Some(&2));
    assert_eq!(p.offer(*capes::item(12169).unwrap()), Ok(12170));
    assert!(p.can_wear_cape(9748));
    assert!(!p.can_wear_cape(9751));
}

#[test]
fn completion_rewards_recheck_eligibility_and_activate_only_the_worn_perk() {
    let mut w = world();
    let p = player(&mut w);
    p.quest_points = 269;
    p.diaries.tasks.extend(0..47);
    let mut xp = [LEVEL_99; skill_id::COUNT];
    xp[skill_id::HUNTER] -= 1;
    p.skills = SkillSet::from_xp(xp);
    for id in [9813, capes::DIARY, capes::MAX] {
        let c = capes::item(id).unwrap();
        let index = visit(&mut w, c.master);
        let p = player(&mut w);
        p.inventory.clear();
        p.add_item(id, 1);
        assert!(!w.item_action(USER, 0, EQUIP));
        assert!(w.cape_shop(USER, index));
        assert!(player(&mut w).shop_open.is_none());
        let p = player(&mut w);
        match id {
            9813 => {
                p.quest_points += 1;
                p.run_energy = 25;
            }
            capes::DIARY => {
                p.diaries.tasks.insert(47);
                p.prayer_points = 10;
            }
            _ => {
                p.skills.add_xp(skill_id::HUNTER, 1., 1.);
            }
        }
        p.inventory.clear();
        p.add_item(ITEM_COINS, c.price());
        assert!(w.cape_shop(USER, index));
        assert!(w.shop_action(USER, index, id, 1, true));
        assert!(!w.cape_perk(USER, c.sequence));
        assert!(w.item_action(USER, 0, EQUIP));
        assert!(w.cape_perk(USER, c.sequence));
        let p = player(&mut w);
        match id {
            9813 => assert_eq!(p.run_energy, 45),
            capes::DIARY => assert_eq!(p.prayer_points, 20),
            _ => {
                assert!(p.skills.levels().iter().all(|&l| l == 100));
                assert_eq!(p.skills.total_level(), 2376);
                assert_eq!(p.to_save().levels, [99; skill_id::COUNT]);
            }
        }
        w.tick_count += PERK_TICKS;
        w.tick_capes();
    }
}

#[test]
fn passive_perks_use_only_equipped_capes_and_include_max() {
    let dark = Position {
        x: 1750,
        y: 5200,
        plane: 0,
    };
    let stack = |id| ItemStack { id, amount: 1 };
    assert_ne!(
        crate::lights::overlay(dark, &[stack(9804)], &[stack(9806)]),
        0
    );
    for id in [9804, 9805, capes::MAX] {
        assert_eq!(crate::lights::overlay(dark, &[], &[stack(id)]), 0);
    }
    assert!(grants(&[stack(9802)], skill_id::COOKING));
    assert!(!grants(&[stack(9801)], skill_id::HITPOINTS));
    assert!(grants(&[stack(9768)], skill_id::HITPOINTS));
}
