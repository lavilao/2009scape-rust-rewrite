use super::*;
use packets::skill_id::{ATTACK, CRAFTING, FISHING, MAGIC, MINING, STRENGTH};
use std::collections::BTreeMap;

fn inventory(w: &WorldState) -> BTreeMap<u16, u32> {
    let mut totals = BTreeMap::new();
    for item in &w.players[USER].inventory {
        *totals.entry(item.id).or_default() += item.amount;
    }
    totals
}

#[test]
fn zogre_admission_supplies_retry_atomically_and_never_repeat_after_relogin() {
    let mut w = world();
    let q = adventures::find(67).unwrap();
    let first = &q.steps[0];
    let p = w.players.get_mut(USER).unwrap();
    p.inventory.clear();
    p.skills = SkillSet::from_xp([14_000_000; 24]);
    let xp = p.skills.xp;
    // Admission still requires the quest prerequisites before any supplies.
    interact(&mut w, first, 0);
    assert_eq!(w.players[USER].stage(q.id), 0);
    assert!(w.players[USER].inventory.is_empty());
    let p = w.players.get_mut(USER).unwrap();
    for id in [69, 38] {
        p.quests.insert(id, STAGE_COMPLETE);
    }
    for reply in [1, 254] {
        interact(&mut w, first, reply);
        assert_eq!(w.players[USER].stage(q.id), 0);
        assert!(w.players[USER].inventory.is_empty());
    }
    for _ in 0..28 {
        assert!(w.players.get_mut(USER).unwrap().add_item(526, 1));
    }
    // Four free slots admit all food and one potion, then must roll back
    // the entire transaction when the second potion has no slot.
    for occupied in [28, 24] {
        w.players
            .get_mut(USER)
            .unwrap()
            .inventory
            .truncate(occupied);
        let before = w.players[USER].inventory.clone();
        interact(&mut w, first, 0);
        assert_eq!(w.players[USER].inventory, before);
        assert_eq!(w.players[USER].stage(q.id), 0);
        assert_eq!(w.players[USER].quest_points, 0);
        assert_eq!(w.players[USER].skills.xp, xp);
    }
    let before = w.players[USER].inventory.clone();
    w.logout_player(USER).unwrap();
    w.login_player(USER, "pw").unwrap();
    assert_eq!(w.players[USER].inventory, before);
    assert_eq!(w.players[USER].stage(q.id), 0);
    w.players.get_mut(USER).unwrap().inventory.truncate(23);
    interact(&mut w, first, 0);
    let expected: BTreeMap<_, _> = [(526, 23), (2878, 3), (3026, 2)].into_iter().collect();
    assert_eq!(inventory(&w), expected);
    assert_eq!(w.players[USER].inventory.len(), 28);
    assert_eq!(w.players[USER].stage(q.id), 1);
    assert_eq!(w.players[USER].quest_points, 0);
    assert_eq!(w.players[USER].skills.xp, xp);
    w.dialogue_choice(USER, 0);
    interact(&mut w, first, 0);
    assert_eq!(inventory(&w), expected);
    w.logout_player(USER).unwrap();
    w.login_player(USER, "pw").unwrap();
    assert_eq!(inventory(&w), expected);
    assert_eq!(w.players[USER].stage(q.id), 1);
    // Discarded or consumed admission supplies are not recoverable quest props.
    w.players.get_mut(USER).unwrap().inventory.clear();
    interact(&mut w, first, 0);
    assert!(w.players[USER].inventory.is_empty());
    assert_eq!(w.players[USER].stage(q.id), 1);
    assert_eq!(w.players[USER].quest_points, 0);
    assert_eq!(w.players[USER].skills.xp, xp);
}

#[test]
fn zogre_completion_pays_only_points_and_xp_once_even_with_a_full_pack() {
    use packets::skill_id::{FLETCHING, HERBLORE, RANGED};
    let mut w = world();
    w.props.xp_rates_enabled = false;
    w.props.default_xp_rate = 1.0;
    let q = adventures::find(67).unwrap();
    let last = q.steps.last().unwrap();
    let p = w.players.get_mut(USER).unwrap();
    p.inventory.clear();
    p.skills = SkillSet::from_xp([0; 24]);
    p.quests.insert(q.id, (q.steps.len() - 1) as u8);
    for _ in 0..28 {
        assert!(p.add_item(526, 1));
    }
    let before = p.inventory.clone();
    let mut xp = p.skills.xp;
    for skill in [FLETCHING, RANGED, HERBLORE] {
        xp[skill] += 2000;
    }
    interact(&mut w, last, 0);
    assert_eq!(w.players[USER].stage(q.id), STAGE_COMPLETE);
    assert_eq!(w.players[USER].inventory, before);
    assert_eq!(w.players[USER].skills.xp, xp);
    assert_eq!(w.players[USER].quest_points, 1);
    w.dialogue_choice(USER, 0);
    w.logout_player(USER).unwrap();
    w.login_player(USER, "pw").unwrap();
    interact(&mut w, last, 0);
    assert_eq!(w.players[USER].stage(q.id), STAGE_COMPLETE);
    assert_eq!(w.players[USER].inventory, before);
    assert_eq!(w.players[USER].skills.xp, xp);
    assert_eq!(w.players[USER].quest_points, 1);
    for id in [4844, 2878, 3026] {
        assert_eq!(w.players[USER].count_item(id), 0);
    }
}

#[test]
fn corrected_rewards_retry_with_space_and_survive_relogin_without_duplicates() {
    let mut w = world();
    w.props.xp_rates_enabled = false;
    w.props.default_xp_rate = 1.0;
    // Exercise the final world dialogue, with independent expected payouts.
    // This deliberately seeds progress; it does not test traversal or combat.
    let cases: &[(u8, u16, &[(u16, u32)], &[(usize, u32)])] = &[
        (210, 1, &[(1506, 1), (1505, 1)], &[(MINING, 2425)]),
        (
            51,
            2,
            &[(1601, 2), (2357, 2), (299, 40)],
            &[(ATTACK, 13750), (STRENGTH, 13750)],
        ),
        (201, 2, &[(589, 1)], &[(ATTACK, 11450)]),
        (57, 2, &[(555, 25), (1623, 1)], &[(CRAFTING, 2250)]),
        (63, 1, &[(413, 1)], &[(FISHING, 7175)]),
    ];
    for &(id, qp, items, xp) in cases {
        let q = adventures::find(id).unwrap();
        let step = q.steps.last().unwrap();
        let p = w.players.get_mut(USER).unwrap();
        p.inventory.clear();
        p.equipment.clear();
        p.quest_points = 0;
        p.skills = SkillSet::from_xp([0; 24]);
        p.quests.insert(id, (q.steps.len() - 1) as u8);
        for _ in 0..28 {
            assert!(p.add_item(526, 1));
        }
        let before = p.inventory.clone();
        interact(&mut w, step, 0);
        let p = &w.players[USER];
        assert_eq!(p.inventory, before, "{} full pack", q.name);
        assert_eq!(p.quest_points, 0);
        assert_eq!(p.skills.xp, [0; 24]);
        assert_eq!(p.stage(id), (q.steps.len() - 1) as u8);
        // Leave enough room for the first items but not the whole reward.
        // In particular, Aquarius must roll back its rune stack if the
        // newly restored sapphire has no slot.
        let partial_slots = match id {
            210 => Some(27),
            51 => Some(24),
            57 => Some(27),
            _ => None,
        };
        if let Some(occupied) = partial_slots {
            w.players
                .get_mut(USER)
                .unwrap()
                .inventory
                .truncate(occupied);
            let crowded = w.players[USER].inventory.clone();
            interact(&mut w, step, 0);
            assert_eq!(w.players[USER].inventory, crowded);
            assert_eq!(w.players[USER].quest_points, 0);
            assert_eq!(w.players[USER].skills.xp, [0; 24]);
        }
        let before = w.players[USER].inventory.clone();
        w.logout_player(USER).unwrap();
        w.login_player(USER, "pw").unwrap();
        assert_eq!(w.players[USER].inventory, before);
        assert_eq!(w.players[USER].stage(id), (q.steps.len() - 1) as u8);
        w.players.get_mut(USER).unwrap().inventory.clear();
        interact(&mut w, step, 0);
        let expected_items: BTreeMap<_, _> = items.iter().copied().collect();
        let mut expected_xp = [0; 24];
        for &(skill, gain) in xp {
            expected_xp[skill] = gain;
        }
        assert_eq!(inventory(&w), expected_items, "{} payout", q.name);
        assert_eq!(w.players[USER].quest_points, qp);
        assert_eq!(w.players[USER].skills.xp, expected_xp);
        assert_eq!(w.players[USER].stage(id), STAGE_COMPLETE);
        w.dialogue_choice(USER, 0);
        w.logout_player(USER).unwrap();
        w.login_player(USER, "pw").unwrap();
        interact(&mut w, step, 0);
        assert_eq!(inventory(&w), expected_items, "{} duplicate", q.name);
        assert_eq!(w.players[USER].quest_points, qp);
        assert_eq!(w.players[USER].skills.xp, expected_xp);
        assert_eq!(w.players[USER].stage(id), STAGE_COMPLETE);
    }
}

#[test]
fn plague_scroll_must_be_read_and_unlock_persists_without_repeating_rewards() {
    let mut w = world();
    let q = adventures::find(210).unwrap();
    let last = q.steps.last().unwrap();
    let p = w.players.get_mut(USER).unwrap();
    p.inventory.clear();
    p.skills = SkillSet::from_xp([14_000_000; 24]);
    p.quests.insert(210, (q.steps.len() - 1) as u8);
    interact(&mut w, last, 0);
    assert!(!w.players[USER].ardougne_teleport);
    assert_eq!(w.players[USER].count_item(1505), 1);
    assert_eq!(w.item_defs.name(1505), "A magic scroll");
    w.logout_player(USER).unwrap();
    w.login_player(USER, "pw").unwrap();
    assert!(
        !w.players[USER].ardougne_teleport,
        "new completed saves do not migrate"
    );
    let p = w.players.get_mut(USER).unwrap();
    assert!(p.add_item(555, 2));
    assert!(p.add_item(563, 2));
    let before = p.inventory.clone();
    let start = p.position;
    w.chat(USER, "::spell Ardougne");
    assert_eq!(w.players[USER].position, start);
    assert_eq!(w.players[USER].inventory, before);
    assert!(
        !w.item_action(USER, 0, packets::item_action::READ),
        "gas mask is not readable"
    );
    assert!(w.item_action(USER, 1, packets::item_action::READ));
    assert_eq!(w.players[USER].count_item(1505), 0);
    assert!(w.players[USER].ardougne_teleport);
    assert!(
        !w.item_action(USER, 1, packets::item_action::READ),
        "replayed slot now holds runes"
    );
    let qp = w.players[USER].quest_points;
    let xp = w.players[USER].skills.xp;
    w.logout_player(USER).unwrap();
    w.login_player(USER, "pw").unwrap();
    assert!(w.players[USER].ardougne_teleport);
    interact(&mut w, last, 0);
    assert_eq!(w.players[USER].count_item(1505), 0);
    assert_eq!(w.players[USER].quest_points, qp);
    assert_eq!(w.players[USER].skills.xp, xp);
    w.chat(USER, "::spell Ardougne");
    assert_eq!(w.players[USER].position, tile(2662, 3307));
    assert_eq!(w.players[USER].count_item(563), 0);
}

#[test]
fn plague_scroll_read_has_no_quest_or_magic_gate_and_second_copy_becomes_ashes() {
    let mut w = world();
    let p = w.players.get_mut(USER).unwrap();
    p.inventory.clear();
    assert_eq!(p.stage(210), 0);
    assert_eq!(p.skills.levels()[MAGIC], 1);
    assert!(p.add_item(1505, 1));
    assert!(p.add_item(1505, 1));
    assert!(w.item_action(USER, 0, packets::item_action::READ));
    assert!(w.players[USER].ardougne_teleport);
    assert!(w.item_action(USER, 0, packets::item_action::READ));
    assert_eq!(w.players[USER].count_item(1505), 0);
    assert_eq!(w.players[USER].count_item(592), 1);
    let p = w.players.get_mut(USER).unwrap();
    let start = p.position;
    assert!(p.add_item(555, 2));
    assert!(p.add_item(563, 2));
    w.chat(USER, "::spell Ardougne");
    assert_eq!(
        w.players[USER].position, start,
        "reading does not bypass level 51"
    );
    let p = w.players.get_mut(USER).unwrap();
    p.skills = SkillSet::from_xp([14_000_000; 24]);
    p.inventory.retain(|s| s.id != 563);
    w.chat(USER, "::spell Ardougne");
    assert_eq!(
        w.players[USER].position, start,
        "reading does not provide runes"
    );
    assert!(w.players.get_mut(USER).unwrap().add_item(563, 2));
    w.chat(USER, "::spell Ardougne");
    assert_eq!(w.players[USER].position, tile(2662, 3307));
    assert_eq!(
        w.players[USER].stage(210),
        0,
        "source gate is the learned flag"
    );
}

#[test]
fn edmond_replaces_only_lost_unread_scrolls_without_paying_again() {
    let mut w = world();
    let q = adventures::find(210).unwrap();
    let last = q.steps.last().unwrap();
    let p = w.players.get_mut(USER).unwrap();
    p.inventory.clear();
    p.quests.insert(210, STAGE_COMPLETE);
    for _ in 0..28 {
        assert!(p.add_item(526, 1));
    }
    interact(&mut w, last, 0);
    assert_eq!(w.players[USER].count_item(1505), 0);
    w.players.get_mut(USER).unwrap().inventory.pop();
    interact(&mut w, last, 0);
    assert_eq!(w.players[USER].count_item(1505), 1);
    let before = w.players[USER].inventory.clone();
    interact(&mut w, last, 0);
    assert_eq!(w.players[USER].inventory, before);
    w.logout_player(USER).unwrap();
    w.login_player(USER, "pw").unwrap();
    assert!(w.item_action(USER, 27, packets::item_action::READ));
    interact(&mut w, last, 0);
    assert_eq!(w.players[USER].count_item(1505), 0);
    assert_eq!(w.players[USER].quest_points, 0);
    assert_eq!(w.players[USER].count_item(1506), 0);
}

#[test]
fn guthix_start_checks_269_270_points_and_every_available_prerequisite() {
    let mut w = world();
    let q = adventures::find(71).unwrap();
    let p = w.players.get_mut(USER).unwrap();
    p.skills = SkillSet::from_xp([14_000_000; 24]);
    p.quest_points = 269;
    for id in [61, 34, 31, 67, 62] {
        p.quests.insert(id, STAGE_COMPLETE);
    }
    assert_eq!(p.can_start(q), Err("You need 270 quest points.".into()));
    interact(&mut w, &q.steps[0], 0);
    assert_eq!(w.players[USER].stage(q.id), 0);
    w.players.get_mut(USER).unwrap().quest_points = 270;
    for id in [61, 34, 31, 67, 62] {
        let p = w.players.get_mut(USER).unwrap();
        p.quests.remove(&id);
        let name = adventures::find(id).unwrap().name;
        assert_eq!(p.can_start(q), Err(format!("Complete {name} first.")));
        interact(&mut w, &q.steps[0], 0);
        assert_eq!(w.players[USER].stage(q.id), 0);
        let p = w.players.get_mut(USER).unwrap();
        p.quests.insert(id, 1);
        assert!(p.can_start(q).is_err(), "incomplete prerequisite {id}");
        p.quests.insert(id, STAGE_COMPLETE);
    }
    assert!(w.players[USER].can_start(q).is_ok());
    interact(&mut w, &q.steps[0], 0);
    assert_eq!(w.players[USER].stage(q.id), 1);
}

// Open the real final dialogue, then inject only the server's random selection.
// The client's reply still passes through the normal stage/NPC/answer checks.
fn guthix_finish(w: &mut WorldState, reply: usize, outcome: usize) -> bool {
    let q = adventures::find(71).unwrap();
    let i = q.steps.len() - 1;
    let step = &q.steps[i];
    w.players.get_mut(USER).unwrap().position = tile(step.x - 1, step.y);
    let index = w
        .npcs
        .iter()
        .find(|n| n.npc_id == step.id && n.spawn == tile(step.x, step.y))
        .unwrap()
        .index;
    assert!(w.talk_to(USER, index));
    let mut selected = false;
    w.adventure_reply_with_random(USER, index, q, i, reply, |len| {
        assert_eq!(len, 3);
        selected = true;
        outcome
    });
    selected
}

#[test]
fn guthix_random_metal_outcomes_pay_atomically_once_across_relogin() {
    let mut w = world();
    let q = adventures::find(71).unwrap();
    assert_eq!(options(&w, q, q.steps.len() - 1), ["Continue", "Not now"]);
    for (outcome, metal) in [14472, 14474, 14476].into_iter().enumerate() {
        let p = w.players.get_mut(USER).unwrap();
        p.inventory.clear();
        p.equipment.clear();
        p.quest_points = 270;
        p.quests.insert(q.id, (q.steps.len() - 1) as u8);
        let xp = p.skills.xp;
        // Eight spaces fit the fixed rewards but not the random metal.
        for _ in 0..28 {
            assert!(p.add_item(526, 1));
        }
        let full = p.inventory.clone();
        guthix_finish(&mut w, 0, outcome);
        assert_eq!(w.players[USER].inventory, full);
        w.players.get_mut(USER).unwrap().inventory.truncate(20);
        let crowded = w.players[USER].inventory.clone();
        guthix_finish(&mut w, 0, outcome);
        assert_eq!(w.players[USER].inventory, crowded);
        assert_eq!(w.players[USER].quest_points, 270);
        assert_eq!(w.players[USER].stage(q.id), (q.steps.len() - 1) as u8);
        w.logout_player(USER).unwrap();
        w.login_player(USER, "pw").unwrap();
        assert_eq!(w.players[USER].inventory, crowded);
        assert_eq!(w.players[USER].stage(q.id), (q.steps.len() - 1) as u8);
        w.players.get_mut(USER).unwrap().inventory.clear();
        // Neither declining nor sending former metal-choice indices rolls a reward.
        for reply in [1, 2, 3] {
            assert!(!guthix_finish(&mut w, reply, outcome));
            assert!(w.players[USER].inventory.is_empty());
            assert_eq!(w.players[USER].quest_points, 270);
        }
        assert!(guthix_finish(&mut w, 0, outcome));
        let expected: BTreeMap<_, _> = [
            (62250, 4),
            (14525, 1),
            (14527, 1),
            (14533, 1),
            (995, 5000),
            (metal, 1),
        ]
        .into_iter()
        .collect();
        assert_eq!(inventory(&w), expected);
        assert_eq!(w.players[USER].inventory.len(), 9);
        assert_eq!(w.players[USER].quest_points, 275);
        assert_eq!(w.players[USER].skills.xp, xp, "XP waits for lamp claims");
        w.dialogue_choice(USER, 0);
        w.logout_player(USER).unwrap();
        w.login_player(USER, "pw").unwrap();
        // Attempt to draw a different piece after completion: no RNG call or payout.
        assert!(!guthix_finish(&mut w, 0, (outcome + 1) % 3));
        assert_eq!(inventory(&w), expected);
        assert_eq!(w.players[USER].stage(q.id), STAGE_COMPLETE);
        assert_eq!(w.players[USER].quest_points, 275);
        assert_eq!(w.players[USER].skills.xp, xp);
    }
}

fn claim_guthix_lamp(w: &mut WorldState) {
    let slot = w.players[USER]
        .inventory
        .iter()
        .position(|s| s.id == 62250)
        .unwrap() as u8;
    assert!(w.item_action(USER, slot, packets::item_action::RUB));
    w.dialogue_choice(USER, 0); // Combat
    w.dialogue_choice(USER, 0); // Attack
}

#[test]
fn guthix_four_lamps_require_level_65_and_each_claim_persists() {
    let mut w = world();
    w.props.xp_rates_enabled = false;
    w.props.default_xp_rate = 1.0;
    let q = adventures::find(71).unwrap();
    let p = w.players.get_mut(USER).unwrap();
    p.inventory.clear();
    p.quests.insert(q.id, (q.steps.len() - 1) as u8);
    let threshold = crate::skills::xp_for_level(65);
    p.skills.xp[ATTACK] = threshold - 1;
    p.skills = SkillSet::from_xp(p.skills.xp);
    interact(&mut w, q.steps.last().unwrap(), 0);
    claim_guthix_lamp(&mut w);
    assert_eq!(w.players[USER].skills.xp[ATTACK], threshold - 1);
    assert_eq!(w.players[USER].count_item(62250), 4);
    let p = w.players.get_mut(USER).unwrap();
    p.skills.xp[ATTACK] = threshold;
    p.skills = SkillSet::from_xp(p.skills.xp);
    for claimed in 1..=4 {
        claim_guthix_lamp(&mut w);
        let expected = threshold + claimed * 100_000;
        assert_eq!(w.players[USER].skills.xp[ATTACK], expected);
        assert_eq!(w.players[USER].count_item(62250), 4 - claimed);
        w.dialogue_choice(USER, 0);
        assert_eq!(w.players[USER].skills.xp[ATTACK], expected);
        assert_eq!(w.players[USER].count_item(62250), 4 - claimed);
        w.logout_player(USER).unwrap();
        w.login_player(USER, "pw").unwrap();
        assert_eq!(w.players[USER].skills.xp[ATTACK], expected);
        assert_eq!(w.players[USER].count_item(62250), 4 - claimed);
    }
    interact(&mut w, q.steps.last().unwrap(), 0);
    assert_eq!(w.players[USER].count_item(62250), 0);
    assert_eq!(w.players[USER].count_item(995), 5000);
    assert_eq!(w.players[USER].quest_points, 5);
    assert_eq!(w.players[USER].skills.xp[ATTACK], threshold + 400_000);
}
