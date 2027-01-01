use super::*;
use rs2009_db::saves::{ItemStack, PlayerSave};
const U: &str = "barbarian";
fn world() -> WorldState {
    SUCCESS_ROLL.with(|r| r.set(Some(0.0)));
    let mut w = WorldState::new(Default::default(), rs2009_db::Db::open_in_memory().unwrap());
    w.props.xp_rates_enabled = false;
    w.props.default_xp_rate = 1.;
    w.login_player(U, "pw").unwrap();
    let p = w.players.get_mut(U).unwrap();
    p.inventory.clear();
    p.equipment.clear();
    p.current_hp = 99;
    p.skills = crate::skills::SkillSet::from_xp([crate::skills::xp_for_level(99); 24]);
    w
}
fn give(w: &mut WorldState, id: u16, n: u32) {
    for _ in 0..n {
        assert!(w.players.get_mut(U).unwrap().add_item(id, 1));
    }
}
fn actor(w: &mut WorldState, id: u16) -> u16 {
    let n = w
        .npcs
        .iter()
        .find(|n| n.npc_id == id && sites(false).any(|s| s == (id, n.spawn)))
        .unwrap();
    let (index, pos) = (n.index, n.position);
    w.players.get_mut(U).unwrap().position = Position {
        x: pos.x - 1,
        ..pos
    };
    assert!(w.talk_to(U, index));
    index
}
fn lesson(w: &mut WorldState, t: usize) {
    actor(w, 2725);
    let (cat, topic) = match t {
        q::ROD => (0, 0),
        q::FIST => (0, 1),
        q::HERBLORE => (0, 2),
        q::SPEAR => (1, 0),
        q::HASTA => (1, 1),
        q::BOW => (2, 0),
        _ => (2, 1),
    };
    w.dialogue_choice(U, cat);
    w.dialogue_choice(U, topic);
}
fn object(w: &mut WorldState, id: u16) {
    let (_, pos) = sites(true).find(|&(i, _)| i == id).unwrap();
    w.players.get_mut(U).unwrap().position = Position {
        x: pos.x - 1,
        ..pos
    };
    assert!(w.object_action(U, pos.x, pos.y));
}
fn pair(w: &mut WorldState, a: u16, b: u16) {
    let p = &w.players[U];
    let a = p.inventory.iter().position(|s| s.id == a).unwrap() as u8;
    let b = p
        .inventory
        .iter()
        .enumerate()
        .find(|(i, s)| s.id == b && *i != a as usize)
        .unwrap()
        .0 as u8;
    assert!(w.use_item_on_item(U, a, b));
}
fn ticks(w: &mut WorldState, n: usize) {
    for _ in 0..n {
        w.step_tick();
    }
}
fn relog(w: &mut WorldState) {
    w.logout_player(U).unwrap();
    w.login_player(U, "pw").unwrap();
}
fn progress(w: &WorldState) -> [u8; 7] {
    w.players[U].barbarian_training.stages
}
fn pack(w: &WorldState) -> Vec<ItemStack> {
    w.players[U].inventory.clone()
}
fn fish(w: &mut WorldState, id: u16, choice: u8) {
    actor(w, id);
    w.dialogue_choice(U, choice);
    ticks(w, 5);
}
fn bow(w: &mut WorldState, log: u16) {
    w.players.get_mut(U).unwrap().position = tile(2495, 3482);
    pair(w, 841, log);
    ticks(w, 3);
}
fn trained_rod(w: &mut WorldState) {
    lesson(w, q::ROD);
    object(w, 25268);
    give(w, 314, 1);
    fish(w, 2722, 0);
    lesson(w, q::ROD);
}
#[test]
fn barbarian_independent_lessons_do_not_impose_the_old_bundled_skill_gate() {
    let mut w = world();
    w.players.get_mut(U).unwrap().skills = crate::skills::SkillSet::from_xp([0; 24]);
    lesson(&mut w, q::ROD);
    lesson(&mut w, q::FIST);
    lesson(&mut w, q::BOW);
    assert_eq!(progress(&w), [1, 1, 0, 0, 0, 1, 0]);
    let xp = w.players[U].skills.xp;
    let before = pack(&w);
    for t in [q::HERBLORE, q::HASTA, q::PYRE] {
        lesson(&mut w, t);
    }
    assert_eq!(progress(&w), [1, 1, 0, 0, 0, 1, 0]);
    assert_eq!(w.players[U].skills.xp, xp);
    assert_eq!(pack(&w), before);
    object(&mut w, 25268);
    give(&mut w, 314, 1);
    let before = pack(&w);
    fish(&mut w, 2722, 0);
    assert_eq!(pack(&w), before);
    assert_eq!(progress(&w)[q::ROD], 1);
    give(&mut w, 841, 1);
    give(&mut w, 1521, 1);
    let before = pack(&w);
    bow(&mut w, 1521);
    assert_eq!(pack(&w), before);
    assert_eq!(progress(&w)[q::BOW], 1);
}
#[test]
fn barbarian_rod_first_catch_report_and_relog_have_exact_rewards() {
    let mut w = world();
    lesson(&mut w, q::ROD);
    object(&mut w, 25268);
    object(&mut w, 25268);
    assert_eq!(w.players[U].inventory_count(11323), 1);
    give(&mut w, 314, 2);
    let xp = w.players[U].skills.xp;
    actor(&mut w, 2722);
    w.dialogue_choice(U, 0);
    ticks(&mut w, 4);
    assert_eq!(progress(&w)[q::ROD], 1);
    assert_eq!(w.players[U].inventory_count(11328), 0);
    ticks(&mut w, 1);
    assert_eq!(progress(&w)[q::ROD], 2);
    assert_eq!(w.players[U].inventory_count(11328), 1);
    assert_eq!(w.players[U].inventory_count(314), 1);
    for (s, n) in [(FISHING, 50), (STRENGTH, 5), (AGILITY, 5)] {
        assert_eq!(w.players[U].skills.xp[s] - xp[s], n);
    }
    relog(&mut w);
    assert_eq!(progress(&w)[q::ROD], 2);
    let xp = w.players[U].skills.xp;
    lesson(&mut w, q::ROD);
    assert_eq!(progress(&w)[q::ROD], 3);
    assert_eq!(w.players[U].skills.xp, xp);
    assert_eq!(w.players[U].quest_points, 0);
    w.dialogue_choice(U, 0);
    assert_eq!(progress(&w)[q::ROD], 3);
    fish(&mut w, 2722, 0);
    assert_eq!(progress(&w)[q::ROD], 3);
    assert_eq!(w.players[U].inventory_count(11328), 2);
    relog(&mut w);
    assert_eq!(progress(&w)[q::ROD], 3);
    assert_eq!(w.players[U].inventory_count(11340), 1);
}
#[test]
fn barbarian_barehand_levels_and_harpoon_fallback_preserve_ordinary_fishing() {
    let mut w = world();
    let mut xp = [0; 24];
    xp[FISHING] = crate::skills::xp_for_level(55);
    xp[STRENGTH] = crate::skills::xp_for_level(35);
    w.players.get_mut(U).unwrap().skills = crate::skills::SkillSet::from_xp(xp);
    give(&mut w, 311, 1);
    fish(&mut w, 312, 0);
    assert_eq!(w.players[U].inventory_count(359), 1);
    assert_eq!(progress(&w)[q::FIST], 0);
    assert_eq!(w.players[U].skills.xp[STRENGTH], xp[STRENGTH]);
    lesson(&mut w, q::FIST);
    fish(&mut w, 312, 0);
    assert_eq!(progress(&w)[q::FIST], 1);
    w.players
        .get_mut(U)
        .unwrap()
        .inventory
        .retain(|s| s.id != 311);
    let before = pack(&w);
    w.players
        .get_mut(U)
        .unwrap()
        .skills
        .drain_level(STRENGTH, 1);
    fish(&mut w, 312, 0);
    w.players.get_mut(U).unwrap().skills = crate::skills::SkillSet::from_xp(xp);
    assert_eq!(pack(&w), before);
    let xp = w.players[U].skills.xp;
    fish(&mut w, 312, 0);
    assert_eq!(progress(&w)[q::FIST], 2);
    assert_eq!(w.players[U].skills.xp[FISHING] - xp[FISHING], 80);
    assert_eq!(w.players[U].skills.xp[STRENGTH] - xp[STRENGTH], 8);
    lesson(&mut w, q::FIST);
    assert_eq!(progress(&w)[q::FIST], 3);
    relog(&mut w);
    assert_eq!(progress(&w)[q::FIST], 3);
}
#[test]
fn barbarian_bow_requires_oak_to_advance_and_tinderbox_cannot_demonstrate_it() {
    let mut w = world();
    lesson(&mut w, q::BOW);
    give(&mut w, 841, 1);
    give(&mut w, 1511, 2);
    give(&mut w, 1521, 1);
    give(&mut w, 590, 1);
    w.players.get_mut(U).unwrap().position = tile(2494, 3482);
    pair(&mut w, 590, 1511);
    assert_eq!(progress(&w)[q::BOW], 1);
    bow(&mut w, 1511);
    assert_eq!(progress(&w)[q::BOW], 1);
    w.players.get_mut(U).unwrap().position = tile(2496, 3482);
    let xp = w.players[U].skills.xp[FIREMAKING];
    pair(&mut w, 841, 1521);
    ticks(&mut w, 3);
    assert_eq!(w.players[U].skills.xp[FIREMAKING] - xp, 60);
    assert_eq!(progress(&w)[q::BOW], 2);
    assert_eq!(w.players[U].inventory_count(841), 1);
    relog(&mut w);
    lesson(&mut w, q::BOW);
    assert_eq!(progress(&w)[q::BOW], 3);
}
#[test]
fn barbarian_attack_mix_must_be_made_then_handed_in_from_pack() {
    let mut w = world();
    trained_rod(&mut w);
    lesson(&mut w, q::HERBLORE);
    give(&mut w, 123, 1);
    give(&mut w, 11324, 1);
    let xp = w.players[U].skills.xp[HERBLORE];
    pair(&mut w, 123, 11324);
    assert_eq!(progress(&w)[q::HERBLORE], 2);
    assert_eq!(w.players[U].skills.xp[HERBLORE] - xp, 8);
    assert_eq!(w.players[U].inventory_count(11429), 1);
    let p = w.players.get_mut(U).unwrap();
    p.inventory.retain(|s| s.id != 11429);
    p.bank.push(ItemStack {
        id: 11429,
        amount: 1,
    });
    lesson(&mut w, q::HERBLORE);
    assert_eq!(progress(&w)[q::HERBLORE], 2);
    give(&mut w, 11429, 1);
    let xp = w.players[U].skills.xp;
    lesson(&mut w, q::HERBLORE);
    assert_eq!(progress(&w)[q::HERBLORE], 3);
    assert_eq!(w.players[U].inventory_count(11429), 0);
    assert_eq!(w.players[U].skills.xp, xp);
    relog(&mut w);
    assert_eq!(progress(&w)[q::HERBLORE], 3);
}
#[test]
fn barbarian_all_source_mixes_enforce_egg_and_level_without_changing_other_skills() {
    let mut w = world();
    w.players.get_mut(U).unwrap().barbarian_training.stages[q::HERBLORE] = 3;
    for r in MIXES {
        let mut base = [crate::skills::xp_for_level(99); 24];
        base[HERBLORE] = crate::skills::xp_for_level(r.level - 1);
        w.players.get_mut(U).unwrap().skills = crate::skills::SkillSet::from_xp(base);
        w.players.get_mut(U).unwrap().inventory.clear();
        give(&mut w, r.input, 1);
        give(&mut w, 11326, 1);
        let before = pack(&w);
        let xp = w.players[U].skills.xp;
        pair(&mut w, r.input, 11326);
        assert_eq!(pack(&w), before);
        assert_eq!(w.players[U].skills.xp, xp);
        base[HERBLORE] = crate::skills::xp_for_level(r.level);
        let p = w.players.get_mut(U).unwrap();
        p.skills = crate::skills::SkillSet::from_xp(base);
        p.skills.drain_level(HERBLORE, 2);
        w.players.get_mut(U).unwrap().inventory.clear();
        give(&mut w, r.input, 1);
        give(&mut w, 11326, 1);
        let xp = w.players[U].skills.xp;
        pair(&mut w, r.input, 11326);
        assert_eq!(w.players[U].inventory_count(r.output), 1);
        let mut want = xp;
        want[HERBLORE] += r.xp.round() as u32;
        assert_eq!(w.players[U].skills.xp, want);
        if !r.roe {
            w.players.get_mut(U).unwrap().inventory.clear();
            give(&mut w, r.input, 1);
            give(&mut w, 11324, 1);
            let before = pack(&w);
            pair(&mut w, r.input, 11324);
            assert_eq!(pack(&w), before);
        }
    }
    assert_eq!(MIXES.len(), 24);
}
#[test]
fn barbarian_spear_uses_the_source_absent_trio_prerequisites_and_cumulative_qp() {
    let mut w = world();
    w.players.get_mut(U).unwrap().barbarian_training.stages[q::FIST] = 3;
    let levels = [(AGILITY, 15), (COOKING, 30), (FISHING, 65)];
    let mut xp = [0; 24];
    for (skill, level) in levels {
        xp[skill] = crate::skills::xp_for_level(level);
    }
    for fail in 0..5 {
        let p = w.players.get_mut(U).unwrap();
        p.skills = crate::skills::SkillSet::from_xp(xp);
        p.quests.insert(38, 100);
        p.quest_points = 6;
        p.barbarian_training.stages[q::SPEAR] = 0;
        match fail {
            0..=2 => {
                let (skill, level) = levels[fail];
                let mut x = xp;
                x[skill] = crate::skills::xp_for_level(level - 1);
                p.skills = crate::skills::SkillSet::from_xp(x);
            }
            3 => p.quest_points = 5,
            _ => {
                p.quests.insert(38, 7);
            }
        }
        lesson(&mut w, q::SPEAR);
        assert_eq!(progress(&w)[q::SPEAR], 0, "case {fail}");
        assert!(w.players[U].barbarian_training.spear_rejected);
    }
    let p = w.players.get_mut(U).unwrap();
    p.skills = crate::skills::SkillSet::from_xp(xp);
    p.quests.insert(38, 100);
    p.quest_points = 6;
    // Base skill requirements are not temporary-level checks. Registered Jungle
    // completion does not recursively demand its own old prerequisites again.
    p.skills.drain_level(FISHING, 10);
    p.quests.remove(&19);
    lesson(&mut w, q::SPEAR);
    assert_eq!(progress(&w)[q::SPEAR], 1);
    assert!(!w.players[U].barbarian_training.spear_rejected);
    assert!(adventures::all().all(|a| a.name != "Tai Bwo Wannai Trio"));
    assert_eq!(
        source_quest_requirement(&w.players[U], "Tai Bwo Wannai Trio"),
        (true, 6)
    );
    relog(&mut w);
    assert_eq!(progress(&w)[q::SPEAR], 1);
}
#[test]
fn barbarian_previously_learned_smithing_has_six_exact_recipes_and_hasta_equip_gate() {
    let mut w = world();
    w.item_defs = crate::items::ItemDefs::load(std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../game/data/item_configs.json"
    )))
    .unwrap();
    give(&mut w, 11367, 1);
    assert!(!w.item_action(U, 0, packets::item_action::EQUIP));
    // A saved source lesson is the action precondition. Trio's absent route is tested separately.
    w.players.get_mut(U).unwrap().barbarian_training.stages[q::SPEAR] = 1;
    for (i, r) in SMITH.iter().enumerate() {
        w.players.get_mut(U).unwrap().inventory.clear();
        give(&mut w, 2347, 1);
        give(&mut w, r.bar, 1);
        give(&mut w, r.log, 1);
        let xp = w.players[U].skills.xp[SMITHING];
        object(&mut w, 25349);
        w.dialogue_choice(U, i as u8);
        w.dialogue_choice(U, 0);
        ticks(&mut w, 5);
        assert_eq!(w.players[U].inventory_count(r.spear), 1);
        assert_eq!(w.players[U].skills.xp[SMITHING] - xp, r.xp as u32);
    }
    assert_eq!(progress(&w)[q::SPEAR], 2);
    // Reported source spear stage exposes hasta lesson; its manufacture unlocks equipment at 2.
    w.players.get_mut(U).unwrap().barbarian_training.stages[q::SPEAR] = 3;
    lesson(&mut w, q::HASTA);
    assert_eq!(progress(&w)[q::HASTA], 1);
    for (i, r) in SMITH.iter().enumerate() {
        w.players.get_mut(U).unwrap().inventory.clear();
        give(&mut w, 2347, 1);
        give(&mut w, r.bar, 1);
        give(&mut w, r.log, 1);
        object(&mut w, 25349);
        w.dialogue_choice(U, i as u8);
        w.dialogue_choice(U, 1);
        ticks(&mut w, 5);
        assert_eq!(w.players[U].inventory_count(r.hasta), 1);
    }
    give(&mut w, 11367, 1);
    let slot = w.players[U]
        .inventory
        .iter()
        .position(|s| s.id == 11367)
        .unwrap() as u8;
    assert!(w.item_action(U, slot, packets::item_action::EQUIP));
    relog(&mut w);
    assert_eq!(progress(&w)[q::HASTA], 2);
    lesson(&mut w, q::HASTA);
    assert_eq!(progress(&w)[q::HASTA], 3);
}
#[test]
fn barbarian_pyre_chewed_bones_grant_exact_log_xp_and_prayer_charges_once() {
    let mut w = world();
    w.players.get_mut(U).unwrap().barbarian_training.stages[q::BOW] = 3;
    lesson(&mut w, q::PYRE);
    assert_eq!(w.players[U].inventory_count(11339), 1);
    give(&mut w, 1351, 1);
    give(&mut w, 590, 1);
    give(&mut w, 1511, 1);
    give(&mut w, 11338, 1);
    let xp = w.players[U].skills.xp;
    object(&mut w, 25286);
    w.dialogue_choice(U, 0);
    ticks(&mut w, 23);
    assert_eq!(progress(&w)[q::PYRE], 1);
    ticks(&mut w, 1);
    assert_eq!(progress(&w)[q::PYRE], 2);
    assert_eq!(w.players[U].skills.xp[CRAFTING] - xp[CRAFTING], 10);
    assert_eq!(w.players[U].skills.xp[FIREMAKING] - xp[FIREMAKING], 40);
    assert_eq!(w.players[U].barbarian_training.prayer_bonus, 1);
    assert_eq!(w.players[U].inventory_count(11338), 0);
    let mut rewards = std::collections::BTreeMap::new();
    for r in pack(&w)
        .into_iter()
        .filter(|s| !matches!(s.id, 11339 | 11340 | 1351 | 590))
    {
        *rewards.entry(r.id).or_insert(0) += r.amount;
    }
    assert!(!rewards.is_empty());
    for (rid, n) in rewards {
        assert!(
            rid == 11335
                || PYRE_REWARDS
                    .iter()
                    .any(|&(id, min, max, _)| id == rid && (min..=max).contains(&n))
        );
    }
    relog(&mut w);
    lesson(&mut w, q::PYRE);
    assert_eq!(progress(&w)[q::PYRE], 3);
    assert_eq!(w.players[U].barbarian_training.prayer_bonus, 1);
    give(&mut w, 526, 2);
    let xp = w.players[U].skills.xp[PRAYER];
    for _ in 0..2 {
        let slot = w.players[U]
            .inventory
            .iter()
            .position(|s| s.id == 526)
            .unwrap() as u8;
        assert!(w.item_action(U, slot, packets::item_action::BURY));
    }
    assert_eq!(w.players[U].skills.xp[PRAYER] - xp, 23);
    assert_eq!(w.players[U].barbarian_training.prayer_bonus, 0);
}
#[test]
fn barbarian_mangled_bones_never_complete_or_bless_and_summon_a_real_hostile_spirit() {
    let mut w = world();
    w.players.get_mut(U).unwrap().barbarian_training.stages[q::PYRE] = 1;
    for id in [1351, 590, 1511, 11337] {
        give(&mut w, id, 1);
    }
    object(&mut w, 25286);
    w.dialogue_choice(U, 0);
    ticks(&mut w, 24);
    assert_eq!(progress(&w)[q::PYRE], 1);
    assert_eq!(w.players[U].barbarian_training.prayer_bonus, 0);
    let (index, _) = w.players[U].barbarian_trial.spirit.unwrap();
    let n = w.npcs.iter().find(|n| n.index == index).unwrap();
    assert_eq!((n.npc_id, n.hp, n.target.as_deref()), (752, 190, Some(U)));
    w.players.get_mut(U).unwrap().position = tile(2500, 3480);
    ticks(&mut w, 1);
    assert!(w.players[U].barbarian_trial.spirit.is_none());
    assert!(!w.npcs.iter().any(|n| n.index == index));
}
#[test]
fn barbarian_stale_invalid_moved_dead_and_replaced_actions_cannot_award() {
    let mut w = world();
    lesson(&mut w, q::ROD);
    object(&mut w, 25268);
    give(&mut w, 314, 10);
    for invalid in [3, 254] {
        actor(&mut w, 2722);
        w.dialogue_choice(U, invalid);
        ticks(&mut w, 5);
        assert_eq!(w.players[U].inventory_count(11328), 0);
    }
    for kind in 0..5 {
        let index = actor(&mut w, 2722);
        w.dialogue_choice(U, 0);
        let before = pack(&w);
        match kind {
            0 => {
                let pos = w.players[U].position;
                assert!(w.set_walk_target(U, pos.x - 1, pos.y, false));
            }
            1 => {
                w.players.get_mut(U).unwrap().current_hp = 0;
            }
            2 => {
                *w.npc_generations.entry(index).or_default() += 1;
            }
            3 => {
                relog(&mut w);
            }
            _ => {
                actor(&mut w, 2725);
            }
        }
        ticks(&mut w, 5);
        assert_eq!(pack(&w), before);
        assert_eq!(progress(&w)[q::ROD], 1);
        w.players.get_mut(U).unwrap().current_hp = 99;
    }
    actor(&mut w, 2722);
    w.dialogue_choice(U, 0);
    ticks(&mut w, 5);
    actor(&mut w, 2725);
    let before = pack(&w);
    w.dialogue_choice(U, 254);
    ticks(&mut w, 5);
    assert_eq!(pack(&w), before);
}
#[test]
fn barbarian_material_and_capacity_failures_do_not_consume_or_progress() {
    let mut w = world();
    lesson(&mut w, q::ROD);
    object(&mut w, 25268);
    give(&mut w, 314, 1);
    while w.players[U].inventory.len() < 28 {
        give(&mut w, 1965, 1);
    }
    let before = pack(&w);
    fish(&mut w, 2722, 0);
    assert_eq!(pack(&w), before);
    assert_eq!(progress(&w)[q::ROD], 1);
    w.players
        .get_mut(U)
        .unwrap()
        .inventory
        .retain(|s| s.id != 1965);
    actor(&mut w, 2722);
    w.dialogue_choice(U, 0);
    w.players
        .get_mut(U)
        .unwrap()
        .inventory
        .retain(|s| s.id != 314);
    let before = pack(&w);
    ticks(&mut w, 5);
    assert_eq!(pack(&w), before);
    assert_eq!(progress(&w)[q::ROD], 1);
    w.players.get_mut(U).unwrap().barbarian_training.stages[q::SPEAR] = 1;
    w.players.get_mut(U).unwrap().inventory.clear();
    give(&mut w, 2349, 1);
    give(&mut w, 1511, 1);
    let before = pack(&w);
    object(&mut w, 25349);
    w.dialogue_choice(U, 0);
    w.dialogue_choice(U, 0);
    ticks(&mut w, 5);
    assert_eq!(pack(&w), before);
}
#[test]
fn barbarian_whirlpool_preserves_the_training_gate_and_physical_travel_ignores_teleblock() {
    let mut w = world();
    w.players.get_mut(U).unwrap().teleblock_ticks = 50;
    let hp = w.players[U].current_hp;
    object(&mut w, 25274);
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].position, tile(2531, 3446));
    assert_eq!(w.players[U].current_hp, hp - 12);
    w.players.get_mut(U).unwrap().barbarian_training.stages[q::PYRE] = 1;
    object(&mut w, 25274);
    w.dialogue_choice(U, 0);
    assert_eq!(
        w.players[U].position,
        Position {
            x: 1763,
            y: 5365,
            plane: 1
        }
    );
    object(&mut w, 25216);
    assert_eq!(w.players[U].position, tile(2532, 3412));
}
#[test]
fn barbarian_legacy_migration_does_not_fabricate_demonstrations_and_preserves_items() {
    let mut w = world();
    let mut save = w.players[U].to_save();
    save.barbarian_training = Default::default();
    save.quests.push((q::ID, 100));
    save.inventory.push(ItemStack {
        id: 11323,
        amount: 1,
    });
    let before = save.inventory.clone();
    Player::migrate_barbarian_training(&mut save);
    assert_eq!(save.barbarian_training.stages, [0; 7]);
    assert_eq!(save.inventory, before);
    assert!(!save.quests.iter().any(|&(id, _)| id == q::ID));
    save.barbarian_training.stages = [1, 2, 3, 0, 0, 3, 2];
    let json = serde_json::to_string(&save).unwrap();
    let mut loaded: PlayerSave = serde_json::from_str(&json).unwrap();
    Player::migrate_barbarian_training(&mut loaded);
    assert_eq!(loaded.barbarian_training, save.barbarian_training);
    let _ = &mut w;
}

#[test]
fn barbarian_potion_doses_are_obtainable_from_ordinary_three_dose_potions() {
    let mut w = world();
    give(&mut w, 121, 2);
    let xp = w.players[U].skills.xp;
    pair(&mut w, 121, 121);
    assert_eq!(w.players[U].inventory_count(2428), 1);
    assert_eq!(w.players[U].inventory_count(123), 1);
    give(&mut w, 229, 1);
    let before = pack(&w);
    pair(&mut w, 2428, 229);
    assert_eq!(pack(&w), before);
    trained_rod(&mut w);
    lesson(&mut w, q::HERBLORE);
    pair(&mut w, 2428, 229);
    assert_eq!(w.players[U].inventory_count(123), 3);
    assert_eq!(w.players[U].skills.xp[HERBLORE], xp[HERBLORE]);
}
#[test]
fn barbarian_fish_cutting_consumes_only_fish_and_awards_only_valid_source_products() {
    let mut w = world();
    give(&mut w, 946, 1);
    for fish in [11328, 11330, 11332] {
        w.players
            .get_mut(U)
            .unwrap()
            .inventory
            .retain(|s| s.id == 946);
        give(&mut w, fish, 1);
        let xp = w.players[U].skills.xp[COOKING];
        pair(&mut w, 946, fish);
        assert_eq!(w.players[U].inventory_count(fish), 0);
        assert_eq!(w.players[U].inventory_count(946), 1);
        let egg = if fish == 11332 { 11326 } else { 11324 };
        let n = w.players[U].inventory_count(egg);
        assert!(n <= 1);
        assert!(w.players[U].inventory_count(11334) <= n);
        assert_eq!(
            w.players[U].skills.xp[COOKING] - xp,
            n * if fish == 11332 { 15 } else { 10 }
        );
        assert_eq!(progress(&w), [0; 7]);
    }
}
#[test]
fn barbarian_source_loot_tables_are_seeded_and_chewed_bones_are_reachable() {
    use rand::SeedableRng;
    let mut rng = rand::rngs::StdRng::seed_from_u64(68);
    let mut chewed = false;
    let mut helm = false;
    for _ in 0..4096 {
        let drops = dragon_drops(&mut rng);
        assert!(drops.contains(&(536, 1)) && drops.contains(&(2359, 3)));
        chewed |= drops.contains(&(11338, 1));
        let (id, n) = pyre_reward(&mut rng);
        helm |= id == 11335;
        assert!(
            id == 11335
                || PYRE_REWARDS
                    .iter()
                    .any(|&(i, min, max, _)| id == i && (min..=max).contains(&n))
        );
    }
    assert!(chewed && helm);
}

#[test]
fn barbarian_all_seven_source_lessons_complete_through_public_actions_without_fixed_rewards() {
    let mut w = world();
    w.item_defs = crate::items::ItemDefs::load(std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../game/data/item_configs.json"
    )))
    .unwrap();
    // Actual registered prerequisite and accumulated QP, not a fabricated Trio ID.
    w.players.get_mut(U).unwrap().quests.insert(38, 100);
    w.players.get_mut(U).unwrap().quest_points = 6;
    trained_rod(&mut w);
    lesson(&mut w, q::FIST);
    fish(&mut w, 312, 0);
    lesson(&mut w, q::FIST);
    lesson(&mut w, q::SPEAR);
    for id in [2347, 2349, 1511] {
        give(&mut w, id, 1);
    }
    object(&mut w, 25349);
    w.dialogue_choice(U, 0);
    w.dialogue_choice(U, 0);
    ticks(&mut w, 5);
    lesson(&mut w, q::SPEAR);
    lesson(&mut w, q::HASTA);
    give(&mut w, 2349, 1);
    give(&mut w, 1511, 1);
    object(&mut w, 25349);
    w.dialogue_choice(U, 0);
    w.dialogue_choice(U, 1);
    ticks(&mut w, 5);
    lesson(&mut w, q::HASTA);
    lesson(&mut w, q::HERBLORE);
    give(&mut w, 123, 1);
    give(&mut w, 11324, 1);
    pair(&mut w, 123, 11324);
    lesson(&mut w, q::HERBLORE);
    lesson(&mut w, q::BOW);
    give(&mut w, 841, 1);
    give(&mut w, 1521, 1);
    bow(&mut w, 1521);
    lesson(&mut w, q::BOW);
    lesson(&mut w, q::PYRE);
    for id in [1351, 590, 1511, 11338] {
        give(&mut w, id, 1);
    }
    object(&mut w, 25286);
    w.dialogue_choice(U, 0);
    ticks(&mut w, 24);
    let xp = w.players[U].skills.xp;
    let before = pack(&w);
    lesson(&mut w, q::PYRE);
    assert_eq!(progress(&w), [3; 7]);
    assert_eq!(w.players[U].stage(q::ID), 100);
    assert_eq!(w.players[U].quest_points, 6);
    assert_eq!(w.players[U].skills.xp, xp);
    assert_eq!(pack(&w), before);
    relog(&mut w);
    assert_eq!(progress(&w), [3; 7]);
    assert_eq!(w.players[U].stage(q::ID), 100);
    let before = pack(&w);
    for t in 0..7 {
        lesson(&mut w, t);
    }
    assert_eq!(pack(&w), before);
    assert_eq!(w.players[U].skills.xp, xp);
    assert_eq!(w.players[U].quest_points, 6);
}

#[test]
fn barbarian_whirlpool_lethal_damage_uses_real_death_and_nonlethal_washes_downstream() {
    let mut w = world();
    for id in [1965, 1963, 1942, 1982] {
        give(&mut w, id, 1);
    }
    let p = w.players.get_mut(U).unwrap();
    p.current_hp = 1;
    p.poison_severity = 6;
    p.active_prayers = 1;
    object(&mut w, 25274);
    let origin = w.players[U].position;
    w.dialogue_choice(U, 0);
    let p = &w.players[U];
    assert_eq!(p.position, crate::world::SPAWN);
    assert_eq!(p.current_hp, p.max_hp());
    assert_eq!(p.poison_severity, 0);
    assert_eq!(p.active_prayers, 0);
    assert_eq!(p.inventory.len(), 3);
    assert!(w.ground_items.iter().any(|i| i.position == origin));
    w.players.get_mut(U).unwrap().current_hp = 9;
    object(&mut w, 25274);
    w.dialogue_choice(U, 0);
    assert_eq!(w.players[U].position, tile(2531, 3446));
    assert_eq!(w.players[U].current_hp, 7);
}
#[test]
fn barbarian_exchange_rejects_overflow_before_materials_rewards_xp_or_progress_change() {
    let mut w = world();
    let p = w.players.get_mut(U).unwrap();
    p.barbarian_training.stages[q::PYRE] = 1;
    p.add_item(554, u32::MAX);
    for id in [1511, 11338] {
        give(&mut w, id, 1);
    }
    let before = pack(&w);
    let xp = w.players[U].skills.xp;
    let flags = progress(&w);
    assert!(!w.barbarian_exchange(U, &[(1511, 1), (11338, 1)], &[(995, 100), (554, 20)]));
    assert_eq!(pack(&w), before);
    assert_eq!(w.players[U].skills.xp, xp);
    assert_eq!(progress(&w), flags);
    assert_eq!(w.players[U].barbarian_training.prayer_bonus, 0);
    // Repeated outputs must also be checked as a combined total, not one at a time.
    assert!(!w.barbarian_exchange(U, &[(1511, 1)], &[(555, u32::MAX), (555, 1)]));
    assert_eq!(pack(&w), before);
    // Consumed quantities are accounted for before checking the resulting stack.
    assert!(w.barbarian_exchange(U, &[(554, 1)], &[(554, 1)]));
    assert_eq!(pack(&w), before);
}

#[test]
fn barbarian_public_pyre_overflow_rolls_back_materials_xp_prayer_and_stage() {
    let mut w = world();
    let p = w.players.get_mut(U).unwrap();
    p.barbarian_training.stages[q::PYRE] = 1;
    p.add_item(560, u32::MAX);
    for id in [1351, 590, 1511, 11338] {
        give(&mut w, id, 1);
    }
    object(&mut w, 25286);
    w.dialogue_choice(U, 0);
    let before = pack(&w);
    let xp = w.players[U].skills.xp;
    let flags = progress(&w);
    PYRE_REWARD.with(|r| r.set(Some((560, 8))));
    ticks(&mut w, 24);
    assert_eq!(pack(&w), before);
    assert_eq!(w.players[U].skills.xp, xp);
    assert_eq!(progress(&w), flags);
    assert_eq!(w.players[U].barbarian_training.prayer_bonus, 0);
}
