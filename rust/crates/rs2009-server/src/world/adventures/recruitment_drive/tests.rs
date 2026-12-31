use super::*;
const U: &str = "recruit";
fn world() -> WorldState {
    let mut w = WorldState::new(Default::default(), rs2009_db::Db::open_in_memory().unwrap());
    w.props.xp_rates_enabled = false;
    w.props.default_xp_rate = 1.0;
    w.login_player(U, "pw").unwrap();
    w.players.get_mut(U).unwrap().inventory.clear();
    w
}
fn give(w: &mut WorldState, id: u16, n: u32) {
    assert!(w.players.get_mut(U).unwrap().add_item(id, n));
}
fn talk(w: &mut WorldState, id: u16, choice: u8) {
    let pos = q::ACTORS
        .iter()
        .find(|(s, _)| s.id == id)
        .map(|(s, p)| Position {
            x: s.x,
            y: s.y,
            plane: *p,
        })
        .unwrap();
    let n = w
        .npcs
        .iter()
        .find(|n| n.npc_id == id && n.spawn == pos)
        .unwrap();
    let index = n.index;
    w.players.get_mut(U).unwrap().position = Position {
        x: pos.x + 1,
        ..pos
    };
    assert!(w.talk_to(U, index));
    w.dialogue_choice(U, choice);
}
fn obj_at(w: &mut WorldState, id: u16, pos: Position) {
    assert!(
        w.objects
            .iter()
            .any(|o| o.obj_id == id && o.position == pos),
        "missing object {id}"
    );
    w.players.get_mut(U).unwrap().position = Position {
        x: pos.x,
        y: pos.y - 1,
        ..pos
    };
    assert!(w.object_action(U, pos.x, pos.y));
}
fn obj(w: &mut WorldState, id: u16) {
    let (_, p) = sites(true).find(|s| s.0 == id).unwrap();
    obj_at(w, id, p);
}
fn setup(w: &mut WorldState) {
    let p = w.players.get_mut(U).unwrap();
    p.quests.insert(12, 100);
    p.quests.insert(19, 100);
    talk(w, 608, 0);
    assert_eq!(w.players[U].stage(22), 1);
}
fn begin(w: &mut WorldState, order: [u8; 5]) {
    talk(w, 2290, 0);
    assert_eq!(w.players[U].stage(22), 2);
    let generated = w.players[U].recruitment.order;
    assert!(generated.iter().all(|r| *r < 7));
    assert_eq!(
        generated
            .iter()
            .copied()
            .collect::<std::collections::HashSet<_>>()
            .len(),
        5
    );
    // Deterministic room-order fixture; every room is then solved by public actions.
    w.players.get_mut(U).unwrap().recruitment.order = order;
    w.recruitment_enter(U);
}
fn cross(w: &mut WorldState) {
    let id = if w.players[U].recruitment.bank == 0 {
        7286
    } else {
        7287
    };
    obj(w, id);
}
fn charge(w: &mut WorldState, id: u16) {
    let bank = w.players[U].recruitment.bank;
    let (_, pos) = sites(true)
        .find(|(n, p)| *n == id && (p.x < 2480) == (bank == 1))
        .unwrap();
    obj_at(w, id, pos);
}
fn bridge(w: &mut WorldState) {
    charge(w, 7281);
    cross(w);
    charge(w, 7281);
    cross(w);
    charge(w, 7277);
    cross(w);
    charge(w, 7277);
    charge(w, 7281);
    cross(w);
    charge(w, 7281);
    charge(w, 7284);
    cross(w);
    charge(w, 7284);
    cross(w);
    charge(w, 7281);
    cross(w);
    charge(w, 7281);
    assert_eq!(w.players[U].recruitment.charges, [1; 3]);
}
fn read(w: &mut WorldState, id: u16) {
    let slot = w.players[U]
        .inventory
        .iter()
        .position(|s| s.id == id)
        .unwrap();
    assert!(w.item_action(U, slot as u8, packets::item_action::CHECK));
}
fn mix(w: &mut WorldState, a: u16, b: u16) {
    let inv = &w.players[U].inventory;
    let a = inv.iter().position(|s| s.id == a).unwrap() as u8;
    let b = inv.iter().position(|s| s.id == b).unwrap() as u8;
    assert!(w.use_item_on_item(U, a, b));
}
fn lab(w: &mut WorldState) {
    for id in [7328, 7329, 7331, 7334, 7335, 7338, 7339, 7340, 7347] {
        obj(w, id);
    }
    read(w, 5588);
    assert!(w.players[U].recruitment.notes);
    let n = w.players[U].count_item(5579);
    obj(w, 7335);
    assert_eq!(w.players[U].count_item(5579), n);
    mix(w, 5600, 5579);
    mix(w, 5592, 5582);
    obj(w, 7346);
    mix(w, 5594, 5584);
    mix(w, 5596, 5583);
    obj(w, 7332);
    w.dialogue_choice(U, 1);
    mix(w, 5598, 5605);
    assert_eq!(w.players[U].count_item(5585), 1);
    assert!(
        !w.players[U].recruitment.passed,
        "key alone cannot skip the stone door"
    );
    obj(w, 7332);
    w.dialogue_choice(U, 0);
    for _ in 0..4 {
        obj(w, 7343);
    }
    assert_eq!(w.players[U].recruitment.door & 15, 15);
}
fn solve(w: &mut WorldState) {
    match w.players[U].recruitment.current().unwrap() {
        0 => bridge(w),
        1 => {
            talk(w, 2283, 0);
            let v = w.players[U].recruitment.variant;
            assert!(!w.players[U].recruitment.passed);
            for _ in 0..17 {
                w.step_tick();
            }
            talk(w, 2283, v / 4);
            w.dialogue_choice(U, v % 4);
        }
        2 => {
            talk(w, 2284, 0);
            let index = w.players[U].recruitment.leye.unwrap();
            let p = w.players.get_mut(U).unwrap();
            p.position = tile(2460, 4964);
            p.skills = crate::skills::SkillSet::from_xp([14_000_000; 24]);
            p.current_hp = 99;
            assert!(w.attack_npc(U, index));
            for _ in 0..200 {
                w.step_tick();
                if w.players[U].recruitment.passed {
                    break;
                }
            }
        }
        3 => {
            talk(w, 2286, 0);
            for _ in 0..15 {
                w.step_tick();
            }
        }
        4 => {
            talk(w, 2287, 255);
            let v = w.players[U].recruitment.variant;
            talk(w, 2287, v);
        }
        5 => lab(w),
        6 => {
            talk(w, 2289, 255);
            let v = w.players[U].recruitment.variant;
            talk(w, 2289, RIDDLES[v as usize].2);
        }
        _ => unreachable!(),
    }
    assert!(
        w.players[U].recruitment.passed,
        "room {:?}",
        w.players[U].recruitment
    );
}
fn exit(w: &mut WorldState) {
    let r = q::ROOMS[w.players[U].recruitment.current().unwrap()];
    obj(w, r.3);
}
#[test]
fn recruitment_five_public_trials_makeover_relog_and_real_rewards_once() {
    let mut w = world();
    setup(&mut w);
    give(&mut w, 995, 3000);
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    w.attach_session(U, tx);
    talk(&mut w, 2676, 1);
    assert_eq!(w.players[U].appearance.gender, 1);
    assert_eq!(w.players[U].count_item(995), 0);
    let design = WorldState::intro_frame(&w.players[U]);
    assert!(
        std::iter::from_fn(|| rx.try_recv().ok()).any(|frame| frame == design),
        "the player must see their changed appearance without relogging"
    );
    begin(&mut w, [0, 1, 2, 3, 4]);
    for _ in 0..5 {
        solve(&mut w);
        exit(&mut w);
    }
    assert_eq!(w.players[U].stage(22), 3);
    w.logout_player(U).unwrap();
    w.login_player(U, "pw").unwrap();
    assert_eq!(w.players[U].stage(22), 3);
    let xp = w.players[U].skills.xp;
    let qp = w.players[U].quest_points;
    talk(&mut w, 2290, 0);
    assert_eq!(w.players[U].stage(22), 100);
    assert_eq!(w.players[U].quest_points, qp + 1);
    for s in [
        packets::skill_id::PRAYER,
        packets::skill_id::HERBLORE,
        packets::skill_id::AGILITY,
    ] {
        assert_eq!(w.players[U].skills.xp[s], xp[s] + 1000);
    }
    for (id, n) in [(5574, 1), (5606, 1), (995, 3000)] {
        assert_eq!(w.players[U].count_item(id), n);
    }
    assert!(w.players[U].recruitment_drive.gaze_of_saradomin);
    talk(&mut w, 2290, 4);
    assert_eq!(w.players[U].quest_points, qp + 1);
    assert_eq!(
        w.players[U]
            .journal()
            .iter()
            .find(|q| q.quest == 22)
            .unwrap()
            .stage,
        100
    );
    talk(&mut w, 2676, 0);
    assert_eq!(w.players[U].appearance.gender, 0);
    assert_eq!(w.players[U].count_item(5606), 0);
    talk(&mut w, 2290, 3);
    w.kill_player(U);
    assert_eq!(w.players[U].position, tile(2971, 3340));
}
#[test]
fn recruitment_lab_and_riddle_use_original_materials_before_remaining_three_trials() {
    let mut w = world();
    setup(&mut w);
    begin(&mut w, [5, 6, 0, 3, 4]);
    for _ in 0..5 {
        solve(&mut w);
        exit(&mut w);
    }
    let qp = w.players[U].quest_points;
    talk(&mut w, 2290, 0);
    assert_eq!(w.players[U].stage(22), 100);
    assert_eq!(w.players[U].count_item(5574), 1);
    assert_eq!(w.players[U].count_item(5606), 0);
    assert_eq!(w.players[U].count_item(995), 0);
    assert_eq!(w.players[U].quest_points, qp + 1);
}
#[test]
fn recruitment_gates_generic_bypass_and_source_logout_reset() {
    let mut w = world();
    w.players.get_mut(U).unwrap().quests.insert(12, 100);
    talk(&mut w, 608, 0);
    assert_eq!(w.players[U].stage(22), 0);
    w.players.get_mut(U).unwrap().quests.insert(19, 100);
    talk(&mut w, 608, 0);
    give(&mut w, 995, 1);
    talk(&mut w, 2290, 0);
    assert_eq!(w.players[U].stage(22), 1);
    w.players.get_mut(U).unwrap().inventory.clear();
    begin(&mut w, [5, 6, 0, 3, 4]);
    exit(&mut w);
    assert_eq!(w.players[U].recruitment.room, 0);
    let q = adventures::find(22).unwrap();
    w.adventure_reply(U, 0, q, 2, 0);
    assert_eq!(w.players[U].stage(22), 2);
    obj(&mut w, 7328);
    assert_eq!(w.players[U].count_item(5588), 1);
    w.logout_player(U).unwrap();
    w.login_player(U, "pw").unwrap();
    assert_eq!(w.players[U].position, tile(2996, 3375));
    assert_eq!(w.players[U].stage(22), 2);
    assert!(!w.players[U].recruitment.active);
    assert_eq!(w.players[U].count_item(5588), 0);
    assert_eq!(w.players[U].recruitment_drive.original_gender, Some(0));
}
#[test]
fn recruitment_trial_failures_require_a_fresh_attempt_and_dont_skip_rooms() {
    let mut w = world();
    setup(&mut w);
    begin(&mut w, [0, 3, 4, 1, 6]);
    cross(&mut w);
    assert!(w.players[U].recruitment.failed);
    exit(&mut w);
    assert_eq!(w.players[U].recruitment.room, 0);
    obj(&mut w, 7272);
    assert!(!w.players[U].recruitment.active);
    begin(&mut w, [3, 0, 4, 1, 6]);
    talk(&mut w, 2286, 0);
    let pos = w.players[U].position;
    assert!(w.set_walk_target(U, pos.x + 1, pos.y, false));
    w.step_tick();
    assert!(w.players[U].recruitment.failed);
    obj(&mut w, 7318);
    begin(&mut w, [6, 0, 4, 1, 3]);
    talk(&mut w, 2289, 255);
    let v = w.players[U].recruitment.variant;
    talk(&mut w, 2289, (RIDDLES[v as usize].2 + 1) % 4);
    assert!(w.players[U].recruitment.failed);
}
#[test]
fn recruitment_sir_leye_is_private_unkillable_by_men_and_awards_no_combat_xp() {
    let mut w = world();
    setup(&mut w);
    begin(&mut w, [2, 0, 1, 3, 4]);
    talk(&mut w, 2284, 0);
    let index = w.players[U].recruitment.leye.unwrap();
    w.login_player("stranger", "pw").unwrap();
    w.players.get_mut("stranger").unwrap().position = tile(2460, 4964);
    assert!(!w.attack_npc("stranger", index));
    let p = w.players.get_mut(U).unwrap();
    p.skills = crate::skills::SkillSet::from_xp([14_000_000; 24]);
    p.current_hp = 99;
    p.position = tile(2460, 4964);
    let xp = p.skills.xp;
    assert!(w.attack_npc(U, index));
    for _ in 0..40 {
        w.step_tick();
    }
    assert!(!w.players[U].recruitment.passed);
    assert!(w.npcs.iter().find(|n| n.index == index).unwrap().hp > 0);
    assert_eq!(w.players[U].skills.xp, xp);
    // Even supplies received after admission must not turn Leye into an XP source.
    give(&mut w, 556, 20);
    give(&mut w, 558, 20);
    w.cast(U, "windstrike");
    assert_eq!(w.players[U].spell, 0);
    for _ in 0..40 {
        w.step_tick();
    }
    assert!(
        w.players[U].count_item(558) < 20,
        "spells must actually launch"
    );
    assert_eq!(w.players[U].skills.xp, xp);
    obj(&mut w, 7315);
    assert!(!w.npcs.iter().any(|n| n.index == index));
}
#[test]
fn druidic_ritual_four_enchanted_meats_source_stages_and_rewards() {
    let mut w = world();
    talk(&mut w, 455, 0);
    assert_eq!(w.players[U].stage(19), 10);
    obj(&mut w, 1738);
    assert_eq!(w.players[U].position.plane, 1);
    talk(&mut w, 454, 0);
    assert_eq!(w.players[U].stage(19), 20);
    obj(&mut w, 1739);
    obj(&mut w, 1759);
    assert_eq!(w.players[U].position.y, 9798);
    for (id, meat) in [(81, 2132), (86, 2134), (105, 2136), (41, 2138)] {
        assert!(crate::world::roll_npc_drops(id).contains(&(meat, 1)));
        assert!(
            w.npcs.iter().any(|n| n.npc_id == id),
            "animal {id} must exist in normal world"
        );
        // Animal combat/drop system is separately covered; provision one drop here.
        give(&mut w, meat, 1);
        obj(&mut w, 2142);
    }
    for id in 522..=525 {
        assert_eq!(w.players[U].count_item(id), 1);
    }
    obj(&mut w, 1755);
    talk(&mut w, 454, 0);
    assert_eq!(w.players[U].stage(19), 99);
    w.logout_player(U).unwrap();
    w.login_player(U, "pw").unwrap();
    let xp = w.players[U].skills.xp[packets::skill_id::HERBLORE];
    let qp = w.players[U].quest_points;
    talk(&mut w, 455, 0);
    assert_eq!(w.players[U].stage(19), 100);
    assert_eq!(w.players[U].quest_points, qp + 4);
    assert_eq!(
        w.players[U].skills.xp[packets::skill_id::HERBLORE],
        xp + 250
    );
    talk(&mut w, 455, 0);
    assert_eq!(w.players[U].quest_points, qp + 4);
}
#[test]
fn recruitment_legacy_partial_saves_reset_and_completed_saves_keep_unlock_without_rewards() {
    let mut save = rs2009_db::saves::PlayerSave::default();
    save.quests = vec![(22, 3)];
    let p = Player::from_save(
        1,
        U,
        rs2009_db::accounts::Rights::Player,
        rs2009_db::accounts::IronManMode::None,
        &save,
        0,
    );
    assert_eq!(p.stage(22), 0);
    save.quests = vec![(22, 100)];
    save.quest_points = 17;
    let p = Player::from_save(
        1,
        U,
        rs2009_db::accounts::Rights::Player,
        rs2009_db::accounts::IronManMode::None,
        &save,
        0,
    );
    assert_eq!(p.stage(22), 100);
    assert!(p.recruitment_drive.gaze_of_saradomin);
    assert_eq!(p.quest_points, 17);
    let save = p.to_save();
    let restored: rs2009_db::saves::PlayerSave =
        serde_json::from_str(&serde_json::to_string(&save).unwrap()).unwrap();
    assert!(restored.recruitment_drive.gaze_of_saradomin);
}

#[test]
fn recruitment_full_pack_cannot_lose_or_duplicate_certification_reward() {
    let mut w = world();
    w.players.get_mut(U).unwrap().quests.insert(22, 3);
    for _ in 0..28 {
        give(&mut w, 315, 1);
    }
    let before = w.players[U].inventory.clone();
    let qp = w.players[U].quest_points;
    talk(&mut w, 2290, 0);
    assert_eq!(w.players[U].stage(22), 3);
    assert_eq!(w.players[U].inventory, before);
    assert_eq!(w.players[U].quest_points, qp);
    w.players.get_mut(U).unwrap().inventory.pop();
    talk(&mut w, 2290, 0);
    assert_eq!(w.players[U].stage(22), 100);
    assert_eq!(w.players[U].count_item(5574), 1);
    assert_eq!(w.players[U].quest_points, qp + 1);

    // Reimbursement needs three distinct slots. Roll back a partial insertion.
    let mut w = world();
    let qp = w.players[U].quest_points;
    let p = w.players.get_mut(U).unwrap();
    p.quests.insert(22, 3);
    p.recruitment_drive.original_gender = Some(0);
    p.appearance.gender = 1;
    p.inventory.clear();
    for _ in 0..26 {
        give(&mut w, 315, 1);
    }
    let before = w.players[U].inventory.clone();
    let xp = w.players[U].skills.xp;
    talk(&mut w, 2290, 0);
    assert_eq!(w.players[U].stage(22), 3);
    assert_eq!(w.players[U].inventory, before);
    assert_eq!(w.players[U].quest_points, qp);
    assert_eq!(w.players[U].skills.xp, xp);
    w.players.get_mut(U).unwrap().inventory.pop();
    talk(&mut w, 2290, 0);
    assert_eq!(w.players[U].stage(22), 100);
    assert_eq!(w.players[U].quest_points, qp + 1);
    for (id, count) in [(5574, 1), (5606, 1), (995, 3000)] {
        assert_eq!(w.players[U].count_item(id), count);
    }
}

#[test]
fn recruitment_crash_save_inside_trial_returns_to_tiffy_without_trial_supplies() {
    let mut w = world();
    setup(&mut w);
    begin(&mut w, [5, 0, 1, 3, 4]);
    obj(&mut w, 7328);
    let save = w.players[U].to_save();
    let p = Player::from_save(
        1,
        U,
        rs2009_db::accounts::Rights::Player,
        rs2009_db::accounts::IronManMode::None,
        &save,
        0,
    );
    assert_eq!(p.stage(22), 2);
    assert_eq!(p.position, tile(2996, 3375));
    assert!(p.inventory.is_empty());
    assert!(!p.recruitment.active);
}
