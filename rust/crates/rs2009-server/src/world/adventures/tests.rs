use super::*;
use crate::skills::SkillSet;
use rs2009_protocol::adventures::routes::ROUTES;
const USER: &str = "traveller";
fn world() -> WorldState {
    let mut w = WorldState::new(Default::default(), rs2009_db::Db::open_in_memory().unwrap());
    w.login_player(USER, "pw").unwrap();
    w
}

#[test]
fn quest_enemies_keep_normal_combat_stats_when_available() {
    use super::super::npc_def;
    let goblin = npc_def(100);
    assert_eq!((goblin.max_hp, goblin.max_hit, goblin.xp), (5, 1, 20.0));
    for id in [677, 8349, 8358] {
        let stats = crate::npcdata::stats(id).unwrap();
        let def = npc_def(id);
        assert_eq!(
            (def.max_hp, def.max_hit, def.xp),
            (stats.max_hp, stats.max_hit, stats.xp)
        );
    }
    for s in adventures::all()
        .flat_map(|q| q.steps)
        .filter(|s| s.kind == Kind::Defeat)
    {
        let def = npc_def(s.id);
        assert!(def.max_hp > 0, "{} must be attackable", s.label);
        if crate::npcdata::stats(s.id).is_none_or(|d| d.max_hp == 0) {
            assert_eq!((def.max_hp, def.max_hit, def.xp), (18, 3, 18.0));
            assert!(def.retaliates);
        }
    }
}

#[test]
fn rewards_send_updated_skill_levels_and_xp_immediately() {
    let mut w = world();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    assert!(w.attach_session(USER, tx));
    let mut updates = || {
        std::iter::from_fn(|| rx.try_recv().ok())
            .filter(|f| f.first() == Some(&packets::OPCODE_SKILLS))
            .collect::<Vec<_>>()
    };
    let expected = |w: &WorldState, skill: usize| {
        let skills = &w.players[USER].skills;
        assert!(skills.xp[skill] > 0);
        packets::encode_skill_update(skill, skills.levels()[skill], skills.xp[skill] as i32)
    };
    let q = adventures::find(27).unwrap();
    let p = w.players.get_mut(USER).unwrap();
    p.inventory.clear();
    p.quests.insert(q.id, (q.steps.len() - 1) as u8);
    p.quests.insert(31, STAGE_COMPLETE);
    interact(&mut w, q.steps.last().unwrap(), 0);
    assert_eq!(updates(), [expected(&w, packets::skill_id::COOKING)]);
    w.weekly_tears(USER, 100);
    assert_eq!(updates(), [expected(&w, packets::skill_id::ATTACK)]);
    w.weekly_tears(USER, 101);
    assert!(updates().is_empty());
}

fn interact(w: &mut WorldState, s: &Step, choice: u8) {
    let p = w.players.get_mut(USER).unwrap();
    p.position = tile(s.x - 1, s.y);
    if s.kind == Kind::Inspect {
        assert!(w.object_action(USER, s.x, s.y));
        return;
    }
    let n = w
        .npcs
        .iter_mut()
        .find(|n| n.spawn == tile(s.x, s.y) && n.npc_id == s.id)
        .unwrap();
    assert_eq!(n.wander_radius, 0);
    let index = n.index;
    if s.kind == Kind::Talk {
        assert!(super::super::is_talkable(s.id), "{}", s.label);
        assert!(w.talk_to(USER, index));
        w.dialogue_choice(USER, choice);
    } else {
        assert!(!super::super::is_talkable(s.id), "{}", s.label);
        n.hp = 1;
        n.respawn_at = None;
        assert!(w.attack_npc(USER, index));
        for _ in 0..200 {
            w.tick_count += 1;
            w.tick_players();
            w.tick_combat();
            if w.players[USER].combat_target.is_none() {
                break;
            }
        }
    }
}
#[test]
fn every_route_uses_world_actions_and_pays_once() {
    let mut w = world();
    let rows = w.players[USER].journal();
    let frame = packets::encode_quest_list(&rows);
    assert_eq!(packets::decode_quest_list(&frame[1..]).unwrap(), rows);
    assert_eq!(
        rows.iter().map(|q| q.quest).collect::<HashSet<_>>().len(),
        rows.len()
    );
    for q in adventures::all() {
        let p = w.players.get_mut(USER).unwrap();
        p.inventory.clear();
        p.equipment.clear();
        p.quest_points = 270;
        p.skills = SkillSet::from_xp([14_000_000; 24]);
        p.current_hp = 99;
        p.quests = rows.iter().map(|v| (v.quest, STAGE_COMPLETE)).collect();
        p.quests.remove(&q.id);
        for (i, s) in q.steps.iter().enumerate() {
            for &(id, n) in s.take {
                let p = w.players.get_mut(USER).unwrap();
                if p.count_item(id) < n {
                    assert!(
                        !q.steps[..i]
                            .iter()
                            .any(|prior| prior.give.iter().any(|v| v.0 == id)),
                        "missing prop {id} in {}",
                        q.name
                    );
                    assert!(p.add_item(id, n));
                }
            }
            if !s.answers.is_empty() {
                let before = w.players[USER].inventory.clone();
                interact(&mut w, s, ((s.correct + 1) % s.answers.len()) as u8);
                assert_eq!(w.players[USER].inventory, before);
                assert_eq!(w.players[USER].stage(q.id), i as u8);
            }
            interact(&mut w, s, s.correct as u8);
            let expected = if i + 1 == q.steps.len() {
                STAGE_COMPLETE
            } else {
                (i + 1) as u8
            };
            assert_eq!(
                w.players[USER].stage(q.id),
                expected,
                "{} step {i} at {} ({},{})",
                q.name,
                s.label,
                s.x,
                s.y
            );
        }
        let p = &w.players[USER];
        assert_eq!(p.quest_points, 270 + q.qp, "{}", q.name);
        for &(id, n) in q.items.iter().chain(q.item_choice.first()) {
            assert!(p.count_item(id) >= n, "{} reward {id}", q.name);
        }
        let inventory = p.inventory.clone();
        w.dialogue_choice(USER, 0);
        assert_eq!(w.players[USER].inventory, inventory);
        assert_eq!(w.players[USER].quest_points, 270 + q.qp);
    }
}
#[test]
fn entrances_require_progress_and_retain_a_way_back() {
    let mut w = world();
    for r in ROUTES {
        let (x, y) = r.start;
        let (u, v) = r.end;
        w.players.get_mut(USER).unwrap().position = tile(x - 1, y);
        if let Some((id, stage)) = r.gate {
            w.players
                .get_mut(USER)
                .unwrap()
                .quests
                .insert(id, stage - 1);
            assert!(w.object_action(USER, x, y));
            assert_eq!(w.players[USER].position, tile(x - 1, y));
            w.players.get_mut(USER).unwrap().quests.insert(id, stage);
        }
        assert!(w.object_action(USER, x, y));
        assert_eq!(w.players[USER].position, tile(u, v), "{}", r.name);
        w.players.get_mut(USER).unwrap().quests.clear();
        assert!(w.object_action(USER, u, v));
        assert_eq!(w.players[USER].position, tile(x, y));
    }
}
#[test]
fn full_pack_failure_and_invalid_replies_preserve_progress() {
    let mut w = world();
    let q = adventures::find(27).unwrap();
    interact(&mut w, &q.steps[0], 254);
    assert_eq!(w.players[USER].stage(27), 0);
    interact(&mut w, &q.steps[0], 1);
    assert_eq!(w.players[USER].stage(27), 0);
    interact(&mut w, &q.steps[0], 0);
    let p = w.players.get_mut(USER).unwrap();
    p.inventory.clear();
    interact(&mut w, &q.steps[1], 0);
    assert_eq!(w.players[USER].stage(27), 1);
    let p = w.players.get_mut(USER).unwrap();
    p.quests.insert(27, (q.steps.len() - 1) as u8);
    for _ in 0..27 {
        assert!(p.add_item(526, 1));
    }
    let before = p.inventory.clone();
    let step = q.steps.last().unwrap();
    interact(&mut w, step, 0);
    assert_eq!(w.players[USER].inventory, before);
    assert_eq!(w.players[USER].quest_points, 0);
    w.players.get_mut(USER).unwrap().inventory.clear();
    interact(&mut w, step, 0);
    assert!(w.players[USER].summoning.cat.is_some());
    assert_eq!(w.players[USER].quest_points, 1);
}
#[test]
fn gates_lost_items_and_weekly_reward_survive_relogin() {
    let mut w = world();
    let q = adventures::find(207).unwrap();
    interact(&mut w, &q.steps[0], 0);
    assert_eq!(w.players[USER].stage(207), 0);
    let p = w.players.get_mut(USER).unwrap();
    p.skills = SkillSet::from_xp([14_000_000; 24]);
    p.inventory.clear();
    for s in &q.steps[..3] {
        interact(&mut w, s, 0);
    }
    let p = w.players.get_mut(USER).unwrap();
    assert_eq!(p.count_item(4616), 1);
    p.inventory.clear();
    interact(&mut w, &q.steps[2], 0);
    assert_eq!(w.players[USER].count_item(4616), 1);
    w.players
        .get_mut(USER)
        .unwrap()
        .quests
        .insert(31, STAGE_COMPLETE);
    let before = w.players[USER].skills.total_xp();
    w.weekly_tears(USER, 100);
    let earned = w.players[USER].skills.total_xp();
    assert!(earned > before);
    w.logout_player(USER).unwrap();
    w.login_player(USER, "pw").unwrap();
    assert_eq!(w.players[USER].stage(207), 3);
    assert_eq!(w.players[USER].count_item(4616), 1);
    w.weekly_tears(USER, 100 + 604799);
    assert_eq!(w.players[USER].skills.total_xp(), earned);
    w.weekly_tears(USER, 100 + 604800);
    assert!(w.players[USER].skills.total_xp() > earned);
}
#[test]
fn scenery_does_not_intercept_existing_facilities() {
    let w = WorldState::new(Default::default(), rs2009_db::Db::open_in_memory().unwrap());
    let bar = adventures::scenery(61884).unwrap();
    assert!(!w.npcs.iter().any(|n| n.spawn == tile(bar.x, bar.y)));
    let conflicts = sites(true)
        .chain(links::links())
        .filter_map(|(id, pos)| {
            let ids = w
                .objects
                .iter()
                .filter(|o| o.position == pos)
                .map(|o| o.obj_id)
                .collect::<Vec<_>>();
            (ids != [id]).then_some((pos, ids))
        })
        .collect::<Vec<_>>();
    assert!(conflicts.is_empty(), "{conflicts:?}");
}
