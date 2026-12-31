use super::*;
use crate::skills::SkillSet;
const U: &str = "trollquest";
fn world() -> WorldState {
    let mut w = WorldState::new(Default::default(), rs2009_db::Db::open_in_memory().unwrap());
    w.props.xp_rates_enabled = false;
    w.props.default_xp_rate = 1.;
    w.login_player(U, "pw").unwrap();
    let p = w.players.get_mut(U).unwrap();
    p.inventory.clear();
    p.skills = SkillSet::from_xp([14_000_000; 24]);
    p.current_hp = 99;
    w
}
fn give(w: &mut WorldState, id: u16, n: u32) {
    assert!(w.players.get_mut(U).unwrap().add_item(id, n));
}
fn stage(w: &WorldState) -> u8 {
    w.players[U].stage(q::ID)
}
fn npc(w: &WorldState, id: u16) -> u16 {
    w.npcs.iter().find(|n| n.npc_id == id).unwrap().index
}
fn talk(w: &mut WorldState, id: u16, choice: u8) {
    let n = w.npcs.iter().find(|n| n.npc_id == id).unwrap();
    let index = n.index;
    assert!(n.alive(), "NPC {id} must be alive");
    w.players.get_mut(U).unwrap().position = Position {
        x: n.position.x - 1,
        ..n.position
    };
    assert!(w.talk_to(U, index));
    w.dialogue_choice(U, choice);
}
fn object(w: &mut WorldState, id: u16, plane: u8) {
    let (s, _) = q::OBJECTS
        .iter()
        .find(|(s, p)| s.id == id && *p == plane)
        .unwrap();
    w.players.get_mut(U).unwrap().position = Position {
        x: s.x - 1,
        y: s.y,
        plane,
    };
    assert!(w.object_action(U, s.x, s.y));
}
fn relog(w: &mut WorldState) {
    w.logout_player(U).unwrap();
    w.login_player(U, "pw").unwrap();
}
fn tick(w: &mut WorldState) {
    w.players.get_mut(U).unwrap().current_hp = 99;
    w.step_tick();
}
fn kill(w: &mut WorldState, id: u16) {
    let index = npc(w, id);
    let n = w.npcs.iter().find(|n| n.index == index).unwrap();
    assert!(
        sites(false).any(|s| s == (id, n.spawn)),
        "native quest spawn {id} {:?}",
        n.spawn
    );
    assert_eq!(n.hp, crate::world::npc_def(id).max_hp);
    w.players.get_mut(U).unwrap().position = Position {
        x: n.position.x - 1,
        ..n.position
    };
    assert!(w.attack_npc(U, index), "attack {id}");
    for _ in 0..800 {
        tick(w);
        if !w.npcs.iter().find(|n| n.index == index).unwrap().alive() {
            return;
        }
    }
    panic!("NPC {id} did not die");
}
fn start(w: &mut WorldState) {
    w.players.get_mut(U).unwrap().quests.insert(20, 100);
    talk(w, 1060, 0);
    assert_eq!(stage(w), 1);
}
fn boots(w: &mut WorldState) {
    give(w, 995, 12);
    talk(w, 1071, 0);
    assert_eq!(w.players[U].count_item(995), 0);
    assert_eq!(w.players[U].count_item(3105), 1);
    let slot = w.players[U]
        .inventory
        .iter()
        .position(|s| s.id == 3105)
        .unwrap() as u8;
    assert!(w.item_action(U, slot, packets::item_action::EQUIP));
    object(w, 3748, 0);
    assert_eq!(w.players[U].position, tile(2857, 3611));
}
fn dad(w: &mut WorldState) {
    object(w, 3782, 0);
    assert_eq!(stage(w), 3);
    let index = npc(w, 1125);
    let pos = w.npcs.iter().find(|n| n.index == index).unwrap().position;
    w.players.get_mut(U).unwrap().position = tile(pos.x - 1, pos.y);
    assert!(!w.attack_npc(U, index)); // attack opens original challenge first
    assert_eq!(stage(w), 3);
    w.dialogue_choice(U, 0);
    assert_eq!(stage(w), 4);
    assert_eq!(w.npcs.iter().find(|n| n.index == index).unwrap().hp, 120);
    for _ in 0..800 {
        tick(w);
        if w.players[U].troll_stronghold.dad_surrender || stage(w) == 5 {
            break;
        }
    }
    assert!(
        w.players[U].troll_stronghold.dad_surrender,
        "Dad must surrender before falling"
    );
    assert_eq!(stage(w), 4);
    assert!(w.players[U].combat_target.is_none());
    // A surrender persists; attacking is blocked until replying to Dad.
    assert!(!w.attack_npc(U, index));
    relog(w);
    assert!(w.players[U].troll_stronghold.dad_surrender);
    talk(w, 1125, 0);
    assert_eq!(stage(w), 5);
    assert!(!w.attack_npc(U, index));
    object(w, 3785, 0);
    object(w, 3757, 0);
    assert_eq!(w.players[U].position, tile(2907, 10019));
    // Both native cave mouths have working reverse actions.
    w.players.get_mut(U).unwrap().position = tile(2905, 10036);
    assert!(w.object_action(U, 2906, 10036));
    assert_eq!(w.players[U].position, tile(2908, 3654));
    object(w, 3759, 0);
    assert_eq!(w.players[U].position, tile(2893, 10074));
}
fn prison_access(w: &mut WorldState) {
    object(w, 18834, 0);
    assert_eq!(w.players[U].position.plane, 2);
    kill(w, 1115);
    assert_eq!(w.players[U].count_item(3135), 1);
    assert_eq!(stage(w), 5);
    relog(w);
    object(w, 18833, 2);
    object(w, 3780, 0);
    assert_eq!(stage(w), 8);
    assert_eq!(w.players[U].count_item(3135), 0);
    object(w, 3762, 0);
    assert_eq!(w.players[U].position, tile(2824, 10050));
}
#[test]
fn troll_stronghold_original_public_action_progression_supplies_rescues_lamps_and_relogin() {
    let mut w = world();
    start(&mut w);
    boots(&mut w);
    dad(&mut w);
    prison_access(&mut w);
    assert_eq!(crate::world::npc_def(1125).max_hp, 120);
    assert_eq!(crate::world::npc_def(1115).max_hp, 92);
    kill(&mut w, 1128);
    assert_eq!(w.players[U].count_item(3136), 1);
    object(&mut w, 3765, 0);
    assert_eq!(stage(&w), 9);
    // The original cells retain their keys; reopening cannot rescue twice.
    assert_eq!(w.players[U].count_item(3136), 1);
    object(&mut w, 3765, 0);
    assert_eq!(stage(&w), 9);
    relog(&mut w);
    assert_eq!(
        w.players[U]
            .journal()
            .iter()
            .find(|v| v.quest == 23)
            .unwrap()
            .stage,
        9
    );
    kill(&mut w, 1129);
    object(&mut w, 3767, 0);
    assert_eq!(stage(&w), 11);
    object(&mut w, 3761, 0);
    assert_eq!(w.players[U].position, tile(2827, 3646));
    relog(&mut w);
    let xp = w.players[U].skills.xp;
    let qp = w.players[U].quest_points;
    talk(&mut w, 1082, 0);
    assert_eq!(stage(&w), 100);
    assert_eq!(w.players[U].quest_points, qp + 1);
    assert_eq!(w.players[U].skills.xp, xp);
    assert_eq!(
        w.players[U]
            .inventory
            .iter()
            .filter(|s| s.id == 13227 && s.amount == 1)
            .count(),
        2
    );
    for remaining in [1, 0] {
        let slot = w.players[U]
            .inventory
            .iter()
            .position(|s| s.id == 13227)
            .unwrap() as u8;
        assert!(w.item_action(U, slot, packets::item_action::RUB));
        w.dialogue_choice(U, 0);
        w.dialogue_choice(U, 0);
        assert_eq!(w.players[U].count_item(13227), remaining);
        relog(&mut w);
    }
    assert_eq!(
        w.players[U].skills.xp[packets::skill_id::ATTACK],
        xp[0] + 20_000
    );
    talk(&mut w, 1082, 0);
    assert_eq!(w.players[U].count_item(13227), 0);
    assert_eq!(w.players[U].quest_points, qp + 1);
}
#[test]
fn troll_stronghold_start_access_boots_and_thieving_requirements_are_enforced() {
    let mut w = world();
    object(&mut w, 3782, 0);
    assert_eq!(stage(&w), 0);
    object(&mut w, 3762, 0);
    assert_eq!(w.players[U].position, tile(2826, 3646));
    // Denulth still offers Death Plateau if its prerequisite is incomplete.
    talk(&mut w, 1060, 0);
    assert_eq!(stage(&w), 0);
    let p = w.players.get_mut(U).unwrap();
    p.quests.insert(20, 100);
    p.skills.xp[packets::skill_id::AGILITY] = 0;
    talk(&mut w, 1060, 0);
    assert_eq!(stage(&w), 0);
    w.players.get_mut(U).unwrap().skills.xp[packets::skill_id::AGILITY] =
        crate::skills::xp_for_level(15);
    talk(&mut w, 1060, 1);
    assert_eq!(stage(&w), 0);
    talk(&mut w, 1060, 0);
    assert_eq!(stage(&w), 1);
    object(&mut w, 3748, 0);
    assert_eq!(w.players[U].position, tile(2856, 3612));
    give(&mut w, 3107, 1);
    let slot = w.players[U]
        .inventory
        .iter()
        .position(|s| s.id == 3107)
        .unwrap() as u8;
    assert!(w.item_action(U, slot, packets::item_action::EQUIP));
    object(&mut w, 3748, 0);
    assert_eq!(w.players[U].position, tile(2856, 3612));
    object(&mut w, 3785, 0);
    assert_eq!(w.players[U].position, tile(2922, 3618));
    object(&mut w, 3759, 0);
    assert_eq!(w.players[U].position, tile(2892, 3671));
    object(&mut w, 3780, 0);
    assert_eq!(stage(&w), 1);
    w.players.get_mut(U).unwrap().quests.insert(23, 8);
    w.players.get_mut(U).unwrap().skills.xp[packets::skill_id::THIEVING] = 0;
    talk(&mut w, 1128, 1);
    assert_eq!(w.players[U].count_item(3136), 0);
    object(&mut w, 3765, 0);
    assert_eq!(stage(&w), 8);
    // Combat is the original alternative at level 1 Thieving.
    kill(&mut w, 1128);
    object(&mut w, 3765, 0);
    assert_eq!(stage(&w), 9);
}
#[test]
fn troll_stronghold_reverse_rescue_order_and_pickpocket_keys_are_independent() {
    let mut w = world();
    w.players.get_mut(U).unwrap().quests.insert(23, 8);
    let index = npc(&w, 1129);
    let pos = w.npcs.iter().find(|n| n.index == index).unwrap().position;
    w.players.get_mut(U).unwrap().position = pos;
    assert!(w.pickpocket(U, index));
    assert_eq!(w.players[U].count_item(3137), 1);
    talk(&mut w, 1129, 1);
    assert_eq!(w.players[U].count_item(3137), 1);
    object(&mut w, 3767, 0);
    assert_eq!(stage(&w), 10);
    relog(&mut w);
    talk(&mut w, 1128, 1);
    assert_eq!(w.players[U].count_item(3136), 1);
    object(&mut w, 3765, 0);
    assert_eq!(stage(&w), 11);
}
#[test]
fn troll_stronghold_full_pack_keys_rewards_and_remote_replies_are_atomic() {
    let mut w = world();
    let p = w.players.get_mut(U).unwrap();
    p.quests.insert(23, 5);
    for _ in 0..28 {
        give(&mut w, 526, 1);
    }
    kill(&mut w, 1115);
    assert_eq!(w.players[U].count_item(3135), 0);
    assert_eq!(w.players[U].troll_stronghold.keys_due, 1);
    let before = w.players[U].inventory.clone();
    relog(&mut w);
    for _ in 0..17 {
        tick(&mut w);
    }
    talk(&mut w, 1115, 0);
    assert_eq!(w.players[U].inventory, before);
    assert_eq!(w.players[U].troll_stronghold.keys_due, 1);
    w.players.get_mut(U).unwrap().inventory.pop();
    talk(&mut w, 1115, 0);
    assert_eq!(w.players[U].count_item(3135), 1);
    assert_eq!(w.players[U].troll_stronghold.keys_due, 0);
    talk(&mut w, 1115, 0);
    assert_eq!(w.players[U].count_item(3135), 1);
    let p = w.players.get_mut(U).unwrap();
    p.quests.insert(23, 11);
    p.inventory.clear();
    for _ in 0..27 {
        give(&mut w, 526, 1);
    }
    let before = w.players[U].inventory.clone();
    let qp = w.players[U].quest_points;
    talk(&mut w, 1082, 0);
    assert_eq!(w.players[U].inventory, before);
    assert_eq!(stage(&w), 11);
    assert_eq!(w.players[U].quest_points, qp);
    relog(&mut w);
    w.players.get_mut(U).unwrap().inventory.pop();
    let index = npc(&w, 1082);
    let pos = w.npcs.iter().find(|n| n.index == index).unwrap().position;
    w.players.get_mut(U).unwrap().position = pos;
    assert!(w.talk_to(U, index));
    w.players.get_mut(U).unwrap().position = tile(3200, 3200);
    w.dialogue_choice(U, 0);
    assert_eq!(stage(&w), 11);
    assert_eq!(w.players[U].count_item(13227), 0);
    w.players.get_mut(U).unwrap().position = Position { plane: 1, ..pos };
    w.dialogue_choice(U, 0);
    assert_eq!(stage(&w), 11);
    talk(&mut w, 1082, 0);
    assert_eq!(stage(&w), 100);
    assert_eq!(w.players[U].count_item(13227), 2);
    assert_eq!(w.players[U].quest_points, qp + 1);
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].count_item(13227), 2);
}
#[test]
fn troll_stronghold_old_saves_reset_only_unfinished_condensed_stages() {
    use rs2009_db::saves::{PlayerSave, TrollStronghold};
    let mut s = PlayerSave::default();
    s.quests = vec![(23, 7), (24, 100), (20, 100)];
    s.quest_points = 5;
    let p = Player::from_save(
        1,
        U,
        rs2009_db::accounts::Rights::Player,
        rs2009_db::accounts::IronManMode::None,
        &s,
        0,
    );
    assert_eq!(p.stage(23), 0);
    assert_eq!(p.stage(20), 100);
    assert_eq!(p.quest_points, 5);
    assert!(p.troll_stronghold.source_stages);
    s.quests[0] = (23, 100);
    s.inventory = vec![rs2009_db::saves::ItemStack {
        id: 13227,
        amount: 1,
    }];
    let p = Player::from_save(
        1,
        U,
        rs2009_db::accounts::Rights::Player,
        rs2009_db::accounts::IronManMode::None,
        &s,
        0,
    );
    assert_eq!(p.stage(23), 100);
    assert_eq!(p.count_item(13227), 1);
    assert_eq!(p.quest_points, 5);
    s.quests[0] = (23, 10);
    s.troll_stronghold = TrollStronghold {
        source_stages: true,
        keys_due: 4,
        dad_surrender: true,
        ruthless: false,
    };
    let p = Player::from_save(
        1,
        U,
        rs2009_db::accounts::Rights::Player,
        rs2009_db::accounts::IronManMode::None,
        &s,
        0,
    );
    let round: PlayerSave =
        serde_json::from_str(&serde_json::to_string(&p.to_save()).unwrap()).unwrap();
    assert_eq!(round.troll_stronghold, s.troll_stronghold);
    assert_eq!(p.stage(23), 10);
}

#[test]
fn troll_stronghold_full_pack_pickpocket_claim_survives_login_and_bank_ownership_blocks_duplicates()
{
    let mut w = world();
    w.players.get_mut(U).unwrap().quests.insert(23, 8);
    for _ in 0..28 {
        give(&mut w, 526, 1);
    }
    let index = npc(&w, 1128);
    let pos = w.npcs.iter().find(|n| n.index == index).unwrap().position;
    w.players.get_mut(U).unwrap().position = pos;
    assert!(w.pickpocket(U, index));
    assert_eq!(w.players[U].count_item(3136), 0);
    assert_eq!(w.players[U].troll_stronghold.keys_due, 2);
    relog(&mut w);
    w.players.get_mut(U).unwrap().inventory.pop();
    talk(&mut w, 1128, 0);
    assert_eq!(w.players[U].count_item(3136), 1);
    assert_eq!(w.players[U].troll_stronghold.keys_due, 0);
    let p = w.players.get_mut(U).unwrap();
    let key = p.inventory.pop().unwrap();
    assert_eq!(key.id, 3136);
    p.bank.push(key);
    relog(&mut w);
    talk(&mut w, 1128, 1);
    assert_eq!(w.players[U].count_item(3136), 0);
    assert_eq!(w.players[U].troll_stronghold.keys_due, 0);
    assert_eq!(
        w.players[U]
            .bank
            .iter()
            .filter(|s| s.id == 3136)
            .map(|s| s.amount)
            .sum::<u32>(),
        1
    );
}

// Follow public walking and object actions between the curated native sites.
// Only the initial quest-giver position and trained skills are fixtures.
#[test]
fn troll_stronghold_route_is_reachable_on_the_cacheless_native_map() {
    fn walk(w: &mut WorldState, x: u16, y: u16) {
        let plane = w.players[U].position.plane;
        while w.tick_count < w.players[U].stunned_until {
            tick(w);
        }
        assert!(
            w.set_walk_target(U, x, y, false),
            "route to {x},{y} on {plane}"
        );
        for _ in 0..400 {
            if w.players[U].walk_path.is_empty() {
                break;
            }
            tick(w);
        }
        assert_eq!(w.players[U].position, Position { x, y, plane });
    }
    fn visit(w: &mut WorldState, id: u16, choice: u8) {
        let n = w.npcs.iter().find(|n| n.npc_id == id).unwrap();
        let (index, pos) = (n.index, n.position);
        walk(w, pos.x - 1, pos.y);
        assert!(w.talk_to(U, index));
        w.dialogue_choice(U, choice);
    }
    fn cross(w: &mut WorldState, id: u16, x: u16, y: u16) {
        walk(w, x, y);
        let plane = w.players[U].position.plane;
        let (s, _) = q::OBJECTS
            .iter()
            .find(|(s, p)| {
                s.id == id && *p == plane && s.x.abs_diff(x) <= 1 && s.y.abs_diff(y) <= 1
            })
            .unwrap();
        assert!(w.object_action(U, s.x, s.y));
    }
    let mut w = world();
    start(&mut w);
    give(&mut w, 995, 12);
    visit(&mut w, 1071, 0);
    let slot = w.players[U]
        .inventory
        .iter()
        .position(|s| s.id == 3105)
        .unwrap() as u8;
    assert!(w.item_action(U, slot, packets::item_action::EQUIP));
    cross(&mut w, 3748, 2857, 3611);
    assert_eq!(w.players[U].position, tile(2857, 3613));
    cross(&mut w, 3782, 2896, 3618);
    visit(&mut w, 1125, 0);
    for _ in 0..800 {
        tick(&mut w);
        if w.players[U].troll_stronghold.dad_surrender {
            break;
        }
    }
    assert!(w.players[U].troll_stronghold.dad_surrender);
    visit(&mut w, 1125, 0);
    assert_eq!(stage(&w), 5);
    cross(&mut w, 3785, 2923, 3617);
    cross(&mut w, 3757, 2904, 3642);
    cross(&mut w, 3758, 2906, 10035);
    cross(&mut w, 3759, 2893, 3670);
    cross(&mut w, 18834, 2831, 10071);
    walk(&mut w, q::GENERAL.x - 1, q::GENERAL.y);
    kill(&mut w, 1115);
    cross(&mut w, 18833, 2831, 10071);
    cross(&mut w, 3780, 2831, 10063);
    assert_eq!(stage(&w), 8);
    visit(&mut w, 1128, 1);
    cross(&mut w, 3765, 2830, 10082);
    visit(&mut w, 1129, 1);
    cross(&mut w, 3767, 2830, 10078);
    assert_eq!(stage(&w), 11);
    cross(&mut w, 3761, 2824, 10050);
    visit(&mut w, 1082, 0);
    assert_eq!(stage(&w), 100);
    assert_eq!(w.players[U].count_item(13227), 2);
}

#[test]
fn troll_stronghold_dad_continued_fight_and_delayed_hits_respect_surrender() {
    let mut w = world();
    w.players.get_mut(U).unwrap().quests.insert(23, 3);
    talk(&mut w, 1125, 0);
    let index = npc(&w, 1125);
    for _ in 0..800 {
        tick(&mut w);
        if w.players[U].troll_stronghold.dad_surrender {
            break;
        }
    }
    assert!(w.players[U].troll_stronghold.dad_surrender);
    let hp = w.npcs.iter().find(|n| n.index == index).unwrap().hp;
    let generation = w.npc_generations.get(&index).copied().unwrap_or(0);
    w.spell_hits.push(super::super::super::magic::PendingHit {
        caster: U.into(),
        caster_uid: w.players[U].uid,
        target: index,
        generation,
        spell: rs2009_protocol::magic::SPELLS[0],
        damage: 100,
        at: w.tick_count + 1,
    });
    tick(&mut w);
    assert_eq!(w.npcs.iter().find(|n| n.index == index).unwrap().hp, hp);
    talk(&mut w, 1125, 1);
    assert_eq!(stage(&w), 5);
    assert!(w.players[U].troll_stronghold.ruthless);
    for _ in 0..800 {
        tick(&mut w);
        if !w.npcs.iter().find(|n| n.index == index).unwrap().alive() {
            break;
        }
    }
    assert!(!w.npcs.iter().find(|n| n.index == index).unwrap().alive());
    relog(&mut w);
    assert_eq!(stage(&w), 5);
    assert!(w.players[U].troll_stronghold.ruthless);
}
