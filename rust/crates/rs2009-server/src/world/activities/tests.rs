use super::*;
use crate::skills::{xp_for_level, SkillSet};
use rs2009_db::Db;

const USER: &str = "visitor";
fn world() -> WorldState {
    let mut w = WorldState::new(Default::default(), Db::open_in_memory().unwrap());
    w.props.xp_rates_enabled = false;
    w.login_player(USER, "pw").unwrap();
    let p = player(&mut w);
    p.inventory.clear();
    p.skills = SkillSet::from_xp([xp_for_level(85); crate::SKILL_COUNT]);
    p.current_hp = p.max_hp();
    w
}
fn player(w: &mut WorldState) -> &mut Player {
    w.players.get_mut(USER).unwrap()
}
fn relog(w: &mut WorldState) {
    assert!(w.logout_player(USER).unwrap());
    w.login_player(USER, "pw").unwrap();
}
fn talk(w: &mut WorldState, id: u16) {
    let n = w.npcs.iter().find(|n| n.npc_id == id).unwrap();
    let (at, index) = (n.position, n.index);
    player(w).position = p(at.x + 1, at.y);
    assert!(w.talk_to(USER, index));
}
fn act(w: &mut WorldState, id: u16, choice: u8) {
    talk(w, id);
    assert_eq!(player(w).dialogue.unwrap().1, DIALOGUE);
    w.dialogue_choice(USER, choice);
}
fn defeat(w: &mut WorldState, id: u16) {
    let index = player(w).encounter_index.unwrap();
    assert!(w.attack_npc(USER, index));
    let n = w.npcs.iter_mut().find(|n| n.index == index).unwrap();
    assert_eq!(n.npc_id, id);
    n.hp = 1;
    n.poison_severity = 6;
    n.poison_ticks = 1;
    w.step_tick();
    assert!(player(w).encounter_index.is_none());
}
#[test]
fn challenge_scrolls_and_owned_encounters_lead_to_one_wearable_cape() {
    let mut w = world();
    w.login_player("other", "pw").unwrap();
    for (i, monster) in [124, 1218, 117, 100, 122, 708, 113, 82, 90, 73]
        .into_iter()
        .enumerate()
    {
        let i = i as u16;
        assert_eq!(scroll_drop(monster, 0), Some(SCROLL + i));
        assert_eq!(scroll_drop(monster, 1), None);
        act(&mut w, LARXUS, 0);
        defeat(&mut w, QUALIFIER + i);
        assert_eq!(player(&mut w).count_item(SCROLL + i), 1);
        act(&mut w, LARXUS, 0);
        if i == 2 {
            relog(&mut w);
        }
        let index = player(&mut w).encounter_index.unwrap();
        assert!(!w.attack_npc("other", index));
        let skill_xp = w.players[USER].skills.xp;
        defeat(&mut w, CHAMPION + i);
        let reward = [432, 400, 280, 128, 232, 160, 480, 592, 232, 240][usize::from(i)];
        for skill in [skill_id::SLAYER, skill_id::HITPOINTS] {
            assert_eq!(w.players[USER].skills.xp[skill] - skill_xp[skill], reward);
        }
        assert_eq!(player(&mut w).count_item(SCROLL + i), 0);
        assert_eq!(
            player(&mut w).activities.champions.count_ones(),
            u32::from(i) + 1
        );
    }
    while player(&mut w).add_item(526, 1) {}
    act(&mut w, LARXUS, 0);
    assert!(!player(&mut w).activities.cape_claimed);
    player(&mut w).inventory.clear();
    act(&mut w, LARXUS, 0);
    relog(&mut w);
    act(&mut w, LARXUS, 0);
    assert_eq!(player(&mut w).count_item(CAPE), 1);
    assert!(w.item_action(USER, 0, packets::item_action::EQUIP));
    assert!(player(&mut w).equipment.iter().any(|s| s.id == CAPE));
}
#[test]
fn penguin_points_survive_relogin_and_weekly_spy_reset() {
    let mut w = world();
    player(&mut w).quests.insert(46, 100);
    for id in PENGUIN..CHAMPION {
        talk(&mut w, id);
        talk(&mut w, id);
    }
    relog(&mut w);
    assert_eq!(player(&mut w).activities.points, 15);
    w.spy_penguin(USER, PENGUIN, now() + 7 * 86400);
    assert_eq!(player(&mut w).activities.points, 16);
    assert_eq!(player(&mut w).activities.penguins, 1);
    act(&mut w, KEEPER, 0);
    act(&mut w, KEEPER, 0);
    assert_eq!(player(&mut w).count_item(995), 16 * 6500);
    assert_eq!(player(&mut w).activities.points, 0);
}
#[test]
fn star_rotates_requires_a_pick_and_trades_once_per_day_atomically() {
    let mut w = world();
    let star = |w: &WorldState| {
        w.objects
            .iter()
            .find(|o| o.obj_id == STAR)
            .unwrap()
            .position
    };
    let old = star(&w);
    let t = now() + 7200;
    w.tick_activities(t);
    let at = star(&w);
    assert_ne!(old, at);
    player(&mut w).position = p(at.x + 1, at.y);
    assert!(w.object_action(USER, at.x, at.y));
    assert_eq!(player(&mut w).count_item(DUST), 0);
    assert!(player(&mut w).add_item(1265, 1));
    for i in 0..201 {
        w.tick_count = i * 4;
        assert!(w.object_action(USER, at.x, at.y));
        assert!(w.object_action(USER, at.x, at.y));
    }
    assert_eq!(player(&mut w).count_item(DUST), 200);
    while player(&mut w).add_item(526, 1) {}
    act(&mut w, SPRITE, 0);
    assert_eq!(player(&mut w).count_item(DUST), 200);
    assert_eq!(player(&mut w).count_item(995), 0);
    player(&mut w).inventory.retain(|s| s.id != 526);
    act(&mut w, SPRITE, 0);
    for (id, n) in [(DUST, 0), (995, 50000), (564, 152), (9075, 52), (445, 20)] {
        assert_eq!(player(&mut w).count_item(id), n);
    }
    relog(&mut w);
    assert!(player(&mut w).add_item(DUST, 5));
    act(&mut w, SPRITE, 0);
    assert_eq!(player(&mut w).count_item(DUST), 5);
    w.redeem_dust(USER, now() + 86400);
    for (id, n) in [(DUST, 0), (995, 51250), (564, 156), (9075, 54), (445, 21)] {
        assert_eq!(player(&mut w).count_item(id), n);
    }
}
#[test]
fn all_jobs_check_the_goods_and_the_npc_distance_before_paying() {
    let mut w = world();
    let mut paid = 0;
    for (i, &(_, id, n, pay)) in WORK.iter().enumerate() {
        assert_eq!(pay, n * 250);
        act(&mut w, JOBS, i as u8);
        relog(&mut w);
        act(&mut w, JOBS, 0);
        assert_eq!(player(&mut w).activities.job, Some(i as u8));
        for _ in 0..n {
            assert!(player(&mut w).add_item(id, 1));
        }
        talk(&mut w, JOBS);
        player(&mut w).position = p(3000, 3000);
        w.dialogue_choice(USER, 0);
        assert_eq!(player(&mut w).count_item(995), paid);
        act(&mut w, JOBS, 0);
        paid += pay;
        assert_eq!(player(&mut w).count_item(id), 0);
        assert_eq!(player(&mut w).count_item(995), paid);
        assert_eq!(player(&mut w).activities.job, None);
    }
}
#[test]
fn barcrawl_charges_once_per_signature_and_opens_the_gate() {
    let mut w = world();
    act(&mut w, GUARD, 0);
    assert!(w.item_action(USER, 0, packets::item_action::CHECK));
    act(&mut w, BAR, 0);
    assert_eq!(player(&mut w).activities.stamps, 0);
    assert!(player(&mut w).add_item(995, 212));
    for id in (BAR..PENGUIN).rev() {
        act(&mut w, id, 0);
        act(&mut w, id, 0);
    }
    relog(&mut w);
    assert_eq!(player(&mut w).count_item(995), 0);
    assert_eq!(player(&mut w).activities.stamps, ALL_STAMPS);
    act(&mut w, GUARD, 0);
    assert_eq!(player(&mut w).count_item(CARD), 0);
    assert!(player(&mut w).activities.barcrawl);
    act(&mut w, GUARD, 0);
    assert_eq!(player(&mut w).position, p(2542, 3569));
}
#[test]
fn holiday_guest_rotates_and_rewards_only_once_per_season() {
    let mut w = world();
    let (_, current) = season(now());
    let gift = HOLIDAYS[current as usize].1;
    act(&mut w, HOLIDAY + current, 0);
    relog(&mut w);
    act(&mut w, HOLIDAY + current, 0);
    assert_eq!(player(&mut w).count_item(gift), 1);
    // 1 January 2024 UTC. Verify leap day and year rollover.
    let start = 1704067200;
    for (day, year, i) in [
        (59, 2023, 0),
        (60, 2024, 1),
        (182, 2024, 2),
        (305, 2024, 0),
        (366, 2024, 0),
    ] {
        let t = start + day * 86400;
        assert_eq!(season(t), (year, i));
        w.tick_activities(t);
        assert_eq!(w.npcs.iter().filter(|n| n.npc_id == HOLIDAY + i).count(), 1);
        assert!(w.item_defs.get(HOLIDAYS[i as usize].1).unwrap().equipable);
    }
}
#[test]
fn spy_points_can_fund_every_skill_without_spending_on_cancel_or_departure() {
    let mut w = world();
    player(&mut w).activities.points = 2;
    act(&mut w, KEEPER, 1);
    w.dialogue_choice(USER, 4); // Leave the category picker.
    assert_eq!(player(&mut w).activities.points, 2);
    act(&mut w, KEEPER, 1);
    w.dialogue_choice(USER, 2);
    player(&mut w).position = p(3200, 3200);
    w.dialogue_choice(USER, 0);
    assert_eq!(player(&mut w).activities.points, 2);
    for (g, (_, skills)) in crate::lamps::SKILL_GROUPS.iter().enumerate() {
        for (choice, &skill) in skills.iter().enumerate() {
            let before = player(&mut w).skills.xp[skill];
            player(&mut w).activities.points = 2;
            act(&mut w, KEEPER, 1);
            w.dialogue_choice(USER, g as u8);
            w.dialogue_choice(USER, choice as u8);
            w.dialogue_choice(USER, choice as u8); // A replay must not pay again.
            assert_eq!(player(&mut w).activities.points, 0);
            assert_eq!(player(&mut w).skills.xp[skill] - before, 2 * 85 * 25);
        }
    }
}

#[test]
fn no_partial_reward_when_stack_is_full() {
    let mut w = world();
    player(&mut w).activities.points = 2;
    player(&mut w).add_item(ITEM_COINS, u32::MAX - 1);
    act(&mut w, KEEPER, 0);
    assert_eq!(player(&mut w).activities.points, 2);
    player(&mut w).add_item(DUST, 1);
    act(&mut w, SPRITE, 0);
    assert_eq!(player(&mut w).count_item(DUST), 1);
    assert_eq!(player(&mut w).count_item(ITEM_COINS), u32::MAX - 1);
    assert!(player(&mut w).activities.star_claim.is_none());
}

#[test]
fn champion_music_requires_a_started_challenge_and_persists_once() {
    let mut w = world();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    w.sessions.insert(USER.into(), tx);
    let discoveries = |rx: &mut tokio::sync::mpsc::UnboundedReceiver<Vec<u8>>| {
        std::iter::from_fn(|| rx.try_recv().ok())
            .filter(|frame| frame[0] == rs2009_protocol::music_tracks::UNLOCKS)
            .count()
    };
    act(&mut w, LARXUS, 1);
    assert!(!w.players[USER].unlocked_music.contains(&525));
    act(&mut w, LARXUS, 0);
    assert!(w.players[USER].encounter_index.is_some());
    assert!(!w.players[USER].unlocked_music.contains(&525));
    assert_eq!(discoveries(&mut rx), 0);

    // A scroll cannot turn an already running qualifier into a challenge.
    assert!(player(&mut w).add_item(SCROLL, 1));
    act(&mut w, LARXUS, 0);
    assert!(!w.players[USER].unlocked_music.contains(&525));
    assert_eq!(discoveries(&mut rx), 0);
    w.remove_encounter(USER);
    act(&mut w, LARXUS, 0);
    assert!(w.players[USER].unlocked_music.contains(&525));
    assert_eq!(discoveries(&mut rx), 1);
    act(&mut w, LARXUS, 0);
    assert_eq!(discoveries(&mut rx), 0);
    relog(&mut w);
    assert!(w.players[USER].unlocked_music.contains(&525));
}

#[test]
fn restored_invited_challenge_grants_missing_music_to_an_older_save() {
    let mut w = world();
    assert!(player(&mut w).add_item(SCROLL, 1));
    act(&mut w, LARXUS, 0);
    assert!(player(&mut w).unlocked_music.remove(&525));
    relog(&mut w);
    assert!(w.players[USER].encounter_index.is_some());
    assert!(w.players[USER].unlocked_music.contains(&525));
}
